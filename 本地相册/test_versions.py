"""Windows only. Run standalone, with generated files, a loopback server and no devices."""
import hashlib
import importlib.util
import test_support
import json
import os
from pathlib import Path
import sys
import tempfile
import threading
from types import SimpleNamespace
import unittest
from unittest.mock import patch
import urllib.error
import urllib.request

from PIL import Image
import album_batch as batch
import file_versions as fv
import trash_cleanup as tr


def request(rows, restore=False, **extras):
    keys = ('trashId', 'trashVersion') if restore else ('id', 'version')
    versions = {r[keys[0]]: r[keys[1]] for r in rows}
    return dict(ids=list(versions), versions=versions, **extras)


@unittest.skipUnless(os.name == 'nt', 'Windows file handles')
class BatchTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.base = Path(temp.name).resolve()
        root = self.base/'media'
        self.album = root/'A'
        self.album.mkdir(parents=True)
        env = patch.dict(os.environ, ALBUM_ROOT=str(root), ALBUM_DATA=str(self.base/'data'),
                         LOCALAPPDATA=str(self.base))
        env.start()
        self.addCleanup(env.stop)
        spec = importlib.util.spec_from_file_location('gallery', Path(__file__).with_name('app.py'))
        app = self.app = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(app)
        self.assertEqual(app.ROOT, root)
        self.assertEqual(app.DATA.parent, self.base)
        self.a, self.b = (self.album/name for name in ('a.bmp', 'b.bmp'))
        self.ns = 1700000000100000000
        for path in (self.a, self.b):
            self.write(path, 'red', self.ns)
        app.scan()
        self.ctx = app.batch_context()
        self.rows = sorted(app.INDEX.values(), key=lambda x: x['name'])
        self.assertEqual(len(self.rows), 2)
        self.ids = [r['id'] for r in self.rows]
        self.body = request(self.rows, album='B')

    def write(self, path, color, ns):
        Image.new('RGB', (48, 32), color).save(path, format='BMP')
        os.utime(path, ns=(ns, ns))

    def replace(self, path):
        temp = path.with_suffix('.new')
        self.write(temp, 'blue', self.ns)
        temp.replace(path)

    def snapshot(self):
        return {p.relative_to(self.base): p.read_bytes()
                for directory in (self.app.ROOT, self.app.TRASH, self.app.DATA/'已删除指纹')
                for p in directory.rglob('*') if p.is_file()}

    def blocked(self, op='delete', body=None, count=1):
        body = body or self.body
        before = self.snapshot()
        with self.assertRaises(fv.Conflict) as ex:
            batch.run(self.ctx, op, body)
        r = ex.exception.result
        self.assertEqual(len(r['conflicts']), count)
        self.assertEqual((r['completed'], r['remaining']), ([], body['ids']))
        self.assertIn('重新选择', r['error'])
        self.assertEqual(self.snapshot(), before)
        return r

    def test_rename_safe_and_stable(self):
        origin = self.a.read_bytes()
        batch.run(self.ctx, 'rename', request(self.rows[:1], stem='新名字 Summer.01'))
        self.assertFalse(self.a.exists())
        self.assertEqual((self.album/'新名字 Summer.01.bmp').read_bytes(), origin)
        self.app.scan()
        self.assertEqual(self.app.INDEX[self.ids[0]]['name'], '新名字 Summer.01.bmp')

    def test_invalid_rename_never_moves(self):
        for name in ('', '.dir', '..', 'a/', 'CON', 'b', 'A', 'x.', 'a:b', 'x*', 'x\\y', 'x '):
            with self.subTest(name=name), self.assertRaises((ValueError, fv.Conflict)):
                batch.run(self.ctx, 'rename', request(self.rows[:1], stem=name))
        with self.assertRaises(ValueError):
            batch.run(self.ctx, 'rename', request(self.rows, stem='group'))
        self.assertTrue(self.a.exists() and self.b.exists())
        self.replace(self.a)
        with self.assertRaises(fv.Conflict):
            batch.run(self.ctx, 'rename', request(self.rows[:1], stem='after'))
        self.assertFalse((self.album/'after.bmp').exists())

    def test_size_changed_whole_batch(self):
        self.b.write_bytes(b'changed')
        for op in ('move', 'delete'):
            self.blocked(op)
        self.assertFalse((self.app.ROOT/'B').exists())
        self.assertFalse(list(self.app.TRASH.iterdir()))

    def test_same_second_same_size_new_mtime_ns(self):
        a = self.b.stat()
        self.write(self.b, 'blue', self.ns+100000000)
        b = self.b.stat()
        self.assertEqual((a.st_size, int(a.st_mtime)), (b.st_size, int(b.st_mtime)))
        self.assertNotEqual(a.st_mtime_ns, b.st_mtime_ns)
        self.blocked()

    def test_same_size_same_mtime_other_file_then_rescan(self):
        a = self.b.stat()
        self.replace(self.b)
        b = self.b.stat()
        self.assertEqual((a.st_size, a.st_mtime_ns), (b.st_size, b.st_mtime_ns))
        self.assertNotEqual(a.st_ino, b.st_ino)
        self.blocked('move')
        self.app.scan()
        self.assertNotIn(self.ids[1],self.app.INDEX)
        replacement=next(x for x in self.app.INDEX.values() if x['name']=='b.bmp')
        self.assertNotEqual(self.rows[1]['version'],replacement['version'])
        self.blocked('delete')

    def test_busy_cached_source_cannot_use_previous_preview(self):
        key = self.ids[1]
        self.app.thumbnail(key)
        with self.b.open('ab'), self.assertRaises(OSError):
            self.app.thumbnail(key)

    def test_missing_and_busy(self):
        with self.b.open('ab'):
            self.blocked('move')
        self.b.unlink()
        self.blocked()
        self.a.unlink()
        self.blocked(count=2)

    def test_duplicate_and_same_destinations(self):
        with self.assertRaises(fv.Conflict):
            batch.run(self.ctx, 'delete', dict(self.body, ids=[self.ids[0]]*2))
        other = self.app.ROOT/'C'
        other.mkdir()
        (other/self.a.name).write_bytes(self.a.read_bytes())
        self.app.scan()
        result = self.blocked('move',request(list(self.app.INDEX.values()),album='B'),2)
        self.assertIn('本批未移动', result['error'])
        self.assertIn(self.a.name, result['error'])
        self.assertFalse((self.app.ROOT/'B').exists())

    def test_no_version_no_write(self):
        for op in ('move','delete','restore'):
            r = self.blocked(op, dict(ids=self.ids, album='B'), 2)
            self.assertIn('升级', r['error'])
        self.blocked(body=dict(ids=self.ids, versions={self.ids[0]: self.rows[0]['version']}))

    def test_source_held_through_execute_and_no_move_hash(self):
        execute = batch.Entry.execute
        def attempt(entry, ctx):
            if entry.key == self.ids[0]:
                with self.assertRaises(OSError):
                    self.b.write_bytes(b'forbidden')
                with self.assertRaises(OSError):
                    self.b.unlink()
            execute(entry, ctx)
        with patch.object(batch.Entry, 'execute', attempt), patch.object(fv.Pin, 'digest', side_effect=AssertionError):
            batch.run(self.ctx, 'move', self.body)
        self.assertEqual(len(list((self.app.ROOT/'B').iterdir())), 2)

    def test_late_target_no_clobber(self):
        original = fv.Pin.rename
        def race(pin, dest):
            if pin.key == self.ids[1]:
                dest.write_bytes(b'new target')
            original(pin, dest)
        with patch.object(fv.Pin, 'rename', race), self.assertRaises(fv.Conflict) as ex:
            batch.run(self.ctx, 'move', self.body)
        self.assertTrue(self.a.exists() and self.b.exists())
        self.assertEqual((self.app.ROOT/'B'/'b.bmp').read_bytes(), b'new target')
        self.assertEqual(ex.exception.result['completed'], [])

    def test_late_failure_no_safe_rollback(self):
        original = fv.Pin.rename
        def race(pin, dest):
            if pin.key == self.ids[1]:
                self.a.write_bytes(b'occupied')
                raise OSError()
            original(pin, dest)
        with patch.object(fv.Pin, 'rename', race), self.assertRaises(fv.Conflict) as ex:
            batch.run(self.ctx, 'delete', self.body)
        r = ex.exception.result
        self.assertEqual((r['completed'], r['remaining'], r['rollbackFailed']),
                         (self.ids[:1], self.ids[1:], self.ids[:1]))
        self.assertEqual(self.a.read_bytes(), b'occupied')
        self.assertTrue(self.b.exists())
        saved, = batch.trash_entries(self.app.TRASH)
        self.assertEqual(saved['id'], self.ids[0])
        self.assertEqual(len(list(tr.marker_dir(self.app.TRASH).glob('*.skip'))), 1)

    def test_delete_rollback_markers(self):
        publish = tr.record_digest
        def fail(root, rid, h):
            if any(tr.marker_dir(root).glob('*.skip')):
                raise OSError()
            return publish(root, rid, h)
        with patch.object(tr, 'record_digest', fail):
            self.assertFalse(self.blocked()['rollbackFailed'])

    def trashed(self):
        batch.run(self.ctx, 'delete', self.body)
        rows = batch.trash_entries(self.app.TRASH)
        self.assertEqual(len(rows), 2)
        return request(rows, restore=True)

    def test_purge_confirmed_subset_preserves_other_entry(self):
        body = self.trashed()
        rows = batch.trash_entries(self.app.TRASH)
        for row in rows:
            meta = self.app.TRASH/row['trashId']/'记录.json'
            self.assertAlmostEqual(row['expiresAt'], meta.stat().st_mtime + tr.KEEP, delta=2)
        with self.assertRaises(ValueError):
            batch.purge(self.app.TRASH, body)
        body = request(rows[:1], restore=True, confirm='purge-selected')
        self.assertEqual(batch.purge(self.app.TRASH, body), body['ids'])
        self.assertTrue(batch._markers(self.app.TRASH, body['ids'][0]))
        self.assertEqual(batch.trash_entries(self.app.TRASH), rows[1:])
        batch.run(self.ctx, 'restore', request(rows[1:], restore=True))

    def test_purge_preflight_aborts_whole_batch(self):
        body = dict(self.trashed(), confirm='purge-selected')
        root = self.app.TRASH
        last = root/body['ids'][-1]
        (last/'extra').write_bytes(b'test')
        with self.assertRaises(batch.Conflict):
            batch.purge(root, body)
        (last/'extra').unlink()
        self.replace(last/'原文件')
        with self.assertRaises(batch.Conflict):
            batch.purge(root, body)
        # Changed versions are hidden by listing, so verify both files directly.
        for rid in body['ids']:
            self.assertTrue((root/rid/'原文件').is_file())
            self.assertTrue((root/rid/'记录.json').is_file())
        self.assertEqual([r['trashId'] for r in batch.trash_entries(root)], body['ids'][:1])

    def test_purge_undo_mark_then_retry_batch(self):
        body = dict(self.trashed(), confirm='purge-selected')
        root = self.app.TRASH
        calls = []
        mark = batch.Pin.pending_delete
        def fail(pin, enabled):
            if enabled:
                calls.append(pin)
                if len(calls) == 4:
                    raise OSError('busy')
            return mark(pin, enabled)
        with patch.object(batch.Pin, 'pending_delete', fail):
            with self.assertRaises(batch.Conflict):
                batch.purge(root, body)
        self.assertEqual(len(calls), 4)
        self.assertEqual(len(batch.trash_entries(root)), 2)
        self.assertEqual(batch.purge(root, body), body['ids'])
        self.assertEqual(batch.trash_entries(root), [])

    def test_trash_retains_manually_protected_photo_without_scanner_hints(self):
        self.rows[0]['notes'] = {'category': '证件'}
        self.trashed()
        rows = sorted(self.app.trash_rows(), key=lambda row: row['name'])
        self.assertEqual([row['document'] for row in rows], [True, False])

    def test_trash_preview_is_read_only_and_preserves_document_flags(self):
        import io
        app = self.app
        flags = app.DATA/'证件保护.json'
        flags.write_text(json.dumps({app.catalog.tag(self.rows[0]): 1}), 'utf8')
        body = self.trashed()
        flags.unlink()
        rows = sorted(app.trash_rows(), key=lambda x: x['name'])
        self.assertEqual([row['document'] for row in rows], [True, False])
        rid = rows[0]['trashId']
        ticket = body['versions'][rid]
        before = {f:f.read_bytes() for f in app.TRASH.rglob('*') if f.is_file()}
        for large in (False, True):
            data = app.trash_preview(rid, ticket, large)
            with Image.open(io.BytesIO(data)) as preview:
                self.assertEqual(preview.size, (48,32))
                self.assertGreater(preview.getpixel((0,0))[0], 240)
        self.assertEqual(before, {f:f.read_bytes() for f in app.TRASH.rglob('*') if f.is_file()})
        for bad, version in [(rid, None), (rid, 'stale'), ('../'+rid, ticket)]:
            with self.assertRaises(ValueError):
                app.trash_preview(bad, version, False)
        batch.run(self.ctx, 'restore', body)
        self.assertTrue(self.a.exists() and self.b.exists())
        self.assertEqual(app.trash_rows(), [])
        with self.assertRaises((ValueError,OSError)):
            app.trash_preview(rid, ticket, True)

    def test_purge_endpoint_requires_token_and_confirmation(self):
        app = self.app
        body = self.trashed()
        server = app.ThreadingHTTPServer(('127.0.0.1', 0), app.Handler)
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        threading.Thread(target=server.serve_forever, kwargs=dict(poll_interval=.01), daemon=True).start()
        url = f'http://127.0.0.1:{server.server_port}/api/purge'
        def call(payload, token):
            req = urllib.request.Request(url, json.dumps(payload).encode(),
                {'X-Album-Token': token, 'Content-Type': 'application/json'})
            try:
                with urllib.request.urlopen(req, timeout=5) as reply:
                    return reply.status, json.load(reply)
            except urllib.error.HTTPError as err:
                return err.code, None
        confirmed = dict(body, confirm='purge-selected')
        self.assertEqual(call(confirmed, 'invalid')[0], 400)
        self.assertEqual(call(body, app.TOKEN)[0], 400)
        self.assertEqual(call(dict(confirmed, versions={}), app.TOKEN)[0], 409)
        self.assertEqual(len(app.trash_rows()), 2)
        self.assertEqual(call(confirmed, app.TOKEN), (200, dict(ok=True, completed=body['ids'])))
        self.assertEqual(app.trash_rows(), [])
        self.assertEqual(call(confirmed, app.TOKEN)[0], 409)

    def test_trash_preview_http(self):
        app = self.app
        body = self.trashed()
        rid = body['ids'][0]
        server = app.ThreadingHTTPServer(('127.0.0.1', 0), app.Handler)
        self.addCleanup(server.server_close)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.shutdown)
        origin = f'http://127.0.0.1:{server.server_port}'
        for prefix in ['/thumb/trash-', '/trash-preview/']:
            url = origin + prefix + rid + '?v=' + body['versions'][rid]
            with self.assertRaises(urllib.error.HTTPError) as denied:
                urllib.request.urlopen(url, timeout=5)
            self.assertEqual(denied.exception.code,403)
            with urllib.request.urlopen(urllib.request.Request(url, headers={'Origin':origin}), timeout=5) as r:
                self.assertEqual(r.headers['Cache-Control'], 'no-store')
                self.assertEqual(r.headers['Content-Type'], 'image/jpeg')
                self.assertTrue(r.read().startswith(bytes.fromhex('ffd8')))
        self.replace(app.TRASH/rid/'原文件')
        with self.assertRaises(ValueError):
            app.trash_preview(rid, body['versions'][rid], True)

    def test_restore_target_collision_and_stale_source(self):
        body = self.trashed()
        self.b.write_bytes(b'new')
        self.blocked('restore', body)
        self.b.unlink()
        self.replace(self.app.TRASH/body['ids'][0]/'原文件')
        self.blocked('restore', body)

    def test_restore_marker_rollback(self):
        body = self.trashed()
        forget = tr.forget
        def fail(root, rid):
            if rid == body['ids'][1]:
                raise OSError()
            forget(root, rid)
        with patch.object(tr, 'forget', fail):
            self.assertFalse(self.blocked('restore', body)['rollbackFailed'])
        batch.run(self.ctx, 'restore', body)
        self.assertFalse(any(tr.marker_dir(self.app.TRASH).glob('*.skip')))

    def test_person_edits_reject_stale_selection(self):
        with patch.object(self.app.people,'correct',return_value={}) as correct, \
             patch.object(self.app.people,'add_sample',return_value={}) as sample:
            self.app.person_change('/api/person-correct', self.body)
            self.assertEqual(correct.call_count, 1)
            self.replace(self.b)
            for path, arg in [('correct', self.body), ('correct',dict(self.body,addTo=['group'])),
                              ('sample',dict(self.body,id=self.ids[1])), ('sample',dict(id=self.ids[1]))]:
                with self.assertRaises(fv.Conflict):
                    self.app.person_change('/api/person-'+path, arg)
            self.assertEqual(correct.call_count, 1)
            sample.assert_not_called()

    def test_play_only_the_local_guide(self):
        movie = self.base / '使用教程' / '时光相册新版演示.mp4'
        movie.parent.mkdir()
        with patch.object(self.app, 'GUIDE_MOVIE', movie), patch.object(os, 'startfile') as player:
            self.assertFalse(self.app.guide_available())
            with self.assertRaises(ValueError):
                self.app.play_guide()
            player.assert_not_called()
            movie.write_bytes(b'test')
            self.assertTrue(self.app.guide_available())
            self.assertEqual(self.app.play_guide(), {'ok': True})
            player.assert_called_once_with(str(movie))
            player.side_effect = OSError('no handler')
            with self.assertRaisesRegex(ValueError, '默认播放器'):
                self.app.play_guide()

    def test_favorite_identity_and_atomic_change(self):
        request_all = dict(self.body, value=True)
        prior = self.snapshot()
        self.app.set_favorites(request_all)
        self.assertEqual(self.snapshot(), prior)
        self.assertCountEqual(self.app.favorite_ids(), self.ids)
        rev = self.app.REVISION
        self.app.set_favorites(request_all)
        self.assertEqual(self.app.REVISION, rev)
        self.replace(self.b)
        with self.assertRaises(fv.Conflict):
            self.app.set_favorites(dict(request_all, value=False))
        self.assertCountEqual(self.app.favorite_ids(), self.ids)
        self.a.rename(self.album/'renamed.bmp')
        self.app.scan()
        self.assertEqual([self.app.item(k)['name'] for k in self.app.favorite_ids()], ['renamed.bmp'])

    def test_favorite_bad_data_and_missing_version(self):
        with self.assertRaises(fv.Conflict):
            self.app.set_favorites(dict(ids=self.ids, value=True))
        with self.assertRaises(ValueError):
            self.app.set_favorites(dict(self.body, value='false'))
        file = self.app.DATA/'个人收藏.json'
        file.write_bytes(b'bad')
        self.assertEqual(self.app.favorite_ids(), [])
        with self.assertRaises(ValueError):
            self.app.set_favorites(dict(self.body, value=True))
        self.assertEqual(file.read_bytes(), b'bad')

    def test_http_rename_retains_favorite(self):
        app = self.app
        server = app.ThreadingHTTPServer(('127.0.0.1', 0), app.Handler)
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        threading.Thread(target=server.serve_forever, kwargs=dict(poll_interval=.01),daemon=True).start()
        def call(path, body=None):
            req = urllib.request.Request('http://127.0.0.1:'+str(server.server_port)+path,
                    None if body is None else json.dumps(body).encode(),
                    {'X-Album-Token': app.TOKEN, 'Content-Type': 'application/json'})
            try:
                with urllib.request.urlopen(req, timeout=5) as r:
                    return r.status, r.read(), r.headers
            except urllib.error.HTTPError as e:
                return e.code, e.read(), e.headers
        body = request(self.rows[:1],stem='海岸 01')
        self.assertEqual(call('/api/favorites', dict(body,value=True))[0],200)
        self.assertEqual(call('/api/rename', dict(body,stem='b'))[0],409)
        self.assertEqual(call('/api/rename', dict(body,versions={}))[0],409)
        self.assertEqual(call('/api/rename', body)[0],200)
        self.assertEqual(self.app.item(self.ids[0])['name'],'海岸 01.bmp')
        self.assertIn(self.ids[0],json.loads(call('/api/library')[1])['favorites'])

    def test_http_versions_thumbnails_and_legacy(self):
        app = self.app
        server = app.ThreadingHTTPServer(('127.0.0.1', 0), app.Handler)
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        threading.Thread(target=server.serve_forever, kwargs=dict(poll_interval=.01),daemon=True).start()
        def call(path, body=None):
            req = urllib.request.Request('http://127.0.0.1:'+str(server.server_port)+path,
                    None if body is None else json.dumps(body).encode(),
                    {'X-Album-Token': app.TOKEN, 'Content-Type': 'application/json'})
            try:
                with urllib.request.urlopen(req, timeout=5) as r:
                    return r.status, r.read(), r.headers
            except urllib.error.HTTPError as e:
                return e.code, e.read(), e.headers
        key = self.ids[1]
        for value in (True, False):
            code, result, _ = call('/api/favorites',dict(self.body,value=value))
            self.assertEqual(code,200)
            self.assertEqual(json.loads(result)['value'],value)
            self.assertCountEqual(json.loads(call('/api/library')[1])['favorites'],self.ids if value else [])
        self.assertEqual(call('/api/favorites',dict(ids=self.ids,value=True))[0],409)
        url = '/thumb/'+key
        self.assertGreaterEqual(call('/compare/'+key)[0],400)
        self.assertGreaterEqual(call('/compare/'+key+'?v=old')[0],400)
        code, photo, headers = call('/compare/'+key+'?v='+self.rows[1]['version'])
        self.assertEqual(code, 200)
        self.assertTrue(photo.startswith(b'\xff\xd8'))
        self.assertEqual(headers['Cache-Control'], 'no-store')
        import sqlite3, struct
        from contextlib import closing
        db_path = self.base/'visual.sqlite'
        with closing(sqlite3.connect(db_path)) as db, db:
            db.execute('create table photos(path text primary key,size integer,mtime real,vec blob)')
            for r in self.rows:
                db.execute('insert into photos values(?,?,?,?)',
                           (r['path'],r['size'],r['mtime'],struct.pack('ff', .8, .1)))
        with patch.object(app.visual_search,'DB',db_path):
            stamp = app.item(key)['version']
            code, result, _ = call('/api/similar', dict(id=key,version=stamp))
            self.assertEqual(code,200)
            self.assertEqual(json.loads(result)['matches'],
                             [dict(id=self.ids[0],version=self.rows[0]['version'])])
            self.assertEqual(call('/api/similar',dict(id=key,version='old'))[0],400)
        old = url+'?v='+app.item(key)['version']
        code, red, headers = call(old)
        self.assertEqual(code, 200)
        self.assertIn('no-cache', headers['Cache-Control'])
        self.assertEqual(call(url)[1], red)
        status, result, _ = call('/api/delete', dict(ids=self.ids))
        self.assertEqual(status, 409)
        self.assertIn('升级', json.loads(result)['error'])
        self.replace(self.b)
        self.assertNotEqual(call(old)[0], 200)
        app.scan()
        self.assertNotEqual(call(old)[0], 200)
        status, result, _ = call('/api/delete', self.body)
        self.assertEqual(status, 409)
        self.assertEqual(json.loads(result)['conflicts'], [key])
        self.assertTrue(self.a.exists() and self.b.exists())
        self.assertNotIn(key,app.INDEX)
        key=next(k for k,x in app.INDEX.items() if x['name']=='b.bmp')
        url='/thumb/'+key
        current = url+'?v='+app.item(key)['version']
        self.assertNotEqual(current, old)
        self.assertNotEqual(call(current)[1], red)
        self.assertEqual(call(current)[0], 200)
        self.assertEqual(len(list((app.DATA/'缩略图').glob('*.jpg'))), 2)
        self.assertNotEqual(call(url+'?v=unknown')[0], 200)

    def test_review_cover_is_exact_or_absent(self):
        import cross_review as c
        key = self.ids[0]
        old = self.app.thumbnail(key)
        self.replace(self.a)
        self.app.scan()
        self.assertNotIn(key,self.app.INDEX)
        key=next(k for k,x in self.app.INDEX.items() if x['name']=='a.bmp')
        fresh = self.app.thumbnail(key)
        self.assertNotEqual(old, fresh)
        usb = self.base/'usb'
        usb.mkdir()
        (usb/self.a.name).write_bytes(self.a.read_bytes())
        h = hashlib.sha256(self.a.read_bytes()).hexdigest()
        (self.base/'传输记录.jsonl').write_text(json.dumps([self.a.name,h]),'utf8')
        batch.run(self.ctx,'delete',request([self.app.item(key)]))
        self.app.scan()
        with patch.multiple(c.disk, STATE=self.base, locate=lambda:usb, device=lambda _:None):
            row, = c.handle(self.app.TRASH, dict(action='scan'))['items']
            self.assertEqual(c.image(self.app.TRASH,row['key'],row['version']),fresh)
            with self.assertRaises(ValueError):
                c.image(self.app.TRASH,row['key'],'bad')
            fresh.unlink()
            row, = c.handle(self.app.TRASH, dict(action='scan'))['items']
            self.assertFalse(row['thumb'])
            self.assertTrue(old.is_file())


    def test_cleanup_keeps_changed_original(self):
        self.trashed()
        records = batch.trash_entries(self.app.TRASH)
        changed = self.app.TRASH/records[0]['trashId']/'原文件'
        self.replace(changed)
        self.assertEqual(tr.sweep(self.app.TRASH, float('inf')), 1)
        self.assertTrue(changed.is_file())
        self.assertEqual(len(list(tr.marker_dir(self.app.TRASH).glob('*.skip'))), 2)

    def test_legacy_trash_has_no_versioned_cover_and_can_restore(self):
        self.trashed()
        for file in self.app.TRASH.glob('*/记录.json'):
            record = json.loads(file.read_text('utf8'))
            del record['version']
            file.write_text(json.dumps(record), 'utf8')
        rows = batch.trash_entries(self.app.TRASH)
        self.assertEqual(len(rows), 2)
        batch.run(self.ctx, 'restore', request(rows, restore=True))
        self.assertTrue(self.a.exists() and self.b.exists())

    def test_phone_contract_without_server_state_or_credentials(self):
        import io
        import time
        import zipfile
        source = Path(__file__).resolve().parent/'手机端'
        with patch.dict(sys.modules, app=self.app), patch.object(sys, 'path', [str(source)]+sys.path):
            for name in ('bridge','previews','audit','compact','documents'):
                sys.modules.pop(name,None)
            import bridge
            self.assertEqual(bridge.STATE.parent, self.base)
            original = bridge.index()
            self.assertEqual(len(original), 2)
            row = next(x for x in original if x['id']==self.ids[0])
            rowkey = row['tag']+'-'+row['version']
            # Do not initialize State, start a listener, generate keys or open a device file.
            state = SimpleNamespace(catalog=([row], {row['tag']:row}), tokens=[bridge.digest('mock')],
                                    audit=bridge.Audit())
            handler = object.__new__(bridge.Handler)
            handler.server = SimpleNamespace(state=state)
            handler.headers = {'Authorization':'Bearer mock'}
            handler.reply = lambda body=None,mime=None,status=200: (status,body)
            def get(path):
                handler.path = path
                return handler.do_GET()
            self.assertEqual(get('/catalog'),(200,[row]))
            state.search_lock = threading.Lock()
            sample = dict(source=row['id'],version=row['version'],matches=[])
            with patch.object(self.app,'similar',return_value=sample) as search:
                self.assertIn('error',get('/similar/'+row['tag'])[1])
                self.assertIn('error',get('/similar/'+rowkey+'0')[1])
                self.assertEqual(get('/similar/'+rowkey),(200,sample))
                search.assert_called_once_with(row['id'],row['version'])
                state.sync_job='test'
                self.assertEqual(get('/similar/'+rowkey)[0],404)
                state.sync_job=None
                with patch.dict(handler.headers,Authorization=''):
                    self.assertEqual(get('/similar/'+rowkey)[0],401)
            self.assertEqual(get('/verify/start')[0],426)
            self.assertEqual(get('/verify/confirm/old')[0],426)
            self.assertEqual(get('/batch/'+row['tag'])[0],200)
            code, blob = get('/batch/'+rowkey)
            self.assertEqual(code,200)
            self.assertEqual(zipfile.ZipFile(io.BytesIO(blob)).namelist(),[rowkey])
            self.assertNotEqual(get('/batch/'+rowkey+'0')[0],200)
            _, job = get('/verify/start-v2')
            for _ in range(100):
                _, snapshot = get('/verify/'+job['key'])
                if snapshot['result'] is not None:
                    break
                time.sleep(.01)
            self.assertEqual(snapshot['result'][rowkey],hashlib.sha256(self.a.read_bytes()).hexdigest())
            prefix = '/verify/confirm/'+job['key']+'/'
            self.assertFalse(get(prefix+'bad')[1]['ok'])
            self.assertTrue(get(prefix+job['version'])[1]['ok'])
            self.replace(self.a)
            self.assertFalse(get(prefix+job['version'])[1]['ok'])
            self.assertEqual(get('/media/'+rowkey)[0],409)
            self.app.scan()
            current = next(x for x in bridge.index() if x['name']==row['name'])
            self.assertNotEqual(row['id'],current['id'])
            self.assertNotEqual(row['tag'],current['tag'])
            self.assertNotEqual(row['version'],current['version'])
            state.sync_job = 'mock'
            state.review = {}
            state.review_version = job['version']
            state.valid = lambda:True
            prefix = '/sync/mock/'
            self.assertEqual(get(prefix+'check')[0],426)
            self.assertEqual(get(prefix+'review')[0],426)
            version = get(prefix+'review-v2')[1]['version']
            self.assertFalse(get(prefix+'check/wrong')[1]['ok'])
            self.assertTrue(get(prefix+'check/'+version)[1]['ok'])
            state.valid = lambda:False
            self.assertFalse(get(prefix+'check/'+version)[1]['ok'])
            self.assertNotEqual(get(prefix+'submitted')[0],200)


if __name__ == '__main__':
    unittest.main(verbosity=2)
