"""Run with python test_thumbnails.py. All media, indexes and caches are temporary."""
import importlib.util
import test_support
import os
import subprocess
import tempfile
import threading
import unittest
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from unittest.mock import patch


class ThumbnailTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        root = Path(temp.name).resolve()
        self.media = root / 'media'
        (self.media / 'A').mkdir(parents=True)
        self.cache = root / 'data' / '缩略图'
        spec = importlib.util.spec_from_file_location('album_test', Path(__file__).with_name('app.py'))
        self.app = importlib.util.module_from_spec(spec)
        with patch.dict(os.environ, ALBUM_ROOT=str(self.media), ALBUM_DATA=str(root / 'data')):
            spec.loader.exec_module(self.app)
        self.assertEqual(self.app.ROOT, self.media.resolve())
        self.assertEqual(self.app.DATA, self.cache.parent.resolve())

    def sample(self, name='sample.jpg', size=(1600, 1000), orientation=1):
        image = self.app.Image
        file = self.media / 'A' / name
        im = image.new('RGB', size, '#d14232')
        im.paste('#3672e0', (0, 0, size[0] // 2, size[1] // 3))
        exif = image.Exif()
        exif[274] = orientation
        im.save(file, exif=exif)
        self.app.scan()
        return next(k for k, v in self.app.INDEX.items() if v['name'] == name), file

    def test_warm_cache_does_not_trust_an_extra_link_or_empty_file(self):
        key, source = self.sample()
        cache = self.app.thumbnail(key)
        extra = cache.with_suffix('.link')
        os.link(cache, extra)
        with self.assertRaises(ValueError):
            self.app.thumbnail(key)
        extra.unlink()
        cache.write_bytes(b'')
        with self.assertRaises(ValueError):
            self.app.thumbnail(key)
        with self.assertRaises((OSError, ValueError)):
            self.app.safe_path('../outside.jpg')
        self.assertTrue(source.is_file())

    def test_orientation_and_original(self):
        for orientation in range(1, 9):
            with self.subTest(orientation=orientation):
                key, file = self.sample(f'{orientation}.jpg', (2049, 1281), orientation)
                original = file.read_bytes()
                with self.app.Image.open(file) as im:
                    reference = self.app.ImageOps.exif_transpose(im)
                    reference.thumbnail((480, 480))
                out = self.app.thumbnail(key)
                with self.app.Image.open(out) as thumb:
                    self.assertEqual(thumb.format, 'JPEG')
                    self.assertEqual(thumb.size, reference.size)
                    self.assertNotIn(274, thumb.getexif())
                    for x in (.1, .9):
                        for y in (.1, .9):
                            pos = (round(x * thumb.width), round(y * thumb.height))
                            self.assertLess(max(abs(a-b) for a, b in zip(
                                thumb.getpixel(pos), reference.getpixel(pos))), 10)
                with patch.object(self.app, 'write_thumbnail', side_effect=AssertionError):
                    self.assertEqual(out, self.app.thumbnail(key))
                self.assertEqual(file.read_bytes(), original)

    def test_small_and_transparent(self):
        key, _ = self.sample(size=(90, 60))
        with self.app.Image.open(self.app.thumbnail(key)) as im:
            self.assertEqual(im.size, (90, 60))
        self.app.Image.new('RGBA', (800, 400), (255, 0, 0, 0)).save(self.media / 'A' / 'alpha.png')
        self.app.scan()
        png = next(k for k in self.app.INDEX if k != key)
        with self.app.Image.open(self.app.thumbnail(png)) as im:
            self.assertEqual(im.size, (480, 240))
            self.assertEqual(im.getpixel((0, 0)), (239, 239, 239))

    def test_interrupted_save_retries(self):
        key, _ = self.sample()

        def fail(image, path, *args, **kwargs):
            path.write_bytes(b'partial')
            raise OSError('simulated interruption')

        with patch.object(self.app.Image.Image, 'save', fail), self.assertRaises(OSError):
            self.app.thumbnail(key)
        self.assertEqual(list(self.cache.iterdir()), [])
        with self.app.Image.open(self.app.thumbnail(key)) as im:
            im.load()

    def test_concurrent_reads_only_see_complete_jpeg(self):
        key, _ = self.sample()
        entered, resume = threading.Event(), threading.Event()
        write = self.app.write_thumbnail

        def delayed(source, video, dest):
            if not entered.is_set():
                dest.write_bytes(b'partial')
                entered.set()
                self.assertTrue(resume.wait(5))
            write(source, video, dest)

        with patch.object(self.app, 'write_thumbnail', delayed), ThreadPoolExecutor(2) as pool:
            first = pool.submit(self.app.thumbnail, key)
            try:
                self.assertTrue(entered.wait(5))
                second = pool.submit(self.app.thumbnail, key).result(timeout=5)
                with self.app.Image.open(second) as im:
                    im.load()
            finally:
                resume.set()
            self.assertEqual(first.result(timeout=5), second)
        self.assertEqual(list(self.cache.iterdir()), [second])

    def test_video_uses_native_ffmpeg_if_python_package_missing(self):
        native = self.app.APP / '原生端' / 'ffmpeg.exe'
        if not native.is_file():
            self.skipTest('native video tools not installed')
        f = self.media / 'A' / 'clip.mp4'
        subprocess.run([str(native), '-nostdin', '-v', 'error', '-f', 'lavfi', '-i',
                        'testsrc2=size=480x320:rate=24:d=0.3', str(f)], check=True,
                       creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0))
        with patch.dict('sys.modules', imageio_ffmpeg=None):
            self.app.scan()
            key = next(iter(self.app.INDEX))
            with self.app.Image.open(self.app.thumbnail(key)) as im:
                im.load()
                self.assertEqual(im.size, (480, 320))

    @unittest.skipUnless(importlib.util.find_spec('imageio_ffmpeg'), 'video requires imageio-ffmpeg')
    def test_video_failure_and_retry(self):
        import imageio_ffmpeg
        ffmpeg = imageio_ffmpeg.get_ffmpeg_exe()
        f = self.media / 'A' / 'fixture.mp4'
        subprocess.run([ffmpeg, '-v', 'error', '-f', 'lavfi', '-i', 'color=c=red:s=640x320:d=0.3',
                        '-c:v', 'mpeg4', str(f)], check=True, creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0))
        self.app.scan()
        key = next(iter(self.app.INDEX))

        def fail(args, **kwargs):
            Path(args[-1]).write_bytes(b'partial')
            return subprocess.CompletedProcess(args, 1)

        with patch.object(self.app.subprocess, 'run', fail), self.assertRaises(ValueError):
            self.app.thumbnail(key)
        self.assertEqual(list(self.cache.iterdir()), [])
        with self.app.Image.open(self.app.thumbnail(key)) as im:
            self.assertEqual(im.size, (480, 240))
            im.load()


if __name__ == '__main__':
    unittest.main()
