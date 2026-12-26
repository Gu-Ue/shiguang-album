"""Sync virtual album titles and additions. Media files never change here."""
import json
from datetime import datetime

import catalog


def title(value):
    if not isinstance(value,str):
        raise ValueError('请填写相册名称')
    name=value.strip()
    if not name or len(name)>64 or any(ord(c)<32 for c in name):
        raise ValueError('请填写 1 到 64 个字符的相册名')
    return name


def snapshot(app):
    with app.LOCK,catalog.connect(app.DATA) as db:
        books={n:[] for n in catalog.setting(db,'books',[])}
        for k,raw in db.execute('SELECT id,body FROM notes'):
            if k in app.INDEX:
                for name in json.loads(raw).get('albums',[]):
                    books.setdefault(name,[]).append(k)
        return books


def add(app,changes,source='电脑'):
    """Idempotent union. A phone can add memberships, never replace another device's list."""
    import studio
    if not isinstance(changes,dict) or not 1<=len(changes)<=500:
        raise ValueError('无效相册清单')
    with app.LOCK:
        if app.SCANNING or not app.INDEX and not app.READY:
            raise ValueError('请等待电脑扫描完成')
        pending={}
        for name,ids in changes.items():
            name=title(name)
            if not isinstance(ids,list) or any(not isinstance(k,str) or k not in app.INDEX for k in ids):
                raise ValueError('部分照片已不在电脑图库，请更新预览')
            for k in ids:
                pending.setdefault(k,set()).add(name)
        with catalog.connect(app.DATA) as db:
            db.execute('BEGIN IMMEDIATE')
            names=set(catalog.setting(db,'books',[]))
            titles={title(t) for t in changes}
            touched=not titles.issubset(names)
            if touched:catalog.put(db,'books',sorted(names|titles))
            edits={}
            before={}
            for k,new in pending.items():
                note=studio.notes(db,k)
                prior=note.get('albums',[])
                if not new.issubset(prior):
                    before[k]=note.copy()
                    note['albums']=prior+sorted(new-set(prior))
                    edits[k]=note
            change=None
            if touched or edits:
                label='同步手机相册' if source!='电脑' else '加入相册' if edits else '新建相册'
                affected=titles-names
                for k,note in edits.items():
                    affected.update(set(note['albums'])-set(before[k].get('albums',[])))
                summary=label+'「'+studio.history.short(sorted(affected))+'」'
                if edits:summary+=f' · {len(edits)} 项'
                change=studio.history.record(db,app,summary,before,edits,source=source,
                    settings={'books':[sorted(names),sorted(names|titles)]})
                studio.assign(db,edits)
            if source!='电脑':
                catalog.put(db,'lastBookSync',dict(source=source,time=datetime.now().strftime('%Y-%m-%d %H:%M')))
        if edits or touched:
            if app.READY:studio.refresh(app)
            else:
                # A one-off USB sync process has no desktop engine.
                app.INDEX=catalog.effective(app.DATA,catalog.prior(app.DATA))
        return dict(ok=True,changed=len(edits),**(dict(change=change) if source=="电脑" else {}))
