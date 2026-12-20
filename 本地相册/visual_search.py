import io, os, sys, sqlite3, threading, traceback, time
from pathlib import Path
from contextlib import closing

HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE/'数据'/'搜索依赖'))
if os.name=='nt':
    import ctypes
    dlls=[ctypes.WinDLL(str(Path(os.environ['SystemRoot'])/'System32'/f)) for f in ('vcruntime140.dll','vcruntime140_1.dll','msvcp140.dll')]
from PIL import Image, ImageOps
from pillow_heif import register_heif_opener
register_heif_opener()
DATA=Path(os.environ.get('ALBUM_DATA', HERE/'数据')).resolve()
DIR=DATA/'画面搜索'
DB=DIR/'clip-v1.sqlite'
def preview(p):
    import rawpy
    with rawpy.imread(str(p)) as raw:
        return raw.extract_thumb().data

def pixels(p):
    import numpy as np
    with Image.open(io.BytesIO(preview(p)) if p.suffix.lower()=='.nef' else p) as im:
        im.draft('RGB',(300,300))
        im=ImageOps.exif_transpose(im).convert('RGB').resize((224,224),Image.Resampling.BICUBIC)
        a=np.asarray(im,dtype='f')/255
        return ((a-[.48145466,.4578275,.40821073])/[.26862954,.26130258,.27577711]).transpose(2,0,1).astype('f')

import re

def intent(text):
    """One inference per query. Only use counts explicitly requested by the user."""
    text=re.sub(r'^(?:请)?(?:帮我)?(?:搜一下|查找|找一下|找出|搜索)(?:一下)?','',text.strip()).strip() or text
    compact=re.sub(r'\s+','',text)
    match=re.fullmatch(r'([二两三四五六七八九2-9])个?人(?:的)?(?:合影|合照|合拍|集体照|合影照)',compact)
    if match:
        number='零一二三四五六七八九'
        s=match[1].replace('两','二')
        n=int(s) if s.isdigit() else number.index(s)
        return ('两' if n==2 else number[n])+'个人的合照',n
    if compact in ('海边','海岸','沙滩','海滩'):
        return compact+'的照片',None
    if compact in ('海边日落','海上日落','海边的日落'):
        return '大海上的日落',None
    return text,None

def rerank_people(results,number):
    # Rerank only a short list. Read summary numbers, never load face templates.
    face_db=DATA/'人物'/'faces.sqlite'
    if not number or not results or not face_db.is_file():return results
    subset=results[:160]
    keys={row[1]:row for row in subset}
    try:
        with closing(sqlite3.connect(face_db.as_uri()+'?mode=ro',uri=True,timeout=0.025)) as db:
            sql="""select a.media_id,size,t,avg(json_extract(f.value,'$.score')),
                   min(json_extract(f.value,'$.box[2]')),max(json_extract(f.value,'$.box[2]'))
                   from (select id as media_id,size,t,faces from files where id in (""" + ','.join('?'*len(keys)) + """)
                   and json_array_length(faces)=?) as a, json_each(a.faces) f
                   group by a.media_id"""
            bonus={}
            for key,size,t,quality,small,large in db.execute(sql,(*keys,number)):
                row=keys[key]
                if row[2:4]!=(size,t) or not large:continue
                source=row[4].lower()
                camera='/dcim/camera/' in '/'+source
                scale=min(1.,(quality or 0)*1.5)*min(1.,2*small/large)
                bonus[key]=(38+30*scale+24*camera)*(0.35 if 'screenshot' in source or '表情包' in source else 1.)
    except (sqlite3.Error,TypeError,ValueError,KeyError):
        return results
    ranked=sorted(enumerate(subset),key=lambda pair:pair[0]-bonus.get(pair[1][1],0))
    return [row for _,row in ranked]+results[len(subset):]

class Search:
    retry_delays=(1, 3, 10)
    idle_poll=10

    def __init__(self):
        self.status={'done':0,'total':0,'failed':0}
        self.lock=threading.Lock()
        self.session=None
        self._tokenizer=None
        self.last_use=0.0
        self.idle_seconds=60
        self.keys={}
        self.wake=threading.Event()
        self.thread=threading.Thread(target=self.worker,daemon=True)
        self.thread.start()

    def update(self,root,items):
        self.root=root
        current={x['path']:(x['id'],x['size'],x['mtime']) for x in items if not x['video']}
        status=self.status
        retry_rows=(status['failed'] and not status.get('error')
                    and status['done']+status['failed']==len(current))
        if current!=self.keys or retry_rows:
            self.keys=current
            self.wake.set()

    # Cache lookups and idle browsing must not instantiate the inference runtime.
    @property
    def tokenizer(self):
        if self._tokenizer is None:
            from tokenizers import Tokenizer
            tok=Tokenizer.from_file(str(DIR/'tokenizer.json'))
            tok.enable_truncation(max_length=52)
            self._tokenizer=tok
        return self._tokenizer

    def model(self):
        if self.session is None:
            import onnxruntime as ort
            opts=ort.SessionOptions()
            opts.intra_op_num_threads=4
            opts.inter_op_num_threads=1
            opts.enable_cpu_mem_arena=False
            opts.enable_mem_pattern=False
            opts.add_session_config_entry('session.intra_op.allow_spinning','0')
            self.session=ort.InferenceSession(str(DIR/'model.onnx'),opts,providers=['CPUExecutionProvider'])
        return self.session

    def _release_idle(self):
        with self.lock:
            if time.monotonic()-self.last_use>=self.idle_seconds:
                self.session=None
                self._tokenizer=None

    def worker(self):
        # An update during a backoff interrupts the wait and starts a fresh batch.
        attempt=0
        delay=None
        while True:
            if self.wake.wait(self.idle_poll if delay is None else delay):
                self.wake.clear()
                attempt=0
            elif delay is None:
                self._release_idle()
                continue
            delay=None
            try:
                with closing(sqlite3.connect(DB,timeout=20)) as db:
                    self.index_batch(db)
            except Exception as exc:
                transient=(isinstance(exc,OSError) and not isinstance(exc,(FileNotFoundError,PermissionError)))
                if isinstance(exc,sqlite3.OperationalError):
                    transient=(getattr(exc,'sqlite_errorcode',0) & 255) in (
                        sqlite3.SQLITE_BUSY,sqlite3.SQLITE_LOCKED,sqlite3.SQLITE_IOERR)
                if transient and attempt<len(self.retry_delays):
                    delay=self.retry_delays[attempt]
                    attempt+=1
                    message=f'画面索引暂时不可用，{delay} 秒后重试（{attempt}/{len(self.retry_delays)}）'
                else:
                    message='画面索引已暂停，请检查本地搜索组件后重新扫描'
                self.status=dict(self.status,error=message,reason=type(exc).__name__,
                                 paused=delay is None,retries=attempt)
                try:
                    (DIR/'错误.log').write_text(traceback.format_exc(),encoding='utf8',errors='replace')
                except OSError:
                    pass  # The search directory itself may be inaccessible.

    def index_batch(self,db):
        db.execute('create table if not exists photos(path text primary key,size integer,mtime real,vec blob)')
        keys=self.keys
        cached={p:(s,t) for p,s,t in db.execute('select path,size,mtime from photos')}
        with db:
            db.executemany('delete from photos where path=?',[(p,) for p in cached if p not in keys])
        todo=[p for p,k in keys.items() if cached.get(p)!=k[1:]]
        done=len(keys)-len(todo)
        failed=0
        self.status=dict(done=done,total=len(keys),failed=0)
        for start in range(0,len(todo),4):
            if self.wake.is_set(): break
            names=[]; batch=[]
            for path in todo[start:start+4]:
                try:
                    batch.append(pixels(self.root/path))
                    names.append(path)
                except (MemoryError,ImportError):
                    raise
                except Exception:
                    # A decoder may raise a format-specific error on a single file.
                    failed+=1
            if names:
                import numpy as np
                vec=self.infer(np.stack(batch),[101,102],'image_embeds')
                with db:
                    db.executemany('insert or replace into photos values(?,?,?,?)',[(p,*keys[p][1:],v.tobytes()) for p,v in zip(names,vec)])
                done+=len(names)
            self.status=dict(done=done,total=len(keys),failed=failed)

    def infer(self,images,ids,output):
        import numpy as np
        with self.lock:
            try:return self.model().run([output],dict(input_ids=np.array([ids],dtype=np.int64),attention_mask=np.ones((1,len(ids)),dtype=np.int64),pixel_values=images))[0]
            finally:self.last_use=time.monotonic()

    def query(self,text):
        import numpy as np
        if not self.status['done']: raise ValueError(self.status.get('error','正在准备画面索引，请稍后再搜'))
        text,number=intent(text[:150])
        ids=self.tokenizer.encode(text).ids
        q=self.infer(np.zeros((1,3,224,224),dtype='f'),ids,'text_embeds')[0]
        keys=self.keys
        with closing(sqlite3.connect(DB)) as db:
            if not number:
                scores=[(float(np.frombuffer(v,dtype='f')@q),keys[p][0]) for p,s,t,v in db.execute('select * from photos') if p in keys and keys[p][1:]==(s,t)]
                scores.sort(reverse=True)
                return [k for score,k in scores]
            scores=[(float(np.frombuffer(v,dtype='f')@q),keys[p][0],s,t,p) for p,s,t,v in db.execute('select * from photos') if p in keys and keys[p][1:]==(s,t)]
        scores.sort(reverse=True)
        return [r[1] for r in rerank_people(scores,number)]

