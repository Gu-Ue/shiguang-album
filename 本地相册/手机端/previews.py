import sys,os,json,zipfile,hashlib,time,concurrent.futures
from pathlib import Path
HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE.parent))
import app
from PIL import Image
RELEASE=HERE/'发布'
RELEASE.mkdir(exist_ok=True)
def load():
    with app.LOCK:
        if not app.READY:
            app.INDEX=json.loads((app.DATA/'索引.json').read_text(encoding='utf8'))
def index():
    result=[]
    for k,x in app.INDEX.copy().items():
        tag=app.catalog.tag(x)
        result.append(dict(id=k,tag=tag,version=x.get('version',''),name=x['name'],album=x['album'],date=x['date'],dateSource=x.get('dateSource',''),category=x.get('category',''),noMemory=x.get('noMemory',False),notes=x.get('notes',{}),video=x['video'],size=x['size'],seconds=x.get('seconds',0),
                           width=x.get('width',0),height=x.get('height',0)))
    return sorted(result,key=lambda x:x['date'],reverse=True)
