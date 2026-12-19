import hashlib,threading,secrets
from previews import app
def fingerprint(row,it):
    p=app.safe_path(it['path'])
    a=p.stat()
    if not p.is_file() or a.st_size!=row['size'] or a.st_mtime!=it['mtime']:raise ValueError()
    h=hashlib.sha256()
    with p.open('rb') as f:
        for data in iter(lambda:f.read(1024*1024),b''):h.update(data)
    b=p.stat()
    if (a.st_size,a.st_mtime_ns,a.st_ino)!=(b.st_size,b.st_mtime_ns,b.st_ino):raise ValueError()
    return h.hexdigest(),(p,b.st_size,b.st_mtime_ns,b.st_ino)

class Audit:
    def __init__(self):
        self.lock=threading.Lock()
        self.running=False
        self.key=''
    def begin(self,rows):
        with self.lock:
            if not self.running:
                self.key=secrets.token_hex(12)
                self.running=True
                self.done=0
                self.total=len(rows)
                self.results={}
                self.checked=[]
                threading.Thread(target=self.run,args=(rows,app.INDEX.copy()),daemon=True).start()
            return dict(key=self.key)
    def run(self,rows,items):
        try:
            for row in rows:
                try:
                    digest,snapshot=fingerprint(row,items[row['id']])
                    self.checked.append(snapshot)
                    self.results[row['tag']]=digest
                except Exception:pass
                self.done+=1
        finally:
            with self.lock:self.running=False
    def status(self,key):
        with self.lock:
            if self.key!=key or not self.key:return dict(error=True)
            return dict(done=self.done,total=self.total,result=None if self.running else self.results)

    def unchanged(self,key):
        with self.lock:
            if not key or key!=self.key or self.running or not self.checked:return False
            try:
                for p,size,mtime,ino in self.checked:
                    b=p.stat()
                    if (b.st_size,b.st_mtime_ns,b.st_ino)!=(size,mtime,ino):return False
                return True
            except OSError:return False
