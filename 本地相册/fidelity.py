"""Local enhancement primitives. Importing this module starts no services or ML runtime."""
from concurrent.futures import CancelledError
import threading

from PIL import Image


def bicubic(rgb):
    return rgb.resize((2 * rgb.width, 2 * rgb.height), Image.Resampling.BICUBIC)


def conservative(base, restored):
    """Constrain the change relative to ordinary upsampling, especially at edges."""
    import numpy as np

    if base.size != restored.size or base.mode != "RGB" or restored.mode != "RGB":
        raise ValueError("Expected two aligned RGB images")
    original = np.asarray(base, dtype=np.float32)
    delta = np.asarray(restored, dtype=np.float32) - original
    luminance = original @ np.array([.299, .587, .114], dtype=np.float32)
    pad = np.pad(luminance, 1, mode="edge")
    windows = np.lib.stride_tricks.sliding_window_view(pad, (3, 3))
    contrast = np.ptp(windows, axis=(-2, -1))
    limit = 3 + 9 / (1 + (contrast / 24) ** 2)
    # One scalar per pixel keeps the residual direction. No local warps.
    gain = np.minimum(.6, limit / np.maximum(1, np.max(np.abs(delta), axis=2)))
    return Image.fromarray((original + gain[..., None] * delta).round().astype("uint8"))


def light(rgb):
    """Range-weighted 3x3 smoothing. Protect edges at full RGB contrast."""
    import numpy as np

    a = np.asarray(rgb, dtype=np.float32)
    h, w = a.shape[:2]
    pad = np.pad(a, ((1, 1), (1, 1), (0, 0)), mode="edge")
    total, weight = a * 4, np.full((h, w, 1), 4, dtype=np.float32)
    for y in range(3):
        for x in range(3):
            if (y, x) == (1, 1):
                continue
            neighbor = pad[y:y+h, x:x+w]
            distance = np.sum((neighbor - a) ** 2, axis=2, keepdims=True)
            factor = np.exp(-distance / (6 * 12**2)) * (2 if x == 1 or y == 1 else 1)
            total += neighbor * factor
            weight += factor
    return bicubic(Image.fromarray((total / weight).round().clip(0, 255).astype("uint8")))


def archival(rgb, prediction=None):
    """Denoise an old print. AI may reinforce measured changes, never draw edges."""
    import numpy as np
    from scenery import _contrast
    base = bicubic(rgb)
    original = np.asarray(base, dtype=np.float32)
    delta = np.asarray(light(rgb), dtype=np.float32) - original
    contrast = _contrast(base.convert("L"))
    # Keep text, window frames and facial contours unchanged. Avoid chroma shifts.
    gain = np.clip((70 - contrast) / 45, 0, 1)
    if prediction is not None:
        suggested = np.asarray(prediction, dtype=np.float32) - original
        # A model-only detail (or disagreement with the measured filter) has no weight.
        ratio = np.clip(np.sign(delta) * suggested / np.maximum(1, np.abs(delta)), 0, 2)
        delta *= .75 + .25 * ratio
    residual = np.clip(delta, -8, 8) * gain[..., None]
    return Image.fromarray(np.rint(original + residual).clip(0, 255).astype("uint8"))


def tiled(rgb, operation, *, scale=2, core=112, halo=32, cancel=None, progress=None):
    """Discard overlapping halos. Keep global edges at the same location as full inference."""
    if rgb.mode != "RGB" or scale not in (1, 2, 4) or core < 1 or halo < 0:
        raise ValueError("Invalid tile parameters")

    def check():
        if cancel is not None and cancel.is_set():
            raise CancelledError()

    check()
    out = Image.new("RGB", (scale * rgb.width, scale * rgb.height))
    total = ((rgb.width + core - 1) // core) * ((rgb.height + core - 1) // core)
    done = 0
    for y in range(0, rgb.height, core):
        for x in range(0, rgb.width, core):
            check()
            left, top = max(0, x - halo), max(0, y - halo)
            right, bottom = min(x + core, rgb.width), min(y + core, rgb.height)
            part = rgb.crop((left, top, min(right + halo, rgb.width), min(bottom + halo, rgb.height)))
            processed = operation(part)
            check()
            if processed.size != (part.width * scale, part.height * scale) or processed.mode != "RGB":
                raise ValueError("Unexpected tile output")
            region = (x - left, y - top, right - left, bottom - top)
            out.paste(processed.crop(tuple(i * scale for i in region)), (x * scale, y * scale))
            if progress:
                done += 1
                progress(done, total)
    return out


class OneAtATime:
    """Nonblocking admission for one disposable worker per host service."""

    def __init__(self):
        self._slot = threading.Lock()

    def enhance(self, model_factory, basic_factory, cancel, timeout):
        """No silent substitution. Only a missing model or reported OOM may fall back.

        Worker contract: use separate temporary outputs and return 42 for GPU OOM.
        The host publishes only the output corresponding to the returned method.
        """
        from subprocess import CalledProcessError
        from time import monotonic

        deadline = monotonic() + timeout
        if model_factory is None:
            message = "未安装模型，使用基础增强"
        else:
            try:
                self.run(model_factory, cancel, timeout)
                return "model", ""
            except CalledProcessError as error:
                if error.returncode != 42:
                    raise
                message = "显存不足，已释放模型并切换到基础增强"
        remaining = deadline - monotonic()
        if remaining <= 0:
            raise TimeoutError("画质增强超时")
        self.run(basic_factory, cancel, remaining)
        return "basic", message

    def run(self, process_factory, cancel, timeout, *, tick=None):
        """Worker exit is the resource boundary. The caller owns its private temp directory."""
        from subprocess import TimeoutExpired, CalledProcessError
        from time import monotonic

        if not self._slot.acquire(blocking=False):
            raise RuntimeError("画质增强正在运行")
        try:
            if cancel.is_set():
                raise CancelledError()
            deadline = monotonic() + timeout
            with process_factory() as child:
                try:
                    while True:
                        if cancel.is_set():
                            raise CancelledError()
                        if monotonic() >= deadline:
                            raise TimeoutError("画质增强超时")
                        try:
                            code = child.wait(timeout=0.03)
                        except TimeoutExpired:
                            if tick:
                                tick()
                            continue
                        if cancel.is_set():
                            raise CancelledError()
                        if code:
                            raise CalledProcessError(code, child.args)
                        return
                finally:
                    if child.poll() is None:
                        child.kill()
                        child.wait()
        finally:
            self._slot.release()
