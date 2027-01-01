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

    def test_identical_media_store_row_on_another_phone(self):
        self._mock_transfer(change_phone=True)

    def test_mock_transfer_duplicate_replacement_and_legacy_provider(self):
        self._mock_transfer(change_phone=False)

    def _mock_transfer(self,change_phone):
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
            with patch.dict(run.__globals__,adb=remote,SERIAL=SERIAL):
                self.assertEqual(run()[:3],(1,0,0))
                self.assertEqual(run()[:3],(0,1,0))
                self.assertEqual(len(reads),1)
                if change_phone:
                    run.__globals__['SERIAL']='other-phone'
                content, generation = b'other', 101 if change_phone else 102
                self.assertEqual(run()[:3],(1,0,0))
                self.assertEqual((lib/'a.jpg').read_bytes(),b'first')
                self.assertEqual((lib/'a (导入 2).jpg').read_bytes(),b'other')
                if change_phone:return
                generation = None
                self.assertEqual(run()[:3],(0,1,0))
                self.assertEqual(len(reads),3)



class SyncBackup(unittest.TestCase):
    def test_only_skip_unconfigured_backup(self):
        import 相册备份 as disk
        with tempfile.TemporaryDirectory() as folder:
            state = Path(folder) / 'backup'
            with patch.object(disk, 'STATE', state):
                self.assertIn('未设置', disk.backup_after_sync())
                self.assertFalse(state.exists())
                state.mkdir()
                self.assertIn('未设置', disk.backup_after_sync())
                (state/'快照编号').touch()
                with self.assertRaisesRegex(ValueError, '未登记'):
                    disk.backup_after_sync()
                with patch.object(disk, 'backup', return_value='待备份 1 项') as run:
                    self.assertEqual(disk.backup_after_sync(), '待备份 1 项')
                    run.assert_called_once_with()


SERIAL = 'demo-usb'
MODEL = 'DemoModel'


class DeviceGuard(unittest.TestCase):
    def register_fixture(self):
        import import_checks as ic
        key = ic.device_key(SERIAL)
        ic.REGISTRY.write_text(json.dumps(dict(devices={key: MODEL}, active=key)), encoding='utf8')

    def test_initially_no_device_is_trusted(self):
        import import_checks as ic
        self.assertEqual(ic.registry(), ({}, ''))
        with self.assertRaisesRegex(ValueError, '登记'):
            ic.check_device(SERIAL+' device model:'+MODEL)

    def setUp(self):
        temp=tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        target=patch('import_checks.REGISTRY',Path(temp.name)/'phones.json')
        target.start()
        self.addCleanup(target.stop)

    def test_lock_probe(self):
        import import_checks as ic
        with patch.object(ic,'adb_program',return_value='test-adb'), patch.object(ic.subprocess,'run') as run:
            for text,expected in [(b'showing=true', True),(b'showing=false', False),(b'showingAndNotOccluded=true', None)]:
                run.return_value=SimpleNamespace(returncode=0,stdout=b'KeyguardServiceDelegate\r\n  '+text+b'\r\r\n')
                self.assertIs(ic.keyguard_showing('test'),expected)
            run.side_effect=ic.subprocess.TimeoutExpired('probe',2)
            self.assertIsNone(ic.keyguard_showing('test'))

    def test_usb_lock_status(self):
        self.register_fixture()
        import import_checks as ic
        with patch.object(ic,'enumerate_usb') as devices, patch.object(ic,'keyguard_showing') as lock:
            devices.return_value=ic.attached(SERIAL+' unauthorized')
            self.assertIn('授权',ic.usb_status({})['reason'])
            lock.assert_not_called()
            devices.return_value=ic.attached(SERIAL+' device model:'+MODEL)
            lock.return_value=True
            blocked=ic.usb_status({})
            self.assertFalse(blocked['available'])
            self.assertEqual(blocked['items'][0]['state'],'已锁屏')
            self.assertFalse(blocked['items'][0]['ready'])
            self.assertIn('解锁',blocked['reason'])
            for state in (False,None):
                lock.return_value=state
                self.assertTrue(ic.usb_status({})['available'])

    @patch('import_checks.keyguard_showing',return_value=None)
    def test_multi_device_enrol_select_and_remove(self,_lock):
        import import_checks as ic
        inventory=ic.attached('first device model:MockPhone\nsecond device model:MockPhone')
        one,two=inventory
        with patch.object(ic,'enumerate_usb',return_value=inventory):
            def cmd(op,key,active):
                return ic.usb_status(dict(key=key,action=op,active=active,model='MockPhone'))
            self.assertFalse(ic.usb_status({})['available'])
            cmd('enrol',one,'')
            cmd('enrol',two,one)
            self.assertEqual(ic.require_device(two),('second','MockPhone'))
            with self.assertRaises(ValueError):ic.require_device(one)
            with self.assertRaises(ValueError):cmd('remove',one,one)
            cmd('select',one,two)
            self.assertEqual(ic.require_device(one)[0],'first')
            self.assertNotIn('first',ic.REGISTRY.read_text())
            self.assertFalse(cmd('remove',one,one)['available'])
            with self.assertRaises(ValueError):ic.require_device()
            self.assertEqual(cmd('select',two,'')['active'],two)
            inventory.clear()
            self.assertFalse(ic.usb_status({})['available'])

    def test_unauthorized_and_unexpected_changes(self):
        import import_checks as ic
        for raw in ['a unauthorized model:X','a offline model:X','a device model:Y']:
            with patch.object(ic,'enumerate_usb',return_value=ic.attached(raw)):
                with self.assertRaises(ValueError):
                    ic.usb_status(dict(action='enrol',key=ic.device_key('a'),active='',model='X'))
        self.assertFalse(ic.REGISTRY.exists())
        ic.REGISTRY.write_text('invalid')
        with self.assertRaises(ValueError):ic.registry()


    def test_device_selection(self):
        self.register_fixture()
        from import_checks import check_device
        for lines, issue in [('', '未检测到'),('other device model:OtherModel','OtherModel'),
                             (SERIAL+' offline','离线'),(SERIAL+' unauthorized','授权'),
                             (SERIAL+' device model:OtherModel','型号'),
                             ('x device\ny device','多台')]:
            with self.subTest(issue=issue), self.assertRaisesRegex(ValueError, issue):
                check_device('List of devices attached\n'+lines)
        check_device('other device\n'+SERIAL+' device model:DemoModel')
        check_device(SERIAL+' device')

    def test_usb_does_not_open_port_for_wrong_target(self):
        self.register_fixture()
        from import_checks import require_device
        result=SimpleNamespace(returncode=0,stdout=b'other device product:OtherModel model:OtherModel')
        with patch('subprocess.run',return_value=result) as run:
            with self.assertRaisesRegex(ValueError,'OtherModel'):
                require_device()
            self.assertEqual(len(run.call_args_list),1)
            self.assertEqual(run.call_args.args[0][1:],['devices','-l'])


if __name__ == '__main__':
    unittest.main()
