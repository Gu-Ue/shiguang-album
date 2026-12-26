"""Scenic screenshot 2x comparison. This module never starts or loads a model."""
from PIL import Image, ImageFilter


DEFAULT_STRENGTH = "strong"

def landscape(rgb, prediction, strength=DEFAULT_STRENGTH):
    """Fuse a 2x prediction with measured screenshot detail in luminance only.

    Accept an already aligned prediction. Keep the screenshot's chroma and
    suppress large luminance shifts and invented edges in flat areas.
    """
    import numpy as np

    if strength not in ("balanced", "strong"):
        raise ValueError("Unknown landscape strength")
    if rgb.mode != "RGB" or prediction.mode != "RGB" or prediction.size != (2 * rgb.width, 2 * rgb.height):
        raise ValueError("Expected a screenshot and an aligned 2x RGB prediction")
    base = rgb.resize(prediction.size, Image.Resampling.BICUBIC)
    y, ai = base.convert("L"), prediction.convert("L")
    arr = np.asarray(base, dtype=np.int16)
    # The local range comes exclusively from the input. The prediction cannot
    # raise its own confidence by adding texture to the sky.
    lo = np.asarray(y.filter(ImageFilter.MinFilter(5)), dtype=np.float32)
    hi = np.asarray(y.filter(ImageFilter.MaxFilter(5)), dtype=np.float32)
    contrast = hi - lo
    texture = np.clip((contrast - 3) / 25, 0, 1)
    edge = np.clip((contrast - 65) / 90, 0, 1)
    delta = np.asarray(ai, dtype=np.float32) - np.asarray(y, dtype=np.float32)
    slow = np.asarray(ai.filter(ImageFilter.GaussianBlur(3)), dtype=np.float32)
    slow -= np.asarray(y.filter(ImageFilter.GaussianBlur(3)), dtype=np.float32)
    detail = delta - slow
    if strength == "balanced":
        limit = texture * (19 - 10 * edge)
        amount = .60
    else:
        limit = texture * (42 - 19 * edge)
        amount = .94
    adj = np.clip(detail * amount, -limit, limit).round().astype(np.int16)
    # Apply identical offsets without clipping any individual colour channel.
    np.clip(adj, -arr.min(axis=2), 255 - arr.max(axis=2), out=adj)
    return Image.fromarray((arr + adj[:, :, None]).astype("uint8"))


def crisp(rgb):
    """Fast CPU-only fallback, independent of the neural runtime."""
    return rgb.resize((rgb.width * 2, rgb.height * 2), Image.Resampling.BICUBIC).filter(
        ImageFilter.UnsharpMask(radius=1.5, percent=82, threshold=4))


def guided(base, enhanced, strength=DEFAULT_STRENGTH):
    """Reduce changes that erase or reverse local brightness contrast.

    Use the original screenshot as evidence. The proposed change is strongest
    where the input already contains a matching edge. This does not establish
    the real shape of any object.
    """
    import numpy as np

    if strength not in ("balanced", "strong"):
        raise ValueError("Unknown landscape strength")
    if base.size != enhanced.size or base.mode != "RGB" or enhanced.mode != "RGB":
        raise ValueError("Expected aligned RGB images")
    y = base.convert("L")
    a = np.asarray(base, dtype=np.int16)
    delta = np.asarray(enhanced, dtype=np.int16)[:, :, 0] - a[:, :, 0]
    blurred = np.asarray(y.filter(ImageFilter.GaussianBlur(1.6)), dtype=np.float32)
    signal = np.asarray(y, dtype=np.float32) - blurred
    strong = strength == "strong"
    same = delta * signal > 0
    # Opposing changes are only allowed to attenuate part of the input detail.
    gain = np.where(same, 1.7 if strong else 1.15, .44 if strong else .30)
    limit = np.minimum(29 if strong else 17, np.abs(signal) * gain)
    change = np.sign(delta) * np.minimum(np.abs(delta), np.floor(limit))
    np.clip(change, -a.min(axis=2), 255 - a.max(axis=2), out=change)
    return Image.fromarray((a + change[:, :, None]).astype("uint8"))
