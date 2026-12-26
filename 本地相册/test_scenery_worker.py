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

    def refresh(self):
        self.version = worker.fv.version("test", self.path.stat())

    def test_opaque_screenshots_match_rgb_and_keep_original_file(self):
        rgb = Image.linear_gradient("L").resize((91, 134)).convert("RGB")
        rgb.save(self.path)
        self.refresh()
        expected, _, _ = self.run_preview(pair=True)
        for mode in ("RGBA", "LA", "P"):
            with self.subTest(mode=mode):
                image = rgb.convert("L").convert(mode) if mode != "RGBA" else rgb.convert(mode)
                image.save(self.path)
                before = self.path.read_bytes()
                self.refresh()
                actual, _, _ = self.run_preview(pair=True)
                self.assertEqual(actual, expected)
                self.assertEqual(self.path.read_bytes(), before)

    def test_palette_transparency_checks_only_used_entries(self):
        image = Image.new("P", (48, 31), 0)
        image.putpalette([9, 48, 65, 11, 100, 90])
        image.save(self.path, transparency=1)
        self.refresh()
        decoded = worker._image(self.path, "test", self.version)
        self.assertEqual(decoded.getpixel((0, 0)), (9, 48, 65))
        image.putpixel((47, 30), 1)
        image.save(self.path, transparency=1)
        self.refresh()
        with self.assertRaisesRegex(ValueError, "透明像素"):
            self.run_preview()

    def test_reject_one_translucent_pixel_without_leaving_a_draft(self):
        image = Image.new("RGBA", (41, 56), (17, 39, 48, 255))
        image.putpixel((5, 39), (17, 39, 48, 254))
        image.save(self.path)
        self.refresh()
        stage = self.root / "draft"
        stage.mkdir()
        with self.assertRaisesRegex(ValueError, "透明像素"):
            self.run_preview(pair=True, stage=stage)
        self.assertFalse(list(stage.iterdir()))

    def test_sensor_frame_inclusive_both_orientations_and_local_preview(self):
        self.assertEqual(worker.MAX_PIXELS, 16_036_032)
        for size in [(4624, 3468), (3468, 4624), (4000, 3001)]:
            with self.subTest(size=size):
                Image.new("1", size).save(self.path)
                self.refresh()
                raw, _, _ = self.run_preview(pair=True, center=[1, 0])
                with Image.open(BytesIO(raw)) as im:
                    self.assertEqual(im.size, (640, 320))

    def test_specific_worker_error_messages(self):
        self.path.write_bytes(b"not a photo")
        self.refresh()
        with self.assertRaisesRegex(ValueError, "解码"):
            self.run_preview()
        Image.new("1", (4624, 3469)).save(self.path)
        self.refresh()
        with self.assertRaisesRegex(ValueError, "16,036,032"):
            self.run_preview()
        Image.new("RGB", (30, 31)).save(
            self.path, save_all=True, append_images=[Image.new("RGB", (30, 31), "white")]
        )
        self.refresh()
        with self.assertRaisesRegex(ValueError, "动图"):
            self.run_preview()
        Image.new("CMYK", (30, 31)).save(self.path, "JPEG")
        self.refresh()
        with self.assertRaisesRegex(ValueError, "色彩"):
            self.run_preview()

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
