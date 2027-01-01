"""Exercise the actual worker loop with a deterministic clock and no model."""
from contextlib import ExitStack
from pathlib import Path
import sqlite3
import tempfile
import unittest
from unittest.mock import Mock, patch

import numpy as np
import test_support
import visual_search as vs


class Finished(BaseException):
    pass


class ReferenceRanking(unittest.TestCase):
    def test_bounded_ranking_matches_full_sort_including_ties_and_stale_rows(self):
        with ExitStack() as stack:
            db=sqlite3.connect(":memory:")
            stack.callback(db.close)
            db.execute("create table photos(path text primary key,size,mtime,vec)")
            keys={}
            for i in range(720):
                path=str(i)
                values=np.array([i%5,1],dtype="f")
                keys[path]=(path,2,i)
                db.execute("insert into photos values(?,?,?,?)",(path,2,i+int(i%17==0),values.tobytes()))
            for n in (1,80,128,129,720):
                subset=dict(list(keys.items())[:n])
                full=vs.ranked_rows(db,subset,[1,0],True)
                for k in (1,6,12):
                    self.assertEqual(vs.ranked_rows(db,subset,[1,0],True,limit=k),full[:k])


class WorkerTests(unittest.TestCase):
    def setUp(self):
        scope = ExitStack()
        self.addCleanup(scope.close)
        self.root = Path(scope.enter_context(tempfile.TemporaryDirectory()))
        scope.enter_context(patch.multiple(vs, DIR=self.root, DB=self.root/'test.sqlite'))
        with patch.object(vs.threading.Thread, 'start'):
            self.engine = vs.Search()
        self.engine.update(self.root, [dict(path=p, id=p, size=5, mtime=2, video=False)
                                      for p in ('bad', 'good')])
        def pixels(path):
            if path.name == 'bad':
                raise ValueError('broken image')
            return np.zeros(3)
        scope.enter_context(patch.object(vs, 'pixels', pixels))
        self.session = Mock()
        self.session.run.return_value = [np.zeros((1, 3), dtype='f')]
        self.engine.model = Mock(return_value=self.session)

    def cycle(self, *responses):
        delays = []
        steps = iter(responses)
        def wait(delay):
            delays.append(delay)
            result = next(steps, Finished)
            if result is Finished:
                raise Finished
            return result
        with patch.object(self.engine.wake, 'wait', wait), self.assertRaises(Finished):
            self.engine.worker()
        return delays

    def test_permanent_failure_does_not_retry_same_snapshot(self):
        engine = self.engine
        engine.model.side_effect = FileNotFoundError()
        self.assertEqual(self.cycle(True), [10, 10])
        self.assertTrue(engine.status['paused'])
        rows = [dict(path=p, id=p, size=5, mtime=2, video=False) for p in ('bad', 'good')]
        engine.update(self.root, rows)
        self.assertFalse(engine.wake.is_set())
        engine.model.side_effect = None
        engine.update(self.root, rows[1:])
        self.assertTrue(engine.wake.is_set())
        self.cycle(True)
        self.assertEqual(engine.status, dict(total=1, done=1, failed=0))

    def test_bad_row_only(self):
        self.cycle(True)
        self.assertEqual(self.engine.status, dict(total=2, done=1, failed=1))
        self.engine.model.assert_called_once()

    def test_model_error_and_unwritable_log_still_allow_idle_and_wake(self):
        engine = self.engine
        engine.model.side_effect = RuntimeError('missing model')
        engine.session = engine._tokenizer = object()
        engine.idle_seconds = 0
        with patch.object(Path, 'write_text', side_effect=PermissionError):
            self.assertEqual(self.cycle(True, False), [10, 10, 10])
        self.assertTrue(engine.status['paused'])
        self.assertEqual(engine.status['reason'], 'RuntimeError')
        self.assertIsNone(engine.session)
        self.assertIsNone(engine._tokenizer)
        engine.model.side_effect = None
        self.cycle(True)
        self.assertNotIn('error', engine.status)
        self.assertEqual(engine.status['done'], 1)

    def test_transient_failures_then_success(self):
        self.engine.model.side_effect = [OSError(), OSError(), self.session]
        self.assertEqual(self.cycle(True, False, False), [10, 1, 3, 10])
        self.assertEqual(self.engine.status['done'], 1)
        self.assertNotIn('error', self.engine.status)

    def test_limit_and_restart(self):
        with patch.object(vs.sqlite3, 'connect', side_effect=OSError()) as connect:
            self.assertEqual(self.cycle(True, False, False, False, False), [10, 1, 3, 10, 10, 10])
            self.assertEqual(connect.call_count, 4)
        self.assertTrue(self.engine.status['paused'])
        self.assertEqual(self.engine.status['retries'], 3)
        self.assertTrue((self.root/'错误.log').exists())
        self.cycle(True)
        self.assertEqual(self.engine.status['done'], 1)

    def test_busy_interrupted_by_refresh(self):
        error = sqlite3.OperationalError()
        error.sqlite_errorcode = sqlite3.SQLITE_BUSY
        self.engine.model.side_effect = [error, OSError(), self.session]
        self.assertEqual(self.cycle(True, True, False), [10, 1, 1, 10])
        self.assertEqual(self.engine.status['done'], 1)


if __name__ == '__main__':
    unittest.main()
