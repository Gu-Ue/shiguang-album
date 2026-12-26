"""On-demand local proof renderer. No network, saved versions or background startup.

Internal callers must supply a resolved catalog entry and private cache root.
Never pass paths from a client. Regions are in EXIF-oriented source pixels.
"""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import CancelledError
from time import monotonic

UNAVAILABLE = 41

if __name__ == "__main__":
    _job = json.loads(sys.argv[1])
    if os.name == "nt" and _job["model"]:
        # In the installed Anaconda interpreter, importing Pillow first may
        # bind an older VC runtime. Pin the system DLLs in this worker only.
        import ctypes

        _deps = Path(__file__).resolve().parent / "数据" / "搜索依赖"
        if (_deps / "onnxruntime").is_dir():
            _system = Path(os.environ["SystemRoot"]) / "System32"
            try:
                _dlls = [ctypes.WinDLL(str(_system / name)) for name in (
                    "vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll"
                )]
            except OSError:
                raise SystemExit(UNAVAILABLE)
            sys.path.insert(0, str(_deps))

from PIL import Image, ImageOps

import file_versions as fv
from fidelity import OneAtATime, bicubic, tiled
from scenery import DEFAULT_STRENGTH, crisp, landscape, guided


_SLOT = OneAtATime()
WEIGHT_NAME = "realesr-general-x4v3.pth"
HALO = 44  # 34 convolutions plus resampling, contrast and luminance filters
# Include the full 4624 x 3468 sensor frame, in either orientation.
MAX_PIXELS = 4624 * 3468
FULL_TIMEOUT = 12 * 60
NO_SPACE = 43
TOO_LARGE, ANIMATED, TRANSPARENT, COLOR, DECODE, REGION, MEMORY, ACCESS = range(44, 52)
# Only fixed diagnostics cross the worker boundary. Never expose image paths or tracebacks.
ERRORS = {
    NO_SPACE: "电脑临时空间不足，请释放磁盘空间后重试",
    TOO_LARGE: f"原图超过 {MAX_PIXELS:,} 像素，请使用缩小后的副本",
    ANIMATED: "暂不支持动图，请先另存为静态图片",
    TRANSPARENT: "图片有透明像素，请先在副本中填充背景",
    COLOR: "暂不支持这种色彩模式，请使用 RGB 图片",
    DECODE: "无法解码原图，请检查文件是否完整，支持 JPEG、PNG 和 WebP",
    REGION: "选区超出原图范围，请重新选区",
    MEMORY: "电脑可用内存不足，请释放内存后重试",
    ACCESS: "无法读写增强文件，请检查文件权限和可用空间",
}


class InputError(ValueError):
    def __init__(self, code):
        self.code = code
        super().__init__(ERRORS[code])


def _box(size, region):
    w, h = size
    if region is None:
        return 0, 0, w, h
    if (
        not isinstance(region, (list, tuple))
        or len(region) != 4
        or any(type(x) is not int for x in region)
    ):
        raise InputError(REGION)
    x, y, r, b = region
    if not (0 <= x < r <= w and 0 <= y < b <= h):
        raise InputError(REGION)
    return x, y, r, b


def _image(path, key, version):
    fv.check(path, key, version)
    with path.open("rb") as f:
        if fv.version(key, os.fstat(f.fileno())) != version:
            raise ValueError("源文件已变化")
        try:
            with Image.open(f, formats=["PNG", "JPEG", "WEBP"]) as im:
                if im.width * im.height > MAX_PIXELS:
                    raise InputError(TOO_LARGE)
                if getattr(im, "is_animated", False):
                    raise InputError(ANIMATED)
                if im.mode not in ("RGB", "L", "RGBA", "LA", "P", "1"):
                    raise InputError(COLOR)
                # A screenshot may have an alpha channel or an unused transparent
                # palette entry. Only reject transparency actually used in the image.
                oriented = ImageOps.exif_transpose(im)
                if "A" in oriented.getbands() or "transparency" in oriented.info:
                    rgba = oriented if oriented.mode == "RGBA" else oriented.convert("RGBA")
                    if rgba.getchannel("A").getextrema() != (255, 255):
                        raise InputError(TRANSPARENT)
                    oriented = rgba
                rgb = oriented.convert("RGB")
                rgb.info.clear()
        except InputError:
            raise
        except Image.DecompressionBombError as exc:
            raise InputError(TOO_LARGE) from exc
        except (OSError, SyntaxError, ValueError, EOFError) as exc:
            raise InputError(DECODE) from exc
    fv.check(path, key, version)
    return rgb


def _render(rgb, region, engine, strength):
    def operation(tile):
        if engine is None:
            return crisp(tile)
        base = bicubic(tile)
        prediction = engine.apply(tile).resize(base.size, Image.Resampling.LANCZOS)
        return guided(base, landscape(tile, prediction, strength), strength)

    x, y, r, b = _box(rgb.size, region)
    # Include neighbouring input pixels, then discard them, just as for full-image tiles.
    left, top = max(0, x - HALO), max(0, y - HALO)
    right, bottom = min(rgb.width, r + HALO), min(rgb.height, b + HALO)
    if (left, top, right, bottom) == (0, 0, rgb.width, rgb.height):
        area = rgb
    else:
        area = rgb.crop((left, top, right, bottom))
    result = tiled(area, operation, core=224, halo=HALO)
    if region is None:
        return result
    return result.crop((2 * (x - left), 2 * (y - top), 2 * (r - left), 2 * (b - top)))


def _child(job):
    src = Path(job["src"])
    rgb = _image(src, job["key"], job["version"])
    dest = Path(job["out"])
    if job.get("center") is not None:
        def start(size, at):
            return max(0, min(size - 160, round(at * size) - 80))
        x, y = map(start, rgb.size, job["center"])
        job["region"] = (x, y, min(x + 160, rgb.width), min(y + 160, rgb.height))
    x, y, r, b = _box(rgb.size, job["region"])
    required = (r - x) * (b - y) * 16 + 1048576
    if shutil.disk_usage(dest.parent).free < required * (2 if job.get("stage") else 1):
        return NO_SPACE
    engine = None
    if job["model"]:
        try:
            from scenery_model import Engine

            engine = Engine(Path(job["model"]))
        except (ImportError, OSError, ValueError, RuntimeError):
            return UNAVAILABLE
    image = _render(rgb, job["region"], engine, job["strength"])
    if job.get("stage"):
        folder = Path(job["stage"])
        with (folder / "full.png").open("xb") as f:
            image.save(f, "PNG", compress_level=2)
            f.flush()
            os.fsync(f.fileno())
        thumb = image.copy() if max(image.size) <= 480 else image.reduce(max(1, max(image.size) // 480))
        thumb.thumbnail((480, 480), Image.Resampling.LANCZOS)
        with (folder / "thumb.jpg").open("xb") as f:
            thumb.save(f, "JPEG", quality=90)
            f.flush()
            os.fsync(f.fileno())
    if job.get("pair"):
        image.thumbnail((2048, 2048), Image.Resampling.LANCZOS)
        base = bicubic(rgb.crop((x, y, r, b)))
        base.thumbnail((2048, 2048), Image.Resampling.LANCZOS)
        pair = Image.new("RGB", (image.width * 2, image.height))
        pair.paste(base)
        pair.paste(image, (image.width, 0))
        image = pair
    fv.check(src, job["key"], job["version"])
    if shutil.disk_usage(dest.parent).free < required:
        return NO_SPACE
    with dest.open("xb") as f:
        image.save(f, "PNG", compress_level=2)
    return 0


def preview(src, key, version, cache, models, cancel, *, strength=DEFAULT_STRENGTH, region=None, timeout=FULL_TIMEOUT,
            pair=False, center=None, stage=None):
    """Return volatile PNG bytes, actual method and any fallback notice."""
    if stage is not None and (not pair or center is not None or region is not None):
        raise ValueError("只能保存整图")
    if strength not in ("balanced", "strong"):
        raise ValueError("未知增强强度")
    if cancel.is_set():
        raise CancelledError()
    src = Path(src).absolute()
    fv.check(src, key, version)
    if region is not None:
        region = _box((MAX_PIXELS, MAX_PIXELS), region)
    deadline = monotonic() + timeout
    weight = Path(models).absolute() / WEIGHT_NAME
    use_model = weight.is_file()
    notice = "" if use_model else "模型未安装，已使用基础轻锐化"
    with tempfile.TemporaryDirectory(dir=Path(cache).absolute(), prefix="scenery-") as folder:
        for method in [strength, "basic"] if use_model else ["basic"]:
            dest = Path(folder) / (method + ".png")
            job = dict(
                src=str(src),
                key=key,
                version=version,
                out=str(dest),
                model=str(weight) if method != "basic" else None,
                strength=strength,
                region=region, pair=pair, center=center, stage=str(stage) if stage else None,
            )

            def start():
                return subprocess.Popen(
                    [sys.executable, "-B", str(Path(__file__).resolve()), json.dumps(job)],
                    stdin=subprocess.DEVNULL,
                    stdout=subprocess.DEVNULL,
                    stderr=subprocess.DEVNULL,
                    creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
                )

            remaining = deadline - monotonic()
            if remaining <= 0:
                raise TimeoutError("画质增强超时")
            try:
                _SLOT.run(start, cancel, remaining)
            except subprocess.CalledProcessError as e:
                fv.check(src, key, version)
                if e.returncode == UNAVAILABLE and method != "basic":
                    notice = "模型或运行环境不可用，已使用基础轻锐化"
                    continue
                if e.returncode in ERRORS:
                    raise ValueError(ERRORS[e.returncode]) from e
                raise ValueError(f"增强进程异常退出（代码 {e.returncode}），请重试") from e
            fv.check_cache(dest)
            with Image.open(dest, formats=["PNG"]) as im:
                if im.mode != "RGB" or im.width * im.height > MAX_PIXELS * 4:
                    raise ValueError("预览结果异常")
                im.verify()
            raw = dest.read_bytes()
            fv.check(src, key, version)
            if cancel.is_set():
                raise CancelledError()
            return raw, method, notice
    raise RuntimeError("未生成预览")


if __name__ == "__main__":
    import errno

    try:
        raise SystemExit(_child(_job))
    except InputError as exc:
        raise SystemExit(exc.code)
    except MemoryError:
        raise SystemExit(MEMORY)
    except OSError as exc:
        raise SystemExit(NO_SPACE if exc.errno == errno.ENOSPC else ACCESS)
