"""Synthetic PC previews. Does not require weights or an album."""
from io import BytesIO
import inspect
import json
from pathlib import Path
import tempfile
import threading
from types import SimpleNamespace
from unittest import TestCase, mock

from PIL import Image
from scenery import landscape, guided
from scenery_preview import compare, worker


class PreviewTests(TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        root = Path(folder.name)
        self.src = root / 'fake.jpg'
        Image.linear_gradient('L').resize((270, 171)).convert('RGB').save(self.src)
        key = 'a' * 24
        self.body = dict(id=key, version=worker.fv.version(key, self.src.stat()))
        self.stop = threading.Event()
        self.app = SimpleNamespace(LOCK=threading.RLock(), DATA=root, READY=True,
                                   SCANNING=False, checked_item=mock.Mock(return_value=(
                                       dict(video=False), self.src)))

    def test_default_is_strong_on_every_path(self):
        for f in (landscape, guided, worker.preview):
            self.assertEqual(inspect.signature(f).parameters['strength'].default, 'strong')
        with mock.patch.object(worker, 'preview', return_value=(b'', 'strong', '')) as call:
            compare(self.app, self.body, self.stop)
            self.assertEqual(call.call_args.kwargs['strength'], 'strong')
            compare(self.app, dict(self.body, strength='balanced'), self.stop)
            self.assertEqual(call.call_args.kwargs['strength'], 'balanced')

    def test_full_frame_deadline_keeps_local_budget(self):
        with mock.patch.object(worker, "preview", return_value=(b"", "strong", "")) as render:
            for center, timeout in [(None, 720), ([.5, .5], 360)]:
                compare(self.app, dict(self.body, center=center), self.stop)
                self.assertEqual(render.call_args.kwargs["timeout"], timeout)

    def test_edges_whole_fallback_and_cleanup(self):
        before = self.src.read_bytes()
        for center, size in [([0, 1], (640, 320)), (None, (1080, 342))]:
            packet = compare(self.app, dict(self.body, center=center), self.stop)
            meta, raw = packet.split(b'\n', 1)
            self.assertEqual(json.loads(meta)['method'], 'basic')
            with Image.open(BytesIO(raw)) as im:
                self.assertEqual(im.size, size)
                self.assertFalse(im.getexif())
            self.assertEqual(before, self.src.read_bytes())
            self.assertEqual(list(self.src.parent.iterdir()), [self.src])

    def test_invalid_request(self):
        for fields in [dict(id='bad'), dict(version=None), dict(path='fake.jpg'),
                       dict(center=[0, True]), dict(center=[float('nan'), 0]),
                       dict(center=[1.001, 0]), dict(center=[])]:
            with self.assertRaises(ValueError):
                compare(self.app, dict(self.body, **fields), self.stop)
        self.app.checked_item.assert_not_called()
        self.app.checked_item.return_value = dict(video=True), self.src
        with self.assertRaises(ValueError):
            compare(self.app, self.body, self.stop)
        self.app.checked_item.return_value = dict(video=False), self.src
        with self.assertRaises(ValueError):
            compare(self.app, dict(self.body, version='0' * 32), self.stop)
