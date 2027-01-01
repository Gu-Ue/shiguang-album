"""Local suggestions, incremental quality analysis and opt-in OCR."""
import json
import os
import sys
import threading
import time
import sqlite3
from contextlib import closing
from datetime import datetime
from collections import defaultdict
from pathlib import Path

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
    from PIL import Image,ImageOps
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
        median=np.median(ac)
        phash=sum(1<<i for i,v in enumerate(ac) if v>median)
        sharp=round(float(cv2.Laplacian(np.asarray(gray),cv2.CV_64F).var()),2)
        return dict(phash=phash,area=area,exif=exif,sharp=sharp,flat=bool(np.std(small)<4))


def start(app,ocr,automatic=False,stats=None):
    global state
    if not lock.acquire(False):
        if automatic:return dict(state)
        raise ValueError('已有任务正在运行')
    try:
        protected=set(app.document_ids())
        blocked={x.get('sha256') for k,x in app.INDEX.items() if k in protected or x.get('category')=='证件'}
        by_hash={}
        for k,x in app.INDEX.items():
            key=x.get('sha256')
            if not key or key in blocked or x['video']:continue
            if ocr and x.get('category') not in ('截屏','票据','文档'):continue
            if automatic and 'phash' in stats.get(k,{}):continue
            by_hash.setdefault(key,x.copy())
        rows=list(by_hash.values())
        if not rows and automatic:
            lock.release()
            return dict(running=False,automatic=True,done=0,total=0)
        job=dict(running=True,automatic=automatic,kind='文字识别' if ocr else '画面分析',done=0,total=len(rows),failed=0)
        state=job
    except BaseException:
        lock.release()
        raise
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
                        job['failed']+=1
                        job['error']=type(exc).__name__
                    finally:
                        job['done']+=1
                        if automatic:time.sleep(.012)
        except Exception as exc:job['error']='无法加载组件 '+type(exc).__name__
        finally:
            job['running']=False
            lock.release()
    try:threading.Thread(target=worker,daemon=True).start()
    except BaseException:
        job['running']=False
        lock.release()
        raise
    return dict(job)


def distances(a,b):
    if 'phash' not in a or 'phash' not in b or a.get('flat') or b.get('flat'):return 65
    return (a['phash']^b['phash']).bit_count()


def quality(k,items,stats,stars):
    t=stats.get(k,{})
    return (k in stars,t.get('sharp',0),t.get('exif',0),t.get('area',0),items[k]['size'])


def clusters(items,stats,stars):
    # Anchor comparisons avoid merging chains of incrementally different photos.
    exact=defaultdict(list)
    for k,r in items.items():
        if r.get('sha256') and not r['video']:exact[r['sha256']].append(k)
    def rank(k):return quality(k,items,stats,stars)
    groups=[dict(type='完全相同',ids=sorted(ids,key=rank,reverse=True)) for ids in exact.values() if len(ids)>1]
    buckets=defaultdict(list)
    for k in sorted((v[0] for v in exact.values() if len(v)==1 and not stats.get(v[0],{}).get('flat') and 'phash' in stats.get(v[0],{})),key=rank,reverse=True):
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


def _event_blocks(items):
    block=[]
    last=None
    for x in sorted(items.values(),key=lambda x:x['date']):
        if x['video'] or x.get('noMemory') or x.get('category'):continue
        when=datetime.fromisoformat(x['date'])
        if last and (when-last).total_seconds()>14400:
            yield block
            block=[]
        block.append(x)
        last=when
    if block:yield block


def events(data,items,stats,stars,faces=None):
    if faces is None:faces=face_counts(data,items)
    result=[]
    for block in _event_blocks(items):
        if len(block)<5:continue
        labels=list(dict.fromkeys(x['place'] for x in block if x.get('place')))
        ids=[x['id'] for x in block]
        picks=[]
        for k in sorted(ids,key=lambda k:(k in stars, bool(faces.get(k)),stats.get(k,{}).get('sharp',0)),reverse=True):
            photo=items[k]
            sig=photo.get('sha256')
            feature=stats.get(k,{})
            for t in picks:
                if sig and sig==items[t].get('sha256'):break
                distance=distances(feature,stats.get(t,{}))
                if distance<=10:break
                # Five seconds alone should not suppress a different scene.
                # Keep the time guard for uncertain, flat and unindexed shots.
                if distance<=20 or distance==65:
                    gap=datetime.fromisoformat(photo['date'])-datetime.fromisoformat(items[t]['date'])
                    if abs(gap.total_seconds())<=5:break
            else:
                picks.append(k)
            if len(picks)==12:break
        title=block[0]['date'][:10]+' · '+(' → '.join(labels[:3]) or '这一天')
        result.append(dict(name=title,type='旅行候选' if len(labels)>1 else '活动候选',ids=ids,picks=picks))
    return result[::-1]
