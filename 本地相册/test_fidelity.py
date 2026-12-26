import subprocess
import sys
import threading
import unittest
from concurrent.futures import CancelledError

from PIL import Image, ImageChops
from fidelity import OneAtATime, conservative, light, tiled


class FidelityTests(unittest.TestCase):
    def test_conservative_bounds_and_alignment(self):
        im = Image.new("RGB", (32, 32), "black")
        im.paste("white", (16, 0, 32, 32))
        changed = conservative(im, ImageChops.invert(im))
        self.assertEqual(changed.getpixel((0, 0)), (12, 12, 12))
        self.assertEqual(changed.getpixel((15, 0)), (3, 3, 3))
        self.assertEqual(changed.getpixel((16, 0)), (252, 252, 252))
        self.assertEqual(im.tobytes(), conservative(im, im).tobytes())
        with self.assertRaises(ValueError):
            conservative(im, im.resize((16, 16)))

    def test_import_is_idle(self):
        subprocess.run([sys.executable, "-B", "-c",
                        "import sys,threading,subprocess;"
                        "sys.addaudithook(lambda name,args: sys.exit(1) if name=='subprocess.Popen' else None);"
                        "import fidelity; assert 'torch' not in sys.modules and threading.active_count()==1"],
                       check=True)

    def test_tiling_odd_sizes_and_no_source_change(self):
        for size in [(1, 1), (112, 113), (235, 159), (93, 203)]:
            im = Image.effect_noise(size, 35).convert("RGB")
            before = im.tobytes()
            result = tiled(im, light, halo=6)
            self.assertIsNone(ImageChops.difference(result, light(im)).getbbox())
            self.assertEqual(before, im.tobytes())

    def test_reject_bad_tile(self):
        with self.assertRaises(ValueError):
            tiled(Image.new("RGB", (12, 10)), lambda im: im)

    def test_last_tile_cancel(self):
        stop = threading.Event()

        def tile(im):
            stop.set()
            return im

        with self.assertRaises(CancelledError):
            tiled(Image.new("RGB", (15, 15)), tile, scale=1, cancel=stop)

    def test_cancel_before_start(self):
        stop = threading.Event()
        stop.set()
        with self.assertRaises(CancelledError):
            OneAtATime().run(lambda: self.fail("started"), stop, 2)

    def test_release_after_errors_and_timeout(self):
        slot = OneAtATime()
        stop = threading.Event()
        children = []

        def launch(code):
            def spawn():
                p = subprocess.Popen([sys.executable, "-B", "-c", code])
                children.append(p)
                return p
            return spawn

        with self.assertRaises(TimeoutError):
            slot.run(launch("import time; time.sleep(60)"), stop, .05)
        self.assertIsNotNone(children[-1].poll())
        with self.assertRaises(subprocess.CalledProcessError):
            slot.run(launch("raise SystemExit(2)"), stop, 5)
        slot.run(launch("pass"), stop, 5)

    def test_busy(self):
        slot = OneAtATime()
        stop = threading.Event()

        def outer():
            with self.assertRaises(RuntimeError):
                slot.run(lambda: self.fail("double start"), stop, 3)
            return subprocess.Popen([sys.executable, "-B", "-c", "pass"])

        slot.run(outer, stop, 5)

    def test_missing_and_oom_only(self):
        slot = OneAtATime()
        stop = threading.Event()
        starts = []

        def worker(code):
            def launch():
                self.assertTrue(all(p.poll() is not None for p in starts))
                p = subprocess.Popen([sys.executable, "-B", "-c", f"raise SystemExit({code})"])
                starts.append(p)
                return p
            return launch

        self.assertIn("未安装", slot.enhance(None, worker(0), stop, 5)[1])
        self.assertIn("显存不足", slot.enhance(worker(42), worker(0), stop, 5)[1])
        self.assertEqual(("model", ""), slot.enhance(worker(0), worker(0), stop, 5))
        with self.assertRaises(subprocess.CalledProcessError):
            slot.enhance(worker(1), worker(0), stop, 5)
        self.assertEqual(len(starts), 5)


if __name__ == "__main__":
    unittest.main()
