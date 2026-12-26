"""Linked, PC-local derivatives. Publication is a same-volume directory rename.

No client paths, no writes to catalog records, no inference on read. Only jobs
created in this process can be promoted. A committed ticket survives restart.
"""
import os
import re
import secrets
import stat
from contextlib import contextmanager
from threading import Timer

import file_versions as fv

FOLDER = "增强版本"
_ID = re.compile(r"[a-f0-9]{24}")
_VERSION = re.compile(r"[a-f0-9]{32}")
_TICKET = re.compile(r"[a-f0-9]{32}-(?:basic|balanced|strong|archive|denoise)")
_DRAFT = re.compile(r"\.draft-[a-f0-9]{32}")
_RECORD = re.compile(r"([a-f0-9]{24})-([a-f0-9]{32})")
_DRAFTS = {}
TTL = 1800


def _directory(path):
    meta = path.lstat()
    if (not stat.S_ISDIR(meta.st_mode) or
            getattr(meta, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT):
        raise ValueError("增强版本目录不可用")
    return path


def _root(app, create=False):
    folder = app.DATA / FOLDER
    if create:
        folder.mkdir(exist_ok=True)
    return _directory(folder)


def _files(folder):
    names = {p.name for p in _directory(folder).iterdir()}
    if len(names) != 2 or "thumb.jpg" not in names:
        raise ValueError("增强版文件不完整")
    image = (names - {"thumb.jpg"}).pop()
    if not image.endswith(".png") or not _TICKET.fullmatch(image[:-4]):
        raise ValueError("无法识别增强版")
    for name in names:
        fv.check_cache(folder / name)
    return image[:-4]


def index(app):
    result = {}
    try:
        for folder in _root(app).iterdir():
            match = _RECORD.fullmatch(folder.name)
            if not match or app.INDEX.get(match[1], {}).get("version") != match[2]:
                continue
            try:
                result[match[1]] = _files(folder)
            except (OSError, ValueError):
                continue
    except (OSError, ValueError):
        pass
    return result


def _identity(key, stamp, ticket):
    for field, pattern in ((key, _ID), (stamp, _VERSION), (ticket, _TICKET)):
        if not isinstance(field, str) or not pattern.fullmatch(field):
            raise ValueError("无效的增强版本")


def resource(app, key, stamp, ticket, thumb):
    _identity(key, stamp, ticket)
    with app.LOCK:
        app.checked_item(key, stamp)
        folder = _root(app) / (key + "-" + stamp)
        if _files(folder) != ticket:
            raise ValueError("增强版已变动，请刷新相册")
        return folder / ("thumb.jpg" if thumb else ticket + ".png")


def _clean(folder):
    # Never recursively delete an arbitrary directory or follow a junction.
    try:
        if not _DRAFT.fullmatch(folder.name):
            return
        _directory(folder.parent)
        for p in _directory(folder).iterdir():
            if p.name in ("full.png", "thumb.jpg") or (
                p.name.endswith(".png") and _TICKET.fullmatch(p.stem)
            ):
                # A cancelled encoder may have opened an empty output file.
                meta = p.lstat()
                if (stat.S_ISREG(meta.st_mode) and meta.st_nlink == 1 and not
                        getattr(meta, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT):
                    p.unlink()
        folder.rmdir()
    except (OSError, ValueError):
        pass


def startup(app):
    """After acquiring the server port, reclaim interrupted private drafts."""
    try:
        for p in _root(app).iterdir():
            if _DRAFT.fullmatch(p.name):
                _clean(p)
    except (OSError, ValueError):
        pass


def _discard(app, identity):
    with app.LOCK:
        state = _DRAFTS.pop(identity, None)
        if state:
            folder, _, timer = state
            timer.cancel()
            _clean(folder)


def _snapshot(folder, ticket):
    if _files(folder) != ticket:
        raise ValueError("预览版本不匹配")
    return tuple(fv.version(ticket, (folder / name).lstat()) for name in (ticket + ".png", "thumb.jpg"))


@contextmanager
def staging(app, key, stamp, retain):
    if not retain:
        yield None, lambda _: ""
        return
    nonce = secrets.token_hex(16)
    folder = _root(app, create=True) / (".draft-" + nonce)
    folder.mkdir()
    pending = None

    def finish(method):
        nonlocal pending
        ticket = nonce + "-" + method
        _identity(key, stamp, ticket)
        root = _root(app)
        if folder.parent != root:
            raise ValueError("预览目录已变动")
        _directory(folder)
        (folder / "full.png").rename(folder / (ticket + ".png"))
        snapshot = _snapshot(folder, ticket)
        identity = (root, key, stamp, ticket)
        timer = Timer(TTL, _discard, (app, identity))
        timer.daemon = True
        with app.LOCK:
            app.checked_item(key, stamp)
            timer.start()
            _DRAFTS[identity] = (folder, snapshot, timer)
            pending = identity
        return ticket

    try:
        yield folder, finish
    except BaseException:
        if pending:
            _discard(app, pending)
        raise
    finally:
        if not pending:
            _clean(folder)


def change(app, body):
    if not isinstance(body, dict) or set(body) != {"action", "id", "version", "ticket"}:
        raise ValueError("请重新选择增强版本")
    key, stamp, ticket = body["id"], body["version"], body["ticket"]
    action = body["action"]
    _identity(key, stamp, ticket)
    if action not in ("save", "remove", "discard"):
        raise ValueError("无效的增强操作")
    with app.LOCK:
        root = _root(app)
        identity = (root, key, stamp, ticket)
        if action == "discard":
            _discard(app, identity)
            return {"ok": True}
        if not app.READY or app.SCANNING:
            raise ValueError("正在扫描，请稍后重试")
        item, src = app.checked_item(key, stamp)
        if item["video"]:
            raise ValueError("请选择照片")
        dest = root / (key + "-" + stamp)
        result = dict(ok=True, id=key, version=stamp, ticket=ticket, action=action, backedUp=False)
        with fv.Pin(src, key, stamp, modify=False) as guard:
            guard.verify()
            if action == "save":
                if os.path.lexists(dest):
                    if _files(dest) == ticket:
                        return result
                    raise ValueError("已有增强版，请先查看已保存的版本")
                state = _DRAFTS.get(identity)
                if not state:
                    raise ValueError("预览已过期，请重新生成整图")
                folder, snapshot, timer = state
                if _snapshot(folder, ticket) != snapshot:
                    raise ValueError("预览已变化，请重新生成整图")
                guard.verify()
                folder.rename(dest)
                timer.cancel()
                del _DRAFTS[identity]
            else:
                if not os.path.lexists(dest):
                    return result
                if _files(dest) != ticket:
                    raise ValueError("增强版已变动，请刷新相册")
                retired = root / (".draft-" + secrets.token_hex(16))
                dest.rename(retired)
                _clean(retired)
            app.REVISION += 1
            return result
