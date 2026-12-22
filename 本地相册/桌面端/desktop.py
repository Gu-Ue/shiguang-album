"""Local desktop shell and the album's FFmpeg-backed player."""
import sys,os,json,time,urllib.request,subprocess,re
from pathlib import Path
HERE=Path(__file__).resolve().parent
BASE=HERE.parent
sys.path.insert(0,str(HERE/'runtime'))
os.environ['QT_MEDIA_BACKEND']='ffmpeg'
os.environ.pop('QT_PLUGIN_PATH',None)
os.environ.pop('QT_QPA_PLATFORM_PLUGIN_PATH',None)
from PySide6.QtCore import Qt,QUrl,QTimer,QSettings
from PySide6.QtGui import QIcon,QShortcut,QKeySequence
from PySide6.QtWidgets import QApplication,QMainWindow,QWidget,QVBoxLayout,QHBoxLayout,QPushButton,QSlider,QLabel,QMessageBox


def source(key):
    if not re.fullmatch('[a-f0-9]{24}',key):raise ValueError('无效的视频编号')
    item=json.loads((BASE/'数据/索引.json').read_text('utf8'))[key]
    p=(BASE.parent/item['path']).resolve(strict=True)
    if not item['video'] or not p.is_relative_to(BASE.parent) or p.is_relative_to(BASE) or not p.is_file():raise ValueError('请重新扫描视频')
    return p

def clock(ms):
    n=max(ms,0)//1000
    return (f'{n//3600}:' if n>=3600 else '')+f'{n//60%60:02d}:{n%60:02d}'

def windows_theme():
    import winreg
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER,r'Software\Microsoft\Windows\CurrentVersion\Themes\Personalize') as key:
            return 'light' if winreg.QueryValueEx(key,'AppsUseLightTheme')[0] else 'dark'
    except OSError:
        return 'dark' if QApplication.styleHints().colorScheme()==Qt.ColorScheme.Dark else 'light'

def follow_system(widget,apply):
    # Windows notifies Qt about a theme change. Recheck after a foreground transition too.
    def update(*args):
        value=windows_theme()
        if getattr(widget,'album_theme',None)!=value:
            widget.album_theme=value
            apply(value)
    QApplication.styleHints().colorSchemeChanged.connect(update)
    QApplication.instance().applicationStateChanged.connect(update)
    widget.theme_refresh=update
    update()

class Player(QWidget):
    def __init__(self,p,muted=True,embedded=False):
        super().__init__()
        from PySide6.QtMultimedia import QMediaPlayer,QAudioOutput
        from PySide6.QtMultimediaWidgets import QVideoWidget
        self.setWindowTitle('时光相册  ·  '+p.name)
        self.resize(920,620)
        def colors(theme):
            bg,fg,button,hover,track,accent=('#12171b','#eff3f6','#2b363c','#35474c','#40554e','#89dbd0') if theme=='dark' else ('#fafbfa','#232e33','#ebf1f0','#d8e8e5','#bfcec7','#206a63')
            use_aurora=theme.startswith('aurora-') if embedded else QSettings('Shiguang','AlbumDesktop').value('skin','aurora')=='aurora'
            if use_aurora:
                bg,fg,button,hover,track,accent=('#0c0f1f','#f5f6ff','#282e50','#3d4075','#454877','#aebfff') if theme.endswith('dark') else ('#f8f9ff','#182041','#e9ecff','#d5d8ff','#bfc4ea','#4949b6')
            self.setStyleSheet(('QWidget{background:%s;color:%s;font:15px "Microsoft YaHei UI"} QVideoWidget{background:black} QPushButton{background:%s;border-radius:12px;padding:10px %dpx} QPushButton:hover{background:%s} QSlider::groove:horizontal{height:5px;background:%s;border-radius:2px} QSlider::sub-page:horizontal{background:%s} QSlider::handle:horizontal{width:14px;margin:-5px 0;border-radius:7px;background:%s}')%(bg,fg,button,10 if embedded else 16,hover,track,accent,accent))
        if embedded:
            # A hosted player follows its Rust viewer, including live theme changes.
            self.apply_theme=colors
        else:
            preference=QSettings('Shiguang','AlbumDesktop').value('appearance','system')
            follow_system(self,lambda theme:colors(preference if preference in ('light','dark') else theme))
        self.player=QMediaPlayer(self)
        self.sound=QAudioOutput(self);self.sound.setMuted(muted)
        self.player.setAudioOutput(self.sound)
        self.screen=QVideoWidget()
        self.player.setVideoOutput(self.screen)
        box=QVBoxLayout(self);box.setContentsMargins(12,12,12,12);box.setSpacing(12)
        box.addWidget(self.screen,1)
        self.notice=QLabel();self.notice.hide();box.addWidget(self.notice)
        self.seek=QSlider(Qt.Horizontal);self.seek.setRange(0,0);box.addWidget(self.seek)
        bar=QHBoxLayout();box.addLayout(bar)
        self.pause=QPushButton('播放');self.pause.clicked.connect(self.toggle);bar.addWidget(self.pause)
        self.counter=QLabel('00:00  /  00:00');bar.addWidget(self.counter);bar.addStretch()
        speed=QPushButton('1×');bar.addWidget(speed)
        def cycle_speed():
            rates=[1.,1.25,1.5,2.,.5,.75]
            index=(rates.index(self.player.playbackRate())+1)%len(rates)
            self.player.setPlaybackRate(rates[index]);speed.setText(f'{rates[index]:g}×')
        speed.clicked.connect(cycle_speed)
        mute=QPushButton('开启声音' if muted else '静音');bar.addWidget(mute)
        mute.clicked.connect(lambda:self.sound.setMuted(not self.sound.isMuted()))
        self.sound.mutedChanged.connect(lambda m:mute.setText('开启声音' if m else '静音'))
        volume=QSlider(Qt.Horizontal);volume.setRange(0,100);volume.setFixedWidth(76 if embedded else 96)
        prefs=QSettings('Shiguang','AlbumPlayer');volume.setValue(int(prefs.value('volume',70)))
        volume.valueChanged.connect(lambda v:prefs.setValue('volume',v))
        self.sound.setVolume(volume.value()/100);volume.valueChanged.connect(lambda v:self.sound.setVolume(v/100));bar.addWidget(volume)
        full=QPushButton('全屏');bar.addWidget(full)
        def expand():
            if self.isFullScreen():self.showNormal();full.setText('全屏')
            else:self.showFullScreen();full.setText('退出全屏')
        full.clicked.connect(expand)
        self.screen.mouseDoubleClickEvent=lambda e:expand()
        self.seek.sliderReleased.connect(lambda:self.player.setPosition(self.seek.value()))
        self.seek.sliderMoved.connect(lambda v:self.counter.setText(clock(v)+'  /  '+clock(self.player.duration())))
        self.seek.mousePressEvent=self.seek_click
        self.player.positionChanged.connect(self.progress)
        self.player.durationChanged.connect(lambda v:self.seek.setRange(0,v))
        self.player.playingChanged.connect(lambda playing:self.pause.setText('暂停' if playing else '播放'))
        self.player.errorOccurred.connect(self.error)
        for key,callback in [('Space',self.toggle),('Left',lambda:self.player.setPosition(max(0,self.player.position()-5000))),('Right',lambda:self.player.setPosition(min(self.player.duration(),self.player.position()+5000))),('F',expand),('Escape',lambda:expand() if self.isFullScreen() else self.close())]:
            QShortcut(QKeySequence(key),self,activated=callback)
        for widget in self.findChildren(QPushButton):widget.setFocusPolicy(Qt.NoFocus)
        self.seek.setFocusPolicy(Qt.NoFocus);volume.setFocusPolicy(Qt.NoFocus)
        self.player.setSource(QUrl.fromLocalFile(str(p)))
        self.player.play()
    def seek_click(self,e):
        if e.button()==Qt.LeftButton:
            v=round(e.position().x()/max(1,self.seek.width())*self.player.duration())
            self.seek.setValue(v);self.player.setPosition(v)
        QSlider.mousePressEvent(self.seek,e)
    def progress(self,v):
        if not self.seek.isSliderDown():
            self.seek.setValue(v);self.counter.setText(clock(v)+'  /  '+clock(self.player.duration()))
    def error(self,*a):
        self.notice.setText('无法解码此视频，请回到相册切换兼容播放。');self.notice.show()
    def toggle(self):
        if self.player.isPlaying():self.player.pause()
        else:self.player.play()
    def closeEvent(self,event):
        self.player.stop();super().closeEvent(event)

def album(phone=False):
    from PySide6.QtWebEngineWidgets import QWebEngineView
    from PySide6.QtWebEngineCore import QWebEnginePage,QWebEngineProfile,QWebEngineUrlRequestInterceptor
    base='http://127.0.0.1:18764'
    def ready():
        try:
            with urllib.request.urlopen(base+'/api/status',timeout=1) as r:return 'revision' in json.load(r)
        except OSError:return False
    if not ready():
        subprocess.Popen([sys.executable,str(BASE/'app.py'),'--no-browser'],cwd=BASE,creationflags=0x08000000)
        for i in range(100):
            time.sleep(.13)
            if ready():break
        else:raise RuntimeError('相册服务未启动，请重试')
    class LocalOnly(QWebEngineUrlRequestInterceptor):
        def interceptRequest(self,info):
            url=info.requestUrl()
            if url.scheme() not in ('data','blob','about') and not url.toString().startswith(base+'/'):info.block(True)
    from PySide6.QtCore import QEvent,QObject
    from ctypes import wintypes
    class AlbumWindow(QMainWindow):
        def __init__(self):
            super().__init__()
            self.setWindowTitle('时光相册')
            self.setWindowFlag(Qt.FramelessWindowHint)
            self.setMinimumSize(640,440)
            self.bar=QWidget(self)
            self.bar.setObjectName('caption')
            self.bar.setFixedHeight(35)
            row=QHBoxLayout(self.bar)
            row.setContentsMargins(14,0,0,1);row.setSpacing(0)
            brand=self.brand=QLabel()
            brand.setPixmap(QIcon(str(HERE/'album.ico')).pixmap(19,19))
            row.addWidget(brand);row.addSpacing(9);row.addWidget(QLabel('时光相册'));row.addStretch()
            def control(title,symbol,action):
                button=QPushButton(symbol)
                button.setToolTip(title);button.setAccessibleName(title)
                button.setFixedSize(46,34);button.clicked.connect(action)
                row.addWidget(button)
                return button
            control('最小化',chr(0xe921),self.showMinimized)
            self.expand=control('最大化',chr(0xe922),self.toggle)
            control('关闭',chr(0xe8bb),self.close).setObjectName('exit')
            self.setMenuWidget(self.bar)
        def toggle(self):
            if self.isMaximized():self.showNormal()
            else:self.showMaximized()
        def changeEvent(self,event):
            super().changeEvent(event)
            if event.type()==QEvent.WindowStateChange and hasattr(self,'expand'):
                label='还原' if self.isMaximized() else '最大化'
                self.expand.setText(chr(0xe923 if self.isMaximized() else 0xe922))
                self.expand.setAccessibleName(label);self.expand.setToolTip(label)
        def nativeEvent(self,kind,message):
            # WM_NCHITTEST lets Windows handle edge resizing, dragging and double clicks.
            if kind==b'windows_generic_MSG':
                msg=wintypes.MSG.from_address(int(message))
                if msg.message==0x84 and hasattr(self,'bar'):
                    from PySide6.QtGui import QCursor
                    pos=self.mapFromGlobal(QCursor.pos())
                    x,y=pos.x(),pos.y()
                    if not self.rect().contains(pos):return False,0
                    if not self.isMaximized():
                        side=-1 if x<6 else 1 if x>=self.width()-6 else 0
                        if y<5:return True,12 if not side else (13 if side<0 else 14)
                        if y>=self.height()-6:return True,15 if not side else (16 if side<0 else 17)
                        if side:return True,10 if side<0 else 11
                    if y<self.bar.height() and not isinstance(self.bar.childAt(pos),QPushButton):
                        return True,2
            return super().nativeEvent(kind,message)
    window=AlbumWindow()
    web=QWebEngineView(window)
    profile=QWebEngineProfile('Shiguang',QApplication.instance())
    profile.setHttpCacheType(QWebEngineProfile.MemoryHttpCache)
    profile.setHttpCacheMaximumSize(16*1024*1024)
    profile.setPersistentCookiesPolicy(QWebEngineProfile.NoPersistentCookies)
    class AlbumPage(QWebEnginePage):
        def javaScriptConsoleMessage(self,level,message,line,source):
            if message in ('album-skin:aurora','album-skin:classic'):
                skin=message.split(':')[1]
                if settings.value('skin','aurora')!=skin:
                    settings.setValue('skin',skin)
                    settings.sync()
                    paint_caption(getattr(window,'painted_theme',window.album_theme))
                return
            if message in ('album-appearance:light','album-appearance:dark','album-appearance:system'):
                preference=message.split(':')[1]
                if settings.value('appearance','system')!=preference:
                    settings.setValue('appearance',preference)
                    settings.sync()
                paint_caption(window.album_theme if preference=='system' else preference)
                return
            super().javaScriptConsoleMessage(level,message,line,source)
    web.setPage(AlbumPage(profile,web))
    profile.setHttpUserAgent(profile.httpUserAgent()+' ShiguangDesktop/1')
    web.guard=LocalOnly(web);profile.setUrlRequestInterceptor(web.guard)
    web.setContextMenuPolicy(Qt.NoContextMenu)
    class AlbumWheelGuard(QObject):
        def eventFilter(self,target,event):
            if event.type() in (QEvent.Type.MouseButtonPress,QEvent.Type.MouseButtonRelease,QEvent.Type.MouseButtonDblClick) and event.button() in (Qt.MouseButton.BackButton,Qt.MouseButton.ForwardButton):
                if target is web or isinstance(target,QWidget) and web.isAncestorOf(target):
                    if event.type()!=QEvent.Type.MouseButtonRelease:
                        web.page().runJavaScript("window.albumNavigate?.("+("true" if event.button()==Qt.MouseButton.ForwardButton else "false")+")")
                    event.accept()
                    return True
            if event.type()==QEvent.Type.Wheel and event.modifiers() & Qt.ControlModifier:
                if isinstance(target,QWidget) and (target is web or web.isAncestorOf(target)):
                    delta=event.angleDelta().y() or event.pixelDelta().y()
                    if delta:
                        web.page().runJavaScript("window.albumWheel?.("+str(1 if delta>0 else -1)+")")
                    event.accept()
                    return True
            return False
    web.wheelGuard=AlbumWheelGuard(web)
    # Filter only the web surface, not every event in the application's window tree.
    web.installEventFilter(web.wheelGuard)
    def guard_render_widget(*args):
        target=web.focusProxy()
        if target is not None:target.installEventFilter(web.wheelGuard)
    guard_render_widget()
    web.loadFinished.connect(guard_render_widget)
    window.setCentralWidget(web)
    settings=QSettings('Shiguang','AlbumDesktop')
    if settings.contains('geometry'):window.restoreGeometry(settings.value('geometry'))
    else:window.resize(1180,780)
    QApplication.instance().aboutToQuit.connect(lambda:settings.setValue('geometry',window.saveGeometry()))
    from PySide6.QtGui import QColor
    from PySide6.QtWebEngineCore import QWebEngineScript,QWebEngineSettings
    web.settings().setAttribute(QWebEngineSettings.WebAttribute.ForceDarkMode,False)
    def paint_caption(theme):
        skin=settings.value('skin','aurora')
        if getattr(window,'painted_theme',None)==theme and getattr(window,'painted_skin',None)==skin:return
        window.painted_skin=skin
        window.painted_theme=theme
        dark=theme=='dark'
        bg,fg,hover,line=('#1b2227','#eff3f6','#35474c','#28353c') if dark else ('#eff4f4','#206a63','#d8e8e5','#dce6e5')
        if skin=='aurora':
            window.brand.setText('✦')
        else:
            window.brand.setPixmap(QIcon(str(HERE/'album.ico')).pixmap(19,19))
        if skin=='aurora':
            bg,fg,hover,line=('#131730','#dce2ff','#3d4075','#323959') if dark else ('#ebefff','#4949b6','#d5d8ff','#e0e3fa')
        window.bar.setStyleSheet(('QWidget#caption{background:%s;border-bottom:1px solid %s} QLabel{color:%s;font:600 13px "Microsoft YaHei UI";background:transparent} QPushButton{border:0;color:%s;background:transparent;font:12px "Segoe MDL2 Assets"} QPushButton:hover{background:%s} QPushButton#exit:hover{background:#c42b36;color:white}')%(bg,line,fg,fg,hover))
        canvas=('#0c0f1f' if dark else '#f8f9ff') if skin=='aurora' else ('#12171b' if dark else '#fafbfa')
        web.page().setBackgroundColor(QColor(canvas))
    def colors(theme):
        choice=settings.value('appearance','system')
        paint_caption(choice if choice in ('dark','light') else theme)
        code="window.albumSystemTheme="+json.dumps(theme)+";if(window.systemAppearance)window.systemAppearance()"
        scripts=web.page().scripts()
        for old in scripts.find('system-theme'):scripts.remove(old)
        script=QWebEngineScript()
        script.setName('system-theme')
        script.setWorldId(QWebEngineScript.MainWorld)
        script.setInjectionPoint(QWebEngineScript.DocumentCreation)
        script.setSourceCode(code)
        scripts.insert(script)
        web.page().runJavaScript(code)
    follow_system(window,colors)
    web.load(QUrl(base+('/#phone' if phone else '/')))
    return window

def primary_window(app):
    from PySide6.QtNetwork import QLocalSocket,QLocalServer
    import hashlib
    name='Shiguang-'+hashlib.sha256((str(BASE)+str(Path.home())).encode()).hexdigest()[:20]
    client=QLocalSocket()
    client.connectToServer(name)
    if client.waitForConnected(500):
        client.write(b'phone' if '--phone' in sys.argv else b'album')
        client.flush();client.waitForBytesWritten(500);client.disconnectFromServer()
        return None
    server=QLocalServer(app)
    server.setSocketOptions(QLocalServer.UserAccessOption)
    if not server.listen(name):raise RuntimeError('相册正在启动，请稍后再试')
    win=album('--phone' in sys.argv)
    def receive():
        while server.hasPendingConnections():
            sock=server.nextPendingConnection()
            if not sock.bytesAvailable():sock.waitForReadyRead(400)
            cmd=bytes(sock.read(12));sock.disconnectFromServer();sock.deleteLater()
            if cmd not in (b'phone',b'album'):continue
            if win.isMinimized():win.setWindowState(win.windowState() & ~Qt.WindowMinimized)
            win.raise_();win.activateWindow()
            if cmd==b'phone':
                win.centralWidget().page().runJavaScript("if(!document.querySelector('dialog[open]')&&typeof openHub==='function')openHub()")
    server.newConnection.connect(receive)
    win.instance_server=server
    return win

if __name__=='__main__':
    import ctypes
    ctypes.windll.shell32.SetCurrentProcessExplicitAppUserModelID('Shiguang.LocalAlbum.Desktop')
    app=QApplication(sys.argv);app.setWindowIcon(QIcon(str(HERE/'album.ico')))
    try:
        window=Player(source(sys.argv[2])) if '--play' in sys.argv else primary_window(app)
        if window is None:sys.exit(0)
        window.show()
        sys.exit(app.exec())
    except Exception as e:
        QMessageBox.warning(None,'时光相册',str(e))

