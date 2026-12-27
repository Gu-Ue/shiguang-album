"""Synthetic face vectors only. The default case never imports app or people."""
import json
import os
from pathlib import Path
import runpy
import sqlite3
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
SCRIPT = HERE/'验证人物.py'


class IsolationTests(unittest.TestCase):
    def test_default_refuses_before_import_or_db_access(self):
        with patch.dict(os.environ, clear=True), patch.dict(sys.modules, app=None, people=None), \
                patch.object(sqlite3, 'connect', side_effect=AssertionError) as connect, \
                self.assertRaisesRegex(SystemExit, 'ALBUM_DATA'):
            runpy.run_path(str(SCRIPT), run_name='__main__')
        connect.assert_not_called()

    def test_project_path_refused(self):
        with patch.dict(os.environ, ALBUM_DATA=str(HERE)), patch.dict(sys.modules, app=None), \
                self.assertRaisesRegex(SystemExit, 'ALBUM_DATA'):
            runpy.run_path(str(SCRIPT), run_name='__main__')

    def test_timeline_only_exposes_current_bound_desktop_samples(self):
        import people
        rows = [{"name": "new"}, {"name": "old"}]
        items = {str(i): {"version": "ok"} for i in range(8)}
        edits = [{"sample": {"id": "1", "version": "old"}},
                 {"versions": {"0": "", "gone": "ok", "1": "expired",
                               **{str(i): "ok" for i in range(2, 8)}}}]
        with patch.object(people, "visible_groups", return_value={"recent": rows}), \
                patch.object(people, "history", return_value=edits):
            recent = people.desktop_groups(items)["recent"]
        self.assertEqual(recent[0]["previewIds"], ["2", "3", "4", "5"])
        self.assertEqual(recent[1]["previewIds"], [])
        self.assertNotIn("previewIds", rows[0])

    def test_suggestions_reuse_detections_and_refresh_on_file_change(self):
        import people
        with tempfile.TemporaryDirectory() as td:
            root=Path(td)
            items={}
            db=root/'faces.sqlite'
            with sqlite3.connect(db) as conn:
                conn.execute('create table files(id text primary key,size integer,t real,faces text)')
                for i in range(4):
                    v=([1.,0.] if i<2 else [.4,.916515])+[0.]*126
                    items[str(i)]=dict(size=1,mtime=1,video=False)
                    face=dict(vec=v,score=1,box=[0,0,1,1])
                    conn.execute('insert into files values(?,?,?,?)',(str(i),1,1,json.dumps([face])))
            conn.close()
            with patch.multiple(people,DB=db,EDITS=root/'edits',LABELS=root/'names',
                                version=None,cache=None,_pairs=None):
                json.dumps(people.list_groups(items))
                with patch.object(sqlite3,'connect',side_effect=AssertionError):
                    first=people.suggestions(items)
                    self.assertEqual([p['score'] for p in first['pairs']],[.4])
                    self.assertEqual(people.suggestions(items),first)
                    self.assertNotIn('_center',json.dumps(first))
                del items['3']
                self.assertEqual(people.suggestions(items)['pairs'],[])
                with self.assertRaises(ValueError):
                    people.merge_suggestion(items,dict(revision=first['revision'],**first['pairs'][0]))

    def test_synthetic_groups(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            folder = root/'人物'
            folder.mkdir()
            items = {}
            db = sqlite3.connect(folder/'faces.sqlite')
            try:
                with db:
                    db.execute('create table files(id text primary key,size integer,t real,faces text)')
                    for i, groups in enumerate([[0, 1], [0], [0], [0], [0], [1], [1], [], []]):
                        key = f'{i:024x}'
                        items[key] = dict(id=key, size=10, mtime=1., path=f'A/{i}.jpg', video=False)
                        faces = [dict(vec=[int(j == g) for j in range(128)], box=[.1, .1, .2, .2],
                                      score=1-i*.01) for g in groups]
                        db.execute('insert into files values(?,?,?,?)', (key, 10, 1, json.dumps(faces)))
            finally:
                db.close()
            (root/'索引.json').write_text(json.dumps(items), 'utf8')
            code = "import test_support,runpy;runpy.run_path('验证人物.py',run_name='__main__')"
            p = subprocess.run([sys.executable, '-B', '-c', code], cwd=HERE, timeout=30,
                               env=dict(os.environ, ALBUM_DATA=td, PYTHONUTF8='1'),
                               encoding='utf8', capture_output=True)
            self.assertEqual(p.returncode, 0, p.stderr)
            self.assertEqual(p.stdout.count('PASS'), 2)


if __name__ == '__main__':
    unittest.main()
