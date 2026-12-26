"""Exercise every extended MCP action on a disposable gallery."""
from datetime import date
from threading import Event
from unittest import TestCase
from unittest.mock import patch
import json
import time
import zipfile
import io

from PIL import Image
import assistant_actions as actions
import assistant_connections as api
import assistant_desk as desk
import assistant_mcp as mcp
import catalog
import studio
import test_assistant_tools


class Actions(TestCase):
    setUp = test_assistant_tools.Tools.setUp
    send = test_assistant_tools.Tools.send
    rejected = test_assistant_tools.Tools.rejected
    bind = test_assistant_tools.Tools.bind
    accept = test_assistant_tools.Tools.accept

    def server(self, ids=None, mobile=False):
        s = mcp.Server(self.app, desk.fresh(ids=ids), Event(), private=True, mobile=mobile)
        self.assertEqual(len(s.start()), 19 if mobile else 46)
        return s

    def local(self, text):
        return self.send("chat", text=text, offline=True)["chat"]

    def test_extended_catalog_and_scopes(self):
        app = self.app
        ids = self.ids[:6]
        clip = self.ids[7]
        self.local("找海边日落")
        self.local("建册 旅行")
        members = [r["id"] for r in self.send("open")["chat"]["rows"]]
        self.send("confirm", ids=members, title="旅行")
        app.INDEX[clip].update(name="sample.3gp", video=True, seconds=35)
        app.INDEX[ids[0]].update(place="武汉", sha256="sample")
        app.INDEX[ids[1]].update(sha256="sample")
        for key in ids[2:]:
            app.INDEX[key]["sha256"] = key
        for key in ids:
            app.INDEX[key]["date"] = f"{date.today().year-1}-10-10 11:32:22"
        self.assertRaises(ValueError, self.server(ids, True).tool, "propose_export", {})
        self.assertRaises(ValueError, self.server(ids).tool, "navigate", dict(page="我的相册"))
        self.assertRaises(
            ValueError, self.server(ids).tool, "propose_smart_album", dict(title="全库", year=2025)
        )
        self.assertEqual(self.server(ids).tool("search_video", {})["候选数量"], 0)
        seen = set()

        def call(s, name, **kw):
            seen.add(name)
            return s.tool(name, kw)

        for name, params in [
            ("search_location", dict(query="武汉")),
            ("search_text", dict(query="车票")),
            ("search_people", dict(query="小林")),
            ("search_timeline", dict(start="2000-01-01")),
            ("find_memories", dict(month=10, day=10)),
            ("find_low_quality", {}),
            ("select_best_shot", {}),
            ("find_duplicates", {}),
            ("search_events", {}),
        ]:
            with self.subTest(name=name), patch.object(
                app.people, "list_groups", return_value={"groups": [dict(name="小林", ids=[ids[2]])]}
            ), patch.object(desk, "quality_stats", return_value={ids[3]: dict(ocr="车票")}):
                s = self.server(ids)
                data = call(s, name, **params)
                if name != "search_events":
                    self.assertGreater(data["候选数量"], 0)
                self.assertLessEqual({r["id"] for r in s.chat["rows"]}, set(ids))
        s = self.server()
        call(s, "navigate", page="我的相册")
        call(s, "open_album", album="旅行")
        self.assertEqual({r["id"] for r in s.chat["rows"]}, set(members) - {clip})
        call(s, "propose_smart_album", title="动态", query="海边")
        call(s, "search_video", format="3gp", min_seconds=20)
        self.assertEqual([r["id"] for r in s.chat["rows"]], [clip])
        call(s, "play_video")
        call(s, "seek_video", seconds=15)
        self.assertEqual(s.ui[-1]["id"], clip)
        s = self.server(ids)
        s.tool("search_photos", dict(query="海边", limit=4))
        for name, args in [
            ("compare_photos", {}),
            ("propose_tags", dict(tag="合成")),
            ("propose_album_cover", {}),
            ("propose_date_fix", dict(day="2020-10-10")),
            ("preview_enhancement", dict(strength="B")),
            ("propose_batch_enhancement", {}),
            ("propose_export", {}),
            ("change_layout", dict(layout="瀑布流")),
            ("set_sort", dict(order="按文件名")),
            ("zoom_photo", dict(percent=150)),
            ("rotate_view", {}),
            ("start_slideshow", {}),
            ("assess_quality", {}),
            ("recommend_enhancement", {}),
            ("compare_enhancement", {}),
        ]:
            with self.subTest(name=name):
                call(s, name, **args)
        self.assertIn(s.focus, ids)
        self.assertEqual(len(s.chat["plan"]["ids"]), 4)
        folder = app.DATA / "U盘备份"
        folder.mkdir(exist_ok=True)
        (folder / "状态.json").write_text('{"phase":"complete","files":1}', "utf8")
        (folder / "原件清单.json").write_text("[]", "utf8")
        (folder / "传输记录.jsonl").write_text("", "utf8")
        for name in (
            "enhancement_status",
            "device_status",
            "backup_status",
            "pending_backup",
            "album_storage",
            "duplicate_storage",
            "check_media",
            "recent_actions",
        ):
            with self.subTest(name=name):
                result = call(self.server(ids), name)
                self.assertNotIn(str(app.DATA), str(result))
                if name == "pending_backup":
                    self.assertEqual(result["待备份或待核对"], len(ids))
                if name == "duplicate_storage":
                    self.assertEqual(result["重复组数"], 1)
        self.assertEqual(seen, set(actions.NAMES))

    def test_remote_plan_requires_exact_confirmation(self):
        self.bind()
        self.replies.append(
            dict(
                output=[
                    dict(type="function_call", call_id=str(i), name=name, arguments=json.dumps(args))
                    for i, (name, args) in enumerate(
                        [("search_photos", dict(query="海边", limit=2)), ("propose_tags", dict(tag="旅行"))]
                    )
                ]
            )
        )
        review = self.send("chat", text="找两张海边的照片加标签旅行")["review"]
        self.assertIn("propose_tags", review["text"])
        self.assertNotIn("propose_export", review["text"])
        result = self.accept(review)["review"]
        plan = self.send("keep_results", ticket=result["ticket"])["chat"]["plan"]
        self.assertEqual(len(plan["ids"]), 2)
        self.rejected("confirm_plan", plan=dict(plan, ids=plan["ids"][:1]), agree=True)
        self.rejected("confirm_plan", plan=plan, agree=False)

        def tags():
            with catalog.connect(self.app.DATA) as db:
                return [studio.notes(db, k).get("tags", []) for k in plan["ids"]]

        self.assertFalse(any(tags()))
        self.send("confirm_plan", plan=plan, agree=True)
        self.assertEqual(tags(), [["旅行"], ["旅行"]])
        self.rejected("confirm_plan", plan=plan, agree=True)

    def test_local_writes_and_stale_version(self):
        self.local("找海边日落")
        plan = self.local("改日期 2020-05-14")["plan"]
        self.send("confirm_plan", plan=plan, agree=True)
        with catalog.connect(self.app.DATA) as db:
            self.assertTrue(studio.notes(db, plan["ids"][0])["date"].startswith("2020-05-14"))
        p = self.local("智能相册 夏天 海边")["plan"]
        self.send("confirm_plan", plan=p, agree=True)
        with catalog.connect(self.app.DATA) as db:
            self.assertIn("夏天", catalog.setting(db, "smart", {}))
        p = self.local("导出去定位")["plan"]
        with patch.object(studio, "do_task", side_effect=lambda f: f()):
            self.send("confirm_plan", plan=p, agree=True)
        with zipfile.ZipFile(next((self.app.DATA / "分享导出").glob("*.zip"))) as z:
            self.assertEqual(len(z.namelist()), len(p["ids"]))
        p = self.local("标签 已变化")["plan"]
        self.app.INDEX[p["ids"][0]]["version"] = "changed"
        self.rejected("confirm_plan", plan=p, agree=True)

    def test_layout_does_not_widen_empty_results(self):
        s = self.server()
        s.tool("change_layout", dict(layout="瀑布流"))
        self.assertTrue(s.ui[0]["whole"])
        s.tool("search_timeline", dict(start="2099-01-01"))
        self.assertRaises(ValueError, s.tool, "set_sort", dict(order="从新到旧"))
        self.assertFalse(s.ui)

    def test_batch_limits_and_progress(self):
        self.local("找海边日落")
        self.rejected("chat", text="批量增强 13 张", offline=True)
        p = self.local("批量增强 2 张")["plan"]
        self.assertEqual(len(p["ids"]), 2)
        raw = io.BytesIO()
        Image.new("RGB", (100, 80), "blue").save(raw, "PNG")

        def compare(app, params, stop, progress):
            progress(dict(done=1, total=2))
            return b'{"method":"strong"}\n' + raw.getvalue()

        with patch("scenery_preview.compare", side_effect=compare):
            self.send("confirm_plan", plan=p, agree=True)
            for _ in range(100):
                if not self.app.assistant_progress["running"]:
                    break
                time.sleep(0.02)
            data = self.send("batch_state", image=1)
            self.assertEqual(data["progress"]["完成"], 2)
            self.assertTrue(data["preview"])
        self.send("new")
        self.assertNotIn("preview", self.send("batch_state", image=1))

    def test_http_errors_are_safe_and_specific(self):
        conf = api.Connection(
            name="test", model="demo", base="https://example.invalid", protocol="responses", anonymous=True
        )
        for status in (401, 403, 404, 429, 502):
            with patch.object(api.http.client, "HTTPSConnection") as mock:
                res = mock.return_value.getresponse.return_value
                res.status = status
                res.read.return_value = b'{"error":{"message":"model not found secret-echo"}}'
                with self.assertRaisesRegex(ValueError, "HTTP " + str(status)) as caught:
                    api.request_json(conf, "{}")
                self.assertNotIn("secret-echo", str(caught.exception))
                if status == 404:
                    self.assertIn("model", str(caught.exception))
                mock.return_value.request.assert_called_once()
