"""Synthetic input and process outcomes only. No device, driver or weights needed."""
from concurrent.futures import CancelledError
import json
import os
from pathlib import Path
import subprocess
import tempfile
import threading
import unittest
from unittest import mock

from PIL import Image
import scenery_gpu as gpu
import scenery_worker as worker


class AccelerationTests(unittest.TestCase):
    def test_adapter_order_and_software_exclusion(self):
        gib = 1024 ** 3
        rows = [(0, "UMA", gib // 8, 0), (1, "software", 9 * gib, 2),
                (2, "remote", 8 * gib, 1)]
        self.assertIsNone(gpu.select_device(rows))
        self.assertEqual(gpu.select_device(rows + [(4, "dGPU", 4 * gib, 0),
                                                    (7, "small", 2 * gib, 0)]), 4)
        self.assertEqual(gpu.select_device([(0, "dGPU", 4 * gib, 0)]), 0)

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.src = self.root / "test.png"
        Image.new("RGB", (20, 18)).save(self.src)
        self.version = worker.fv.version("test", self.src.stat())
        (self.root / worker.WEIGHT_NAME).write_bytes(b"stub")

    def simulate(self, error):
        attempts, report = [], {}

        def run(start, cancel, timeout):
            with mock.patch.object(worker.subprocess, "Popen") as launch:
                start()
                cmd = launch.call_args.args[0]
                job = json.loads(cmd[-1])
            attempts.append((job["gpu"], job["strength"]))
            if job["gpu"]:
                if error == "cancel":
                    raise CancelledError()
                if error:
                    raise subprocess.CalledProcessError(error, cmd)
            Image.new("RGB", (40, 36)).save(job["out"])

        self.attempts = attempts
        with mock.patch.object(worker._SLOT, "run", side_effect=run):
            _, method, notice = worker.preview(self.src, "test", self.version, self.root,
                                               self.root, threading.Event(), strength="balanced",
                                               execution=report)
        self.assertEqual((method, notice), ("balanced", ""))
        return report["device"]

    @unittest.skipUnless(os.name == "nt", "Windows GPU worker")
    def test_gpu_and_cpu_retry_do_not_downgrade_model(self):
        self.assertEqual(self.simulate(None), "gpu")
        self.assertEqual(self.attempts, [(True, "balanced")])
        for code in [worker.NO_GPU, worker.GPU_RETRY, worker.MEMORY, 0xc0000005]:
            with self.subTest(code=code):
                self.assertEqual(self.simulate(code), "cpu" if code == worker.NO_GPU else "cpu_retry")
                self.assertEqual(self.attempts, [(True, "balanced"), (False, "balanced")])

    @unittest.skipUnless(os.name == "nt", "Windows GPU worker")
    def test_bad_input_and_cancellation_never_retry(self):
        for code in [worker.TOO_LARGE, worker.TRANSPARENT, worker.NO_SPACE, "cancel"]:
            with self.assertRaises(CancelledError if code == "cancel" else ValueError):
                self.simulate(code)
            self.assertEqual(self.attempts, [(True, "balanced")])
