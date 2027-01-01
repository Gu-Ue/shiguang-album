"""Serve only a local, signed build through the existing authenticated phone bridge."""
import hashlib
import json
import os
import re
import time
import tempfile
import threading
from contextlib import contextmanager
from pathlib import Path
import xml.etree.ElementTree as ET

APK = '时光相册.apk'
META = '时光相册更新.json'
PACKAGE = 'org.shiguang.album'
LIMIT = 16 * 1024 * 1024


def publish(folder, manifest, signed, cert):
    root = ET.parse(manifest).getroot()
    ns = '{http://schemas.android.com/apk/res/android}'
    with signed.open("rb") as stream:
        data = stream.read(LIMIT + 1)
    meta = dict(package=root.attrib['package'], code=int(root.attrib[ns+'versionCode']),
                version=root.attrib[ns+'versionName'], size=len(data), pin=cert,
                sha256=hashlib.sha256(data).hexdigest())
    install(folder, meta, data, cert)
    return meta


_lock = threading.RLock()


@contextmanager
def _writer(folder):
    # The Windows builder and update publisher run in separate processes.
    # The OS drops the exclusive file even when a process exits unexpectedly.
    with _lock:
        if os.name != 'nt':
            yield
            return
        flags = os.O_CREAT | os.O_EXCL | os.O_WRONLY | os.O_TEMPORARY | os.O_NOINHERIT
        try:
            fd = os.open(folder / '.publishing', flags)
        except FileExistsError as error:
            raise ValueError('正在发布其他版本，请稍后重试') from error
        try:
            yield
        finally:
            os.close(fd)


def _replace(src, dst):
    # Windows readers can hold a short-lived deny-delete handle.
    for wait in (0.01, 0.03, 0.06, 0.12, None):
        try:
            os.replace(src, dst)
            return
        except PermissionError as error:
            if wait is None or getattr(error, 'winerror', None) not in (5, 32, 33):
                raise
            time.sleep(wait)


def install(folder, meta, data, cert):
    """Publish a validated pair, restoring the last APK if committing metadata fails."""
    validate(meta, cert)
    if len(data) != meta['size'] or hashlib.sha256(data).hexdigest() != meta['sha256']:
        raise ValueError('安装包校验失败，原版本已保留')
    folder.mkdir(parents=True, exist_ok=True)
    apk, info = folder / APK, folder / META
    with _writer(folder), tempfile.TemporaryDirectory(dir=folder, prefix='.release-') as work:
        stage = Path(work)
        if any(f.is_symlink() or f.exists() and not f.is_file() for f in (apk, info)):
            raise ValueError('请检查发布目录')
        # A different publisher may have finished after our preflight.
        try:
            current = _load(folder, cert, False)
        except ValueError:
            current = None  # A missing or interrupted pair can be repaired.
        if current and current['code'] > meta['code']:
            raise ValueError('已有更新版本，请检查版本号')
        (stage / APK).write_bytes(data)
        (stage / META).write_bytes(json.dumps(meta).encode())
        old = stage / 'previous'
        if apk.exists():
            if apk.stat().st_size > LIMIT:
                raise ValueError('旧安装包超出大小限制')
            old.write_bytes(apk.read_bytes())
        _replace(stage / APK, apk)
        try:
            _replace(stage / META, info)
        except BaseException:
            if old.exists():
                _replace(old, apk)
            else:
                apk.unlink(missing_ok=True)
            raise


def validate(info, cert):
    if (not isinstance(info, dict) or info.get('package') != PACKAGE or
            not isinstance(cert, str) or info.get('pin') != cert or not re.fullmatch('[0-9a-f]{64}', cert) or
            type(info.get('code')) is not int or not 0 < info['code'] <= 2100000000 or
            type(info.get('size')) is not int or not 0 < info['size'] <= LIMIT or
            not re.fullmatch(r'[0-9]{1,6}(?:\.[0-9]{1,6}){2}', str(info.get('version'))) or
            not isinstance(info.get('sha256'), str) or not re.fullmatch('[0-9a-f]{64}', info['sha256'])):
        raise ValueError('安装包与这台电脑不匹配，请重新生成')


def load(folder, cert, content=False):
    with _lock:
        return _load(folder, cert, content)


def _load(folder, cert, content):
    try:
        meta = folder / META
        apk = folder / APK
        if (meta.is_symlink() or apk.is_symlink() or not apk.is_file() or
                not meta.is_file() or meta.stat().st_size > 2048):
            raise ValueError('请重新生成更新包')
        info = json.loads(meta.read_bytes())
        validate(info, cert)
        if apk.stat().st_size != info['size']:
            raise ValueError('安装包大小不匹配，请重新生成')
        if content:
            with apk.open('rb') as src:
                data = src.read(LIMIT + 1)
            if len(data) != info['size'] or hashlib.sha256(data).hexdigest() != info['sha256']:
                raise ValueError('安装包校验失败，请重新生成')
            return info, data
        return info
    except (OSError, UnicodeError, json.JSONDecodeError, RecursionError) as error:
        raise ValueError('未找到可用的手机更新包') from error


def offer(state, info):
    with _lock:
        state.update_offer = (time.monotonic() + 1800, info['sha256'], info['version'], os.urandom(12).hex())
        state.update_status = '等待手机下载'


def cancel_offer(state):
    with _lock:
        if not pending(state):
            return
        state.update_offer = None
        state.update_status = '已撤回更新提醒'


def display(state):
    with _lock:
        invite = pending(state)
        message = getattr(state, 'update_status', '')
        if invite:
            return invite[2] + ' ' + message, True
        return (message if not getattr(state, 'update_offer', None) else ''), False


def _progress(state, invite, message):
    with _lock:
        if invite and invite == pending(state):
            state.update_status = message


def pending(state):
    item = getattr(state, 'update_offer', None)
    return item if item and time.monotonic() < item[0] else None


def serve(handler, folder, cert):
    state = handler.server.state
    path = handler.path
    invite = pending(state)
    if path == '/app-update/notice' and not invite:
        return handler.reply({'available': False})
    try:
        if path in ('/app-update/check', '/app-update/notice'):
            info = load(folder, cert)
            if path.endswith('notice') and info['sha256'] != invite[1]:
                return handler.reply({'available': False})
            return handler.reply(dict(info, available=True, offer=invite[3] if invite and invite[1] == info['sha256'] else ''))
        if re.fullmatch('/app-update/[a-f0-9]{64}', path):
            info, data = load(folder, cert, True)
            if path != '/app-update/' + info['sha256']:
                return handler.reply(status=409)
            current = invite if invite and invite[1] == info['sha256'] else None
            _progress(state, current, '正在发送')
            try:
                result = handler.reply(data, 'application/vnd.android.package-archive')
            except OSError:
                _progress(state, current, '传输中断，请重试')
                raise
            _progress(state, current, '电脑已发出，请在手机核对')
            return result
        return handler.reply(status=404)
    except ValueError:
        _progress(state, invite, '请重新生成安装包')
        return handler.reply(status=503)
