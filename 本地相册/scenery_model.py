"""Optional GPU or CPU SRVGG adapter for a disposable local process. Read only raw floats from the hash-pinned archive."""
from io import BytesIO
from hashlib import sha256
import zipfile
import numpy as np
import onnxruntime as ort
from PIL import Image

EXPECTED = "8dc7edb9ac80ccdc30c3a5dca6616509367f05fbc184ad95b731f05bece96292"


# Encode only the ONNX protobuf fields used by this fixed network.
# Build in memory. No graph files or executable pickle objects are loaded.
def varint(v):
    return bytes([v]) if v < 128 else bytes([128 | (v & 127)]) + varint(v >> 7)


def field(n, v):
    if isinstance(v, int):
        return varint(n << 3) + varint(v)
    if isinstance(v, str):
        v = v.encode()
    return varint(n << 3 | 2) + varint(len(v)) + v


def info(name, channels):
    dims = [field(1, 1), field(1, channels), field(2, "h"), field(2, "w")]
    tensor = field(1, 1) + field(2, field(1, dims[0]) + b"".join(field(1, d) for d in dims[1:]))
    return field(1, name) + field(2, field(1, tensor))


def graph(path):
    with path.open("rb") as f:
        blob = f.read(4885111 + 1)
    if sha256(blob).hexdigest() != EXPECTED:
        raise ValueError("Weight mismatch")
    # Archive contains 33 Conv + PReLU pairs and the final pixel-shuffle projection.
    nodes, tensors = [], []
    with zipfile.ZipFile(BytesIO(blob)) as z:

        def weight(*shape):
            name = "w" + str(len(tensors))
            raw = z.read("archive/data/" + str(len(tensors)))
            if len(raw) != int(np.prod(shape)) * 4:
                raise ValueError("Incorrect tensor shape")
            dims = b"".join(field(1, n) for n in shape)
            tensors.append(field(5, dims + field(2, 1) + field(8, name) + field(9, raw)))
            return name

        def add(op, *args, pads=False):
            out = "layer" + str(len(nodes))
            node = b"".join(field(1, arg) for arg in args) + field(2, out) + field(4, op)
            if pads:
                node += field(5, field(1, "pads") + field(20, 7) + field(8, 1) * 4)
            nodes.append(field(1, node))
            return out

        x = "input"
        for i in range(34):
            cout = 48 if i == 33 else 64
            x = add("Conv", x, weight(cout, 3 if i == 0 else 64, 3, 3), weight(cout), pads=True)
            if i < 33:
                x = add("PRelu", x, weight(64, 1, 1))
    g = (
        b"".join(nodes)
        + field(2, "SRVGG")
        + b"".join(tensors)
        + field(11, info("input", 3))
        + field(12, info(x, 48))
    )
    return field(1, 8) + field(8, field(2, 13)) + field(7, g)


class Engine:
    def __init__(self, path, device=None):
        opt = ort.SessionOptions()
        opt.intra_op_num_threads = 3
        opt.inter_op_num_threads = 1
        opt.add_session_config_entry("session.intra_op.allow_spinning", "0")
        if device is None:
            self.net = ort.InferenceSession(graph(path), opt, providers=["CPUExecutionProvider"])
            return
        if "DmlExecutionProvider" not in ort.get_available_providers():
            raise RuntimeError("DirectML unavailable")
        opt.enable_mem_pattern = False
        opt.execution_mode = ort.ExecutionMode.ORT_SEQUENTIAL
        opt.intra_op_num_threads = 1
        opt.add_session_config_entry("session.disable_cpu_ep_fallback", "1")
        self.net = ort.InferenceSession(
            graph(path), opt, providers=[("DmlExecutionProvider", {"device_id": device})]
        )
        self.net.disable_fallback()
        if self.net.get_providers()[0] != "DmlExecutionProvider":
            raise RuntimeError("DirectML did not initialize")

    def apply(self, im):
        a = np.array(im, dtype=np.float32) / 255
        h, w = a.shape[:2]
        y = self.net.run(None, {"input": a.transpose(2, 0, 1)[None]})[0]
        y = y.reshape(3, 4, 4, h, w).transpose(3, 1, 4, 2, 0)
        # Quantize before interleaving the subpixels to avoid a second 4x float image.
        pixels = y + a[:, None, :, None, :]
        np.clip(pixels, 0, 1, out=pixels)
        pixels *= 255
        np.rint(pixels, out=pixels)
        return Image.fromarray(pixels.astype("uint8").reshape(4 * h, 4 * w, 3))
