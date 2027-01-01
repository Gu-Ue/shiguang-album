"""Local face grouping. Only photo ids, crop boxes and user labels leave the server."""
from contextlib import closing
import math
import json, sqlite3, threading, subprocess, sys, hashlib, os
from pathlib import Path
BASE=Path(__file__).resolve().parent
D=Path(os.environ.get('ALBUM_DATA',BASE/'数据')).resolve()/'人物'
DB=D/'faces.sqlite'
LABELS=D/'名字.json'
lock=threading.RLock()
proc=None
cache=None
_pairs=None
version=None
pending=None

def refresh(items):
    global proc,pending
    photos={k:(x['size'],x['mtime']) for k,x in items.items() if not x['video']}
    with lock:
        if proc and proc.poll() is None:return
        if photos==pending:return
        if DB.exists():
            with closing(sqlite3.connect(DB)) as db:
                known={k:(s,t) for k,s,t in db.execute('select id,size,t from files where faces is not null')}
            if known==photos:
                pending=photos
                return
        proc=subprocess.Popen([sys.executable,str(BASE/'face_worker.py')],creationflags=0x08000000)
        pending=photos

def labels(edits=None):
    names=json.loads(LABELS.read_text(encoding='utf8')) if LABELS.exists() else {}
    for e in history() if edits is None else edits:
        if 'rename' in e:
            for key in e['anchors']:
                names[key]=e['rename']
    return names


def record(title, count):
    from datetime import datetime
    return dict(summary=title,count=count,when=datetime.now().strftime("%Y-%m-%d %H:%M"))


def recent(edits):
    out=[]
    for e in reversed(edits[-40:]):
        if "sample" in e:
            title="新建人物 · "+e["sample"]["name"]
            count=1
        elif "add" in e:
            title="添加到人物"
            count=len({k for a in e["add"] for k in a["ids"]})
        else:
            title="改归人物" if e.get("to") else "移出人物"
            count=len({v[0] for v in e.get("bindings",{}).values()})
        out.append(dict(title=e.get("summary",title),count=e.get("count",count),when=e.get("when","")))
    return out


def rename(group,name):
    import secrets
    with lock:
        g=next((g for g in (cache or {}).get('groups',[]) if g['id']==group),None)
        if not g:raise ValueError('人物分组已更新，请重新打开人物相册')
        if g['name']==name:return
        edits=history()
        title="改名 · "+(g['name'] or '未命名')+" → "+(name or '未命名')
        edits.append(dict(action=secrets.token_hex(12),rename=name,anchors=g['anchors'],faces=[],to=[],
                          **record(title,len(g['ids']))))
        save_edits(edits)

EDITS=D/'人物修正.json'

def history():
    return json.loads(EDITS.read_text(encoding='utf8')) if EDITS.exists() else []

def add_sample(items,body,p):
    import secrets,math
    k=body['id']
    it=items[k]
    name=body.get('name','').strip()
    if not name or len(name)>40:raise ValueError('请填写 1 至 40 个字符的人物名字')
    box=[float(n) for n in body['box']]
    x,y,w,h=box
    if it['video'] or not all(math.isfinite(n) for n in box) or min(x,y)<0 or min(w,h)<=0 or x+w>1.00001 or y+h>1.00001:
        raise ValueError('请在照片内框选一张脸')
    payload=json.dumps(dict(path=str(p),box=box)).encode()
    cmd=[sys.executable,str(BASE/'face_worker.py'),'--sample']
    run=subprocess.run(cmd,input=payload,capture_output=True,timeout=40,creationflags=0x08000000)
    if run.returncode:raise ValueError('无法运行本机人脸识别组件')
    result=json.loads(run.stdout)
    if 'error' in result:raise ValueError(result['error'])
    with lock:
        current=list_groups(items)
        if not body.get('join') and any(g['name']==name for g in current['groups']):
            return dict(confirm=True)
        stat=p.stat()
        if (stat.st_size,stat.st_mtime)!=(it['size'],it['mtime']):raise ValueError('照片已变化，请刷新后重试')
        edits=history()
        anchor=secrets.token_hex(12)
        edits.append(dict(action=anchor,**record("添加人物样本 · "+name,1),sample=dict(id=k,name=name,box=box,version=it.get('version'),size=it['size'],mtime=it['mtime'],**result)))
        save_edits(edits)
        data=list_groups(items)
        g=next(g for g in data['groups'] if g['name']==name)
        return dict(group=g['id'],count=len(g['ids']),aligned=result['aligned'],people=data)

def save_edits(edits):
    global version
    tmp=EDITS.with_suffix('.tmp')
    tmp.write_text(json.dumps(edits),encoding='utf8')
    os.replace(tmp,EDITS)
    version=None

def bound(item,stamp):
    return bool(item) and (not stamp or stamp==item.get('version') or stamp in item.get('priorVersions',[]))


def add_templates(groups,edits,photos,names,faces,items):
    import numpy as np
    templates=[]
    for e in edits:
        if 'sample' not in e:continue
        a=e['action']
        sample=e['sample']
        k=sample['id']
        g=dict(id=a,name=names.get(a,sample['name']),anchors=[a],members=[],ids=[],quality=-1)
        if k in photos and bound(items[k],sample.get('version')) and (photos[k]==(sample['size'],sample['mtime']) or sample.get('version') in items[k].get('priorVersions',[])):
            g['members'].append((k,'sample:'+a,sample['box'],2.0))
            g.update(ids=[k],cover=k,box=sample['box'],quality=2.0)
        templates.append((g,sample,np.asarray(sample['vec'],dtype='f')))
    if not templates:return
    # Match individual detections, not entire automatic clusters. Manual edits run last.
    vectors={key:vec for _,_,key,vec in faces}
    for src in groups:
        kept=[]
        for member in src['members']:
            k,ref,box,score=member
            vec=vectors[ref.split(':')[1]]
            options=[]
            for dst,sample,v in templates:
                if src['name'] and src['name']!=dst['name']:continue
                if k==sample['id']:
                    if photos.get(k)!=(sample['size'],sample['mtime']) and sample.get('version') not in items[k].get('priorVersions',[]):continue
                    if not bound(items[k],sample.get('version')):continue
                    # A selected face may already have a detection in an unnamed group.
                    x,y,w,h=sample['box']
                    a,b,c,d=box
                    if c>0 and d>0 and x<a+c/2<x+w and y<b+d/2<y+h and max(w/c,h/d)<2.2:
                        options.append((2.,dst))
                    continue
                similarity=float(v@vec)
                if similarity>=(.48 if sample['aligned'] else .56):options.append((similarity,dst))
            if not options:
                kept.append(member)
                continue
            options.sort(key=lambda t:-t[0])
            # Multiple examples of one person must not hide a close competitor.
            best,dst=options[0]
            if any(other['name']!=dst['name'] and best-score2<.04 for score2,other in options[1:]):
                kept.append(member)
                continue
            dst['members'].append(member)
            if k not in dst['ids']:dst['ids'].append(k)
            if score>dst['quality']:dst.update(quality=score,cover=k,box=box)
        src['members']=kept
        src['ids']=[m[0] for m in kept]
    groups.extend(g for g,_,_ in templates)



def apply_edits(groups,edits,photos,items):
    # Group IDs can change after a rescan. Resolve targets by their original face anchors.
    destinations={a:g for g in groups for a in g['anchors']}
    overrides={}
    for edit in edits:
        if 'sample' in edit:continue
        if 'add' in edit:
            for n,assignment in enumerate(edit['add']):
                dst=next((destinations[a] for a in assignment['anchors'] if a in destinations),None)
                if dst is None:continue
                for k in assignment['ids']:
                    if k not in items or photos.get(k)!=tuple(edit['photos'][k]) and edit.get('versions',{}).get(k) not in items[k].get('priorVersions',[]):continue
                    if not bound(items[k],edit.get('versions',{}).get(k)):continue
                    # Each manually assigned person gets a distinct membership, even without a detected face.
                    ref=f"manual:{edit['action']}:{n}:{k}"
                    dst['members'].append((k,ref,[.25,.25,.5,.5],-.5))
            continue
        dest=next((destinations[a] for a in edit['to'] if a in destinations),None)
        for key in edit['faces']:
            binding=edit.get('bindings',{}).get(key)
            if binding and not bound(items.get(binding[0]),binding[1]):continue
            if dest is None and edit['to']: overrides.pop(key,None)
            else: overrides[key]=dest
    original=[(g,g.pop('members')) for g in groups]
    seen={id(g):set() for g in groups}
    for g,_ in original:
        g.update(ids=[],members=[],quality=-1,edited=False)
    for source,members in original:
        for member in members:
            k,face,box,quality=member
            g=overrides.get(face,source)
            if g is None:continue
            if g is not source or face.startswith(('manual:','sample:')): g['edited']=True
            g['members'].append(member)
            present=seen[id(g)]
            if k not in present:
                g['ids'].append(k)
                present.add(k)
            if quality>g['quality']:
                g.update(cover=k,box=box,quality=quality)
    return [g for g in groups if g['ids']]

def correct(items,body):
    global version
    import secrets
    with lock:
        current=list_groups(items)
        if body.get('revision')!=current['revision']:
            raise ValueError('人物分组已更新，请重新打开人物相册再试')
        edits=history()
        groups={g['id']:g for g in cache['groups']}
        if body.get('undo'):
            if not edits:raise ValueError('没有可以撤销的修正')
            edits.pop()
        elif 'sources' in body:
            sources=body['sources']
            if (not isinstance(sources,list) or not sources or
                any(not isinstance(t,str) or t not in groups for t in sources) or
                len(set(sources))!=len(sources)):
                raise ValueError('请重新选择人物分组')
            target=body.get('target')
            removing=body.get('deleteGroup') is True
            if (removing and target is not None) or (not removing and (target not in sources or len(sources)<2)):
                raise ValueError('请核对合并目标或确认删除分组')
            selected=[groups[t] for t in sources]
            if set(body.get('ids',[]))!={k for g in selected for k in g['ids']}:
                raise ValueError('分组内容已变化，请重新核对')
            dst=groups.get(target)
            moving=[g for g in selected if g is not dst]
            members=[(k,f) for g in moving for k,f,_,_ in g['members']]
            names='、'.join(g['name'] or '未命名' for g in moving)[:85]
            title='删除分组 · '+names if removing else '合并分组 · '+names+' → '+(dst['name'] or '未命名')
            edits.append(dict(action=secrets.token_hex(12),to=dst['anchors'] if dst else [],
                **record(title,len({k for k,_ in members})),
                bindings={face:[k,items[k]['version']] for k,face in members if items[k].get('version')},
                faces=[face for _,face in members]))
        elif 'addTo' in body:
            ids=list(dict.fromkeys(body.get('ids',[])))
            targets=list(dict.fromkeys(body['addTo']))
            if not ids or any(k not in items or items[k]['video'] for k in ids):
                raise ValueError('请选择相册中现有的照片')
            if not targets or any(t not in groups for t in targets):
                raise ValueError('请重新选择人物')
            additions=[]
            for target in targets:
                g=groups[target]
                existing=set(g['ids'])
                missing=[k for k in ids if k not in existing]
                if missing:additions.append(dict(anchors=g['anchors'],ids=missing))
            if not additions:return current
            names="、".join(groups[t]["name"] or "未命名" for t in targets)
            edits.append(dict(action=secrets.token_hex(12),add=additions,
                              **record("添加到人物 · "+names[:100],len({k for a in additions for k in a["ids"]})),
                              versions={k:items[k].get('version') for k in ids},
                              photos={k:[items[k]['size'],items[k]['mtime']] for k in ids}))
        else:
            src=groups.get(body.get('source'))
            target=body['target']
            dst=groups.get(target)
            ids=set(body.get('ids',[]))
            if not src or not ids or not ids.issubset(src['ids']):
                raise ValueError('所选照片不属于当前人物')
            if target is not None and (not dst or dst is src):
                raise ValueError('请选择其他人物')
            label=src["name"] or "未命名"
            if body.get("deleteGroup"):
                if dst or ids!=set(src["ids"]):
                    raise ValueError("分组内容已变化，请重新核对")
                title="删除分组 · "+label
            elif dst:
                title=("合并分组 · " if ids==set(src["ids"]) else "改归人物 · ")+label+" → "+(dst["name"] or "未命名")
            else:
                title="从人物移出 · "+label
            edits.append(dict(action=secrets.token_hex(12),to=dst['anchors'] if dst else [],
                              **record(title,len(ids)),
                              bindings={face:[k,items[k]['version']] for k,face,_,_ in src['members']
                                        if k in ids and items[k].get('version')},
                              faces=[face for k,face,_,_ in src['members'] if k in ids]))
        save_edits(edits)
        return list_groups(items)


def closest_group(groups,sim,used,name):
    """Avoid a full sort. An ambiguous detection stays unassigned to either name."""
    import numpy as np
    # The common unlabelled case needs no candidate list. A borderline
    # match is accepted only if it is clearly ahead of its nearest rival.
    if not name and not used and sim.size:
        i=int(sim.argmax())
        score=float(sim[i])
        if score < .45:
            return -1
        if not groups[i]['name']:
            if score >= .51 or (sim.size == 1 and score >= .46):
                return i
            if sim.size == 1:
                return -1
            # Leave the caller's scores intact; no extra row-sized buffer.
            rival=max(sim[:i].max(initial=-1.),sim[i+1:].max(initial=-1.))
            return i if score-float(rival) >= .10 else -1
    best=-1
    candidates=np.flatnonzero(sim>=.46)
    for i in candidates:
        if i in used:continue
        label=groups[i]['name']
        if name and label and label!=name:continue
        if best<0 or sim[i]>sim[best]:best=i
    if best>=0 and not name and not groups[best]['name'] and sim[best]<.51:
        # A second face in the same photo cannot claim an occupied group.
        # Compare only alternatives still eligible for this detection.
        if any(i!=best and i not in used and sim[best]-sim[i]<.10
               for i in np.flatnonzero(sim>=.36)):
            return -1
    if best>=0 and not name and groups[best]['name']:
        label=groups[best]['name']
        for i in candidates:
            if i not in used and groups[i]['name'] and groups[i]['name']!=label and sim[best]-sim[i]<.04:
                return -1
    return best

def list_groups(items):
    global cache,version,_pairs
    import numpy as np
    photos={k:(x['size'],x['mtime']) for k,x in items.items() if not x['video']}
    with lock:
        if not DB.exists():return dict(groups=[],total=len(photos),done=0)
        stamp=(DB.stat().st_mtime_ns,photos,{k:x.get('version') for k,x in items.items()},
               EDITS.stat().st_mtime_ns if EDITS.exists() else 0,LABELS.stat().st_mtime_ns if LABELS.exists() else 0)
        if stamp!=version:
            edits=history()
            names=labels(edits)
            faces=[]
            done=failed=0
            with closing(sqlite3.connect(DB,timeout=10)) as db:
                for k,s,t,data in db.execute('select id,size,t,faces from files order by rowid'):
                    if photos.get(k)!=(s,t):continue
                    if data is None:
                        failed+=1
                        continue
                    done+=1
                    for f in json.loads(data):
                        vec=np.array(f['vec'],dtype='f')
                        if vec.shape!=(128,) or not np.isfinite(vec).all() or not vec.any():continue
                        del f['vec']
                        key=hashlib.sha256(vec.tobytes()).hexdigest()[:24]
                        faces.append((k,f,key,vec))
            groups=[]
            centers=np.zeros((len(faces),128),dtype='f')
            # Work on a permutation, then rebuild member lists in database
            # order. Keep all faces of one photo together for the exclusion
            # rule. This also keeps the earliest anchor when membership is
            # unchanged. User-provided samples and edits are applied last.
            quality={}
            for k,f,_,_ in faces:
                quality[k]=max(quality.get(k,0.),f['score'])
            last_photo=None
            used=set()
            for k,f,key,v in sorted(faces,key=lambda row: -quality[row[0]]):
                if k!=last_photo:
                    used.clear()
                    last_photo=k
                name=names.get(key,'')
                best=-1
                if groups:
                    sim=np.einsum('ij,j->i',centers[:len(groups)],v)
                    if used and not name:
                        # 'sim' belongs exclusively to this detection. Mask
                        # the occupied slots before using the same argmax
                        # path as a single face, without copying the row.
                        for taken in used:
                            sim[taken]=-1.
                        best=closest_group(groups,sim,(),name)
                        if best>=0 and sim[best]<.46:
                            best=-1
                    else:
                        best=closest_group(groups,sim,used,name)
                if best<0:
                    best=len(groups)
                    groups.append(dict(ids=[],name=name,anchors=[],members=[],quality=-1,total=v))
                else:
                    # An unpaired group borrows its first immutable vector.
                    # Never mutate a detection used by templates or edits.
                    groups[best]['total']=groups[best]['total']+v
                g=groups[best]
                used.add(best)
                if name:g['name']=name
                total=g['total']
                np.divide(total,max(math.sqrt(float(total@total)),.00001),out=centers[best])
                f['_group']=best
            del centers,quality
            named=[g['name'] for g in groups if g['name']]
            # Pure renames with distinct labels do not change membership.
            # Only true edits, templates or name collisions need all vectors
            # for a second pass once the original order has been restored.
            rebuild=(len(set(named))!=len(named) or
                     any('rename' not in e or e.get('faces') or 'add' in e or
                         'sample' in e for e in edits))
            for idx,(k,f,key,v) in enumerate(faces):
                if not rebuild:
                    faces[idx]=None
                g=groups[f.pop('_group')]
                g.setdefault('id',key)
                g['ids'].append(k)
                g['anchors'].append(key)
                g['members'].append((k,k+':'+key,f['box'],f['score']))
                if f['score']>g['quality']:
                    g.update(cover=k,box=f['box'],quality=f['score'])
            if not rebuild:
                for g in groups:
                    g['edited']=False
                    center=g.pop('total')
                    if g['name'] or len(g['ids'])>1:
                        g['_center']=center/max(math.sqrt(float(center@center)),.00001)
                groups.sort(key=lambda g:(not g['name'],-len(g['ids']),-g['quality']))
            else:
                for g in groups:g.pop('total')
                add_templates(groups,edits,photos,names,faces,items)
                merged={}
                for g in groups:
                    key=('name',g['name']) if g['name'] else ('id',g['id'])
                    if key not in merged:merged[key]=g
                    else:
                        other=merged[key]
                        other['ids']=list(dict.fromkeys(other['ids']+g['ids']))
                        other['anchors']+=g['anchors']
                        other['members']+=g['members']
                        if g['quality']>other['quality']:
                            for prop in ('cover','box','quality'): other[prop]=g[prop]
                groups=sorted(apply_edits(list(merged.values()),edits,photos,items),key=lambda g:(not g['name'],-len(g['ids']),-g['quality']))
                # Reuse the detections already decoded for this snapshot. Manual
                # membership and sample-only rows have no detection to average.
                vectors={k+':'+key:v for k,_,key,v in faces}
                for g in groups:
                    if not g['name'] and len(g['ids'])<2:continue
                    vs=[vectors[ref] for _,ref,_,_ in g['members'] if ref in vectors]
                    if vs:
                        center=np.mean(vs,axis=0)
                        g['_center']=center/max(float(np.linalg.norm(center)),.00001)
                del vectors,merged
            del faces
            signature=[(g['id'],g['name'],[(k,items[k].get('version')) for k in g['ids']]) for g in groups]
            revision=hashlib.sha256(json.dumps([signature,edits[-1]['action'] if edits else None]).encode()).hexdigest()
            cache=dict(groups=groups,revision=revision,canUndo=bool(edits),recent=recent(edits),total=len(photos),done=done,failed=failed)
            _pairs=None
            version=stamp
        return dict(cache,groups=[{k:g[k] for k in ('id','ids','name','cover','box','edited')} for g in cache['groups']])

def _suggest_pairs(groups):
    import numpy as np
    candidates=[(g,set(g['ids'])) for g in groups if '_center' in g]
    if not candidates:return []
    # With more groups there are more chances for an unrelated match.
    # Keep the two-group floor, tighten it per doubling, then cap it so
    # increasing library size cannot suppress an otherwise strong pair.
    threshold=min(.62, .36 + .04 * math.log2(max(1.,len(candidates)/2)))
    centers=np.stack([g['_center'] for g,_ in candidates])
    pairs=[]
    for i,(a,photos) in enumerate(candidates):
        # Bound temporary storage to one row. Recheck the original dot
        # product at the threshold, preserving scores and tie order.
        scores=np.einsum('ij,j->i',centers[:i],centers[i])
        for j in np.flatnonzero(scores>threshold-.0001):
            b,other=candidates[j]
            if (a['name'] and b['name']) or not photos.isdisjoint(other):continue
            score=float(centers[i]@centers[j])
            if score>threshold:pairs.append(dict(a=a['id'],b=b['id'],score=round(score,3)))
    return sorted(pairs,key=lambda t:-t['score'])[:30]


def suggestions(items):
    global _pairs
    with lock:
        current=list_groups(items)
        if 'revision' not in current:return dict(groups=[],pairs=[])
        if _pairs is None:_pairs=_suggest_pairs(cache['groups'])
        return dict(groups=[g for g in current['groups'] if g['name'] or len(g['ids'])>1],
                    pairs=[p.copy() for p in _pairs],revision=current['revision'])


def merge_suggestion(items,body):
    with lock:
        current=suggestions(items)
        if body['revision']!=current.get('revision') or not any(p['a']==body['a'] and p['b']==body['b'] for p in current['pairs']):
            raise ValueError('人物建议有变化，请重新打开')
        byid={g['id']:g for g in current['groups']}
        a,b=byid[body['a']],byid[body['b']]
        if a['name']:a,b=b,a
        return correct(items,dict(source=a['id'],target=b['id'],ids=a['ids'],revision=body['revision']))


def desktop_groups(items):
    # Keep the preview local to the desktop timeline. Never replay an edit.
    with lock:
        result = visible_groups(items)
        rows = [dict(r) for r in result.get("recent", [])]
        for row, edit in zip(rows, reversed(history()[-40:])):
            versions = dict(edit.get("versions", {}))
            for key, stamp in edit.get("bindings", {}).values():
                versions[key] = stamp
            if "sample" in edit:
                sample = edit["sample"]
                versions[sample["id"]] = sample.get("version")
            row["previewIds"] = [k for k, stamp in versions.items()
                                 if stamp and bound(items.get(k), stamp)][:4]
        return dict(result, recent=rows)


def _hidden_groups(result,prefs):
    # A regrouping may change the earliest face (the public group id).
    # Keep old hidden anchors hidden even when another face becomes first.
    hidden=set(prefs.get('people',[]))
    with lock:
        if cache and result.get('revision')==cache.get('revision'):
            for g in cache['groups']:
                if any(key in hidden for key in g['anchors']):
                    hidden.add(g['id'])
    return hidden


def visible_groups(items):
    import catalog
    data=D.parent
    result=list_groups(items)
    if (data/catalog.DB).exists():
        with catalog.connect(data) as db:
            prefs=catalog.setting(db,'preferences',{})
        if prefs.get('people'):
            hidden=_hidden_groups(result,prefs)
            result=dict(result,groups=[g for g in result['groups'] if g['id'] not in hidden])
    return result


def refresh_hidden(items):
    import catalog
    with catalog.connect(D.parent) as db:
        prefs=catalog.setting(db,'preferences',{})
    if not prefs.get('people'):return
    result=list_groups(items)
    hidden=_hidden_groups(result,prefs)
    extra={k for g in result['groups'] if g['id'] in hidden for k in g['ids']}
    if extra-set(prefs.get('hiddenIds',{})):
        with catalog.connect(D.parent) as db:
            prefs.setdefault('hiddenIds',{}).update(dict.fromkeys(extra,1))
            catalog.put(db,'preferences',prefs)
