"""PC connection store and single-request transport. No auto-discovery, retries or redirects."""
import ctypes
from dataclasses import dataclass, field, replace
import http.client
import json
import os
from pathlib import Path
import re
import secrets
import tempfile
from threading import Event, RLock, Thread
from urllib.parse import urlsplit


def endpoint(base, protocol):
    if protocol not in ("responses", "chat"):
        raise ValueError("请选择支持的协议")
    if not isinstance(base, str) or len(base) > 2048 or re.search(r"[^!-~]|[?#@\\%]", base):
        raise ValueError("请填写不含凭据、查询或片段的服务地址")
    try:
        url = urlsplit(base)
        port = url.port
    except ValueError:
        raise ValueError("无效服务地址") from None
    if not url.hostname or port == 0 or url.netloc.endswith(":"):
        raise ValueError("请检查主机和端口")
    local = url.hostname in ("127.0.0.1", "::1")
    if url.scheme != "https" and not (local and url.scheme == "http"):
        raise ValueError("非本机连接必须使用 HTTPS")
    if not re.fullmatch(r"[a-zA-Z0-9._-]+|\[[0-9a-fA-F:]+\]", url.netloc.rsplit(":", 1)[0]
                        if port else url.netloc):
        raise ValueError("请检查主机名")
    path = url.path.rstrip("/")
    if path and (not re.fullmatch(r"(/[\w.~-]+)+", path) or
                 any(x in (".", "..") for x in path.split("/"))):
        raise ValueError("请检查地址前缀")
    if path.endswith(("/chat/completions", "/responses", "/models", "/v1/v1")):
        raise ValueError("请填写基础地址，去掉重复版本或接口后缀")
    if not path.endswith("/v1"):
        path += "/v1"
    return url._replace(path=path + ("/responses" if protocol == "responses" else "/chat/completions")).geturl()


def _protect(data, decrypt=False):
    """Current Windows user DPAPI. Fail closed if unavailable."""
    from ctypes import wintypes
    if os.name != "nt":
        raise RuntimeError("当前系统未提供安全凭据存储")

    class Blob(ctypes.Structure):
        _fields_ = [("size", wintypes.DWORD), ("data", ctypes.c_void_p)]

    src = ctypes.create_string_buffer(data)
    inp = Blob(len(data), ctypes.addressof(src))
    out = Blob()
    crypt = ctypes.WinDLL("crypt32")
    call = crypt.CryptUnprotectData if decrypt else crypt.CryptProtectData
    call.argtypes = [ctypes.POINTER(Blob)] + [ctypes.c_void_p] * 4 + [wintypes.DWORD, ctypes.POINTER(Blob)]
    call.restype = wintypes.BOOL
    try:
        if not call(ctypes.byref(inp), None, None, None, None, 1, ctypes.byref(out)):
            raise RuntimeError("无法读写本账户的安全凭据")
        return ctypes.string_at(out.data, out.size)
    finally:
        ctypes.memset(src, 0, len(data))
        if out.data:
            ctypes.memset(out.data, 0, out.size)
            free = ctypes.WinDLL("kernel32").LocalFree
            free.argtypes, free.restype = [ctypes.c_void_p], ctypes.c_void_p
            free(out.data)


@dataclass(frozen=True)
class Connection:
    name: str
    base: str
    model: str
    protocol: str
    key: str = field(default="", repr=False)
    anonymous: bool = False
    enabled: bool = True
    actor: str = field(default="", repr=False)

    def __post_init__(self):
        endpoint(self.base, self.protocol)
        if not isinstance(self.actor,str) or not re.fullmatch(r"[A-Za-z0-9._:-]{0,128}",self.actor):
            raise ValueError("请检查扩展请求头的值")
        if (not isinstance(self.name, str) or not self.name.strip() or len(self.name) > 80
                or not self.name.isprintable() or not isinstance(self.model, str)
                or not re.fullmatch(r"[A-Za-z0-9_./:+@-]{1,160}", self.model)):
            raise ValueError("请检查名称和模型 ID")
        if (type(self.anonymous) is not bool or type(self.enabled) is not bool
                or not isinstance(self.key, str) or self.anonymous != (self.key == "")
                or (self.key and not re.fullmatch(r"[!-~]{1,4096}", self.key))):
            raise ValueError("请重新输入密钥或明确选择无鉴权")

    @property
    def url(self):
        return endpoint(self.base, self.protocol)


@dataclass(frozen=True)
class Review:
    connection: str
    url: str
    text: str
    count: int
    limit: int
    ticket: str = field(repr=False)
    cost: str = "费用未知，每次批准最多调用一次"


def save_private(path, doc):
    data = _protect(json.dumps(doc).encode())
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as out:
        tmp = Path(out.name)
        try:
            out.write(data)
            out.flush()
            os.fsync(out.fileno())
        except Exception:
            out.close()
            tmp.unlink(missing_ok=True)
            raise
    try:
        os.replace(tmp, path)
    finally:
        tmp.unlink(missing_ok=True)


class Connections:
    """One local owner. UI callers see summaries and must show Review.text verbatim."""
    def __init__(self, path):
        self._path = Path(path)
        self._lock = RLock()
        self._generation = 0
        self._wake = None
        self._socket = None
        self._items = {}
        self._review = None
        self.active = None
        if self._path.exists():
            raw = json.loads(_protect(self._path.read_bytes(), decrypt=True))
            self._items = {k: Connection(**v) for k, v in raw["items"].items()}
            self.active = raw["active"]

    def _commit(self, items, active):
        self.cancel()
        doc = dict(active=active, items={k: vars(v) for k, v in items.items()})
        save_private(self._path, doc)
        self._items, self.active = items, active

    def borrow(self, identity, config):
        """Use one owner-approved connection for this in-memory session."""
        with self._lock:
            self._items={identity:config}
            self.active=identity

    def current(self):
        with self._lock:
            item=self._items.get(self.active)
            if not item or not item.enabled:
                raise ValueError('请选择可用的连接')
            return item

    def check_models(self, identity):
        """Single explicit GET. Never retry, switch providers, or fall back to generation."""
        from time import monotonic
        with self._lock:
            item = self._items.get(identity) if isinstance(identity, str) else None
            if not item or not item.enabled:
                raise ValueError("请选择可用的连接")
        url = urlsplit(endpoint(item.base, "responses"))
        path = url.path.removesuffix("/responses") + "/models"
        cls = http.client.HTTPSConnection if url.scheme == "https" else http.client.HTTPConnection
        conn = cls(url.hostname, url.port, timeout=8)
        headers = {"Accept":"application/json"}
        if item.key:
            headers["Authorization"] = "Bearer " + item.key
        if item.actor:
            headers["x-openai-actor-authorization"] = item.actor
        start = monotonic()
        status = None
        state = "error"
        try:
            conn.request("GET", path, headers=headers)
            res = conn.getresponse()
            status = res.status
            if status != 200:
                msg = {401:"密钥无效或已过期",403:"没有查询模型的权限",404:"服务未提供模型列表，请检查基础地址",
                       405:"服务不支持查询模型",429:"请求过于频繁或额度不足"}.get(status,
                       "服务返回重定向，未跟随" if 300<=status<400 else "未能读取模型列表")
            else:
                raw = res.read(2097153)
                if len(raw)>2097152:
                    msg = "模型列表过大，未能核对"
                else:
                    obj = json.loads(raw)
                    data = obj.get("data") if isinstance(obj,dict) else None
                    if not isinstance(data,list) or any(not isinstance(r,dict) or not isinstance(r.get("id"),str) for r in data):
                        msg = "模型列表格式不兼容"
                    elif any(r["id"]==item.model for r in data):
                        state, msg = "ok", "已连接，列表中有当前模型"
                    else:
                        state, msg = "missing", "已连接，列表中未找到当前模型"
        except TimeoutError:
            msg = "查询超时，请检查网络"
        except (ValueError,RecursionError):
            msg = "服务没有返回有效的模型列表"
        except (OSError,http.client.HTTPException):
            msg = "无法连接，请检查地址、证书和网络"
        finally:
            conn.close()
        return dict(id=identity, state=state, status=status, message=msg, ms=round(1000*(monotonic()-start)))


    def summaries(self):
        with self._lock:
            return [dict(id=k, name=v.name, model=v.model, protocol=v.protocol, base=v.base,
                         url=v.url, hasActor=bool(v.actor), enabled=v.enabled, anonymous=v.anonymous, active=k == self.active)
                    for k, v in self._items.items()]

    def save(self, config, identity=None, *, confirm_same_key=False):
        """Require complete input each time. Never autofill a previously saved key."""
        with self._lock:
            if identity is not None and identity not in self._items:
                raise ValueError("连接不存在")
            old = self._items.get(identity)
            if (old and old.url != config.url and old.key and old.key == config.key
                    and confirm_same_key is not True):
                raise ValueError("地址已变更，请重新确认密钥")
            identity = identity or secrets.token_hex(16)
            active = None if identity == self.active and not config.enabled else self.active
            self._commit({**self._items, identity: config}, active)
            return identity

    def select(self, identity):
        with self._lock:
            if identity is not None and (identity not in self._items or not self._items[identity].enabled):
                raise ValueError("连接不可用")
            self._commit(self._items, identity)

    def disable(self, identity):
        with self._lock:
            self.save(replace(self._items[identity], enabled=False), identity)

    def remove(self, identity):
        with self._lock:
            items = self._items.copy()
            del items[identity]
            self._commit(items, None if self.active == identity else self.active)

    def cancel(self):
        with self._lock:
            self._generation += 1
            if self._wake:
                self._wake.set()
                self._wake = None
            if self._socket:
                import socket
                try:
                    self._socket.shutdown(socket.SHUT_RDWR)
                except OSError:
                    pass
                self._socket = None
            self._review = None

    def prepare(self, batch):
        """Only a locally reduced, allow-listed Batch can build the external text."""
        from assistant_selection import Batch
        with self._lock:
            self.cancel()
            if type(batch) is not Batch or self.active is None:
                raise ValueError("请选择连接和可用候选")
            item = self._items[self.active]
            if not item.enabled:
                raise ValueError("连接已禁用")
            message = batch.prompt()
            body = dict(model=item.model)
            if item.protocol == "responses":
                body.update(input=message, max_output_tokens=512, store=False)
            else:
                body.update(messages=[dict(role="user", content=message)], max_tokens=512)
            review = Review(self.active, item.url, json.dumps(body, ensure_ascii=False),
                            len(batch.rows), batch.limit, secrets.token_hex(16))
            self._review = review, batch
            return review

    def approve(self, review, *, accept_unknown_cost=False):
        with self._lock:
            pending, self._review = self._review, None
            if not pending or pending[0] != review or accept_unknown_cost is not True:
                raise ValueError("请重新核对目的地、文字和未知费用")
            item = self._items[review.connection]
            batch = pending[1]
            if batch.cancelled.is_set():
                raise ValueError("候选已变化，请重新核对")
            generation = self._generation
            done = self._wake = Event()
        result = []

        def connected(sock):
            with self._lock:
                if generation != self._generation or batch.cancelled.is_set():
                    raise ValueError("已停止")
                self._socket = sock

        # A blocked Windows socket read or DNS lookup may outlive shutdown().
        # Wake the caller immediately and reject late responses by generation.
        def request():
            try:
                result.append(_send(item, review.text, connected))
            except ValueError as exc:
                result.append(exc)
            except Exception:
                result.append(ValueError("连接失败，未重试"))
            finally:
                done.set()

        Thread(target=request, daemon=True).start()
        finished = done.wait(30)
        with self._lock:
            if generation != self._generation or batch.cancelled.is_set():
                raise ValueError("会话已切换，已丢弃旧建议")
            if not finished:
                self.cancel()
                raise ValueError("连接超时，未重试")
            self._wake = self._socket = None
            if isinstance(result[0], ValueError):
                raise result[0]
            return batch.parse(result[0])


def stream_json(res, item, update):
    """Parse complete SSE events. Never expose pending tool calls or execute partial JSON."""
    text, calls, fields = "", {}, []
    size = 0
    finish = False
    model, usage = item.model, {}
    while True:
        line = res.readline(131073)
        size += len(line)
        if size > 2_097_152 or len(line) > 131072:
            raise ValueError("流式回复过大")
        if not line:
            raise ValueError("流式回复中断，未执行未完成的指令")
        line = line.rstrip(b"\r\n")
        if line.startswith(b"data:"):
            fields.append(line[5:].lstrip())
        if line or not fields:
            continue
        raw, fields = b"\n".join(fields), []
        if raw == b"[DONE]":
            if item.protocol == "responses" or not finish:
                raise ValueError("流式回复不完整")
            msg = dict(content=text, tool_calls=[calls[i] for i in sorted(calls)])
            return dict(model=model, usage=usage, choices=[dict(message=msg)])
        try:
            event = json.loads(raw)
            delta = ""
            if "error" in event:
                raise ValueError
            if item.protocol == "responses":
                kind = event["type"]
                if kind == "response.completed":
                    result = event["response"]
                    if result.get("status", "completed") != "completed":
                        raise ValueError
                    return result
                if kind in ("error", "response.failed", "response.incomplete"):
                    raise ValueError
                if kind == "response.output_text.delta":
                    delta = event["delta"]
            else:
                model = event.get("model") or model
                usage = event.get("usage") or usage
                for part in event.get("choices", []):
                    if part.get("index", 0) != 0:
                        continue
                    if part.get("finish_reason") in ("stop", "tool_calls"):
                        finish = True
                    d = part.get("delta") or {}
                    delta += d.get("content") or ""
                    for call in d.get("tool_calls") or []:
                        i = call["index"]
                        if type(i) is not int or not 0 <= i < 4:
                            raise ValueError
                        cur = calls.setdefault(i, dict(id="", type="function", function=dict(name="", arguments="")))
                        cur["id"] += call.get("id") or ""
                        for k in ("name", "arguments"):
                            cur["function"][k] += call.get("function", {}).get(k) or ""
                            if len(cur["function"][k]) > 2048:
                                raise ValueError
            if delta:
                text += delta
                if len(text) > 4000:
                    raise ValueError
                # Withhold a suffix that might be a credential split over events.
                end = len(text)
                for secret in (item.key, item.actor):
                    if not secret:
                        continue
                    if secret in text:
                        raise ValueError
                    for n in range(min(len(text), len(secret)-1), 0, -1):
                        if text.endswith(secret[:n]):
                            end = min(end, len(text)-n)
                            break
                update(text[:end])
        except (KeyError, TypeError, ValueError, AttributeError, RecursionError):
            raise ValueError("流式回复异常，已停止处理") from None


def request_json(item, text, connected=None, timeout=30, *, update=None):
    url = urlsplit(item.url)
    cls = http.client.HTTPSConnection if url.scheme == "https" else http.client.HTTPConnection
    conn = cls(url.hostname, url.port, timeout=timeout)
    headers = {"Content-Type": "application/json; charset=utf-8"}
    if item.actor:
        headers["x-openai-actor-authorization"]=item.actor
    if item.key:
        headers["Authorization"] = "Bearer " + item.key
    try:
        if connected:
            conn.connect()
            connected(conn.sock)
        conn.request("POST", url.path, text.encode(), headers)
        res = conn.getresponse()
        if res.status != 200:
            status = res.status
            hint = {400:"请求格式不兼容",401:"凭据无效或已过期",403:"服务拒绝访问",
                    404:"接口或模型不存在",405:"接口不支持此方法",413:"请求过大",
                    422:"参数不兼容",429:"请求过多或额度不足"}.get(status,
                    "服务暂时不可用" if status >= 500 else "服务未接受请求")
            # Remote diagnostics can echo credentials, prompts and paths. Never display them.
            if status in (400, 404, 422):
                try:
                    error = json.loads(res.read(4096)).get('error')
                    message = error.get('message','') if isinstance(error,dict) else error
                    for field in ('max_output_tokens','instructions','stream','temperature','store','tools','input','model'):
                        if isinstance(message,str) and re.search(r'\b'+field+r'\b',message,re.I):
                            hint += "，请核对 " + field
                            break
                except (ValueError, AttributeError, OSError, http.client.HTTPException, RecursionError):
                    pass
            raise ValueError(f"HTTP {status}，{hint}，未自动重试")
        if update and res.headers.get_content_type() == "text/event-stream":
            return stream_json(res,item,update)
        raw = res.read(131073)
        if len(raw) > 131072:
            raise ValueError("返回内容过大")
        try:
            value = json.loads(raw)
            if not isinstance(value,dict):
                raise ValueError
            return value
        except (TypeError,ValueError,RecursionError):
            raise ValueError("返回格式不兼容") from None
    except (OSError, http.client.HTTPException):
        raise ValueError("连接失败，未重试，请保留草稿") from None
    finally:
        conn.close()


def _send(item, text, connected=None):
    value=request_json(item,text,connected)
    try:
        if item.protocol == "responses":
            parts = [c["text"] for m in value["output"] if m["type"] == "message"
                     for c in m["content"] if c["type"] == "output_text"]
            if len(parts) != 1:
                raise ValueError
            answer = parts[0]
        else:
            answer = value["choices"][0]["message"]["content"]
        if not isinstance(answer, str) or (item.key and item.key in answer):
            raise ValueError
        return answer
    except (KeyError, IndexError, ValueError, TypeError, RecursionError):
        raise ValueError("返回格式不兼容") from None
