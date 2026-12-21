"""Run with pythonw -I -S. Never follow links or delete unrecognized entries."""
import hashlib, json, os, re, stat, time, msvcrt
from contextlib import contextmanager
from datetime import datetime
from pathlib import Path
if __name__=='__main__':
    import sys
    sys.path.insert(0,str(Path(__file__).resolve().parent))
import file_versions as fv

ROOT = Path(__file__).resolve().parent / '数据' / '回收站'
KEEP = 30 * 86400

@contextmanager
def exclusive(root):
    with (root.parent / '回收站.lock').open('a+b') as f:
        f.seek(0)
        msvcrt.locking(f.fileno(), msvcrt.LK_LOCK, 1)
        try:
            yield
        finally:
            f.seek(0)
            msvcrt.locking(f.fileno(), msvcrt.LK_UNLCK, 1)

def ordinary(p, directory=False):
    s = p.lstat()
    if s.st_file_attributes & stat.FILE_ATTRIBUTE_REPARSE_POINT:
        return False
    return stat.S_ISDIR(s.st_mode) if directory else stat.S_ISREG(s.st_mode) and s.st_nlink == 1

def expired(folder, now):
    if not re.fullmatch('[0-9a-f]{32}', folder.name) or not ordinary(folder, True):
        return False
    info, original = folder/'记录.json', folder/'原文件'
    if set(folder.iterdir()) != {info,original} or not ordinary(info) or not ordinary(original):
        return False
    if info.stat().st_size > 65536 or now - info.stat().st_mtime < KEEP:
        return False
    data = json.loads(info.read_text('utf-8'))
    if not isinstance(data,dict) or data.get('trashId') != folder.name or data.get('multiRoot') is not True:
        return False
    if not re.fullmatch('[0-9a-f]{24}',str(data.get('id',''))):
        return False
    deleted = datetime.strptime(data['deletedAt'],'%Y-%m-%d %H:%M:%S').timestamp()
    s = original.stat()
    if 'version' in data and (not data['version'] or data['version']!=fv.version(data['id'],s)):
        return False
    return (now - deleted >= KEEP and s.st_size == data.get('size') and
            s.st_mtime == data.get('mtime') and Path(data['path']).name == data['name'])

def marker_dir(root):
    directory=root.parent/'已删除指纹'
    directory.mkdir(exist_ok=True)
    if not ordinary(directory,True) or directory.resolve()!=directory:
        raise ValueError('Unexpected fingerprint directory')
    return directory

def pin_original(folder):
    data=json.loads((folder/'记录.json').read_text('utf8'))
    src=folder/'原文件'
    stamp=data.get('version',fv.version(data['id'],src.lstat()))
    return fv.Pin(src,data['id'],stamp)

def remember(root,rid,src):
    if not re.fullmatch('[0-9a-f]{32}',rid) or src!=root/rid/'原文件':raise ValueError('Invalid trash id')
    with pin_original(root/rid) as pin:
        if not expired(root/rid,float('inf')):raise ValueError('回收站记录已变化')
        return record_digest(root,rid,pin.digest())

def record_digest(root,rid,digest):
    if not re.fullmatch('[0-9a-f]{32}',rid) or not re.fullmatch('[0-9a-f]{64}',digest):
        raise ValueError('Invalid fingerprint')
    mark=marker_dir(root)/(digest+'.'+rid+'.skip')
    write_summary(root,rid,mark)
    return mark

def write_summary(root,rid,mark):
    data=json.loads((root/rid/'记录.json').read_text('utf8'))
    tag=data.get("stableTag") or hashlib.sha256(f"{data['id']}:{data['mtime']}:{data['size']}".encode()).hexdigest()[:32]
    hints=root.parent/'证件保护.json'
    status=json.loads(hints.read_text('utf8')).get(tag,-1) if hints.exists() else -1
    info=dict(size=data['size'],tag=tag,doc=status,video=data.get('video',False))
    temp=mark.with_suffix('.part')
    temp.write_text(json.dumps(info),'utf8')
    temp.replace(mark)

def forget(root,rid):
    if not re.fullmatch('[0-9a-f]{32}',rid):raise ValueError('Invalid trash id')
    for p in marker_dir(root).glob('*.'+rid+'.skip'):
        if ordinary(p):p.unlink()

def backfill(root):
    with exclusive(root):
        for mark in marker_dir(root).glob('*.skip'):
            if ordinary(mark) and not mark.stat().st_size and re.fullmatch('[a-f0-9]{64}[.][a-f0-9]{32}[.]skip',mark.name):
                rid=mark.name.split('.')[1]
                if (root/rid/'记录.json').is_file():write_summary(root,rid,mark)
        done={p.name.split('.')[1] for p in marker_dir(root).glob('*.skip') if re.fullmatch('[a-f0-9]{64}[.][a-f0-9]{32}[.]skip',p.name)}
        for folder in root.iterdir():
            if folder.name not in done and expired(folder,float('inf')):
                remember(root,folder.name,folder/'原文件')

def blocked(root,digest):
    return any(marker_dir(root).glob(digest+'.*.skip'))

def sweep(root,now):
    if not root.exists():
        return 0
    if not ordinary(root.parent,True) or not ordinary(root,True) or root.resolve()!=root:
        raise ValueError('Unexpected recycle directory')
    count=0
    with exclusive(root):
        for folder in root.iterdir():
            try:
                if expired(folder,now):
                    with pin_original(folder) as pin:
                        if not expired(folder,now):continue
                        if not any(marker_dir(root).glob('*.'+folder.name+'.skip')):
                            record_digest(root,folder.name,pin.digest())
                        pin.pending_delete(True)
                    (folder/'记录.json').unlink()
                    folder.rmdir()
                    count+=1
            except (KeyError,TypeError,ValueError,OverflowError,OSError):
                continue
    return count

if __name__=='__main__':
    sweep(ROOT,time.time())
