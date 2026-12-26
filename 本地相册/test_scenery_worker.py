"""All inputs are synthetic. Never reads an installed model or a real album."""
from concurrent.futures import CancelledError
from io import BytesIO
from pathlib import Path
from threading import Event
from unittest import TestCase, mock
import tempfile

from PIL import Image, ImageChops
import scenery_worker as worker
from scenery import guided


class WorkerTests(TestCase):
    def setUp(self):
        root = tempfile.TemporaryDirectory()
        self.addCleanup(root.cleanup)
        self.root = Path(root.name)
        self.cache = self.root / "preview"
        self.cache.mkdir()
        self.path = self.root / "模拟图片.png"
        Image.new("RGB", (81, 65), "#64bc33").save(self.path)
        self.version = worker.fv.version("test", self.path.stat())

    def run_preview(self, **kw):
        return worker.preview(
            self.path, "test", self.version, self.cache, self.root, kw.pop("cancel", Event()), **kw
        )

    def tearDown(self):
        self.assertEqual(list(self.cache.iterdir()), [])

    def test_missing_returns_basic_and_preserves_source(self):
        before = self.path.read_bytes()
        raw, mode, msg = self.run_preview()
        self.assertEqual(mode, "basic")
        self.assertIn("未安装", msg)
        with Image.open(BytesIO(raw)) as im:
            self.assertEqual(im.size, (162, 130))
        self.assertEqual(self.path.read_bytes(), before)

    def test_invalid_weights_never_executed(self):
        (self.root / worker.WEIGHT_NAME).write_bytes(b"not a real model")
        raw, mode, msg = self.run_preview(region=(4, 3, 47, 24))
        self.assertEqual(mode, "basic")
        self.assertIn("不可用", msg)
        with Image.open(BytesIO(raw)) as im:
            self.assertEqual(im.size, (86, 42))

    def test_guard_suppresses_invented_weak_detail(self):
        base = Image.new("RGB", (120, 80), "#677788")
        fake = Image.effect_noise(base.size, 80).convert("RGB")
        for mode in ("balanced", "strong"):
            self.assertIsNone(ImageChops.difference(base, guided(base, fake, mode)).getbbox())

    def test_invalid_region(self):
        for region in [(42, 0, 10, 2), (-1, 0, 1, 1), (0, 0, False, 1), (0, 0, 82, 10)]:
            with self.assertRaises(ValueError):
                self.run_preview(region=region)

    def test_before_start_cancel_and_timeout(self):
        cancel = Event()
        cancel.set()
        with self.assertRaises(CancelledError):
            self.run_preview(cancel=cancel)
        with self.assertRaises(TimeoutError):
            self.run_preview(timeout=0)

    def test_changed_source(self):
        self.path.write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError, "变化"):
            self.run_preview()

    def test_disk_full_no_output(self):
        dest = self.cache / "image.png"
        job = dict(
            src=self.path,
            key="test",
            version=self.version,
            region=None,
            strength="balanced",
            model=None,
            out=dest,
        )
        with mock.patch.object(worker.shutil, "disk_usage", return_value=mock.Mock(free=0)):
            self.assertEqual(worker._child(job), worker.NO_SPACE)
        self.assertFalse(dest.exists())

    def test_exif_rotation_and_metadata(self):
        exif = Image.Exif()
        exif[274] = 6
        exif[270] = "synthetic metadata"
        Image.new("RGB", (62, 31)).save(self.path, exif=exif)
        self.version = worker.fv.version("test", self.path.stat())
        raw, _, _ = self.run_preview()
        with Image.open(BytesIO(raw)) as im:
            self.assertEqual(im.size, (62, 124))
            self.assertFalse(im.getexif())

    def test_unsupported_inputs(self):
        Image.new("RGBA", (32, 12)).save(self.path)
        self.version = worker.fv.version("test", self.path.stat())
        with self.assertRaises(ValueError):
            self.run_preview()

    def test_crop_matches_whole_image(self):
        im = Image.effect_noise((323, 289), 80).convert("RGB")
        region = (14, 35, 250, 180)
        for model in (None, mock.Mock(apply=lambda p: p.resize((p.width * 4, p.height * 4)))):
            full = worker._render(im, None, model, "balanced")
            part = worker._render(im, region, model, "balanced")
            self.assertEqual(part.tobytes(), full.crop(tuple(2 * i for i in region)).tobytes())
