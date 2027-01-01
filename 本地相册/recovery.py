"""Encrypted, dated snapshots. Restore only into a new directory."""
import hashlib
import io
import json
import os
import re
import secrets
import sqlite3
import sys
import tempfile
import zipfile
from contextlib import closing, contextmanager, nullcontext
from datetime import datetime
from pathlib import Path

import catalog
import file_versions as fv
from cryptography.fernet import Fernet, InvalidToken

BASE=Path(__file__).resolve().parent
SECRET='相册恢复密钥.txt'
FILES=('个人收藏.json','证件保护.json','人物/名字.json','人物/人物修正.json',
       '手机导入/已校验.json','手机导入/已导入.jsonl','手机标记.json','地点/相册地点.json',
       'U盘备份/快照编号','U盘备份/原件清单.json','U盘备份/传输记录.jsonl')
DBS=(catalog.DB,'人物/faces.sqlite')
sys.path.insert(0,str(BASE/'数据'/'归档依赖'))


def key(data):
    p=data/SECRET
    if not p.exists():
        with p.open('xb') as f:
            f.write(Fernet.generate_key())
            f.flush()
            os.fsync(f.fileno())
    k=p.read_bytes().strip()
    Fernet(k)
    return k


def allowed(name):
    return name in FILES+DBS or bool(re.fullmatch('已删除指纹/[a-f0-9]{64}[.][a-f0-9]{32}[.]skip',name))


def snapshot(data,expected=None):
    buf=io.BytesIO()
    with tempfile.TemporaryDirectory(dir=data) as folder, zipfile.ZipFile(buf,'w',zipfile.ZIP_DEFLATED) as z:
        for name in DBS:
            p=data/name
            if not p.exists():
                if name==catalog.DB:raise ValueError('请先完成相册扫描')
                continue
            if p.resolve()!=p:raise ValueError('数据库目录异常')
            temp=Path(folder)/p.name
            with closing(sqlite3.connect(p.as_uri()+'?mode=ro',uri=True)) as src, closing(sqlite3.connect(temp)) as dst:
                src.backup(dst)
                if dst.execute('PRAGMA quick_check').fetchone()!=('ok',):raise ValueError('数据库损坏')
                if name==catalog.DB:
                    # Derived text and quality scores stay local. Undo entries
                    # can point into this computer's unarchived trash.
                    dst.executescript('DELETE FROM analysis; DELETE FROM undo; VACUUM;')
                    rows=[json.loads(r[0]) for r in dst.execute('SELECT info FROM media WHERE active=1')]
                    if not rows or any(not x.get('sha256') for x in rows):raise ValueError('有原件未完成校验，重新扫描后再试')
                    if expected is not None and {x['path']:x['sha256'] for x in rows}!=expected:
                        raise ValueError('原件与备份清单不同，请重新备份')
            z.write(temp,name)
        for p in [data/n for n in FILES]+list((data/'已删除指纹').glob('*.skip')):
            name=p.relative_to(data).as_posix()
            if p.exists() and allowed(name):
                if p.resolve()!=p:raise ValueError('标记目录异常')
                z.write(p,name)
        z.writestr('manifest.json',catalog.encode(dict(schema=1,items=rows)))
    return buf.getvalue(),rows


def dated():
    return datetime.now().strftime('%Y%m%d-%H%M%S-')+secrets.token_hex(3)


@contextmanager
def staged(target):
    """Publish only a verified file or directory. Clean up this attempt on failure."""
    if target.exists() or target.resolve()!=target:
        raise ValueError('目标已存在或路径异常，请选择新位置')
    with tempfile.TemporaryDirectory(prefix='.sg-',dir=target.parent) as folder:
        tmp=Path(folder)/'new'
        yield tmp
        if target.exists() or target.resolve()!=target:
            raise ValueError('目标已改变，请另选新位置')
        tmp.rename(target)


def save(data,dest,expected):
    raw,rows=snapshot(data,expected)
    folder=dest/'整理记录'
    if folder.resolve()!=folder:raise ValueError('备份目录异常')
    folder.mkdir(exist_ok=True)
    final=folder/(dated()+'.sgmeta')
    box=Fernet(key(data))
    with staged(final) as tmp:
        with tmp.open('xb') as f:
            f.write(box.encrypt(raw))
            f.flush()
            os.fsync(f.fileno())
        if box.decrypt(tmp.read_bytes())!=raw:raise IOError('整理记录回读未通过')
    return final


def encrypted_copy(root,data,dest):
    import pyzipper
    raw,rows=snapshot(data)
    password=key(data)
    output=dest/('异地副本-'+dated()+'.sgzip')
    if dest.is_relative_to(root) or dest.resolve()!=dest:raise ValueError('请选择图库以外的备份盘')
    with staged(output) as tmp:
        with pyzipper.AESZipFile(tmp,'x',encryption=pyzipper.WZ_AES,allowZip64=True) as z:
            z.setpassword(password)
            z.writestr('metadata',raw)
            for r in rows:
                p=root/r['path']
                if p.resolve()!=p or not p.is_relative_to(root):raise ValueError('原件路径异常')
                with fv.Pin(p,r['id'],r['version'],modify=False) as pin:
                    z.write(p,r['id'])
                    pin.verify()
        with pyzipper.AESZipFile(tmp) as z:
            z.setpassword(password)
            if z.read('metadata')!=raw:raise IOError('整理记录回读失败')
            for r in rows:
                with z.open(r['id']) as stream:
                    if hashlib.file_digest(stream,'sha256').hexdigest()!=r['sha256']:raise IOError('异地副本校验失败')
    return output


def restore(source,secret,dest):
    if dest.exists() or dest.resolve()!=dest:raise ValueError('仅可恢复到全新目录')
    secret=secret.strip()
    try:
        Fernet(secret)
    except (ValueError,TypeError) as exc:
        raise ValueError('恢复密钥格式不正确') from exc
    invalid=(zipfile.BadZipFile,)
    if source.suffix.lower()=='.sgzip':
        from pyzipper.zipfile import BadZipFile as BadArchive
        invalid+=(BadArchive,)
    try:
        with staged(dest) as temp:
            return _restore_into(source,secret,temp)
    except invalid as exc:
        raise ValueError('备份文件损坏') from exc


def _restore_into(source,secret,temp):
    full=source.suffix.lower()=='.sgzip'
    if full:import pyzipper
    with (pyzipper.AESZipFile(source) if full else nullcontext()) as archive:
        if full:
            archive.setpassword(secret)
            try:
                raw=archive.read('metadata')
            except (RuntimeError,KeyError) as exc:
                raise ValueError('恢复密钥不匹配或备份损坏') from exc
        else:
            try:raw=Fernet(secret).decrypt(source.read_bytes())
            except InvalidToken:raise ValueError('恢复密钥不匹配或文件损坏')
        with zipfile.ZipFile(io.BytesIO(raw)) as z:
            doc=json.loads(z.read('manifest.json'))
            if doc['schema']!=1 or not doc['items']:raise ValueError('不支持的备份版本')
            temp.mkdir()
            data=temp/'本地相册'/'数据'
            for name in z.namelist():
                if name=='manifest.json':continue
                if not allowed(name):raise ValueError('备份包含未知项目')
                out=data/name
                out.parent.mkdir(parents=True,exist_ok=True)
                with out.open('xb') as f:f.write(z.read(name))
            (data/SECRET).write_bytes(secret)
            root=source.parent.parent
            for r in doc['items']:
                rel=Path(r['path'])
                p=root/rel
                out=temp/rel
                if (rel.anchor or '..' in rel.parts or ':' in str(rel) or len(rel.parts)<2
                    or rel.parts[0].casefold()=='本地相册' or out.resolve()!=out or not out.is_relative_to(temp)
                    or any(q.endswith((' ','.')) or Path(q).is_reserved() for q in rel.parts)
                    or not full and (p.resolve()!=p or not p.is_relative_to(root))):
                    raise ValueError('不安全的恢复路径')
                out.parent.mkdir(parents=True,exist_ok=True)
                h=hashlib.sha256()
                with (archive.open(r['id']) if full else p.open('rb')) as f,out.open('xb') as dst:
                    for chunk in iter(lambda:f.read(1024**2),b''):
                        dst.write(chunk)
                        h.update(chunk)
                if h.hexdigest()!=r['sha256'] or out.stat().st_size!=r['size']:
                    raise IOError('原件损坏，恢复未发布')
                os.utime(out,(r['mtime'],r['mtime']))
                with out.open('rb') as f:
                    if hashlib.file_digest(f,'sha256').hexdigest()!=r['sha256']:raise IOError('恢复回读失败')
            with catalog.connect(data) as db:
                if db.execute('PRAGMA integrity_check').fetchone()!=('ok',):raise ValueError('恢复数据库损坏')
                if dict(db.execute('SELECT id,digest FROM media WHERE active=1'))!={r['id']:r['sha256'] for r in doc['items']}:
                    raise ValueError('恢复目录不一致')
    return len(doc['items'])


def save_identity(target,password):
    """Separate, user-initiated export. Never include credentials in the media backups."""
    import pyzipper
    state=Path(os.environ['LOCALAPPDATA'])/'ShiguangAlbum'
    names=('android.p12','signing.txt','server.pem','server.key')
    if len(password)<14:raise ValueError('请使用至少 14 个字符的独立密码')
    if not all((state/n).is_file() and (state/n).resolve()==state/n for n in names):
        raise ValueError('原签名或配对身份文件不完整')
    if target.exists() or target.resolve()!=target or target.is_relative_to(BASE.parent):
        raise ValueError('请选择当前相册以外的新文件名')
    with staged(target) as tmp:
        with pyzipper.AESZipFile(tmp,'x',encryption=pyzipper.WZ_AES) as out:
            out.setpassword(password.encode())
            for name in names:out.write(state/name,name)
        with pyzipper.AESZipFile(tmp) as z:
            z.setpassword(password.encode())
            for name in names:
                if z.read(name)!=(state/name).read_bytes():raise ValueError('身份文件回读校验失败')


def gui():
    import tkinter as tk
    from tkinter import filedialog as dialog,messagebox as msg
    win=tk.Tk()
    win.withdraw()
    data=BASE/'数据'
    try:
        if '--identity' in sys.argv:
            from tkinter.simpledialog import askstring
            if not msg.askyesno('单独备份身份文件','包含安卓签名、签名密码和本机配对证书私钥。请用独立密码存放在安全介质，切勿分享。'):return
            target=dialog.asksaveasfilename(title='选择独立安全位置',initialfile='时光相册身份.zip')
            if not target:return
            password=askstring('身份备份','设置独立密码，至少 14 个字符',show='*')
            if not password:return
            if password!=askstring('身份备份','再次输入独立密码',show='*'):raise ValueError('密码不一致')
            save_identity(Path(target),password)
            msg.showinfo('校验通过','身份文件已单独加密，请另存密码。')
        elif '--offsite' in sys.argv:
            target=dialog.askdirectory(title='选择第三份备份存放目录，请预留足够空间')
            if not target:return
            msg.showinfo('异地副本','请另行保管 数据/'+SECRET+'。正在制作加密副本，完成后会提示。')
            result=encrypted_copy(BASE.parent,data,Path(target).resolve())
            msg.showinfo('回读通过',str(result))
        elif '--key' in sys.argv:
            target=dialog.asksaveasfilename(title='将密钥保存在安全的独立位置',initialfile=SECRET)
            if target:
                target=Path(target)
                if target.is_relative_to(BASE.parent):
                    raise ValueError('请将密钥保存到当前相册以外')
                with staged(target) as tmp:
                    tmp.write_bytes(key(data))
                msg.showinfo('密钥已保存','请勿和备份盘放在一起。')
        else:
            path=dialog.askopenfilename(title='选择要恢复的日期',filetypes=[('相册备份','*.sgmeta *.sgzip')])
            if not path:return
            k=dialog.askopenfilename(title='选择单独保管的恢复密钥')
            if not k:return
            folder=dialog.askdirectory(title='选择相册外的恢复位置，将创建全新子目录')
            if not folder:return
            dest=Path(folder).resolve()/('时光恢复-'+dated())
            if dest.is_relative_to(BASE.parent):raise ValueError('请选在当前相册目录之外')
            n=restore(Path(path).resolve(),Path(k).read_bytes(),dest)
            msg.showinfo('恢复校验通过',f'{n} 项已恢复到 {dest}。将相册程序放进该目录的「本地相册」文件夹，保留恢复的「数据」后启动。')
    except Exception as exc:msg.showerror('未完成',str(exc))
    finally:win.destroy()


if __name__=='__main__':gui()
