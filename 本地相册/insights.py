"""Opt-in local OCR, quality scores, near duplicates and event suggestions."""
import json
import os
import sys
import threading
import sqlite3
from contextlib import closing
from datetime import datetime
from collections import defaultdict
from pathlib import Path

from PIL import Image,ImageOps
import catalog
import file_versions as fv

MODELS={
 '人物/yunet.onnx':232589,'人物/sface.onnx':38696353,
 '画面搜索/model.onnx':190842404,'画面搜索/tokenizer.json':439124,
 '地点/world.json':13287234,'地点/地区.zip':8686618,
 '文字依赖/rapidocr_onnxruntime/models/ch_PP-OCRv4_det_infer.onnx':4745517,
 '文字依赖/rapidocr_onnxruntime/models/ch_PP-OCRv4_rec_infer.onnx':10857958,
 '文字依赖/rapidocr_onnxruntime/models/ch_ppocr_mobile_v2.0_cls_infer.onnx':585532}
lock=threading.Lock()
state={'running':False}


def check(data):
    missing=[]
    for name,size in MODELS.items():
        path=data/name
        if name.startswith('文字依赖/') and not path.exists():
            from importlib.util import find_spec
            pkg=find_spec('rapidocr_onnxruntime')
            if pkg:path=Path(pkg.origin).parent/'models'/path.name
        if not path.is_file() or path.stat().st_size!=size:missing.append(name)
    return missing


def features(path):
    import numpy as np
    import cv2
    import visual_search,io
    with Image.open(io.BytesIO(visual_search.preview(path)) if path.suffix.lower()=='.nef' else path) as im:
        area=im.width*im.height
        exif=len(im.getexif())
        im.draft('RGB',(480,480))
        gray=ImageOps.exif_transpose(im).convert('L')
        gray.thumbnail((640,640))
        small=np.asarray(gray.resize((32,32)),dtype=np.float32)
        ac=cv2.dct(small)[:8,:8].reshape(-1)[1:]
        phash=sum(1<<i for i,v in enumerate(ac) if v>np.median(ac))
        sharp=round(float(cv2.Laplacian(np.asarray(gray),cv2.CV_64F).var()),2)
        return dict(phash=phash,area=area,exif=exif,sharp=sharp)


def start(app,ocr):
    global state
    if not lock.acquire(False):raise ValueError('已有任务正在运行')
    protected=set(app.document_ids())
    rows=[x.copy() for x in app.INDEX.values() if not x['video'] and x.get('sha256')
          and (not ocr or x['id'] not in protected and x.get('category') in ('截屏','票据','文档'))]
    state=dict(running=True,kind='文字识别' if ocr else '画面分析',done=0,total=len(rows),failed=0)
    def worker():
        engine=None
        try:
            if ocr:
                sys.path.insert(0,str(app.DATA/'文字依赖'))
                from rapidocr_onnxruntime import RapidOCR
                engine=RapidOCR(intra_op_num_threads=2,inter_op_num_threads=1)
            with catalog.connect(app.DATA) as db:
                for x in rows:
                    try:
                        key=x['sha256']
                        r=db.execute('SELECT body FROM analysis WHERE digest=?',(key,)).fetchone()
                        val=json.loads(r[0]) if r else {}
                        if ('ocr' if ocr else 'phash') in val:continue
                        path=app.safe_path(x['path'])
                        with fv.Pin(path,x['id'],x['version'],modify=False):
                            if ocr:
                                if x.get('category')=='证件':continue
                                lines,_=engine(path.read_bytes())
                                val['ocr']=' '.join(t[1] for t in (lines or []))[:16000]
                            else:val.update(features(path))
                        db.execute('INSERT OR REPLACE INTO analysis VALUES(?,?)',(key,catalog.encode(val)))
                        db.commit()
                    except Exception as exc:
                        state['failed']+=1
                        state['error']=type(exc).__name__
                    finally:state['done']+=1
        except Exception as exc:state['error']='无法加载组件 '+type(exc).__name__
        finally:
            state['running']=False
            lock.release()
    threading.Thread(target=worker,daemon=True).start()
    return dict(state)


def distances(a,b):
    if 'phash' not in a or 'phash' not in b:return 65
    return (a['phash']^b['phash']).bit_count()


def clusters(items,stats,stars):
    # Anchor comparisons avoid merging chains of incrementally different photos.
    exact=defaultdict(list)
    for k,r in items.items():
        if r.get('sha256') and not r['video']:exact[r['sha256']].append(k)
    def quality(k):
        t=stats.get(k,{})
        return (k in stars,t.get('sharp',0),t.get('exif',0),t.get('area',0),items[k]['size'])
    groups=[dict(type='完全相同',ids=sorted(ids,key=quality,reverse=True)) for ids in exact.values() if len(ids)>1]
    buckets=defaultdict(list)
    for k in sorted((v[0] for v in exact.values() if len(v)==1 and 'phash' in stats.get(v[0],{})),key=quality,reverse=True):
        h=stats[k]['phash']
        bands=[(i,(h>>(9*i))&511) for i in range(7)]
        targets=set(i for b in bands for i in buckets[b])
        best=min(((distances(stats[k],stats[groups[i]['ids'][0]]),i) for i in targets),default=(65,-1))
        if best[0]<=6:groups[best[1]]['ids'].append(k)
        else:
            for b in bands:buckets[b].append(len(groups))
            groups.append(dict(type='画面相近',ids=[k]))
    return [g for g in groups if len(g['ids'])>1]


def face_counts(data,items):
    p=data/'人物/faces.sqlite'
    if not p.is_file():return {}
    with closing(sqlite3.connect(p.as_uri()+'?mode=ro',uri=True)) as db:
        return {k:len(json.loads(f)) for k,s,t,f in db.execute('SELECT id,size,t,faces FROM files WHERE faces IS NOT NULL')
                if k in items and (s,t)==(items[k]['size'],items[k]['mtime'])}


def events(data,items,stats,stars):
    faces=face_counts(data,items)
    blocks=[]
    last=None
    for x in sorted(items.values(),key=lambda x:x['date']):
        if x['video'] or x.get('noMemory') or x.get('category'):continue
        when=datetime.fromisoformat(x['date'])
        if not last or (when-last).total_seconds()>14400:blocks.append([])
        blocks[-1].append(x)
        last=when
    result=[]
    for block in blocks:
        if len(block)<5:continue
        labels=list(dict.fromkeys(x['place'] for x in block if x.get('place')))
        ids=[x['id'] for x in block]
        picks=[]
        for k in sorted(ids,key=lambda k:(k in stars, bool(faces.get(k)),stats.get(k,{}).get('sharp',0)),reverse=True):
            if any((items[k].get('sha256') and items[k]['sha256']==items[t].get('sha256')) or
                   distances(stats.get(k,{}),stats.get(t,{}))<=10 or
                   abs((datetime.fromisoformat(items[k]['date'])-datetime.fromisoformat(items[t]['date'])).total_seconds())<=5 for t in picks):continue
            picks.append(k)
            if len(picks)==12:break
        title=block[0]['date'][:10]+' · '+(' → '.join(labels[:3]) or '这一天')
        result.append(dict(name=title,type='旅行候选' if len(labels)>1 else '活动候选',ids=ids,picks=picks))
    return result[::-1]
