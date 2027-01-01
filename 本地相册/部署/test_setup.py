import hashlib
import io
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import zipfile

import setup_album as s


class PackageContents(unittest.TestCase):
    def test_clean_build_has_every_phone_source(self):
        import package_kit as kit
        root = Path(__file__).resolve().parents[1]
        sources = {p.stem for p in (root/'手机端/src').glob('*.java') if p.name != 'Pin.java'}
        self.assertEqual(sources, set(kit.JAVA))
        self.assertIn('手机端/app_release.py', kit.FILES)
        self.assertIn('手机端/keep.pro', kit.FILES)
        self.assertEqual(len(kit.FILES),len(set(kit.FILES)))
        self.assertFalse(any(n.endswith(('.p12','.key','.pem','.apk','Pin.java','.idsig')) for n in kit.FILES))


class SetupChecks(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        base = Path(temp.name).resolve()
        self.kit = base / "安装包"
        self.kit.mkdir()
        self.root = base / "模拟 照片"
        self.root.mkdir()
        self.app = self.root / "本地相册"
        self.original = self.root / "原件.jpg"
        self.original.write_bytes(b"synthetic")
        with zipfile.ZipFile(self.kit / "payload.zip", "w") as z:
            z.writestr("app.py", "# placeholder")
        (self.kit / "setup_album.py").write_text("# test")
        self.digest = hashlib.sha256((self.kit / "payload.zip").read_bytes()).hexdigest()
        env = patch.dict(os.environ, LOCALAPPDATA=str(base / "profile"), ALBUM_ROOT="outside",
                         ALBUM_DATA="outside", ALBUM_DEVICE="unrelated")
        env.start()
        self.addCleanup(env.stop)

    def tearDown(self):
        self.assertEqual(self.original.read_bytes(), b"synthetic")

    def install(self):
        return s.install(self.root, self.kit, self.digest)

    @unittest.skipUnless(os.name == "nt", "Windows only")
    def test_optional_gpu_never_requires_a_download_for_cpu_or_offline_kit(self):
        with patch.object(s.subprocess, "run") as detect, patch.object(s, "run") as run:
            detect.return_value.returncode = 1
            s.setup_acceleration("python", self.app, {}, [])
            detect.return_value.returncode = 0
            s.setup_acceleration("python", self.app, {}, ["--no-index", "--find-links=.wheels"])
            run.assert_not_called()
            run.side_effect = s.subprocess.CalledProcessError(1, "pip")
            s.setup_acceleration("python", self.app, {}, [])
            self.assertIn("--no-deps", run.call_args.args[0])
            self.assertFalse((self.app / "增强依赖").exists())

    @unittest.skipUnless(os.name == "nt", "Windows only")
    def test_basic_search_import_without_system_vc_runtime(self):
        import ctypes
        import runpy
        import sys
        from types import ModuleType
        module = Path(__file__).resolve().parents[1] / "visual_search.py"
        heif = ModuleType("pillow_heif")
        heif.register_heif_opener = lambda: None
        with patch.dict(sys.modules, pillow_heif=heif), patch.object(sys, "path", sys.path.copy()), \
                patch.object(ctypes, "WinDLL", side_effect=[1, FileNotFoundError(), 3]):
            self.assertEqual(runpy.run_path(str(module))["dlls"], [1, 3])

    def test_report_only_new_native_graphics_error(self):
        native = self.app / "原生端"
        native.mkdir(parents=True)
        log = native / "启动错误.txt"
        def fail(timeout):
            log.write_text("egui_glow requires opengl 2.0+", encoding="utf8")
            return 0

        with patch.object(s.socket, "socket"), patch.object(s.subprocess, "Popen") as spawn:
            wait = spawn.return_value.wait
            wait.side_effect = fail
            cfg = {"profile": "f" * 32}
            with self.assertRaisesRegex(ValueError, "OpenGL"):
                s.launch(self.app, cfg)
            wait.side_effect = None
            wait.return_value = 0
            s.launch(self.app, cfg)
            wait.side_effect = s.subprocess.TimeoutExpired("shiguang", 4)
            s.launch(self.app, cfg)

    def test_wrong_bundle(self):
        with self.assertRaises(ValueError):
            s.install(self.root, self.kit, "wrong")
        self.assertFalse(self.app.exists())

    def test_protect_roots(self):
        for path in [self.root.anchor, self.kit, self.kit.parent, Path.home()]:
            with self.assertRaises(ValueError):
                s.validate(path, self.kit)
        (self.root / ".git").mkdir()
        with self.assertRaises(ValueError):
            self.install()

    def test_existing(self):
        self.app.mkdir()
        with self.assertRaises(FileExistsError):
            self.install()
        self.assertFalse(list(self.app.iterdir()))

    def test_packaged_import_uses_native_profile(self):
        self.app.mkdir()
        cfg = dict(root=str(self.root), profile="a" * 32, device="fixture", adb="test-adb")
        s.settings(self.app, cfg)
        for action in ("sync", "rescan"):
            with patch.object(s, "BASE", self.app), patch.object(s.sys, "argv", ["setup_album.py", action]), patch.object(s, "run") as run:
                s.main()
            run.assert_called_once()
            cmd = run.call_args.args[0]
            self.assertEqual(cmd[0], self.app / ".env/Scripts/python.exe")
            self.assertIn("一键同步", cmd[-1])
            self.assertEqual("sync.scan()" in cmd[-1], action == "rescan")
            self.assertEqual(run.call_args.kwargs["cwd"], self.app)
            env = run.call_args.kwargs["env"]
            self.assertNotIn("ALBUM_DEVICE", env)
            self.assertEqual(Path(env["LOCALAPPDATA"]).name, cfg["profile"])
            self.assertNotIn("ALBUM_ROOT", env)

    def test_retry(self):
        with patch.object(s, "setup_runtime", side_effect=OSError), self.assertRaises(OSError):
            self.install()
        self.assertFalse(self.app.exists())
        with patch.object(s, "setup_runtime"):
            app = self.install()
        cfg = json.loads((app / s.CONFIG).read_text("utf8"))
        for name, action in (("启动时光相册.cmd", "start"), ("配置安卓手机.cmd", "phone")):
            cmd = (app / name).read_text("ascii").splitlines()
            self.assertIn("  exit /b 1", cmd)
            self.assertIn('cd /d "%~dp0" || exit /b 1', cmd)
            self.assertIn(r'".env\Scripts\python.exe" -I setup_album.py ' + action, cmd)
        env = s.environment(app, cfg)
        self.assertTrue(Path(env["LOCALAPPDATA"]).is_relative_to(self.root.parent))
        for name in ("ALBUM_DATA", "ALBUM_ROOT", "ALBUM_DEVICE"):
            self.assertNotIn(name, env)
        with self.assertRaises(FileExistsError):
            self.install()
        with self.assertRaises(ValueError):
            s.environment(app, dict(cfg, pairedBuild=True))

    def test_unavailable(self):
        with patch.object(s, "adb_text", return_value="abc unauthorized\ndef offline\n192.0.2.2:5555 device\nemulator-5554 device") as run:
            with self.assertRaises(ValueError):
                s.install_phone("adb", "abc", "mock.apk")
            self.assertEqual(run.call_count, 1)

    def test_phone_failure_is_not_a_successful_launch(self):
        self.app.mkdir()
        s.settings(self.app, dict(root=str(self.root), profile="f" * 32))
        with patch.object(s, "BASE", self.app), patch.object(s.sys, "argv", ["setup_album.py", "phone"]), \
                patch.object(s, "phone", side_effect=ValueError("build failed")):
            with self.assertRaisesRegex(ValueError, "build failed"):
                s.main()

    def test_existing_phone(self):
        with patch.object(s, "adb_text", side_effect=["abc device", "package:" + s.PACKAGE]) as run:
            with self.assertRaises(ValueError):
                s.install_phone("adb", "abc", "mock.apk")
            self.assertEqual(run.call_count, 2)

    def test_multiple(self):
        with patch.object(s, "adb_text", side_effect=["abc device\ndef device", "", "Success"]) as run:
            s.install_phone("adb", "def", "mock.apk")
            run.assert_called_with("adb", "-s", "def", "install", "mock.apk", timeout=180)

    def test_decline_tools(self):
        with patch.object(s, "java_sdk", side_effect=ValueError), patch.object(s, "ask", return_value=False), patch.object(s, "fetch_tools") as fetch:
            with self.assertRaises(ValueError):
                s.phone_tools(self.root)
            fetch.assert_not_called()

    def test_portable_tools(self):
        data = io.BytesIO()
        with zipfile.ZipFile(data, "w") as z:
            for _, _, _, path in s.ARCHIVES:
                z.writestr("mock/" + path, "test")
        digest = hashlib.sha256(data.getvalue()).hexdigest()
        tools = [(name, url, digest, path) for name, url, _, path in s.ARCHIVES]

        def response(url, **kwargs):
            stream = io.BytesIO(data.getvalue())
            stream.url = url
            return stream

        with patch("urllib.request.urlopen", side_effect=response) as request:
            with self.assertRaises(ValueError):
                s.fetch_tools(self.root)
            with patch.object(s, "ARCHIVES", tools):
                first = s.fetch_tools(self.root)
                self.assertEqual(first, s.fetch_tools(self.root))
                self.assertEqual(request.call_count, 5)


if __name__ == "__main__":
    unittest.main()
