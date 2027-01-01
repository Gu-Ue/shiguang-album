import hashlib, json, mimetypes, os, re, secrets, shutil, subprocess, sys, threading, time, urllib.parse, webbrowser
from pathlib import Path
from datetime import datetime
from http.server import ThreadingHTTPServer, BaseHTTPRequestHandler
import visual_search, io, stat, people, places
from PIL import Image, ImageOps
from types import SimpleNamespace
import album_batch, catalog
import file_versions as fv
import scenery_saved

def document_ids():
    try: flags=json.loads((DATA/'证件保护.json').read_text('utf8'))
    except (OSError,ValueError):flags={}
    if not isinstance(flags,dict):flags={}
    empty={}
    return [k for k,x in INDEX.items() if catalog.is_document(flags,x,x.get('notes',empty))]

APP = Path(__file__).resolve().parent
ROOT = Path(os.environ.get('ALBUM_ROOT', str(APP.parent))).resolve()
DATA = Path(os.environ.get('ALBUM_DATA', str(APP / '数据'))).resolve()
DATA.mkdir(exist_ok=True)
(DATA / '缩略图').mkdir(exist_ok=True)
TRASH = DATA / '回收站'
TRASH.mkdir(exist_ok=True)
PHONE_MOVIES = {'.3gp','.3gpp','.3g2','.3gp2','.3gpp2'}
VIDEOS = PHONE_MOVIES | {'.mp4','.mov','.mkv','.avi','.m4v','.webm','.mpg','.mpeg','.ts'}
JPEG_EXTS = {'.jpg','.jpeg','.jpe','.jfif'}
TIFF_EXTS = {'.tif','.tiff'}
EXTS = VIDEOS | JPEG_EXTS | TIFF_EXTS | {'.nef','.png','.webp','.gif','.bmp','.heic','.heif','.dng'}
LOCK = threading.RLock()
THUMBS = threading.Semaphore(3)
TOKEN = secrets.token_urlsafe(32)
INDEX = {}
FAVORITE_KEYS = {}
READY = False
SCANNING = False

GUIDE_MOVIE = APP / '使用教程' / '时光相册新版演示.mp4'

def guide_available():
    try:
        return GUIDE_MOVIE.is_file() and GUIDE_MOVIE.resolve(strict=True) == GUIDE_MOVIE
    except (OSError, RuntimeError):
        return False

def play_guide():
    # The only playable target is the bundled tutorial. Never accept a client path.
    if not guide_available():
        raise ValueError('未找到演示视频，请检查相册程序下的「使用教程」文件夹')
    try:
        os.startfile(str(GUIDE_MOVIE))
    except (AttributeError, OSError):
        raise ValueError('无法打开默认播放器，请手动播放「使用教程」里的 MP4 文件')
    return {'ok': True}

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

def keep_backend(standby, mobile):
    # sys.modules contains modules even while another thread is importing them.
    # Wait for initialization on a later tick, outside the catalog lock.
    module = sys.modules.get("phone_control")
    if READY and module is None and (standby.folder() / "standby-request.json").is_file():
        import phone_control as module
    hub = getattr(module, "hub", None)
    if module is not None and hub is None:
        return True
    if hub is not None and READY and hub.tick(REVISION):
        return True
    with LOCK:
        studio = sys.modules.get("studio")
        if studio is not None:
            tasks = getattr(studio, "task_lock", None)
            jobs = getattr(getattr(studio, "insights", None), "lock", None)
            if tasks is None or jobs is None or tasks.locked() or jobs.locked():
                return True
        if CONNECTED or SCANNING or getattr(sys.modules.get("cross_review"), "phone_active", False):
            return True
        if CLOSED_AT is None:
            if mobile:
                if not (hub and hub.woken) and time.monotonic() - STARTED < standby.GRACE:
                    return True
            elif time.monotonic() - STARTED < 180:
                return True
        elif time.monotonic() - CLOSED_AT < 10:
            return True
        if hub and hub.process is not None:
            return True
        # An authenticated signal can arrive between polling and the idle check.
        return READY and (standby.folder() / "standby-request.json").is_file()


def supervise(server):
    import standby
    mobile = "--mobile" in sys.argv
    next_log = 0
    while True:
        time.sleep(1)
        try:
            if not keep_backend(standby, mobile):
                break
        except Exception as error:
            # Never strand a live HTTP port with no one consuming wake requests.
            # Only retain the last fault type and time, never packets or credentials.
            if time.monotonic() >= next_log:
                next_log = time.monotonic() + 60
                try:
                    standby.save(standby.folder() / "standby-watch.json",
                                 dict(at=int(time.time()), error=type(error).__name__))
                except OSError:
                    pass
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
                if not allowed(sub):continue
                st=sub.lstat()
                if stat.S_ISDIR(st.st_mode) and not getattr(st,'st_file_attributes',0) & (stat.FILE_ATTRIBUTE_REPARSE_POINT|stat.FILE_ATTRIBUTE_HIDDEN|stat.FILE_ATTRIBUTE_SYSTEM):
                    keep.append(name)
            except OSError: continue
        dirs[:]=keep
        if base==ROOT and not (APP/'部署配置.json').is_file(): continue
        for name in files:
            p=base/name
            if name.startswith('.') or p.suffix.lower() not in EXTS: continue
            try:
                st=p.lstat()
                if not stat.S_ISREG(st.st_mode):continue
                if getattr(st,'st_file_attributes',0) & (stat.FILE_ATTRIBUTE_REPARSE_POINT|stat.FILE_ATTRIBUTE_HIDDEN|stat.FILE_ATTRIBUTE_SYSTEM): continue
                yield p,st
            except OSError: continue

def safe_path(rel):
    # ROOT is canonical at startup. Resolve the full candidate on every access
    # and reject redirections, including a root replaced with a junction.
    candidate = ROOT / rel
    p = candidate.resolve()
    if p != candidate or not p.is_relative_to(ROOT) or p == ROOT or not allowed(p) or ":" in rel:
        raise ValueError('无效的文件路径')
    return p

def movie_boxes(f,start,stop):
    for _ in range(4096):
        if start+8>stop:return
        f.seek(start)
        n=int.from_bytes(f.read(4),'big');kind=f.read(4)
        if n==1:n=int.from_bytes(f.read(8),'big')
        elif n==0:n=stop-start
        if start+n<f.tell() or start+n>stop:return
        yield kind,f.tell(),start+n
        start+=n

def movie_dimensions(path):
    """MP4 track dimensions are 16.16 fixed point. Skip audio and media payloads."""
    with path.open('rb') as f:
        for atom,a,b in movie_boxes(f,0,path.stat().st_size):
            if atom!=b'moov':continue
            for kind,i,j in movie_boxes(f,a,b):
                if kind!=b'trak':continue
                for key,x,y in movie_boxes(f,i,j):
                    if key!=b'tkhd':continue
                    f.seek(x)
                    matrix=x+(52 if f.read(1)==b'\x01' else 40)
                    if matrix+44>y:continue
                    f.seek(matrix)
                    data=f.read(44)
                    w,h=int.from_bytes(data[36:38],'big'),int.from_bytes(data[40:42],'big')
                    if w and h:
                        a11=int.from_bytes(data[:4],'big',signed=True)
                        a12=int.from_bytes(data[4:8],'big',signed=True)
                        return (h,w) if abs(a12)>abs(a11) else (w,h)
    return 0,0

def oriented_size(im,exif):
    return im.size[::-1] if exif.get(274) in (5,6,7,8) else im.size

def media_dimensions(path,video):
    try:
        if video:return movie_dimensions(path)
        with Image.open(io.BytesIO(visual_search.preview(path)) if path.suffix.lower()=='.nef' else path) as im:
            return oriented_size(im,im.getexif())
    except Exception:
        # The media item remains browsable even without a readable header.
        return 0,0

def movie_length(path):
    """Read MP4 / QuickTime movie header, skipping payloads without decoding."""
    try:
        with path.open('rb') as f:
            for atom,a,b in movie_boxes(f,0,path.stat().st_size):
                if atom!=b'moov':continue
                for kind,i,j in movie_boxes(f,a,b):
                    if kind!=b'mvhd':continue
                    f.seek(i)
                    v=f.read(1);width=8 if v==bytes([1]) else 4
                    f.seek(i+4+2*width)
                    rate=int.from_bytes(f.read(4),'big')
                    units=int.from_bytes(f.read(width),'big')
                    if rate and 0<units/rate<864000:return max(1,round(units/rate))
    except OSError:pass
    return 0

def fill_dimensions(pending):
    """Read legacy headers outside the startup path. Publish one layout change."""
    global REVISION
    sizes={}
    for key,stamp,rel,video in pending:
        if SCANNING:return  # The new scan handles any remaining entries.
        try:
            path=safe_path(rel)
            fv.check(path,key,stamp)
            width,height=media_dimensions(path,video)
            fv.check(path,key,stamp)
        except (OSError,ValueError):
            continue
        sizes[key]=(width,height,stamp,rel)
    with LOCK:
        if SCANNING:return
        updates={}
        with catalog.connect(DATA) as db:
            for key,(width,height,stamp,rel) in sizes.items():
                row=INDEX.get(key)
                if not row or row['version']!=stamp or row['path']!=rel:continue
                if 'width' in row and 'height' in row:continue
                changed=db.execute("""UPDATE media SET info=json_set(info,'$.width',?,'$.height',?)
                    WHERE active=1 AND id=? AND path=? AND json_extract(info,'$.version')=?""",
                    (width,height,key,rel,stamp))
                if changed.rowcount:
                    updates[key]=dict(row,width=width,height=height)
        if updates:
            INDEX.update(updates)
            REVISION+=1
            save_json(DATA / '索引.json',INDEX)

def scan(resume_search=False,*,startup=False):
    global INDEX, READY, SCANNING, REVISION, LAST_SCAN, FAVORITE_KEYS
    with LOCK:
        if SCANNING: return
        SCANNING = True
    try:
        pending=[]
        old=catalog.prior(DATA)
        new, favorites, signatures = {}, {}, {}
        for p,st,rel,key,sig,digest,cached in catalog.identify(DATA,ROOT,media_files(),old):
            stamp = fv.version(key, st)
            signatures[key]=sig
            if stamp:
                favorites[key]=(cached or {}).get('favoriteKey') or (
                    fv.token('favorite-v1',st.st_dev,st.st_ino,st.st_size,st.st_mtime_ns,st.st_ctime_ns)
                    if cached else fv.token('favorite-v2',key))
            extra=dict(sha256=digest, favoriteKey=favorites.get(key,''), stableTag=(catalog.tag(cached)
                if cached else catalog.legacy_tag(dict(id=key,mtime=st.st_mtime,size=st.st_size))))
            if cached and cached.get('version')!=stamp and digest and cached.get('sha256')==digest:
                extra['priorVersions']=list(dict.fromkeys(cached.get('priorVersions',[])+[cached.get('version')]))
            elif cached and cached.get('priorVersions'):extra['priorVersions']=cached['priorVersions']
            if cached and not cached.get('heifChecked') and p.suffix.lower() in ('.png','.heic','.heif'): cached=None
            if cached and cached.get('size') == st.st_size and cached.get('mtime') == st.st_mtime:
                if 'width' not in cached or 'height' not in cached or cached.get('version')!=stamp:
                    if startup and stamp and cached.get('version')==stamp:
                        pending.append((key,stamp,rel,cached['video']))
                    else:
                        extra['width'],extra['height']=media_dimensions(p,cached['video'])
                new[key] = dict(cached,version=stamp,path=rel,name=p.name,album=rel.rsplit('/',1)[0] if '/' in rel else '图库根目录',**extra)
                continue
            date = datetime.fromtimestamp(st.st_mtime).strftime('%Y-%m-%d %H:%M:%S')
            source = '文件修改时间'
            video = p.suffix.lower() in VIDEOS
            width,height=media_dimensions(p,True) if video else (0,0)
            if not video:
                try:
                    with Image.open(io.BytesIO(visual_search.preview(p)) if p.suffix.lower()=='.nef' else p) as im:
                        ex = im.getexif()
                        width,height=oriented_size(im,ex)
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
            new[key] = dict(id=key, version=stamp, name=p.name, path=rel, album=p.parent.relative_to(ROOT).as_posix() if p.parent!=ROOT else '图库根目录', size=st.st_size, mtime=st.st_mtime, date=date, dateSource=source, video=video, width=width, height=height, heifChecked=True,**extra)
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
            catalog.publish(DATA,new,signatures)
            if ROOT==APP.parent and DATA==APP/'数据':people.refresh_hidden(new)
            new=catalog.effective(DATA,new,owned=True)
            INDEX = new
            FAVORITE_KEYS = favorites
            if previous!=new or not (DATA/'索引.json').exists():save_json(DATA / '索引.json', INDEX)
            if ENGINE:
                ENGINE.update(ROOT,new.values())
                if resume_search and ENGINE.status.get('paused'):
                    ENGINE.wake.set()
                try: people.refresh(new)
                except Exception as e: (DATA/'人物'/'刷新异常.log').write_text(str(e),encoding='utf8')
            if not READY or previous!=new: REVISION+=1
            LAST_SCAN=time.monotonic()
            READY = True
    finally:
        SCANNING = False
    if pending:fill_dimensions(pending)

def item(key):
    with LOCK:
        if key not in INDEX: raise ValueError('文件不存在，请刷新相册')
        return INDEX[key].copy()

def read_favorites():
    try:
        stored = json.loads((DATA/'个人收藏.json').read_text('utf8'))
    except FileNotFoundError:
        return set()
    if not isinstance(stored, list) or not all(isinstance(t, str) and fv.VALID.fullmatch(t) for t in stored):
        raise ValueError('个人收藏记录异常，未覆盖原记录')
    return set(stored)


def favorite_ids():
    try:
        stored = read_favorites()
    except (OSError, ValueError):
        return []
    return [k for k in INDEX if FAVORITE_KEYS.get(k) in stored] if stored else []


def set_favorites(body):
    global REVISION
    ids = album_batch.keys(body)
    expected = fv.require_versions(body, ids)
    value = body.get('value')
    if type(value) is not bool:
        raise ValueError('请选择收藏或取消收藏')
    with LOCK:
        if SCANNING or not READY:
            raise fv.Conflict(ids, ids, reason='正在扫描，请稍后再收藏')
        invalid = []
        for key in ids:
            row = INDEX.get(key)
            if not row or key not in FAVORITE_KEYS or row.get('version') != expected[key]:
                invalid.append(key)
                continue
            try:
                fv.check(safe_path(row['path']), key, expected[key])
            except (OSError, ValueError):
                invalid.append(key)
        if invalid:
            raise fv.Conflict(invalid, ids)
        stored = read_favorites()
        chosen = {FAVORITE_KEYS[k] for k in ids}
        updated = stored | chosen if value else stored - chosen
        previous = REVISION
        if updated != stored:
            save_json(DATA/'个人收藏.json', sorted(updated))
            REVISION += 1
        return dict(ids=ids, value=value, previous=previous, revision=REVISION)


def similar(key,stamp):
    with LOCK:
        row=item(key)
        items=INDEX.copy()
    if not stamp or row.get('version')!=stamp or row['video']:
        raise ValueError('请选择当前版本的照片，必要时请重新扫描并同步')
    fv.check(safe_path(row['path']),key,stamp)
    return visual_search.similar_photos(items,key,stamp)

def media_type(p):
    ext=p.suffix.lower()
    if ext in JPEG_EXTS:return 'image/jpeg'
    if ext in PHONE_MOVIES:return 'video/3gpp2' if ext in {'.3g2','.3gp2','.3gpp2'} else 'video/3gpp'
    return mimetypes.guess_type(p.name)[0] or 'application/octet-stream'

def movie_tool():
    # Isolated Windows profiles may not have the per-user Python package.
    try:
        import imageio_ffmpeg
        return imageio_ffmpeg.get_ffmpeg_exe()
    except (ImportError, RuntimeError, OSError) as exc:
        native = APP / '原生端' / 'ffmpeg.exe'
        if native.is_file():
            return str(native)
        raise ValueError('缺少视频处理组件，请修复安装') from exc


def movie_input(p):
    # Old phone files use the MOV demuxer, including when the extension is an alias.
    if p.suffix.lower() in PHONE_MOVIES:
        return ['-protocol_whitelist','file','-f','mov','-threads','2','-i',str(p)]
    return ['-i',str(p)]

def write_thumbnail(p, video, out, *, edge=480, quality=82, raw_preview=False):
    if video:
        result=subprocess.run([movie_tool(), '-loglevel', 'error', '-ss', '0', *movie_input(p), '-frames:v', '1', '-vf', 'scale=480:480:force_original_aspect_ratio=decrease', '-y', str(out)], timeout=25, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, creationflags=0x08000000 if os.name == 'nt' else 0)
        if result.returncode or not out.is_file() or not out.stat().st_size:
            raise ValueError('无法生成视频封面')
        return
    with Image.open(io.BytesIO(visual_search.preview(p)) if raw_preview or p.suffix.lower()=='.nef' else p) as im:
        # A square bound commutes with EXIF rotation. Let Pillow draft JPEGs
        # before exif_transpose loads a full-resolution copy into memory.
        if im.format=='JPEG':
            im.thumbnail((edge,edge))
            im = ImageOps.exif_transpose(im)
        else:
            im = ImageOps.exif_transpose(im)
            im.thumbnail((edge,edge))
        if im.mode != 'RGB':
            bg = Image.new('RGB', im.size, '#efefef')
            if im.mode == 'RGBA': bg.paste(im, mask=im.getchannel('A'))
            else: bg.paste(im.convert('RGB'))
            im = bg
        im.save(out, 'JPEG', quality=quality)

def trash_rows():
    # The library no longer contains these ids. Preserve the classification
    # captured at deletion, including when the active index was rebuilt.
    import trash_cleanup as tr
    rows = album_batch.trash_entries(TRASH)
    if not rows:
        return rows
    by_id = {row['trashId']: row for row in rows}
    try:
        flags = json.loads((DATA/'证件保护.json').read_text('utf8'))
    except (OSError, ValueError):
        flags = {}
    for row in rows:
        # A manual classification lives in the deleted row, not in the
        # scanner's fingerprint cache. Legacy entries may have only one.
        notes = row.get('notes') or {}
        row['document'] = (
            row.get('category') == '证件'
            or not isinstance(notes, dict)
            or notes.get('category') == '证件'
            or (isinstance(flags, dict) and flags.get(catalog.tag(row)) == 1)
        )
    marks = DATA/'已删除指纹'
    if marks.is_dir() and marks.resolve() == marks:
        for mark in marks.glob('*.skip'):
            rid = mark.stem.rsplit('.', 1)[-1]
            if rid not in by_id or by_id[rid]['document']:
                continue
            try:
                if tr.ordinary(mark) and mark.stat().st_size:
                    by_id[rid]['document'] = json.loads(mark.read_text('utf8')).get('doc') == 1
            except (OSError, ValueError, AttributeError):
                by_id[rid]['document'] = True
    return rows


def trash_preview(rid, expected, large):
    # Never use the recorded source path for I/O or leave a copy in the
    # library's thumbnail directory after a restore or the 30-day expiry.
    with (FIT_SLOTS if large else THUMBS):
        row, stamp, ticket = album_batch.trash_item(TRASH, rid)
        if ticket != expected:
            raise ValueError('回收站记录已变化，请刷新')
        src = TRASH/rid/'原文件'
        edge = 2560 if large else 240
        with fv.Pin(src, row['id'], stamp, modify=False) as pin:
            pin.verify()
            suffix = Path(row['name']).suffix.lower()
            if row.get('video') or suffix in VIDEOS:
                fmt = ['-f', 'mov'] if suffix in PHONE_MOVIES else []
                edge = min(edge, 1600)
                command = [movie_tool(), '-nostdin', '-v', 'error',
                           '-protocol_whitelist', 'file', *fmt, '-threads', '2', '-i', str(src),
                           '-frames:v', '1', '-vf', f'scale={edge}:{edge}:force_original_aspect_ratio=decrease',
                           '-f', 'image2pipe', '-vcodec', 'mjpeg', '-q:v', '3', 'pipe:1']
                data = subprocess.check_output(command, timeout=15, stderr=subprocess.DEVNULL,
                                               creationflags=0x08000000)
                if not data:
                    raise ValueError('无法生成视频封面')
            else:
                with io.BytesIO() as buf:
                    write_thumbnail(src, False, buf, edge=edge, quality=94 if large else 83,
                                    raw_preview=suffix == '.nef')
                    data = buf.getvalue()
            pin.verify()
            if album_batch.trash_item(TRASH, rid)[2] != ticket:
                raise ValueError('回收站记录已变化，请刷新')
            return data


def checked_item(key, expected=None):
    it = item(key)
    if expected is not None and expected != it.get('version'):
        raise ValueError('文件版本已变化，请刷新相册')
    p = safe_path(it['path'])
    fv.check(p, key, it.get('version'))
    return it, p

def thumbnail(key, expected=None):
    it = item(key)
    stamp = it.get('version')
    if expected is not None and expected != stamp:
        raise ValueError('文件版本已变化，请刷新相册')
    out = DATA / '缩略图' / fv.thumb_name(key, stamp)
    p = safe_path(it['path'])
    # Validate warm hits against an opened source, without decoding or hashing it.
    with fv.Pin(p, key, stamp, modify=False):
        try:
            fv.check_cache(out)  # A single lstat tests presence and cache integrity.
        except FileNotFoundError:
            pass
        else:
            return out
    with THUMBS, fv.Pin(p, key, stamp, modify=False) as guard:
        if out.is_file():
            fv.check_cache(out)
            return out
        # The final name is shared with the phone bridge and review previews.
        # Never publish a partial file, even on a timeout or concurrent read.
        temp = out.with_name('.'+secrets.token_hex(16)+'.jpg')
        try:
            write_thumbnail(p,it['video'],temp)
            guard.verify()
            try:
                temp.rename(out)
            except FileExistsError:
                # Another producer published a complete preview on Windows.
                fv.check_cache(out)
        finally:
            temp.unlink(missing_ok=True)
    return out

FIT_SLOTS = threading.Semaphore(2)

def display_jpeg(p, bounds=None):
    with FIT_SLOTS, Image.open(p) as im, io.BytesIO() as out:
        photo=ImageOps.exif_transpose(im)
        if bounds:photo.thumbnail(bounds)
        photo.convert('RGB').save(out,format='JPEG',quality=94)
        return out.getvalue()

def fit_jpeg(p, width, height):
    if p.suffix.lower() in TIFF_EXTS:return display_jpeg(p,(width,height))
    # Only shrink at the JPEG decoder's native ratios. No persistent copies.
    if p.suffix.lower() not in JPEG_EXTS: return None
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
        self.send_header('Content-Type',mime or media_type(p))
        self.send_header('Accept-Ranges','bytes')
        self.send_header('Content-Length',str(max(0,end-start+1)))
        if range_header: self.send_header('Content-Range',f'bytes {start}-{end}/{size}')
        self.send_header('Cache-Control','private, no-cache' if '缩略图' in p.parts else 'no-cache')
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
        args=[movie_tool(),'-loglevel','error',*movie_input(p),'-map','0:v:0','-map','0:a:0?',
              '-vf','scale=min(1280\\,iw):min(1280\\,ih):force_original_aspect_ratio=decrease:force_divisible_by=2:flags=fast_bilinear,fps=30','-c:v','libx264','-threads','4','-preset','ultrafast','-pix_fmt','yuv420p',
              '-c:a','aac','-movflags','frag_keyframe+empty_moov+default_base_moof','-g','15','-f','mp4','pipe:1']
        if not webm and p.suffix.lower() in PHONE_MOVIES:
            audio=args.index('-movflags')
            args[audio:audio]=['-ar','44100','-ac','2']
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
            address=urllib.parse.urlparse(self.path)
            path=address.path
            expected=urllib.parse.parse_qs(address.query,keep_blank_values=True).get('v',[None])[0]
            if path == '/api/session':return self.page_connection()
            if path=='/aurora.png':
                return self.serve_file(APP/'手机端/res/drawable-nodpi/aurora.png','image/png')
            if path=='/tools':
                return self.serve_file(APP/'studio.html','text/html; charset=utf-8')
            if path in ('/','/studio'):
                with LOCK:start_search()
                return self.serve_file(APP/'index.html','text/html; charset=utf-8')
            if path == '/api/people':
                if not ENGINE:
                    # Alternate library roots have no people index. Never use
                    # the main library's groups or history for these roots.
                    return self.send_json(dict(groups=[], recent=[], canUndo=False,
                                               done=0, total=0, failed=0, available=False))
                return self.send_json(people.desktop_groups(INDEX.copy()))
            if path == '/api/status':
                if not SCANNING and time.monotonic()-LAST_SCAN>45:
                    threading.Thread(target=scan,daemon=True).start()
                module=sys.modules.get('phone_control')
                hub=getattr(module,"hub",None)
                connected=bool(hub and (hub.state or hub.process))
                return self.send_json(dict(revision=REVISION,scanning=SCANNING,visual=ENGINE.status if ENGINE else {},phone=connected))
            if path == '/api/backup-status':
                import 相册备份
                status=DATA/'U盘备份'/'状态.json'
                try:
                    d=json.loads(status.read_text('utf8'))
                    modified=status.stat().st_mtime
                    d['interrupted']=d['phase']!='complete' and time.time()-modified>180
                    d['updated']=datetime.fromtimestamp(modified).strftime('%Y-%m-%d %H:%M')
                except (OSError,ValueError,KeyError,TypeError):d={}
                d['drive']=相册备份.drive_state() if DATA==APP/'数据' else 'unregistered'
                with LOCK:d['pending']=catalog.pending_count(DATA,INDEX) if READY else None
                return self.send_json(d)
            if path == '/api/library':
                args=urllib.parse.parse_qs(address.query)
                with LOCK:
                    if 'revision' in args and int(args['revision'][0])!=REVISION:
                        return self.send_json(dict(error='目录已更新，请刷新'),409)
                    offset=max(0,int(args.get('offset',['0'])[0]))
                    limit=min(2000,max(1,int(args['limit'][0]))) if 'limit' in args else len(INDEX)
                    import itertools
                    page=list(itertools.islice(INDEX.values(),offset,offset+limit))
                    result=dict(revision=REVISION,ready=READY,scanning=SCANNING,total=len(INDEX),
                                items=[{k:v for k,v in x.items() if k not in ('priorVersions','favoriteKey','sha256','stableTag')} for x in page])
                    if not offset:result.update(token=TOKEN,enhanced=scenery_saved.index(SimpleNamespace(DATA=DATA,INDEX=INDEX)),sceneryModel=(DATA/'models'/'realesr-general-x4v3.pth').is_file(),documents=document_ids(),favorites=favorite_ids(),guideVideo=guide_available(),root=str(ROOT),missing=__import__("insights").check(DATA))
                return self.send_json(result)
            if path == '/api/trash':
                return self.send_json(trash_rows())
            trashed = re.fullmatch(r'/(thumb/trash-|trash-preview/)([0-9a-f]{32})', path)
            if trashed:
                if self.headers.get('Origin') != f'http://127.0.0.1:{self.server.server_port}':
                    self.send_error(403)
                    return
                data = trash_preview(trashed[2], expected, trashed[1] == 'trash-preview/')
                self.send_response(200)
                self.send_header('Content-Type', 'image/jpeg')
                self.send_header('Cache-Control', 'no-store')
                self.send_header('Content-Length', str(len(data)))
                self.end_headers()
                return self.wfile.write(data)
            enhanced = urllib.parse.parse_qs(address.query, keep_blank_values=True).get("enhanced")
            if enhanced is not None:
                media = re.fullmatch(r"/(thumb|media|compare|fit/[0-9]{3,4}x[0-9]{3,4})/([a-f0-9]{24})", path)
                if not media or len(enhanced) != 1:
                    raise ValueError("无效的增强版请求")
                thumb = media[1] == "thumb"
                saved = scenery_saved.resource(sys.modules[__name__],media[2],expected,enhanced[0],thumb)
                return self.serve_file(saved,"image/jpeg" if thumb else "image/png")
            if path.startswith('/thumb/review-'):
                import cross_review
                return self.serve_file(cross_review.image(TRASH,path[14:],expected),'image/jpeg')
            if path.startswith('/thumb/'): return self.serve_file(thumbnail(path.split('/')[-1],expected),'image/jpeg')
            pair = re.fullmatch(r'/compare/([0-9a-f]{24})', path)
            if pair:
                if not expected: raise ValueError(fv.UPGRADE)
                key = pair[1]
                row, p = checked_item(key, expected)
                if row['video']: raise ValueError('请选择照片进行比较')
                with FIT_SLOTS, io.BytesIO() as buf:
                    write_thumbnail(p, False, buf, edge=3072, quality=95)
                    fv.check(p, key, expected)
                    self.send_response(200)
                    self.send_header('Content-Type','image/jpeg')
                    self.send_header('Cache-Control','no-store')
                    self.send_header('Content-Length',str(buf.tell()))
                    self.end_headers()
                    self.wfile.write(buf.getbuffer())
                return
            fit=re.fullmatch(r'/fit/([0-9]{3,4})x([0-9]{3,4})/([a-f0-9]{24})',path)
            if fit:
                it,p=checked_item(fit[3],expected)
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
                it,p=checked_item(path.split('/')[-1],expected)
                if path.startswith(('/play/','/webm/')) and it['video']: return self.compatible_video(p,path.startswith('/webm/'))
                convert=False
                if not it['video']:
                    with p.open('rb') as f:
                        convert=p.suffix.lower() in TIFF_EXTS or f.read(12)[4:12] in (b'ftypheic',b'ftypheix',b'ftypmif1',b'ftyphevc')
                if p.suffix.lower()=='.nef' or convert:
                    if convert:
                        blob=display_jpeg(p)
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
            if self.path=='/api/assistant-mcp':
                if self.headers.get('Origin') or self.headers.get('Transfer-Encoding') or self.client_address[0]!='127.0.0.1':
                    return self.send_json({},403)
                size=int(self.headers.get('Content-Length',0))
                from assistant_mcp import MAX_RPC
                if not 0<size<=MAX_RPC:return self.send_json({},400)
                try:
                    grant=sys.modules[__name__]._assistant.grant
                    answer=grant.exchange(json.loads(self.rfile.read(size)))
                except Exception:
                    return self.send_json({},403)
                return self.send_json(answer)
            if self.headers.get('X-Album-Token') != TOKEN:
                # Windows can reset a socket closed with an unread request body.
                # Reject first. Discard only a small, bounded body, without parsing it.
                self.close_connection=True
                self.send_json({'error':'请刷新页面后重试'},400)
                try:
                    size=int(self.headers.get('Content-Length',0))
                    if 0<size<=65536 and not self.headers.get('Transfer-Encoding'):
                        end=time.monotonic()+.25
                        while size and (left:=end-time.monotonic())>0:
                            self.connection.settimeout(left)
                            chunk=self.rfile.read1(size)
                            if not chunk:break
                            size-=len(chunk)
                except (OSError,ValueError):
                    pass
                return
            if self.headers.get('Origin') not in (None, f'http://127.0.0.1:{self.server.server_port}'): raise ValueError('无效来源')
            length=int(self.headers.get('Content-Length',0))
            if length>8_000_000: raise ValueError('请求过大')
            body=json.loads(self.rfile.read(length) or b'{}')
            if self.path=='/api/assistant':
                import assistant_desk
                return self.send_json(assistant_desk.handle(sys.modules[__name__],body))
            if self.path=='/api/scenery-change':
                try:
                    result=scenery_saved.change(sys.modules[__name__],body)
                except OSError:
                    raise ValueError("文件不可用，请检查增强版本目录及磁盘空间") from None
                return self.send_json(result)
            if self.path=='/api/scenery-preview':
                import scenery_preview
                return scenery_preview.serve(sys.modules[__name__],self,body)
            if self.path=='/api/studio':
                import studio
                with LOCK:
                    if not READY or SCANNING and body.get('action') not in ('status','overview'):
                        raise ValueError('正在扫描，请稍候')
                    result=studio.handle(sys.modules[__name__],body)
                    if body.get('client')=='native':
                        result=dict(result,operation=body.get('action',''))
                return self.send_json(result)
            if self.path=='/api/guide-video':
                return self.send_json(play_guide())
            if self.path=='/api/cross-review':
                if ROOT!=APP.parent or DATA!=APP/'数据' or not READY:raise ValueError('请先打开正式相册并等待扫描完成')
                import cross_review
                return self.send_json(cross_review.handle(TRASH,body))
            if self.path=='/api/usb-status':
                from import_checks import usb_status
                if body.get('action','status')!='status':
                    import phone_control, cross_review
                    with phone_control.LOCK:
                        hub=phone_control.hub
                        if hub.process or hub.usb_port or cross_review.phone_active:
                            raise ValueError('请先结束当前数据线任务')
                        return self.send_json(usb_status(body))
                return self.send_json(usb_status(body))
            if self.path=='/api/phone':
                if ROOT!=APP.parent or not READY:raise ValueError('相册尚未就绪')
                from phone_control import hub
                hub.search_engine=ENGINE
                return self.send_json(hub.handle(body,REVISION))
            if self.path=='/api/native':
                key=body.get('id','')
                if ROOT!=APP.parent or not re.fullmatch('[a-f0-9]{24}',key):raise ValueError('请选择视频')
                row,_=checked_item(key,body.get('version'))
                if not row['video']:raise ValueError('请选择视频')
                exe=next((APP/'原生端'/name for name in ('shiguang.exe','时光相册原生版.exe')
                          if (APP/'原生端'/name).is_file()),None)
                if not exe:raise ValueError('请先安装原生播放器')
                data={k:row[k] for k in ('id','path','name','size','video','version')}
                data['root']=str(ROOT)
                player=subprocess.Popen([str(exe),'--player'],stdin=subprocess.PIPE,creationflags=0x08000000)
                with player.stdin as stream:
                    stream.write(json.dumps(data,ensure_ascii=False).encode('utf8'))
                threading.Thread(target=player.wait,daemon=True).start()
                return self.send_json({'ok':True})
            if self.path == '/api/reveal':
                p=safe_path(item(body.get('id'))['path'])
                if not p.is_file(): raise ValueError('文件已移动，请刷新相册')
                return self.send_json({'ok':True,'selected':reveal_file(p)})
            if self.path in ('/api/person-sample','/api/person-name','/api/person-correct'):
                if not ENGINE:
                    if not body.get('versions') and not body.get('peopleVersion'):raise ValueError(fv.UPGRADE)
                    raise ValueError('人物功能未就绪')
                with LOCK:
                    if SCANNING:
                        ids=body.get('ids') or [body.get('id')]
                        raise fv.Conflict(ids,ids,reason='正在扫描，暂时无法确认版本')
                    with people.lock:
                        result=person_change(self.path,body)
                return self.send_json(result)
            if self.path == '/api/favorites':
                return self.send_json(set_favorites(body))
            if self.path == '/api/similar':
                return self.send_json(similar(body.get('id'),body.get('version')))
            if self.path == '/api/visual':
                if not ENGINE: raise ValueError('画面搜索未启用')
                if "reference" in body:
                    import assistant_desk, assistant_mcp, base64
                    value=body["reference"]
                    if not isinstance(value,str) or len(value)>600005 or not value.startswith("clip:"):
                        raise ValueError("参考图片无效")
                    chat=assistant_desk.fresh()
                    server=assistant_mcp.Server(sys.modules[__name__],chat,threading.Event())
                    server.start()
                    result=server.tool("search_by_image",dict(image_base64=base64.b64encode(bytes.fromhex(value[5:])).decode("ascii")))
                    return self.send_json(dict(ids=[row["id"] for row in chat["rows"]],note=result["说明"],reference=True))
                return self.send_json(ENGINE.query(body['text']))
            if self.path == '/api/rescan':
                threading.Thread(target=scan,kwargs={'resume_search':True},daemon=True).start()
                return self.send_json({'ok':True})
            if self.path == '/api/purge':
                with LOCK:
                    if SCANNING or not READY:
                        raise ValueError('正在扫描，请稍后再试')
                    completed = album_batch.purge(TRASH, body)
                return self.send_json(dict(ok=True, completed=completed))
            if self.path not in ('/api/delete','/api/move','/api/rename','/api/restore'):
                raise ValueError('无效操作')
            with LOCK:
                if SCANNING or not READY:
                    ids=album_batch.keys(body)
                    raise fv.Conflict(ids,ids,reason='正在扫描，暂时无法确认版本')
                try:
                    results=album_batch.run(batch_context(),self.path[5:],body)
                except OSError as e:
                    ids=album_batch.keys(body)
                    raise fv.Conflict(ids,ids,reason='无法锁定相册或回收站') from e
                for key in results:
                    INDEX.pop(key,None)
                REVISION+=1
            try:
                scan()
            except Exception:
                return self.send_json(dict(error=f'已完成 {len(results)} 项，刷新目录失败，请重新扫描。',
                                           completed=results,remaining=[]),409)
            self.send_json({'ok':True,'completed':results})
        except fv.Conflict as e:
            if self.path in ('/api/delete','/api/move','/api/rename','/api/restore') and not SCANNING:
                try:scan()
                except Exception:pass
            self.send_json(e.result,409)
        except Exception as e:
            self.send_json({'error':str(e)},400)

def batch_context():
    return SimpleNamespace(TRASH=TRASH, PHONE=PHONE, safe_path=safe_path, item=item, save_json=save_json)

def person_change(path,body):
    items=INDEX.copy()
    if path=='/api/person-name' or (path=='/api/person-correct' and body.get('undo')):
        # These operations address a group/history revision, not an individual file.
        if not body.get('peopleVersion'):raise ValueError(fv.UPGRADE)
        current=people.list_groups(items)
        if current.get('revision')!=body['peopleVersion']:
            raise ValueError('人物分组已变化，请刷新后重新选择。')
        if path=='/api/person-name':
            name=body.get('name','').strip()
            if len(name)>40:raise ValueError('名字不能超过 40 个字符')
            people.rename(body['id'],name)
            return {'ok':True}
        return people.correct(items,body)
    if path=='/api/person-sample':
        body=dict(body,ids=[body['id']])
    with album_batch.person_files(batch_context(),body):
        if path=='/api/person-sample':
            return people.add_sample(items,body,safe_path(items[body['id']]['path']))
        return people.correct(items,body)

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
    sys.modules.setdefault('app',sys.modules[__name__])
    import insights
    missing=insights.check(DATA)
    if missing:print('部分离线功能暂不可用，请检查 '+ '、'.join(missing))
    port=int(os.environ.get('ALBUM_PORT','18764'))
    class Server(ThreadingHTTPServer):
        request_queue_size=64
        allow_reuse_address=False
    try: server=Server(('127.0.0.1',port),Handler)
    except OSError:
        if '--no-browser' not in sys.argv: webbrowser.open(f'http://127.0.0.1:{port}')
        return
    scenery_saved.startup(sys.modules[__name__])
    threading.Thread(target=supervise,args=(server,),daemon=True).start()
    threading.Thread(target=scan,kwargs={'startup':True},daemon=True).start()
    if '--no-browser' not in sys.argv: webbrowser.open(f'http://127.0.0.1:{port}')
    try:server.serve_forever()
    finally:
        with LOCK:
            for child in [people.proc,*TRANSCODERS]:
                if child and child.poll() is None:
                    child.terminate()
                    child.wait(timeout=5)
        hub=getattr(sys.modules.get("phone_control"),"hub",None)
        if hub is not None:hub.stop()
        server.server_close()

if __name__=='__main__': main()
