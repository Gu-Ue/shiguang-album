import threading,secrets,time
from previews import app
import file_versions as fv

def fingerprint(row,it):
    p=app.safe_path(it['path'])
    if not row.get('version') or row['version']!=it.get('version'):raise ValueError()
    with fv.Pin(p,it['id'],row['version'],modify=False) as pin:
        return pin.digest(),(p,it['id'],row['version'])

class Audit:
    def __init__(self):
        self.lock=threading.Lock()
        self.running=False
        self.key=''
    def begin(self,rows):
        with self.lock:
            if not self.running:
                self.key=secrets.token_hex(12)
                self.version=secrets.token_hex(16)
                self.running=True
                self.done=0
                self.total=len(rows)
                self.results={}
                self.checked=[]
                threading.Thread(target=self.run,args=(rows,app.INDEX.copy()),daemon=True).start()
            return dict(key=self.key,version=self.version)
    def run(self,rows,items):
        try:
            for row in rows:
                try:
                    digest,snapshot=fingerprint(row,items[row['id']])
                    self.checked.append(snapshot)
                    self.results[row['tag']+'-'+row['version']]=digest
                except Exception:pass
                self.done+=1
        finally:
            with self.lock:
                self.deadline=time.monotonic()+300
                self.running=False
    def status(self,key):
        with self.lock:
            if self.key!=key or not self.key:return dict(error=True)
            return dict(done=self.done,total=self.total,result=None if self.running else self.results)

    def unchanged(self,key,version):
        with self.lock:
            if not key or key!=self.key or self.running or not self.checked:return False
            if version!=self.version or time.monotonic()>self.deadline:return False
            try:
                for p,k,stamp in self.checked:
                    fv.check(p,k,stamp)
                return True
            except (ValueError,OSError):return False
