"""Build a first-run kit from the sanitized Git index, never from a gallery."""
import hashlib
import io
from pathlib import Path
import subprocess
import sys
import zipfile

ROOT = Path(__file__).resolve().parents[2]
PC = """album_batch app assistant_connections assistant_selection assistant_desk assistant_chat assistant_ideas assistant_actions assistant_local assistant_mcp assistant_mobile books catalog cross_review face_worker file_versions import_checks
fidelity scenery scenery_gpu scenery_model scenery_worker scenery_preview scenery_saved scenery_mobile
insights organizer_history people phone_control places recovery studio trash_cleanup
visual_search wireless standby 一键同步 相册备份""".split()
PHONE = "app_release audit bridge build compact documents previews".split()
JAVA = """AppUpdate Feedback Frost Ui Enhancement AlbumAssistant AssistantDock AlbumLesson AlbumMotion AlbumQuery Appearance Aurora Books Cleanup CrossReview GridScale GuidePlacement
HomeDeck HomeSwipe KeepSelection Main MonthRail Mosaic Motion NavIcon PageMotion PhotoFilter
PhotoMotion Prompt PromptCard ShareFile Space TideOpening TileStore Tunnel Vault VersionKey Wake Wireless""".split()
FILES = (
    [name + ".py" for name in PC]
    + ["使用手册.md", "index.html", "studio.html", "import-phone.ps1", "桌面端/album.ico", "桌面端/album.png"]
    + ["手机端/" + name + ".py" for name in PHONE]
    + ["手机端/src/" + name + ".java" for name in JAVA]
    + ["手机端/keep.pro", "手机端/AndroidManifest.xml", "手机端/res/drawable-nodpi/aurora.png",
       "手机端/res/drawable/mark.xml", "手机端/res/values/styles.xml",
       "手机端/res/values-night/styles.xml"]
)

def tracked(name):
    return subprocess.check_output(["git", "show", ":" + name], cwd=ROOT)

def package(exe, out, wheels=None):
    payload = io.BytesIO()
    with zipfile.ZipFile(payload, "w", zipfile.ZIP_DEFLATED) as inner:
        for name in FILES:
            inner.writestr(name, tracked("本地相册/" + name))
        # The native app needs no Qt runtime.
        deps = tracked("requirements.txt").decode("utf-8-sig").splitlines()
        inner.writestr("requirements.txt", "\n".join(
            line for line in deps if not line.lower().startswith(("pyside6", "shiboken6"))) + "\n")
        if wheels:
            for wheel in wheels.glob("*.whl"):
                if wheel.name.lower().startswith(("pyside6", "shiboken6", "pyqt")):
                    continue
                inner.write(wheel, ".wheels/" + wheel.name, zipfile.ZIP_STORED)
        inner.write(exe, "原生端/shiguang.exe")
        inner.write(Path(exe).with_name("standby.exe"), "原生端/standby.exe")
    digest = hashlib.sha256(payload.getvalue()).hexdigest()
    with zipfile.ZipFile(out, "x", zipfile.ZIP_DEFLATED) as kit:
        kit.writestr("payload.zip", payload.getvalue())
        for name in ("Setup.cmd", "setup_album.py"):
            data = tracked("本地相册/部署/" + name)
            if name == "setup_album.py":
                data = data.replace(b"__PAYLOAD_SHA256__", digest.encode())
            else:
                data = data.replace(b"\r\n", b"\n").replace(b"\n", b"\r\n")
            kit.writestr(name, data)
    print(len(inner.namelist()), "payload files;", hashlib.sha256(out.read_bytes()).hexdigest(), out.name)

if __name__ == "__main__":
    package(Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3]) if len(sys.argv) > 3 else None)
