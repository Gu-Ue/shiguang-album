"""Attach the existing FFmpeg/Qt player to a Rust-owned window, without WebEngine."""
import sys,ctypes,threading,queue
from pathlib import Path
ctypes.windll.user32.IsWindow.argtypes=[ctypes.c_void_p]
sys.path.insert(0,str(Path(__file__).resolve().parent.parent/'桌面端'))
import os,traceback
if '--test' in sys.argv:
    log=Path(__file__).with_name("play-test.log")
    sys.excepthook=lambda *a:log.write_text(''.join(traceback.format_exception(*a)),encoding="utf8")
from desktop import QApplication,Player,source,QTimer,Qt,QUrl,QIcon
from PySide6.QtGui import QWindow
key,parent,compatible=sys.argv[1:4]
app=QApplication([])
app.setWindowIcon(QIcon(str(Path(__file__).parent.parent/'桌面端/album.ico')))
embedded='--hosted' in sys.argv
view=Player(source(key),muted=True,embedded=embedded)
theme=None
if '--test' in sys.argv:
    def stats(v):
        log.write_text(str(v)+" ms "+str(view.isVisible())+" "+str(view.screen.size()),encoding="utf8")
    view.player.positionChanged.connect(stats)
    view.player.errorOccurred.connect(lambda *a:log.write_text('error '+view.player.errorString(),encoding='utf8'))
lines=queue.SimpleQueue()
if compatible=='1':
    import urllib.request, tempfile
    view.player.stop()
    view.player.setSource(QUrl())
    view.notice.setText('正在准备兼容播放，关闭查看器可取消…')
    view.notice.show()
    def convert():
        # The local server transcodes to a per-session file outside the album.
        with urllib.request.urlopen("http://127.0.0.1:18764/play/"+key,timeout=60) as resp:
            while chunk:=resp.read(262144):
                video_file.write(chunk)
            if video_file.tell()<4096: raise OSError("empty media")
            video_file.flush()
        lines.put(b'ready')
    def worker():
        try:convert()
        except Exception:lines.put(b'failed')
    tmp=Path(tempfile.gettempdir())/('shiguang-clip-'+str(os.getpid())+'.mp4')
    video_file=tmp.open('xb')
    threading.Thread(target=worker,daemon=True).start()
view.setWindowFlags(Qt.FramelessWindowHint|Qt.Window)
view.winId()
host=QWindow.fromWinId(int(parent))
view.windowHandle().setParent(host)
def monitor():
    try:
        for line in sys.stdin.buffer:
            lines.put(line)
    finally:lines.put(None)
threading.Thread(target=monitor,daemon=True).start()
def tick():
    global theme
    if not ctypes.windll.user32.IsWindow(int(parent)):
        view.hide()
        app.quit()
        return
    while not lines.empty():
        line=lines.get()
        if not line or line.strip()==b'quit':
            view.hide()
            app.quit()
            return
        if line==b'ready':
            video_file.close()
            view.notice.hide()
            view.player.setSource(QUrl.fromLocalFile(str(tmp)))
            view.player.play()
            continue
        if line==b'failed':
            view.notice.setText("兼容播放失败，请检查本地服务及磁盘可用空间。")
            view.notice.show()
            continue
        if line.strip()==b'toggle':view.toggle();continue
        if line.strip()==b'hide':view.hide();continue
        parts=line.split()
        if embedded:
            mode=parts.pop().decode('ascii')
            if mode!=theme:
                theme=mode
                view.apply_theme(theme)
        x,y,w,h=map(int,parts)
        if embedded:
            # The Win32 clipping parent is sized in physical pixels.
            ratio=view.devicePixelRatioF()
            w,h=round(w/ratio),round(h/ratio)
        if view.isFullScreen():
            view.normal_bounds.setRect(x,y,w,h)
            continue
        view.setGeometry(x,y,w,h)
        view.show()
view.showFullScreenOriginal=view.showFullScreen
def expand():
    view.normal_bounds=view.geometry()
    view.windowHandle().setParent(None)
    view.showFullScreenOriginal()
def restore():
    view.windowHandle().setParent(host)
    view.setWindowState(Qt.WindowNoState)
    view.setGeometry(view.normal_bounds)
    view.show()
view.showFullScreen=expand
view.showNormal=restore
timer=QTimer();timer.timeout.connect(tick);timer.start(40)
ret=app.exec()
view.player.stop()
view.player.setSource(QUrl())
if compatible=='1':
    video_file.close()
    try:tmp.unlink(missing_ok=True)
    except OSError:pass
# The player runs in a disposable child. Qt's decoder threads must not keep it alive.
os._exit(ret)
