"""Loopback, temporary Windows credentials and generated media only."""
from dataclasses import replace
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
from pathlib import Path
import tempfile
import threading
import unittest
from unittest.mock import patch

from assistant_connections import Connection, Connections, endpoint
from assistant_selection import Selection, Candidate
import books
import test_catalog


def fake(i, **kw):
    return Candidate("private-id-" + str(i), "private-version", 2025,
                     frozenset(("海边", "日落", "私人标签")), quality=100-i, **kw)


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        data = self.rfile.read(int(self.headers["Content-Length"])).decode()
        self.server.seen.append((self.path, bool(self.headers.get("Authorization")), data))
        self.send_response(self.server.status)
        self.send_header("Location", "/never-follow")
        self.end_headers()
        text = self.server.answer
        if self.path.endswith("/responses"):
            result = {"output": [{"type": "message", "content": [
                {"type": "output_text", "text": text}]}]}
        else:
            result = {"choices": [{"message": {"content": text}}]}
        self.wfile.write(json.dumps(result if text else {}).encode())


class Loopback(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.path = Path(tmp.name) / "test.bin"
        self.server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.server.status = 200
        self.server.seen = []
        threading.Thread(target=self.server.serve_forever, daemon=True,
                         kwargs={"poll_interval": .02}).start()
        self.addCleanup(self.server.server_close)
        self.addCleanup(self.server.shutdown)
        self.url = f"http://127.0.0.1:{self.server.server_port}/lab"
        self.store = Connections(self.path)
        self.a = Connection("模拟", self.url, "text/test", "chat", key="dummy-local-only")
        self.b = Connection("模拟", self.url + "/other/v1/", "model-two", "responses", anonymous=True)
        self.first = self.store.save(self.a)
        self.second = self.store.save(self.b)
        self.store.select(self.first)
        self.selection = Selection([fake(1, shareable=True), fake(2)])
        self.selection.refine("找海边日落 只看去年", 2026)

    def prepare(self):
        batch = self.selection.batch()
        self.server.answer = json.dumps(dict(title="海边", picks=list(batch.aliases)))
        return self.store.prepare(batch)

    def test_persist_switch_and_payload(self):
        third = self.store.save(replace(self.b, base=self.url + "/third"))
        self.store = Connections(self.path)
        self.assertEqual(len(self.store.summaries()), 3)
        self.assertNotIn(self.a.key, repr(self.store.summaries()))
        self.assertNotIn(self.a.key.encode(), self.path.read_bytes())
        self.assertNotIn(self.a.key, repr(self.a))
        stale = self.prepare()
        self.store.select(third)
        with self.assertRaises(ValueError):
            self.store.approve(stale, accept_unknown_cost=True)
        self.assertFalse(self.server.seen)
        for k, suffix, auth in [(self.first, "/lab/v1/chat/completions", True),
                                (self.second, "/lab/other/v1/responses", False),
                                (third, "/lab/third/v1/responses", False)]:
            self.store.select(k)
            review = self.prepare()
            self.assertEqual(review.count, 1)
            for forbidden in ("private-", "私人", "去年", "2025", "http:", self.a.key):
                self.assertNotIn(forbidden, review.text)
            proposal = self.store.approve(review, accept_unknown_cost=True)
            self.assertEqual(proposal.rows, (fake(1, shareable=True),))
            self.assertEqual(self.server.seen[-1], (suffix, auth, review.text))
            with self.assertRaises(ValueError):
                self.store.approve(review, accept_unknown_cost=True)
        self.assertEqual(len(self.server.seen), 3)
        self.store.disable(third)
        with self.assertRaises(ValueError):
            self.store.select(third)
        self.store.remove(self.first)
        self.assertEqual(len(Connections(self.path).summaries()), 2)

    def test_refusal_edited_review_or_removed_candidate_never_sent(self):
        with self.assertRaises(ValueError):
            self.store.approve(self.prepare())
        with self.assertRaises(ValueError):
            self.store.approve(replace(self.prepare(), text="edited"), accept_unknown_cost=True)
        stale = self.prepare()
        self.store.save(self.b, self.first)
        with self.assertRaises(ValueError):
            self.store.approve(stale, accept_unknown_cost=True)
        review = self.prepare()
        self.selection.exclude(fake(1).key)
        with self.assertRaises(ValueError):
            self.store.approve(review, accept_unknown_cost=True)
        with self.assertRaises(ValueError):
            self.store.prepare(self.selection.batch())
        self.assertEqual(self.server.seen, [])

    def test_address_change_needs_fresh_credentials_and_stale_reply_is_discarded(self):
        with self.assertRaises(ValueError):
            self.store.save(replace(self.a, base=self.url + "/other"), self.first)
        review = self.prepare()

        def late_reply(*args):
            self.store.select(self.second)
            return self.server.answer

        with patch("assistant_connections._send", side_effect=late_reply):
            with self.assertRaisesRegex(ValueError, "切换"):
                self.store.approve(review, accept_unknown_cost=True)
        review = self.prepare()
        self.store.cancel()
        with self.assertRaises(ValueError):
            self.store.approve(review, accept_unknown_cost=True)
        self.assertEqual(self.server.seen, [])

    def test_redirect_auth_and_bad_reply(self):
        for i, code in enumerate([302, 307, 401, 403, 500, 200], 1):
            review = self.prepare()
            self.server.status = code
            self.server.answer = ""
            with self.assertRaises(ValueError):
                self.store.approve(review, accept_unknown_cost=True)
            self.assertEqual(len(self.server.seen), i)

    def test_protocol_and_host_validation(self):
        self.assertEqual(endpoint("https://example.invalid/api/v1/", "responses"),
                         "https://example.invalid/api/v1/responses")
        for bad in ["http://example.invalid", "file:///test", "https://host/../v1",
                    "https://host/v1/responses", "https://host/v1/v1",
                    "https://x@host", "https://host:0", "https://host/a?key=no",
                    "https://host#fragment", "https://host\\foo", "https://host/\n"]:
            with self.assertRaises(ValueError):
                endpoint(bad, "chat")
        with self.assertRaises(ValueError):
            Connection("模拟", self.url, "test", "chat")


class LocalSelection(unittest.TestCase):
    def test_followup_count_year_exclusion_and_groups(self):
        rows = [fake(i, group=str(i // 2), screenshot=i == 5, shareable=True) for i in range(40)]
        rows.append(replace(fake(50), year=2024))
        s = Selection(rows)
        s.refine("找海边日落", 2026)
        s.exclude(rows[0].key)
        s.refine("只看去年", 2026)
        s.refine("排除截图，类似的留一张", 2026)
        chosen = s.refine("缩到 12 张", 2026)
        self.assertEqual(len(chosen), 12)
        self.assertEqual(len({r.group for r in chosen}), 12)
        self.assertTrue(all(r.year == 2025 and not r.screenshot for r in chosen))
        self.assertNotIn(rows[0], chosen)
        self.assertEqual(s.refine("只看今年", 2026), ())
        with self.assertRaises(ValueError):
            s.review(name="无结果")

    def test_fixed_chinese_filters(self):
        rows = [
            replace(fake(0), year=2024, group="a"),
            replace(fake(1), group="a"),
            replace(fake(2), tags=frozenset(["海边"]), screenshot=True),
            replace(fake(3), tags=frozenset(["山景"]), year=2026),
            replace(fake(4), tags=frozenset(["日落"]), year=2023),
        ]
        cases = [
            ("找海边日落", [0, 1]), ("找海边", [0, 1, 2]), ("找日落", [0, 1, 4]),
            ("只看去年", [1, 2]), ("2024年海边", [0]), ("今年山景", [3]),
            ("找海边，排除截图", [0, 1]), ("类似的留一张", [0, 2, 3, 4]),
            ("找海边，最多 1 张", [0]), ("2023年山景", []),
            ("找湖泊", []), ("去年海边或今年山景", None), ("只选 0 张", None),
            ("排除日落", None), ("找海边，最多 2 张，缩到 1 张", None),
        ]
        for instruction, expected in cases:
            with self.subTest(instruction=instruction):
                session = Selection(rows)
                if expected is None:
                    with self.assertRaises(ValueError):
                        session.refine(instruction, 2026)
                else:
                    self.assertEqual(session.refine(instruction, 2026), tuple(rows[i] for i in expected))

    def test_reject_out_of_scope_overflow_tool_and_stale(self):
        s = Selection([fake(1, shareable=True)])
        batch = s.batch()
        alias = batch.aliases[0]
        for invalid in [dict(picks=[alias], delete=True), dict(picks=[alias, alias]),
                        dict(picks=["not-a-candidate"]), dict(picks=[{}]), dict(picks="all")]:
            with self.assertRaises(ValueError):
                batch.parse(json.dumps(dict(title="test", **invalid)))
        p = batch.parse(json.dumps(dict(title="test", picks=[alias])))
        s.exclude(p.rows[0].key)
        with self.assertRaises(ValueError):
            s.review(p)

    def test_only_confirmed_current_authorized_selection_writes_once(self):
        lib = test_catalog.Library()
        lib.setUp()
        self.addCleanup(lib.doCleanups)
        app = lib.app
        key, row = next(iter(app.INDEX.items()))
        before = lib.src.read_bytes()
        s = Selection([replace(fake(1), key=key, version=row["version"])])
        proposal = s.review(name="样本")
        allow = lambda k: k == key
        with self.assertRaises(ValueError):
            s.confirm(app, proposal, allow)
        with self.assertRaises(ValueError):
            s.confirm(app, proposal, lambda k: False, approved=True)
        self.assertEqual(books.snapshot(app), {})
        result = s.confirm(app, proposal, allow, approved=True)
        self.assertEqual(s.confirm(app, proposal, allow, approved=True), result)
        self.assertEqual(books.snapshot(app), {"样本": [key]})
        self.assertEqual(lib.src.read_bytes(), before)
        s.refine("只看去年", 2026)
        with self.assertRaises(ValueError):
            s.confirm(app, s.review(name="样本"), allow, approved=True)
        lib.src.write_bytes(before + b"change")
        with self.assertRaises(ValueError):
            s.confirm(app, s.review(name="新相册"), allow, approved=True)
        self.assertEqual(books.snapshot(app), {"样本": [key]})
