import os,sys,time,psutil,subprocess,json
from pathlib import Path
base=Path(__file__).resolve().parent
os.chdir(base)
native=sys.argv[1]=='native'
state=Path('bench-state.json' if native else 'qt-state.json')
state.write_text('{}')
cmd=[str(base/'target/release/shiguang.exe'),'--bench'] if native else [sys.executable,'-X','utf8',str(base/'qt_test.py')]
p=subprocess.Popen(cmd,creationflags=0x08000000,stdout=open(sys.argv[1]+'-test.log','wb'),stderr=subprocess.STDOUT)
root=psutil.Process(p.pid)
samples={}
t0=time.monotonic()
while p.poll() is None:
    try:
        data=json.loads(state.read_text())
        label=next((k for k in ['idle','photos','before_open','switch_us','scroll','grid','ready'] if k in data),'start')
        procs=[root]+[x for x in root.children(recursive=True) if x.name().lower()=='qtwebengineprocess.exe']
        mem=round(sum(x.memory_info().rss for x in procs)/1048576,1)
        samples.setdefault(label,[]).append(mem)
    except Exception:pass
    if time.monotonic()-t0>95:p.terminate();break
    time.sleep(.08)
print(p.returncode)
data=json.loads(state.read_text())
data['working_set_MiB']={k:[v[-1],max(v)] for k,v in samples.items()}
Path(sys.argv[1]+'-result.json').write_text(json.dumps(data,indent=2))
print(data)
