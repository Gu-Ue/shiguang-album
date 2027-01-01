"""Local desktop history. The token identifies what was previewed, never a row number."""
from datetime import datetime
from itertools import islice
import json
import secrets

import album_batch
import catalog
import file_versions as fv


PAGE = 12
CONFLICT = '记录已变化，请重新查看最近操作'
LABEL = dict(notDocument='移出证件', albums='相册', folderAlbums='文件夹相册', tags='标签', rating='评分', date='显示日期', category='分类',
             note='备注', hide='从回忆隐藏', reject='待删', books='相册列表', smart='智能相册',
             preferences='回忆设置', people='隐藏人物', ranges='隐藏日期', hiddenIds='隐藏的照片',
             start='开始日期', end='结束日期', query='关键词', folder='文件夹', mode='范围',
             chat='聊天图片', album='相册', tag='标签')
DEFAULT = dict(notDocument=False, note='', tags=[], albums=[], folderAlbums=[], rating=0, hide=False, reject=False)


def text(field, v):
    if isinstance(v, bool):
        return '是' if v else '否'
    if field in ('people', 'hiddenIds'):
        return str(len(v or [])) + (' 人' if field == 'people' else ' 项')
    if isinstance(v, dict):
        return '，'.join(f'{LABEL.get(k,k)} · {text(k,x)}' for k,x in v.items() if x) or '无'
    if isinstance(v, list):
        return '、'.join(map(str,v)) or '无'
    if field == 'rating':
        # Smart rules store display labels, photo edits store a number.
        if isinstance(v, str) and v and not v.isdecimal():
            return v
        return f'{v} 星' if v else '未评分'
    return str(v) if v else '未设置'


def short(values):
    return '、'.join(values)[:36] + ('…' if len('、'.join(values)) > 36 else '')


def edit_title(field, remove, value, amount):
    if field in ('tags','albums','folderAlbums'):
        action = ('移除' if remove else '添加') + '标签' if field == 'tags' else ('移出相册' if remove else '加入相册')
        return f'{amount} 项 · {action}「{short(value)}」'
    if field == 'note':
        return ('修改' if value else '清空') + f' {amount} 项备注'
    if field in ('reject','hide'):
        return ('设置' if value else '取消') + f' {amount} 项「{LABEL[field]}」'
    target = text(field,value) if value is not None and value != '' else '自动'
    return f'{amount} 项 · {LABEL[field]}改为{target}'


def difference(before, after):
    return {f:[before.get(f),after.get(f)] for f in sorted(before.keys() | after.keys())
            if before.get(f) != after.get(f)}


def record(db, app, title, before, after, *, settings=None, source='电脑', cleanup=None):
    changes = {}
    protected = set(app.document_ids())
    for key, old in before.items():
        patch = difference(old,after[key])
        if not patch and not cleanup:
            continue
        x = app.INDEX[key]
        changes[key] = dict(patch=patch, version=x['version'], name=x['name'],
                            date=x.get('originalDate',x['date']), sensitive=key in protected or x.get('category')=='证件' or 'notDocument' in patch)
    settings = {k:v for k,v in (settings or {}).items() if v[0]!=v[1]}
    if not changes and not settings:
        return None
    meta = dict(token=secrets.token_hex(16), title=title, source=source,
                time=datetime.now().strftime('%Y-%m-%d %H:%M:%S'))
    payload = dict(meta=meta, changes=changes, settings=settings, cleanup=cleanup)
    db.execute('INSERT INTO undo(kind,body) VALUES(?,?)',(title,catalog.encode(payload)))
    db.execute('DELETE FROM undo WHERE seq<=(SELECT MAX(seq)-100 FROM undo)')
    return meta


def entries(db):
    # Don't send snapshots, file paths or opaque favorite keys to the UI.
    for seq,title,raw in db.execute("SELECT seq,kind,json_extract(body,'$.meta') FROM undo ORDER BY seq DESC LIMIT 100"):
        yield json.loads(raw) if raw else dict(token='old-'+str(seq),title=title,time='时间未知',source='旧版')


def head(db):
    row = db.execute('SELECT seq,body FROM undo ORDER BY seq DESC LIMIT 1').fetchone()
    if not row:
        raise ValueError('没有可撤销的整理操作')
    return row[0],json.loads(row[1])


def comparison(field,pair,x):
    def fmt(value):
        if field=='date':
            return (value or x['date'])[:10] + ('（自动）' if not value else '')
        if field=='category' and value is None:
            return '自动'
        if field=='note' and isinstance(value,str):
            return value or '空白'
        return text(field,DEFAULT.get(field) if value is None else value)
    def display(v):
        return '无归属' if field=='albums' and not v else fmt(v)
    return dict(label=LABEL[field],previous=display(pair[0]),result=display(pair[1]))


def describe(field,pair,x):
    item=comparison(field,pair,x)
    return f"{item['label']}　{item['previous']} → {item['result']}"


def details(app, value):
    for field,(old,new) in value['settings'].items():
        if field=='books':
            removed=sorted(set(old)-set(new))
            if removed:
                origin='、'.join(removed)
                target='、'.join(sorted(set(new)-set(old)))
                yield dict(name='相册改名',detail=origin+' → '+target,values=[dict(label='名称',previous=origin,result=target)])
                continue
            yield dict(name='新增相册',detail='撤销将移除本次新建的相册，不删除原件\n'+'、'.join(sorted(set(new)-set(old))))
        else:
            for k,pair in difference(old,new).items():
                title = '智能相册「'+k+'」' if field=='smart' else LABEL.get(k,k)
                yield dict(name=title,detail=' → '.join(text(k,v) for v in pair),
                           values=[dict(label=title,previous=text(k,pair[0]),result=text(k,pair[1]))])
    clean=value['cleanup']
    protected=set(app.document_ids())
    for k,x in value['changes'].items():
        current=app.INDEX.get(k,{})
        secret=x['sensitive'] or k in protected or current.get('category')=='证件' or '证件' in x['patch'].get('category',[])
        lines=[describe(f,v,x) for f,v in x['patch'].items()]
        if clean:
            lines.insert(0,'保留项 · 收藏　'+('是' if clean['was'] else '否')+' → '+('是' if clean['want'] else '否'))
        if secret:
            yield dict(name='受保护项目',detail='隐藏预览 · '+ '、'.join(LABEL[f] for f in x['patch']))
        else:
            same=current.get('version')==x['version']
            values=[comparison(f,v,x) for f,v in x['patch'].items()]
            if clean:
                values.insert(0,dict(label='保留项 · 收藏',previous='是' if clean['was'] else '否',result='是' if clean['want'] else '否'))
            yield dict(name=x['name'],detail='\n'.join(lines),values=values,photo=k if same else '',version=x['version'])
    if clean:
        for copy in clean['copies'].values():
            yield dict(name=copy['name'],detail='回收站 → 原位置 · 将恢复副本',
                       values=[dict(label='副本位置',previous='原位置',result='回收站')])


def history(app,body):
    with catalog.connect(app.DATA) as db:
        db.execute('BEGIN')
        rows=list(entries(db))
        token=body.get('token')
        if token is None:
            return dict(records=rows)
        if token=='latest':
            if not rows:raise ValueError('没有可撤销的整理操作')
            token=rows[0]['token']
        meta=next((x for x in rows if x['token']==token),None)
        if not meta:raise ValueError(CONFLICT)
        if token.startswith('old-'):
            return dict(meta=meta,items=[],reason='旧版记录缺少改后值，无法安全撤销，已保留记录。')
        raw=db.execute("SELECT body FROM undo WHERE json_extract(body,'$.meta.token')=?",(token,)).fetchone()
        value=json.loads(raw[0])
        page=body.get('page',0)
        if type(page)!=int or page<0:raise ValueError('页码无效')
        start=page*PAGE
        items=list(islice(details(app,value),start,start+PAGE))
        total=len(value['changes'])+len((value['cleanup'] or {}).get('copies',{}))
        total+=sum(1 if f=='books' else len(difference(*pair)) for f,pair in value['settings'].items())
        reason='' if token==rows[0]['token'] else '请先撤销排在这条记录上方的操作'
        effect='将恢复左侧原值，原文件不变'
        if value['cleanup']:
            effect='将恢复回收站中的副本，并还原合并前的收藏和相册、标签'
            if value.get('recovering'):effect='上次恢复未完成，将重新核对后续做。'+effect
        return dict(meta=meta,items=items,total=total,page=page,more=start+PAGE<total,reason=reason,effect=effect)


def check_patch(db,app,value):
    changes={}
    settings={}
    for k,x in value['changes'].items():
        try:
            app.checked_item(k,x['version'])
        except (KeyError,ValueError,OSError):
            raise ValueError('涉及的照片缺失或版本变化，请扫描后核对')
        row=db.execute('SELECT body FROM notes WHERE id=?',(k,)).fetchone()
        note=json.loads(row[0]) if row else {}
        for f,(old,new) in x['patch'].items():
            if note.get(f)!=new:raise ValueError(CONFLICT)
            if old is None:note.pop(f,None)
            else:note[f]=old
        changes[k]=note
    for field,(old,new) in value['settings'].items():
        current=catalog.setting(db,field,[] if field=='books' else {})
        if field=='books':
            if current!=new:raise ValueError(CONFLICT)
            settings[field]=old
        else:
            # Restore only affected settings; retain unrelated new rules.
            for key,(prior,expected) in difference(old,new).items():
                if current.get(key)!=expected:raise ValueError(CONFLICT)
                if prior is None:current.pop(key,None)
                else:current[key]=prior
            settings[field]=current
    return changes,settings


def undo(app,token):
    with app.LOCK,catalog.connect(app.DATA) as db:
        db.execute('BEGIN IMMEDIATE')
        seq,value=head(db)
        if not token or value.get('meta',{}).get('token')!=token:
            raise ValueError(CONFLICT)
        clean=value['cleanup']
        changes,settings=check_patch(db,app,value)
        retry=bool(value.get('recovering'))
        if clean and not retry:
            if (clean['fav'] in app.read_favorites())!=clean['want']:
                raise ValueError('保留项的收藏状态已变，请核对后重试')
            pending_copies(app,clean,False)
            # Journal survives process interruption; retries verify each restored file.
            value['recovering']=True
            db.execute('UPDATE undo SET body=? WHERE seq=?',(catalog.encode(value),seq))
            db.commit()
            db.execute('BEGIN IMMEDIATE')
            if head(db)!=(seq,value):raise ValueError(CONFLICT)
            changes,settings=check_patch(db,app,value)

        def commit():
            for k,note in changes.items():
                if note:
                    db.execute('INSERT OR REPLACE INTO notes VALUES(?,?)',(k,catalog.encode(note)))
                else:
                    db.execute('DELETE FROM notes WHERE id=?',(k,))
            for field,old in settings.items():
                catalog.put(db,field,old)
            db.execute('DELETE FROM undo WHERE seq=?',(seq,))
            db.commit()

        if not clean:
            commit()
        else:
            try:
                restore_files(app,clean,commit,retry)
            except fv.Conflict as error:
                if not retry and not error.result.get('rollbackFailed'):
                    # A fully compensated attempt is not an interrupted restore.
                    db.rollback()
                    db.execute('BEGIN IMMEDIATE')
                    if head(db)!=(seq,value):raise ValueError(CONFLICT)
                    value.pop('recovering',None)
                    db.execute('UPDATE undo SET body=? WHERE seq=?',(catalog.encode(value),seq))
                    db.commit()
                raise
    return value['meta']['title'],bool(clean)


def pending_copies(app,clean,retry):
    pending={}
    for rid,x in clean['copies'].items():
        try:
            if (app.TRASH/rid/'原文件').exists():
                _,_,actual=album_batch.trash_item(app.TRASH,rid)
                if actual!=x['trashVersion']:raise ValueError()
                pending[rid]=actual
            else:
                if not retry:raise ValueError()
                # Only accept an already restored original with the same file identity.
                fv.check(app.safe_path(x['path']),x['id'],x['version'])
        except (ValueError,OSError,KeyError):
            raise ValueError('副本「'+x['name']+'」已变化或不在回收站，无法安全恢复，请核对原位置')
    return pending


def restore_files(app,clean,commit,retry):
    stars=set(app.read_favorites())
    key=clean['fav']
    if (key in stars)!=clean['want'] and not (retry and (key in stars)==clean['was']):
        raise ValueError('保留项的收藏状态已变，请核对后重试')
    pending=pending_copies(app,clean,retry)
    def finish():
        change=clean['want'] and not clean['was'] and key in stars
        if change:app.save_json(app.DATA/'个人收藏.json',sorted(stars-{key}))
        try:commit()
        except Exception:
            if change:app.save_json(app.DATA/'个人收藏.json',sorted(stars))
            raise
    if pending:
        album_batch.run(app.batch_context(),'restore',dict(ids=list(pending),versions=pending),on_finish=finish)
    else:finish()
