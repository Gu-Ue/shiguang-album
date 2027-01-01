"""Explicit review only. Never accept device paths from the UI."""
import json, secrets, time, threading, re
from contextlib import ExitStack
import album_batch
import file_versions as fv
import trash_cleanup as tr
import 相册备份 as disk

gate=threading.Lock()
preview={}
phone_active=False
expires=0
phone_status='请连接已配对手机，解锁后在手机端勾选。'

def retained(root):
    import catalog
    if not (root.parent/catalog.DB).is_file():return set()
    with catalog.connect(root.parent) as db:
        return {r[0] for r in db.execute('SELECT digest FROM media WHERE active=1')}


def records(root):
    tr.backfill(root)
    found={}
    for p in tr.marker_dir(root).glob('*.skip'):
        if not re.fullmatch(r'[a-f0-9]{64}\.[a-f0-9]{32}\.skip',p.name) or not tr.ordinary(p):continue
        h,rid,_=p.name.split('.')
        if not p.stat().st_size:continue
        row=json.loads(p.read_text('utf8'))
        found.setdefault(h,[]).append(dict(row,rid=rid))
    return {h:v for h,v in found.items() if h not in retained(root)}

def same_records(root,h,group):
    directory=tr.marker_dir(root)
    for v in group:
        mark=directory/(h+'.'+v['rid']+'.skip')
        if not tr.ordinary(mark) or dict(json.loads(mark.read_text('utf8')),rid=v['rid'])!=v:
            return False
    return bool(group)

def disk_file(dest,rel):
    p=dest/rel
    if not p.is_relative_to(dest) or p.resolve()!=p or ':' in rel or not tr.ordinary(p):raise ValueError('备份路径异常')
    return p

def inspect(root,rows):
    global preview,expires
    preview={}
    dest=disk.locate()
    out=dict(count=sum(map(len,rows.values())),items=[],phone=phone_status)
    if not dest:return dict(out,message='未连接已登记的 U 盘')
    history=disk.STATE/'传输记录.jsonl'
    saved=dict(json.loads(line) for line in history.read_text('utf8').splitlines() if line.strip())
    skipped=0
    for rel,h in saved.items():
        if h not in rows:continue
        try:
            p=disk_file(dest,rel)
            key=secrets.token_hex(16)
            stamp=fv.version(key,p.lstat())
            with fv.Pin(p,key,stamp,modify=False) as pin:
                if pin.digest()!=h:skipped+=1;continue
        except (ValueError,OSError):
            skipped+=1;continue
        cover=None
        for row in rows[h]:
            try:
                path=cover_path(root,row['rid'],h)
                cover=(row['rid'],path)
                break
            except (ValueError,OSError,KeyError,TypeError,AttributeError):
                continue
        preview[key]=(dest,rel,h,cover,stamp,rows[h])
        out['items'].append(dict(key=key,path=rel,thumb=bool(cover),document=any(r.get("doc")==1 for r in rows[h]),version=stamp))
    disk.device(dest)
    expires=time.monotonic()+300
    return dict(out,message=f"U 盘已核实 {len(preview)} 项 · 缺失或内容不符 {skipped} 项")

def cover_path(root,rid,h):
    info,stamp,_=album_batch.trash_item(root,rid)
    if info.get('version')!=stamp or not tr.ordinary(tr.marker_dir(root)/(h+'.'+rid+'.skip')):
        raise ValueError('封面已失效')
    path=root.parent/'缩略图'/fv.thumb_name(info['id'],stamp)
    if path.resolve()!=path or not tr.ordinary(path):raise ValueError('封面不可用')
    return path

def image(root,key,expected=None):
    with gate:
        if key not in preview or time.monotonic()>expires:raise ValueError('预览已失效')
        dest,rel,h,cover,stamp,group=preview[key]
        if not cover or expected is not None and expected!=stamp:raise ValueError('预览已失效')
        fv.check(disk_file(dest,rel),key,stamp)
        if not same_records(root,h,group) or cover_path(root,cover[0],h)!=cover[1]:
            raise ValueError('封面已变化')
        return cover[1]

def remove(root,body):
    keys=body.get('keys')
    if (body.get('confirm')!='USB_PERMANENT' or not isinstance(keys,list) or not keys or
            not all(isinstance(k,str) for k in keys) or len(set(keys))!=len(keys)):
        raise ValueError('确认已失效，请重新核对')
    versions=fv.require_versions(body,keys)
    try:
        with tr.exclusive(root), ExitStack() as stack:
            plan,bad={},[]
            live=retained(root)
            for key in keys:
                try:
                    dest,rel,h,_,stamp,group=preview[key]
                    disk.device(dest)
                    if h in live or versions[key]!=stamp or time.monotonic()>expires or not same_records(root,h,group):
                        raise ValueError()
                    pin=stack.enter_context(fv.Pin(disk_file(dest,rel),key,stamp))
                    if pin.digest()!=h:raise ValueError()
                    plan[key]=(dest,h,pin,group)
                except (KeyError,TypeError,ValueError,OSError,RuntimeError):
                    bad.append(key)
            if bad:raise fv.Conflict(bad,keys)
            pending=[]
            try:
                for key,(dest,h,pin,group) in plan.items():
                    disk.device(dest)
                    if time.monotonic()>expires or not same_records(root,h,group):raise ValueError()
                    pin.pending_delete(True)
                    pending.append(key)
            except Exception as err:
                failed=[]
                for k in reversed(pending):
                    try:plan[k][2].pending_delete(False)
                    except OSError:failed.append(k)
                exc=fv.Conflict([key],keys,failed,'U 盘核对中断，请重新核对设备和删除结果')
                exc.result['rollbackFailed']=failed
                raise exc from err
    finally:preview.clear()
    return dict(message=f'U 盘已永久删除 {len(keys)} 项，请重新核对。',completed=keys,items=[],phone=phone_status)

def phone(root,rows):
    global phone_status,phone_active
    if phone_active:raise ValueError('请先在手机上完成或取消当前核对')
    import 一键同步 as sync
    if not rows:raise ValueError('暂无可核对记录')
    # USB import permission does not grant another phone deletion rights.
    from import_checks import PRIMARY, require_device
    require_device(PRIMARY)
    adb=sync.adb
    version=re.search(r'versionCode=(\d+)',adb('shell','dumpsys package org.shiguang.album | grep versionCode'))
    if not version or int(version[1])<21:raise ValueError('请连接 USB 并升级手机端到 1.9.4 或更高版本')
    state=sync.bridge.State()
    if not state.tokens:raise ValueError('请先配对手机')
    state.catalog=([],{})
    state.sync_job=secrets.token_hex(16)
    state.review=rows
    state.receipt=None
    state.review_version=secrets.token_hex(16)
    deadline=time.monotonic()+300
    def valid():
        with tr.exclusive(root):
            if time.monotonic()>=deadline:return False
            return not retained(root).intersection(rows) and all(same_records(root,h,group) for h,group in rows.items()) and time.monotonic()<deadline
    state.valid=valid
    server=sync.bridge.Server(('127.0.0.1',0),state)
    port='tcp:'+str(server.server_port)
    try:
        adb('reverse','--no-rebind','tcp:18769',port)
        result=adb('shell','am start -W --activity-single-top -n org.shiguang.album/.Main -a org.shiguang.album.REVIEW --es job '+state.sync_job)
        if 'Error' in result:raise RuntimeError('请安装新版手机相册')
    except Exception:
        server.server_close()
        if 'tcp:18769 '+port in adb('reverse','--list'):adb('reverse','--remove','tcp:18769')
        raise
    phone_status='已发起核对，请在手机上查看并勾选。5 分钟内有效。'
    phone_active=True
    def serve():
        global phone_status,phone_active
        try:
            server.timeout=.5
            until=time.monotonic()+300
            while not state.receipt and time.monotonic()<until:server.handle_request()
            phone_status=state.receipt or '手机核对已超时，请重试'
        finally:
            server.server_close()
            try:
                if 'tcp:18769 '+port in adb('reverse','--list'):adb('reverse','--remove','tcp:18769')
            finally:phone_active=False
    threading.Thread(target=serve,daemon=True).start()
    return dict(phone=phone_status,message='手机与 U 盘分别确认。',items=[])

def handle(root,body):
    with gate:
        op=body.get('action')
        if op=='remove':return remove(root,body)
        if op=='scan':return inspect(root,records(root))
        if op=='phone':return phone(root,records(root))
        raise ValueError('无效请求')
