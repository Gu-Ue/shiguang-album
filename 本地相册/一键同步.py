"""Registered Android one-click sync. Phone access is read-only except Android private previews."""
from pathlib import Path
import sys,subprocess,tempfile,shlex,json,re,time,secrets,msvcrt,urllib.request,datetime
BASE=Path(__file__).resolve().parent
sys.path.insert(0,str(BASE/'手机端'))
import app,bridge,documents,相册备份 as backup
from import_checks import CopyIndex, adb_program, require_device, device_key
STATE=app.DATA/'手机导入'
LIB=app.ROOT/app.PHONE
SERIAL = ''

def adb(*args,timeout=60,cwd=None):
    if not SERIAL:raise RuntimeError('请先选择已登记的手机')
    cmd=[str(adb_program()),'-s',SERIAL,*args]
    result=subprocess.run(cmd,capture_output=True,timeout=timeout,cwd=cwd)
    if result.returncode:raise IOError('USB 连接或文件读取失败，请检查数据线和调试授权')
    return result.stdout.decode('utf8','strict').strip()

def media():
    for path in ['images/media','video/media']:
        cmd='content query --uri content://media/external_primary/'+path+' --projection _id:_size:date_modified:is_pending:is_trashed:'
        try:
            rows=adb('shell',cmd+'generation_modified:_data')
        except OSError:
            rows=''
        if not rows.startswith(('Row:','No result found.')):
            rows=adb('shell',cmd+'_data')
        if rows=='No result found.':continue
        if not rows:raise IOError('未能读取安卓相册')
        for row in rows.splitlines():
            if not row.strip():continue
            m=re.fullmatch(r'Row: \d+ _id=(\d+), _size=(\d+), date_modified=(\d+), is_pending=(\d+), is_trashed=(\d+), (?:generation_modified=(\d+|NULL), )?_data=/storage/emulated/0/(.+)',row)
            if not m:raise ValueError('安卓媒体记录异常，请解锁手机重试')
            if m[4]!='0' or m[5]!='0':continue
            yield m[7],int(m[2]),int(m[3]),m[1],int(m[6]) if m[6] and m[6].isdigit() else None

def transfer():
    import trash_cleanup as trash
    trash.backfill(app.TRASH)
    excluded=[]
    marks={p.name.split('.')[0] for p in trash.marker_dir(app.TRASH).glob('*.skip')}
    db=STATE/'已校验.json'
    known=json.loads(db.read_text('utf8')) if db.exists() else {}
    copies=CopyIndex(app.ROOT,app.media_files())
    rows=list(media())
    print('手机相册中有',len(rows),'项，正在核对…',flush=True)
    count=skipped=failed=total=other=0
    errors=[]
    for rel,size,mtime,mid,generation in rows:
        try:
            parts=rel.split('/')
            if Path(rel).suffix.lower() not in app.EXTS:
                other+=1
                continue
            if not size or any(not p or p.startswith('.') or p.endswith((' ','.')) or Path(p).is_reserved() or re.search(r'[\x00-\x1f\\:*?"<>|]',p) for p in parts):raise ValueError('文件名或格式不支持')
            f=LIB/rel
            if not f.resolve().is_relative_to(LIB.resolve()) or f.resolve()!=f:raise ValueError('目录异常')
            remote='/storage/emulated/0/'+rel
            # MediaStore ids, generations and names can coincide on two phones.
            key=f'{device_key(SERIAL)}|{mid}|{rel}|{size}|{mtime}'
            prior=known.get(key)
            if copies.unchanged(prior,generation,size) and prior['sha256'] not in marks:
                skipped+=1
                continue
            h=adb('shell','sha256sum '+shlex.quote(remote),timeout=600).split()[0]
            if not re.fullmatch('[a-f0-9]{64}',h):raise IOError('手机原件校验失败')
            if h in marks and trash.blocked(app.TRASH,h):
                excluded.append(rel)
                continue
            dst,version=copies.find(size,h)
            added=dst is None
            if added:
                dst=f;i=1
                while dst.exists():
                    i+=1;dst=f.with_name(f.stem+f' (导入 {i})'+f.suffix)
                dst.parent.mkdir(parents=True,exist_ok=True)
                with tempfile.TemporaryDirectory(dir=STATE) as folder:
                    tmp=Path(folder)/'copy.bin'
                    adb('pull','-a',remote,tmp.name,cwd=folder,timeout=3600)
                    version=copies.check_download(tmp,dst,size,h)
                    with trash.exclusive(app.TRASH):
                        if trash.blocked(app.TRASH,h):
                            excluded.append(rel)
                            continue
                        tmp.rename(dst)
            known[key]=copies.record(dst,h,generation,version,added)
            if added:count+=1;total+=size
            else:skipped+=1
            if (count+skipped)%50==0:backup.save(db,known)
        except Exception as e:
            failed+=1;errors.append([rel,str(e)])
            if failed>=3 and adb('get-state')!='device':raise
    backup.save(db,known)
    backup.save(STATE/'待重试.json',errors)
    history=backup.STATE/'传输记录.jsonl'
    usb=[]
    if history.exists() and marks:
        for line in history.read_text('utf8').splitlines():
            if line.strip():
                path,digest=json.loads(line)
                if digest in marks:usb.append(path)
    backup.save(STATE/'已删除待核对.json',{'手机跳过':excluded,'U盘历史匹配（未复核）':sorted(set(usb))})
    return count,skipped,failed,total,other,len(excluded),len(set(usb))

def scan():
    base='http://127.0.0.1:18764'
    def fetch():return json.load(urllib.request.urlopen(base+'/api/library',timeout=6))
    try:v=fetch()
    except urllib.error.URLError:
        app.scan()
        return
    if Path(v['root']).resolve()!=app.ROOT:raise RuntimeError('请关闭其他相册后重试')
    limit=time.monotonic()+600
    while v['scanning'] and time.monotonic()<limit:time.sleep(1);v=fetch()
    if v['scanning']:raise TimeoutError('电脑扫描超时')
    with urllib.request.urlopen(urllib.request.Request(base+'/api/rescan',data=b'{}',headers={'Origin':base,'X-Album-Token':v['token']}),timeout=10):pass
    time.sleep(.8)
    while time.monotonic()<limit:
        v=fetch()
        if not v['scanning'] and v['ready']:
            bridge.load()
            if not all('place' in x for x in app.INDEX.values()):app.scan()
            return
        time.sleep(1)
    raise TimeoutError('电脑扫描超时')

def analyze():
    rows=bridge.index()
    if not rows:raise RuntimeError('电脑相册为空')
    print('正在更新人物、画面、证件和地点索引…',flush=True)
    app.people.refresh(app.INDEX)
    try:
        if app.people.proc and app.people.proc.wait(timeout=900):raise IOError('人物识别未完成')
    finally:
        if app.people.proc and app.people.proc.poll() is None:app.people.proc.terminate()
    hints=documents.hints()
    if any(not x['video'] and x['tag'] not in hints for x in rows):
        result=subprocess.run([sys.executable,'-X','utf8',str(BASE/'手机端/documents.py')],timeout=900,capture_output=True)
        if result.returncode:raise RuntimeError('画面识别未完成，请重试')
    current_hints=documents.hints()
    if any(not x['video'] and x['tag'] not in current_hints for x in rows):raise RuntimeError('部分照片尚未完成画面分析')
    if not all('place' in x for x in app.INDEX.values()):raise RuntimeError('地点索引未完成')

def sync():
    state=bridge.State();state.refresh()
    if not state.tokens:raise RuntimeError('请先在手机 App 与电脑配对')
    if 'tcp:18769 ' in adb('reverse','--list'):raise RuntimeError('USB 同步端口正在使用，请稍后重试')
    state.sync_job=secrets.token_hex(16);state.receipt=None;state.started=False
    with bridge.Server(('127.0.0.1',0),state) as server:
        port='tcp:'+str(server.server_port)
        adb('reverse','--no-rebind','tcp:18769',port)
        try:
            server.timeout=.35
            state.last_request=time.monotonic()
            result=adb('shell','am start -W --activity-single-top -n org.shiguang.album/.Main -a org.shiguang.album.SYNC --es job '+state.sync_job)
            if 'Error' in result:raise RuntimeError('请安装新版时光相册')
            while not state.receipt:
                if time.monotonic()-state.last_request>(180 if state.started else 40):raise TimeoutError('未收到手机回执，请解锁手机、退出多选或预览后重试')
                server.handle_request()
            if state.receipt=='failed':raise RuntimeError('手机同步未完成，请在 App 查看原因')
            _,n,added=state.receipt.split('/')
            time.sleep(.3)
            return f'手机已确认 {n} 项离线预览，补齐 {added} 项'
        finally:
            if 'tcp:18769 '+port in adb('reverse','--list'):adb('reverse','--remove','tcp:18769')

def main():
    STATE.mkdir(exist_ok=True)
    report=[];failed=False
    def log(msg):
        report.append(msg);print(msg,flush=True)
    with (STATE/'导入锁').open('ab') as lock:
        msvcrt.locking(lock.fileno(),msvcrt.LK_NBLCK,1)
        try:
            global SERIAL
            SERIAL,model=require_device()
            if adb('shell','getprop ro.product.model').replace(' ','_')!=model:
                raise RuntimeError('手机型号不一致，请重新检测')
            log(f'正在同步 {model}  {device_key(SERIAL)[:6]}')
            n,skip,err,size,other,ignored,archived=transfer()
            log(f'已删除内容跳过 {ignored} 项，U 盘历史记录匹配 {archived} 项（未复核）。未删除设备文件。')
            log(f'电脑新增 {n} 项（{size/1000000:.2f} MB），已存在 {skip} 项，不支持格式 {other} 项，待重试 {err} 项')
            failed=bool(err)
            scan()
            log(f'电脑相册共 {len(app.INDEX)} 项')
            for label,job in [('索引',analyze),('离线预览',sync),('备份',backup.backup_after_sync)]:
                try:log(job() or '已更新人物、地点和画面索引')
                except Exception as e:
                    failed=True;log(label+'待重试，'+str(e))
        except Exception as e:
            log('同步中断，请检查手机解锁、USB 调试授权及剩余空间。'+str(e));failed=True
        log(('部分步骤未完成，请重试。' if failed else '本轮同步结束。')+'未删除手机原件。')
        backup.atomic(STATE/'上次同步.txt',str(datetime.datetime.now())+'\n'+'\n'.join(report))
    return int(failed)
if __name__=='__main__':sys.exit(main())

