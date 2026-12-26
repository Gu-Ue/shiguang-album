"""End-to-end checks against an isolated generated library and loopback server."""
from concurrent.futures import ThreadPoolExecutor, CancelledError
from hashlib import sha256
import http.client
from http.server import ThreadingHTTPServer
from io import BytesIO
import json
import os
from pathlib import Path
import sys
from threading import Event, Thread
import unittest
from unittest.mock import patch

from PIL import Image
import scenery_saved as saved
import scenery_preview
import test_catalog


class SavedVersions(unittest.TestCase):
    def setUp(self):
        self.lib = test_catalog.Library()
        self.lib.setUp()
        self.addCleanup(self.lib.doCleanups)
        self.src = self.lib.src
        Image.linear_gradient("L").resize((1080, 720)).convert("RGB").save(self.src)
        self.before = sha256(self.src.read_bytes()).digest()
        self.app = self.lib.app
        self.app.scan()
        self.key, self.row = next(iter(self.app.INDEX.items()))
        self.ref = dict(id=self.key, version=self.row["version"])
        self.folder = self.app.DATA / saved.FOLDER
        self.addCleanup(self.cleanup)

    def cleanup(self):
        for identity in list(saved._DRAFTS):
            if identity[0] == self.folder:
                saved._discard(self.app, identity)

    def draft(self):
        packet = scenery_preview.compare(self.app, dict(self.ref, center=None, retain=True), Event())
        header, image = packet.split(b"\n", 1)
        info = json.loads(header)
        self.assertEqual(info["method"], "basic")
        self.assertEqual(Image.open(BytesIO(image)).size, (4096, 1365))
        return dict(self.ref, action="save", ticket=info["ticket"])

    def serve(self):
        ctx = patch.dict(sys.modules, {self.app.__name__: self.app})
        ctx.start()
        self.addCleanup(ctx.stop)
        server = ThreadingHTTPServer(("127.0.0.1", 0), self.app.Handler)
        Thread(target=server.serve_forever, kwargs={"poll_interval": .03}, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        return server.server_address

    def call(self, route, data=None, status=200, authorized=True):
        c = http.client.HTTPConnection(*self.address, timeout=20)
        try:
            c.request("GET" if data is None else "POST", route,
                      None if data is None else json.dumps(data),
                      {"X-Album-Token": self.app.TOKEN if authorized else "invalid"})
            resp = c.getresponse()
            raw = resp.read()
            self.assertEqual(resp.status, status, raw[:160])
            return json.loads(raw) if resp.getheader("Content-Type", "").startswith("application/json") else raw
        finally:
            c.close()

    def test_save_read_restart_rescan_remove_no_model(self):
        self.address = self.serve()
        msg = self.call("/api/scenery-preview", dict(self.ref, center=None, retain=True))
        info = json.loads(msg.split(b"\n", 1)[0])
        ticket = info["ticket"]
        req = dict(self.ref, ticket=ticket, action="save")
        self.assertEqual(self.call("/api/library")["enhanced"], {})
        self.call("/api/scenery-change", req, 400, False)
        self.assertEqual(saved.index(self.app), {})
        with patch.object(scenery_preview.worker, "preview", side_effect=AssertionError("rerender")):
            saved_once = self.call("/api/scenery-change", req)
            self.assertFalse(saved_once["backedUp"])
            self.assertEqual(self.call("/api/scenery-change", req), saved_once)
            self.assertEqual(len(list(self.folder.iterdir())), 1)
            self.app.scan()
            self.app = self.lib.open(self.lib.root, self.lib.data)
            self.address = self.serve()
            saved.startup(self.app)
            catalog = self.call("/api/library")
            self.assertEqual(catalog["total"], 1)
            self.assertEqual(catalog["enhanced"], {self.key: ticket})
            self.assertEqual(catalog["items"][0]["version"], self.ref["version"])
            suffix = self.key + "?v=" + self.ref["version"]
            self.assertEqual(self.call("/media/" + suffix), self.src.read_bytes())
            for prefix in ("media", "fit/1200x800", "compare", "thumb"):
                raw = self.call("/" + prefix + "/" + suffix + "&enhanced=" + ticket)
                with Image.open(BytesIO(raw)) as img:
                    img.load()
                    self.assertEqual(img.size, (480, 320) if prefix == "thumb" else (2160, 1440))
                    self.assertFalse(img.getexif())
            self.call("/media/" + suffix + "&enhanced=" + "a"*32 + "-basic", status=400)
            self.call("/api/scenery-change", dict(req, action="remove"))
            self.assertEqual(self.call("/api/library")["enhanced"], {})
            self.call("/media/" + suffix + "&enhanced=" + ticket, status=400)
            self.assertEqual(self.call("/media/" + suffix), self.src.read_bytes())
            self.assertEqual(list(self.folder.iterdir()), [])
            self.assertEqual(sha256(self.src.read_bytes()).digest(), self.before)

    def test_concurrent_save_and_stale_delete(self):
        body = self.draft()
        with ThreadPoolExecutor(max_workers=2) as pool:
            results = list(pool.map(lambda _: saved.change(self.app, body), range(2)))
        self.assertEqual(results[0], results[1])
        self.assertEqual(len(list(self.folder.iterdir())), 1)
        stale = dict(body, action="remove", ticket="f"*32 + "-basic")
        with self.assertRaises(ValueError):
            saved.change(self.app, stale)
        self.assertEqual(saved.index(self.app), {self.key: body["ticket"]})
        self.src.write_bytes(self.src.read_bytes() + b"changed")
        self.app.scan()
        self.assertEqual(saved.index(self.app), {})
        with self.assertRaises(ValueError):
            saved.change(self.app, body)

    def test_local_cancel_stale_and_no_path_input(self):
        with self.assertRaises(ValueError):
            scenery_preview.compare(self.app, dict(self.ref, retain=True), Event())
        cancelled = Event()
        cancelled.set()
        with self.assertRaises(CancelledError):
            scenery_preview.compare(self.app, dict(self.ref, center=None, retain=True), cancelled)
        self.assertFalse(list(self.folder.iterdir()))
        body = self.draft()
        for invalid in [dict(ticket=".."), dict(path="full.png"), dict(action="delete"),
                        dict(id="../"), dict(version="")]:
            with self.assertRaises(ValueError):
                saved.change(self.app, dict(body, **invalid))
        self.src.write_bytes(self.src.read_bytes() + b"changed")
        with self.assertRaises(ValueError):
            saved.change(self.app, body)
        saved.change(self.app, dict(body, action="discard"))
        self.assertFalse(list(self.folder.iterdir()))

    def test_failed_commit_and_damaged_draft_do_not_publish(self):
        body = self.draft()
        with patch.object(Path, "rename", side_effect=OSError("no space")):
            with self.assertRaises(OSError):
                saved.change(self.app, body)
        self.assertEqual(saved.index(self.app), {})
        next(self.folder.glob(".draft-*/*.png")).write_bytes(b"bad")
        with self.assertRaises(ValueError):
            saved.change(self.app, body)
        self.assertEqual(saved.index(self.app), {})
        saved.change(self.app, dict(body, action="discard"))
        self.assertEqual(sha256(self.src.read_bytes()).digest(), self.before)

    def test_interrupted_job_cleanup_ignores_unrelated_files(self):
        draft = self.folder / (".draft-" + "a"*32)
        draft.mkdir(parents=True)
        (draft / "full.png").write_bytes(b"partial")
        (draft / "thumb.jpg").touch()
        other = self.folder / "other.png"
        other.write_bytes(b"keep")
        saved.startup(self.app)
        self.assertFalse(draft.exists())
        self.assertEqual(other.read_bytes(), b"keep")
