"""Read-only local decode check. Does not display media or play audio."""
import sys,os,time,json
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent))
from desktop import *
from PySide6.QtMultimedia import QVideoSink,QMediaPlayer
from PySide6.QtCore import QEventLoop
a=QApplication([])
rows=json.loads((BASE/'数据/索引.json').read_text(encoding='utf8'))
results={}
for key,x in rows.items():
    if not x['video']:continue
    p=QMediaPlayer();sink=QVideoSink()
    loop=QEventLoop();frames=[]
    def frame(f):
        if f.isValid() and f.startTime()>=0:
            frames.append(f.startTime())
            if len(frames)>=2:loop.quit()
    sink.videoFrameChanged.connect(frame)
    timer=QTimer();timer.setSingleShot(True);timer.timeout.connect(loop.quit)
    p.setVideoSink(sink);p.errorOccurred.connect(lambda *args:loop.quit())
    path=(BASE.parent/x['path']).resolve()
    if path.is_relative_to(BASE.parent) and not path.is_relative_to(BASE):
        p.setSource(QUrl.fromLocalFile(str(path)));p.play()
        timer.start(5000);loop.exec();timer.stop()
    results[key]=[p.metaData().stringValue(p.metaData().Key.VideoCodec),bool(frames),p.isSeekable(),p.duration(),p.hasAudio()]
    sink.videoFrameChanged.disconnect(frame)
    p.stop();p.setSource(QUrl());p.deleteLater();sink.deleteLater()
    a.processEvents()
    if len(results)%25==0:print(len(results),flush=True)
    time.sleep(.025)
out=BASE/'数据/电脑版播放检测.json'
out.write_text(json.dumps(results),encoding='utf8')
print('finished',len(results),sum(not x[1] for x in results.values()))
