"""Local-only controls for the existing paired HTTPS album bridge."""
import os,sys,subprocess,threading,time,json,ipaddress
from pathlib import Path
BASE=Path(__file__).resolve().parent
sys.path.insert(0,str(BASE/'手机端'))
import bridge as b
import standby
from import_checks import adb_program, require_device
LOCK=threading.RLock()
windows=0x08000000
def options():
    found=[]
    remote=[]
    for choice in b.addresses():
        addr,name=choice.split(None,1)
        ip=ipaddress.ip_address(addr)
        if b.tailscale_adapter(addr,name):
            remote.append([addr,'Tailscale · 异地只读'])
        elif ip.is_private and not ip.is_unspecified and not ip.is_loopback and not ip.is_link_local and not b.overlay_ip(addr):
            found.append([addr,name])
    last=b.STATE/'last-local.txt'
    if last.exists():
        preferred=last.read_text().strip()
        found.sort(key=lambda pair:pair[0]!=preferred)
    return found+remote

def adb(*args,serial):
    p=subprocess.run([str(adb_program()),'-s',serial,*args],capture_output=True,creationflags=windows,timeout=8)
    if p.returncode:raise ValueError('请连接已授权的手机，解锁并允许 USB 调试')
    return p.stdout.decode('utf8','replace')

class Hub:
    def __init__(self):
        self.servers=[];self.state=None;self.host='';self.revision=None
        self.temporary=False
        self.retired=[]
        self.woken=False
        self.search_engine=None
        self.usb_port=''
        self.process=None;self.progress='';self.result=None
    def tick(self,version):
        # Never take this lock while holding app.LOCK. Refresh may read the index.
        with LOCK:
            signal=standby.pending()
            if signal and not self.state and not self.process:
                host,peer,key=signal
                try:
                    cfg=standby.settings()
                    choices=dict(options())
                    dual=cfg.get('host') in choices and cfg.get('remote') in choices
                    self.start(cfg['host'] if dual else host,dual,wake=(peer,key))
                    self.revision=version
                    self.woken=True
                except (ValueError,OSError):
                    pass
            st=self.state
            self.retired=[s for s in self.retired if s.sessions.jobs or s.audit.running]
            if st and self.temporary and not st.sessions.keep() and not st.audit.running:
                self.stop()
                st=None
            return bool(self.retired or self.process or (st and (
                self.temporary or st.sessions.jobs or st.audit.running or st.sessions.last and st.sessions.keep())))

    def stop(self):
        if self.state:
            if getattr(self.state,'assistant',None):
                import assistant_mobile
                assistant_mobile.revoke(self.state)
            self.state.sessions.stop()
            if self.state.sessions.jobs or self.state.audit.running:self.retired.append(self.state)
            self.state.tokens=[];self.state.code=''
            self.state.upload_until=0
            self.state.books_allowed=False
        if self.usb_port:
            try:
                if 'tcp:18768 '+self.usb_port in adb('reverse','--list',serial=self.usb_serial):adb('reverse','--remove','tcp:18768',serial=self.usb_serial)
            except (OSError,ValueError,subprocess.TimeoutExpired):pass
            self.usb_port=''
        for server in self.servers:
            server.shutdown();server.server_close()
        self.servers=[];self.state=None;self.host='';self.temporary=False
    def usb(self,expected=None):
        if self.state:raise ValueError('请先停止无线连接')
        serial,_=require_device(expected)
        if 'tcp:18768 ' in adb('reverse','--list',serial=serial):raise ValueError('数据线端口已占用，请拔插数据线后重试')
        st=b.State()
        if not st.tokens:raise ValueError('请先完成一次无线配对')
        st.refresh();st.engine=self.search_engine;st.code='';st.last_seen=0
        tcp=b.Server(('127.0.0.1',0),st)
        port='tcp:'+str(tcp.server_port)
        try:adb('reverse','--no-rebind','tcp:18768',port,serial=serial)
        except Exception:
            tcp.server_close()
            raise
        self.state=st;self.usb_port=port;self.usb_serial=serial
        threading.Thread(target=tcp.serve_forever,args=(.2,),daemon=True).start()
        self.servers.append(tcp)
    def start(self,host,dual=False,wake=None):
        if self.state:return
        addrs=options()
        if not addrs:raise ValueError('没有可用网络，请检查网线、Wi-Fi 或 Tailscale')
        host=host or next((addr for addr,_ in addrs if not b.overlay_ip(addr)),'')
        if not host:raise ValueError('请先选择 Tailscale 异地连接')
        if host not in [i[0] for i in addrs]:raise ValueError('网络地址已变，请重新选择')
        extra=next((addr for addr,_ in addrs if b.overlay_ip(addr)), '') if dual else ''
        if dual and (not extra or b.overlay_ip(host)):
            raise ValueError('双网需要可用的局域网和 Tailscale 地址，请刷新后重试')
        if wake:
            if not (standby.lan(host) or b.overlay_ip(host)) or not b.CERT.exists() or not b.KEY.exists():
                raise ValueError('请重新检查配对')
        else:b.identity()
        st=b.State()
        if wake and wake[1] not in st.tokens:raise ValueError('配对已解除')
        st.refresh();st.engine=self.search_engine
        if dual:st.routes={'local':host,'tailscale':extra}
        if st.tokens:st.code=''
        if wake:
            st.temporary=True
            st.wake_host=host
        st.last_seen=0
        remote=b.overlay_ip(host)
        peerfile=b.STATE/'peer.txt'
        peer=peerfile.read_text().strip() if not remote and peerfile.exists() and st.tokens else ''
        if wake:peer=wake[0] if standby.lan(wake[0]) and host!=wake[0] else ''
        try:
            if peer and not ipaddress.IPv4Address(peer).is_private:peer=''
        except ValueError:peer=''
        try:
            for addr in ([host,extra] if dual else [host]):
                tcp=b.Server((addr,b.PORT),st)
                try:threading.Thread(target=tcp.serve_forever,args=(.2,),daemon=True).start()
                except Exception:
                    tcp.server_close()
                    raise
                self.servers.append(tcp)
            # Tailscale already routes both peers. No LAN discovery or reverse sockets.
            if not remote:
                self.servers.append(b.Roaming(st,host,peer))
                (b.STATE/'last-local.txt').write_text(host)
            self.state=st;self.host=host;self.temporary=bool(wake)
        except Exception:
            self.stop()
            raise ValueError('连接端口不可用，请关闭旧版手机连接窗口后重试')
    def sync(self,expected=None):
        if self.process is not None:return
        serial,_=require_device(expected)
        interpreter = Path(sys.executable)
        if interpreter.name.lower() == 'pythonw.exe':
            interpreter = interpreter.with_name('python.exe')
        self.progress='正在读取手机相册…';self.result=None
        proc=subprocess.Popen([str(interpreter),'-X','utf8','-u',str(BASE/'一键同步.py')],env=dict(os.environ,ALBUM_DEVICE=serial),cwd=BASE,creationflags=windows,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,encoding='utf8',errors='replace')
        self.process=proc
        def read():
            lines=[]
            for raw in proc.stdout:
                line=raw.strip()
                if line.startswith(('手机相册中','电脑新增','电脑相册共','手机已确认','指定 U 盘','U 盘','正在','已更新','同步中断','索引待','离线预览待','备份待')):
                    self.progress=line;lines.append(line)
            code=proc.wait()
            with LOCK:
                self.result={'ok':code==0,'lines':lines or ['请查看同步记录，确认手机已连接且没有其他导入任务。']}
                self.process=None
                self.revision=None
        threading.Thread(target=read,daemon=True).start()
    def handle(self,body,version):
        with LOCK:
            action=body.get('action','status')
            if action in ('enable','disable','login','nologin','pause-wake','grant','revoke'):
                standby.change(action,body.get('host',''),body.get('device',''),[a for a,_ in options()],
                               self.state.sessions if self.state else None)
                if self.temporary and action in ('disable','pause-wake'):self.stop()
            elif action in ('start','dual'):self.start(body.get('host',''),action=='dual')
            elif action in ('receive','albums'):
                host=body.get('host','')
                if self.usb_port or self.process or b.overlay_ip(self.host or host):
                    raise ValueError('请先停止异地连接或数据线任务，再选择局域网')
                paired=self.state.tokens if self.state else b.AUTH.exists() and json.loads(b.AUTH.read_text())
                if not paired:raise ValueError('请先在「无线看原图」完成配对')
                if not self.state:self.start(host)
                if not self.host or b.overlay_ip(self.host):raise ValueError('请选择局域网')
                self.temporary=False
                if action=='receive':
                    if getattr(self.state,'upload_until',0)<=time.monotonic():
                        self.state.progress='等待手机发送清单'
                        self.state.received=0
                    self.state.upload_until=time.monotonic()+1800
                else:self.state.books_allowed=True
            elif action in ('assistant-on','assistant-off','assistant-remote'):
                import assistant_mobile
                if not self.state or self.usb_port or not standby.lan(self.host):
                    raise ValueError('请先开启局域网无线连接')
                assistant_mobile.revoke(self.state)
                if action!='assistant-off':
                    self.state.assistant=assistant_mobile.Access(b.app,self.state,body.get('device',''),
                                                              action=='assistant-remote')
            elif action=='pause':
                if self.state:
                    self.state.upload_until=0
                    self.state.sessions.cancel()
            elif action=='noalbums':
                if self.state:self.state.books_allowed=False
            elif action=='usb':self.usb(body.get('usbKey'))
            elif action=='stop':
                standby.change('pause-wake','','',[],None)
                self.stop()
            elif action=='cancel-update':
                if self.state:
                    import app_release
                    app_release.cancel_offer(self.state)
            elif action=='offer-update':
                if self.usb_port or self.process:raise ValueError('请先结束数据线任务')
                import app_release
                if not (self.state.tokens if self.state else b.AUTH.exists() and json.loads(b.AUTH.read_text())):
                    raise ValueError('请先完成手机配对')
                info,_=app_release.load(b.RELEASE,b.identity(),True)
                if not self.state:self.start(body.get('host',''))
                self.temporary=False
                app_release.offer(self.state,info)
            elif action=='pin':
                if not self.state or self.usb_port:raise ValueError('请先开启无线连接')
                self.temporary=False
                self.state.renew()
            elif action=='forget':
                if not self.state:raise ValueError('请先开启连接')
                standby.change('disable','','',[],None)
                self.state.forget();self.stop()
            elif action=='sync':
                if getattr(self.state,'upload_until',0)>time.monotonic() or self.state and any(self.state.sessions.remaining(k) for k in self.state.tokens):raise ValueError('请先暂停 Wi-Fi 接收')
                self.sync(body.get("usbKey"))
            elif action!='status':raise ValueError('操作无效')
            st=self.state
            if st and self.revision!=version:st.refresh();self.revision=version
            seconds=max(0,int(st.until-time.time())) if st and st.code and st.tries<8 else 0
            receipt=BASE/'数据/手机导入/上次同步.txt'
            import catalog
            pending=catalog.pending_count(b.app.DATA,b.app.INDEX)
            choices=options()
            remote=next((addr for addr,_ in choices if b.overlay_ip(addr)),'')
            access=getattr(st,'assistant',None)
            assistant={}
            if access:
                if access.valid(st):
                    assistant=dict(device=access.device,seconds=max(0,int(access.until-time.monotonic())),
                                   remote=bool(access.config))
                else:
                    import assistant_mobile
                    assistant_mobile.revoke(st)
            owner=getattr(b.app,'_assistant',None)
            chosen=next((r for r in owner.store.summaries() if r['active']),None) if owner else None
            import app_release
            notice,offered=app_release.display(st)
            return dict(appUpdate=notice,updateOffered=offered,
                        assistant=assistant,assistantModel=(chosen['url']+' · '+chosen['model'] if chosen else ''),
                        wake=standby.panel(st.sessions if st else None),temporary=self.temporary,receive=max(0,int(getattr(st,'upload_until',0)-time.monotonic()+.99)),
                        receiving=getattr(st,'progress',''),albumSync=getattr(st,'books_allowed',False),
                        bookTime=getattr(st,'book_time',''),usb=bool(self.usb_port),active=bool(st),host=self.host,choices=choices,tailscale=remote,dual=getattr(st,"routes",{}).get("tailscale",""),remote=b.overlay_ip(self.host),paired=bool(st.tokens if st else b.AUTH.exists() and json.loads(b.AUTH.read_text())),
                        pin=st.code if seconds else '',seconds=seconds,last=st.last if st and st.last_seen else '',
                        recent=bool(st and time.monotonic()-st.last_seen<65 and st.last_seen),
                        running=bool(self.process),progress=self.progress,result=self.result,
                        updated=receipt.read_text('utf8')[:16] if receipt.exists() else '',
                        pending=pending)
hub=Hub()
