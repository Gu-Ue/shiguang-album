"""Explicit review only. Never accept device paths from the UI."""
import json, secrets, time, threading, re, hashlib
from pathlib import Path
import trash_cleanup as tr
import 相册备份 as disk

gate=threading.Lock()
preview={}
phone_active=False
expires=0
phone_status='请连接已配对手机，解锁后在手机端勾选。'

def records(root):
    tr.backfill(root)
    found={}
    for p in tr.marker_dir(root).glob('*.skip'):
        if not re.fullmatch(r'[a-f0-9]{64}\.[a-f0-9]{32}\.skip',p.name) or not tr.ordinary(p):continue
        h,rid,_=p.name.split('.')
        if not p.stat().st_size:continue
        row=json.loads(p.read_text('utf8'))
        found.setdefault(h,[]).append(dict(row,rid=rid))
    return found

def disk_file(dest,rel):
    p=dest/rel
    if not p.is_relative_to(dest) or p.resolve()!=p or ':' in rel or not tr.ordinary(p):raise ValueError('备份路径异常')
    return p

def inspect(root,rows):
    global preview,expires
    preview={}
    dest=disk.locate()
    out=dict(count=sum(map(len,rows.values())),items=[],phone=phone_status)
    if not dest:return dict(out,message='未连接已登记的 U 盘')
    history=disk.STATE/'传输记录.jsonl'
    saved=dict(json.loads(line) for line in history.read_text('utf8').splitlines() if line.strip())
    skipped=0
    for rel,h in saved.items():
        if h not in rows:continue
        try:
            p=disk_file(dest,rel)
            if disk.digest(p)!=h:skipped+=1;continue
        except (ValueError,OSError):
            skipped+=1;continue
        key=secrets.token_hex(16)
        thumb=''
        for row in rows[h]:
            meta=root/row['rid']/'记录.json'
            if meta.is_file():
                info=json.loads(meta.read_text('utf8'))
                name=info['id']+'-'+str(int(info['mtime']))+'.jpg'
                if re.fullmatch('[a-f0-9]{24}-[0-9]+.jpg',name) and (root.parent/'缩略图'/name).is_file():thumb=name;break
        preview[key]=(dest,rel,h,thumb)
        out['items'].append(dict(key=key,path=rel,thumb=bool(thumb)))
    disk.device(dest)
    expires=time.monotonic()+300
    return dict(out,message=f"U 盘已核实 {len(preview)} 项 · 缺失或内容不符 {skipped} 项")

def image(root,key):
    if key not in preview or not preview[key][3] or time.monotonic()>expires:raise ValueError('预览已失效')
    return root.parent/'缩略图'/preview[key][3]

def remove(root,body):
    keys=body.get('keys')
    if body.get('confirm')!='USB_PERMANENT' or not isinstance(keys,list) or not keys or len(set(keys))!=len(keys) or any(k not in preview for k in keys) or time.monotonic()>expires:raise ValueError('确认已失效，请重新核对')
    count=0
    try:
        for key in keys:
            dest,rel,h,_=preview[key]
            disk.device(dest)
            with tr.exclusive(root):
                if not tr.blocked(root,h):continue
                p=disk_file(dest,rel)
                before=p.stat()
                if disk.digest(p)!=h:continue
                disk.device(dest)
                after=disk_file(dest,rel).stat()
                if (before.st_ino,before.st_size,before.st_mtime_ns)!=(after.st_ino,after.st_size,after.st_mtime_ns):continue
                p.unlink()
                count+=1
    except (ValueError,OSError,RuntimeError):
        pass
    finally:preview.clear()
    return dict(message=f'U 盘已永久删除 {count} 项，未执行 {len(keys)-count} 项。请重新核对。',items=[],phone=phone_status)

def phone(root,rows):
    global phone_status,phone_active
    if phone_active:raise ValueError('请先在手机上完成或取消当前核对')
    import 一键同步 as sync
    if not rows:raise ValueError('暂无可核对记录')
    adb=sync.adb
    version=re.search(r'versionCode=(\d+)',adb('shell','dumpsys package org.shiguang.album | grep versionCode'))
    if not version or int(version[1])<17:raise ValueError('请连接 USB 并安装手机端 1.9.0')
    state=sync.bridge.State()
    if not state.tokens:raise ValueError('请先配对手机')
    state.catalog=([],{})
    state.sync_job=secrets.token_hex(16)
    state.review=rows
    state.receipt=None
    state.valid=lambda:all(all((tr.marker_dir(root)/(h+'.'+v['rid']+'.skip')).exists() for v in group) for h,group in rows.items())
    server=sync.bridge.Server(('127.0.0.1',0),state)
    port='tcp:'+str(server.server_port)
    try:
        adb('reverse','--no-rebind','tcp:18769',port)
        result=adb('shell','am start -W --activity-single-top -n org.shiguang.album/.Main -a org.shiguang.album.REVIEW --es job '+state.sync_job)
        if 'Error' in result:raise RuntimeError('请安装新版手机相册')
    except Exception:
        server.server_close()
        if 'tcp:18769 '+port in adb('reverse','--list'):adb('reverse','--remove','tcp:18769')
        raise
    phone_status='已发起核对，请在手机上查看并勾选。5 分钟内有效。'
    phone_active=True
    def serve():
        global phone_status,phone_active
        try:
            server.timeout=.5
            until=time.monotonic()+300
            while not state.receipt and time.monotonic()<until:server.handle_request()
            phone_status=state.receipt or '手机核对已超时，请重试'
        finally:
            server.server_close()
            try:
                if 'tcp:18769 '+port in adb('reverse','--list'):adb('reverse','--remove','tcp:18769')
            finally:phone_active=False
    threading.Thread(target=serve,daemon=True).start()
    return dict(phone=phone_status,message='手机与 U 盘分别确认。',items=[])

def handle(root,body):
    with gate:
        op=body.get('action')
        if op=='remove':return remove(root,body)
        if op=='scan':return inspect(root,records(root))
        if op=='phone':return phone(root,records(root))
        raise ValueError('无效请求')
