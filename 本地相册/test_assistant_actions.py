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


class DisplayShortcuts(TestCase):
    def test_display_examples_and_negations(self):
        for layout in ("瀑布流", "规则网格", "大小拼贴", "等高变宽"):
            for prefix in ("切换", "请切换 ", "切换到", "切换为", "再用", "改成"):
                self.assertEqual(actions.local_intent(prefix+layout), ("change_layout", dict(layout=layout)))
        for order in ("从新到旧", "从旧到新", "按文件名"):
            self.assertEqual(actions.local_intent("切换"+order), ("set_sort", dict(order=order)))
        for text in ("不要切换瀑布流", "能否切换瀑布流", "切换瀑布流并删除", "切换到"):
            self.assertIsNone(actions.display_intent(text))


class Actions(TestCase):
    setUp = test_assistant_tools.Tools.setUp
    send = test_assistant_tools.Tools.send
    rejected = test_assistant_tools.Tools.rejected
    bind = test_assistant_tools.Tools.bind
    accept = test_assistant_tools.Tools.accept

    def server(self, ids=None, mobile=False):
        s = mcp.Server(self.app, desk.fresh(ids=ids), Event(), private=True, mobile=mobile)
        self.assertEqual(len(s.start()), 22 if mobile else 53)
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
        self.assertEqual(seen | actions.PERSON_EDITS | {"list_people","review_person","people_together"}, set(actions.NAMES))

    def test_models_get_does_not_generate_or_switch(self):
        import test_assistant
        from unittest.mock import patch
        self.bind()
        seen=[]
        response=[200,dict(data=[dict(id="other")])]
        def get(handler):
            seen.append((handler.path, handler.headers.get("Authorization")=="Bearer fixture",
                         handler.headers.get("x-openai-actor-authorization")=="test",
                         handler.headers.get("Content-Length")))
            handler.send_response(response[0])
            handler.end_headers()
            handler.wfile.write(json.dumps(response[1]).encode())
        first=self.send("open")
        other=self.send("save",config=dict(name="第二个",base=first["connections"][0]["base"]+"/prefix",
                    protocol="chat",model="other",key="fixture",actor="test",anonymous=False))
        inactive=next(x["id"] for x in other["connections"] if not x["active"])
        with patch.object(test_assistant.Handler,"do_GET",get,create=True):
            for status,expected in [(200,"ok"),(200,"missing"),(401,"error"),(404,"error"),(302,"error"),(200,"error")]:
                response[0]=status
                if expected=="missing":response[1]={"data":[]}
                if expected=="error":response[1]={"error":"fixture"}
                result=self.send("check_models",id=inactive)
                check=result["connectionCheck"]
                self.assertEqual(check["state"],expected)
                self.assertEqual(check["status"],status)
                self.assertNotIn("fixture",str(check))
                self.assertEqual(result["chat"],other["chat"])
                self.assertEqual(result["connections"],other["connections"])
            self.send("disable",id=inactive)
            self.rejected("check_models",id=inactive)
        self.assertEqual(seen,[("/lab/prefix/v1/models",True,True,None)]*6)
        self.assertFalse(self.seen)


    def test_offline_numbered_followup_never_writes(self):
        self.grouped()
        self.bind()
        for text,tool in [("先找小林，再把候选第1张从小林移出","remove"),
                          ("先找小林，再把候选第1张从小林改归小徐","move"),
                          ("先找小林，把候选第1张也补入小徐","add")]:
            self.replies.append(dict(output=[dict(type="function_call",call_id="a",name="search_people",arguments=json.dumps(dict(query="小林")))]))
            r=self.send("chat",text=text)["review"]
            after=self.accept(r)["review"]
            self.assertTrue(after["localOnly"])
            c=self.send("keep_results",ticket=after["ticket"])["chat"]
            self.assertEqual(c["plan"]["tool"],"propose_person_"+tool)
            self.assertEqual(self.app.people.history(),[])
        self.assertEqual(len(self.seen),3)

    def grouped(self):
        import hashlib
        import numpy as np
        import sqlite3
        from contextlib import closing
        people = self.app.people
        d = self.app.DATA / "人物"
        d.mkdir(exist_ok=True)
        for k, v in dict(D=d, DB=d/"faces.sqlite", LABELS=d/"名字.json", EDITS=d/"人物修正.json",
                         version=None, cache=None).items():
            mock = patch.object(people,k,v)
            mock.start()
            self.addCleanup(mock.stop)
        self.app.ENGINE = object()
        names={}
        ids = [k for k in self.ids if not self.app.INDEX[k]["name"].startswith("Screenshot")][:6]
        def face(a,b,name):
            v = np.zeros(128, dtype="f")
            v[:2]=[a,b]
            names[hashlib.sha256(v.tobytes()).hexdigest()[:24]]=name
            return dict(vec=v.tolist(),score=.9,box=[.1,.1,.4,.4])
        lin=face(1,0,"小林")
        xu=face(0,1,"小徐")
        rare=face(.6,.8,"小林")
        with closing(sqlite3.connect(people.DB)) as db:
            db.execute("create table files(id primary key,size,t,faces)")
            for k,faces in zip(ids,[[lin],[lin],[rare],[lin,xu],[xu],[xu]]):
                r=self.app.INDEX[k]
                db.execute("insert into files values(?,?,?,?)",(k,r["size"],r["mtime"],json.dumps(faces)))
            db.commit()
        people.LABELS.write_text(json.dumps(names),encoding="utf8")
        return ids

    def test_group_names_delete_and_sequential_undo(self):
        ids=self.grouped()
        p=self.app.people
        items=self.app.INDEX
        groups=lambda:p.list_groups(items)
        original=groups()
        g=next(g for g in original["groups"] if g["name"]=="小林")
        p.rename(g["id"],"Alice W. 23")
        renamed=groups()
        self.assertIn("Alice W. 23",renamed["recent"][0]["title"])
        self.assertEqual(len(renamed["groups"]),2)
        body=dict(source=g["id"],target=None,revision=renamed["revision"],deleteGroup=True)
        with self.assertRaises(ValueError):
            p.correct(items,dict(body,ids=g["ids"][:2]))
        after=p.correct(items,dict(body,ids=g["ids"]))
        self.assertEqual(len(after["groups"]),1)
        self.assertIn(ids[3],after["groups"][0]["ids"])
        self.assertEqual(after["recent"][0]["count"],4)
        self.assertNotIn("anchors",str(after["recent"]))
        with self.assertRaises(ValueError):
            p.correct(items,dict(revision=renamed["revision"],undo=True))
        for expected in (renamed,original):
            actual=p.correct(items,dict(revision=groups()["revision"],undo=True))
            self.assertEqual(actual["groups"],expected["groups"])
            self.assertEqual(actual["recent"],expected["recent"])

    def test_person_review_scope_changes_and_undo(self):
        ids=self.grouped()
        app=self.app
        def members():
            return {g["name"]:set(g["ids"]) for g in app.people.visible_groups(app.INDEX)["groups"]}
        original=members()
        self.assertEqual(original["小林"],set(ids[:4]))
        for mobile in (True,False):
            s=self.server(ids,mobile)
            self.assertEqual(s.tool("list_people",{})["总组数"],2)
            self.assertEqual(s.tool("people_together",dict(first="小林",second="小徐"))["候选数量"],1)
            self.assertEqual(s.chat["rows"][0]["id"],ids[3])
            self.assertEqual(s.tool("review_person",dict(person="小林"))["候选数量"],4)
            self.assertEqual(s.chat["rows"][0]["id"],ids[2])
            if mobile:
                self.assertFalse(actions.PERSON_EDITS.intersection(s.tools))
        self.assertEqual(self.server(ids[:2]).tool("list_people",{})["总组数"],1)
        self.assertIn("小林",self.local("人物列表")["turns"][-1]["reply"])
        self.local("复核人物 小林")
        for text in ["改归人物 小林 小徐 1","移出人物 小林 1","补入人物 小徐 1"]:
            plan=self.local(text)["plan"]
            self.assertEqual(members(),original)
            self.assertEqual(plan["ids"],[ids[2]])
            self.rejected("confirm_plan",plan=plan,agree=False)
            self.rejected("confirm_plan",plan=dict(plan,ids=[ids[3]]),agree=True)
            self.send("confirm_plan",plan=plan,agree=True)
            self.rejected("confirm_plan",plan=plan,agree=True)
            after=members()
            self.assertEqual(ids[2] in after["小林"],text.startswith("补入"))
            self.assertEqual(ids[2] in after["小徐"],not text.startswith("移出"))
            app.people.correct(app.INDEX,dict(undo=True,revision=app.people.list_groups(app.INDEX)["revision"]))
            self.assertEqual(members(),original)
        plan=self.local("移出人物 小林 1")["plan"]
        app.people.rename(app.people.list_groups(app.INDEX)["groups"][0]["id"],"新名称")
        self.rejected("confirm_plan",plan=plan,agree=True)

    def test_capabilities_and_edit_replace_model_context(self):
        self.bind()
        for reply in ("FirstAnswer","IncorrectAnswer","CorrectAnswer"):
            self.replies.append(dict(output=[dict(type="message",content=[dict(type="output_text",text=reply)])]))
        r=self.send("chat",text="你能如何操作我的相册？")["review"]
        for tool in ("review_person","propose_person_move","propose_person_remove","propose_person_add"):
            self.assertIn(tool,r["text"])
        self.accept(r)
        self.accept(self.send("chat",text="ObsoleteQuestion")["review"])
        r=self.send("chat",text="Replacement",editIndex=1,editLength=2,editOriginal="ObsoleteQuestion")["review"]
        self.assertIn("FirstAnswer",r["text"])
        self.assertNotIn("IncorrectAnswer",r["text"])
        self.assertNotIn("ObsoleteQuestion",r["text"])
        chat=self.accept(r)["chat"]
        self.assertEqual(chat["calls"],3)
        self.assertEqual([t["reply"] for t in chat["turns"]],["FirstAnswer","CorrectAnswer"])

    def test_remote_people_no_biometrics_or_names(self):
        ids=self.grouped()
        s=mcp.Server(self.app,desk.fresh(ids=ids),Event())
        s.start()
        self.assertNotIn("小林",str(s.tool("list_people",{})))
        self.assertNotIn("小林",str(s.tool("review_person",dict(person="小林"))))
        for num in ("0","81","5","4","1,2,88"):
            self.assertRaises(ValueError,s.tool,"propose_person_move",dict(source="小林",target="小徐",numbers=num))
        self.bind()
        self.replies.append(dict(output=[
            dict(type="function_call",call_id="a",name="review_person",arguments=json.dumps(dict(person="小林"))),
            dict(type="function_call",call_id="b",name="propose_person_remove",arguments=json.dumps(dict(source="小林",numbers="1")))]))
        review=self.send("chat",text="复核人物小林，把第1张移出人物")["review"]
        self.assertIn("propose_person_move",review["text"])
        result=self.accept(review)["review"]
        self.assertNotIn("小徐",result["text"])
        self.assertNotIn("小林",result["text"].split('"function_call_output"')[-1])
        for k in ids:
            self.assertNotIn(k,result["text"])
        plan=self.send("keep_results",ticket=result["ticket"])["chat"]["plan"]
        self.assertEqual(plan["ids"],[ids[2]])
        self.assertEqual(self.app.people.history(),[])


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
