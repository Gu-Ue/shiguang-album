"""Synthetic regression guards for local album algorithms."""
from datetime import datetime, timedelta
from types import SimpleNamespace
from unittest import TestCase
from unittest.mock import patch

import test_support
import assistant_actions as actions
import assistant_desk
import insights
import visual_search


class AlgorithmReview(TestCase):
    def test_photo_preference_and_explicit_cover(self):
        server = SimpleNamespace(app=SimpleNamespace(favorite_ids=lambda: stars))
        stars = set()
        items = {k: dict(version=k, size=5, video=False, date='2020-01-01', album='A')
                 for k in ('tiny', 'large')}
        rows = [dict(id=k) for k in items]
        stats = {'tiny': dict(sharp=600, area=10000), 'large': dict(sharp=200, area=160000)}
        def run(tool, **args):
            server.chat = dict(rows=rows, filters={})
            with patch.object(assistant_desk, 'quality_stats', return_value=stats):
                actions.invoke(server, tool, args, items, rows)
            return server.focus if tool == 'propose_album_cover' else server.chat['subset']
        self.assertEqual(run('select_best_shot', limit=1), ['large'])
        self.assertEqual(run('propose_album_cover'), 'large')
        self.assertEqual(run('propose_album_cover', number=1), 'tiny')
        stars.add('tiny')
        self.assertEqual(run('select_best_shot', limit=1), ['tiny'])
        self.assertEqual(run('select_best_shot', limit=2), ['tiny', 'large'])

    def test_short_gap_requires_evidence(self):
        photos = {i: dict(id=i, video=False, date=(datetime(2025,2,1)+timedelta(seconds=i)).isoformat())
                  for i in range(8)}
        photos[5]['noMemory'] = True
        photos[6]['category'] = '证件'
        photos[7]['video'] = True
        stats = {0: dict(phash=1), 1: dict(phash=3), 2: dict(phash=2**30-1),
                 3: dict(phash=2**62, flat=True)}
        event, = insights.events(None, photos, stats, set(), {})
        self.assertEqual(event['picks'], [0, 2])
        self.assertEqual(event['ids'], list(range(5)))
        self.assertEqual(insights.events(None, photos, {}, set(), {})[0]['picks'], [0])

    def test_local_intent(self):
        for t in ('不要从旧到新', '请勿批量增强', '不要跳到20秒', '导出时不要原图', '按文件名是什么意思'):
            self.assertIsNone(actions.local_intent(t))
        self.assertEqual(actions.local_intent('打开相册 瀑布流'), ('open_album', dict(album='瀑布流')))
        self.assertEqual(actions.local_intent('旋转第八张'), ('rotate_view', dict(number=8)))
        self.assertEqual(actions.local_intent('然后改成规则网格'), ('change_layout', dict(layout='规则网格')))

    def test_date_proposals_only(self):
        for name, expected in [('2024-02-29.jpg', '2024-02-29'), ('IMG20240408220000.jpg', '2024-04-08'),
                               ('2019-02-29.jpg', None), ('202112241.jpg', None),
                               ('20211224_20211225.jpg', None), ('820210502.jpg', None)]:
            server = SimpleNamespace(app=SimpleNamespace(favorite_ids=set), chat=dict(rows=[],filters={}))
            items = {'k': dict(name=name, version='a', date='1999-01-01')}
            actions.invoke(server, 'propose_date_fix', {}, items, [])
            plan = server.chat.get('plan')
            self.assertEqual(plan and plan['args']['day'], expected)
            self.assertEqual(items['k']['date'], '1999-01-01')
