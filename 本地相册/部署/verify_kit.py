"""Exercise an actual kit with two generated images. No ADB, phone or real profile."""
import hashlib
import io
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile

from package_kit import FILES


def verify(path):
    with tempfile.TemporaryDirectory() as d:
        base = Path(d).resolve()
        kit, folder = base / "安装介质", base / "照片 示例"
        os.environ["LOCALAPPDATA"] = str(base / "独立账户")
        with zipfile.ZipFile(path) as outer:
            assert sorted(outer.namelist()) == ["Setup.cmd", "payload.zip", "setup_album.py"]
            with zipfile.ZipFile(io.BytesIO(outer.read("payload.zip"))) as payload:
                code = {name for name in payload.namelist() if not name.startswith(".wheels/")}
                assert code == set(FILES) | {"requirements.txt", "原生端/shiguang.exe", "原生端/standby.exe"}
                assert not any(n.lower().startswith((".wheels/pyside6", ".wheels/shiboken6", ".wheels/pyqt"))
                               for n in payload.namelist())
                assert b"pyside" not in payload.read("requirements.txt").lower()
                assert len(set(payload.namelist())) == len(payload.namelist())
                assert all(n.endswith(".whl") and n.count("/") == 1
                           for n in payload.namelist() if n not in code)
            outer.extractall(kit)
        (folder / "旅行").mkdir(parents=True)
        sys.path.insert(0, str(kit))
        import setup_album as setup
        app = setup.install(folder)
        try:
            setup.install(folder)
        except FileExistsError:
            pass
        else:
            raise AssertionError("existing installation accepted")
        python = app / ".env/Scripts/python.exe"
        script = """
from pathlib import Path
from PIL import Image
import app, hashlib, importlib.util, imageio_ffmpeg, cv2, onnxruntime, scenery_mobile, assistant_mobile
assert importlib.util.find_spec("PySide6") is None
assert Path(imageio_ffmpeg.get_ffmpeg_exe()).is_file()
root = app.ROOT
assert root == Path.cwd().parent
files = [root/'一.jpg', root/'旅行/二.png', root.parent/'排除.png']
for i, name in enumerate(files):
    Image.new('RGB', (60, 40), (12, i*60, 43)).save(name)
def sums():
    return [hashlib.sha256(p.read_bytes()).digest() for p in files]
before = sums()
for _ in range(2):
    app.scan()
    assert {x['path'] for x in app.INDEX.values()} == {'一.jpg','旅行/二.png'}
    assert {x['album'] for x in app.INDEX.values()} == {'图库根目录','旅行'}
assert before == sums()
"""
        import json
        cfg = json.loads((app / setup.CONFIG).read_text("utf8"))
        env = setup.environment(app, cfg)
        assert Path(env["LOCALAPPDATA"]).is_relative_to(base)
        subprocess.run([python, "-c", script], cwd=app, env=env, check=True)
        print("PASS archive, installation, repeat guard, scan scope, stable labels and originals")
        print("SHA256", hashlib.sha256(path.read_bytes()).hexdigest())


if __name__ == "__main__":
    verify(Path(sys.argv[1]))
