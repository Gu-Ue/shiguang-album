from compact import *
from audit import Audit
from documents import hints
import places
import standby
import ssl,secrets,datetime,socket,threading,subprocess,re,psutil,ipaddress
from http.server import ThreadingHTTPServer,BaseHTTPRequestHandler
from cryptography import x509
from cryptography.hazmat.primitives import hashes,serialization
from cryptography.hazmat.primitives.asymmetric import rsa
from cryptography.x509.oid import NameOID
STATE=Path(os.environ['LOCALAPPDATA'])/'ShiguangAlbum'
STATE.mkdir(exist_ok=True)
CERT=STATE/'server.pem'
KEY=STATE/'server.key'
AUTH=STATE/'devices.json'
PORT=18765
TAILSCALE_NET=ipaddress.IPv4Network('100.64.0.0/10')

def overlay_ip(address):
    try:return ipaddress.IPv4Address(address) in TAILSCALE_NET
    except (ValueError,TypeError):return False

def tailscale_adapter(address,name):
    # Shared address space alone does not identify a Tailscale interface.
    return name.strip().casefold()=='tailscale' and overlay_ip(address)

def identity():
    if not CERT.exists() and not KEY.exists():
        key=rsa.generate_private_key(public_exponent=65537,key_size=2048)
        subject=x509.Name([x509.NameAttribute(NameOID.COMMON_NAME,'Shiguang Local Album')])
        now=datetime.datetime.now(datetime.timezone.utc)
        cert=x509.CertificateBuilder().subject_name(subject).issuer_name(subject).public_key(key.public_key()).serial_number(x509.random_serial_number()).not_valid_before(now-datetime.timedelta(days=2)).not_valid_after(now+datetime.timedelta(days=3650)).sign(key,hashes.SHA256())
        KEY.write_bytes(key.private_bytes(serialization.Encoding.PEM,serialization.PrivateFormat.PKCS8,serialization.NoEncryption()))
        CERT.write_bytes(cert.public_bytes(serialization.Encoding.PEM))
    return x509.load_pem_x509_certificate(CERT.read_bytes()).fingerprint(hashes.SHA256()).hex()
def digest(t):return hashlib.sha256(t.encode()).hexdigest()
class State:
    def __init__(self):
        self.lock=threading.Lock()
        self.search_lock=threading.Lock()
        self.engine=None
        self.audit=Audit()
        self.sessions=standby.Sessions()
        self.tokens=json.loads(AUTH.read_text()) if AUTH.exists() else []
        self.renew()
        self.last='尚未连接'
        self.count=0
    def renew(self):
        with self.lock:
            self.code=f'{secrets.randbelow(100000000):08d}'
            self.until=time.time()+300
            self.tries=0
    def pair(self,code):
        with self.lock:
            if time.time()>self.until or self.tries>=8 or not self.code:return None
            self.tries+=1
            if not secrets.compare_digest(self.code,code):return None
            self.code=''
            token=secrets.token_urlsafe(32)
            self.tokens=(self.tokens+[digest(token)])[-8:]
            AUTH.write_text(json.dumps(self.tokens))
            return token
    def forget(self):
        with self.lock:
            self.tokens=[]
            self.sessions.stop()
            AUTH.write_text('[]')
        self.renew()
    def refresh(self):
        load()
        rows=index()
        self.catalog=(rows,{x['tag']:x for x in rows})
        self.count=len(rows)
        if self.engine:self.engine.update(app.ROOT,app.INDEX.values())
    def search(self,text):
        with self.search_lock:
            if self.engine is None:
                self.engine=app.visual_search.Search()
                self.engine.update(app.ROOT,app.INDEX.values())
            for _ in range(100):
                if self.engine.status.get('done'):break
                if self.engine.status.get('error'):raise ValueError('索引异常')
                time.sleep(.1)
            return self.engine.query(text)[:60]
class Server(ThreadingHTTPServer):
    allow_reuse_address=False
    request_queue_size=32
    def __init__(self,addr,state):
        self.state=state
        ctx=ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        ctx.minimum_version=ssl.TLSVersion.TLSv1_2
        ctx.load_cert_chain(CERT,KEY)
        self.ctx=ctx
        super().__init__(addr,Handler)
    def verify_request(self,request,client_address):
        if getattr(getattr(self,'state',None),'temporary',False) and not overlay_ip(self.server_address[0]):return standby.lan(client_address[0])
        return not overlay_ip(self.server_address[0]) or overlay_ip(client_address[0])
    def get_request(self):
        s,a=super().get_request()
        s.settimeout(25)
        return self.ctx.wrap_socket(s,server_side=True,do_handshake_on_connect=False),a
    def handle_error(self,*args):pass
def display_row(tags, value):
    key, sep, ticket = value.partition("~")
    row = catalog_row(tags, key)
    if not row or sep and ("-" not in key or row["video"] or not re.fullmatch(
        r"[0-9a-f]{32}-(?:basic|strong|balanced|archive|denoise)", ticket
    )):
        return None
    return row, ticket


def catalog_row(tags,key):
    tag,sep,stamp=key.partition('-')
    row=tags.get(tag)
    if row and row.get('version') and (not sep or stamp==row['version']):
        return row

CLIP_LIMIT=16*1024*1024
CLIP_SLOT=threading.BoundedSemaphore(1)

def phone_clip(p):
    # A seekable MP4 gives MediaPlayer a duration and a full sample table.
    # Never add the transient stream to the photo library or sync it.
    import imageio_ffmpeg,tempfile
    with tempfile.TemporaryDirectory(prefix='play-',dir=app.DATA) as folder:
        out=Path(folder)/'video.part'
        args=[imageio_ffmpeg.get_ffmpeg_exe(),'-nostdin','-loglevel','error',
              *app.movie_input(p),'-map','0:V:0','-map','0:a:0?','-map_metadata','-1',
              '-vf',r'scale=min(854\,iw):min(854\,ih):force_original_aspect_ratio=decrease:force_divisible_by=2',
              '-c:v','libx264','-profile:v','baseline','-pix_fmt','yuv420p','-preset','veryfast',
              '-threads','2','-crf','21','-force_key_frames','expr:gte(t,n_forced*0.5)',
              '-c:a','aac','-ar','44100','-ac','2','-b:a','96k',
              '-fs',str(CLIP_LIMIT+1),'-movflags','+faststart','-f','mp4',str(out)]
        subprocess.run(args,check=True,timeout=18,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,
                       creationflags=0x08000000 if os.name=='nt' else 0)
        if out.stat().st_size>CLIP_LIMIT:raise OverflowError
        if not app.movie_length(out):raise ValueError('无法读取视频时长')
        return out.read_bytes()

def valid_sync_receipt(result,total):
    # Each catalog entry can contribute at most one new offline preview.
    match=re.fullmatch(r'done/'+str(total)+r'/(0|[1-9][0-9]*)',result)
    return bool(match and len(match[1])<=len(str(total)) and int(match[1])<=total)


class Handler(BaseHTTPRequestHandler):
    def upgrade(self):
        return self.reply(dict(ok=False,error='请升级手机端到 1.9.4 或更高版本后重新核对'),status=426)

    protocol_version='HTTP/1.0'
    def log_message(self,*a):pass
    def reply(self,body=b'',mime='application/json',status=200):
        if isinstance(body,(list,dict)):body=json.dumps(body,ensure_ascii=False,separators=(',',':')).encode()
        self.send_response(status)
        self.send_header('Content-Type',mime)
        self.send_header('Content-Length',str(len(body)))
        self.send_header('Cache-Control','no-store')
        self.end_headers()
        self.wfile.write(body)
    def do_POST(self):
        if self.path=='/assistant':
            import assistant_mobile
            return assistant_mobile.post(self,app)
        if self.path.startswith('/wake/'):
            return self.wake_control()
        if self.path=='/books' or self.path.startswith('/upload/') or self.path.startswith('/sync/') and self.path.endswith(('/marks','/books')):
            import wireless
            return wireless.post(self,app)
        if getattr(self.server.state,'sync_job',None) or self.path!='/pair' or self.headers.get('Origin') or self.headers.get('Content-Length')!='8':
            self.close_connection=True
            return self.reply(status=403)
        token=self.server.state.pair(self.rfile.read(8).decode('ascii'))
        if not token:return self.reply(status=403)
        self.reply({'token':token})
    def wake_control(self):
        import wireless
        st=self.server.state
        local=getattr(self.server,'local_ip','') or self.server.server_address[0]
        if getattr(st,'sync_job',None) or not wireless.headers_ok(self,st):
            return self.reply(status=401)
        if not (standby.lan(local) and standby.lan(self.client_address[0]) or
                overlay_ip(local) and overlay_ip(self.client_address[0]) and self.path in ('/wake/close','/wake/playing')):
            return self.reply(status=403)
        key=digest(self.headers['Authorization'][7:])
        try:
            size=int(self.headers['Content-Length'])
            if not 0<size<=1024:return self.reply(status=400)
            body=json.loads(self.rfile.read(size))
            if not isinstance(body,dict):return self.reply(status=400)
        except (TypeError,ValueError):return self.reply(status=400)
        if key not in st.tokens:return self.reply(status=401)
        sessions=st.sessions
        if self.path=='/wake/close':
            sessions.disconnect(key)
        elif self.path=='/wake/end':
            with sessions.lock:
                if not sessions.permits(key,self.headers.get('X-Album-Lease','')):
                    return self.reply(status=403)
                sessions.cancel(key)
        elif self.path=='/wake/backup':
            with sessions.lock:
                cfg=standby.settings()
                if (standby.status(cfg)!='ready' or cfg.get('host')!=local or
                        standby.identifier(key) not in standby.grants()):
                    return self.reply(status=403)
                lease=sessions.begin(key)
            if not lease:return self.reply(status=409)
            return self.reply(dict(lease=lease,seconds=standby.RECEIVE))
        elif self.path=='/wake/progress':
            if not sessions.progress(key,self.headers.get('X-Album-Lease',''),body.get('bytes')):
                return self.reply(status=403)
        elif self.path=='/wake/playing':
            pos=body.get('position')
            if type(pos)!=int or not sessions.playing(key,body.get('tag'),pos):
                return self.reply(status=409)
        else:return self.reply(status=404)
        return self.reply(dict(ok=True))

    def do_GET(self):
        st=self.server.state
        if self.path.startswith('/share/'):
            item=getattr(st,'shared',None)
            if not item or self.headers.get('Origin') or not secrets.compare_digest(self.path,'/share/'+item[0]) or time.monotonic()>=item[1]:
                return self.reply(status=404)
            import file_versions
            try:
                with file_versions.Pin(item[2],item[0],item[3],modify=False):
                    return app.Handler.serve_file(self,item[2],'application/zip')
            except (ValueError,OSError):return self.reply(status=404)
        auth=self.headers.get('Authorization','')
        if self.headers.get('Origin') or not auth.startswith('Bearer ') or digest(auth[7:]) not in st.tokens:return self.reply(status=401)
        key=digest(auth[7:])
        if self.path.startswith('/app-update/'):
            if getattr(st,'sync_job',None):return self.reply(status=404)
            import app_release
            return app_release.serve(self, RELEASE, identity())
        if not hasattr(st,'sessions'):st.sessions=standby.Sessions()
        if self.path=='/wake/open':
            st.sessions.touch(key)
            return self.reply(dict(ok=True,device=standby.identifier(key),routes=getattr(st,'routes',None)))
        if self.path.startswith(('/media/','/compat/','/batch/','/share-image/','/similar/','/find?','/text?','/verify/start-v2')) or self.path=='/catalog':
            with st.sessions.task(key):
                return self.paired_get(st,key)
        return self.paired_get(st,key)

    def paired_get(self,st,key):
        st.last_seen=time.monotonic()
        st.last='已连接 · '+time.strftime('%H:%M:%S')
        rows,tags=st.catalog
        if self.path=='/marks' and not getattr(st,'sync_job',None):
            p=app.DATA/'手机标记.json'
            saved=json.loads(p.read_text('utf8')) if p.exists() else {}
            return self.reply({x['tag']:saved[x['id']] for x in rows if x['id'] in saved})
        if self.path in ('/books','/upload-status') and not getattr(st,'sync_job',None):
            import wireless,books
            local=getattr(self.server,'local_ip','') or self.server.server_address[0]
            peer=self.client_address[0]
            if self.path=='/books':
                return self.reply(dict(books=books.snapshot(app),writable=wireless.book_access(st,local,peer)))
            return self.reply(dict(enabled=wireless.permitted(st,local,peer)))
        if getattr(st,'sync_job',None):
            prefix='/sync/'+st.sync_job+'/'
            st.last_request=time.monotonic()
            if hasattr(st,'review'):
                if self.path in (prefix+'check',prefix+'review'):return self.upgrade()
                if self.path==prefix+'review-v2':
                    return self.reply(dict(rows=st.review,version=st.review_version))
                if self.path.startswith(prefix+'check/'):
                    try:ok=self.path==prefix+'check/'+st.review_version and st.valid()
                    except (OSError,ValueError):ok=False
                    st.checked=ok
                    return self.reply(dict(ok=ok))
                if self.path==prefix+'cancel':
                    st.receipt='手机核对已结束，未提交删除'
                    return self.reply(dict(ok=True))
                if self.path==prefix+'submitted' and getattr(st,'checked',False):
                    st.receipt='请在手机上确认系统回收站请求，重新检查可查看剩余项目'
                    return self.reply(dict(ok=True))
                return self.reply(status=404)
            if self.path.startswith(prefix):
                result=self.path[len(prefix):]
                if result=='books':
                    import books
                    return self.reply(dict(books=books.snapshot(app),writable=True))
                if result=='start':st.started=True
                elif result=='failed':st.receipt=result
                elif st.started and valid_sync_receipt(result,len(rows)):st.receipt=result
                else:return self.reply(status=400)
                return self.reply({'ok':True})
            if self.path not in ('/catalog','/people','/places','/documents','/ping') and not self.path.startswith('/batch/'):
                return self.reply(status=404)
        if self.path=='/places':return self.reply({k:v for k,v in places.read().items() if v and k in tags})
        if self.path=='/documents':return self.reply(hints())
        if self.path=='/verify/start':return self.upgrade()
        if self.path=='/verify/start-v2':return self.reply(st.audit.begin(rows))
        if self.path.startswith('/verify/confirm/'):
            parts=self.path.split('/')[3:]
            if len(parts)!=2 or not all(parts):return self.upgrade()
            return self.reply(dict(ok=st.audit.unchanged(*parts)))
        if self.path.startswith('/verify/'):return self.reply(st.audit.status(self.path[8:]))
        if self.path=='/people':
            groups=app.people.visible_groups(app.INDEX.copy())['groups']
            return self.reply([dict(name=g['name'],cover=g['cover'],box=g['box'],ids=g['ids']) for g in groups if g['name'] or g['edited'] or len(g['ids'])>1])
        if self.path.startswith('/similar/'):
            key=self.path[len('/similar/'):]
            row=catalog_row(tags,key)
            if not row or '-' not in key or row['video']:
                return self.reply(dict(error='照片已变化，请先同步相册'))
            try:
                with st.search_lock:
                    result=app.similar(row['id'],row['version'])
                return self.reply(result)
            except ValueError as exc:
                return self.reply(dict(error=str(exc)))
            except OSError:
                return self.reply(dict(error='请检查电脑原件，重新扫描并同步'))
        if self.path.startswith('/text?'):
            import urllib.parse,catalog
            word=urllib.parse.parse_qs(self.path.split('?',1)[1]).get('q',[''])[0].strip().casefold()
            if not 0<len(word)<=100:return self.reply(status=400)
            with catalog.connect(app.DATA) as db:
                match={h for h,body in db.execute('SELECT digest,body FROM analysis')
                       if word in json.loads(body).get('ocr','').casefold()}
            protected=set(app.document_ids())
            return self.reply([k for k,x in app.INDEX.items() if k not in protected and x.get('sha256') in match and x.get('category') in ('截屏','票据','文档')])
        if self.path.startswith('/find?'):
            import urllib.parse
            text=urllib.parse.parse_qs(self.path.split('?',1)[1]).get('q',[''])[0].strip()
            if not 0<len(text)<=100:return self.reply(status=400)
            try:return self.reply(st.search(text))
            except Exception:return self.reply(status=503)
        if self.path=='/catalog':
            with app.LOCK:
                versions=app.scenery_saved.index(app)
                visible=[dict(row,enhanced=versions[row["id"]]) if row.get("id") in versions
                         and app.INDEX[row["id"]]["version"]==row.get("version") else row for row in rows]
            return self.reply(visible)
        if self.path=='/ping':
            data={'count':len(rows)}
            if getattr(st,'routes',None):data['routes']=st.routes
            return self.reply(data)
        if self.path.startswith('/batch/'):
            ids=self.path[7:].split(',')
            if len(ids)>48 or not all(display_row(tags,k) for k in ids):return self.reply(status=400)
            data=io.BytesIO()
            with zipfile.ZipFile(data,'w') as z:
                for k in ids:
                    row,ticket=display_row(tags,k)
                    try:
                        thumb=(app.scenery_saved.resource(app,row["id"],row["version"],ticket,True)
                               if ticket else app.thumbnail(row["id"],row["version"]))
                        z.writestr(k,compact(thumb))
                    except Exception:continue
            return self.reply(data.getvalue(),'application/zip')
        if self.path.startswith('/share-image/'):
            key=self.path.split('/')[-1]
            r=catalog_row(tags,key)
            if not r or '-' not in key or r['video']:return self.reply(status=409)
            try:
                it,p=app.checked_item(r['id'],r['version'])
                with app.fv.Pin(p,r['id'],r['version'],modify=False):
                    source=io.BytesIO(app.visual_search.preview(p)) if p.suffix.lower()=='.nef' else p
                    with Image.open(source) as im:
                        photo=app.ImageOps.exif_transpose(im).convert('RGB')
                        photo.info.clear()
                        photo.thumbnail((1920,1920))
                        out=io.BytesIO()
                        photo.save(out,'JPEG',quality=85)
                return self.reply(out.getvalue(),'image/jpeg')
            except (OSError,ValueError):return self.reply(status=409)
        if self.path.startswith('/compat/'):
            tag=self.path[len('/compat/'):]
            row=catalog_row(tags,tag)
            if not row or '-' not in tag or not row['video']:return self.reply(status=409)
            if not CLIP_SLOT.acquire(blocking=False):return self.reply(status=429)
            try:
                try:
                    it,p=app.checked_item(row['id'],row['version'])
                    if not it['video'] or p.suffix.lower() not in app.PHONE_MOVIES:return self.reply(status=415)
                    with app.fv.Pin(p,row['id'],row['version'],modify=False):
                        clip=phone_clip(p)
                        app.fv.check(p,row['id'],row['version'])
                except OverflowError:return self.reply(status=413)
                except subprocess.TimeoutExpired:return self.reply(status=504)
                except (subprocess.CalledProcessError,ImportError):return self.reply(status=422)
                except (ValueError,OSError,KeyError):return self.reply(status=409)
                st.sessions.media(key,tag,it.get('seconds',0))
                return self.reply(clip,'video/mp4')
            finally:CLIP_SLOT.release()
        if not self.path.startswith('/media/'):return self.reply(status=404)
        display=display_row(tags,self.path[7:])
        if not display:return self.reply(status=409)
        row,ticket=display
        if ticket:
            try:
                p=app.scenery_saved.resource(app,row["id"],row["version"],ticket,False)
                if p.stat().st_size>24*1024*1024:
                    return self.reply(app.display_jpeg(p,(4096,4096)),"image/jpeg")
                return app.Handler.serve_file(self,p,"image/png")
            except (ValueError,OSError,KeyError):return self.reply(status=409)
        try:it,p=app.checked_item(row['id'],row['version'])
        except (ValueError,OSError,KeyError):return self.reply(status=409)
        if it['video']:
            st.sessions.media(key,self.path[7:],it.get('seconds',0))
        if not it['video']:
            if p.suffix.lower()=='.nef':return self.reply(app.visual_search.preview(p),'image/jpeg')
            with p.open('rb') as f:kind=f.read(12)[4:]
            if p.suffix.lower() in app.TIFF_EXTS or kind.startswith(b'ftyp'):
                return self.reply(app.display_jpeg(p),'image/jpeg')
        app.Handler.serve_file(self,p)
def addresses():
    result=[]
    stats=psutil.net_if_stats()
    for name,addrs in psutil.net_if_addrs().items():
        interface=stats.get(name)
        if not interface or not interface.isup:continue
        for a in addrs:
            if a.family==socket.AF_INET and not a.address.startswith(('127.','169.254.')):
                if not (tailscale_adapter(a.address,name) or
                        (ipaddress.IPv4Address(a.address).is_private and not overlay_ip(a.address)
                         and name.strip().casefold()!='tailscale' and a.address!='0.0.0.0')):continue
                result.append(f'{a.address}    {name}')
    return sorted(result,key=lambda s:(overlay_ip(s.split()[0]),'本地连接' in s or 'ZeroTier' in s,'以太网' not in s)) + ['127.0.0.1    USB 调试连接']
def reverse_run(server,ip,stop):
    while not stop.is_set():
        sock=socket.socket()
        try:
            with server.guard:
                if stop.is_set():return
                server.sockets.add(sock)
            sock.settimeout(4)
            sock.bind((server.local_ip,0))
            sock.connect((ip,PORT))
            # Wait for the phone's TLS ClientHello without expiring idle sockets in its queue.
            import select
            try:
                sock.ioctl(socket.SIO_KEEPALIVE_VALS,(1,10000,2000))
                # Both reverse lanes can remain occupied after Wi-Fi reconnects
                # with the same IP. Bound dead-peer detection, not upload duration.
                sock.setsockopt(socket.IPPROTO_TCP,socket.TCP_KEEPCNT,3)
            except (AttributeError,OSError):pass
            while not stop.is_set() and not select.select([sock],[],[],1)[0]:pass
            if stop.is_set():return
            if not sock.recv(1,socket.MSG_PEEK):continue
            sock.settimeout(15)
            with server.guard:
                if stop.is_set():return
                secure=server.ctx.wrap_socket(sock,server_side=True,do_handshake_on_connect=False)
                server.sockets.remove(sock)
                sock=secure
                server.sockets.add(sock)
            sock.do_handshake()
            sock.settimeout(90)
            Handler(sock,(ip,PORT),server)
        except (OSError,ValueError):
            if stop.wait(1):break
        finally:
            with server.guard:server.sockets.discard(sock)
            sock.close()

def outbound(state,local,ip):
    import ipaddress
    peer=ipaddress.IPv4Address(ip)
    if not peer.is_private or peer.is_loopback or peer.is_unspecified:raise ValueError('请填写手机内网 IPv4 地址')
    return _reverse_channels(state,local,ip)

def _reverse_channels(state,local,ip):
    import types
    ctx=ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    ctx.minimum_version=ssl.TLSVersion.TLSv1_2
    ctx.load_cert_chain(CERT,KEY)
    server=types.SimpleNamespace(state=state,ctx=ctx,local_ip=local,guard=threading.Lock(),sockets=set())
    stop=threading.Event()
    for _ in range(2):threading.Thread(target=reverse_run,args=(server,ip,stop),daemon=True).start()
    def shutdown():
        # 手机会缓存反向连接。立即让旧连接读到 EOF，避免重启后的首个请求走旧通道。
        with server.guard:
            stop.set()
            for sock in server.sockets:
                try:sock.shutdown(socket.SHUT_RDWR)
                except OSError:pass
    server.shutdown=shutdown
    server.server_close=lambda:None
    return server


def verified_ip(packet,source,tokens,seen,now):
    import hmac,ipaddress
    try:
        text=packet.decode('ascii')
        label,ip,stamp,nonce,signature=text.split('|')
        if label!='SG1' or ip!=source or not re.fullmatch('[a-f0-9]{32}',nonce):return
        addr=ipaddress.IPv4Address(ip)
        if not addr.is_private or addr.is_loopback or addr.is_unspecified:return
        if abs(int(stamp)-now)>300 or nonce in seen:return
        message=text.rsplit('|',1)[0].encode('ascii')
        if not any(hmac.compare_digest(hmac.digest(bytes.fromhex(t),message,'sha256').hex(),signature) for t in tokens):return
        seen[nonce]=now
        return ip
    except (UnicodeError,ValueError):return

class Roaming:
    def __init__(self,state,local,peer):
        self.state,self.local,self.peer=state,local,peer
        self.stop=threading.Event()
        self.worker=outbound(state,local,peer) if peer else None
        self.udp=socket.socket(socket.AF_INET,socket.SOCK_DGRAM)
        self.error=False
        try:
            self.udp.bind((local,PORT+1))
            self.udp.settimeout(1)
            threading.Thread(target=self.listen,daemon=True).start()
        except OSError:
            self.error=True
            self.udp.close()
    def listen(self):
        seen={}
        while not self.stop.is_set():
            try: packet,addr=self.udp.recvfrom(256)
            except socket.timeout:continue
            except OSError:return
            now=int(time.time())
            if len(seen)>128:seen={n:t for n,t in seen.items() if now-t<605}
            ip=verified_ip(packet,addr[0],self.state.tokens,seen,now)
            if ip and ip!=self.peer and not self.stop.is_set():
                if self.worker:self.worker.shutdown()
                self.worker=outbound(self.state,self.local,ip)
                self.peer=ip
                try:(STATE/'peer.txt').write_text(ip)
                except OSError:pass
    def shutdown(self):
        self.stop.set()
        if self.worker:self.worker.shutdown()
        self.udp.close()
    def server_close(self):pass



def main():
    import tkinter as tk
    from tkinter import ttk,messagebox
    identity()
    state=State()
    state.refresh()
    root=tk.Tk()
    root.title('时光相册 · 手机连接')
    root.geometry('520x600')
    root.configure(bg='#f5f6f1')
    server=None
    def label(text,size=11,color='#284836'):
        w=tk.Label(root,text=text,bg='#f5f6f1',fg=color,font=('Microsoft YaHei UI',size),justify='center')
        w.pack(pady=5)
        return w
    label('时光相册   /   手机连接',17)
    label('电脑地址  ·  在手机 App 中输入下方 IPv4 地址',10)
    picker=ttk.Combobox(root,values=addresses(),state='readonly',width=51)
    picker.pack(pady=6)
    if picker['values']:picker.current(0)
    label('手机地址  ·  已配对手机会自动更新，下方保留上次地址',10)
    mobile=ttk.Entry(root,width=38)
    mobile.pack(pady=5)
    saved=STATE/'peer.txt'
    if saved.exists():mobile.insert(0,saved.read_text().strip())
    info=label('未开启共享',11)
    pin=label('—',23)
    tip=label('配对码仅供自己的手机使用',10)
    def stop():
        nonlocal server
        if server:
            server.shutdown()
            server.server_close()
            server=None
        root.destroy()
    def start():
        nonlocal server
        if not picker.get():return messagebox.showinfo('连接','请先连接网络后重开')
        try:
            local=picker.get().split()[0]
            peer=mobile.get().strip()
            if local=='127.0.0.1':
                from import_checks import adb_program, require_device
                serial,_=require_device()
                adb=adb_program()
                subprocess.run([str(adb),'-s',serial,'reverse','tcp:18765','tcp:18765'],creationflags=0x08000000,check=True,timeout=10)
                peer=''
            if picker.get() not in addresses():return messagebox.showinfo('连接','网络地址已变，请重新打开连接窗口')
            if not overlay_ip(local) and (peer or ('--discover' in sys.argv and local!='127.0.0.1')):
                server=Roaming(state,local,'' if '--discover' in sys.argv else peer)
                if peer and '--discover' not in sys.argv:saved.write_text(peer)
            else:
                server=Server((local,PORT),state)
                threading.Thread(target=server.serve_forever,daemon=True).start()
            mobile.configure(state='disabled')
            picker.configure(state='disabled')
            enable.pack_forget()
            state.renew()
        except Exception as e:messagebox.showerror('无法启动',str(e))
    enable=ttk.Button(root,text='开启只读连接',command=start)
    enable.pack(pady=6)
    bar=tk.Frame(root,bg='#f5f6f1')
    bar.pack(pady=10)
    def refresh():
        try:state.refresh()
        except Exception as e:messagebox.showerror('刷新失败',str(e))
    for t,fn in [('新配对码',state.renew),('刷新目录',refresh),('解除所有配对',lambda:state.forget() if messagebox.askyesno('解除配对','所有手机下次都需要重新配对，已有离线预览仍保留。') else None)]:
        ttk.Button(bar,text=t,command=fn).pack(side='left',padx=4)
    label('首次连接请在手机上填写地址和配对码。\n电脑相册扫描新文件后，点「刷新目录」。\n关闭此窗口即停止共享，手机仍可浏览离线预览。',10)
    ttk.Button(root,text='停止共享并退出',command=stop).pack(pady=9)
    def update():
        if server:
            if isinstance(server,Roaming) and mobile.get()!=server.peer:
                mobile.configure(state='normal')
                mobile.delete(0,'end')
                mobile.insert(0,server.peer)
                mobile.configure(state='disabled')
            info.configure(text=f'只读连接已开启  ·  {state.count} 项  ·  {state.last}')
            if isinstance(server,Roaming) and server.error:info.configure(text='地址通知端口被占用，当前仅使用已保存的地址')
            left=int(state.until-time.time())
            ok=state.code and left>0 and state.tries<8
            pin.configure(text=state.code[:4]+'  '+state.code[4:] if ok else '—')
            tip.configure(text=f'首次配对码，剩余 {left} 秒' if ok else '已使用或已过期。新手机请点「新配对码」')
        root.after(1000,update)
    if '--restore-window' in sys.argv:
        import win32gui
        saved_pos=json.loads((STATE/'window.json').read_text())
        root.update_idletasks()
        win32gui.SetWindowPlacement(win32gui.GetParent(root.winfo_id()),tuple([saved_pos[0],saved_pos[1]]+[tuple(point) for point in saved_pos[2:]]))
    if '--open' in sys.argv:start()
    root.protocol('WM_DELETE_WINDOW',stop)
    update()
    root.mainloop()
if __name__=='__main__':main()

