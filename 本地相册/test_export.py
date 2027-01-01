import io,os,time,unittest,zipfile
from pathlib import Path
from unittest.mock import patch
from PIL import Image
import test_catalog,studio,file_versions

class Export(unittest.TestCase):
    setUp=test_catalog.Library.setUp
    open=test_catalog.Library.open

    def batch(self,mode='原图'):
        index=self.app.INDEX
        request=dict(action='export',mode=mode,ids=list(index),versions={k:v['version'] for k,v in index.items()})
        self.assertTrue(studio.handle(self.app,request)['started'])
        with studio.task_lock:
            self.assertFalse(studio.task.get('error'),studio.task)
            return Path(studio.task['message'])

    def test_missing_source_does_not_publish_or_leave_partial(self):
        with patch.object(file_versions, 'Pin', side_effect=FileNotFoundError()):
            with self.assertRaisesRegex(ValueError, '刷新图库'):
                studio.export(self.app,self.app.INDEX,'原图')
        self.assertEqual(list(studio.export_folder(self.app).iterdir()), [])

    def test_chinese_duplicate_names_old_dates(self):
        other=self.root/'第二本'/self.src.name
        other.parent.mkdir()
        Image.new('RGB',(50,70),'blue').save(other)
        os.utime(other,(280000000,280000000))
        self.app.scan()
        with zipfile.ZipFile(self.batch()) as z:
            self.assertIsNone(z.testzip())
            self.assertEqual(len(set(z.namelist())),2)
            self.assertEqual({z.read(n) for n in z.namelist()},{other.read_bytes(),self.src.read_bytes()})

    def test_orientation_privacy_and_presets(self):
        exif=Image.Exif()
        exif[274]=6
        exif[34853]={1:'N',2:(30,10,20)}
        Image.new('RGB',(2000,800),'white').save(self.src,exif=exif)
        self.app.scan()
        original=self.src.read_bytes()
        for mode in ['去定位','微信','证件','原图']:
            with zipfile.ZipFile(studio.export(self.app,self.app.INDEX,mode,False,'仅供测试')) as z:
                b=z.read(z.namelist()[0])
                if mode=='原图':self.assertEqual(original,b)
                else:
                    with Image.open(io.BytesIO(b)) as im:
                        self.assertFalse(im.getexif())
                        self.assertEqual(im.size,(768,1920) if mode=='微信' else (800,2000))
                        self.assertEqual(im.getextrema()[1][0]<245,mode=='证件')
        self.assertEqual(self.src.read_bytes(),original)

    def test_watermark_is_complete_even_on_narrow_images(self):
        purpose = '起始' + '测试'*28 + '终点'
        for dims in [(320,230), (702,364), (900,56), (64,48)]:
            im = Image.new('RGB',dims,'white')
            draw = studio.ImageDraw.Draw(im,'RGBA')
            value = 'a'*60 if dims==(64,48) else purpose
            with patch.object(studio.ImageDraw,'Draw',return_value=draw), \
                 patch.object(draw,'multiline_text',wraps=draw.multiline_text) as render:
                studio.draw_watermark(im,value)
                self.assertIn(render.call_count,(1,3))
                for args,kwargs in render.call_args_list:
                    self.assertEqual(args[1].replace('\n',''),value)
                    left,top,right,bottom = draw.multiline_textbbox(*args,**{k:v for k,v in kwargs.items() if k!='fill'})
                    self.assertTrue(0<left<right<dims[0] and 0<top<bottom<dims[1])
        with self.assertRaisesRegex(ValueError,'无法完整显示'):
            studio.draw_watermark(Image.new('RGB',(8,8)),purpose)

    def test_mixed_and_bad_files(self):
        video=self.src.with_name('旅途.mp4')
        video.write_bytes(b'video-copy-test')
        self.app.scan()
        with zipfile.ZipFile(self.batch()) as z:
            self.assertEqual({z.read(x) for x in z.namelist()},{video.read_bytes(),self.src.read_bytes()})
        with self.assertRaisesRegex(ValueError,'视频'):studio.export(self.app,self.app.INDEX,'微信')
        video.unlink()
        self.src.with_name('bad.jpg').write_bytes(b'broken')
        self.app.scan()
        with self.assertRaises(OSError):studio.export(self.app,self.app.INDEX,'去定位')
        self.assertEqual(len(list((self.data/'分享导出').iterdir())),1)

    def test_first_open_offline_stale(self):
        with patch.object(studio.os,'startfile',create=True) as start:
            studio.handle(self.app,dict(action='folder'))
            self.assertTrue(Path(start.call_args.args[0]).is_dir())
        with patch.object(studio,'hubstate',return_value=None),self.assertRaisesRegex(ValueError,'无线'):
            studio.export(self.app,self.app.INDEX,'原图',True)
        with self.assertRaisesRegex(ValueError,'水印'):studio.export(self.app,self.app.INDEX,'证件',False,'  ')
        self.src.write_bytes(b'changed')
        with self.assertRaises(file_versions.Conflict):self.batch()
        self.assertFalse(list((self.data/'分享导出').iterdir()))

    def test_partial_collision_never_removes_existing_data(self):
        with patch.object(studio,'datetime') as dt,patch.object(studio.secrets,'token_hex',return_value='fixed'):
            dt.now.return_value.strftime.return_value='day'
            p=studio.export_folder(self.app)/'day-原图-fixed.partial'
            p.write_bytes(b'other')
            with self.assertRaises(FileExistsError):studio.export(self.app,self.app.INDEX,'原图')
            self.assertEqual(p.read_bytes(),b'other')

class Clipboard(unittest.TestCase):
    def test_only_valid_bounded_jpeg_without_metadata(self):
        import assistant_chat,base64,threading
        from types import SimpleNamespace
        desk=SimpleNamespace(app=SimpleNamespace(LOCK=threading.Lock(),document_ids=lambda:[]))
        chat={'rows':[], 'omitted':[], 'ids':None}
        def clip(w):
            b=io.BytesIO()
            exif=Image.Exif()
            exif[315]='PRIVATE'
            Image.new('RGB',(w,180)).save(b,'JPEG',exif=exif)
            return 'clip:'+b.getvalue().hex()
        key=clip(384)
        out=assistant_chat.thumbnail(desk,chat,[key])
        self.assertNotIn(b'PRIVATE',base64.b64decode(out[0]))
        self.assertEqual(out,assistant_chat.thumbnail(desk,chat,[key]))
        for bad in [[key,key],['clip:00'],[clip(385)],['no-access'],[{}]]:
            with self.assertRaises(ValueError):assistant_chat.thumbnail(desk,chat,bad)
        desk.mobile=True
        with self.assertRaises(ValueError):assistant_chat.thumbnail(desk,chat,[key])
