"""Version-bound, read-only comparisons for one import run."""
from collections import defaultdict
import re

import os
from pathlib import Path
import subprocess, hashlib, threading, json, uuid

def adb_program():
    configured = os.environ.get('ALBUM_ADB')
    if configured:
        tool = Path(configured)
        if not tool.is_absolute() or not tool.is_file():
            raise ValueError('配置的 USB 工具不可用，请重新配置安卓手机')
        return tool
    local = Path(__file__).resolve().parent/'手机端/tools/platform-tools/adb.exe'
    return local if local.is_file() else Path('adb.exe')


def device_key(serial):
    return hashlib.sha256(serial.encode('utf8')).hexdigest()


REGISTRY = Path(os.environ.get('ALBUM_DATA', Path(__file__).resolve().parent/'数据'))/'手机导入'/'数据线设备.json'
REGISTRY_LOCK = threading.RLock()


def registry():
    try:
        value = json.loads(REGISTRY.read_text('utf8'))
        names, active = value['devices'], value['active']
        if (not isinstance(names, dict) or not isinstance(active, str) or
                (active and active not in names) or
                any(not re.fullmatch('[a-f0-9]{64}', k) or not isinstance(v, str) or
                    not re.fullmatch('[A-Za-z0-9_.-]{1,80}', v) for k,v in names.items())):
            raise ValueError()
        return names, active
    except FileNotFoundError:
        return {}, ''
    except (OSError, KeyError, TypeError, ValueError) as exc:
        raise ValueError('无法读取数据线设备登记，请检查登记文件') from exc


def attached(output):
    result = {}
    for line in output.splitlines():
        fields = line.split()
        if len(fields)<2 or fields[1] not in ('device','unauthorized','offline'):
            continue
        serial = fields[0]
        # Do not enrol network transports or Android emulators as physical phones.
        if not re.fullmatch(r'[A-Za-z0-9_.-]{1,128}',serial) or serial.startswith('emulator-'):
            continue
        model = next((f[6:] for f in fields[2:] if f.startswith('model:')), '')
        if not re.fullmatch('[A-Za-z0-9_.-]{1,80}',model):
            model = ''
        key = device_key(serial)
        if key in result:
            raise ValueError('设备标识重复，请一次连接一部手机')
        result[key] = (serial,fields[1],model)
    return result


def checked(devices, names, active, expected=None):
    if not active:
        raise ValueError('请先登记或选择一部手机')
    if expected is not None and active!=expected:
        raise ValueError('所选手机已变化，请重新检测')
    if not devices:
        raise ValueError('未检测到手机，请检查数据线和 USB 调试')
    if active not in devices:
        if len(devices)>1:
            raise ValueError('检测到多台设备，未找到已登记的手机')
        model = next(iter(devices.values()))[2] or '其他设备'
        raise ValueError(f'当前连接的是 {model}，请选择设备或连接已登记的 {names[active]}')
    serial,state,model = devices[active]
    if state=='offline':
        raise ValueError('已登记的手机离线，请解锁后重新连接')
    if state=='unauthorized':
        raise ValueError('请在已登记的手机上确认 USB 调试授权')
    if model and model!=names[active]:
        raise ValueError(f'手机型号不匹配，请连接已登记的 {names[active]}')
    if os.environ.get('ALBUM_DEVICE',serial)!=serial:
        raise ValueError('配置的手机与已登记的同步设备不一致')
    return serial,names[active]


def check_device(output):
    return checked(attached(output),*registry())


def enumerate_usb():
    try:
        info=subprocess.run([str(adb_program()),'devices','-l'], capture_output=True,
                            creationflags=0x08000000, timeout=8)
    except (OSError,subprocess.TimeoutExpired) as exc:
        raise ValueError('无法读取 USB 设备，请检查安卓工具和数据线') from exc
    if info.returncode:
        raise ValueError('读取 USB 设备列表失败，请重试')
    return attached(info.stdout.decode('utf8','replace'))


def require_device(expected=None):
    return checked(enumerate_usb(),*registry(),expected=expected)


def keyguard_showing(serial):
    # An authorised ADB connection can outlive the unlocked screen. Probe only
    # the foreground device check, never each file or the transfer workers.
    try:
        result = subprocess.run(
            [str(adb_program()), '-s', serial, 'shell',
             'dumpsys window policy | grep -A 5 KeyguardServiceDelegate'],
            capture_output=True, creationflags=0x08000000, timeout=2)
    except (OSError, subprocess.TimeoutExpired, ValueError):
        return None
    if result.returncode:
        return None
    for line in result.stdout.splitlines():
        if line.strip() in (b'showing=true', b'showing=false'):
            return line.strip() == b'showing=true'
    return None


def usb_status(body):
    with REGISTRY_LOCK:
        names,active = registry()
        action = body.get('action','status')
        key = body.get('key','')
        devices = enumerate_usb()
        if action!='status':
            if body.get('active')!=active or not isinstance(key,str):
                raise ValueError('设备列表已变化，请重新检测')
            if action=='enrol':
                if key in names or key not in devices:
                    raise ValueError('请重新连接要登记的手机')
                serial,state,model = devices[key]
                if state!='device' or not model or model!=body.get('model'):
                    raise ValueError('请核对机型和 USB 调试授权后重试')
                names[key]=model
                active=key
            elif action=='select' and key in names:
                checked(devices,names,key)
                active=key
            elif action=='remove' and key in names:
                del names[key]
                if active==key:
                    active=''
            else:
                raise ValueError('无效设备操作')
            REGISTRY.parent.mkdir(parents=True,exist_ok=True)
            temp=REGISTRY.with_suffix('.'+uuid.uuid4().hex+'.tmp')
            try:
                temp.write_text(json.dumps(dict(devices=names,active=active)),encoding='utf8')
                os.replace(temp,REGISTRY)
            finally:
                temp.unlink(missing_ok=True)
        items=[]
        for k in dict.fromkeys([*names,*devices]):
            serial,state,model=devices.get(k,('','',''))
            registered=k in names
            status={'':'未连接','offline':'离线','unauthorized':'未授权'}.get(state,'已连接')
            if model and registered and model!=names[k]:
                status='型号不符'
            elif state=='device' and (k==active or len(devices)==1) and keyguard_showing(serial):
                status='已锁屏'
            items.append(dict(key=k,model=names.get(k,model or '未知手机'),registered=registered,
                              state=status,ready=status=='已连接' and bool(model or registered)))
        try:
            _,name=checked(devices,names,active)
            if any(row['key']==active and row['state']=='已锁屏' for row in items):
                return dict(available=False,active=active,items=items,reason='请解锁手机后重新检测')
            return dict(available=True,active=active,items=items,reason=f'当前手机  {name}')
        except ValueError as exc:
            return dict(available=False,active=active,items=items,reason=str(exc))


import file_versions as fv


class CopyIndex:
    def __init__(self, root, files):
        self.root = root.resolve()
        self.sizes = defaultdict(list)
        for path, stat in files:
            self.sizes[stat.st_size].append(path)
        self.verified = {}

    def snapshot(self, path):
        if not path.is_relative_to(self.root) or path.resolve(strict=True) != path:
            raise ValueError('已有文件路径不安全')
        stat = path.lstat()
        version = fv.version(path.relative_to(self.root).as_posix(), stat)
        if not version or stat.st_nlink != 1:
            raise ValueError('无法核实已有文件身份')
        return version, [stat.st_size, stat.st_mtime_ns]

    def unchanged(self, prior, generation, size):
        # A MediaStore row can be replaced within one second. Old cache records
        # without both identities must go through content verification once.
        if not prior or not generation or generation != prior.get('generation'):
            return False
        if not re.fullmatch('[a-f0-9]{64}', prior.get('sha256') or ''):
            return False
        try:
            path = self.root / prior['target']
            version, stamp = self.snapshot(path)
            return stamp[0] == size and version == prior.get('version') and stamp == prior.get('stat')
        except (OSError, KeyError, ValueError, TypeError):
            return False

    def find(self, size, digest):
        for path in self.sizes[size]:
            try:
                version, stamp = self.snapshot(path)
            except FileNotFoundError:
                continue
            if stamp[0] != size:
                continue
            cached = self.verified.get(path)
            if not cached or cached[0] != version:
                key = path.relative_to(self.root).as_posix()
                with fv.Pin(path, key, version, modify=False) as pin:
                    cached = (version, pin.digest())
                self.verified[path] = cached
            if cached[1] == digest:
                return path, version
        return None, None

    def check_download(self, temporary, target, size, digest):
        # The staging directory is on the album volume. Verify once using the
        # destination key, then require the same file identity after rename.
        key = target.relative_to(self.root).as_posix()
        stat = temporary.lstat()
        version = fv.version(key, stat)
        with fv.Pin(temporary, key, version, modify=False) as pin:
            if stat.st_size != size or pin.digest() != digest:
                raise IOError('传输校验不通过')
        return version

    def record(self, path, digest, generation, matched_version, added=False):
        version, stamp = self.snapshot(path)
        if matched_version != version:
            raise ValueError('核对期间文件发生变化')
        if added:
            self.sizes[stamp[0]].append(path)
            self.verified[path] = version, digest
        elif self.verified.get(path) != (version, digest):
            raise ValueError('核对期间已有文件发生变化')
        return dict(target=path.relative_to(self.root).as_posix(), version=version, stat=stamp,
                    sha256=digest, generation=generation)
