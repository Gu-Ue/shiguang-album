"""Incremental, append-only backup of originals to the enrolled removable disk."""
from pathlib import Path
import os,ctypes,hashlib,time,json,uuid,shutil,datetime,msvcrt,stat
BASE=Path(__file__).resolve().parent
ROOT=BASE.parent
DATA=BASE/'数据'
VOLUME=os.environ.get('ALBUM_BACKUP_VOLUME','')
STATE=DATA/'U盘备份'

def volume(drive):
    name=ctypes.create_unicode_buffer(128)
    return bool(ctypes.windll.kernel32.GetVolumeNameForVolumeMountPointW(str(drive),name,128)) and name.value.lower()==VOLUME.lower()

def device(dest):
    if not volume(dest.anchor) or dest.resolve()!=dest or (dest/'备份编号.txt').read_text().strip()!=(STATE/'快照编号').read_text().strip():
        raise RuntimeError('指定 U 盘或备份编号不匹配')

def locate():
    for letter in 'ABCDEFGHIJKLMNOPQRSTUVWXYZ':
        drive=letter+':\\'
        if volume(drive):
            dest=Path(drive)/'时光相册备份'
            device(dest)
            return dest

def atomic(path,data):
    tmp=path.with_name('.'+uuid.uuid4().hex+'.tmp')
    with tmp.open('x',encoding='utf8') as f:
        f.write(data);f.flush();os.fsync(f.fileno())
    tmp.replace(path)

def save(path,data):
    atomic(path,json.dumps(data,ensure_ascii=False))

def digest(path,out=None):
    h=hashlib.sha256()
    with path.open('rb') as f:
        for block in iter(lambda:f.read(2**20),b''):
            h.update(block)
            if out:out.write(block)
    return h.hexdigest()

def stamp(p):
    s=p.stat()
    return [s.st_size,s.st_mtime_ns]

def backup():
    if not VOLUME or not (STATE/"快照编号").is_file():return "未配置指定备份盘"
    with (STATE/'运行锁').open('ab') as lock:
        msvcrt.locking(lock.fileno(),msvcrt.LK_NBLCK,1)
        return run()

def metadata(dest,items,done):
    import recovery
    device(dest)
    file=recovery.save(DATA,dest,{p:done[p] for p in items})
    device(dest)
    return '，整理记录已加密备份 '+file.name+'，请另存恢复密钥'

def run():
    items={}
    for x in json.loads((DATA/'索引.json').read_text('utf8')).values():
        f=(ROOT/x['path']).resolve(strict=True)
        if not f.is_relative_to(ROOT) or f.is_relative_to(BASE) or not f.is_file():raise ValueError('原件路径异常')
        meta=stamp(f)
        if meta[0]!=x['size'] or f.stat().st_mtime!=x['mtime']:raise ValueError('相册已变化，请重新同步')
        items[f.relative_to(ROOT).as_posix()]=meta
    if not items:raise ValueError('相册为空')
    manifest=STATE/'原件清单.json'
    previous={k:[s,t] for k,s,t in json.loads(manifest.read_text('utf8'))}
    log=STATE/'传输记录.jsonl'
    done=dict(json.loads(line) for line in log.read_text('utf8').splitlines() if line.strip())
    pending=STATE/'待备份.json'
    wait={p for p in items if previous.get(p)!=items[p] or p not in done}
    if pending.exists():wait.update(set(json.loads(pending.read_text('utf8')))&items.keys())
    save(pending,sorted(wait))
    dest=locate()
    if dest is None:return f'指定 U 盘未接入，待备份 {len(wait)} 项'
    seen=STATE/'回读时间.json'
    verified=json.loads(seen.read_text('utf8')) if seen.exists() else {}
    todo=[]
    for p,meta in items.items():
        target=dest/p
        if not target.exists() or verified.get(p)!=stamp(target) or p in wait:todo.append(p)
    save(pending,todo)
    if not todo:return '原件无变化'+metadata(dest,items,done)
    total=sum(items[p][0] for p in todo)
    if shutil.disk_usage(dest).free<sum(items[p][0]+131072 for p in todo if not (dest/p).exists()):raise IOError('U 盘空间不足')
    print(f'U 盘有 {len(todo)} 项待复制或复核，结束前请勿拔盘',flush=True)
    n=added=0
    for i,p in enumerate(todo):
        device(dest)
        src=ROOT/p;target=dest/p
        if not target.resolve().is_relative_to(dest) or target.resolve()!=target:raise ValueError('备份路径异常')
        if stamp(src)!=items[p]:raise IOError('原件已变化')
        if target.exists():
            if target.stat().st_size!=items[p][0]:raise IOError('U 盘已有不同的同名文件，已停止，未覆盖')
            h=done[p] if previous.get(p)==items[p] and p in done else digest(src)
        else:
            target.parent.mkdir(parents=True,exist_ok=True)
            tmp=target.with_name('.'+uuid.uuid4().hex+'.partial')
            with tmp.open('xb') as out:
                h=digest(src,out);out.flush();os.fsync(out.fileno())
            if stamp(src)!=items[p]:raise IOError('复制时原件已变化')
            os.utime(tmp,ns=(items[p][1],items[p][1]))
            device(dest)
            tmp.rename(target)
            added+=1
        if digest(target)!=h or stamp(src)!=items[p]:raise IOError('U 盘回读校验失败或同名内容冲突，未覆盖原件')
        done[p]=h;verified[p]=stamp(target);n+=items[p][0]
        if i%100==0:
            save(STATE/'状态.json',dict(phase='verify',count=i+1,files=len(todo),bytes=n,total=total))
    device(dest)
    previous.update(items)
    atomic(dest/'原件校验.sha256',''.join(done[p]+'  '+p+'\n' for p in items))
    atomic(dest/'备份报告.txt',f'时光相册 · {datetime.datetime.now():%Y-%m-%d %H:%M:%S}\n当前资料库 {len(items)} 项。本次新增 {added} 项，回读校验 {len(todo)} 项。未变更文件沿用上次记录，旧副本保留。')
    atomic(log,''.join(json.dumps([p,h],ensure_ascii=False)+'\n' for p,h in done.items()))
    save(manifest,[[p,*m] for p,m in previous.items()])
    save(seen,verified)
    message=metadata(dest,items,done)
    save(STATE/'状态.json',dict(phase='complete',count=len(items),files=len(items),bytes=sum(m[0] for m in items.values()),total=sum(m[0] for m in items.values())))
    save(pending,[])
    return f'U 盘新增 {added} 项，回读校验 {len(todo)} 项'+message

if __name__=='__main__':print(backup())

