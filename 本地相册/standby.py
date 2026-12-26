"""LAN wake policy. Pairing keys never leave the existing per-user store."""
import hashlib
import hmac
import ipaddress
import json
import os
from pathlib import Path
import re
import secrets
import subprocess
import sys
import threading
import time
from contextlib import contextmanager

PORT = 18770
GRACE, IDLE, DISCONNECT, RECEIVE = 60, 300, 10, 1800
NETWORKS = tuple(map(ipaddress.IPv4Network, ("10.0.0.0/8", "192.168.0.0/16", "172.16.0.0/12")))


def overlay(addr):
    try:
        return ipaddress.IPv4Address(addr) in ipaddress.IPv4Network("100.64.0.0/10")
    except (ValueError,TypeError):
        return False


def lan(addr):
    try:
        ip = ipaddress.IPv4Address(addr)
        return any(ip in network for network in NETWORKS)
    except (TypeError, ValueError):
        return False


def identifier(key):
    # Only this non-secret label is sent to the desktop control panel.
    return hashlib.sha256(("device:" + key).encode("ascii")).hexdigest()[:12]


def read(path, fallback=None):
    try:
        return json.loads(path.read_text(encoding="utf8"))
    except (OSError, ValueError):
        return fallback


def save(path, value):
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(value), encoding="utf8")
    os.replace(tmp, path)


class Sessions:
    """Per bridge, keyed by the authenticated pairing. Pings do not extend a session."""
    def __init__(self, clock=time.monotonic):
        self.clock = clock
        self.start = clock()
        self.lock = threading.RLock()
        self.last = {}
        self.leases = {}
        self.playback = {}
        self.jobs = 0
        self.inflight = {}
        self.checked = {}
        self.closed = None
        self.stopped = False

    def _expire(self, now):
        for key, at in list(self.last.items()):
            if now - at >= IDLE and key not in self.inflight:
                self.drop(key)
        for key, (_, end) in list(self.leases.items()):
            if now >= end:
                self.leases.pop(key)

    def drop(self, key):
        with self.lock:
            self.leases.pop(key, None)
            self.playback.pop(key, None)
            self.last.pop(key, None)

    def disconnect(self, key):
        with self.lock:
            self.drop(key)
            if not self.last:
                self.closed = self.clock()

    def stop(self):
        with self.lock:
            self.stopped = True
            self.leases.clear()
            self.last.clear()
            self.playback.clear()

    def touch(self, key):
        with self.lock:
            if not self.stopped:
                self.last[key] = self.clock()
                self.closed = None

    @contextmanager
    def task(self, key):
        with self.lock:
            self.jobs += 1
            self.inflight[key] = self.inflight.get(key, 0) + 1
            self.touch(key)
        try:
            yield
        finally:
            with self.lock:
                self.jobs -= 1
                self.inflight[key] -= 1
                if not self.inflight[key]:
                    del self.inflight[key]
                if key in self.last:
                    self.touch(key)

    def media(self, key, tag, seconds):
        with self.lock:
            if seconds > 0 and self.playback.get(key, (None,))[0] != tag:
                self.playback[key] = (tag, -1, seconds * 1000 + 1000)

    def playing(self, key, tag, position):
        with self.lock:
            self._expire(self.clock())
            current = self.playback.get(key)
            if current and key in self.last and current[0] == tag and current[1] < position <= current[2]:
                self.playback[key] = (tag, position, current[2])
                self.touch(key)
                return True
            return False

    def begin(self, key):
        with self.lock:
            now = self.clock()
            self._expire(now)
            if self.stopped or key in self.leases:
                return None
            lease = secrets.token_hex(16)
            self.leases[key] = (lease, now + RECEIVE)
            self.checked[key] = 0
            self.touch(key)
            return lease

    def permits(self, key, lease):
        with self.lock:
            active = self.leases.get(key)
            return bool(active and self.clock() < active[1] and
                        re.fullmatch("[a-f0-9]{32}", lease) and hmac.compare_digest(active[0], lease))

    def progress(self, key, lease, count):
        # Only advancing local verification counts. The fixed receipt deadline never changes.
        with self.lock:
            self._expire(self.clock())
            if (type(count) is not int or not 0 < count < 2**63 or not self.permits(key, lease)
                    or count <= self.checked.get(key, 0)):
                return False
            self.checked[key] = count
            self.touch(key)
            return True

    def cancel(self, key=None):
        with self.lock:
            if key is None:
                self.leases.clear()
            else:
                self.leases.pop(key, None)

    def remaining(self, key):
        with self.lock:
            return max(0, int(self.leases.get(key, ("", 0))[1] - self.clock() + 0.99))

    def keep(self):
        with self.lock:
            now = self.clock()
            if self.jobs:
                return True
            self._expire(now)
            if self.last:
                return True
            if self.closed is not None:
                return now - self.closed < DISCONNECT
            return now - self.start < GRACE


def folder():
    return Path(os.environ["LOCALAPPDATA"]) / "ShiguangAlbum"


def settings():
    return read(folder() / "standby.json") or {}


def device_keys():
    keys = read(folder() / "devices.json", [])
    return [k for k in keys if isinstance(k, str) and re.fullmatch("[0-9a-f]{64}", k)]


def grants():
    return set(read(folder() / "standby-backup.json", [])) & {identifier(k) for k in device_keys()}


def registration(enable):
    """Only called following a local, explicit change to the login preference."""
    import winreg
    exe = listener()
    name = "ShiguangStandby-" + hashlib.sha256(str(exe).encode()).hexdigest()[:12]
    with winreg.CreateKey(winreg.HKEY_CURRENT_USER,
                          r"Software\Microsoft\Windows\CurrentVersion\Run") as key:
        if enable:
            winreg.SetValueEx(key, name, 0, winreg.REG_SZ, f'"{exe}"')
        else:
            try:
                winreg.DeleteValue(key, name)
            except FileNotFoundError:
                pass


def listener():
    return Path(__file__).resolve().parent / "原生端" / "standby.exe"


def status(cfg):
    if not cfg or cfg.get("paused"):
        return "paused" if cfg else "off"
    rec = read(folder() / "standby-status.json") or {}
    if rec.get("generation") == cfg.get("generation"):
        import psutil
        try:
            if Path(psutil.Process(rec["pid"]).exe()) == listener():
                return "waiting" if rec.get("waiting") else "ready"
        except (psutil.Error, KeyError, ValueError):
            pass
    return "stopped"


def panel(sessions=None):
    cfg = settings()
    allowed = grants()
    return dict(mode=status(cfg), host=cfg.get("host", ""), remote=cfg.get("remote", ""), login=bool(cfg and read(folder() / "standby-login.json", False)),
                devices=[dict(id=identifier(k), allowed=identifier(k) in allowed,
                              remaining=sessions.remaining(k) if sessions else 0) for k in device_keys()])


def change(action, host, label, choices, sessions):
    cfg = settings()
    state = folder()
    path = state / "standby.json"
    if action in ("grant", "revoke"):
        known = {identifier(k): k for k in device_keys()}
        if label not in known:
            raise ValueError("设备配对已改变，请刷新")
        allowed = grants()
        if action == "grant":
            if status(cfg) != "ready":
                raise ValueError("请先开启局域网待命")
            allowed.add(label)
        else:
            allowed.discard(label)
        save(state / "standby-backup.json", sorted(allowed))
        if action == "revoke" and sessions:
            sessions.cancel(known[label])
        return
    if action in ("login", "nologin"):
        if not cfg:
            raise ValueError("请先启用待命")
        # The listener watches the full configuration. Login is stored separately.
        registration(action == "login")
        save(state / "standby-login.json", action == "login")
        return
    if action in ("pause-wake", "disable"):
        if not cfg:
            return
        if action == "disable":
            if read(state / "standby-login.json", False):
                registration(False)
            (state / "standby-login.json").unlink(missing_ok=True)
            path.unlink(missing_ok=True)
            (state / "standby-backup.json").unlink(missing_ok=True)
        else:
            save(path, dict(cfg, paused=True, generation=secrets.token_hex(16)))
        if sessions:
            sessions.cancel()
        return
    if action != "enable":
        raise ValueError("无效的待命操作")
    if status(cfg) in ("ready", "waiting"):
        raise ValueError("请先暂停待命")
    remote=next((ip for ip in choices if overlay(ip)), "")
    if host not in choices or not (lan(host) or host==remote):
        raise ValueError("请选择局域网地址")
    if not device_keys() or not all((state / f).is_file() for f in ("server.pem", "server.key")):
        raise ValueError("请先完成一次无线配对")
    exe = listener()
    python = Path(sys.executable).with_name("pythonw.exe")
    if not exe.is_file() or not python.is_file():
        raise ValueError("待命程序或相册运行环境不完整")
    cfg = dict(host=host if lan(host) else "", remote=remote, python=str(python), generation=secrets.token_hex(16), paused=False)
    save(path, cfg)
    try:
        # A preceding pause may still be closing its socket.
        for attempt in range(2):
            proc = subprocess.Popen([exe], cwd=exe.parent, creationflags=subprocess.CREATE_NO_WINDOW)
            for _ in range(30):
                if status(cfg) == "ready":
                    return
                if proc.poll() is not None:
                    break
                time.sleep(.05)
            if proc.poll() is None:
                break
            if not attempt:
                time.sleep(1.1)
    except OSError:
        pass
    save(path, dict(cfg, paused=True))
    raise ValueError("待命未启动，请检查局域网地址和 UDP 18770 端口")


def pending():
    """Consume once, including when an already running desktop owns the backend."""
    state = folder()
    mailbox = state / "standby-request.json"
    if not mailbox.exists():
        return None
    claimed = state / ("standby-claim-%s.json" % os.getpid())
    try:
        os.replace(mailbox, claimed)
        req = read(claimed, {})
        cfg = settings()
        if not cfg or cfg.get("paused") or cfg["generation"] != req["generation"]:
            return None
        if abs(time.time() - req["at"]) > GRACE:
            return None
        msg, mac = req["packet"].rsplit("|", 1)
        label, peer, host, at, nonce = msg.split("|")
        valid_route = (lan(peer) and lan(host) and host == cfg["host"] or
                       overlay(peer) and overlay(host) and host == cfg.get("remote"))
        if (label != "SGW1" or not valid_route or
                abs(int(at) - req["at"]) > 30 or not re.fullmatch("[a-f0-9]{32}", nonce)):
            return None
        for key in device_keys():
            signature = hmac.digest(bytes.fromhex(key), msg.encode("ascii"), "sha256").hex()
            if hmac.compare_digest(signature, mac):
                return host, peer, key
    except (OSError, ValueError, KeyError, TypeError, AttributeError):
        pass
    finally:
        claimed.unlink(missing_ok=True)
    return None
