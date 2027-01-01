"""No private gallery and no model inference needed for these regressions."""
from pathlib import Path
import json
import tempfile
from unittest import TestCase

import test_support
import catalog
import visual_search


class FreshScan(TestCase):
    def setUp(self):
        tmp=tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.data=Path(tmp.name)

    def rows(self):
        pairs=[
            ('phoneScreenshots','a.png','截屏'),
            ('Export\\sevenInchScreenshots','b.png','截屏'),
            ('tenInchScreenshots','c.png','截屏'),
            ('Camera','屏幕快照 2020-08-08.png','截屏'),
            ('DCIM','receipt-1.jpg','票据'),
            ('DCIM','nonreceipt.jpg',''),
            ('DCIM','Uninvoiced.jpg',''),
            ('DCIM','invoiceable.jpg',''),
            ('DCIM','my_invoice-2.jpg','票据'),
            ('Receipts','x.jpg','票据'),
            ('Camera','收据.jpg','票据'),
            ('Screenshots','v.mp4',''),
            ('文档','a.jpg','文档'),
            ('DCIM','a.gif','表情')]
        rows={name:dict(id=name,stableTag=name,album=album,name=name,video=name.endswith('.mp4'),
                        dateSource='拍摄时间',date='2024-02-29') for album,name,_ in pairs}
        return rows,{name:expected for _,name,expected in pairs}

    def test_isolated_copy_matches_owned(self):
        rows,expected=self.rows()
        isolated=catalog.effective(self.data,rows)
        self.assertNotIn('category',rows['a.png'])
        owned=catalog.effective(self.data,rows,owned=True)
        self.assertIs(owned,rows)
        self.assertEqual(isolated,owned)
        self.assertEqual(expected,{k:r['category'] for k,r in owned.items()})

    def test_document_flags_dates_and_manual_categories(self):
        rows,_=self.rows()
        (self.data/'证件保护.json').write_text(json.dumps({'a.png':1,'b.png':1}),'utf8')
        with catalog.connect(self.data) as db:
            db.execute('INSERT INTO notes VALUES(?,?)',('a.png',json.dumps(dict(category='',date='2025-01-01'))))
            catalog.put(db,'preferences',dict(ranges=[['2024-02-29','2024-02-29']]))
        result=catalog.effective(self.data,rows,owned=True)
        self.assertEqual(result['a.png']['category'],'')
        self.assertTrue(result['a.png']['noMemory'])
        self.assertEqual(result['a.png']['originalDate'],'2024-02-29')
        self.assertEqual(result['b.png']['category'],'证件')
        self.assertTrue(result['nonreceipt.jpg']['noMemory'])

    def test_conversational_subject_and_existing_rules(self):
        for prompt,word in [('给我看看酒吧','酒吧'),('我想看看猫的图片','猫'),('请给我看看海鸥','海鸥')]:
            text,count=visual_search.intent(prompt)
            self.assertIn(word,text)
            self.assertIsNone(count)
        for q in ('我想看看人和猫的合照','我想看2024年的花','我想看看不要人的照片'):
            self.assertEqual(visual_search.intent(q),(q,None))
        self.assertEqual(visual_search.intent('请帮我找一下 ３人合照')[1],3)
        self.assertEqual(visual_search.intent('双人照')[1],2)
        self.assertEqual(visual_search.intent('海边日落'),('大海上的日落',None))
