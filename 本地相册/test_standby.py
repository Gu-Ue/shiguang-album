"""Isolated, synthetic paired-device and expiry tests. No login registration or real library."""
import hashlib
import hmac
import io
import json
import os
from pathlib import Path
import secrets
from types import SimpleNamespace
import tempfile
import time
import unittest
from unittest.mock import patch

import test_support
import standby as wake
import wireless


class Lifetime(unittest.TestCase):
    def setUp(self):
        self.now = 0
        self.sessions = wake.Sessions(lambda: self.now)

    def test_start_without_authenticated_activity(self):
        self.now = 59
        self.assertTrue(self.sessions.keep())
        self.now = 60
        self.assertFalse(self.sessions.keep())

    def test_video_requires_real_advancement_and_expires_on_network_loss(self):
        s = self.sessions
        s.touch("a")
        s.media("a", "movie", 3600)
        for self.now in range(60, 1260, 60):
            self.assertTrue(s.playing("a", "movie", self.now * 1000))
            self.assertTrue(s.keep())
        self.now = 1400
        self.assertFalse(s.playing("a", "movie", 1200000))
        self.assertFalse(s.playing("b", "movie", 1250000))
        self.assertFalse(s.playing("a", "unknown", 1250000))
        self.assertFalse(s.playing("a", "movie", 4200000))
        self.now = 1500
        self.assertFalse(s.keep())

    def test_active_verification_and_parallel_devices(self):
        s = self.sessions
        with s.task("a"):
            self.now = 330
            self.assertTrue(s.keep())
            s.touch("b")
            s.disconnect("a")
            self.now = 360
            self.assertTrue(s.keep())
        self.assertTrue(s.keep())
        s.disconnect("b")
        self.now += 9
        self.assertTrue(s.keep())
        self.now += 1
        self.assertFalse(s.keep())

    def test_foreground_checks_require_advancing_verified_bytes(self):
        s = self.sessions
        lease = s.begin("a")
        for self.now in range(60, 1800, 60):
            self.assertTrue(s.progress("a", lease, self.now * 1000))
            self.assertFalse(s.progress("a", lease, self.now * 1000))
            self.assertFalse(s.progress("b", lease, self.now * 1000))
        self.now = 1800
        self.assertFalse(s.progress("a", lease, 1800000))
        self.assertFalse(s.permits("a", lease))

    def test_slow_verification_survives_other_device_activity(self):
        s = self.sessions
        lease = s.begin("a")
        with s.task("a"):
            self.now = 430
            s.begin("b")
            self.assertTrue(s.permits("a", lease))
        self.now += 299
        self.assertTrue(s.keep())
        self.now += 1
        self.assertFalse(s.keep())

    def test_cannot_renew_or_borrow_a_lease(self):
        s = self.sessions
        first = s.begin("a")
        other = s.begin("b")
        self.assertFalse(s.permits("a", other))
        for self.now in range(1, 1800, 100):
            s.touch("a")
            self.assertTrue(s.permits("a", first))
            self.assertIsNone(s.begin("a"))
        self.now = 1800
        self.assertFalse(s.permits("a", first))
        replacement = s.begin("a")
        self.assertNotEqual(first, replacement)
        self.assertFalse(s.permits("a", first))
        s.stop()
        self.assertFalse(s.permits("a", replacement))
        self.assertIsNone(s.begin("a"))


class Control(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        # Match app.py even when Windows gives the runner an 8.3 TEMP alias.
        base = Path(tmp.name).resolve(strict=True)
        env = patch.dict(os.environ, LOCALAPPDATA=str(base), ALBUM_ROOT=str(base),
                         ALBUM_DATA=str(base / "data"))
        env.start()
        self.addCleanup(env.stop)
        self.dir = wake.folder()
        self.dir.mkdir()
        self.a, self.b = secrets.token_urlsafe(32), secrets.token_urlsafe(32)
        self.keys = [hashlib.sha256(t.encode()).hexdigest() for t in (self.a, self.b)]
        wake.save(self.dir / "devices.json", self.keys)
        self.host = "192.168.5.4"
        self.peer = "192.168.5.3"
        self.cfg = dict(generation=secrets.token_hex(16), host=self.host,
                        remote="100.80.0.2", paused=False)
        wake.save(self.dir / "standby.json", self.cfg)
        self.s = wake.Sessions()

    def test_only_current_pair_and_selected_route_can_start(self):
        def issue(key, host, peer, age=0):
            now = int(time.time()) - age
            data = f"SGW1|{peer}|{host}|{now}|{secrets.token_hex(16)}"
            sig = hmac.digest(bytes.fromhex(key), data.encode(), "sha256").hex()
            wake.save(self.dir / "standby-request.json",
                      dict(self.cfg, packet=data+"|"+sig, at=now))
            return wake.pending()

        key = self.keys[0]
        self.assertEqual(issue(key, self.host, self.peer), (self.host, self.peer, key))
        self.assertIsNone(wake.pending())
        self.assertIsNotNone(issue(key, self.cfg["remote"], "100.80.0.3"))
        self.assertIsNone(issue(key, self.cfg["remote"], self.peer))
        self.assertIsNone(issue(key, self.host, "1.1.1.1"))
        self.assertIsNone(issue(key, self.host, self.peer, 90))
        self.assertIsNone(issue(secrets.token_hex(32), self.host, self.peer))
        wake.change("pause-wake", "", "", [], self.s)
        self.assertIsNone(issue(key, self.host, self.peer))
        wake.save(self.dir / "standby.json", self.cfg)
        wake.save(self.dir / "devices.json", [])
        self.assertIsNone(issue(key, self.host, self.peer))

    def test_arm_revoke_disable_and_login_are_separate(self):
        label = wake.identifier(self.keys[0])
        with patch.object(wake, "registration") as registration, patch.object(wake, "status", return_value="ready"):
            self.assertFalse(wake.grants())
            wake.change("grant", "", label, [], self.s)
            self.assertEqual(wake.grants(), {label})
            lease = self.s.begin(self.keys[0])
            self.assertTrue(wake.panel(self.s)["devices"][0]["remaining"] > 0)
            wake.change("revoke", "", label, [], self.s)
            self.assertFalse(self.s.permits(self.keys[0], lease))
            registration.assert_not_called()
            wake.change("login", "", "", [], self.s)
            registration.assert_called_once_with(True)
            wake.change("disable", "", "", [], self.s)
            registration.assert_called_with(False)
            self.assertEqual(wake.settings(), {})
            self.assertEqual(wake.device_keys(), self.keys)

    def test_bridge_blocks_unknown_device_remote_writes_and_manual_fallback(self):
        import phone_control
        b = phone_control.b
        st = SimpleNamespace(tokens=self.keys, sessions=self.s, upload_until=0, books_allowed=False)
        h = object.__new__(b.Handler)
        h.server = SimpleNamespace(state=st, local_ip=self.host)
        h.client_address = (self.peer, 1111)
        h.reply = lambda body=None, mime=None, status=200: (status, body)
        def post(path, token, lease=None):
            h.path = path
            h.headers = {"Authorization": "Bearer "+token, "Content-Length": "2"}
            if lease is not None:
                h.headers["X-Album-Lease"] = lease
            h.rfile = io.BytesIO(b"{}")
            return h.do_POST()
        with patch.object(wake, "status", return_value="ready"):
            self.assertEqual(post("/wake/backup", self.a)[0], 403)
            wake.change("grant", "", wake.identifier(self.keys[0]), [], self.s)
            self.assertEqual(post("/wake/backup", self.b)[0], 403)
            self.assertEqual(post("/wake/backup", "unknown")[0], 401)
            h.client_address = ("100.80.0.3", 1111)
            self.assertEqual(post("/wake/backup", self.a)[0], 403)
            h.client_address = (self.peer, 1111)
            code, reply = post("/wake/backup", self.a)
            self.assertEqual(code, 200)
            lease = reply["lease"]
            self.assertEqual(post("/wake/backup", self.a)[0], 409)
            self.assertEqual(post("/upload/plan", self.b, lease)[0], 403)
            self.assertEqual(post("/upload/plan", self.a)[0], 403)
            self.assertEqual(post("/books", self.a, lease)[0], 403)
            self.assertEqual(post("/upload/marks", self.a, lease)[0], 403)
            with patch.object(wireless, "receive", return_value={"ok":True}):
                self.assertEqual(post("/upload/finish", self.a, lease)[0], 200)
            st.upload_until = time.monotonic()+1800
            self.assertEqual(post("/upload/plan", self.a, lease)[0], 403)
            self.assertFalse(self.s.permits(self.keys[0], lease))

    def test_interrupt_at_verification_keeps_checkpoint_and_original(self):
        app = SimpleNamespace(READY=True, SCANNING=False, EXTS={".jpg"},
                              DATA=self.dir / "data", ROOT=self.dir / "root")
        blob = b"synthetic" * 500
        source = self.dir / "phone.jpg"
        source.write_bytes(blob)
        digest = hashlib.sha256(blob).hexdigest()
        meta = dict(size=len(blob), hash=digest, ext=".jpg", offset=0)
        state = SimpleNamespace()
        send = lambda pos, raw, guard: wireless.receive(
            app, state, "chunk", dict(meta, offset=pos), raw, device=self.keys[0], guard=guard)
        self.assertEqual(send(0, blob[:71], lambda: True)["offset"], 71)
        calls = iter([True, False])
        with self.assertRaises(ValueError):
            send(71, blob[71:], lambda: next(calls))
        self.assertFalse(list(app.ROOT.rglob("*.jpg")))
        self.assertEqual(send(71, blob[71:], lambda: True)["verified"], digest)
        self.assertEqual([p.read_bytes() for p in app.ROOT.rglob("*.jpg")], [blob])
        self.assertEqual(source.read_bytes(), blob)



class BackendWatch(unittest.TestCase):
    def setUp(self):
        import importlib.util
        import sys
        self.sys = sys
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        spec = importlib.util.spec_from_file_location("isolated_watch", Path(__file__).with_name("app.py"))
        self.app = importlib.util.module_from_spec(spec)
        with patch.dict(os.environ, ALBUM_DATA=tmp.name, ALBUM_ROOT=tmp.name):
            spec.loader.exec_module(self.app)
        self.app.READY = True
        self.app.CLOSED_AT = time.monotonic() - 60

    def test_partial_imports_do_not_disable_wake(self):
        from unittest.mock import Mock
        mod = SimpleNamespace()
        hub = SimpleNamespace(process=None, tick=Mock(return_value=False))
        with patch.dict(self.sys.modules, phone_control=mod, studio=SimpleNamespace()), \
                patch.object(wake, "folder", return_value=self.root):
            self.assertTrue(self.app.keep_backend(wake, False))
            mod.hub = hub
            self.assertTrue(self.app.keep_backend(wake, False))
            self.sys.modules.pop("studio")
            self.assertFalse(self.app.keep_backend(wake, False))
            self.assertEqual(hub.tick.call_count, 2)

    def test_transient_tick_error_recovers_and_does_not_log_private_input(self):
        from unittest.mock import Mock
        hub = SimpleNamespace(process=None, tick=Mock(side_effect=[OSError("private input"), True, False]))
        server = Mock()
        with patch.dict(self.sys.modules, phone_control=SimpleNamespace(hub=hub), studio=None), \
                patch.object(wake, "folder", return_value=self.root), \
                patch.object(time, "sleep", side_effect=[None]*3+[SystemExit()]):
            self.app.supervise(server)
        server.shutdown.assert_called_once()
        self.assertEqual(hub.tick.call_count, 3)
        fault = json.loads((self.root / "standby-watch.json").read_text())
        self.assertEqual(set(fault), {"at","error"})
        self.assertEqual(fault["error"], "OSError")

    def test_late_signal_prevents_idle_exit(self):
        def late(_):
            (self.root / "standby-request.json").write_text("{}")
            return False
        hub = SimpleNamespace(process=None, tick=late)
        with patch.dict(self.sys.modules, phone_control=SimpleNamespace(hub=hub), studio=None), \
                patch.object(wake, "folder", return_value=self.root):
            self.assertTrue(self.app.keep_backend(wake, True))
