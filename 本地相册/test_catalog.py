import os
import json
import tempfile
import unittest
import importlib.util
from pathlib import Path
from unittest.mock import patch

from PIL import Image
import test_support
import catalog
import recovery


class HistoryDisplay(unittest.TestCase):
    def test_smart_rating_keeps_one_unit(self):
        from organizer_history import text
        self.assertEqual(text('smart', {'rating': '4 星以上'}), '评分 · 4 星以上')
        self.assertEqual(text('smart', {'rating': '全部评分'}), '评分 · 全部评分')
        self.assertEqual(text('rating', '3'), '3 星')
        self.assertEqual(text('rating', 4), '4 星')
        self.assertEqual(text('rating', 0), '未评分')


class Library(unittest.TestCase):
    def setUp(self):
        d=tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.base=Path(d.name).resolve()
        self.root=self.base/'media'
        self.data=self.base/'data'
        self.src=self.root/'A'/'one.jpg'
        self.src.parent.mkdir(parents=True)
        Image.new('RGB',(64,48),'red').save(self.src)
        self.usb=self.base/'usb'
        self.usb.mkdir()
        self.app=self.open(self.root,self.data)

    def open(self,root,data):
        spec=importlib.util.spec_from_file_location('gallery',Path(__file__).with_name('app.py'))
        app=importlib.util.module_from_spec(spec)
        with patch.dict(os.environ,ALBUM_ROOT=str(root),ALBUM_DATA=str(data)):
            spec.loader.exec_module(app)
            app.scan()
        return app

    def test_oriented_dimensions_and_incremental_backfill(self):
        a=self.app
        ex=Image.Exif()
        ex[274]=6
        Image.new('RGB',(80,35)).save(self.src,exif=ex)
        a.scan()
        k,row=next(iter(a.INDEX.items()))
        self.assertEqual((row['width'],row['height']),(35,80))
        with catalog.connect(self.data) as db:
            raw=json.loads(db.execute('SELECT info FROM media WHERE id=?',(k,)).fetchone()[0])
            for field in ('width','height'):raw.pop(field)
            db.execute('UPDATE media SET info=? WHERE id=?',(json.dumps(raw),k))
        with patch.object(a,'media_dimensions',wraps=a.media_dimensions) as probe:
            a.scan()
            a.scan()
            probe.assert_called_once_with(self.src,False)
        self.assertEqual(a.INDEX[k]['height'],80)
        (self.src.parent/'bad.jpg').write_bytes(b'bad')
        a.scan()
        self.assertEqual(sorted(r['width'] for r in a.INDEX.values()),[0,35])

    def test_startup_defers_legacy_headers_until_ready(self):
        a=self.app
        k=next(iter(a.INDEX))
        with catalog.connect(self.data) as db:
            db.execute("UPDATE media SET info=json_remove(info,'$.width','$.height')")
        a.READY=False
        def read(path,video):
            self.assertTrue(a.READY)
            self.assertFalse(a.SCANNING)
            self.assertNotIn('width',a.item(k))
            return 64,48
        rev=a.REVISION
        with patch.object(a,'media_dimensions',side_effect=read) as probe:
            a.scan(startup=True)
            self.assertEqual(a.REVISION,rev+2)
            self.assertEqual(a.item(k)['height'],48)
            self.assertEqual(json.loads((a.DATA/'索引.json').read_text('utf8'))[k]['width'],64)
            a.scan(startup=True)
            probe.assert_called_once_with(self.src,False)
            self.assertEqual(a.REVISION,rev+2)

    def test_startup_skips_replaced_or_removed_media(self):
        a=self.app
        k=next(iter(a.INDEX))
        with catalog.connect(self.data) as db:
            db.execute("UPDATE media SET info=json_remove(info,'$.width','$.height')")
        def replace(path,video):
            path.unlink()
            return 64,48
        with patch.object(a,'media_dimensions',side_effect=replace):
            a.scan(startup=True)
        self.assertNotIn('width',a.item(k))
        self.assertNotIn('width',catalog.prior(a.DATA)[k])
        a.scan()
        self.assertFalse(a.INDEX)

    def test_movie_track_rotation_and_unknown_format(self):
        def box(key,data):
            return (8+len(data)).to_bytes(4,'big')+key+data
        path=self.src.with_suffix('.mp4')
        for version in (0,1):
            header=bytearray(40+12*version)
            header[0]=version
            matrix=bytes(4)+(65536).to_bytes(4,'big')+bytes(28)
            track=box(b'tkhd',header+matrix+(1920<<16).to_bytes(4,'big')+(1080<<16).to_bytes(4,'big'))
            path.write_bytes(box(b'moov',box(b'trak',track)))
            self.assertEqual(self.app.movie_dimensions(path),(1080,1920))
        path.write_bytes(b'unknown')
        self.assertEqual(self.app.media_dimensions(path,True),(0,0))

    def test_identity(self):
        import shutil
        a=self.app
        k,r=next(iter(a.INDEX.items()))
        a.set_favorites(dict(ids=[k],versions={k:r['version']},value=True))
        moved=self.src.with_name('two.jpg')
        self.src.rename(moved)
        a.scan()
        self.assertEqual(a.item(k)['name'],moved.name)
        self.assertEqual(a.favorite_ids(),[k])
        shutil.copyfile(moved,self.src)
        moved.unlink()
        a.scan()
        self.assertEqual(a.item(k)['stableTag'],r['stableTag'])
        self.assertEqual(a.favorite_ids(),[k])
        shutil.copyfile(self.src,moved)
        a.scan()
        self.assertEqual(len(a.INDEX),2)
        self.assertEqual(a.favorite_ids(),[k])

    def test_document_correction_persists_and_undoes_without_touching_phone(self):
        import studio, organizer_history
        a=self.app
        k,r=next(iter(a.INDEX.items()))
        raw=self.src.read_bytes()
        flags=self.data/'证件保护.json'
        a.save_json(flags,{catalog.tag(r):1})
        original=flags.read_bytes()
        a.scan()
        def save(field,value):
            return studio.handle(a,dict(action='edit',ids=[k],versions={k:a.INDEX[k]['version']},field=field,value=value))['change']
        save('annotation',dict(tags=['海边'],note='原备注',category=''))
        self.assertEqual([k],a.document_ids())
        self.assertTrue(a.INDEX[k]['noMemory'])
        change=save('notDocument',True)
        self.assertEqual(change['title'],'移出证件 1 项')
        self.assertEqual([],a.document_ids())
        self.assertFalse(a.INDEX[k]['noMemory'])
        self.assertEqual(a.INDEX[k]['category'],'')
        a.scan()
        self.assertEqual([],a.document_ids())
        self.assertEqual('原备注',a.INDEX[k]['notes']['note'])
        with catalog.connect(self.data) as db:
            _,record=organizer_history.head(db)
        self.assertEqual(next(organizer_history.details(a,record))['name'],'受保护项目')
        studio.undo(a,change['token'])
        self.assertEqual([k],a.document_ids())
        self.assertTrue(a.INDEX[k]['noMemory'])
        save('notDocument',True)
        self.assertEqual(save('notDocument',False)['title'],'恢复证件 1 项')
        self.assertEqual([k],a.document_ids())
        self.assertEqual(a.INDEX[k]['notes']['tags'],['海边'])
        self.assertEqual(original,flags.read_bytes())
        self.assertEqual(raw,self.src.read_bytes())

    def test_document_correction_atomic_batch_and_manual_protection(self):
        import studio
        a=self.app
        Image.new('RGB',(40,42),'blue').save(self.src.with_name('two.jpg'))
        a.scan()
        k,j=a.INDEX
        versions={key:x['version'] for key,x in a.INDEX.items()}
        a.save_json(self.data/'证件保护.json',{catalog.tag(a.INDEX[k]):1})
        a.scan()
        def save(keys,value,field='notDocument',v=versions):
            return studio.edit(a,dict(ids=keys,versions=v,field=field,value=value))
        for val in [True,False,1,'yes']:
            with self.assertRaises(ValueError):save([k,j],val)
        self.assertEqual([k],a.document_ids())
        save([j],'证件','category')
        self.assertEqual(set(a.document_ids()),{k,j})
        with self.assertRaises(ValueError):save([k,j],True,v={k:versions[k],j:'stale'})
        self.assertEqual(set(a.document_ids()),{k,j})
        save([k,j],True)
        self.assertFalse(a.document_ids())
        self.assertFalse(any(x['category']=='证件' or x['noMemory'] for x in a.INDEX.values()))
        save([j],False)
        save([k],dict(category='证件'),'annotation')
        self.assertEqual(set(a.document_ids()),{k,j})
        self.assertTrue(all('notDocument' not in x.get('notes',{}) for x in a.INDEX.values()))

    def test_document_correction_preserves_other_categories_and_hiding(self):
        import studio
        a=self.app
        k,r=next(iter(a.INDEX.items()))
        a.save_json(self.data/'证件保护.json',{catalog.tag(r):1})
        a.scan()
        for field,value in [('annotation',dict(hide=True,category='票据')),('notDocument',True)]:
            studio.edit(a,dict(ids=[k],versions={k:r['version']},field=field,value=value))
        self.assertEqual([],a.document_ids())
        self.assertTrue(a.INDEX[k]['noMemory'])
        self.assertEqual(a.INDEX[k]['category'],'票据')
        self.assertTrue(a.INDEX[k]['notes']['hide'])

    def test_inspector_saves_only_the_patch_and_undoes_together(self):
        import studio,catalog
        a=self.app
        k,r=next(iter(a.INDEX.items()))
        def save(**changes):
            return studio.edit(a,dict(ids=[k],versions={k:r['version']},field='annotation',value=changes))
        def current():
            with catalog.connect(a.DATA) as db:return studio.notes(db,k)
        save(tags=['旅行','风景'],note='原备注',reject=True)
        original=current()
        with self.assertRaises(ValueError):save(tags=['新'],rating=6)
        self.assertEqual(original,current())
        change=save(tags=['海边'],untag=['旅行'],category='截屏',rating=4,hide=True)
        self.assertEqual(current()['tags'],['风景','海边'])
        self.assertEqual(current()['note'],'原备注')
        self.assertTrue(current()['reject'])
        self.assertIsNone(save(rating=4))
        studio.undo(a,change['token'])
        self.assertEqual(original,current())

    def test_folder_album_membership_is_additive(self):
        import studio
        other=self.root/'B'/'two.jpg'
        other.parent.mkdir()
        Image.new('RGB',(38,34),'blue').save(other)
        originals=[p.read_bytes() for p in (self.src,other)]
        a=self.app
        a.scan()
        src,dst=sorted(a.INDEX,key=lambda k:a.INDEX[k]['name'])
        folder=a.INDEX[dst]['album']
        def edit(target,remove=False):
            return studio.handle(a,dict(action='edit',client='native',ids=[src,dst],field='folderAlbums',value=[target],remove=remove,
                                     versions={k:a.INDEX[k]['version'] for k in (src,dst)}))['change']
        with self.assertRaises(ValueError):edit('unknown')
        self.assertTrue(edit(folder))
        self.assertIsNone(edit(folder))
        a.scan()
        self.assertEqual(a.INDEX[src]['notes']['folderAlbums'],[folder])
        self.assertNotIn(folder,a.INDEX[dst].get('notes',{}).get('folderAlbums',[]))
        self.assertTrue(edit(folder,True))
        self.assertFalse(a.INDEX[src].get('notes',{}).get('folderAlbums',[]))
        studio.undo(a,studio.overview(a)['latest']['token'])
        self.assertEqual(a.INDEX[src]['notes']['folderAlbums'],[folder])
        self.assertEqual(originals,[p.read_bytes() for p in (self.src,other)])

    def test_rename_albums_and_undo(self):
        import books,studio
        a=self.app
        k=next(iter(a.INDEX))
        books.add(a,{'旅途':[k],'保留':[]})
        studio.handle(a,dict(action='smart',title='精选',filter=dict(album='旅途')))
        def rename(kind,old,name):
            return studio.handle(a,dict(action='renameAlbum',kind=kind,old=old,name=name))['change']['token']
        with self.assertRaises(ValueError):rename('book','旅途','保留')
        first=rename('book','旅途','Trip')
        self.assertEqual(books.snapshot(a),{'Trip':[k],'保留':[]})
        second=rename('smart','精选','Best')
        self.assertEqual(studio.overview(a)['smart']['Best']['album'],'Trip')
        studio.undo(a,second)
        studio.undo(a,first)
        self.assertEqual(books.snapshot(a),{'旅途':[k],'保留':[]})
        self.assertEqual(studio.overview(a)['smart']['精选']['album'],'旅途')

    def test_book_sync_and_restore(self):
        import books,studio,shutil
        a=self.app
        k,r=next(iter(a.INDEX.items()))
        before=self.src.read_bytes()
        self.assertTrue(studio.handle(a,dict(action='book',name='空相册'))['ok'])
        self.assertEqual(books.snapshot(a),{'空相册':[]})
        self.assertEqual(books.add(a,{'手机':[k]},'局域网')['changed'],1)
        self.assertEqual(books.add(a,{'手机':[k]},'局域网')['changed'],0)
        self.assertTrue(studio.handle(a,dict(action='book',name='电脑',ids=[k],versions={k:r['version']}))['ok'])
        with self.assertRaises(ValueError):books.add(a,{'未执行':[k],'失效':['absent']},'局域网')
        self.assertEqual(books.snapshot(a),{'空相册':[],'手机':[k],'电脑':[k]})
        self.assertEqual(studio.handle(a,dict(action='overview'))['bookSync']['source'],'局域网')
        self.assertTrue(studio.handle(a,dict(action='undo',token=studio.overview(a)['latest']['token']))['ok'])
        self.assertEqual(books.snapshot(a),{'空相册':[],'手机':[k]})
        self.assertEqual(self.src.read_bytes(),before)
        shutil.copytree(self.root/'A',self.usb/'A')
        f=recovery.save(self.data,self.usb,{r['path']:r['sha256']})
        dest=self.base/'restored'
        self.assertEqual(recovery.restore(f,recovery.key(self.data),dest),1)
        self.assertEqual(books.snapshot(self.open(dest,dest/'本地相册/数据')),books.snapshot(a))

    def test_memory_date_messages_and_no_partial_writes(self):
        import studio
        def submit(a,b):
            return studio.handle(self.app,dict(client='native',action='preferences',start=a,end=b))
        for a,b,error in [('', '', '请填写开始日期'), ('2024-01-01',None,'请填写结束日期'),
                          ('2025-02-29','2026-01-01','开始日期无效'),
                          ('2024-02-29','错误','结束日期无效'),
                          ('2024-03-01','2024-02-29','结束日期不能早于开始日期')]:
            with self.assertRaisesRegex(ValueError,error):
                submit(a,b)
        self.assertTrue(submit('2024-02-29','2024-02-29')['ok'])
        with catalog.connect(self.app.DATA) as db:
            self.assertEqual(catalog.setting(db,'preferences',{})['ranges'],[['2024-02-29','2024-02-29']])

    def test_desktop_actions_return_after_saving(self):
        import studio
        a=self.app
        k,r=next(iter(a.INDEX.items()))
        row=dict(ids=[k],versions={k:r['version']})
        def send(action,**kw):
            return studio.handle(a,dict(action=action,client='desktop',**kw))
        self.assertEqual(send('fileInfo',**row)['sha256'],r['sha256'])
        self.assertTrue(send('edit',field='tags',value=['旅行'],**row)['ok'])
        self.assertTrue(send('edit',field='date',value='2021-02-14',**row)['ok'])
        self.assertTrue(a.INDEX[k]['date'].startswith('2021-02-14'))
        self.assertTrue(send('undo',token=send('overview')['latest']['token'])['ok'])
        self.assertEqual(a.INDEX[k]['date'],r['date'])
        self.assertTrue(send('smart',title='资料',filter=dict(chat=True,query='图片'))['ok'])
        self.assertTrue(send('overview')['smart']['资料']['chat'])
        self.assertTrue(send('preferences',start='2021-02-13',end='2021-02-18')['ok'])
        self.assertIn('groups',send('duplicates'))

    def test_recovery(self):
        import shutil
        a=self.app
        k,r=next(iter(a.INDEX.items()))
        a.set_favorites(dict(ids=[k],versions={k:r['version']},value=True))
        shutil.copytree(self.root/'A',self.usb/'A')
        f=recovery.save(self.data,self.usb,{r['path']:r['sha256']})
        with self.assertRaises(ValueError):recovery.restore(f,recovery.Fernet.generate_key(),self.base/'fail')
        self.check_restored(f)
        before=set(self.base.iterdir())
        (self.usb/r['path']).write_bytes(b'changed')
        with self.assertRaises(IOError):recovery.restore(f,recovery.key(self.data),self.base/'fail')
        self.assertFalse((self.base/'fail').exists())
        self.assertEqual(set(self.base.iterdir()),before)

    def check_restored(self,f):
        dest=self.base/'restore'
        key=recovery.key(self.data)
        self.assertEqual(recovery.restore(f,key,dest),1)
        with self.assertRaises(ValueError):recovery.restore(f,key,dest)
        a=self.open(dest,dest/'本地相册/数据')
        self.assertEqual(a.favorite_ids(),self.app.favorite_ids())
        self.assertEqual(a.INDEX.keys(),self.app.INDEX.keys())

    def test_snapshot_omits_derived_data_and_local_undo(self):
        import studio,io,zipfile
        a=self.app
        k,r=next(iter(a.INDEX.items()))
        studio.edit(a,dict(ids=[k],versions={k:r['version']},field='note',value='Trip'))
        with catalog.connect(self.data) as db:
            db.execute('INSERT INTO analysis VALUES(?,?)',(r['sha256'],catalog.encode(dict(ocr='private-text-fixture'))))
        raw,_=recovery.snapshot(self.data)
        temp=self.base/'archived'
        temp.mkdir()
        with zipfile.ZipFile(io.BytesIO(raw)) as z:
            pack=z.read(catalog.DB)
            self.assertNotIn(b'private-text-fixture',pack)
            (temp/catalog.DB).write_bytes(pack)
        with catalog.connect(temp) as db:
            self.assertEqual(studio.notes(db,k)['note'],'Trip')
            self.assertFalse(db.execute('SELECT * FROM undo').fetchone())
            self.assertFalse(db.execute('SELECT * FROM analysis').fetchone())
        with catalog.connect(self.data) as db:
            self.assertTrue(db.execute('SELECT * FROM undo').fetchone())
            self.assertTrue(db.execute('SELECT * FROM analysis').fetchone())

    def test_cached_ocr_hidden_after_protection(self):
        import studio
        a=self.app
        k,r=next(iter(a.INDEX.items()))
        studio.edit(a,dict(ids=[k],versions={k:r['version']},field='category',value='截屏'))
        with catalog.connect(self.data) as db:
            db.execute('INSERT INTO analysis VALUES(?,?)',(r['sha256'],catalog.encode(dict(ocr='test'))))
        self.assertEqual(studio.overview(a)['stats'][k]['ocr'],'test')
        a.save_json(self.data/'证件保护.json',{catalog.tag(r):1})
        self.assertNotIn('ocr',studio.overview(a)['stats'][k])

    def test_failed_archive_leaves_no_partial(self):
        with patch.object(recovery.fv,'Pin',side_effect=OSError('test')):
            with self.assertRaises(OSError):
                recovery.encrypted_copy(self.root,self.data,self.usb)
        self.assertEqual(list(self.usb.iterdir()),[])

    def test_invalid_recovery_material(self):
        source=recovery.encrypted_copy(self.root,self.data,self.usb)
        dest=self.base/'restore'
        with self.assertRaisesRegex(ValueError,'密钥'):
            recovery.restore(source,recovery.Fernet.generate_key(),dest)
        self.assertFalse(dest.exists())
        source.write_bytes(b'truncated')
        with self.assertRaisesRegex(ValueError,'损坏'):
            recovery.restore(source,recovery.key(self.data),dest)
        self.assertFalse(dest.exists())

    def test_offsite(self):
        a=self.app
        k,r=next(iter(a.INDEX.items()))
        a.set_favorites(dict(ids=[k],versions={k:r['version']},value=True))
        self.check_restored(recovery.encrypted_copy(self.root,self.data,self.usb))


    def test_date_and_filters_undo(self):
        import studio
        a=self.app
        k,r=next(iter(a.INDEX.items()))
        original=self.src.read_bytes()
        for name,value in (('albums',['旅行','家人']),('tags',['夜景']),('rating',5),('note','测试'),('category','截屏'),('date','2015-01-02')):
            studio.edit(a,dict(ids=[k],versions={k:r['version']},field=name,value=value))
        a.scan()
        self.assertTrue(a.INDEX[k]['date'].startswith('2015-01-02'))
        self.assertTrue(a.INDEX[k]['noMemory'])
        self.assertEqual(a.INDEX[k]['notes']['albums'],['旅行','家人'])
        studio.undo(a,studio.overview(a)['latest']['token'])
        self.assertEqual(a.INDEX[k]['date'],r['date'])
        self.assertEqual(original,self.src.read_bytes())


    def test_local_picks_incremental(self):
        import studio,insights,time
        a=self.app
        copy=self.src.with_name('copy.jpg')
        copy.write_bytes(self.src.read_bytes())
        scan=self.src.parent/'文档'/'scan.jpg'
        scan.parent.mkdir()
        Image.new('RGB',(32,48),'white').save(scan)
        private=self.src.with_name('private.jpg')
        Image.new('RGB',(32,48),'blue').save(private)
        a.scan()
        rows={x['name']:x for x in a.INDEX.values()}
        self.assertEqual(rows['scan.jpg']['category'],'文档')
        a.save_json(self.data/'证件保护.json',{catalog.tag(rows['private.jpg']):1})
        def find(op):
            d=studio.handle(a,dict(action=op,client='native',automatic=True))
            self.assertTrue(insights.lock.acquire(timeout=10))
            insights.lock.release()
            self.assertFalse(insights.state.get('failed'),insights.state)
            return d
        with patch.object(insights,'features',wraps=insights.features) as compute:
            self.assertEqual(find('duplicates')['groups'][0]['type'],'完全相同')
            self.assertEqual(compute.call_count,2)
            self.assertFalse(find('events')['job']['running'])
            self.assertEqual(compute.call_count,2)
            Image.new('RGB',(48,48),'green').save(self.src.with_name('new.jpg'))
            a.scan()
            find('duplicates')
            self.assertEqual(compute.call_count,3)
            self.assertNotIn(private,[c.args[0] for c in compute.call_args_list])
        self.assertEqual(copy.read_bytes(),self.src.read_bytes())
        self.assertEqual(len(a.INDEX),5)

    def test_automatic_burst_and_event(self):
        import studio,insights
        a=self.app
        base=next(iter(a.INDEX.values()))
        items={str(i):dict(base,id=str(i),sha256=str(i)*64,category='',noMemory=False,
                           date='2024-01-01T12:00:%02d'%t,dateSource='拍摄时间')
               for i,t in enumerate([0,2,4,16,24,31,50,57])}
        items['6']['noMemory']=True
        items['7']['category']='文档'
        a.INDEX=items
        stats={k:dict(sharp=int(k)*10) for k in items}
        with patch.object(studio,'overview',return_value=dict(stats=stats)),patch.object(a,'favorite_ids',return_value=[]):
            d=studio.handle(a,dict(action='duplicates',client='desktop'))
            self.assertEqual(d['groups'],[dict(type='连续拍摄',ids=['2','1','0'])])
            e=studio.handle(a,dict(action='events'))['groups'][0]
            self.assertEqual(len(e['ids']),6)
            self.assertIn('2',e['picks'])
            self.assertTrue(set(e['picks']).isdisjoint({'0','1','6','7'}))
        self.assertEqual(insights.distances(dict(phash=1,flat=True),dict(phash=1)),65)

    def test_duplicates_and_undo(self):
        import studio,cross_review
        a=self.app
        x=self.src.with_name('two.jpg')
        x.write_bytes(self.src.read_bytes())
        a.scan()
        k,other=a.INDEX
        versions={k:v['version'] for k,v in a.INDEX.items()}
        studio.edit(a,dict(ids=[other],versions=versions,field='albums',value=['春天']))
        a.set_favorites(dict(ids=[other],versions=versions,value=True))
        self.assertTrue(studio.handle(a,dict(action='dedup',ids=list(a.INDEX),versions=versions,keep=k,confirm='TRASH_COPIES'))['ok'])
        self.assertEqual(list(a.INDEX),[k])
        self.assertEqual(a.favorite_ids(),[k])
        self.assertEqual(a.INDEX[k]['notes']['albums'],['春天'])
        self.assertFalse(cross_review.records(a.TRASH))
        studio.undo(a,studio.overview(a)['latest']['token'])
        self.assertEqual(len(a.INDEX),2)
        self.assertEqual(a.favorite_ids(),[other])
        self.assertNotIn('notes',a.INDEX[k])

    def test_no_gps_export(self):
        import studio,zipfile,io
        x=Image.new('RGB',(2600,1200))
        exif=Image.Exif()
        exif[315]='PRIVATE'
        x.save(self.src,exif=exif)
        a=self.app
        a.scan()
        for preset in ('去定位','微信','证件','原图'):
            path=studio.export(a,a.INDEX,preset,False,'DEMO')
            with zipfile.ZipFile(path) as z:
                data=z.read(z.namelist()[0])
                if preset=='原图':self.assertEqual(data,self.src.read_bytes())
                else:
                    with Image.open(io.BytesIO(data)) as out:
                        self.assertFalse(out.getexif())
                        if preset=='微信':self.assertLessEqual(out.width,1920)

    def test_wireless_resume(self):
        import wireless,hashlib,time
        from types import SimpleNamespace
        st=SimpleNamespace(upload_until=time.monotonic()+10,refresh=lambda:None)
        self.assertFalse(wireless.permitted(st,'100.64.0.7','100.64.0.8'))
        self.assertFalse(wireless.permitted(st,'192.168.1.1','100.64.0.8'))
        self.assertTrue(wireless.permitted(st,'192.168.1.1','192.168.1.2'))
        data=self.src.read_bytes()+b'extra'
        n=len(data)
        h=hashlib.sha256(data).hexdigest()
        a=self.app
        body=dict(hash=h,size=n,offset=0,ext='.jpg',name='two.jpg')
        self.assertEqual(wireless.receive(a,st,'plan',[[h,n]])[h],0)
        wireless.receive(a,st,'chunk',body,data[:100])
        self.assertEqual(wireless.receive(a,st,'plan',[[h,n]])[h],100)
        with self.assertRaises(ValueError):wireless.receive(a,st,'chunk',body,data[:10])
        body.update(offset=100)
        result=wireless.receive(a,st,'chunk',body,data[100:])
        self.assertEqual(result['verified'],h)
        # A lost connection between the final chunk and /finish must not strand an unindexed file.
        self.assertEqual(wireless.receive(a,st,'plan',[[h,n]])[h],n)
        wireless.receive(a,st,'finish',{})
        self.assertEqual(len(a.INDEX),2)
        self.assertEqual(wireless.receive(a,st,'plan',[[h,n]])[h],n)
        with self.assertRaises(ValueError):
            wireless.receive(a,st,'chunk',dict(body,hash='0'*64,offset=0),data)
        self.assertEqual((self.root/'手机/无线导入/two.jpg').read_bytes(),data)

    def test_status_without_journal_does_not_hide_new_photos(self):
        import catalog
        self.assertEqual(catalog.pending_count(self.data,self.app.INDEX),1)
        s=self.data/'U盘备份'
        s.mkdir(exist_ok=True)
        (s/'待备份.json').write_text('[]','utf8')
        self.assertEqual(catalog.pending_count(self.data,self.app.INDEX),1)
        (s/'传输记录.jsonl').write_text('invalid','utf8')
        self.assertIsNone(catalog.pending_count(self.data,self.app.INDEX))

    def test_disk_identity_requires_nonempty_matching_id(self):
        import 相册备份 as backup
        state=self.data/'U盘备份'
        state.mkdir(exist_ok=True)
        with patch.multiple(backup,STATE=state,volume=lambda drive:True):
            (state/'快照编号').write_text('  ')
            (self.usb/'备份编号.txt').write_text('  ')
            with self.assertRaises(RuntimeError):
                backup.device(self.usb)
            (state/'快照编号').write_text('QA11')
            (self.usb/'备份编号.txt').write_text('QA11')
            backup.device(self.usb)
            (self.usb/'备份编号.txt').unlink()
            with self.assertRaisesRegex(RuntimeError,'无法读取备份编号'):
                backup.device(self.usb)

    def test_mismatched_backup_is_read_only(self):
        import 相册备份 as backup
        state=self.data/'U盘备份'
        with patch.multiple(backup,DATA=self.data,ROOT=self.root,STATE=state):
            self.assertEqual(backup.drive_state(),'unregistered')
            self.assertFalse(state.exists())
            state.mkdir()
            for n in ['原件清单.json','快照编号','传输记录.jsonl']:
                (state/n).write_text('test','utf8')
            with patch.object(backup,'locate',return_value=None):
                self.assertEqual(backup.drive_state(),'absent')
            with patch.object(backup,'locate',side_effect=RuntimeError('wrong')):
                self.assertEqual(backup.drive_state(),'mismatch')
            self.assertEqual(len(list(state.iterdir())),3)

    def test_backup_only_notes(self):
        import 相册备份 as backup
        state=self.data/'U盘备份'
        state.mkdir()
        (state/'原件清单.json').write_text('[]','utf8')
        (state/'传输记录.jsonl').write_text('','utf8')
        (state/'快照编号').write_text('demo','utf8')
        with patch.multiple(backup,DATA=self.data,ROOT=self.root,STATE=state,VOLUME='mock',
                            locate=lambda:self.usb,device=lambda _:None):
            backup.backup()
            self.assertEqual(len(list((self.usb/'整理记录').glob('*.sgmeta'))),1)
            (self.data/'手机标记.json').write_text('{}','utf8')
            backup.backup()
            self.assertEqual(len(list((self.usb/'整理记录').glob('*.sgmeta'))),2)

    def test_interrupted_usb_write_preserves_unrelated_files_and_can_retry(self):
        import 相册备份 as backup
        target = self.usb / "copy.jpg"
        foreign = self.usb / ".other.partial"
        foreign.write_bytes(b"untouched")
        with self.assertRaises(OSError):
            with backup.staged_file(target, binary=True) as output:
                output.write(b"partial")
                raise OSError("interrupted")
        self.assertEqual(list(self.usb.iterdir()), [foreign])
        with backup.staged_file(target, binary=True) as output:
            output.write(self.src.read_bytes())
        self.assertEqual(target.read_bytes(), self.src.read_bytes())
        self.assertEqual(foreign.read_bytes(), b"untouched")
        with patch.object(Path, "replace", side_effect=PermissionError), self.assertRaises(PermissionError):
            backup.atomic(target, "replacement")
        self.assertEqual(target.read_bytes(), self.src.read_bytes())
        self.assertEqual(list(self.usb.glob("*.tmp")), [])

    def test_stale_edit(self):
        import studio
        a=self.app
        k,r=next(iter(a.INDEX.items()))
        self.src.write_bytes(b'new')
        with self.assertRaises(ValueError):
            studio.edit(a,dict(ids=[k],versions={k:r['version']},field='albums',value=['test']))


    def test_paging_and_revision(self):
        import urllib.request,urllib.error
        import threading
        app=self.app
        self.src.with_name('other.jpg').write_bytes(self.src.read_bytes())
        app.scan()
        with app.ThreadingHTTPServer(('127.0.0.1',0),app.Handler) as server:
            thread=threading.Thread(target=server.serve_forever,args=(.02,),daemon=True)
            thread.start()
            try:
                base=f'http://127.0.0.1:{server.server_port}/api/library?limit=1'
                with urllib.request.urlopen(base) as f:first=json.load(f)
                with urllib.request.urlopen(base+'&offset=1&revision='+str(first['revision'])) as f:second=json.load(f)
                self.assertEqual(first['total'],2)
                self.assertNotEqual(first['items'][0]['id'],second['items'][0]['id'])
                self.assertNotIn('sha256',second['items'][0])
                with self.assertRaises(urllib.error.HTTPError) as e:urllib.request.urlopen(base+'&revision=-1')
                self.assertEqual(e.exception.code,409)
            finally:server.shutdown()

    def test_identity_export_mock(self):
        fake=self.base/'ShiguangAlbum'
        fake.mkdir()
        for n in ('android.p12','server.pem','server.key','signing.txt'):
            (fake/n).write_bytes(b'synthetic')
        with patch.dict(os.environ,LOCALAPPDATA=str(self.base)):
            out=self.base/'keys.zip'
            recovery.save_identity(out,'synthetic-password')
            self.assertNotIn(b'synthetic',out.read_bytes())

    def history(self,**kw):
        import studio
        return studio.handle(self.app,dict(action='history',client='native',**kw))

    def change(self,field,value,ids=None,**kw):
        import studio
        a=self.app
        ids=ids or list(a.INDEX)
        return studio.handle(a,dict(action='edit',field=field,value=value,ids=ids,
            versions={k:a.INDEX[k]['version'] for k in ids},**kw))['change']

    def test_history_structured_values_and_undo(self):
        import studio
        self.change('note','甲 → 乙')
        last=self.change('note','孟 → 周')
        item=self.history(token='latest')['items'][0]
        self.assertEqual(item['values'],[dict(label='备注',previous='甲 → 乙',result='孟 → 周')])
        studio.undo(self.app,last['token'])
        self.assertEqual(self.history(token='latest')['items'][0]['values'][0]['result'],'甲 → 乙')

    def test_history_restart_cancel_and_walk(self):
        import studio,books
        for name in ['two.jpg','three.jpg']:
            self.src.with_name(name).write_bytes(self.src.read_bytes())
        a=self.app
        a.scan()
        ids=list(a.INDEX)
        one=ids[0]
        original={k:x['date'] for k,x in a.INDEX.items()}
        first=self.change('tags',['旅行'])
        second=self.change('date','2018-01-01',[one])
        third=books.add(a,{'海边':ids})['change']
        a=self.app=self.open(self.root,self.data)
        self.assertEqual(self.history()['records'],[third,second,first])
        self.assertTrue(self.history(token=first['token'])['reason'])
        preview=self.history(token='latest')
        self.assertEqual(preview['meta'],third)
        self.assertEqual(preview,self.history(token='latest'))
        self.assertEqual(self.history()['records'],[third,second,first])
        self.assertEqual(set(books.snapshot(a)['海边']),set(ids))
        studio.undo(a,third['token'])
        self.assertEqual(books.snapshot(a),{})
        self.assertIn('2018-01-01',self.history(token='latest')['items'][0]['detail'])
        studio.undo(a,second['token'])
        self.assertEqual(original,{k:r['date'] for k,r in a.INDEX.items()})
        self.assertEqual(len(self.history(token='latest')['items']),3)
        self.assertTrue(all(x['notes']['tags']==['旅行'] for x in a.INDEX.values()))
        studio.undo(a,first['token'])
        self.assertFalse(any('notes' in x for x in a.INDEX.values()))
        self.assertEqual(self.history()['records'],[])

    def test_history_partial_noop_paging_and_privacy(self):
        for i in range(13):
            self.src.with_name(str(i)+'.jpg').write_bytes(self.src.read_bytes())
        self.app.scan()
        key=next(iter(self.app.INDEX))
        self.change('tags',['旅行'],[key])
        change=self.change('tags',['旅行'])
        self.assertIn('13 项',change['title'])
        self.assertIsNone(self.change('tags',['旅行']))
        self.assertIsNone(self.change('rating',0))
        self.assertEqual(len(self.history()['records']),2)
        page=self.history(token='latest')
        last=self.history(token='latest',page=1)
        self.assertTrue(page['more'])
        self.assertFalse(last['more'])
        self.assertEqual({x['photo'] for x in page['items']+last['items']},set(self.app.INDEX)-{key})
        self.change('note','test-sensitive',[key])
        with patch.object(self.app,'document_ids',return_value=[key]):
            row=self.history(token='latest')['items'][0]
            self.assertNotIn('photo',row)
            self.assertNotIn('test-sensitive',str(row))
            self.assertNotIn(self.app.INDEX[key]['name'],str(row))

    def test_history_wrong_token_phone_double_click(self):
        import studio,books
        a=self.app
        original=self.change('rating',2)
        phone=books.add(a,{'来自手机':list(a.INDEX)},'局域网')
        latest=self.history(token='latest')['meta']
        self.assertEqual(latest['source'],'局域网')
        for token in [None,original['token'],'latest']:
            with self.assertRaises(ValueError):
                studio.handle(a,dict(action='undo',token=token))
        self.assertEqual(len(self.history()['records']),2)
        studio.undo(a,latest['token'])
        with self.assertRaises(ValueError):studio.undo(a,latest['token'])
        self.assertEqual(self.history(token='latest')['meta'],original)
        studio.undo(a,original['token'])
        self.assertNotEqual(original['token'],self.change('rating',2)['token'])

    def test_history_stale_field_preserve_others(self):
        import studio
        a=self.app
        k=next(iter(a.INDEX))
        token=self.change('note','one')['token']
        with catalog.connect(a.DATA) as db:studio.assign(db,{k:dict(note='two',rating=5)})
        with self.assertRaises(ValueError):studio.undo(a,token)
        with catalog.connect(a.DATA) as db:studio.assign(db,{k:dict(note='one',rating=5)})
        studio.undo(a,token)
        self.assertEqual(a.INDEX[k]['notes'],{'rating':5})
        change=self.change('reject',True)
        self.src.unlink()
        with self.assertRaises(ValueError):studio.undo(a,change['token'])
        self.assertEqual(self.history()['records'],[change])

    def test_history_legacy_and_cap(self):
        import studio
        with catalog.connect(self.data) as db:
            db.execute("INSERT INTO undo(kind,body) VALUES('修改1项','{}')")
        preview=self.history(token='latest')
        self.assertIn('旧版',preview['reason'])
        with self.assertRaises(ValueError):studio.undo(self.app,preview['meta']['token'])
        for i in range(101):self.change('note',str(i))
        rows=self.history()['records']
        self.assertEqual(len(rows),100)
        self.assertEqual(len({r['token'] for r in rows}),100)

    def test_history_settings(self):
        import studio
        for op,params in [('smart',dict(title='旅行',filter={'query':'湖畔'})),
                          ('preferences',dict(start='2020-01-01',end='2021-01-01'))]:
            req=dict(action=op,**params)
            change=studio.handle(self.app,req)['change']
            self.assertTrue(self.history(token='latest')['items'])
            self.assertIsNone(studio.handle(self.app,req)['change'])
            studio.undo(self.app,change['token'])
            self.assertFalse(self.history()['records'])

    def prepare_cleanup(self):
        import studio,album_batch
        a=self.app
        other=self.src.with_name('two.jpg')
        other.write_bytes(self.src.read_bytes())
        a.scan()
        keep=next(k for k,x in a.INDEX.items() if x['name']==self.src.name)
        copy=next(k for k in a.INDEX if k!=keep)
        versions={k:x['version'] for k,x in a.INDEX.items()}
        a.set_favorites(dict(ids=[copy],versions=versions,value=True))
        change=studio.handle(a,dict(action='dedup',ids=[keep,copy],versions=versions,keep=keep,confirm='TRASH_COPIES'))['change']
        self.assertEqual(self.history(token='latest')['total'],2)
        trash=a.TRASH/album_batch.trash_entries(a.TRASH)[0]['trashId']/'原文件'
        return other,trash,change

    def test_history_restore_missing(self):
        import studio
        other,trash,change=self.prepare_cleanup()
        trash.unlink()
        with self.assertRaises(ValueError):studio.undo(self.app,change['token'])
        self.assertFalse(other.exists())
        self.assertEqual(self.history()['records'],[change])

    def test_history_restore_conflict_and_compensation(self):
        import studio
        other,trash,change=self.prepare_cleanup()
        other.write_bytes(b'conflict')
        with self.assertRaises(ValueError):studio.undo(self.app,change['token'])
        self.assertEqual(other.read_bytes(),b'conflict')
        other.unlink()
        with patch.object(self.app,'save_json',side_effect=OSError('disk full')):
            with self.assertRaises(ValueError):studio.undo(self.app,change['token'])
        self.assertTrue(trash.is_file())
        self.assertFalse(other.exists())
        self.assertEqual(self.history()['records'],[change])
        studio.undo(self.app,change['token'])
        self.assertEqual(other.read_bytes(),self.src.read_bytes())
        self.assertEqual(self.history()['records'],[])

    def test_history_resume_interrupted_restore(self):
        import studio,album_batch
        other,trash,change=self.prepare_cleanup()
        a=self.app
        with catalog.connect(a.DATA) as db:
            seq,raw=db.execute('SELECT seq,body FROM undo ORDER BY seq DESC LIMIT 1').fetchone()
            value=json.loads(raw)
            value['recovering']=True
            db.execute('UPDATE undo SET body=? WHERE seq=?',(catalog.encode(value),seq))
        rid=trash.parent.name
        album_batch.run(a.batch_context(),'restore',dict(ids=[rid],versions={rid:value['cleanup']['copies'][rid]['trashVersion']}))
        self.app=self.open(self.root,self.data)
        self.assertIn('未完成',self.history(token='latest')['effect'])
        studio.undo(self.app,change['token'])
        self.assertEqual(other.read_bytes(),self.src.read_bytes())
        self.assertFalse(self.history()['records'])
        self.assertEqual(len(self.app.favorite_ids()),1)

    def test_history_smart_preserves_other_rules(self):
        import studio
        a=self.app
        title='周末'
        change=studio.handle(a,dict(action='smart',title=title,filter=dict(query='海')))['change']
        with catalog.connect(self.data) as db:
            rules=catalog.setting(db,'smart')
            rules['added']=dict(query='雪')
            catalog.put(db,'smart',rules)
        studio.undo(a,change['token'])
        with catalog.connect(self.data) as db:
            self.assertEqual(catalog.setting(db,'smart'),{'added':dict(query='雪')})
