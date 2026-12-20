"""Deterministic retrieval and clustering tests, with synthetic data only."""
from contextlib import closing
import json
from pathlib import Path
import sqlite3
import tempfile
import unittest
from unittest.mock import Mock, patch
import numpy as np
import test_support
import people
import visual_search as vs


class Retrieval(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.enterContext(patch.multiple(vs, DATA=self.root, DB=self.root/'photos.sqlite'))
        with patch.object(vs.threading.Thread, 'start'):
            self.s = vs.Search()
        self.items = [dict(id=str(i), size=4, mtime=1., path=f'{i}.jpg', video=False) for i in range(5)]
        self.s.update(self.root, self.items)
        self.s.status.update(done=5, total=5)
        self.s._tokenizer = Mock()
        self.s.infer = Mock(return_value=np.array([[1.,0.]], dtype='f'))
        with closing(sqlite3.connect(vs.DB)) as db:
            db.execute('create table photos(path text primary key,size integer,mtime real,vec blob)')
            vectors = [[.1,.5],[.8,.7],[.5,.2],[.9,.6],[.5,.3]]
            with db:
                db.executemany('insert into photos values(?,4,1,?)',
                               [(f'{i}.jpg',np.array(v,dtype='f').tobytes()) for i,v in enumerate(vectors)])

    def test_short_lived_cache_and_tie_order(self):
        result = self.s.query('山谷')
        self.assertEqual(result, ['3','1','4','2','0'])
        result.pop()
        self.assertEqual(len(self.s.query('山谷')), 5)
        self.s.infer.assert_called_once()
        self.s.idle_seconds = 0
        self.s._release_idle()
        self.assertFalse(self.s._answers)

    def test_changed_file_partial_index_and_bad_vectors(self):
        self.s.query('海边')
        self.items[3]['mtime'] = 12
        self.s.update(self.root, self.items)
        self.assertEqual(self.s.query('海边'), ['1','4','2','0'])
        self.s.status.update(done=4)
        with closing(sqlite3.connect(vs.DB)) as db, db:
            db.execute("update photos set vec=x'ff' where path='2.jpg'")
            db.execute("update photos set vec=? where path='1.jpg'",(np.array([np.nan,0.],dtype='f').tobytes(),))
        self.assertEqual(self.s.query('海边'), ['4','0'])
        self.s.query('海边')
        self.assertEqual(self.s.infer.call_count, 4)

    def test_explicit_count_and_fresh_face_index(self):
        self.assertEqual(vs.intent('请帮我找一下 ３人合照')[1], 3)
        self.assertEqual(vs.intent('双人照')[1], 2)
        for word in ('两只猫','四人座汽车','三人行','多人合照','三月的海边'):
            self.assertIsNone(vs.intent(word)[1])
        self.assertEqual(self.s.query('双人照')[0], '3')
        folder = self.root/'人物'
        folder.mkdir()
        pair = json.dumps([dict(box=[0,0,.3,.3],score=.95)]*2)
        with closing(sqlite3.connect(folder/'faces.sqlite')) as db, db:
            db.execute('create table files(id text primary key,size integer,t real,faces text)')
            db.executemany('insert into files values(?,4,?,?)',[('0',1,pair),('1',9,pair)])
        self.assertEqual(self.s.query('两人合影')[0], '0')

    def test_cache_limit_and_no_reuse_during_updates(self):
        for i in range(12):
            self.s.query(str(i))
        self.assertEqual(len(self.s._answers), 8)
        self.s.update(self.root, self.items[:-1])
        self.assertFalse(self.s._answers)

    def test_similar_without_model_excludes_self_and_stale_items(self):
        items = {r['id']:dict(r,version='v'+r['id']) for r in self.items}
        items['1']['video'] = True
        items['3']['mtime'] = 2
        with patch.object(vs.Search, 'model', side_effect=AssertionError):
            result = vs.similar_photos(items,'0','v0')
        # [.5,.3] is closer than [.5,.2] to the source [.1,.5].
        self.assertEqual(result['matches'],[dict(id='4',version='v4'),dict(id='2',version='v2')])
        for key, version in [('0','old'),('0',''),('1','v1'),('3','v3')]:
            with self.assertRaises(ValueError):
                vs.similar_photos(items,key,version)


class People(unittest.TestCase):
    def test_same_photo_and_close_names(self):
        groups = [dict(name=v) for v in ('甲','乙','丙')]
        def match(v, used=(), name=''):
            return people.closest_group(groups, np.array(v,dtype='f'), set(used), name)
        self.assertEqual(match([.68,.67,.1]), -1)
        self.assertEqual(match([.68,.57,.1]), 0)
        self.assertEqual(match([.68,.67,.1], name='乙'), 1)
        self.assertEqual(match([.95,.73,.1], [0]), 1)
        self.assertEqual(match([.44,.43,.1]), -1)

    def test_closest_distinct_person_is_checked(self):
        g = dict(name='', members=[('k','k:id',[.1,.1,.3,.3],1)], ids=['k'])
        edits = [dict(action=str(i),sample=dict(id=str(i), name=name, aligned=True,
                vec=[value,(1-value**2)**.5],size=0,mtime=1,box=[0,0,1,1]))
                for i,(name,value) in enumerate([('甲',.8),('甲',.79),('乙',.78)])]
        groups = [g]
        people.add_templates(groups, edits, {}, {}, [('k',{},'id',np.array([1.,0.],dtype='f'))], {})
        self.assertEqual(g['ids'],['k'])

    def test_stale_manual_rectangle_cannot_capture_a_replacement(self):
        g = dict(name='', members=[('k','k:id',[.1,.1,.3,.3],1)], ids=['k'])
        sample = dict(id='k', name='甲', aligned=True, vec=[1.,0.],size=2,mtime=1,
                      version='old',box=[.1,.1,.3,.3])
        people.add_templates([g], [dict(action='a',sample=sample)], {'k':(2,1)}, {},
                             [('k',{},'id',np.array([1.,0.],dtype='f'))], {'k':dict(version='new')})
        self.assertEqual(g['ids'],['k'])


if __name__ == '__main__':
    unittest.main()
