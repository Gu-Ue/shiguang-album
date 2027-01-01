"""Only generated media. The same number must never start referring to a different item."""
from threading import Event
from unittest import TestCase
from unittest.mock import patch
import assistant_desk as desk
import assistant_mcp as mcp
import test_assistant_desk


class Ordinals(TestCase):
    setUp = test_assistant_desk.Desktop.setUp
    send = test_assistant_desk.Desktop.send

    def session(self, mobile=False, video=False):
        scope = self.ids[1:6]
        if video:
            for key in scope:
                self.app.INDEX[key].update(name="sample.mp4", video=True, seconds=40)
        s = mcp.Server(self.app, desk.fresh(ids=scope), Event(), private=True, mobile=mobile)
        s.start()
        s.tool("search_video" if video else "search_photos", {})
        self.assertGreaterEqual(len(s.chat["rows"]), 3)
        return s

    def test_changed_photo_cannot_shift_number_or_narrow_draft(self):
        for mobile in (False, True):
            s = self.session(mobile)
            rows = list(s.chat["rows"])
            self.app.INDEX[rows[0]["id"]]["version"] += "-changed"
            for name, args in [("show_photo", dict(number=1)), ("similar_photos", dict(number=1)),
                               ("propose_album_cover", dict(number=1)), ("propose_album", dict(title="海边"))]:
                with self.subTest(name=name, mobile=mobile):
                    self.assertRaises(ValueError, s.tool, name, args)
            self.assertEqual(rows, s.chat["rows"])
            self.assertIsNone(s.focus)
            s.tool("search_photos", dict(reset=True))
            s.tool("show_photo", dict(number=1))
            self.assertEqual(s.focus, s.chat["rows"][0]["id"])

    def test_removed_photo_cannot_shift_comparison(self):
        s = self.session()
        first = s.chat["rows"][0]["id"]
        s.chat["omitted"].append(first)
        for name, args in [("compare_photos", {}), ("zoom_photo", dict(percent=150)),
                           ("propose_tags", dict(tag="旅行")), ("propose_favorites", {})]:
            with self.subTest(name=name):
                self.assertRaises(ValueError, s.tool, name, args)
        self.assertFalse(s.ui)
        self.assertFalse(s.chat["proposal"])

    def test_video_change_does_not_retarget_play_or_seek(self):
        s = self.session(video=True)
        s.tool("play_video", dict(number=2))
        first = s.chat["rows"][0]["id"]
        self.app.INDEX[first]["version"] += "-changed"
        self.assertRaises(ValueError, s.tool, "play_video", dict(number=1))
        self.assertRaises(ValueError, s.tool, "seek_video", dict(number=1, seconds=15))
        self.assertEqual(len(s.ui), 1)

    def test_excluded_video_not_restored_by_another_search(self):
        s = self.session(video=True)
        first = s.chat["rows"][0]["id"]
        s.chat["filters"]["excluded"] = [first]
        s.tool("search_video", {})
        self.assertNotIn(first, [row["id"] for row in s.chat["rows"]])

    def test_expired_while_waiting_does_not_start_work(self):
        token = self.send("grant")["grant"]
        g = self.app._assistant.grant
        with patch.object(mcp, "monotonic", side_effect=[g.until-1, g.until, g.until]), patch.object(g.server, "rpc") as rpc:
            self.assertRaises(ValueError, g.exchange, dict(token=token, rpc={}))
            rpc.assert_not_called()

    def test_queued_import_rechecks_grant(self):
        self.send("grant")
        g = self.app._assistant.grant
        g.server.start()
        g.server.tool("search_photos", dict(limit=3))
        with patch.object(mcp, "monotonic", return_value=g.until):
            self.rejected("import_proposal")

    rejected = test_assistant_desk.Desktop.rejected

    def test_only_mobile_catalog_can_dispatch_on_phone(self):
        phone = self.session(mobile=True)
        desktop = self.session()
        blocked = set(desktop.tools) - set(phone.tools)
        self.assertEqual(len(blocked), 31)
        with patch.object(phone, "invoke") as invoke:
            for name in blocked:
                self.assertRaises(ValueError, phone.tool, name, {})
            invoke.assert_not_called()

    def test_stop_blocks_every_catalog_entry(self):
        for mobile in (True, False):
            s = self.session(mobile=mobile)
            s.stop.set()
            with patch.object(s, "invoke") as invoke:
                for name in s.tools:
                    self.assertRaises(ValueError, s.tool, name, {})
                invoke.assert_not_called()
