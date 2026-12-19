import os,sys,time,statistics,tempfile
sys.path.insert(0,os.path.abspath("../桌面端"))
import desktop as d
from PySide6.QtCore import Qt,QTimer,QStandardPaths,QSettings
QStandardPaths.setTestModeEnabled(True)
tmp=tempfile.TemporaryDirectory()
d.QSettings=lambda *a:QSettings(tmp.name+'/perf.ini',QSettings.IniFormat)
app=d.QApplication([])
w=d.album();w.setAttribute(Qt.WA_ShowWithoutActivating,True);w.resize(1150,740);w.show()
web=w.centralWidget()
pg=web.page()
def js(code):
 out=[]
 pg.runJavaScript(code,lambda s:out.append(s))
 start=time.perf_counter()
 while not out and time.perf_counter()-start<6:app.processEvents();time.sleep(.001)
 return out[0] if out else 'timeout'
def wait(ms):
 t=time.perf_counter()+ms/1000
 while time.perf_counter()<t:app.processEvents();time.sleep(.001)
import json
from pathlib import Path
result={}
def mark(k,v):
 result[k]=v;Path('qt-state.json').write_text(json.dumps(result))
start=time.perf_counter()
while time.perf_counter()-start<24:
 if js("document.querySelector('.tile img')?.naturalWidth"):break
 wait(50)
js("if(document.querySelector('#tutorial').open)document.querySelector('#guideSkip').click()")
js("document.querySelector('#density').value=180;render()")
mark('items',js('library.length'))
mark('size',[w.width(),w.height()])
mark('ready',[])
wait(2200)
mark('grid',[])
js("""window.testScroll=[];window.done=false;let lastTime;let step=0;function anim(t){if(lastTime)testScroll.push(t-lastTime);lastTime=t;scrollTo(0,38*++step);if(step<91)requestAnimationFrame(anim);else window.done=true}requestAnimationFrame(anim)""")
while not js('window.done'):wait(5)
mark('scroll',json.loads(js("JSON.stringify(testScroll)")))
switch=[]
for i in range(12):
 wait(130)
 switch.append(js("(()=>{const t=performance.now();navigate('"+('videos' if i%2==0 else 'all')+"');document.body.offsetHeight;return Math.round((performance.now()-t)*1000)})()"))
mark('switch_us',switch)
wait(550)
js("window.pool=filtered.map((x,i)=>!x.video&&x.name.toLowerCase().endsWith('.jpg')&&x.size>1800000?i:-1).filter(i=>i>=0).slice(0,12)")
mark('before_open',[])
times=[]
for i in range(12):
 js("window.startTime=performance.now();window.elapsed=0;openViewer(pool["+str(i)+"]);window.measurePhoto=()=>{if(document.querySelector('#stage img').style.visibility==='visible')window.elapsed=Math.round(performance.now()-window.startTime);else requestAnimationFrame(measurePhoto)};requestAnimationFrame(measurePhoto)")
 t=time.perf_counter()
 while time.perf_counter()-t<5 and not js("window.elapsed"):wait(6)
 times.append(js("window.elapsed"))
js("closeViewer()")
mark('photos',times)
wait(2400)
mark('idle',[])
w.close()
app.quit()
