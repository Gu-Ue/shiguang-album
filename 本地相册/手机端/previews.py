import sys,os,json,zipfile,hashlib,time,concurrent.futures
from pathlib import Path
HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE.parent))
import app
from PIL import Image
RELEASE=HERE/'发布'
RELEASE.mkdir(exist_ok=True)
def load():
    app.INDEX=json.loads((app.DATA/'索引.json').read_text(encoding='utf8'))
def index():
    result=[]
    for k,x in app.INDEX.items():
        tag=hashlib.sha256(f"{k}:{x['mtime']}:{x['size']}".encode()).hexdigest()[:32]
        result.append(dict(id=k,tag=tag,name=x['name'],album=x['album'],date=x['date'],video=x['video'],size=x['size'],seconds=x.get('seconds',0)))
    return sorted(result,key=lambda x:x['date'],reverse=True)
