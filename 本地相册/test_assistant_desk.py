"""Synthetic Windows UI API and local-only review path."""
import json
from datetime import date
from threading import Event, Thread
import unittest
from unittest.mock import patch

from PIL import Image
import assistant_desk as desk
import books
import test_assistant
import test_catalog
import test_scenery_saved


class Desktop(unittest.TestCase):
    def setUp(self):
        lib = test_catalog.Library()
        lib.setUp()
        self.addCleanup(lib.doCleanups)
        app = self.app = lib.app
        for i in range(18):
            prefix = 'Screenshot' if i == 0 else ''
            path = lib.src.parent / f'{prefix}海边日落-{i}.jpg'
            Image.new('RGB', (64, 48), (i, 88, 90)).save(path)
        app.scan()
        self.ids = [k for k, r in app.INDEX.items() if '海边' in r['name']]
        self.assertEqual(len(self.ids), 18)
        for key in self.ids:
            app.INDEX[key]['date'] = f'{date.today().year-1}-10-10 11:32:22'
        self.sid = self.send('open')['chat']['sid']

    def send(self, action, **kw):
        res = desk.handle(self.app, dict(action=action, sid=getattr(self, 'sid', ''), **kw))
        self.assertNotIn('error', res)
        if 'chat' in res:
            self.sid = res['chat']['sid']
        return res

    def rejected(self, action, **kw):
        result = desk.handle(self.app, dict(action=action, sid=self.sid, **kw))
        self.assertIn('error', result)

    def test_current_only_no_history_limit(self):
        self.send("draft",text="legacy")
        legacy=self.app._assistant.path
        original=legacy.read_bytes()
        self.send("open",currentOnly=True)
        for i in range(42):
            self.send("draft",text=str(i))
            self.assertEqual(len(self.send("new")["sessions"]),1)
        self.send("draft",text="latest")
        del self.app._assistant
        self.assertEqual(self.send("open")["chat"]["draft"],"latest")
        self.assertEqual(legacy.read_bytes(),original)

    def test_edit_prior_turn_keeps_scope_discards_future_and_proposals(self):
        self.send("new",kind="selected",ids=self.ids[:8])
        def ask(text,**extra):
            return self.send("chat",offline=True,text=text,**extra)["chat"]
        a=ask("找海边日落")
        self.assertNotIn("before",a["turns"][0])
        ask("缩到 3 张")
        ask("建册 测试")
        edit=dict(editIndex=1,editLength=3,editOriginal="缩到 3 张")
        self.rejected("chat",offline=True,text="删除照片",**edit)
        self.assertEqual(len(self.send("open")["chat"]["turns"]),3)
        c=ask("统计",**edit)
        self.assertEqual([t["text"] for t in c["turns"]],["找海边日落","统计"])
        self.assertEqual(c["rows"],a["rows"])
        self.assertFalse(c.get("proposal"))
        self.rejected("chat",offline=True,text="统计",**edit)
        c=ask("缩到 4 张",editIndex=1,editLength=2,editOriginal="统计")
        self.assertEqual(len(c["rows"]),4)
        self.assertEqual(len(c["turns"]),2)

    def test_http_token_draft_restart_and_erase(self):
        case = test_scenery_saved.SavedVersions()
        case.app = self.app
        self.addCleanup(case.doCleanups)
        case.address = case.serve()
        case.call('/api/assistant', dict(action='open'), 400, False)
        text = 'private synthetic draft'
        path = self.app._assistant.path
        case.call('/api/assistant', dict(action='draft', sid=self.sid, text=text))
        self.assertNotIn(text.encode(), path.read_bytes())
        old = self.sid
        self.send('new')
        del self.app._assistant
        self.assertEqual(self.send('open')['chat']['draft'], '')
        self.assertEqual(self.send('resume', id=old)['chat']['draft'], text)
        self.send('erase', id=old)
        self.assertNotEqual(old, self.sid)
        self.assertEqual(len(self.app.INDEX), 19)

    def test_narrow_exclude_omit_confirm_once_and_keep_sources(self):
        for kind in ['all', 'album', 'selected']:
            self.send('new', kind=kind, ids=self.ids[:16])
            for request in ['找海边日落', '只看去年', '排除截图', '缩到 12 张']:
                chat = self.send('ask', text=request)['chat']
                if kind != 'all':
                    self.assertLessEqual({r['id'] for r in chat['rows']}, set(self.ids[:16]))
            self.assertEqual(len(chat['rows']), 12)
            self.assertFalse(any(desk.screenshot(self.app.INDEX[r['id']]) for r in chat['rows']))
            first = chat['rows'][0]['id']
            self.send('exclude', id=first)
            chat = self.send('ask', text='只看去年')['chat']
            ids = [r['id'] for r in chat['rows']]
            self.assertNotIn(first, ids)
            self.assertEqual(len(ids), 12)
        self.send('omit', ids=ids[:2], title='海边')
        self.rejected('confirm', ids=ids, title='海边')
        self.assertEqual(books.snapshot(self.app), {})
        paths = [self.app.checked_item(k)[1] for k in ids]
        before = [p.read_bytes() for p in paths]
        self.send('confirm', ids=ids[2:], title='海边')
        self.send('confirm', ids=ids[2:], title='不应重复')
        self.send('erase', id=self.sid)
        self.assertEqual(set(books.snapshot(self.app)), {'海边'})
        self.assertEqual(set(books.snapshot(self.app)['海边']), set(ids[2:]))
        self.assertEqual(before, [p.read_bytes() for p in paths])

    def test_stale_candidate_and_changed_permissions(self):
        rows = self.send('ask', text='海边 1 张')['chat']['rows']
        k = rows[0]['id']
        with patch.object(self.app, 'document_ids', return_value=[k]):
            self.rejected('confirm', ids=[k], title='无效')
        self.app.checked_item(k)[1].write_bytes(b'changed')
        self.rejected('confirm', ids=[k], title='无效')
        self.assertEqual(books.snapshot(self.app), {})

    def test_unavailable_or_cancelled_no_silent_mutations(self):
        self.send('draft', text='未完成')
        self.rejected('ask', text='去年或今年')
        self.assertFalse(self.send('ask', text='山景')['chat']['rows'])
        waiting, done = Event(), Event()

        def delayed(*args):
            waiting.set()
            done.wait(3)
            return {}
        with patch.object(desk, 'visual_hits', side_effect=delayed):
            result = []
            t = Thread(target=lambda: result.append(desk.handle(self.app, dict(action='ask', sid=self.sid, text='日落'))))
            t.start()
            self.assertTrue(waiting.wait(3))
            self.send('stop')
            done.set()
            t.join(3)
            self.assertIn('已停止', result[0]['error'])
        self.assertEqual(len(self.send('open')['chat']['turns']), 1)

    def test_local_review_consent_switch_and_quota(self):
        sim = test_assistant.Loopback()
        sim.setUp()
        self.addCleanup(sim.doCleanups)
        base = sim.url
        config = dict(name='local', base=base, model='demo/model', protocol='responses',
                      key='synthetic-local-only', anonymous=False)
        self.send('draft', text='private draft')
        first = self.sid
        view = self.send('save', config=config)
        key = view['connections'][0]['id']
        self.assertNotIn(config['key'], str(view))
        self.send('select', id=key)
        self.assertNotEqual(first, self.sid)
        self.assertFalse(self.send('open')['chat']['draft'])
        self.send('ask', text='海边日落，排除截图，最多 2 张')
        for i in range(desk.MAX_CALLS):
            review = self.send('prepare', test=i == 0)['review']
            self.assertEqual(len(sim.server.seen), i)
            self.assertNotIn('private draft', review['text'])
            self.assertTrue(all(k not in review['text'] for k in self.ids))
            self.assertNotIn('排除截图', review['text'])
            self.assertNotIn('image', review['text'])
            self.assertNotIn('jpg', review['text'])
            alias = json.loads(json.loads(review['text'])['input'].split('候选为 ')[1])[0]['编号']
            sim.server.answer = json.dumps({'title': '合成', 'picks': [alias]})
            answer = self.send('approve', ticket=review['ticket'], agree=True, cap=0, budget=0)
            self.assertEqual(sim.server.seen[-1][2], review['text'])
            if i:
                self.assertEqual(len(answer['suggestion']['picks']), 1)
            self.rejected('approve', ticket=review['ticket'], agree=True)
        self.rejected('prepare', test=True)
        self.assertEqual(len(sim.server.seen), desk.MAX_CALLS)
        self.assertEqual(books.snapshot(self.app), {})
        self.send('disable', id=key)
        self.rejected('select', id=key)
        self.send('remove', id=key)
        self.assertFalse(self.send('open')['connections'])


    def test_unapproved_or_over_budget_is_never_sent(self):
        sim = test_assistant.Loopback()
        sim.setUp()
        self.addCleanup(sim.doCleanups)
        self.send('save', config=dict(name='no auth', model='model1', protocol='chat',
                                      base=sim.url, key='', anonymous=True))
        ident = self.send('open')['connections'][0]['id']
        self.send('select', id=ident)
        def ticket():
            return self.send('prepare', test=True)['review']['ticket']
        self.rejected('approve', ticket=ticket(), agree=False, cap=1, budget=2)
        self.rejected('approve', ticket=ticket(), agree=True, cap=3, budget=2)
        self.rejected('approve', ticket=ticket(), agree=True, cap=-2, budget=2)
        self.assertEqual(sim.server.seen, [])
        sim.server.answer = '{"title":"Test","picks":[]}'
        self.send('approve', ticket=ticket(), agree=True, cap=2, budget=3)
        del self.app._assistant
        self.assertEqual(self.send('open')['chat']['reserved'], 2)
        self.rejected('approve', ticket=ticket(), agree=True, cap=2, budget=3)
        self.rejected('approve', ticket=ticket(), agree=True, cap=2, budget=30)
        self.assertEqual(len(sim.server.seen), 1)

    def test_cancel_during_text_call_and_do_not_retry(self):
        sim = test_assistant.Loopback()
        sim.setUp()
        self.addCleanup(sim.doCleanups)
        self.send('save', config=dict(name='blocked', model='model1', protocol='responses',
                                      base=sim.url, key='', anonymous=True))
        self.send('select', id=self.send('open')['connections'][0]['id'])
        started, release = Event(), Event()
        def slow(handler):
            handler.rfile.read(int(handler.headers['Content-Length']))
            started.set()
            release.wait(4)
        tkt = self.send('prepare', test=True)['review']['ticket']
        results = []
        body = dict(action='approve', sid=self.sid, ticket=tkt, agree=True, cap=0, budget=0)
        with patch.object(test_assistant.Handler, 'do_POST', slow):
            t = Thread(target=lambda: results.append(desk.handle(self.app, body)))
            t.start()
            try:
                self.assertTrue(started.wait(3))
                self.send('stop')
                t.join(2)
                self.assertFalse(t.is_alive())
                self.assertIn('error', results[0])
            finally:
                release.set()
        self.assertIn('error', desk.handle(self.app, body))
        self.assertEqual(self.send('open')['chat']['calls'], 1)
        self.assertEqual(books.snapshot(self.app), {})

    def test_omitted_stays_out_after_narrow_and_expand(self):
        rows = self.send('ask', text='海边 8 张')['chat']['rows']
        key = rows[7]['id']
        self.send('omit', ids=[key], title='海边')
        self.send('ask', text='缩到 2 张')
        chat = self.send('ask', text='保留 8 张')['chat']
        self.assertIn(key, chat['omitted'])


    def test_mobile_local_date_variants(self):
        year=date.today().year-1
        for suffix in ("-10-10","/10/10",".10.10","1010"," 年 10 月 10 号"):
            c=self.send("chat",offline=True,text=f"找{year}{suffix}的海边")["chat"]
            self.assertTrue(c["rows"],suffix)
            self.assertEqual((year,10,10),tuple(self.app._assistant.chats[0]["filters"][k] for k in ("year","month","day")))
        self.assertFalse(self.send("chat",offline=True,text="只看10/9")["chat"]["rows"])
        self.assertTrue(self.send("chat",offline=True,text=f"{year}/10")["chat"]["rows"])
        self.rejected("chat",offline=True,text="2026-02-29")
        self.rejected("chat",offline=True,text="2024-04-01到2024-04-16")
        self.assertIsNone(desk.search_dates("IMG_20240416.jpg")[1])

    def test_exact_calendar_and_ambiguous_date(self):
        self.send('ask', text='去年 10 月 10 日的海边日落')
        rows = self.send('ask', text='保留 12 张')['chat']['rows']
        self.assertEqual(len(rows), 12)
        self.assertFalse(self.send('ask', text='只看 11 月')['chat']['rows'])
        self.rejected('ask', text='2025年2月30日')
        self.rejected('ask', text='去年 3 月或 4 月')

    def test_fixed_scope_large_synthetic_index(self):
        template = self.app.INDEX[self.ids[0]]
        self.app.INDEX = {str(i): dict(template, id=str(i), category='', name='海边日落',
                                     sha256=str(i//2)) for i in range(5328)}
        started = self.send('ask', text='海边日落，类似的留一张，保留 80 张')
        self.assertEqual(len(started['chat']['rows']), 80)
        picked = self.send('ask', text='最多 12 张')['chat']['rows']
        self.assertEqual(len({int(r['id'])//2 for r in picked}), 12)
