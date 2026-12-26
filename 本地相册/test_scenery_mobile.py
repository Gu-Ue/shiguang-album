import hashlib
from pathlib import Path
from types import SimpleNamespace
import tempfile
import threading
import time
from unittest import TestCase, mock
import numpy as np
from PIL import Image
import fidelity
import file_versions as fv
import scenery_mobile as mobile
import scenery_saved


class Resumable(TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        # Windows hosted runners may return an 8.3 TEMP alias. Match app.ROOT.
        folder = Path(temp.name).resolve(strict=True)
        self.image = folder / "sample.jpg"
        Image.linear_gradient("L").resize((72, 58)).convert("RGB").save(self.image)
        self.digest = hashlib.sha256(self.image.read_bytes()).digest()
        key = "1"*24
        version = fv.version(key, self.image.stat())
        row = dict(id=key, version=version, video=False)
        self.app = SimpleNamespace(DATA=folder, LOCK=threading.RLock(), READY=True, SCANNING=False,
                                   checked_item=lambda *_: (row,self.image), INDEX={key:row}, REVISION=0)
        self.grant = mobile.Session(self.app)
        self.addCleanup(self.grant.close)
        self.state = SimpleNamespace(catalog=([row],{}))
        self.body = dict(action="enhance",id=key,version=version,job="2"*32,strength="archive")

    def send(self, op, **changes):
        return self.grant.request(self.state,dict(self.body,op=op,**changes))

    def wait(self):
        for _ in range(400):
            value = self.send("status")
            if value["state"]!="running":
                return value
            time.sleep(.05)
        self.fail("preview did not complete")

    def test_resume_repeat_and_remove(self):
        self.assertEqual(self.send("start")["state"],"running")
        self.send("start")
        result = self.wait()
        self.assertEqual(result["state"],"ready",result.get("error"))
        self.assertTrue(result["comparison"])
        self.assertEqual(result["method"],"denoise")
        self.assertEqual(self.send("status"),result)
        self.assertEqual(self.send("status",job="3"*32)["state"],"expired")
        self.assertRaises(ValueError,self.send,"save",id="a"*24)
        self.assertRaises(ValueError,self.send,"start",job="4"*32)
        self.assertFalse(scenery_saved.index(self.app))
        saved=self.send("save")
        self.assertEqual(saved,self.send("save"))
        self.assertEqual(self.app.REVISION,1)
        self.assertEqual(self.send("status"),saved)
        scenery_saved.change(self.app,dict(action="remove",ticket=saved["enhanced"],
                                          id=self.body["id"],version=self.body["version"]))
        self.assertEqual(hashlib.sha256(self.image.read_bytes()).digest(),self.digest)

    def test_cancel_expiry_and_invalid_sources(self):
        self.assertRaises(ValueError,self.send,"start",version="e"*32)
        self.assertRaises(ValueError,self.send,"start",path="outside")
        self.assertRaises(ValueError,self.send,"start",strength="invalid")
        self.send("start")
        self.assertEqual(self.send("cancel")["state"],"cancelled")
        self.assertEqual(self.send("save")["state"],"expired")
        self.assertFalse(scenery_saved.index(self.app))

    def test_failure_and_retry(self):
        with mock.patch.object(mobile.scenery_preview,"compare",side_effect=OSError("private path")):
            self.send("start")
            response=self.wait()
            self.assertEqual(response["state"],"failed")
            self.assertNotIn("private",str(response))
        self.send("start",job="a"*32)
        self.grant.close()
        self.assertFalse(scenery_saved.index(self.app))

    def test_archive_edge_and_tile_safety(self):
        pixels=np.random.default_rng(9).integers(75,105,(125,142,3),dtype=np.uint8)
        pixels[:,70:72]=255
        rgb=Image.fromarray(pixels)
        def render(im):
            base=fidelity.bicubic(im)
            return fidelity.archival(im,Image.new("RGB",base.size,"red"))
        out=np.asarray(render(rgb)).astype(int)
        base=np.asarray(fidelity.bicubic(rgb)).astype(int)
        self.assertLessEqual(np.abs(out-base).max(),8)
        self.assertTrue(np.array_equal(out[:,140:144],base[:,140:144]))
        self.assertTrue(np.array_equal(out,np.asarray(fidelity.tiled(rgb,render,core=40))))
