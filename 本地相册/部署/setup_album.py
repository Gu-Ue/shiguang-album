"""Interactive first deployment. No telemetry, network listener or automatic media import."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import socket
import subprocess
import sys
import uuid
import zipfile

BASE = Path(__file__).resolve().parent
DIGEST = "__PAYLOAD_SHA256__"
CONFIG = "部署配置.json"
PACKAGE = "org.shiguang.album"
LAUNCH = "启动时光相册.cmd"
MOBILE = "配置安卓手机.cmd"


def ask(prompt):
    return input(prompt + " [y/N] ").strip().lower() == "y"


def run(cmd, **kwargs):
    subprocess.run([str(x) for x in cmd], check=True, **kwargs)


def clean_env():
    return {k: v for k, v in os.environ.items()
            if not k.upper().startswith(("ALBUM_", "PYTHON", "PIP_", "VIRTUAL_ENV"))}


def settings(app, cfg):
    temp = app / (uuid.uuid4().hex + ".tmp")
    temp.write_text(json.dumps(cfg, ensure_ascii=False), "utf8")
    temp.replace(app / CONFIG)


def environment(app, cfg):
    ident = cfg["profile"]
    if not re.fullmatch("[a-f0-9]{32}", ident):
        raise ValueError("配置损坏，请保留原目录。")
    profile = Path(os.environ["LOCALAPPDATA"]) / "ShiguangProfiles" / ident
    if cfg.get("pairedBuild") and not (profile / "ShiguangAlbum").is_dir():
        raise ValueError("未找到此图库原有身份，请在原 Windows 账户恢复后重试。")
    profile.mkdir(parents=True, exist_ok=True)
    env = clean_env()
    tmp = app / ".tmp"
    tmp.mkdir(exist_ok=True)
    env.update(LOCALAPPDATA=str(profile), PYTHONUTF8="1", TEMP=str(tmp), TMP=str(tmp),
               ALBUM_PYTHON=str(app / ".env/Scripts/pythonw.exe"))
    if cfg.get("device"):
        # Installation target and the active registered sync phone can differ.
        env["ALBUM_ADB"] = cfg["adb"]
    return env


def validate(folder, kit):
    root = Path(folder).resolve(strict=True)
    blocked = [Path.home(), Path(os.environ.get("WINDIR", "C:/Windows")),
               Path(os.environ.get("ProgramFiles", "C:/Program Files"))]
    if (not root.is_dir() or root == Path(root.anchor) or str(root).startswith("\\\\")
            or root in blocked or root.name == "本地相册"
            or kit.is_relative_to(root) or root.is_relative_to(kit)
            or any((d / ".git").exists() or (d / CONFIG).exists() for d in (root, *root.parents))):
        raise ValueError("请选择单独的本地照片文件夹，避开程序、代码仓库、用户主目录与盘符根目录。")
    app = root / "本地相册"
    if os.path.lexists(app):
        raise FileExistsError("已有「本地相册」，不会覆盖。请用原目录的启动或配置手机入口。")
    return app


def setup_acceleration(python, app, env, source):
    # DirectML and the CPU wheel both supply onnxruntime. Never mix their files.
    if os.name != "nt":
        return
    probe = ("import sys; sys.path.insert(0, '.'); import scenery_gpu as g; "
             "sys.exit(0 if g.select_device(g.adapters()) is not None else 1)")
    try:
        hardware = subprocess.run([python, "-I", "-B", "-c", probe], cwd=app, env=env,
                                  capture_output=True, timeout=15)
        if hardware.returncode:
            return
        if source and not any((app / ".wheels").glob("onnxruntime_directml-1.24.4-*.whl")):
            print("离线包未附独显组件，画质增强将使用 CPU。")
            return
        run([python, "-I", "-m", "pip", "--isolated", "install", "--disable-pip-version-check",
             "--no-cache-dir", "--only-binary=:all:", "--no-deps", "--target", ".tmp/gpu",
             *source, "onnxruntime-directml==1.24.4"], cwd=app, env=env, timeout=180)
        run([python, "-I", "-B", "-c", "import sys;sys.path.insert(0,'.tmp/gpu');"
             "sys.path.append('.');import visual_search;import onnxruntime as ort;sys.exit(0 if 'DmlExecutionProvider' in ort.get_available_providers() else 1)"],
            cwd=app, env=env, timeout=30)
        (app / ".tmp/gpu").rename(app / "增强依赖")
    except (OSError, subprocess.SubprocessError):
        print("独显组件未就绪，画质增强将使用 CPU。")


def setup_runtime(app):
    env = clean_env()
    tmp = app / ".tmp"
    tmp.mkdir()
    env.update(TEMP=str(tmp), TMP=str(tmp), PYTHONUTF8="1")
    run([sys.executable, "-I", "-m", "venv", ".env"], cwd=app, env=env)
    python = app / ".env/Scripts/python.exe"
    source = ["--no-index", "--find-links=.wheels"] if (app / ".wheels").is_dir() else []
    run([python, "-I", "-m", "pip", "--isolated", "install", "--disable-pip-version-check",
         "--no-cache-dir", "--only-binary=:all:", *source, "-r", "requirements.txt"], cwd=app, env=env)
    run([python, "-I", "-m", "pip", "--isolated", "--disable-pip-version-check", "check"], cwd=app, env=env)
    run([python, "-I", "-c", "import sys;sys.path.insert(0,'.');import PIL,numpy,cryptography,psutil,app,insights"],
        cwd=app, env=env)
    # Match the app's DLL preload order before OpenCV loads its own runtime.
    probe = subprocess.run([python, "-I", "-B", "-c",
                            "import sys;sys.path.insert(0,'.');import visual_search, cv2, onnxruntime"],
                           cwd=app, env=env, capture_output=True)
    setup_acceleration(python, app, env, source)
    if probe.returncode:
        print("视觉组件未就绪，仍可浏览照片。请检查 x64 Visual C++ 运行库与 Python 版本。")


def install(folder, kit=BASE, digest=DIGEST):
    app = validate(folder, kit)
    payload = kit / "payload.zip"
    if hashlib.sha256(payload.read_bytes()).hexdigest() != digest:
        raise ValueError("安装包不完整，请重新解压同一版本。")
    app.mkdir()
    try:
        with zipfile.ZipFile(payload) as z:
            z.extractall(app)
        setup_runtime(app)
        shutil.copyfile(kit / "setup_album.py", app / "setup_album.py")
        for name, action in [(LAUNCH, "start"), (MOBILE, "phone")]:
            (app / name).write_text('@echo off\ncd /d "%~dp0" || exit /b 1\n'
                                    '".env\\Scripts\\python.exe" -I setup_album.py ' + action +
                                    '\nif errorlevel 1 (\n  pause\n  exit /b 1\n)\n', "ascii")
        settings(app, {"profile": uuid.uuid4().hex, "root": str(app.parent)})
    except BaseException:
        # Never recursively delete anything in a user-selected location.
        failed = app.with_name(".时光未完成-" + uuid.uuid4().hex)
        app.rename(failed)
        print("未完成的程序已隔离至", failed, "，可以重新运行向导。")
        raise
    return app


def java_sdk(app):
    custom = os.getenv("ALBUM_ANDROID_TOOLS")
    java = os.getenv("ALBUM_JAVA") or os.getenv("JAVA_HOME")
    sdk = os.getenv("ANDROID_SDK_ROOT") or os.getenv("ANDROID_HOME")
    if not java and shutil.which("javac.exe"):
        java = Path(shutil.which("javac.exe")).parent.parent
    if not sdk:
        sdk = Path(os.environ["LOCALAPPDATA"]) / "Android/sdk"
    sdk = Path(sdk)
    if custom:
        bt, jar = Path(custom) / "android-13", Path(custom) / "platform.jar"
    else:
        bt, jar = sdk / "build-tools/33.0.2", sdk / "platforms/android-33/android.jar"
    adb = os.environ.get("ALBUM_ADB") or str((Path(custom) if custom else sdk) / "platform-tools/adb.exe")
    if not Path(adb).is_file():
        adb = shutil.which("adb.exe")
    if not java or not (Path(java) / "bin/javac.exe").is_file():
        raise ValueError("请安装 JDK 11，设置 JAVA_HOME 后重新打开「配置安卓手机」。")
    if not jar.is_file() or not all((bt / name).is_file() for name in
                                   ["aapt2.exe", "zipalign.exe", "lib/d8.jar", "lib/apksigner.jar"]):
        raise ValueError("请用 Android SDK Manager 安装 Android 33 平台、Build Tools 33.0.2 和 "
                         "Platform Tools，设置 ANDROID_HOME 后重试。")
    return {"ALBUM_JAVA": str(java), "ALBUM_BUILD_TOOLS": str(bt),
            "ALBUM_PLATFORM_JAR": str(jar)}, adb


GOOGLE = "https://dl.google.com/android/repository/"
ARCHIVES = [
    ("jdk", "https://corretto.aws/downloads/resources/11.0.33.1.1/"
     "amazon-corretto-11.0.33.1.1-windows-x64-jdk.zip",
     "a14687cfc240373b36277d354484ab36a45f7e604f345e7b977b21143c6e9775", "bin/javac.exe"),
    ("platform", GOOGLE + "platform-33-ext5_r01.zip",
     "a6499e158fdd7140e3e466314b273016281fefcc", "android.jar"),
    ("build", GOOGLE + "build-tools_r33.0.2-windows.zip",
     "1f33813c884a039f242b386e9127d3a96915066f", "aapt2.exe"),
    ("adb", GOOGLE + "platform-tools_r37.0.3-win.zip",
     "7fea85bc18d0480bc81d3603952d666f49496e5a", "adb.exe"),
]


def fetch_tools(app):
    """Only after interactive consent. Extract privately, never alter global SDK or PATH."""
    import urllib.request
    import tempfile
    home = app / ".android-sdk"
    home.mkdir(exist_ok=True)
    locations = {}
    for name, url, expected, item in ARCHIVES:
        dest = home / name
        if not dest.exists():
            print("下载便携工具", url)
            with tempfile.TemporaryDirectory(dir=home) as tmp:
                archive = Path(tmp) / "tool.zip"
                check = hashlib.new("sha256" if len(expected) == 64 else "sha1")
                with urllib.request.urlopen(url, timeout=60) as response, archive.open("xb") as out:
                    if not response.url.startswith("https://"):
                        raise ValueError("工具来源不安全。")
                    while chunk := response.read(1024 * 512):
                        check.update(chunk)
                        out.write(chunk)
                if check.hexdigest() != expected:
                    raise ValueError("工具下载校验失败，请重新下载或使用本机 SDK。")
                with zipfile.ZipFile(archive) as z:
                    z.extractall(Path(tmp) / "unpacked")
                matches = list((Path(tmp) / "unpacked").glob("*/" + item))
                if len(matches) != 1:
                    raise ValueError("工具目录异常，请手动指定 JDK 与 Android SDK。")
                (Path(tmp) / "unpacked" / matches[0].relative_to(Path(tmp) / "unpacked").parts[0]).rename(dest)
        if not (dest / item).is_file():
            raise ValueError("工具不完整，请改用本机 SDK。")
        locations[name] = dest
    return ({"ALBUM_JAVA": str(locations["jdk"]), "ALBUM_BUILD_TOOLS": str(locations["build"]),
             "ALBUM_PLATFORM_JAR": str(locations["platform"] / "android.jar")},
            str(locations["adb"] / "adb.exe"))


def phone_tools(app):
    try:
        return java_sdk(app)
    except ValueError as exc:
        if not all((app / ".android-sdk" / name / item).is_file() for name, _, _, item in ARCHIVES):
            print(exc)
            print("也可下载独立的 Amazon Corretto 11 与 Google Android SDK，约 330 MB，仅放在本程序内。")
            print("Android SDK 条款 https://developer.android.com/studio/terms")
            print("Corretto 许可 https://github.com/corretto/corretto-11/blob/develop/LICENSE")
            if not ask("已阅读并同意许可，下载以上便携工具吗？"):
                raise
        return fetch_tools(app)


def build_phone(app, cfg):
    tools, adb = phone_tools(app)
    env = environment(app, cfg)
    state = Path(env["LOCALAPPDATA"]) / "ShiguangAlbum"
    if cfg.get("pairedBuild") and not all((state / name).is_file() for name in
                                         ["server.key", "server.pem", "signing.txt", "android.p12"]):
        raise ValueError("旧身份文件缺失，请先恢复，不能直接生成新签名。")
    run([app / ".env/Scripts/python.exe", "build.py"], cwd=app / "手机端", env={**env, **tools})
    apk = app / "手机端/发布/时光相册.apk"
    if not apk.is_file():
        raise ValueError("未生成 APK。")
    cfg["pairedBuild"] = True
    settings(app, cfg)
    return apk, adb


def adb_text(adb, *args, timeout=15):
    result = subprocess.run([adb, *args], timeout=timeout, capture_output=True, check=True)
    return result.stdout.decode("utf8", "replace").strip()


def devices(adb):
    items = {}
    for line in adb_text(adb, "devices", "-l").splitlines():
        parts = line.split()
        if len(parts) >= 2 and parts[1] in ("device", "offline", "unauthorized"):
            serial = parts[0]
            if re.fullmatch(r"[A-Za-z0-9_.-]+", serial) and not serial.startswith("emulator-"):
                items[serial] = parts[1]
    return items


def install_phone(adb, serial, apk):
    if devices(adb).get(serial) != "device":
        raise ValueError("设备已离线或未授权，请重新连接。")
    prefix = (adb, "-s", serial)
    result = adb_text(*prefix, "shell", "pm", "list", "packages", "-u", PACKAGE)
    if result:
        raise ValueError("可能已有时光相册或保留数据。为防签名冲突已停止，请使用原安装来源升级。")
    response = adb_text(*prefix, "install", str(apk), timeout=180)
    if "Success" not in response.splitlines():
        raise ValueError("手机未确认安装，请检查系统提示。")


def phone(app, cfg):
    apk, adb = build_phone(app, cfg)
    print("配套安装包已验证，可手动安装：", apk)
    if adb and ask("要查看 USB 设备并安装吗？请只连接要安装的新手机"):
        entries = devices(adb)
        for serial, status in entries.items():
            print(serial, {"device": "已授权", "offline": "离线", "unauthorized": "请在手机确认 USB 调试"}[status])
        if "device" in entries.values():
            selected = input("输入要安装的完整设备编号，直接回车跳过：").strip()
            if selected and entries.get(selected) != "device":
                raise ValueError("未选中已授权设备。")
            if selected and ask("仅在 " + selected + " 首次安装时光相册？"):
                install_phone(adb, selected, apk)
                cfg.update(device=selected, adb=str(adb))
                settings(app, cfg)
                print("安装成功。首次同步请到「连接手机 → 数据线同步」登记手机。")
        else:
            print("没有已授权设备。可稍后重试。")
    print("下一步：电脑「连接手机」开启局域网，手机「管理 → 连接电脑」核对并确认配对。")
    print("不会自动接收、同步或删除照片。")


def launch(app, cfg):
    with socket.socket() as sock:
        try:
            sock.bind(("127.0.0.1", 18764))
        except OSError as exc:
            raise ValueError("本机服务端口已占用，请退出其他相册，稍后再启动。") from exc
    # Native startup errors are reported by eframe in a file, even on exit 0.
    log = app / "原生端/启动错误.txt"
    before = log.stat().st_mtime_ns if log.is_file() else None
    child = subprocess.Popen([app / "原生端/shiguang.exe"], cwd=app, env=environment(app, cfg))
    try:
        code = child.wait(timeout=4)
    except subprocess.TimeoutExpired:
        return
    if log.is_file() and log.stat().st_mtime_ns != before:
        detail = log.read_text("utf8", errors="replace")[:1024].lower()
        if "opengl" in detail or "wgl" in detail:
            raise ValueError("无法启动图形界面。请更新显卡驱动，确认支持 OpenGL 2.0 或更高版本后重试。")
        raise ValueError("图形界面启动失败，请查看「原生端/启动错误.txt」。")
    if code:
        raise ValueError(f"相册启动失败，退出码 {code}。")


def main():
    if len(sys.argv) == 1:
        from tkinter import Tk, filedialog, messagebox
        root = Tk()
        root.withdraw()
        folder = filedialog.askdirectory(title="时光相册 · 请选择照片文件夹", mustexist=True)
        if not folder:
            return
        app = validate(folder, BASE)
        with zipfile.ZipFile(BASE / "payload.zip") as bundle:
            mode = "使用随包附带的离线依赖" if any(n.startswith(".wheels/") for n in bundle.namelist()) else "从 PyPI 下载依赖"
        if not messagebox.askokcancel("首次部署 · 电脑端",
            f"图库  {app.parent}\n\n启动后索引这里直接存放的照片和子目录。不会移动原件。\n\n"
            f"将在 {app} 安装程序并{mode}。仅选择自己控制的本机目录。"):
            return
        root.destroy()
        print("正在创建独立环境，首次安装可能需要几分钟。")
        app = install(folder)
        print("电脑端已就绪。下次请双击", app / LAUNCH)
        print("安卓手机可随时用", app / MOBILE, "配置。")
        action = "new"
    else:
        app, action = BASE, sys.argv[1]
    cfg = json.loads((app / CONFIG).read_text("utf8"))
    if app.parent != Path(cfg["root"]) or app.name != "本地相册":
        raise ValueError("图库路径已变化，已停止启动，请先检查迁移位置。")
    if action in ("sync", "rescan"):
        # Use the same profile, device and bundled runtime as the native launcher.
        args = ["一键同步.py"] if action == "sync" else ["-c", "import 一键同步 as sync; sync.scan()"]
        run([app / ".env/Scripts/python.exe", "-X", "utf8", "-u", *args],
            cwd=app, env=environment(app, cfg))
        return
    if action == "phone" or (action == "new" and ask("现在生成配套安卓 APK？需要 JDK 11 和 Android SDK")):
        try:
            phone(app, cfg)
        except (OSError, ValueError, subprocess.SubprocessError) as err:
            if action == "phone":
                raise ValueError(f"安卓配置未完成，已保留电脑版。{err}") from err
            print("安卓配置未完成，已保留电脑版。", err)
        input("按回车继续。")
    if action == "start" or (action == "new" and ask("现在启动电脑相册并扫描所选目录？")):
        launch(app, cfg)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, subprocess.SubprocessError, zipfile.BadZipFile) as error:
        print("操作未完成。", error)
        sys.exit(1)
