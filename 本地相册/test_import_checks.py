"""Only staged temporary files and mock MediaStore responses."""
from contextlib import nullcontext
import hashlib
import json
import os
from pathlib import Path
import runpy
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch
import file_versions as fv
from import_checks import CopyIndex


def digest(data):
    return hashlib.sha256(data).hexdigest()


class CopyTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name).resolve()
        self.file = self.root/'a.jpg'
        self.file.write_bytes(b'first')
        self.index = CopyIndex(self.root, [(self.file,self.file.stat())])

    def test_cache_requires_both_versions(self):
        key = digest(b'first')
        p, version = self.index.find(5,key)
        record = self.index.record(p,key,120,version)
        self.assertTrue(self.index.unchanged(record,120,5))
        self.assertFalse(self.index.unchanged(record,121,5))
        self.assertFalse(self.index.unchanged(record,None,5))
        self.assertFalse(self.index.unchanged(dict(record,version=None),120,5))
        self.assertFalse(self.index.unchanged(dict(record,target='../outside'),120,5))
        old = self.file.stat()
        replacement = self.root/'tmp'
        replacement.write_bytes(b'other')
        os.utime(replacement,ns=(old.st_atime_ns,old.st_mtime_ns))
        replacement.replace(self.file)
        self.assertFalse(self.index.unchanged(record,120,5))
        self.assertEqual(self.index.find(5,key),(None,None))
        with self.assertRaises(ValueError):
            self.index.record(p,key,120,version)

    def test_reuse_digest_only_within_same_run(self):
        original = fv.Pin.digest
        with patch.object(fv.Pin,'digest',autospec=True,side_effect=original) as reader:
            for i in range(20):
                self.assertEqual(self.index.find(5,digest(b'other')),(None,None))
            reader.assert_called_once()
            self.assertEqual(self.index.find(5,digest(b'first'))[0],self.file)

    def test_staged_file_is_checked_before_and_after_rename(self):
        tmp = self.root/'staging'
        tmp.write_bytes(b'other')
        dst = self.root/'b.jpg'
        with self.assertRaises(IOError):
            self.index.check_download(tmp,dst,5,digest(b'first'))
        key = digest(b'other')
        version = self.index.check_download(tmp,dst,5,key)
        tmp.rename(dst)
        record = self.index.record(dst,key,32,version,added=True)
        self.assertTrue(self.index.unchanged(record,32,5))
        self.assertEqual(self.index.find(5,key)[0],dst)

    def test_mock_transfer_duplicate_replacement_and_legacy_provider(self):
        root = self.root
        lib = root/'mock'
        state = root/'data'
        lib.mkdir()
        (state/'手机导入').mkdir(parents=True)
        def files():
            for p in lib.glob('*.jpg'):
                yield p,p.stat()
        def save(p,data):
            p.write_text(json.dumps(data),'utf8')
        app = SimpleNamespace(ROOT=root, PHONE='mock', DATA=state, TRASH=state/'trash',
                              EXTS={'.jpg'},media_files=files)
        trash = SimpleNamespace(backfill=lambda _:None,marker_dir=lambda p:p,
                                blocked=lambda *args:False,exclusive=lambda _:nullcontext())
        modules = dict(app=app,bridge=SimpleNamespace(),documents=SimpleNamespace(),
                       相册备份=SimpleNamespace(save=save,STATE=state),trash_cleanup=trash)
        old = sys.path.copy()
        self.addCleanup(setattr,sys,'path',old)
        with patch.dict(sys.modules,modules):
            f = Path(__file__).with_name('一键同步.py')
            run = runpy.run_path(str(f))['transfer']
            content, generation = b'first', 101
            reads = []
            def remote(*args,**kw):
                cmd = args[1]
                if args[0]=='pull':
                    assert args[-1] == 'copy.bin'
                    (Path(kw['cwd'])/args[-1]).write_bytes(content)
                    return ''
                if cmd.startswith('sha256sum '):
                    reads.append(content)
                    return digest(content)
                if 'video/media' in cmd:return 'No result found.'
                if generation is None and 'generation_modified' in cmd:return 'Unsupported column'
                gen = '' if generation is None else f'generation_modified={generation}, '
                return ('Row: 0 _id=1, _size=5, date_modified=2, is_pending=0, is_trashed=0, '
                        +gen+'_data=/storage/emulated/0/a.jpg')
            with patch.dict(run.__globals__,adb=remote):
                self.assertEqual(run()[:3],(1,0,0))
                self.assertEqual(run()[:3],(0,1,0))
                self.assertEqual(len(reads),1)
                content, generation = b'other', 102
                self.assertEqual(run()[:3],(1,0,0))
                self.assertEqual((lib/'a.jpg').read_bytes(),b'first')
                self.assertEqual((lib/'a (导入 2).jpg').read_bytes(),b'other')
                generation = None
                self.assertEqual(run()[:3],(0,1,0))
                self.assertEqual(len(reads),3)


if __name__ == '__main__':
    unittest.main()
