"""One preflight for desktop file changes and photo-specific person edits."""
from contextlib import ExitStack, contextmanager
from datetime import datetime
from pathlib import Path
import json
import os
import re
import secrets

import trash_cleanup as tr
from file_versions import Conflict, Pin, check, require_versions, token, version


def trash_item(root, rid):
    if not re.fullmatch('[0-9a-f]{32}', rid):
        raise ValueError('无效的回收站编号')
    folder = root / rid
    if folder.resolve() != folder or not tr.ordinary(folder, True) or not tr.ordinary(folder/'记录.json'):
        raise ValueError('回收站记录异常')
    text = (folder/'记录.json').read_text('utf8')
    info = json.loads(text)
    if info.get('trashId') != rid or not re.fullmatch('[0-9a-f]{24}', info['id']):
        raise ValueError('回收站记录异常')
    path = folder/'原文件'
    s = path.lstat()
    stamp = version(info['id'], s)
    if s.st_nlink != 1:
        raise ValueError('回收站原件存在多个链接')
    if (not stamp or info.get('version', stamp) != stamp or
            (s.st_size, s.st_mtime) != (info['size'], info['mtime'])):
        raise ValueError('回收站原件已变化')
    return info, stamp, token('restore', rid, text, stamp)


def trash_entries(root):
    rows = []
    with tr.exclusive(root):
        for meta in root.glob('*/记录.json'):
            try:
                info, _, stamp = trash_item(root, meta.parent.name)
                try:
                    deleted = datetime.strptime(info['deletedAt'], '%Y-%m-%d %H:%M:%S').timestamp()
                    # Match both age checks used by the scheduled sweep.
                    expires = max(deleted, meta.stat().st_mtime) + tr.KEEP
                except (KeyError, ValueError, TypeError, OverflowError, OSError):
                    expires = None
                rows.append(dict(info, trashVersion=stamp, expiresAt=expires))
            except (OSError, ValueError, KeyError, TypeError, AttributeError):
                # A missing or invalid original must never become restorable.
                continue
    return rows


def keys(body):
    ids = body.get('ids')
    if not isinstance(ids, list) or not ids or not all(isinstance(k, str) for k in ids):
        raise ValueError('请先选择文件')
    if len(set(ids)) != len(ids):
        raise Conflict(list(set(ids)), ids, reason='请求包含重复项目')
    return ids


@contextmanager
def person_files(app, body):
    ids = keys(body)
    expected = require_versions(body, ids)
    with ExitStack() as stack:
        bad = []
        for key in ids:
            try:
                row = app.item(key)
                if not row.get('version') or row['version'] != expected[key] or row['video']:
                    raise ValueError()
                stack.enter_context(Pin(app.safe_path(row['path']), key, row['version'], modify=False))
            except (ValueError, OSError, RuntimeError):
                bad.append(key)
        if bad:
            raise Conflict(bad, ids)
        yield


def _markers(root, rid):
    folder = root.parent/'已删除指纹'
    if not folder.exists():
        return {}
    if not tr.ordinary(folder, True) or folder.resolve() != folder:
        raise ValueError('指纹目录异常')
    result = {}
    for path in folder.glob('*.'+rid+'.skip'):
        if not re.fullmatch('[a-f0-9]{64}[.]'+rid+'[.]skip', path.name) or not tr.ordinary(path):
            raise ValueError('指纹异常')
        result[path] = path.read_bytes()
    return result


def purge(root, body):
    """Permanently remove only the confirmed, versioned recycle entries."""
    ids = keys(body)
    if body.get('confirm') != 'purge-selected':
        raise ValueError('请先确认永久删除')
    expected = require_versions(body, ids)
    if root.resolve() != root or not tr.ordinary(root, True):
        raise Conflict(ids, ids)
    with tr.exclusive(root):
        plan, marked = [], []
        with ExitStack() as stack:
            for rid in ids:
                try:
                    info, stamp, actual = trash_item(root, rid)
                    folder = root / rid
                    meta = folder / '记录.json'
                    if (actual != expected[rid] or info.get('multiRoot') is not True or
                            set(folder.iterdir()) != {meta, folder / '原文件'} or
                            Path(info['path']).name != info['name'] or meta.stat().st_size > 65536):
                        raise ValueError()
                    pin = stack.enter_context(Pin(folder/'原文件', info['id'], stamp))
                    record = Pin(meta, rid, version(rid, meta.lstat()))
                    plan.append((rid, pin, record, _markers(root, rid)))
                except (OSError, ValueError, KeyError, TypeError, RuntimeError, AttributeError) as exc:
                    raise Conflict([rid], ids) from exc
            # Fingerprint generation reads the record before it is pinned.
            try:
                for rid, pin, record, marks in plan:
                    if not marks:
                        tr.record_digest(root, rid, pin.digest())
                    stack.enter_context(record)
                    with record.reader() as stream:
                        text = stream.read().decode('utf8').replace(chr(13)+chr(10), chr(10))
                    if token('restore', rid, text, pin.expected) != expected[rid]:
                        raise ValueError()
            except (OSError, ValueError, KeyError, RuntimeError) as exc:
                raise Conflict([rid], ids) from exc
            try:
                for rid, pin, record, _ in plan:
                    for handle in (pin, record):
                        handle.pending_delete(True)
                        marked.append((rid, handle))
            except (OSError, ValueError, RuntimeError) as exc:
                failed = set()
                for key, handle in reversed(marked):
                    try:
                        handle.pending_delete(False)
                    except (OSError, ValueError, RuntimeError):
                        failed.add(key)
                if failed:
                    raise Conflict(sorted(failed), ids, reason='撤销删除标记失败，请核对实际回收站状态') from exc
                raise Conflict([rid], ids, reason='无法删除，已撤销本批操作') from exc
        for rid in ids:
            try:
                (root/rid).rmdir()
            except OSError:
                pass  # Never remove unexpected files added to the directory.
    return ids


def _restore_bytes(path, data):
    if path.exists():
        if not tr.ordinary(path) or path.read_bytes() != data:
            raise ValueError('记录已变化')
    else:
        with path.open('xb') as out:
            out.write(data)


class Entry:
    def __init__(self, app, op, key, expected, album):
        self.key, self.expected, self.op = key, expected, op
        self.root = app.TRASH
        self.created = False
        self.digest = None
        if op == 'restore':
            self.rid = key
            self.folder = self.root/key
            self.meta = self.folder/'记录.json'
            self.source = self.folder/'原文件'
            self.info, self.stamp, actual = trash_item(self.root, key)
            if actual != expected or set(self.folder.iterdir()) != {self.meta, self.source}:
                raise ValueError()
            self.record = self.meta.read_bytes()
            self.marks = _markers(self.root, key)
            rel = ('' if self.info.get('multiRoot') else app.PHONE) + self.info['path']
            self.dest = app.safe_path(rel)
        else:
            self.info = app.item(key)
            self.stamp = self.info.get('version')
            if self.stamp != expected:
                raise ValueError()
            self.source = app.safe_path(self.info['path'])
            if op == 'delete':
                self.rid = secrets.token_hex(16)
                self.folder = self.root/self.rid
                self.meta = self.folder/'记录.json'
                self.dest = self.folder/'原文件'
            elif op == 'rename':
                rel = Path(self.info['path']).with_name(album + self.source.suffix)
                self.dest = app.safe_path(str(rel))
                if self.dest.parent != self.source.parent or self.dest == self.source:
                    raise ValueError('请输入不同的文件名')
            else:
                self.dest = album/self.source.name
        self.verify_target()

    def verify_target(self):
        parent = self.dest.parent
        while not parent.exists():
            if parent == parent.parent:
                raise ValueError()
            parent = parent.parent
        if (self.dest.resolve() != self.dest or not parent.is_dir() or
                parent.stat().st_dev != self.source.stat().st_dev or
                self.dest != self.source and os.path.lexists(self.dest)):
            raise ValueError('目标冲突或不在同一卷')

    def prepare(self, stack):
        self.pin = stack.enter_context(Pin(self.source, self.info['id'], self.stamp))
        if self.op == 'delete':
            self.digest = self.pin.digest()
        elif self.op == 'restore' and not self.info.get('version') and self.marks:
            if {m.name.split('.')[0] for m in self.marks} != {self.pin.digest()}:
                raise ValueError('旧回收站指纹不符')

    def execute(self, app):
        self.verify_target()
        self.pin.verify()
        if self.op == 'restore':
            if trash_item(self.root, self.rid)[2] != self.expected or self.marks != _markers(self.root, self.rid):
                raise ValueError()
        if self.op == 'delete':
            if self.root.resolve() != self.root or not tr.ordinary(self.root, True):
                raise ValueError()
            self.folder.mkdir()
            self.created = True
            record = dict(self.info, multiRoot=True, trashId=self.rid,
                          deletedAt=datetime.now().strftime('%Y-%m-%d %H:%M:%S'))
            app.save_json(self.meta, record)
            self.record = self.meta.read_bytes()
        else:
            self.dest.parent.mkdir(parents=True, exist_ok=True)
        if self.source != self.dest:
            self.pin.rename(self.dest)
        self.pin.verify()

    def finish(self):
        self.pin.verify()
        if self.op == 'delete':
            if not tr.ordinary(self.meta) or self.meta.read_bytes() != self.record:
                raise ValueError('回收站记录已变化')
            tr.record_digest(self.root, self.rid, self.digest)
        elif self.op == 'restore':
            if self.meta.read_bytes() != self.record or self.marks != _markers(self.root, self.rid):
                raise ValueError()
            tr.forget(self.root, self.rid)
            self.meta.unlink()
            self.folder.rmdir()

    def rollback(self):
        if self.pin.path != self.source:
            if os.path.lexists(self.source):
                raise ValueError('原位置已被占用')
            self.pin.verify()
            if self.op == 'restore':
                self.folder.mkdir(exist_ok=True)
                if self.folder.resolve() != self.folder or not tr.ordinary(self.folder, True):
                    raise ValueError()
                _restore_bytes(self.meta, self.record)
                if self.marks:
                    tr.marker_dir(self.root)
                for mark, data in self.marks.items():
                    _restore_bytes(mark, data)
            self.pin.rename(self.source)
        if self.created:
            if self.folder.resolve() != self.folder or not tr.ordinary(self.folder, True):
                raise ValueError()
            tr.forget(self.root, self.rid)
            if self.meta.exists() and (not tr.ordinary(self.meta) or self.meta.read_bytes() != self.record):
                raise ValueError('记录已变化')
            self.meta.unlink(missing_ok=True)
            self.folder.rmdir()


def run(app, op, body, *, on_finish=None):
    ids = keys(body)
    expected = require_versions(body, ids)
    album = None
    if op == 'rename':
        from pathlib import PureWindowsPath
        album = body.get('stem')
        if (len(ids) != 1 or not isinstance(album, str) or not album or
                album != album.strip() or album.startswith('.') or album.endswith('.') or
                re.search(r'[<>:"/\\|?*\x00-\x1f]', album) or PureWindowsPath(album).is_reserved()):
            raise ValueError('请输入单个有效文件名，不含路径或扩展名')
    elif op == 'move':
        name = body.get('album', '').strip().replace('\\', '/')
        if not name or Path(name).anchor or name.startswith('复制记录') or any(p.startswith('.') for p in re.split(r'[/\\]', name)):
            raise ValueError('请输入有效的相册目录')
        album = app.safe_path(name)
    with ExitStack() as stack:
        if op not in ('move','rename'):
            if app.TRASH.resolve() != app.TRASH or not tr.ordinary(app.TRASH, True):
                raise Conflict(ids, ids)
            stack.enter_context(tr.exclusive(app.TRASH))
        plan, targets, bad = [], {}, set()
        duplicate_names = set()
        for key in ids:
            try:
                entry = Entry(app, op, key, expected[key], album)
                if entry.dest in targets:
                    bad.update([key, targets[entry.dest]])
                    if op == "move":
                        duplicate_names.add(entry.dest.name)
                targets[entry.dest] = key
                plan.append(entry)
            except (ValueError, OSError, KeyError, TypeError, RuntimeError, AttributeError):
                bad.add(key)
        # No directory creation, move or fingerprint publication during preflight.
        for entry in plan:
            try:
                entry.prepare(stack)
            except (ValueError, OSError, RuntimeError):
                bad.add(entry.key)
        if bad:
            if duplicate_names:
                examples = "、".join(sorted(duplicate_names)[:3])
                more = f"等 {len(duplicate_names)} 个文件名" if len(duplicate_names) > 3 else ""
                reason = f"所选文件中有重名（{examples}{more}），本批未移动。请先改名或分开移动"
                raise Conflict(sorted(bad), ids, reason=reason)
            raise Conflict(sorted(bad), ids)
        try:
            for entry in plan:
                entry.execute(app)
            for entry in plan:
                entry.finish()
            # Keep the file pins and rollback plan alive until metadata commits.
            if on_finish is not None:
                on_finish()
        except Exception as error:
            failed = entry.key
            incomplete = []
            for part in reversed(plan):
                try:
                    part.rollback()
                except Exception:
                    incomplete.append(part.key)
                    # If returning it would overwrite another file, retain its
                    # trash metadata and fingerprint rather than lose the record.
                    if part.op == 'delete' and part.pin.path == part.dest:
                        try:
                            part.pin.verify()
                            tr.record_digest(part.root, part.rid, part.digest)
                        except Exception:
                            pass
            completed = [part.key for part in plan if part.pin.path != part.source]
            reason = '执行期间发生冲突，已撤回本批变更'
            if incomplete:
                reason = f'执行期间发生冲突，{len(incomplete)} 项无法安全回滚，请核对原位置和回收站'
            exc = Conflict([failed], ids, completed, reason)
            exc.result['rollbackFailed'] = incomplete
            raise exc from error
    return [part.key for part in plan if part.dest != part.source]
