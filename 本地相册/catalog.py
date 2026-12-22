"""Persistent media identities. Path, content and the mutation guard have separate roles."""
import hashlib
import json
import secrets
import sqlite3
from collections import defaultdict
from contextlib import contextmanager
from pathlib import Path
import file_versions as fv

DB = '图库.sqlite'


@contextmanager
def connect(data):
    db = sqlite3.connect(data/DB, timeout=20)
    try:
        db.executescript("""
        CREATE TABLE IF NOT EXISTS media(id TEXT PRIMARY KEY, path TEXT, sig TEXT,
            digest TEXT, active INTEGER, info TEXT NOT NULL);
        CREATE INDEX IF NOT EXISTS live_files ON media(active,path);
        CREATE INDEX IF NOT EXISTS fingerprints ON media(digest);
        CREATE TABLE IF NOT EXISTS notes(id TEXT PRIMARY KEY, body TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS settings(name TEXT PRIMARY KEY, body TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS undo(seq INTEGER PRIMARY KEY, kind TEXT, body TEXT);
        CREATE TABLE IF NOT EXISTS analysis(digest TEXT PRIMARY KEY, body TEXT);
        """)
        with db:
            yield db
    finally:
        db.close()


def encode(v):
    return json.dumps(v, ensure_ascii=False, separators=(',', ':'))


def setting(db, name, default=None):
    result=db.execute('SELECT body FROM settings WHERE name=?',(name,)).fetchone()
    return json.loads(result[0]) if result else default


def put(db, name, value):
    db.execute('INSERT OR REPLACE INTO settings VALUES(?,?)',(name,encode(value)))


def legacy_tag(row):
    return hashlib.sha256(f"{row['id']}:{row['mtime']}:{row['size']}".encode()).hexdigest()[:32]


def tag(row):
    return row.get('stableTag') or legacy_tag(row)


def prior(data):
    with connect(data) as db:
        if setting(db,'initialized'):
            return {k:json.loads(info) for k,info in db.execute('SELECT id,info FROM media WHERE active=1')}
    path=data/'索引.json'
    return json.loads(path.read_text('utf8')) if path.exists() else {}


def identify(data,root,files,old):
    # Match existing physical objects before trying to infer cross-volume moves.
    with connect(data) as db:
        existing={k:(p,s,h,json.loads(info)) for k,p,s,h,info in db.execute(
            'SELECT id,path,sig,digest,info FROM media')}
    by_sig=defaultdict(list)
    by_path={r['path']:k for k,r in old.items()}
    for k,(_,sig,_,_) in existing.items():
        by_sig[sig].append(k)
    pending,used,known=[],set(),{}
    for path,st in files:
        rel=path.relative_to(root).as_posix()
        sig=fv.version('physical',st)
        prev=by_path.get(rel)
        matches=by_sig.get(sig,[]) if sig else []
        key=prev if prev in matches else matches[0] if len(matches)==1 else None
        if prev and prev not in existing and old[prev]['size']==st.st_size and old[prev]['mtime']==st.st_mtime and old[prev].get('version',fv.version(prev,st))==fv.version(prev,st):
            key=prev
        if key in used:key=None
        digest=existing[key][2] if key in existing else ''
        if not digest and sig and st.st_nlink==1:
            try:
                with fv.Pin(path,'physical',sig,modify=False) as pin:
                    digest=pin.digest()
            except (ValueError,OSError):
                # A busy file stays visible but cannot participate in a content match.
                digest=''
        if key:
            used.add(key)
            known[rel]=key
        pending.append((path,st,rel,sig,digest))
    missing=defaultdict(list)
    trash=set()
    for f in (data/'回收站').glob('*/记录.json'):
        try:trash.add(json.loads(f.read_text('utf8'))['id'])
        except (ValueError,KeyError,OSError):continue
    for k,(p,s,h,x) in existing.items():
        if h and k not in used and k not in trash:
            missing[h].append(k)
    incoming=defaultdict(list)
    for p,st,rel,sig,h in pending:
        if h and rel not in known:incoming[h].append(rel)
    for path,st,rel,sig,h in pending:
        key=known.get(rel)
        if not key and h:
            candidates=missing[h]
            exact=[k for k in candidates if existing[k][0]==rel]
            if len(exact)==1:key=exact[0]
            elif len(candidates)==len(incoming[h])==1:key=candidates[0]
        key=key or secrets.token_hex(12)
        cached=existing[key][3] if key in existing else old.get(key)
        yield path,st,rel,key,sig,h,cached


def publish(data, rows, signatures):
    with connect(data) as db:
        db.execute('BEGIN IMMEDIATE')
        old={k:(s,info) for k,s,info in db.execute('SELECT id,sig,info FROM media WHERE active=1')}
        db.executemany('UPDATE media SET active=0 WHERE id=?',[(k,) for k in old.keys()-rows.keys()])
        changes=[]
        for k,row in rows.items():
            raw=encode(row)
            if old.get(k)!=(signatures[k],raw):
                changes.append((k,row['path'],signatures[k],row['sha256'],1,raw))
        db.executemany('INSERT OR REPLACE INTO media VALUES(?,?,?,?,?,?)',changes)
        if not setting(db,'initialized'):put(db,'initialized',True)


def effective(data,rows):
    with connect(data) as db:
        notes={k:json.loads(v) for k,v in db.execute('SELECT id,body FROM notes')}
        prefs=setting(db,'preferences',{})
    flags=data/'证件保护.json'
    try:docs=json.loads(flags.read_text('utf8'))
    except (ValueError,OSError):docs={}
    result={}
    for k,x in rows.items():
        n=notes.get(k,{})
        r=dict(x)
        if n.get('date'):
            r.update(originalDate=x['date'],originalSource=x['dateSource'],date=n['date'],dateSource='手动修正')
        name=x['name'].lower()
        leaf=x['album'].split('/')[-1].lower()
        kind=''
        if not x['video']:
            if docs.get(tag(x)):kind='证件'
            elif leaf in ('screenshots','screen shots','截屏','屏幕截图') or name.startswith(('screenshot','screen shot ','截屏','屏幕截图')):kind='截屏'
            elif '表情' in leaf or name.endswith('.gif') or leaf in ('stickers','emoji'):kind='表情'
            elif any(w in name+leaf for w in ('发票','票据','收据','invoice','receipt')):kind='票据'
            elif leaf in ('文档','扫描件','扫描全能王','documents','scans','camscanner') or name.startswith(('扫描件','扫描文档','camscanner ')):kind='文档'
        r['category']=n.get('category',kind)
        r['noMemory']=bool(r['category'] or docs.get(tag(x)) or n.get('hide') or k in prefs.get('hiddenIds',{}) or
            any(a<=r['date'][:10]<=b for a,b in prefs.get('ranges',[])))
        if n:r['notes']=n
        result[k]=r
    return result



def pending_count(data,items):
    folder=data/'U盘备份'
    p=folder/'传输记录.jsonl'
    wait=folder/'待备份.json'
    if p.is_file() and items:
        done=dict(json.loads(l) for l in p.read_text('utf8').splitlines() if l.strip())
        return sum(not x.get('sha256') or done.get(x['path'])!=x['sha256'] for x in items.values())
    return len(json.loads(wait.read_text('utf8'))) if wait.exists() else None
