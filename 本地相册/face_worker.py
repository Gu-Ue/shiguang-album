from pathlib import Path
import visual_search as vs
import cv2, numpy as np, json, sqlite3, os, io, traceback
from PIL import Image,ImageOps
D=vs.DATA/'人物'
ROOT=Path(os.environ.get('ALBUM_ROOT',vs.HERE.parent)).resolve()
os.chdir(D)
cv2.setNumThreads(1)
import threading, concurrent.futures
local=threading.local()
def detect(p,det,rec):
    with Image.open(io.BytesIO(vs.preview(p)) if p.suffix.lower()=='.nef' else p) as im:
        im.draft('RGB',(700,700))
        im.thumbnail((1280,1280))
        src=cv2.cvtColor(np.asarray(ImageOps.exif_transpose(im).convert('RGB')),cv2.COLOR_RGB2BGR)
    h,w=src.shape[:2]
    scale=min(1,640/max(h,w))
    small=cv2.resize(src,None,fx=scale,fy=scale,interpolation=cv2.INTER_AREA)
    sh,sw=small.shape[:2]
    det.setInputSize((sw,sh))
    faces=det.detect(small)[1]
    result=[]
    if faces is not None:
        for row in faces[:30]:
            if min(row[2:4])<22:continue
            row[:14]/=scale
            x,y,bw,bh=map(float,row[:4])
            crop=rec.alignCrop(src,row)
            v=rec.feature(crop)[0]
            v/=np.linalg.norm(v)
            result.append(dict(box=[x/w,y/h,bw/w,bh/h],score=float(row[-1])*min(1,bw/120),vec=v.round(6).tolist()))
    return result
def init():
    det=cv2.FaceDetectorYN.create('yunet.onnx','',(640,640),.84,.3,3000)
    rec=cv2.FaceRecognizerSF.create('sface.onnx','')
    local.det=det
    local.rec=rec

def process(x):
    try: data=json.dumps(detect(ROOT/x['path'],local.det,local.rec))
    except Exception:
        (D/'识别异常.log').write_text(traceback.format_exc(),encoding='utf8')
        data=None
    return (x['id'],x['size'],x['mtime'],data)

def run():
    db=sqlite3.connect('faces.sqlite',timeout=20)
    db.execute('create table if not exists files(id text primary key,size integer,t real,faces text)')
    cache={k:(s,t) for k,s,t in db.execute('select id,size,t from files where faces is not null')}
    items=json.loads((D.parent/'索引.json').read_text(encoding='utf8'))
    with db:
        db.executemany('delete from files where id=?',[(k,) for k in cache if k not in items])
    todo=[x for x in items.values() if not x['video'] and cache.get(x['id'])!=(x['size'],x['mtime'])]
    with concurrent.futures.ThreadPoolExecutor(max_workers=3,initializer=init) as pool:
        for start in range(0,len(todo),24):
            results=list(pool.map(process,todo[start:start+24]))
            with db:db.executemany('insert or replace into files values(?,?,?,?)',results)
def sample(req):
    # Coordinates refer to the upright photo displayed by the browser.
    p=vs.Path(req['path'])
    x,y,bw,bh=req['box']
    with Image.open(io.BytesIO(vs.preview(p)) if p.suffix.lower()=='.nef' else p) as im:
        im=ImageOps.exif_transpose(im)
        w,h=im.size
        x,y,bw,bh=x*w,y*h,bw*w,bh*h
        if min(bw,bh)<20:raise ValueError('框选区域太小，请换一张更清晰的照片')
        side=max(bw,bh)*1.65
        cx,cy=x+bw/2,y+bh/2
        roi=im.crop((round(cx-side/2),round(cy-side/2),round(cx+side/2),round(cy+side/2)))
        src=cv2.cvtColor(np.asarray(roi.convert('RGB').resize((400,400))),cv2.COLOR_RGB2BGR)
    init()
    det,rec=local.det,local.rec
    det.setInputSize((400,400))
    det.setScoreThreshold(.55)
    rows=det.detect(src)[1]
    candidates=[]
    if rows is not None:
        for r in rows:
            distance=np.hypot(r[0]+r[2]/2-200,r[1]+r[3]/2-200)
            if distance<75 and min(r[2:4])>60:candidates.append((distance,r))
    if candidates:
        row=min(candidates,key=lambda z:z[0])[1]
        crop=rec.alignCrop(src,row)
    else:
        # With no landmarks, use the manually centered box as a lower-confidence template.
        crop=cv2.resize(src,(112,112),interpolation=cv2.INTER_AREA)
    v=rec.feature(crop)[0]
    v/=np.linalg.norm(v)
    if not np.isfinite(v).all():raise ValueError('没有提取到可用特征，请重新框选')
    return dict(vec=v.round(6).tolist(),aligned=bool(candidates))



if __name__=='__main__':
    import sys
    if '--sample' in sys.argv:
        try: result=sample(json.loads(sys.stdin.buffer.read()))
        except ValueError as ex:result={'error':str(ex)}
        except Exception:result={'error':'无法读取人脸，请尝试其他照片'}
        sys.stdout.buffer.write(json.dumps(result).encode())
        sys.exit(0)

    try:run()
    except Exception:
        (D/'启动异常.log').write_text(traceback.format_exc(),encoding='utf8')
        raise
