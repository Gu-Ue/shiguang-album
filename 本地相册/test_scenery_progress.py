"""Isolated progress protocol, estimator and cleanup checks."""
import http.client
import json
import tempfile
from io import BytesIO
from pathlib import Path
import unittest
from unittest.mock import patch

from PIL import Image
import fidelity
import scenery_worker as worker
import test_scenery_saved


class ProgressTests(unittest.TestCase):
    def test_reports_every_completed_tile_including_partial_edges(self):
        events = []
        source = Image.new("RGB", (450, 225))
        fidelity.tiled(source, fidelity.bicubic, core=224, progress=lambda n, total: events.append((n, total)))
        self.assertEqual(events, [(i, 6) for i in range(1, 7)])

    def test_estimate_from_completed_work_excludes_initialization(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "progress"
            records = []
            relay = worker._relay(path, records.append, "gpu")
            relay()
            progress = worker._Progress({"events": str(path)}, 100)
            with patch.object(worker, "monotonic", side_effect=[1000, 1000.1, 1001, 1001.01]):
                for i in range(1, 5):
                    progress.tile(i, 4)
            relay()
            relay()
            self.assertEqual([r["done"] for r in records], [1, 3, 4])
            self.assertIsNone(records[0]["eta"])
            self.assertEqual(records[1]["eta"], .7)
            self.assertEqual(records[-1]["device"], "gpu")

    def test_http_progress_is_opt_in_and_preserves_the_png(self):
        case = test_scenery_saved.SavedVersions()
        self.addCleanup(case.doCleanups)
        case.setUp()
        case.address = case.serve()
        req = dict(case.ref, center=None, progress=True, retain=True)
        self.assertIn("error", case.call("/api/scenery-preview", req, 400, False))
        c = http.client.HTTPConnection(*case.address, timeout=20)
        self.addCleanup(c.close)
        c.request("POST", "/api/scenery-preview", json.dumps(req), {"X-Album-Token": case.app.TOKEN})
        response = c.getresponse()
        self.assertEqual(response.status, 200)
        stages = []
        while True:
            line = json.loads(response.readline())
            if "progress" not in line:
                break
            stages.append(line["progress"]["stage"])
        self.assertEqual(stages[0], "prepare")
        self.assertIn("tiles", stages)
        self.assertEqual(stages[-3:], ["encode", "compare", "finish"])
        self.assertEqual(line["method"], "basic")
        with Image.open(BytesIO(response.read())) as im:
            self.assertEqual(im.size, (4096, 1365))
            im.verify()
        case.call("/api/scenery-change", dict(case.ref, action="discard", ticket=line["ticket"]))
        self.assertFalse(list(case.folder.iterdir()))
        error = case.call("/api/scenery-preview", dict(req, id="bad"))
        self.assertIn("error", json.loads(error))
        legacy = case.call("/api/scenery-preview", case.ref)
        self.assertEqual(json.loads(legacy.split(b"\n", 1)[0])["method"], "basic")
