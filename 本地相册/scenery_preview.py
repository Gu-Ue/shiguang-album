"""Local PC-only comparisons. Requests contain catalog identities, never paths."""
from concurrent.futures import CancelledError
import json
import math
import re
import select
import socket

import scenery_worker as worker
import scenery_saved


class Disconnected:
    def __init__(self, connection):
        self.connection = connection

    def is_set(self):
        try:
            return bool(select.select([self.connection], [], [], 0)[0]) and not self.connection.recv(
                1, socket.MSG_PEEK
            )
        except OSError:
            return True


def compare(app, body, cancel, progress=None):
    if not isinstance(body, dict) or body.keys() - {"id", "version", "strength", "center", "retain"}:
        raise ValueError("无效的预览请求")
    key, stamp = body.get("id"), body.get("version")
    center = body.get("center", [.5, .5])
    if center is not None and (
        not isinstance(center, list) or len(center) != 2
        or any(type(x) not in (int, float) or not 0 <= x <= 1 or not math.isfinite(x) for x in center)
    ):
        raise ValueError("请选择照片内的区域")
    if not isinstance(key, str) or not re.fullmatch("[a-f0-9]{24}", key):
        raise ValueError("请选择单张照片")
    if not isinstance(stamp, str) or not re.fullmatch("[a-f0-9]{32}", stamp):
        raise ValueError("请刷新相册后重试")
    with app.LOCK:
        if not app.READY or app.SCANNING:
            raise ValueError("正在扫描，请稍候")
        item, path = app.checked_item(key, stamp)
        if item["video"] or path.suffix.lower() not in {".jpg", ".jpeg", ".png", ".webp"}:
            raise ValueError("仅支持 JPEG、PNG 和 WebP 照片")
    retain = body.get("retain", False)
    if type(retain) is not bool or retain and center is not None:
        raise ValueError("请先预览整图")
    with scenery_saved.staging(app, key, stamp, retain) as (folder, finish):
        execution = {}
        raw, mode, message = worker.preview(
            path, key, stamp, app.DATA, app.DATA / "models", cancel,
            strength=body.get("strength", worker.DEFAULT_STRENGTH), pair=True, execution=execution, progress=progress,
            center=center, timeout=worker.FULL_TIMEOUT if center is None else 360, stage=folder,
        )
        with app.LOCK:
            if app.checked_item(key, stamp)[1] != path:
                raise ValueError("原图已变动，请刷新后重试")
            if cancel.is_set():
                raise CancelledError()
            ticket = finish(mode)
        meta = dict(method=mode, message=message, ticket=ticket, **execution)
        return json.dumps(meta, ensure_ascii=False).encode() + b"\n" + raw


def serve(app, handler, body):
    # Only opt-in clients receive JSON progress lines before the original
    # metadata line and PNG. The request connection also owns cancellation.
    streaming = isinstance(body, dict) and body.get("progress") is True

    def headers(length=None):
        handler.send_response(200)
        handler.send_header("Content-Type", "application/octet-stream")
        if length is not None:
            handler.send_header("Content-Length", str(length))
        else:
            handler.send_header("Connection", "close")
            handler.close_connection = True
        handler.send_header("Cache-Control", "no-store")
        handler.end_headers()

    def send(record):
        handler.wfile.write(json.dumps(record).encode() + b"\n")
        handler.wfile.flush()

    def progress(event):
        try:
            send({"progress": event})
        except OSError as exc:
            raise CancelledError() from exc

    try:
        if streaming:
            headers()
            body = dict(body)
            del body["progress"]
        packet = compare(app, body, Disconnected(handler.connection), progress if streaming else None)
        if not streaming:
            headers(len(packet))
        handler.wfile.write(packet)
        return
    except (CancelledError, ConnectionError):
        return
    except (ValueError, TimeoutError, RuntimeError) as exc:
        message = str(exc)
    except OSError:
        message = "请检查原图及临时空间"
    if streaming:
        send({"error": message})
    else:
        handler.send_json(dict(error=message), 400)
