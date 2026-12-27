"""在显式指定的隔离目录中验证人物修正，拒绝默认相册。"""
import os,json,tempfile,sys
from pathlib import Path


def isolated(name):
    value=os.environ.get(name,'').strip()
    usage=f'请先设置 {name} 为相册目录之外的绝对路径，仅使用模拟数据。用法见 README。'
    if not value or not Path(value).is_absolute():
        raise SystemExit(usage)
    try:
        directory=Path(value).resolve(strict=True)
    except (OSError,RuntimeError):
        raise SystemExit(usage) from None
    if not directory.is_dir() or directory.is_relative_to(Path(__file__).resolve().parents[1]):
        raise SystemExit(usage)
    return directory


data=isolated('ALBUM_DATA')
root=isolated('ALBUM_ROOT') if {'--sample','--serve'} & set(sys.argv) else data/'模拟媒体'
for path in (data/'人物'/'faces.sqlite',data/'索引.json'):
    if path.resolve()!=path or not path.is_file() or path.stat().st_nlink!=1:
        raise SystemExit('需要独立的合成索引。请先运行 python test_people_isolation.py')
os.environ.update(ALBUM_ROOT=str(root),ALBUM_DATA=str(data))
import app,people
if people.DB!=data/'人物'/'faces.sqlite' or app.DATA!=data or app.ROOT!=root:
    raise SystemExit('隔离目录不一致')
with tempfile.TemporaryDirectory() as directory:
    people.EDITS=Path(directory)/'test.json'
    people.LABELS=Path(directory)/'names.json'
    items=json.loads((app.DATA/'索引.json').read_text(encoding='utf8'))
    def snapshot():
        return people.list_groups(items)
    def correct(**kwargs):
        return people.correct(items,dict(revision=snapshot()['revision'],**kwargs))
    def ids(data,g):
        return set(next((a['ids'] for a in data['groups'] if a['id']==g['id']),[]))
    before=snapshot()
    a=before['groups'][0]
    b=next(g for g in before['groups'][1:] if len(set(a['ids'])-set(g['ids']))>1)
    pair=[a['id'],b['id']]
    union=ids(before,a)|ids(before,b)
    for params in [dict(target=None),dict(target='absent'),dict(target=a['id'],deleteGroup=True)]:
        try:correct(sources=pair,ids=list(union),**params)
        except ValueError:pass
        else:raise AssertionError('invalid batch')
    merged=correct(sources=pair,ids=list(union),target=b['id'])
    assert not ids(merged,a) and ids(merged,b)==union
    assert correct(undo=True)==before
    dropped=correct(sources=pair,ids=list(union),deleteGroup=True)
    assert not ids(dropped,a) and not ids(dropped,b)
    assert all(ids(before,g)==ids(dropped,g) for g in before['groups'] if g['id'] not in pair)
    assert correct(undo=True)==before
    shared=next(k for k in a['ids'] if any(k in g['ids'] for g in before['groups'][1:]))
    after=correct(source=a['id'],ids=[shared],target=None)
    assert shared not in ids(after,a)
    assert all(ids(before,g)==ids(after,g) for g in before['groups'][1:])
    assert next(g for g in after['groups'] if g['id']==a['id'])['cover']!=shared
    chosen=list(ids(after,a)-ids(after,b))[:2]
    result=correct(source=a['id'],ids=chosen,target=b['id'])
    assert ids(result,a)==ids(after,a)-set(chosen)
    assert ids(result,b)==ids(after,b)|set(chosen)
    people.cache=people.version=None
    assert snapshot()==result
    try: correct(source=a['id'],ids=chosen,target=b['id'])
    except ValueError:pass
    else:raise AssertionError('invalid source')
    assert correct(undo=True)==after
    assert correct(undo=True)==before
    print('PASS: 合照保留其他人物、批量改分组、重读持久化、无效请求保护、连续撤销',flush=True)
    seen={k for g in before['groups'] for k in g['ids']}
    noface=[k for k,x in items.items() if not x['video'] and k not in seen][:2]
    assert len(noface)==2
    add=dict(ids=noface+[shared],addTo=[a['id'],b['id']])
    added=correct(**add)
    for g in (a,b):
        assert ids(added,g)==ids(before,g)|set(add['ids'])
    assert correct(**add)==added
    people.version=people.cache=None
    assert snapshot()==added
    removed=correct(source=a['id'],target=None,ids=noface)
    assert ids(removed,a)==ids(before,a) and ids(removed,b)==ids(added,b)
    assert correct(undo=True)==added
    assert correct(undo=True)==before
    print('PASS: 无人脸照片批量归入多个人物、重复跳过、保留其他归属、重读和撤销',flush=True)
    if '--sample' in sys.argv:
        # Treat only the reference photo as present, then expose the remaining library.
        key=a['cover']
        x,y,w,h=a['box']
        box=[max(0,x),max(0,y),min(w,1-max(0,x)),min(h,1-max(0,y))]
        reference={key:items[key]}
        import sqlite3
        original_db=people.DB
        people.DB=Path(directory)/'no-face.sqlite'
        with sqlite3.connect(people.DB) as db:
            db.execute('create table files(id text primary key,size integer,t real,faces text)')
            db.execute('insert into files values(?,?,?,?)',(key,items[key]['size'],items[key]['mtime'],'[]'))
        db.close()
        assert not people.list_groups(reference)['groups']
        try:sample=people.add_sample(reference,dict(id=key,name='框选验证',box=box),app.ROOT/items[key]['path'])
        finally:people.DB=original_db
        assert sample['count']==1
        people.version=people.cache=None
        populated=snapshot()
        g=next(g for g in populated['groups'] if g['name']=='框选验证')
        assert key in g['ids'] and len(g['ids'])>1 and g['cover']==key
        print('PASS: 框选取样、重读及后续照片匹配',len(g['ids']))
        assert correct(undo=True)==before
    if '--serve' in sys.argv:
        app.INDEX=items
        app.READY=True
        app.REVISION=1
        app.LAST_SCAN=float('inf')
        class Stub: status={}
        app.ENGINE=Stub()
        server=app.ThreadingHTTPServer(('127.0.0.1',18769),app.Handler)
        import threading
        threading.Thread(target=app.supervise,args=(server,),daemon=True).start()
        app.STARTED-=130
        server.serve_forever()
