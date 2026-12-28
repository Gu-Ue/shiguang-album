"""Release recovery and consistency, using only isolated fixtures."""
import json
import os
import sys
import tempfile
import threading
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).parent/'手机端'))
import app_release as ar
sys.path.pop(0)


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.path = Path(tmp.name)
        self.folder = self.path/'output'
        self.pin = 'c'*64
        self.old = self.publish(71)
        self.new = self.publish(72, self.path/'new')
        self.data = (self.path/'new'/ar.APK).read_bytes()

    def publish(self, n, folder=None):
        m = self.path/'manifest.xml'
        m.write_text(f'<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="{ar.PACKAGE}" android:versionCode="{n}" android:versionName="1.24.{n-71}"/>')
        apk = self.path/'data'
        apk.write_bytes(bytes([n])*510)
        return ar.publish(folder or self.folder, m, apk, self.pin)

    def test_second_replace_failure_restores_both_files(self):
        real = os.replace
        def fail_meta(src, dest):
            if Path(dest).name == ar.META:
                raise PermissionError('busy')
            return real(src, dest)
        with patch.object(os, 'replace', side_effect=fail_meta):
            with self.assertRaises(PermissionError):
                self.publish(72)
        info, data = ar.load(self.folder, self.pin, True)
        self.assertEqual((info, data), (self.old, bytes([71])*510))
        self.assertEqual(sorted(p.name for p in self.folder.iterdir()),sorted((ar.META,ar.APK)))

    def test_initial_publish_failure_has_no_orphan(self):
        real = os.replace
        folder = self.path/'first'
        def fail(src, dest):
            if Path(dest).name == ar.META:
                raise PermissionError('busy')
            return real(src, dest)
        with patch.object(os, 'replace', side_effect=fail):
            with self.assertRaises(PermissionError):
                self.publish(72, folder)
        self.assertEqual(list(folder.iterdir()), [])

    def test_metadata_types(self):
        for key,bad in (('sha256',None),('pin',None),('size',True),('code',3.5),('version',{}),('code',2100000001),('size',ar.LIMIT+1)):
            with self.subTest(key=key):
                with self.assertRaises(ValueError):
                    ar.validate(dict(self.old,**{key:bad}),self.pin)
        with self.assertRaises(ValueError):
            ar.validate(dict(self.old,pin=None),None)

    def test_bad_package_does_not_displace_current(self):
        with self.assertRaises(ValueError):
            ar.install(self.folder,self.new,b'x'*len(self.data),self.pin)
        self.assertEqual(ar.load(self.folder,self.pin,True)[0],self.old)

    def test_concurrent_requests_never_obtain_wrong_payload(self):
        issues=[]
        def read():
            for _ in range(60):
                try: info,data=ar.load(self.folder,self.pin,True)
                except ValueError:continue
                if data!=bytes([info['code']])*510:issues.append(info['code'])
        workers=[threading.Thread(target=read) for _ in range(3)]
        for w in workers:w.start()
        try:
            for n in (72,73,74,75,76):self.publish(n)
        finally:
            for w in workers:w.join()
        self.assertFalse(issues)
        self.assertEqual(ar.load(self.folder,self.pin,True)[0]['code'],76)

    @unittest.skipUnless(os.name == "nt", "Windows publication")
    def test_separate_publisher_cannot_interleave_replacements(self):
        import subprocess
        child = """
import sys
from pathlib import Path
sys.path.insert(0,sys.argv[1])
import app_release as ar
info,data=ar.load(Path('new'),'c'*64,True)
try:
    ar.install(Path('output'),info,data,'c'*64)
except ValueError as e:
    assert '正在发布' in str(e)
    print('busy')
else:
    print('wrote')
"""
        real = os.replace
        states = []
        def interrupt(src,dest):
            real(src,dest)
            if Path(dest).name == ar.APK:
                states.append(subprocess.check_output(
                    [sys.executable,'-B','-c',child,str(Path(ar.__file__).parent)],
                    cwd=self.path,timeout=10).strip())
        with patch.object(os,'replace',side_effect=interrupt):
            latest=self.publish(73)
        self.assertEqual(states,[b'busy'])
        self.assertEqual(ar.load(self.folder,self.pin,True)[0],latest)
        self.assertEqual(sorted(p.name for p in self.folder.iterdir()),sorted((ar.APK,ar.META)))

    @unittest.skipUnless(os.name == "nt", "Windows publication")
    def test_publisher_exit_leaves_no_stale_lock(self):
        import subprocess
        child = """
import sys,os
from pathlib import Path
sys.path.insert(0,sys.argv[1])
import app_release as ar
with ar._writer(Path('output')):
    os._exit(17)
"""
        result=subprocess.run([sys.executable,'-B','-c',child,str(Path(ar.__file__).parent)],
                              cwd=self.path,timeout=10)
        self.assertEqual(result.returncode,17)
        self.publish(73)
        self.assertEqual(ar.load(self.folder,self.pin,True)[0]['code'],73)
        self.assertEqual(sorted(p.name for p in self.folder.iterdir()),sorted((ar.APK,ar.META)))

    def test_delayed_publish_cannot_replace_newer_release(self):
        latest=self.publish(73)
        with self.assertRaisesRegex(ValueError, "已有更新版本"):
            ar.install(self.folder,self.new,self.data,self.pin)
        self.assertEqual(ar.load(self.folder,self.pin,True)[0],latest)
