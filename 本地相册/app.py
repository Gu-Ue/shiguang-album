import hashlib, json, mimetypes, os, re, secrets, shutil, subprocess, sys, threading, time, urllib.parse, webbrowser
from pathlib import Path
from datetime import datetime
from http.server import ThreadingHTTPServer, BaseHTTPRequestHandler
import visual_search, io, stat, people, places
from PIL import Image, ImageOps

def document_ids():
    try: flags=json.loads((DATA/'证件保护.json').read_text('utf8'))
    except (OSError,ValueError):return []
    return [k for k,x in INDEX.items() if flags.get(hashlib.sha256(f"{k}:{x['mtime']}:{x['size']}".encode()).hexdigest()[:32])]

APP = Path(__file__).resolve().parent
ROOT = Path(os.environ.get('ALBUM_ROOT', str(APP.parent))).resolve()
DATA = Path(os.environ.get('ALBUM_DATA', str(APP / '数据'))).resolve()
DATA.mkdir(exist_ok=True)
(DATA / '缩略图').mkdir(exist_ok=True)
TRASH = DATA / '回收站'
TRASH.mkdir(exist_ok=True)
EXTS = {'.nef','.jpg','.jpeg','.png','.webp','.gif','.bmp','.heic','.heif','.dng','.mp4','.mov','.3gp','.mkv','.avi','.m4v','.webm','.mpg','.mpeg','.ts'}
VIDEOS = {'.mp4','.mov','.3gp','.mkv','.avi','.m4v','.webm','.mpg','.mpeg','.ts'}
LOCK = threading.RLock()
THUMBS = threading.Semaphore(3)
TOKEN = secrets.token_urlsafe(32)
INDEX = {}
READY = False
SCANNING = False

def save_json(path, obj):
    temp = path.with_suffix('.tmp')
    temp.write_text(json.dumps(obj, ensure_ascii=False), encoding='utf-8')
    os.replace(temp, path)

PHONE = '手机/导入/'
ENGINE = None
CONNECTED=0
CLOSED_AT=None
STARTED=time.monotonic()
TRANSCODERS=set()

def supervise(server):
    while True:
        time.sleep(1)
        with LOCK:
            if CONNECTED or SCANNING or getattr(sys.modules.get('cross_review'),'phone_active',False): continue
            if CLOSED_AT is None:
                if time.monotonic()-STARTED<180:continue
            elif time.monotonic()-CLOSED_AT<10:continue
            module=sys.modules.get('phone_control')
            if module and module.hub.process is not None:
                if module.hub.state:module.hub.stop()
                continue
            break
    server.shutdown()

def start_search():
    global ENGINE
    if ENGINE is None and ROOT==APP.parent:
        ENGINE=visual_search.Search()
        if READY:
            ENGINE.update(ROOT,INDEX.values())
            people.refresh(INDEX)

REVISION = 0
LAST_SCAN = 0
def allowed(path):
    return (not (path == ROOT/'shiguang-album' and (path/'.git').exists())
            and path not in (APP,DATA) and not path.is_relative_to(APP) and not path.is_relative_to(DATA)
            and not any(x.startswith('.') or x in ('复制记录','本地相册') for x in path.relative_to(ROOT).parts))

def media_files():
    for folder, dirs, files in os.walk(ROOT):
        base=Path(folder)
        keep=[]
        for name in dirs:
            sub=base/name
            try:
                if allowed(sub) and not sub.is_symlink() and not getattr(sub.stat(),'st_file_attributes',0) & (stat.FILE_ATTRIBUTE_REPARSE_POINT|stat.FILE_ATTRIBUTE_HIDDEN|stat.FILE_ATTRIBUTE_SYSTEM):
                    keep.append(name)
            except OSError: continue
        dirs[:]=keep
        if base==ROOT: continue
        for name in files:
            p=base/name
            if name.startswith('.') or p.suffix.lower() not in EXTS or p.is_symlink(): continue
            try:
                st=p.stat()
                if getattr(st,'st_file_attributes',0) & (stat.FILE_ATTRIBUTE_REPARSE_POINT|stat.FILE_ATTRIBUTE_HIDDEN|stat.FILE_ATTRIBUTE_SYSTEM): continue
                yield p,st
            except OSError: continue

def safe_path(rel):
    p = (ROOT / rel).resolve()
    if not p.is_relative_to(ROOT.resolve()) or p == ROOT or not allowed(p) or p != ROOT / rel or ":" in rel:
        raise ValueError('无效的文件路径')
    return p

def movie_length(path):
    """Read MP4 / QuickTime movie header, skipping payloads without decoding."""
    def boxes(f,start,stop):
        for _ in range(4096):
            if start+8>stop:return
            f.seek(start)
            n=int.from_bytes(f.read(4),'big');kind=f.read(4)
            if n==1:n=int.from_bytes(f.read(8),'big')
            elif n==0:n=stop-start
            if start+n<f.tell() or start+n>stop:return
            yield kind,f.tell(),start+n
            start+=n
    try:
        with path.open('rb') as f:
            for atom,a,b in boxes(f,0,path.stat().st_size):
                if atom!=b'moov':continue
                for kind,i,j in boxes(f,a,b):
                    if kind!=b'mvhd':continue
                    f.seek(i)
                    v=f.read(1);width=8 if v==bytes([1]) else 4
                    f.seek(i+4+2*width)
                    rate=int.from_bytes(f.read(4),'big')
                    units=int.from_bytes(f.read(width),'big')
                    if rate and 0<units/rate<864000:return max(1,round(units/rate))
    except OSError:pass
    return 0

def scan():
    global INDEX, READY, SCANNING, REVISION, LAST_SCAN
    with LOCK:
        if SCANNING: return
        SCANNING = True
    try:
        try: old = json.loads((DATA / '索引.json').read_text(encoding='utf-8'))
        except Exception: old = {}
        new = {}
        for p,st in media_files():
            rel = p.relative_to(ROOT).as_posix()
            # Preserve existing phone thumbnail keys without colliding with other sources.
            identity=rel[len(PHONE):] if rel.startswith(PHONE) else '/'+rel
            key = hashlib.sha256(identity.encode()).hexdigest()[:24]
            cached = old.get(key)
            if cached and not cached.get('heifChecked') and p.suffix.lower() in ('.png','.heic','.heif'): cached=None
            if cached and cached.get('size') == st.st_size and cached.get('mtime') == st.st_mtime:
                new[key] = dict(cached,path=rel,album=rel.rsplit('/',1)[0])
                continue
            date = datetime.fromtimestamp(st.st_mtime).strftime('%Y-%m-%d %H:%M:%S')
            source = '文件修改时间'
            video = p.suffix.lower() in VIDEOS
            if not video:
                try:
                    with Image.open(io.BytesIO(visual_search.preview(p)) if p.suffix.lower()=='.nef' else p) as im:
                        ex = im.getexif()
                        raw = ex.get(306)
                        try: raw = ex.get_ifd(34665).get(36867) or raw
                        except Exception: pass
                        if raw:
                            date = datetime.strptime(str(raw).strip('\x00'), '%Y:%m:%d %H:%M:%S').strftime('%Y-%m-%d %H:%M:%S')
                            source = '拍摄时间'
                except Exception: pass
            if source != '拍摄时间':
                match = re.search(r'(20\d{2})[-_]?([01]\d)[-_]?([0-3]\d)[_ -]?([0-2]\d)?([0-5]\d)?([0-5]\d)?', p.stem)
                if match:
                    try:
                        vals = match.groups()
                        date = datetime(int(vals[0]), int(vals[1]), int(vals[2]), *[int(x or 0) for x in vals[3:]]).strftime('%Y-%m-%d %H:%M:%S')
                        source = '文件名日期'
                    except ValueError: pass
            new[key] = dict(id=key, name=p.name, path=rel, album=p.parent.relative_to(ROOT).as_posix(), size=st.st_size, mtime=st.st_mtime, date=date, dateSource=source, video=video, heifChecked=True)
        for row in new.values():
            if row['video'] and 'seconds' not in row:row['seconds']=movie_length(ROOT/row['path'])
        if DATA==APP/'数据' and ROOT==APP.parent:
            try:
                places.build(ROOT,new.values())
                labels=places.read()
                for row in new.values():row['place']=labels.get(places.tag(row),'')
            except Exception:pass
        with LOCK:
            previous=INDEX
            INDEX = new
            save_json(DATA / '索引.json', INDEX)
            if ENGINE:
                ENGINE.update(ROOT,new.values())
                try: people.refresh(new)
                except Exception as e: (DATA/'人物'/'刷新异常.log').write_text(str(e),encoding='utf8')
            if not READY or old!=new or previous!=new: REVISION+=1
            LAST_SCAN=time.monotonic()
            READY = True
    finally:
        SCANNING = False

def item(key):
    with LOCK:
        if key not in INDEX: raise ValueError('文件不存在，请刷新相册')
        return INDEX[key].copy()

def write_thumbnail(p, video, out):
    if video:
        import imageio_ffmpeg
        result=subprocess.run([imageio_ffmpeg.get_ffmpeg_exe(), '-loglevel', 'error', '-ss', '0', '-i', str(p), '-frames:v', '1', '-vf', 'scale=480:480:force_original_aspect_ratio=decrease', '-y', str(out)], timeout=25, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, creationflags=0x08000000 if os.name == 'nt' else 0)
        if result.returncode or not out.is_file() or not out.stat().st_size:
            raise ValueError('无法生成视频封面')
        return
    with Image.open(io.BytesIO(visual_search.preview(p)) if p.suffix.lower()=='.nef' else p) as im:
        # A square bound commutes with EXIF rotation. Let Pillow draft JPEGs
        # before exif_transpose loads a full-resolution copy into memory.
        if im.format=='JPEG':
            im.thumbnail((480,480))
            im = ImageOps.exif_transpose(im)
        else:
            im = ImageOps.exif_transpose(im)
            im.thumbnail((480,480))
        if im.mode != 'RGB':
            bg = Image.new('RGB', im.size, '#efefef')
            if im.mode == 'RGBA': bg.paste(im, mask=im.getchannel('A'))
            else: bg.paste(im.convert('RGB'))
            im = bg
        im.save(out, 'JPEG', quality=82)

def thumbnail(key):
    it = item(key)
    out = DATA / '缩略图' / (key + '-' + str(int(it['mtime'])) + '.jpg')
    if out.exists(): return out
    with THUMBS:
        if out.exists(): return out
        p = safe_path(it['path'])
        # The final name is shared with the phone bridge and review previews.
        # Never publish a partial file, even on a timeout or concurrent read.
        temp = out.with_name('.'+secrets.token_hex(16)+'.jpg')
        try:
            write_thumbnail(p,it['video'],temp)
            try:
                temp.rename(out)
            except FileExistsError:
                # Another producer published a complete preview on Windows.
                if not out.is_file(): raise
        finally:
            temp.unlink(missing_ok=True)
    return out

FIT_SLOTS = threading.Semaphore(2)

def fit_jpeg(p, width, height):
    # Only shrink at the JPEG decoder's native ratios. No persistent copies.
    if p.suffix.lower() not in ('.jpg','.jpeg'): return None
    with FIT_SLOTS, Image.open(p) as im:
        if im.format not in ('JPEG','MPO') or im.mode not in ('RGB','L'): return None
        if im.getexif().get(274,1) in (5,6,7,8):width,height=height,width
        factor=max(im.width/width,im.height/height)
        if factor<2:return None
        original=im.size
        im.draft(im.mode,(max(1,round(im.width/factor)),max(1,round(im.height/factor))))
        if im.size==original:return None
        with io.BytesIO() as buf:
            ImageOps.exif_transpose(im).save(buf,'JPEG',quality=90,icc_profile=im.info.get('icc_profile'))
            return buf.getvalue()

class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args): pass
    def send_json(self, obj, status=200):
        blob = json.dumps(obj, ensure_ascii=False).encode()
        self.send_response(status); self.send_header('Content-Type','application/json; charset=utf-8'); self.send_header('Content-Length',str(len(blob))); self.send_header('Cache-Control','no-store'); self.end_headers(); self.wfile.write(blob)
    def serve_file(self, p, mime=None):
        size = p.stat().st_size
        start, end = 0, size-1
        range_header = self.headers.get('Range')
        if range_header:
            m = re.fullmatch(r'bytes=(\d*)-(\d*)', range_header)
            if not m or not any(m.groups()):
                self.send_error(416); return
            if not m[1]: start = max(0,size-int(m[2]))
            else:
                start=int(m[1]); end=min(end,int(m[2])) if m[2] else end
            if start >= size or start > end:
                self.send_error(416); return
        self.send_response(206 if range_header else 200)
        self.send_header('Content-Type',mime or mimetypes.guess_type(p.name)[0] or 'application/octet-stream')
        self.send_header('Accept-Ranges','bytes')
        self.send_header('Content-Length',str(max(0,end-start+1)))
        if range_header: self.send_header('Content-Range',f'bytes {start}-{end}/{size}')
        self.send_header('Cache-Control','private, max-age=3600' if '缩略图' in p.parts else 'no-cache')
        self.end_headers()
        try:
            with p.open('rb') as f:
                f.seek(start); remaining=end-start+1
                while remaining>0:
                    buf=f.read(min(256*1024,remaining))
                    if not buf: break
                    self.wfile.write(buf); remaining-=len(buf)
        except (BrokenPipeError, ConnectionResetError, ConnectionAbortedError): pass
    def compatible_video(self,p,webm=False):
        import imageio_ffmpeg
        args=[imageio_ffmpeg.get_ffmpeg_exe(),'-loglevel','error','-i',str(p),'-map','0:v:0','-map','0:a:0?',
              '-vf','scale=min(1280\\,iw):min(1280\\,ih):force_original_aspect_ratio=decrease:force_divisible_by=2:flags=fast_bilinear,fps=30','-c:v','libx264','-threads','4','-preset','ultrafast','-pix_fmt','yuv420p',
              '-c:a','aac','-movflags','frag_keyframe+empty_moov+default_base_moof','-g','15','-f','mp4','pipe:1']
        if webm:
            args=args[:args.index('-c:v')]+['-c:v','libvpx','-deadline','realtime','-cpu-used','6','-threads','4','-b:v','2300k','-pix_fmt','yuv420p','-g','30','-c:a','libopus','-cluster_time_limit','500','-f','webm','pipe:1']
        with subprocess.Popen(args,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,creationflags=0x08000000 if os.name=='nt' else 0) as proc:
            with LOCK: TRANSCODERS.add(proc)
            try:
                self.send_response(200)
                self.send_header('Content-Type','video/webm' if webm else 'video/mp4')
                self.send_header('Cache-Control','no-store')
                self.end_headers()
                shutil.copyfileobj(proc.stdout,self.wfile,65536)
            finally:
                if proc.poll() is None: proc.terminate()
                with LOCK: TRANSCODERS.discard(proc)

    def page_connection(self):
        global CONNECTED,CLOSED_AT
        with LOCK:
            start_search()
            CONNECTED+=1
        try:
            self.send_response(200)
            self.send_header('Content-Type','text/event-stream')
            self.send_header('Cache-Control','no-store')
            self.end_headers()
            while True:
                self.wfile.write(b'data: open\n\n')
                self.wfile.flush()
                time.sleep(2)
        except OSError:pass
        finally:
            with LOCK:
                CONNECTED-=1
                CLOSED_AT=time.monotonic()

    def do_GET(self):
        try:
            if self.headers.get('Host') != f'127.0.0.1:{self.server.server_port}':
                self.send_error(403); return
            path=urllib.parse.urlparse(self.path).path
            if path == '/api/session':return self.page_connection()
            if path == '/':
                with LOCK:start_search()
                return self.serve_file(APP/'index.html','text/html; charset=utf-8')
            if path == '/api/people' and ENGINE:
                return self.send_json(people.list_groups(INDEX.copy()))
            if path == '/api/status':
                if not SCANNING and time.monotonic()-LAST_SCAN>45:
                    threading.Thread(target=scan,daemon=True).start()
                module=sys.modules.get('phone_control')
                connected=bool(module and (module.hub.state or module.hub.process))
                return self.send_json(dict(revision=REVISION,scanning=SCANNING,visual=ENGINE.status if ENGINE else {},phone=connected))
            if path == '/api/backup-status':
                status=DATA/'U盘备份'/'状态.json'
                try:
                    d=json.loads(status.read_text('utf8'))
                    wait=status.with_name('待备份.json')
                    if wait.exists():d['pending']=len(json.loads(wait.read_text('utf8')))
                    d['interrupted']=d['phase']!='complete' and time.time()-status.stat().st_mtime>180
                    d['updated']=datetime.fromtimestamp(status.stat().st_mtime).strftime('%Y-%m-%d %H:%M')
                except (OSError,ValueError,KeyError):d={}
                return self.send_json(d)
            if path == '/api/library':
                with LOCK: return self.send_json(dict(revision=REVISION,ready=READY, scanning=SCANNING, token=TOKEN, documents=document_ids(), items=list(INDEX.values()), root=str(ROOT)))
            if path == '/api/trash':
                entries=[]
                for p in TRASH.glob('*/记录.json'):
                    try: entries.append(json.loads(p.read_text(encoding='utf-8')))
                    except Exception: pass
                return self.send_json(entries)
            if path.startswith('/thumb/review-'):
                import cross_review
                return self.serve_file(cross_review.image(TRASH,path[14:]),'image/jpeg')
            if path.startswith('/thumb/'): return self.serve_file(thumbnail(path.split('/')[-1]),'image/jpeg')
            fit=re.fullmatch(r'/fit/([0-9]{3,4})x([0-9]{3,4})/([a-f0-9]{24})',path)
            if fit:
                it=item(fit[3]);p=safe_path(it['path'])
                if it['video']:return self.send_error(404)
                try:blob=fit_jpeg(p,max(640,int(fit[1])),max(480,int(fit[2])))
                except (ValueError,OSError):blob=None
                if not blob:return self.serve_file(p)
                self.send_response(200)
                self.send_header('Content-Type','image/jpeg')
                self.send_header('Cache-Control','no-store')
                self.send_header('Content-Length',str(len(blob)))
                self.end_headers()
                return self.wfile.write(blob)
            if path.startswith(('/media/','/play/','/webm/')):
                it=item(path.split('/')[-1])
                p=safe_path(it['path'])
                if path.startswith(('/play/','/webm/')) and it['video']: return self.compatible_video(p,path.startswith('/webm/'))
                convert=False
                if not it['video']:
                    with p.open('rb') as f:
                        convert=f.read(12)[4:12] in (b'ftypheic',b'ftypheix',b'ftypmif1',b'ftyphevc')
                if p.suffix.lower()=='.nef' or convert:
                    if convert:
                        with Image.open(p) as im, io.BytesIO() as out:
                            ImageOps.exif_transpose(im).convert('RGB').save(out,format='JPEG',quality=94)
                            blob=out.getvalue()
                    else:
                        blob=visual_search.preview(p)
                    self.send_response(200)
                    self.send_header('Content-Type','image/jpeg')
                    self.send_header('Content-Length',str(len(blob)))
                    self.end_headers()
                    return self.wfile.write(blob)
                return self.serve_file(p)
            self.send_error(404)
        except (BrokenPipeError, ConnectionResetError): pass
        except Exception as e:
            try: self.send_json({'error':str(e)},400)
            except Exception: pass
    def do_POST(self):
        global REVISION
        try:
            if self.headers.get('Host') != f'127.0.0.1:{self.server.server_port}': raise ValueError('无效来源')
            if self.headers.get('X-Album-Token') != TOKEN: raise ValueError('请刷新页面后重试')
            if self.headers.get('Origin') not in (None, f'http://127.0.0.1:{self.server.server_port}'): raise ValueError('无效来源')
            length=int(self.headers.get('Content-Length',0))
            if length>1000000: raise ValueError('请求过大')
            body=json.loads(self.rfile.read(length) or b'{}')
            if self.path=='/api/cross-review':
                if ROOT!=APP.parent or DATA!=APP/'数据' or not READY:raise ValueError('请先打开正式相册并等待扫描完成')
                import cross_review
                return self.send_json(cross_review.handle(TRASH,body))
            if self.path=='/api/phone':
                if ROOT!=APP.parent or not READY:raise ValueError('相册尚未就绪')
                from phone_control import hub
                hub.search_engine=ENGINE
                return self.send_json(hub.handle(body,REVISION))
            if self.path=='/api/native':
                key=body.get('id','')
                if ROOT!=APP.parent or not re.fullmatch('[a-f0-9]{24}',key) or not item(key)['video']:raise ValueError('请选择视频')
                subprocess.Popen([sys.executable,str(APP/'桌面端/desktop.py'),'--play',key],creationflags=0x08000000)
                return self.send_json({'ok':True})
            if self.path == '/api/reveal':
                p=safe_path(item(body.get('id'))['path'])
                if not p.is_file(): raise ValueError('文件已移动，请刷新相册')
                return self.send_json({'ok':True,'selected':reveal_file(p)})
            if self.path == '/api/person-sample' and ENGINE:
                it=item(body['id'])
                if it['video']:raise ValueError('请在照片上框选')
                return self.send_json(people.add_sample(INDEX.copy(),body,safe_path(it['path'])))
            if self.path == '/api/person-correct' and ENGINE:
                return self.send_json(people.correct(INDEX.copy(),body))
            if self.path == '/api/person-name' and ENGINE:
                name=body.get('name','').strip()
                if len(name)>40:raise ValueError('名字不能超过 40 个字符')
                people.rename(body['id'],name)
                return self.send_json({'ok':True})
            if self.path == '/api/visual':
                if not ENGINE: raise ValueError('画面搜索未启用')
                return self.send_json(ENGINE.query(body['text']))
            if self.path == '/api/rescan':
                threading.Thread(target=scan,daemon=True).start(); return self.send_json({'ok':True})
            results=[]
            with LOCK:
                if SCANNING: raise ValueError('正在扫描，请稍后操作')
                if self.path == '/api/restore':
                    from trash_cleanup import exclusive, forget
                    with exclusive(TRASH):
                        for key in body.get('ids',[]):
                            if not re.fullmatch('[a-f0-9]{32}',key): raise ValueError('无效记录')
                            folder=TRASH/key
                            record=json.loads((folder/'记录.json').read_text(encoding='utf-8'))
                            dest=safe_path(('' if record.get('multiRoot') else PHONE)+record['path'])
                            if dest.exists(): raise ValueError('原位置已有同名文件，未覆盖：'+record['path'])
                            dest.parent.mkdir(parents=True,exist_ok=True)
                            shutil.move(str(folder/'原文件'),str(dest)); forget(TRASH,key); (folder/'记录.json').unlink(); folder.rmdir()
                            results.append(key)
                elif self.path in ('/api/delete','/api/move'):
                    album=body.get('album','').strip().replace('\\','/')
                    if self.path == '/api/move':
                        if not album or Path(album).anchor or any(p in ('..','.') or p.startswith('.') for p in album.split('/')) or album.startswith('复制记录'): raise ValueError('请输入有效的相册目录')
                        destdir=safe_path(album)
                        if destdir.exists() and not destdir.is_dir(): raise ValueError('目标不是文件夹')
                    for key in body.get('ids',[]):
                        it=item(key); src=safe_path(it['path'])
                        if self.path == '/api/delete':
                            rid=secrets.token_hex(16); folder=TRASH/rid; folder.mkdir()
                            record=dict(it, multiRoot=True, trashId=rid, deletedAt=datetime.now().strftime('%Y-%m-%d %H:%M:%S'))
                            save_json(folder/'记录.json',record)
                            from trash_cleanup import exclusive,remember
                            with exclusive(TRASH):
                                marker=None
                                try:
                                    marker=remember(TRASH,rid,src)
                                    shutil.move(str(src),str(folder/'原文件'))
                                except Exception:
                                    if marker is not None:marker.unlink(missing_ok=True)
                                    (folder/'记录.json').unlink(); folder.rmdir(); raise
                        else:
                            dest=destdir/src.name
                            if dest == src: continue
                            if dest.exists(): raise ValueError('目标已有同名文件，未覆盖：'+src.name)
                            destdir.mkdir(parents=True,exist_ok=True); shutil.move(str(src),str(dest))
                        INDEX.pop(key,None); results.append(key)
                else: raise ValueError('无效操作')
                save_json(DATA/'索引.json',INDEX)
                REVISION+=1
            scan()
            self.send_json({'ok':True,'completed':results})
        except Exception as e:
            if self.path in ('/api/delete','/api/move','/api/restore') and self.headers.get('X-Album-Token') == TOKEN and not SCANNING:
                scan()
            self.send_json({'error':str(e)},400)

def reveal_file(p):
    """Use the Shell's absolute item identifier, then check selection in the folder view."""
    import ctypes,pythoncom,win32com.client
    initialized=False
    try:
        pythoncom.CoInitializeEx(pythoncom.COINIT_APARTMENTTHREADED)
        initialized=True
    except pythoncom.com_error as error:
        if error.hresult!=-2147417850:raise
    try:
        shell=ctypes.WinDLL('shell32')
        item_id=ctypes.c_void_p()
        parse=shell.SHParseDisplayName
        parse.argtypes=[ctypes.c_wchar_p,ctypes.c_void_p,ctypes.POINTER(ctypes.c_void_p),ctypes.c_uint,ctypes.c_void_p]
        if parse(str(p),None,ctypes.byref(item_id),0,None)!=0 or not item_id.value:
            raise ValueError('Windows 无法定位此文件')
        try:
            if shell.SHOpenFolderAndSelectItems(item_id,0,None,0)!=0:
                raise ValueError('资源管理器未能选中文件，请重试')
        finally:
            ctypes.windll.ole32.CoTaskMemFree(item_id)
        desktop=win32com.client.Dispatch('Shell.Application')
        for _ in range(20):
            time.sleep(.15)
            for window in desktop.Windows():
                try:
                    doc=window.Document
                    if Path(doc.Folder.Self.Path)!=p.parent:continue
                    entry=doc.Folder.ParseName(p.name)
                    if entry is None:continue
                    # SELECT | DESELECTOTHERS | ENSUREVISIBLE | FOCUSED
                    doc.SelectItem(entry,29)
                    if any(Path(x.Path)==p for x in doc.SelectedItems()):return True
                except Exception:continue
        return False
    finally:
        if initialized:pythoncom.CoUninitialize()


def main():
    global ENGINE
    port=int(os.environ.get('ALBUM_PORT','18764'))
    class Server(ThreadingHTTPServer):
        request_queue_size=64
        allow_reuse_address=False
    try: server=Server(('127.0.0.1',port),Handler)
    except OSError:
        if '--no-browser' not in sys.argv: webbrowser.open(f'http://127.0.0.1:{port}')
        return
    threading.Thread(target=supervise,args=(server,),daemon=True).start()
    threading.Thread(target=scan,daemon=True).start()
    if '--no-browser' not in sys.argv: webbrowser.open(f'http://127.0.0.1:{port}')
    try:server.serve_forever()
    finally:
        with LOCK:
            for child in [people.proc,*TRANSCODERS]:
                if child and child.poll() is None:
                    child.terminate()
                    child.wait(timeout=5)
        if 'phone_control' in sys.modules:sys.modules['phone_control'].hub.stop()
        server.server_close()

if __name__=='__main__': main()
