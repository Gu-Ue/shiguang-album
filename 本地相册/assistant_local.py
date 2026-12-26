"""Optional machine-local, loopback-only llama.cpp runtime. No auto-download."""
import atexit
import http.client
import json
import os
from pathlib import Path
import secrets
import socket
import subprocess
from threading import Event, Lock, Thread, Timer
from time import monotonic
import assistant_connections as api

ROOT=Path(__file__).resolve().parent/'助手引擎'
LOCK=Lock()
_process=_item=_timer=None


def available():
    return (ROOT/'llama-server.exe').is_file() and (ROOT/'model.gguf').is_file()


def connection():
    if not available():
        raise ValueError('尚未安装本机对话模型。可在连接设置选择模型，或使用本机选片。')
    return api.Connection("本机助手","http://127.0.0.1","album-local","chat",anonymous=True)


def close():
    global _process, _item
    if _process and _process.poll() is None:
        _process.terminate()
        try:_process.wait(3)
        except subprocess.TimeoutExpired:_process.kill()
    _process=_item=None


def idle(owner):
    with LOCK:
        if _process is owner:
            close()


def start(stop):
    global _process, _item
    if _process and _process.poll() is None:
        return _item
    item=connection()
    with socket.socket() as s:
        s.bind(('127.0.0.1',0))
        port=s.getsockname()[1]
    key=secrets.token_hex(32)
    _item=api.Connection(item.name,f'http://127.0.0.1:{port}',item.model,'chat',key)
    args=[str(ROOT/'llama-server.exe'),'-m',str(ROOT/'model.gguf'),'--host','127.0.0.1',
          '--port',str(port),'--alias',item.model,'-c','8192','-np','1','-t','5',
          '--jinja','--reasoning','off','--no-webui','--no-warmup']
    if (ROOT/'vision.gguf').is_file():
        args.extend(['--mmproj',str(ROOT/'vision.gguf')])
    env={k:v for k,v in os.environ.items() if not k.startswith(('LLAMA_', 'HF_', 'GGML_'))}
    env['LLAMA_API_KEY']=key
    _process=subprocess.Popen(args,env=env,cwd=ROOT,stdin=subprocess.DEVNULL,stdout=subprocess.DEVNULL,
                              stderr=subprocess.DEVNULL,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
    deadline=monotonic()+45
    while _process.poll() is None and monotonic()<deadline and not stop.wait(.18):
        c=http.client.HTTPConnection('127.0.0.1',port,timeout=.8)
        try:
            c.request("GET","/health")
            if c.getresponse().status==200 and _process.poll() is None:
                return _item
        except (OSError,http.client.HTTPException):
            pass
        finally:
            c.close()
    close()
    raise ValueError('已停止或本机模型未能启动')


def complete(payload,stop):
    global _timer
    with LOCK:
        if stop.is_set():
            raise ValueError('已停止')
        if _timer:_timer.cancel()
        item=start(stop)
        done=Event()
        answer=[]
        def worker():
            try:answer.append(api.request_json(item,payload,timeout=75))
            except Exception:answer.append(None)
            finally:done.set()
        Thread(target=worker,daemon=True).start()
        while not done.wait(.08):
            if stop.is_set():
                close()
                raise ValueError('已停止')
        _timer=Timer(90,idle,args=(_process,))
        _timer.daemon=True
        _timer.start()
        if not answer[0]:
            raise ValueError('本机模型未完成请求，请缩短问题或减少图片')
        return answer[0]


atexit.register(close)
