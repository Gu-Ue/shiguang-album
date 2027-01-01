import json
from datetime import date
from unittest import TestCase
from unittest.mock import patch
from threading import Event

import assistant_actions
import assistant_chat
import assistant_connections
import assistant_desk
import assistant_ideas
import assistant_mcp
import books
import test_assistant_desk


class Suggestions(TestCase):
    setUp = test_assistant_desk.Desktop.setUp
    send = test_assistant_desk.Desktop.send
    rejected = test_assistant_desk.Desktop.rejected

    def arrange(self):
        ids = [k for k in self.ids if assistant_desk.shareable(self.app.INDEX[k])]
        for i, k in enumerate(ids):
            self.app.INDEX[k].update(date=f"{2023+i//6}-01-01 11:{i:02}:00", sha256=str(i))
        for k in set(self.app.INDEX) - set(ids):
            self.app.INDEX[k]['date'] = '2022-01-01 00:00:00'
        return ids

    def test_incremental_and_private(self):
        ids = self.arrange()
        app = self.app
        with patch.object(assistant_ideas, "labels", wraps=assistant_ideas.labels) as tags, \
             patch.object(assistant_ideas.insights, "events", wraps=assistant_ideas.insights.events) as events, \
             patch.object(assistant_connections, "request_json", side_effect=AssertionError):
            idea = self.send("ideas")["ideas"][0]
            self.assertIn("2023–2025", idea["title"])
            self.assertEqual(3, events.call_count)
            first = tags.call_count
            app.REVISION += 1
            self.assertEqual(self.send("ideas")["ideas"], [idea])
            del app._assistant
            self.assertEqual(self.send("ideas")["ideas"], [idea])
            self.assertEqual(first, tags.call_count)
            self.assertEqual(3, events.call_count)
            app.INDEX[ids[0]]["notes"] = {"tags": ["城市"]}
            app.REVISION += 1
            self.send("ideas")
            self.assertEqual(first + 1, tags.call_count)
            self.assertEqual(4, events.call_count)
            self.send("ignore", code=idea["code"])
            del app._assistant
            self.assertNotIn(idea, self.send("ideas")["ideas"])
            entry = app.INDEX.pop(ids[0])
            app.REVISION += 1
            self.assertTrue(all(ids[0] not in x["ids"] for x in self.send("ideas")["ideas"]))
            self.assertEqual(5, events.call_count)
            app.INDEX[ids[0]] = entry
            app.REVISION += 1
            self.send("ideas")
            self.assertEqual(first + 2, tags.call_count)
            self.assertEqual(6, events.call_count)
            self.assertNotIn(idea["title"].encode(), (app.DATA / "助手/suggestions-v1.bin").read_bytes())
            self.assertFalse(books.snapshot(app))

    def test_private_items_and_prior_album(self):
        ids = self.arrange()
        for k in ids[:3]:
            self.app.INDEX[k]["protected"] = True
        result = self.send("ideas")["ideas"][0]
        self.assertFalse(set(ids[:3]).intersection(result["ids"]))
        books.add(self.app, {"已有": ids})
        self.app.REVISION += 1
        self.assertEqual([], self.send("ideas")["ideas"])

    def test_multiturn_scope_exclusion_and_correction(self):
        ids = self.arrange()
        for kind in ("all", "album", "selected"):
            self.send("new", kind=kind, ids=ids)
            def say(text):
                return self.send("chat", offline=True, text=text)["chat"]
            self.assertGreater(len(say("找海边日落")["rows"]), 12)
            self.send("exclude", id=ids[-1])
            self.assertEqual(4, len(say("只看去年" if date.today().year == 2026 else "只看2025年")["rows"]))
            self.assertEqual(2, len(say("再缩到2张")["rows"]))
            c = say("年份说错了，改成2024年，仍选海边日落，最多2张")
            self.assertEqual({2024}, {r["year"] for r in c["rows"]})
            c = say("重新找所有年份的海边日落，最多12张")
            self.assertEqual(12, len(c["rows"]))
            self.assertNotIn(ids[-1], [r["id"] for r in c["rows"]])
            self.assertEqual([], say("主题改成城市")["rows"])

    def test_combo_accepts_short_layout_command(self):
        ids = self.arrange()
        self.send("new", kind="selected", ids=ids[:5])
        r = self.send("chat", offline=True, text="找海边日落，切换瀑布流，按文件名排序")
        self.assertEqual(["change_layout", "set_sort"], [op["tool"] for op in r["ui"]])
        self.assertIn("瀑布流", str(r["ui"][0]))
        self.assertFalse(books.snapshot(self.app))

    def test_combo_is_atomic_and_review_only(self):
        ids = self.arrange()
        self.send("new", kind="selected", ids=ids[:5])
        self.rejected("chat", offline=True, text="找海边，按文件名排序，删除照片")
        self.rejected("chat", offline=True, text="找海边，最多200张，按文件名排序")
        self.assertFalse(self.send("open")["chat"]["rows"])
        r = self.send("chat", offline=True, text="重新搜索所有年份的海边日落，最多2张，切换为规则网格，按文件名排序，并拟定相册「海岸」，只做草稿。")
        self.assertEqual(["change_layout", "set_sort"], [op["tool"] for op in r["ui"]])
        self.assertEqual(2, len(r["chat"]["rows"]))
        self.assertEqual("海岸", r["chat"]["title"])
        self.assertFalse(books.snapshot(self.app))

    def test_private_combo_after_one_search_and_hidden_date(self):
        ids = self.arrange()
        self.send("new",kind="selected",ids=ids)
        desk=self.app._assistant
        conf=assistant_connections.Connection("测试","https://example.org","demo","responses",anonymous=True)
        for text,params in [
                ("找2023年1月1日的所有照片",dict(query="[已隐藏]")),
                ("重新搜索所有年份的海边日落，最多2张，切换为规则网格，按文件名排序，并拟定相册「旅行」，只做草稿。",dict(query="海边日落"))]:
            t=assistant_chat.Turn(desk,desk.chats[0],conf,text,[])
            t.apply([("one","search_photos",json.dumps(params))])
            ticket=t.review(desk)["review"]["ticket"]
            result=t.keep(desk,dict(ticket=ticket))
            if "1日" in text:
                self.assertEqual(len(result['chat']['rows']),6)
        self.assertEqual(t.server.trace,["search_photos","change_layout","set_sort","propose_album"])
        self.assertEqual("旅行",result["chat"]["title"])
        self.assertFalse(books.snapshot(self.app))

    def test_stream_protocol_and_truncation(self):
        import io
        def wire(*events):
            return io.BytesIO("".join("data: "+(json.dumps(e) if isinstance(e,dict) else e)+"\n\n" for e in events).encode())
        c = assistant_connections.Connection("测试","https://example.org","demo","responses",key="sample-sensitive")
        read = assistant_connections.stream_json
        pieces=[]
        def token(s):
            return dict(type="response.output_text.delta",delta=s)
        final=dict(type="response.completed",response=dict(output=[]))
        self.assertEqual(read(wire(token("候"),token("选"),final),c,pieces.append),final["response"])
        self.assertEqual(pieces,["候","候选"])
        for packet in (wire(token("sample-"),token("sensitive")),wire(token("一半")),wire("[DONE]"),wire("bad")):
            with self.assertRaises(ValueError):
                read(packet,c,pieces.append)
        self.assertNotIn("sample","".join(pieces))
        c = assistant_connections.Connection("测试","https://example.org","demo","chat",anonymous=True)
        def fragment(text,finish=None):
            return dict(choices=[dict(delta=dict(tool_calls=[dict(index=0,id="a" if not finish else "",
                   function=dict(name="album_stats" if not finish else "",arguments=text))]),finish_reason=finish)])
        result=read(wire(fragment("{"),fragment("}","tool_calls"),"[DONE]"),c,pieces.append)
        self.assertEqual(assistant_chat.extract(c,result)[1],[("a","album_stats","{}")])
        with self.assertRaises(ValueError):
            read(wire(fragment("{"),"[DONE]"),c,pieces.append)
        desk=self.app._assistant
        desk.partial=(self.sid,"once","回复")
        self.assertEqual(desk.run(dict(action="stream_state",sid=self.sid,ticket="once"))["partial"],"回复")
        self.assertFalse(desk.run(dict(action="stream_state",sid=self.sid,ticket="other"))["partial"])
        desk.run(dict(action="stop"))
        self.assertFalse(desk.run(dict(action="stream_state",sid=self.sid,ticket="once"))["partial"])

    def test_calendar_correction(self):
        self.assertEqual("2023-03-04", assistant_chat.calendar_day("改为2023年三月四日"))
        self.assertEqual("2024-12-31", assistant_chat.calendar_day("改为2024年十二月三十一日"))
        self.assertIsNone(assistant_chat.calendar_day("年份改成2024年"))
        with self.assertRaises(ValueError):
            assistant_chat.calendar_day("改为2025年二月二十九日")

    def test_optional_amount_never_overrides_a_cap(self):
        desk = self.app._assistant
        desk.charge(dict(noBudget=True))
        self.assertIsNone(desk.chats[0]['budget'])
        self.assertEqual(1, desk.chats[0]['calls'])
        with self.assertRaises(ValueError):
            desk.charge(dict(cap=1, noBudget=True))
        desk.charge(dict(budget=2, cap=1))
        with self.assertRaises(ValueError):
            desk.charge(dict(noBudget=True))
        desk.chats[0]['calls'] = assistant_desk.MAX_CALLS
        desk.chats[0]['budget'] = None
        with self.assertRaises(ValueError):
            desk.charge(dict(noBudget=True))

    def test_named_tools_and_no_scope_expansion(self):
        ids = self.arrange()
        c = assistant_desk.fresh(ids=ids[:6])
        s = assistant_mcp.Server(self.app, c, Event())
        tools = s.start()
        for spec in tools:
            self.assertIn(spec, assistant_actions.route(tools, "调用 " + spec["name"]))
        self.assertNotIn("navigate", {v["name"] for v in assistant_actions.route(tools, "renavigate")})
        s.tool("search_photos", {"query": "海边", "year": 2023})
        c["omitted"] = [ids[0]]
        for request, params in [("再缩到2张", {"reset": True, "query": "城市"}),
                                ("重新搜索所有年份的海边", {"query": "海边", "year": 2025})]:
            t = assistant_chat.Turn(self.app._assistant, c, assistant_connections.Connection(
                "模拟", "https://example.org/v1", "demo", "responses", anonymous=True), request, [])
            t.apply([("one", "search_photos", json.dumps(params))])
            c = t.chat
            self.assertEqual(2 if "2" in request else 5, len(c["rows"]))
            self.assertLessEqual({r["id"] for r in c["rows"]}, set(ids[1:6]))
