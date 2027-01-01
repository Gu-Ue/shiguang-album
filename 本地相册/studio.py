"""Shared desktop organizer. Only accessible through the local album API."""
import json
import io
import os
import secrets
import sys
import time
import subprocess
import threading
import zipfile
from pathlib import Path
from datetime import datetime
from collections import defaultdict
from contextlib import closing
import sqlite3
from PIL import Image, ImageOps, ImageDraw,ImageFont

import catalog
import organizer_history as history
import books
import insights
import file_versions as fv
import album_batch

task={}
task_lock=threading.Lock()


def rows(app,body):
    ids=album_batch.keys(body)
    versions=fv.require_versions(body,ids)
    bad=[]
    for k in ids:
        try:app.checked_item(k,versions[k])
        except (KeyError,OSError,ValueError):bad.append(k)
    if bad:raise fv.Conflict(bad,ids)
    return {k:app.INDEX[k] for k in ids}


def overview(app):
    with catalog.connect(app.DATA) as db:
        cfg=catalog.setting(db,'preferences',{})
        smart=catalog.setting(db,'smart',{})
        titles=catalog.setting(db,'books',[])
        synced=catalog.setting(db,'lastBookSync',{})
        data={h:json.loads(b) for h,b in db.execute('SELECT digest,body FROM analysis')}
        latest=next(history.entries(db),None)
    protected=set(app.document_ids())
    stats={k:{name:value for name,value in data[x['sha256']].items()
              if name!='ocr' or k not in protected and x.get('category') in ('截屏','票据','文档')}
           for k,x in app.INDEX.items() if x.get('sha256') in data}
    return dict(smart=smart,prefs=cfg,stats=stats,bookNames=titles,bookSync=synced,
                indexed=len(app.INDEX),hashed=sum(bool(x.get('sha256')) for x in app.INDEX.values()),
                models=len(insights.MODELS),missing=insights.check(app.DATA),
                undo=latest['title'] if latest and not latest['token'].startswith('old-') else '',latest=latest,job=insights.state,task=task,
                uploads=bool(getattr(hubstate(),'upload_until',0)>time.monotonic()))


def refresh(app):
    base=catalog.prior(app.DATA)
    changed=catalog.effective(app.DATA,base,owned=True)
    if set(changed)!=set(app.INDEX):raise ValueError('目录有变化，请刷新')
    app.save_json(app.DATA/'索引.json',changed)
    app.INDEX=changed
    app.REVISION+=1


def notes(db,key):
    r=db.execute('SELECT body FROM notes WHERE id=?',(key,)).fetchone()
    return json.loads(r[0]) if r else {}


def assign(db,changes):
    db.executemany('INSERT OR REPLACE INTO notes VALUES(?,?)',[(k,catalog.encode(v)) for k,v in changes.items()])


def clean(value,n=64):
    if not isinstance(value,str) or len(value)>n:raise ValueError(f'请填写不超过 {n} 个字符的文字')
    return value.strip()


def annotate(app,selected,patch):
    """Apply only fields changed in the inspector, in one undoable transaction."""
    fields={'tags','untag','rating','reject','hide','note','category'}
    if not isinstance(patch,dict) or not patch or patch.keys()-fields:
        raise ValueError('请核对编辑内容')
    values={}
    for key,value in patch.items():
        if key in ('tags','untag'):
            if not isinstance(value,list) or len(value)>50:raise ValueError('每次最多修改 50 个标签')
            value=list(dict.fromkeys(clean(t) for t in value if clean(t)))
        elif key=='rating':
            if type(value)!=int or not 0<=value<=5:raise ValueError('请选择 0 到 5 星')
        elif key in ('reject','hide'):
            if type(value)!=bool:raise ValueError('请确认标记状态')
        elif key=='note':value=clean(value,1000)
        elif value not in ('','自动','截屏','表情','证件','文档','票据'):raise ValueError('分类无效')
        values[key]=value
    add=values.pop('tags',[])
    remove=set(values.pop('untag',[]))
    if remove.intersection(add):raise ValueError('同一标签不能同时添加和移除')
    with catalog.connect(app.DATA) as db:
        db.execute('BEGIN IMMEDIATE')
        before,updates={},{}
        for k in selected:
            old=notes(db,k)
            note=dict(old,**values)
            if note.get('category')=='自动':note.pop('category')
            if note.get('category')=='证件':note.pop('notDocument',None)
            if add or remove:
                note['tags']=list(dict.fromkeys([t for t in old.get('tags',[]) if t not in remove]+add))
            if any(note.get(f,history.DEFAULT.get(f))!=old.get(f,history.DEFAULT.get(f)) for f in fields-{'untag'}):
                before[k],updates[k]=old,note
        if not updates:return None
        change=history.record(db,app,f'编辑照片资料 · {len(updates)} 项',before,updates)
        assign(db,updates)
    refresh(app)
    return change


def correct_documents(app,selected,remove):
    if type(remove) is not bool:
        raise ValueError('请选择移出或恢复证件')
    hints=app.DATA/'证件保护.json'
    try:
        flags=json.loads(hints.read_text('utf8'))
        if not isinstance(flags,dict):raise ValueError
    except FileNotFoundError:
        flags={}
    except (OSError,ValueError) as exc:
        raise ValueError('无法读取证件保护状态，请刷新后重试') from exc
    with catalog.connect(app.DATA) as db:
        db.execute('BEGIN IMMEDIATE')
        before,updates={},{}
        for key,row in selected.items():
            old=notes(db,key)
            current=catalog.is_document(flags,row,old)
            if current!=remove or (not remove and old.get('notDocument') is not True):
                raise ValueError('证件状态已变化，请刷新后重新选择')
            updated=old.copy()
            if remove:
                if old.get('category')=='证件':updated.pop('category')
                updated['notDocument']=True
            else:
                updated.pop('notDocument')
                if not flags.get(catalog.tag(row)):updated['category']='证件'
            before[key],updates[key]=old,updated
        title=('移出证件' if remove else '恢复证件')+f' {len(updates)} 项'
        change=history.record(db,app,title,before,updates)
        assign(db,updates)
    refresh(app)
    return change


def edit(app,body):
    selected=rows(app,body)
    field=body['field']
    value=body['value']
    if field=='annotation':return annotate(app,selected,value)
    if field=='notDocument':return correct_documents(app,selected,value)
    if field=='folderAlbums':
        # Only accept a current, indexed album key. This is membership metadata, never a filesystem destination.
        if (not isinstance(value,list) or len(value)!=1 or not isinstance(value[0],str)
                or not value[0] or not any(x.get('album')==value[0] for x in list(app.INDEX.values()))):
            raise ValueError('相册已变化，请刷新后重新选择')
    elif field in ('albums','tags'):
        value=list(dict.fromkeys(clean(v) for v in value if clean(v)))
        if not value or len(value)>50:raise ValueError('请填写标签或相册名')
    elif field=='rating':
        if type(value)!=int or not 0<=value<=5:raise ValueError('请选择 0 到 5 星')
    elif field in ('hide','reject'):
        if type(value)!=bool:raise ValueError('请确认标记状态')
    elif field=='date':
        if value:datetime.strptime(value,'%Y-%m-%d')
        elif value!='':raise ValueError('日期无效')
    elif field=='note':value=clean(value,1000)
    elif field=='category':
        if value not in ('','自动','截屏','表情','证件','文档','票据'):raise ValueError('分类无效')
    else:raise ValueError('未知字段')
    with catalog.connect(app.DATA) as db:
        db.execute('BEGIN IMMEDIATE')
        before={k:notes(db,k) for k in selected}
        updates={}
        for k,x in selected.items():
            n=before[k].copy()
            if field in ('albums','tags','folderAlbums'):
                if field=='folderAlbums' and not body.get('remove') and x.get('album')==value[0]:
                    continue
                old=n.get(field,[])
                n[field]=[t for t in old if t not in value] if body.get('remove') else list(dict.fromkeys(old+value))
            elif field=='date':
                if value:n['date']=value+x['date'][10:]
                else:n.pop('date',None)
            elif field=='category' and value=='自动':n.pop(field,None)
            elif field=='category' and value=='证件':
                n.pop('notDocument',None)
                n[field]=value
            else:n[field]=value
            default=history.DEFAULT.get(field)
            if n.get(field,default)!=before[k].get(field,default):
                updates[k]=n
        if not updates:return None
        title=history.edit_title(field,body.get('remove'),value,len(updates))
        change=history.record(db,app,title,{k:before[k] for k in updates},updates)
        assign(db,updates)
    refresh(app)
    return change


def dedup(app,body):
    chosen=rows(app,body)
    keep=body['keep']
    if keep not in chosen or len(chosen)<2 or body.get('confirm')!='TRASH_COPIES':
        raise ValueError('请选择保留的照片并确认')
    groups=insights.clusters(app.INDEX,overview(app)['stats'],app.favorite_ids())
    if not any(set(g['ids'])==set(chosen) for g in groups):raise ValueError('分组已变化，请重新选择')
    discard=[k for k in chosen if k!=keep]
    if any(k in app.document_ids() or chosen[k].get('category')=='证件' for k in discard):
        raise ValueError('受保护的证件请单独检查')
    stars=app.read_favorites()
    saved=app.FAVORITE_KEYS[keep]
    with catalog.connect(app.DATA) as db:
        db.execute('BEGIN IMMEDIATE')
        n=notes(db,keep)
        merged=n.copy()
        for field in ('albums','tags'):
            combined=sorted(set(t for k in chosen for t in notes(db,k).get(field,[])))
            if combined:merged[field]=combined
        was=saved in stars
        want=any(app.FAVORITE_KEYS[k] in stars for k in chosen)
        for k,x in chosen.items():
            with fv.Pin(app.safe_path(x['path']),k,x['version'],modify=False) as pin:
                if pin.digest()!=x['sha256']:raise ValueError('照片内容有变化，请重新扫描')
        before={x['trashId'] for x in album_batch.trash_entries(app.TRASH)}
        with fv.Pin(app.safe_path(chosen[keep]['path']),keep,chosen[keep]['version'],modify=False):
            album_batch.run(app.batch_context(),'delete',dict(ids=discard,versions=body['versions']))
        removed={}
        try:
            for x in album_batch.trash_entries(app.TRASH):
                if x['trashId'] not in before and x['id'] in discard:
                    removed[x['trashId']]={f:x[f] for f in ('name','path','id','version','trashVersion')}
            if len(removed)!=len(discard):raise ValueError('回收站记录异常，请核对')
            change=history.record(db,app,f'重复清理 · 保留 1 项，移入回收站 {len(discard)} 项',
                {keep:n},{keep:merged},cleanup=dict(copies=removed,fav=saved,was=was,want=want))
            assign(db,{keep:merged})
            if want and not was:app.save_json(app.DATA/'个人收藏.json',sorted(stars|{saved}))
            db.commit()
        except Exception:
            if removed:album_batch.run(app.batch_context(),'restore',dict(ids=list(removed),versions={k:x['trashVersion'] for k,x in removed.items()}))
            if want and not was:app.save_json(app.DATA/'个人收藏.json',sorted(stars))
            raise
    app.scan()
    return change


def undo(app,token):
    title,rescan=history.undo(app,token)
    if rescan:app.scan()
    else:refresh(app)
    return title


def write_settings(app,body):
    name='smart' if body['action']=='smart' else 'preferences'
    with catalog.connect(app.DATA) as db:
        db.execute('BEGIN IMMEDIATE')
        previous=catalog.setting(db,name,{})
        cfg=json.loads(catalog.encode(previous))
        label='重置回忆设置' if body.get('reset') else '回忆中隐藏人物' if 'person' in body else '回忆中排除日期'
        if name=='smart':
            title=clean(body['title'])
            if not title:raise ValueError('请填写相册名')
            verb='移除' if body.get('remove') else '修改' if title in previous else '新建'
            label=verb+'智能相册「'+title+'」'
            if body.get('remove'):cfg.pop(title,None)
            else:
                cfg[title]={k:clean(body['filter'].get(k,''),300) for k in ('query','mode','start','end','rating','album','tag','category','folder')}
                cfg[title]['chat']=body['filter'].get('chat') is True
        elif body.get('reset'):
            cfg={}
        elif 'person' in body:
            groups=app.people.list_groups(app.INDEX.copy())['groups']
            found=next((g for g in groups if g['id']==body['person']),None)
            if not found:raise ValueError('未找到人物')
            hidden=cfg.setdefault('people',[])
            if found['id'] not in hidden:hidden.append(found['id'])
            cfg.setdefault('hiddenIds',{}).update(dict.fromkeys(found['ids'],1))
        else:
            def memory_day(key, label):
                raw=body.get(key)
                if not isinstance(raw,str) or not raw.strip():
                    raise ValueError('请填写'+label)
                try:
                    return datetime.strptime(raw.strip(),'%Y-%m-%d').date().isoformat()
                except ValueError:
                    raise ValueError(label+'无效，请按 2026-01-01 的格式填写') from None
            a,b=memory_day('start','开始日期'),memory_day('end','结束日期')
            if a>b:raise ValueError('结束日期不能早于开始日期')
            if [a,b] not in cfg.setdefault('ranges',[]):cfg['ranges'].append([a,b])
            label+=' '+a+' 至 '+b
        change=history.record(db,app,label,{},{},settings={name:[previous,cfg]})
        if not change:return None
        catalog.put(db,name,cfg)
    refresh(app)
    return change


def hubstate():
    obj=sys.modules.get('phone_control')
    return obj.hub.state if obj else None


def do_task(fn):
    if not task_lock.acquire(False):raise ValueError('请等待当前任务完成')
    task.clear()
    task.update(running=True)
    def run():
        try:task['message']=str(fn())
        except Exception as exc:task.update(message=str(exc),error=True)
        finally:
            task['running']=False
            task_lock.release()
    threading.Thread(target=run,daemon=True).start()
    return dict(started=True)


def export_folder(app):
    folder=app.DATA/'分享导出'
    if folder.resolve()!=folder:raise ValueError('导出目录异常')
    folder.mkdir(exist_ok=True)
    return folder


def draw_watermark(im, purpose):
    draw = ImageDraw.Draw(im, 'RGBA')
    width = im.width - 2 * max(2, im.width // 32)
    size = max(12, min(im.height // 5, im.width // max(24, len(purpose) + 4)))
    # Measure visible glyphs, including side bearings. A short image may
    # have room for just one complete copy instead of three cropped ones.
    while size >= 6:
        try:
            font = ImageFont.truetype('msyh.ttc', size)
        except OSError:
            if not purpose.isascii():
                raise ValueError('缺少中文字体，未导出证件副本')
            font = ImageFont.load_default()
        lines = []
        for part in purpose.splitlines():
            left, _, right, _ = font.getbbox(part)
            if right - left <= width:
                lines.append(part)
                continue
            line = ''
            for char in part:
                left, _, right, _ = font.getbbox(line + char)
                if line and right - left > width:
                    lines.append(line)
                    line = ''
                line += char
            lines.append(line)
        text = '\n'.join(lines)
        style = dict(font=font, spacing=max(1, size // 6), align='center')
        left, top, right, bottom = draw.multiline_textbbox((0, 0), text, **style)
        height = bottom - top
        if right - left <= width and height <= im.height - 4:
            positions = (0.2, 0.5, 0.8) if height <= im.height * 0.26 else (0.5,)
            x = (im.width - right - left) // 2
            for ratio in positions:
                y = round(im.height * ratio - (bottom + top) / 2)
                draw.multiline_text((x, y), text, fill=(150, 34, 24, 125), **style)
            return
        size = max(6, size * 3 // 4) if size > 6 else 0
    raise ValueError('图片太小，无法完整显示用途水印，请缩短用途或使用更大的照片')


def export(app,selected,mode,share=False,watermark=''):
    if not selected:raise ValueError('请先选择照片或视频')
    if share and (not hubstate() or not sys.modules['phone_control'].hub.host):
        raise ValueError('请先开启电脑无线连接')
    if mode not in ('原图','微信','去定位','证件'):raise ValueError('请选择导出方式')
    if mode!='原图' and any(x['video'] for x in selected.values()):raise ValueError('视频仅支持原件导出，可能携带定位')
    if mode=='证件':
        watermark=clean(watermark,60)
        if not watermark:raise ValueError('请填写证件用途水印')
    folder=export_folder(app)
    final=folder/(datetime.now().strftime('%Y%m%d-%H%M%S')+'-'+mode+'-'+secrets.token_hex(3)+'.zip')
    tmp=final.with_suffix('.partial')
    owned=False
    try:
        with zipfile.ZipFile(tmp,'x',allowZip64=True,strict_timestamps=False) as z:
            owned=True
            for i,(k,x) in enumerate(selected.items(),1):
                p=app.safe_path(x['path'])
                with fv.Pin(p,k,x['version'],modify=False) as pin:
                    if mode=='原图':z.write(p,f'{i:04}-{p.name}')
                    else:
                        src=io.BytesIO(app.visual_search.preview(p)) if p.suffix.lower()=='.nef' else p
                        with Image.open(src) as im:
                            if getattr(im,'is_animated',False):raise ValueError('动图请选择原图导出')
                            im=ImageOps.exif_transpose(im).convert('RGB')
                            im.info.clear()
                            if mode=='微信':im.thumbnail((1920,1920),Image.Resampling.LANCZOS)
                            if mode=='证件':
                                draw_watermark(im,watermark)
                            with io.BytesIO() as buf:
                                im.save(buf,'JPEG',quality=83 if mode=='微信' else 96)
                                z.writestr(f'{i:04}.jpg',buf.getvalue())
                    pin.verify()
        with zipfile.ZipFile(tmp) as z:
            if z.testzip():raise IOError('压缩文件校验失败')
        tmp.rename(final)
    except FileNotFoundError as exc:
        raise ValueError('导出未完成，文件或目录已移走。请刷新图库，检查所选文件后重试。') from exc
    except PermissionError as exc:
        raise ValueError('导出未完成。请检查文件占用和导出目录的写入权限后重试。') from exc
    finally:
        if owned and tmp.is_file():tmp.unlink()
    if share:
        st=hubstate()
        if not st or not sys.modules['phone_control'].hub.host:return f'无线连接已关闭，未分享。已保存到 {final}'
        code=secrets.token_urlsafe(28)
        st.shared=(code,time.monotonic()+600,final,fv.version(code,final.stat()))
        return 'https://'+sys.modules['phone_control'].hub.host+':18765/share/'+code
    return str(final)


def handle(app,body):
    action=body.get('action')
    if action=='status':return dict(job=insights.state,task=task)
    if action=='overview':return overview(app)
    if action=='renameAlbum':return books.rename(app,body)
    if action=='book':
        title=books.title(body['name'])
        if body.get('ids'):rows(app,body)
        return books.add(app,{title:body.get('ids',[])})
    if action=='fileInfo':
        selected=rows(app,body)
        if len(selected)!=1:raise ValueError('请选择一项')
        x=next(iter(selected.values()))
        return dict(id=x['id'],sha256=x.get('sha256',''),path=x['path'])
    if action=='history':return history.history(app,body)
    if action=='edit':return dict(ok=True,change=edit(app,body))
    elif action=='undo':return dict(ok=True,undone=undo(app,body.get('token')))
    elif action in ('smart','preferences'):return dict(ok=True,change=write_settings(app,body))
    elif action=='dedup':return dict(ok=True,change=dedup(app,body))
    elif action in ('duplicates','events'):
        stats=overview(app)['stats']
        stars=set(app.favorite_ids())
        protected=set(app.document_ids())
        items={k:x for k,x in app.INDEX.items() if k not in protected and x.get('category')!='证件'}
        result={'serial':body.get('serial')}
        if body.get('automatic') is True and body.get('client') in ('native','desktop'):
            result['job']=insights.start(app,False,automatic=True,stats=stats)
        if action=='events':
            return dict(result,groups=insights.events(app.DATA,items,stats,stars))
        groups=insights.clusters(items,stats,stars)
        if body.get('client') in ('native','desktop'):
            seen={k for g in groups for k in g['ids']}
            latest={}
            for x in sorted(items.values(),key=lambda row:row['date'],reverse=True):
                if x['id'] in seen or x['video'] or x.get('category') or x.get('dateSource')!='拍摄时间':continue
                when=datetime.fromisoformat(x['date'])
                last=latest.get(x['album'])
                if last and (last[0]-when).total_seconds()<=5:
                    group=last[1]
                    if len(group['ids'])==1:groups.append(group)
                    group['ids'].append(x['id'])
                else:group=dict(type='连续拍摄',ids=[x['id']])
                latest[x['album']]=(when,group)
            for group in groups:
                if group['type']=='连续拍摄':
                    group['ids'].sort(key=lambda k:insights.quality(k,items,stats,stars),reverse=True)
        return dict(result,groups=groups)
    elif action=='people':return app.people.suggestions(app.INDEX.copy())
    elif action=='merge':app.people.merge_suggestion(app.INDEX.copy(),body)
    elif action in ('ocr','analyze'):return insights.start(app,action=='ocr')
    elif action=='export':
        selected=rows(app,body)
        return do_task(lambda:export(app,selected,body['mode'],body.get('share'),body.get('watermark','')))
    elif action=='revoke':
        state=hubstate()
        if state is not None:state.shared=None
        if str(task.get('message','')).startswith('https://'):
            task['message']='临时分享已撤销，导出的文件仍保留在本机。'
    elif action=='folder':os.startfile(str(export_folder(app)))
    elif action in ('key','restore','offsite','identity'):
        subprocess.Popen([sys.executable,str(app.APP/'recovery.py'),'--'+action],creationflags=0x08000000)
    elif action=='backup':
        if app.ROOT!=app.APP.parent or app.DATA!=app.APP/'数据':raise ValueError('请在正式图库备份')
        import 相册备份
        return do_task(相册备份.backup)
    elif action=='uploads':
        st=hubstate()
        if not st:raise ValueError('请先在「连接手机」中开启局域网')
        import phone_control
        if not phone_control.hub.host or phone_control.b.overlay_ip(phone_control.hub.host):raise ValueError('导入只允许局域网')
        phone_control.hub.handle(dict(action='receive' if body.get('enable') else 'pause'),app.REVISION)
    else:raise ValueError('不支持的操作')
    return dict(ok=True)
