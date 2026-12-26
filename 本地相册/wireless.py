"""Paired, foreground, LAN-only append. No client-controlled directory names."""
import hashlib
import json
import os
import re
import shutil
import threading
import time
import ipaddress
from pathlib import Path
import file_versions as fv
import catalog
import standby

LOCK=threading.Lock()
MAX=2**20


def permitted(state,local,remote):
    def lan(text):
        ip=ipaddress.IPv4Address(text)
        return any(ip in ipaddress.IPv4Network(block) for block in ('10.0.0.0/8','192.168.0.0/16','172.16.0.0/12'))
    return (getattr(state,'upload_until',0)>time.monotonic() and not getattr(state,'sync_job',None)
            and lan(local) and lan(remote))


def book_access(state,local,remote):
    from types import SimpleNamespace
    return bool(getattr(state,'books_allowed',False) and not getattr(state,'sync_job',None)
                and permitted(SimpleNamespace(upload_until=float('inf')),local,remote))


def headers_ok(handler,state):
    token=handler.headers.get('Authorization','')
    return (not handler.headers.get('Origin') and not handler.headers.get('Transfer-Encoding')
            and token.startswith('Bearer ') and hashlib.sha256(token[7:].encode()).hexdigest() in state.tokens)


def marks(app,body):
    data={}
    known={catalog.tag(x):k for k,x in app.INDEX.items()}
    for t,flags in body.items():
        if t in known and type(flags) is int and 0<flags<=7:data[known[t]]=flags
    p=app.DATA/'手机标记.json'
    old=json.loads(p.read_text('utf8')) if p.exists() else {}
    if old and not data and not body:return dict(saved=0,restore=True)
    if not body.keys()<=known.keys():raise ValueError('手机目录有变化，请先同步')
    # Keep records for currently trashed or disconnected items.
    preserved={k:v for k,v in old.items() if k not in app.INDEX}
    app.save_json(p,{**preserved,**data})
    return dict(saved=len(data))


def confirm(app,key,limit):
    if not re.fullmatch('[0-9a-f]{64}',key) or type(limit)!=int or not 0<limit<=64*1024**3:
        raise ValueError('清单格式异常')
    return key


def offset(app,h,size,folder,existing):
    for row in existing.get(h,()):
        try:
            if row['size']==size and app.checked_item(row['id'],row['version']):return size
        except (OSError,ValueError):pass
    if any((app.DATA/'已删除指纹').glob(h+'.*.skip')):return -1
    tmp=folder/(h+'.part')
    if tmp.resolve()!=tmp:raise ValueError('临时路径异常')
    if tmp.exists() and (not tmp.is_file() or tmp.stat().st_nlink!=1):raise ValueError('临时文件异常')
    return tmp.stat().st_size if tmp.exists() and tmp.stat().st_size<size else 0


def receive(app,state,action,body,raw=b'',*,device='',guard=None):
    if not app.READY or app.SCANNING:raise ValueError('请等电脑完成扫描')
    folder=app.DATA/'无线暂存'
    if device:folder=folder/standby.identifier(device)
    if folder.resolve()!=folder:raise ValueError('临时目录异常')
    folder.mkdir(exist_ok=True,parents=True)
    if action=='finish':
        app.scan()
        state.unsynced_files=False
        state.refresh()
        return dict(ok=True,count=len(app.INDEX))
    if action=='marks':return marks(app,body)
    if action=='plan':
        if not isinstance(body,list) or len(body)>1000:raise ValueError('清单过大')
        # A session may have completed several files before losing the link.
        # Publish them before returning offsets for another batch or retry.
        if getattr(state,'unsynced_files',False):
            app.scan()
            state.unsynced_files=False
        existing={}
        for r in app.INDEX.values():existing.setdefault(r.get('sha256'),[]).append(r)
        return {confirm(app,h,n):offset(app,h,n,folder,existing) for h,n in body}
    if action!='chunk':raise ValueError('未知操作')
    size=body['size']
    h=confirm(app,body['hash'],size)
    suffix=body['ext'].lower()
    if suffix not in app.EXTS or not re.fullmatch('[.][a-z0-9]{2,5}',suffix):raise ValueError('不支持的格式')
    pos=body['offset']
    tmp=folder/(h+'.part')
    if (type(pos)!=int or pos<0 or pos!=offset(app,h,size,folder,{}) or
            not 0<len(raw)<=MAX or pos+len(raw)>size):raise ValueError('请重新获取断点')
    if shutil.disk_usage(folder).free<size-pos+256*1024**2:raise IOError('电脑空间不足')
    if pos==0 and tmp.exists():tmp.unlink()
    if guard and not guard():raise ValueError('本次接收已结束')
    with tmp.open('ab' if pos else 'xb') as f:
        f.write(raw)
        if pos+len(raw)==size:
            f.flush()
            os.fsync(f.fileno())
    end=pos+len(raw)
    if end<size:return dict(offset=end)
    with tmp.open('rb') as f:actual=hashlib.file_digest(f,'sha256').hexdigest()
    if actual!=h:
        tmp.unlink()
        raise ValueError('回读校验失败，已丢弃暂存片段')
    dest=app.ROOT/'手机'/'无线导入'
    if dest.resolve()!=dest:raise ValueError('目标目录异常')
    dest.mkdir(parents=True,exist_ok=True)
    name='WIFI_'+h[:24]+suffix
    original=body.get('name','')
    if (original and len(original)<145 and original==Path(original).name and not Path(original).is_reserved()
        and not original.startswith('.') and Path(original).suffix.lower()==suffix
        and not re.search(r'[<>:"/\\|?*\x00-\x1f]',original)):
        name=original
        current=dest/name
        if current.exists():
            if current.resolve()!=current or not current.is_file():raise ValueError('原件路径异常')
            with current.open('rb') as f:same=hashlib.file_digest(f,'sha256').hexdigest()==h
            if not same:name=Path(name).stem+'_'+h[:12]+suffix
    target=dest/name
    if target.resolve()!=target:raise ValueError('原件路径异常')
    # A long verification can outlive the lease. Retain the previous checkpoint.
    if guard and not guard():
        with tmp.open('r+b') as f:f.truncate(pos)
        raise ValueError('本次接收已结束')
    if target.exists():
        with target.open('rb') as f:
            if hashlib.file_digest(f,'sha256').hexdigest()!=h:raise ValueError('同名内容有冲突')
        tmp.unlink()
    else:
        modified=body.get('mtime',0)
        if type(modified)==int and 315532800<modified<time.time()+86400:
            os.utime(tmp,(modified,modified))
        if any((app.DATA/'已删除指纹').glob(h+'.*.skip')):raise ValueError('已被删除，请重新核对')
        tmp.rename(target)
    state.unsynced_files=True
    return dict(offset=end,verified=h)


def post(handler,app):
    state=handler.server.state
    if not headers_ok(handler,state):return handler.reply(status=401)
    path=handler.path
    sync=getattr(state,'sync_job','')
    local=getattr(handler.server,'local_ip','') or handler.server.server_address[0]
    parts=path.split('/')
    usb=bool(sync and local=='127.0.0.1' and path in ('/sync/'+sync+'/marks','/sync/'+sync+'/books') and not hasattr(state,'review'))
    peer=handler.client_address[0]
    key=hashlib.sha256(handler.headers['Authorization'][7:].encode()).hexdigest()
    lease=handler.headers.get('X-Album-Lease')
    def allowed():
        if key not in state.tokens:return False
        if lease is not None:
            return (not sync and path.startswith(('/upload/chunk/','/upload/plan','/upload/finish'))
                    and standby.lan(local) and standby.lan(peer)
                    and state.sessions.permits(key,lease))
        if usb:return True
        if path=='/books':return book_access(state,local,peer)
        return permitted(state,local,peer)
    if not allowed():return handler.reply(status=403)
    try:
        length=int(handler.headers['Content-Length'])
        if not 0<length<=MAX:raise ValueError()
        with state.sessions.task(key):
            raw=handler.rfile.read(length)
            if len(raw)!=length:raise ValueError()
            return apply_upload(handler,app,state,path,usb,parts,key,lease,allowed,raw)
    except (ValueError,KeyError,TypeError,OSError):
        return handler.reply(dict(error='本次传输未通过，请重新核对清单'),status=409)


def apply_upload(handler,app,state,path,usb,parts,key,lease,allowed,raw):
    with LOCK:
        if not allowed():return handler.reply(status=403)
        if usb:state.last_request=time.monotonic()
        if path=='/books' or usb and path.endswith('/books'):
            import books
            result=books.add(app,json.loads(raw),'数据线' if usb else '局域网')
            state.refresh()
            state.book_time=time.strftime('%H:%M')
            return handler.reply(result)
        if usb:return handler.reply(marks(app,json.loads(raw)))
        state.last_seen=time.monotonic()
        if len(parts) in (8,9) and parts[2]=='chunk':
            body=dict(hash=parts[3],size=int(parts[4]),offset=int(parts[5]),ext=parts[6],mtime=int(parts[7]))
            if len(parts)==9:
                from urllib.parse import unquote_plus
                body['name']=unquote_plus(parts[8])
        elif len(parts)==3 and parts[2] in ('plan','marks','finish'):body=json.loads(raw)
        else:raise ValueError()
        op=parts[2]
        result=receive(app,state,op,body,raw,device=key if lease is not None else '',guard=allowed)
        if op=='finish' and lease is not None:state.sessions.cancel(key)
        if op=='plan':
            need=sum(0<=result[h]<n for h,n in body)
            state.progress=f'已比对本批 {len(body)} 项，需传 {need} 项'
        elif op=='chunk':
            pos=result['offset']
            if result.get('verified'):
                state.received=getattr(state,'received',0)+1
                state.progress=f'已校验 {state.received} 项，等待下一项'
            else:
                state.progress=f"正在接收 · 当前文件 {pos*100//body['size']}% · 已校验 {getattr(state,'received',0)} 项"
        elif op=='finish':
            state.progress='导入完成 · 本次接收已校验 '+str(getattr(state,'received',0))+' 项'
        return handler.reply(result)
