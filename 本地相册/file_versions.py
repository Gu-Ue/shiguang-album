"""File identity and Windows guards for local gallery operations (no persistent keys)."""
import ctypes
from ctypes import wintypes as w
import hashlib
import json
import os
import re
import stat
from pathlib import Path

UPGRADE = '缺少文件版本，请升级客户端或刷新网页后重新选择。'
VALID = re.compile('[0-9a-f]{32}')


class Conflict(ValueError):
    def __init__(self, conflicts, ids, completed=(), reason='文件或目标已变化、被占用或无法确认'):
        done = set(completed)
        left = [k for k in ids if k not in done]
        message = (f'{reason}。冲突 {len(conflicts)} 项，已完成 {len(done)} 项，'
                   f'未完成 {len(left)} 项。请刷新后重新选择。')
        self.result = dict(error=message, conflicts=list(conflicts), completed=list(completed),
                           remaining=left)
        super().__init__(message)


def require_versions(body, ids):
    versions = body.get('versions')
    if not isinstance(versions, dict):
        raise Conflict(ids, ids, reason=UPGRADE.rstrip('。'))
    missing = [k for k in ids if not isinstance(versions.get(k), str) or not VALID.fullmatch(versions[k])]
    if missing:
        raise Conflict(missing, ids, reason=UPGRADE.rstrip('。'))
    return versions


def token(*fields):
    # Stable across restarts. Opaque comparison values, never an authorization mechanism.
    return hashlib.sha256(json.dumps(fields, separators=(',', ':')).encode()).hexdigest()[:32]


def version(key, s):
    if not s.st_ino or not stat.S_ISREG(s.st_mode) or getattr(s, 'st_file_attributes', 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT:
        return ''
    return token('album-v2', key, s.st_dev, s.st_ino, s.st_size, s.st_mtime_ns, s.st_ctime_ns)


def check(path, key, expected):
    if not expected or version(key, path.lstat()) != expected:
        raise ValueError('文件已变化，请刷新后重新选择。')


def check_cache(path):
    s = path.lstat()
    if (not stat.S_ISREG(s.st_mode) or not s.st_size or s.st_nlink != 1 or
            getattr(s, 'st_file_attributes', 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT):
        raise ValueError('预览不可用')


def thumb_name(key, stamp):
    if not re.fullmatch('[a-f0-9]{24}', key) or not VALID.fullmatch(stamp or ''):
        raise ValueError('无法确认预览版本')
    return f'{key}-v2-{stamp}.jpg'


if os.name == 'nt':
    import msvcrt
    _kernel = ctypes.WinDLL('kernel32', use_last_error=True)

    def _api(name, result, *args):
        f = getattr(_kernel, name)
        f.argtypes, f.restype = args, result
        return f

    _open = _api('CreateFileW', w.HANDLE, w.LPCWSTR, w.DWORD, w.DWORD, w.LPVOID, w.DWORD, w.DWORD, w.HANDLE)
    _close = _api('CloseHandle', w.BOOL, w.HANDLE)
    _set = _api('SetFileInformationByHandle', w.BOOL, w.HANDLE, w.DWORD, w.LPVOID, w.DWORD)
    _duplicate = _api('DuplicateHandle', w.BOOL, w.HANDLE, w.HANDLE, w.HANDLE,
                      ctypes.POINTER(w.HANDLE), w.DWORD, w.BOOL, w.DWORD)

    class _Rename(ctypes.Structure):
        _fields_ = [('replace', w.DWORD), ('root', w.HANDLE), ('length', w.DWORD), ('name', w.WCHAR)]


class Pin:
    """Pin the whole batch before changing anything. No sharing for writers or renames.

    Keep raw handles, not a Python file descriptor per item. Duplicate only one
    at a time for fstat or for an already-required content fingerprint.
    """
    def __init__(self, path, key, expected, modify=True):
        self.path, self.key, self.expected = Path(path), key, expected
        self.modify = modify
        self.handle = None

    def __enter__(self):
        if os.name != 'nt':
            raise OSError('当前文件系统不支持安全批处理')
        if not self.expected:
            raise ValueError('无法确认文件版本')
        # GENERIC_READ + DELETE, FILE_SHARE_READ, OPEN_EXISTING, OPEN_REPARSE_POINT
        handle = _open(str(self.path), 0x80000000 | (0x10000 if self.modify else 0), 1, None, 3, 0x200000, None)
        if handle == w.HANDLE(-1).value:
            raise ctypes.WinError(ctypes.get_last_error())
        self.handle = handle
        try:
            # For reads the caller has resolved the path. The opened object's
            # identity is authoritative, even if the path changed before open.
            if self.modify:
                self.verify()
            else:
                self.verify_handle()
        except BaseException:
            self.close()
            raise
        return self

    def reader(self):
        other = w.HANDLE()
        if not _duplicate(-1, self.handle, -1, ctypes.byref(other), 0, False, 2):
            raise ctypes.WinError(ctypes.get_last_error())
        try:
            fd = msvcrt.open_osfhandle(other.value, os.O_RDONLY | os.O_BINARY)
        except BaseException:
            _close(other)
            raise
        return os.fdopen(fd, 'rb')

    def verify_handle(self):
        with self.reader() as stream:
            s = os.fstat(stream.fileno())
            if s.st_nlink != 1 or version(self.key, s) != self.expected:
                raise ValueError('文件身份已变化')

    def verify(self):
        self.verify_handle()
        if self.path.resolve(strict=True) != self.path:
            raise ValueError('文件目录已变化')
        check(self.path, self.key, self.expected)

    def digest(self):
        self.verify()
        with self.reader() as f:
            f.seek(0)
            value = hashlib.file_digest(f, 'sha256').hexdigest()
        self.verify()
        return value

    def rename(self, dest):
        # FileRenameInfo, no replacement, no copy/delete fallback across volumes.
        self.verify()
        if dest.resolve() != dest or not dest.parent.is_dir() or os.path.lexists(dest):
            raise ValueError('目标不可用')
        raw = str(dest).encode('utf-16-le')
        buf = ctypes.create_string_buffer(ctypes.sizeof(_Rename) + len(raw))
        info = _Rename.from_buffer(buf)
        info.length = len(raw)
        ctypes.memmove(ctypes.addressof(buf) + _Rename.name.offset, raw, len(raw))
        if not _set(self.handle, 3, buf, len(buf)):
            raise ctypes.WinError(ctypes.get_last_error())
        self.path = dest

    def pending_delete(self, pending):
        # FileDispositionInfo is reversible while we retain the handle.
        if pending:
            self.verify()
        flag = w.BOOL(pending)
        if not _set(self.handle, 4, ctypes.byref(flag), ctypes.sizeof(flag)):
            raise ctypes.WinError(ctypes.get_last_error())

    def close(self):
        if self.handle is not None:
            _close(self.handle)
            self.handle = None

    def __exit__(self, *exc):
        self.close()
