"""Legacy phone media integration. Only generated test cards and silence."""
import importlib.util
import io
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from cryptography import x509  # Keep the native module loaded across isolated bridge imports.
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import test_support
from PIL import Image


@unittest.skipUnless(os.name == "nt", "The paired preview server uses Windows file pins")
class PhoneMediaTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        root = Path(temp.name).resolve()
        self.folder = root / "media" / "DCIM"
        self.folder.mkdir(parents=True)
        env = patch.dict(os.environ, ALBUM_ROOT=str(root / "media"),
                         ALBUM_DATA=str(root / "data"), LOCALAPPDATA=str(root))
        env.start()
        self.addCleanup(env.stop)
        spec = importlib.util.spec_from_file_location("gallery", Path(__file__).with_name("app.py"))
        self.app = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(self.app)
        with patch.dict(sys.modules, app=self.app), patch.object(
                sys, "path", [str(Path(__file__).with_name("手机端"))] + sys.path):
            for name in ("bridge", "previews", "compact", "documents", "audit"):
                sys.modules.pop(name, None)
            import bridge
            self.bridge = bridge

    def scan(self):
        self.app.scan()
        rows = self.bridge.index()
        self.state = SimpleNamespace(catalog=(rows, {r["tag"]: r for r in rows}),
                                     tokens=[self.bridge.digest("mock")])
        self.rows = {r["name"]: r for r in rows}

    def request(self, path, *, pc=False, auth=True, span=None):
        handler = object.__new__(self.app.Handler if pc else self.bridge.Handler)
        handler.server = SimpleNamespace(state=self.state, server_port=9876)
        handler.path = path
        handler.headers = {"Host": "127.0.0.1:9876"}
        if auth:
            handler.headers["Authorization"] = "Bearer mock"
        if span:
            handler.headers["Range"] = span
        status, headers = [], {}
        handler.send_response = status.append
        handler.send_header = headers.__setitem__
        handler.end_headers = lambda: None
        handler.wfile = io.BytesIO()
        handler.do_GET()
        self.assertEqual(len(status), 1)
        return status[0], headers.get("Content-Type"), handler.wfile.getvalue()

    def test_saved_version_is_separate_from_original_and_verification(self):
        from threading import Event
        import json, zipfile
        import scenery_preview, scenery_saved
        source = self.folder / "view.png"
        Image.linear_gradient("L").resize((220, 160)).convert("RGB").save(source)
        original = source.read_bytes()
        self.scan()
        row = self.rows["view.png"]
        key = row["tag"] + "-" + row["version"]
        ref = dict(id=row["id"], version=row["version"])
        packet = scenery_preview.compare(self.app, dict(ref, center=None, retain=True), Event())
        ticket = json.loads(packet.split(b"\n", 1)[0])["ticket"]
        scenery_saved.change(self.app, dict(ref, action="save", ticket=ticket))
        remote = json.loads(self.request("/catalog")[2])[0]
        self.assertEqual(remote["enhanced"], ticket)
        self.assertEqual(key, remote["tag"] + "-" + remote["version"])
        saved_key = key + "~" + ticket
        self.assertEqual(self.request("/media/" + saved_key, auth=False)[0], 401)
        self.assertEqual(self.request("/media/" + key)[2], original)
        self.assertEqual(self.request("/media/" + saved_key)[0], 200)
        with Image.open(io.BytesIO(self.request("/media/" + saved_key)[2])) as img:
            self.assertEqual(img.size, (440, 320))
        with zipfile.ZipFile(io.BytesIO(self.request("/batch/" + saved_key)[2])) as z:
            self.assertEqual(z.namelist(), [saved_key])
            with Image.open(io.BytesIO(z.read(saved_key))) as img:
                self.assertEqual(max(img.size), 320)
        self.assertEqual(self.request("/media/" + row["tag"] + "~" + ticket)[0], 409)
        self.assertEqual(self.request("/media/" + key + "~../")[0], 409)
        scenery_saved.change(self.app, dict(ref, action="remove", ticket=ticket))
        self.assertNotIn("enhanced", json.loads(self.request("/catalog")[2])[0])
        self.assertEqual(self.request("/media/" + saved_key)[0], 409)
        self.assertEqual(self.request("/media/" + key)[2], original)

    def test_legacy_stills(self):
        for i, ext in enumerate(["JPE", "jfif", "TiF", "TIFF"]):
            p = self.folder / ("20070423." + ext)
            im = Image.new("RGB", (120, 80), (4 * i, 120, 100))
            im.save(p, "TIFF" if i >= 2 else "JPEG")
        self.scan()
        self.assertEqual(len(self.rows), 4)
        for name, row in self.rows.items():
            p = self.folder / name
            original = p.read_bytes()
            self.assertFalse(row["video"])
            self.assertEqual(row["date"][:10], "2007-04-23")
            self.assertTrue(self.app.thumbnail(row["id"], row["version"]).exists())
            for pc, key in [(True, row["id"]), (False, row["tag"] + "-" + row["version"])]:
                status, mime, data = self.request("/media/" + key, pc=pc)
                self.assertEqual((status, mime), (200, "image/jpeg"))
                with Image.open(io.BytesIO(data)) as view:
                    self.assertEqual((view.format, view.size), ("JPEG", (120, 80)))
                    view.load()
            status, mime, data = self.request("/fit/800x600/" + row["id"], pc=True)
            self.assertEqual((status, mime), (200, "image/jpeg"))
            with Image.open(io.BytesIO(data)) as fit:
                self.assertEqual(fit.format, "JPEG")
            self.assertEqual(p.read_bytes(), original)

    def ffmpeg(self, *args, data=None):
        import imageio_ffmpeg
        return subprocess.run([imageio_ffmpeg.get_ffmpeg_exe(), "-nostdin", "-v", "error", *args],
                              timeout=15, input=data, stdout=subprocess.PIPE,
                              creationflags=subprocess.CREATE_NO_WINDOW, check=True).stdout

    def test_phone_video(self):
        for i, ext in enumerate(["3GP", "3gpp", "3g2", "3gp2", "3GPP2"]):
            with self.subTest(ext=ext):
                p = self.folder / ("camera." + ext)
                audio = ["-f", "lavfi", "-i", "anullsrc=r=8000:cl=mono"] if i != 1 else []
                self.ffmpeg("-f", "lavfi", "-i", "testsrc2=size=176x144:rate=12", *audio,
                            "-t", "2", "-c:v", "h263" if i < 2 else "mpeg4",
                            "-c:a", "libopencore_amrnb" if i < 2 else "aac",
                            "-f", "3gp" if i < 2 else "3g2", str(p))
                original = p.read_bytes()
                self.scan()
                row = self.rows[p.name]
                self.assertTrue(row["video"])
                self.assertEqual((row["width"], row["height"], row["seconds"]), (176, 144, 2))
                with Image.open(self.app.thumbnail(row["id"], row["version"])) as cover:
                    cover.load()
                tag = row["tag"] + "-" + row["version"]
                for pc, key in [(True, row["id"]), (False, tag)]:
                    resp = self.request("/media/" + key, pc=pc, span="bytes=3-31")
                    mime = "video/3gpp" if i < 2 else "video/3gpp2"
                    self.assertEqual(resp, (206, mime, original[3:32]))
                    status, kind, data = self.request(("/play/" if pc else "/compat/") + key, pc=pc)
                    self.assertEqual((status, kind), (200, "video/mp4"))
                    self.assertIn(b"avc1", data)
                    if not pc:
                        # Android seeks to an earlier sync frame. A long GOP can rewind
                        # a whole short clip to zero on every timeline drag.
                        keys = self.ffmpeg("-skip_frame", "nokey", "-i", "pipe:0", "-map", "0:v:0",
                                           "-fps_mode", "passthrough", "-pix_fmt", "gray",
                                           "-f", "rawvideo", "pipe:1", data=data)
                        self.assertGreaterEqual(len(keys), 176 * 144 * 4)
                    if audio:
                        self.assertIn(b"mp4a", data)
                    frames = self.ffmpeg("-i", "pipe:0", "-map", "0:v:0", "-pix_fmt", "gray",
                                         "-f", "rawvideo", "pipe:1", data=data)
                    self.assertGreaterEqual(len(frames), 176 * 144 * 22)
                    if audio:
                        pcm = self.ffmpeg("-i", "pipe:0", "-map", "0:a:0", "-f", "s16le", "pipe:1", data=data)
                        self.assertGreater(len(pcm), 16000)
                self.assertEqual(p.read_bytes(), original)
                self.assertFalse(list(self.app.DATA.glob("play-*")))

    def test_refuse_invalid_or_busy_clip(self):
        p = self.folder / "bad.3gp"
        p.write_bytes(b"not a movie")
        self.scan()
        row = self.rows[p.name]
        short = "/compat/" + row["tag"]
        url = short + "-" + row["version"]
        self.assertEqual(self.request(url, auth=False)[0], 401)
        self.assertEqual(self.request(short)[0], 409)
        self.assertEqual(self.request(url + "0")[0], 409)
        with self.bridge.CLIP_SLOT:
            self.assertEqual(self.request(url)[0], 429)
        self.assertEqual(self.request(url)[0], 422)
        for exc, code in [(OverflowError(), 413), (subprocess.TimeoutExpired("test", 18), 504)]:
            with patch.object(self.bridge, "phone_clip", side_effect=exc):
                self.assertEqual(self.request(url)[0], code)
        self.assertFalse(list(self.app.DATA.glob("play-*")))
        p.write_bytes(b"changed")
        self.assertEqual(self.request(url)[0], 409)

    def test_audio_only_is_not_sent_as_a_playable_clip(self):
        p = self.folder / "voice.3gp"
        self.ffmpeg("-f", "lavfi", "-i", "anullsrc=r=8000:cl=mono", "-t", "1",
                    "-c:a", "libopencore_amrnb", "-f", "3gp", str(p))
        self.scan()
        row = self.rows[p.name]
        self.assertEqual(self.request("/compat/" + row["tag"] + "-" + row["version"])[0], 422)
        self.assertFalse(list(self.app.DATA.glob("play-*")))

    def test_wireless_import_preserves_aliases(self):
        import wireless
        self.scan()
        self.state.refresh = lambda: None
        phone = Path(__file__).parent / "手机端/src/Wireless.java"
        usb = Path(__file__).with_name("import-phone.ps1")
        extensions = self.app.PHONE_MOVIES | self.app.JPEG_EXTS | self.app.TIFF_EXTS
        for i, ext in enumerate(sorted(extensions)):
            self.assertIn("|" + ext[1:].upper() + "|", "|" + phone.read_text("utf8").split('ext.matches("')[1])
            self.assertIn("'" + ext + "'", usb.read_text("utf8"))
            raw = bytes([i]) * 100
            h = hashlib.sha256(raw).hexdigest()
            name = "旅行" + ext.upper()
            body = dict(hash=h, size=len(raw), offset=0, ext=ext, name=name)
            wireless.receive(self.app, self.state, "chunk", body, raw[:25])
            body["offset"] = 25
            result = wireless.receive(self.app, self.state, "chunk", body, raw[25:])
            self.assertEqual(result["verified"], h)
            self.assertEqual((self.app.ROOT / "手机" / "无线导入" / name).read_bytes(), raw)
        wireless.receive(self.app, self.state, "finish", {})
        self.assertEqual(len(self.app.INDEX), len(extensions))
