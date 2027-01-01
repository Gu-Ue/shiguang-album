"""Deterministic grouping invariants. No user's media or face index."""
import hashlib
import json
import sqlite3
import tempfile
import unittest
from contextlib import closing
from pathlib import Path
from unittest.mock import patch

import numpy as np
import people


def face(x, y, quality=1.):
    return dict(vec=[x, y]+[0.]*126, box=[0., 0., .5, .5], score=quality)


class GroupingQuality(unittest.TestCase):
    def evaluate(self, rows):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        root = Path(directory.name)
        db = root/'faces.sqlite'
        with closing(sqlite3.connect(db)) as conn:
            conn.execute('create table files(id text primary key,size integer,t real,faces text)')
            with conn:
                conn.executemany('insert into files values(?,1,1,?)',
                                 [(k,json.dumps(f)) for k,f in rows.items()])
        self.enterContext(patch.multiple(people, DB=db, LABELS=root/'labels', EDITS=root/'edits',
                                         cache=None, version=None, _pairs=None))
        return people.list_groups({k:dict(size=1,mtime=1,video=False) for k in rows})

    def test_better_photo_does_not_take_earliest_group_anchor(self):
        first=face(1.,0.,.2)
        r=self.evaluate({'first':[first], 'second':[face(.8,.6)]})
        g,=r['groups']
        self.assertEqual(g['id'],hashlib.sha256(np.array(first['vec'],dtype='f').tobytes()).hexdigest()[:24])
        self.assertEqual(g['ids'],['first','second'])
        self.assertEqual(g['cover'],'second')
        self.assertNotIn('_center',json.dumps(r))

    def test_same_picture_cannot_vote_for_one_person_twice(self):
        r=self.evaluate({'a':[face(1.,0.,.25),face(.98,.199,.92)],
                         'b':[face(.96,.28,.80)]})
        self.assertEqual(len(r['groups']),2)
        self.assertEqual(sum('a' in g['ids'] for g in r['groups']),2)

    def test_margin_and_manual_names(self):
        groups=[dict(name=''),dict(name='')]
        x=np.array([.49,.45],dtype='f')
        before=x.copy()
        self.assertEqual(people.closest_group(groups,x,set(),''),-1)
        self.assertTrue(np.array_equal(x,before))
        self.assertEqual(people.closest_group(groups,x,{1},''),0)
        self.assertEqual(people.closest_group(groups,np.array([.50,.30]),set(),''),0)
        groups[0]['name']='X'
        groups[1]['name']='Y'
        self.assertEqual(people.closest_group(groups,np.array([.80,.79]),set(),''),-1)
        self.assertEqual(people.closest_group(groups,np.array([.80,.79]),set(),'Y'),1)

    def test_hidden_anchor_cannot_reappear_after_regrouping(self):
        r=self.evaluate({'first':[face(1.,0.,.2)], 'second':[face(.8,.6)]})
        key=people.cache['groups'][0]['anchors'][1]
        self.assertIn(r['groups'][0]['id'],people._hidden_groups(r,dict(people=[key])))

    def test_suggestion_conflicts_and_large_library(self):
        def group(i,vec):
            return dict(name='',id=str(i),ids=[str(i)],_center=np.asarray(vec,dtype='f'))
        axes=np.eye(128,dtype='f')
        gs=[group(i,vec) for i,vec in enumerate(axes)]
        gs[1]['_center']=.4*axes[0]+np.sqrt(.84)*axes[1]
        self.assertEqual(len(people._suggest_pairs(gs[:2])),1)
        self.assertEqual(people._suggest_pairs(gs),[])
        gs[1]['_center']=.8*axes[0]+.6*axes[1]
        self.assertEqual(len(people._suggest_pairs(gs)),1)
        gs[0]['ids']=['1']
        self.assertEqual(people._suggest_pairs(gs),[])
        gs[0]['ids']=['0']
        gs[0]['name']='X'
        gs[1]['name']='Y'
        self.assertEqual(people._suggest_pairs(gs),[])

    def test_manual_sample_group_and_undo(self):
        self.evaluate({'a':[face(1.,0.)], 'b':[face(.99,.14)]})
        items={k:dict(size=1,mtime=1,video=False) for k in ['a','b']}
        template=dict(id='a',size=1,mtime=1,name='manual',aligned=True,
                      box=[0,0,.5,.5],vec=[1.,0.]+[0.]*126)
        people.save_edits([dict(action='example',sample=template)])
        r=people.list_groups(items)
        manual,=r['groups']
        self.assertEqual(manual['name'],'manual')
        self.assertEqual(set(manual['ids']),{'a','b'})
        r=people.correct(items,dict(undo=True,revision=r['revision']))
        self.assertEqual(r['groups'][0]['name'],'')

    def test_renaming_two_different_clusters_to_same_name(self):
        r=self.evaluate({'one':[face(1.,0.)], 'two':[face(0.,1.)]})
        items={k:dict(size=1,mtime=1,video=False) for k in ['one','two']}
        for k in ('one','two'):
            group=next(g for g in r['groups'] if k in g['ids'])
            people.rename(group['id'],'same')
            r=people.list_groups(items)
        merged,=r['groups']
        self.assertEqual(merged['name'],'same')
        self.assertEqual(set(merged['ids']),set(items))
        self.assertNotIn('_center',json.dumps(people.suggestions(items)))
