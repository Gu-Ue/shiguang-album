"""Only generated fixtures. No credentials, real libraries or remote requests."""
import base64
import json
import io
from datetime import date
from types import SimpleNamespace
from threading import Event
from unittest import TestCase
from unittest.mock import patch

from PIL import Image
import assistant_mcp as mcp
import assistant_mobile as mobile
import assistant_desk as desk
import books
import standby
import test_assistant
import test_assistant_desk


class Tools(TestCase):
    setUp = test_assistant_desk.Desktop.setUp
    send = test_assistant_desk.Desktop.send
    rejected = test_assistant_desk.Desktop.rejected

    def bind(self,protocol='responses'):
        net=test_assistant.Loopback()
        net.setUp()
        self.addCleanup(net.doCleanups)
        self.seen=[]
        self.replies=[]
        def post(handler):
            request=handler.rfile.read(int(handler.headers['Content-Length'])).decode()
            self.seen.append((request,handler.headers.get('x-openai-actor-authorization')=='synthetic'))
            result=self.replies.pop(0)
            handler.send_response(200)
            handler.end_headers()
            handler.wfile.write(json.dumps(result).encode())
        mock=patch.object(test_assistant.Handler,'do_POST',post)
        mock.start()
        self.addCleanup(mock.stop)
        view=self.send('save',config=dict(name='工具',model='demo',protocol=protocol,key='dummy-local-only',
                                         actor='synthetic',anonymous=False,base=net.url))
        self.assertNotIn('dummy-local-only',str(view))
        self.assertNotIn('synthetic',str(view))
        self.send('select',id=view['connections'][0]['id'])

    def accept(self,r,images=False):
        return self.send('approve',ticket=r['ticket'],agree=True,cap=1,budget=5,imageConsent=images)

    def test_rejected_post_can_return_a_complete_error(self):
        import test_scenery_saved
        case=test_scenery_saved.SavedVersions()
        case.app=self.app
        self.addCleanup(case.doCleanups)
        case.address=case.serve()
        for i in range(24):
            reply=case.call('/api/assistant',dict(action='new',label='abc'*i),400,False)
            self.assertIn('error',reply)
        self.assertEqual(len(self.app._assistant.chats),1)

    def test_turns(self):
        for kind in ('chat','responses'):
            with self.subTest(kind=kind):
                self.bind(kind)
                self.send('new',kind='selected',ids=self.ids[:7])
                tool=dict(name='search_photos',arguments='{"query":"海边","limit":3}')
                title=dict(name='propose_album',arguments='{"title":"海岸"}')
                if kind=='responses':
                    self.replies.extend([dict(output=[dict(type='function_call',call_id=str(i),**v)
                                                       for i,v in enumerate([tool,title])]),
                                         dict(output=[dict(type='message',content=[dict(type='output_text',text='请核对')])])])
                else:
                    calls=[dict(id=str(i),type='function',function=v) for i,v in enumerate([tool,title])]
                    self.replies.extend([dict(choices=[dict(message=dict(tool_calls=calls))]),
                                         dict(choices=[dict(message=dict(content='请核对'))])])
                r=self.send('chat',text='海边 '+r'D:\private\me.jpg')['review']
                self.assertFalse(self.seen)
                self.assertNotIn('private',r['text'])
                r2=self.accept(r)['review']
                self.assertEqual([(r['text'],True)],self.seen)
                self.assertNotIn(self.ids[1],r2['text'])
                self.assertNotIn('private',r2['text'])
                self.assertFalse(books.snapshot(self.app))
                self.assertIn('候选数量',r2['text'])
                res=self.accept(r2)['chat']
                self.assertEqual((r2['text'],True),self.seen[-1])
                self.assertEqual(3,len(res['rows']))
                self.assertEqual(['检索照片','拟定相册'],res['turns'][-1]['tools'])
                self.assertEqual(res['calls'],2)
                self.assertEqual(res['title'],'海岸')
                self.assertFalse(books.snapshot(self.app))
                self.rejected('approve',ticket=r2['ticket'],agree=True,cap=1,budget=5)
                self.assertEqual(2,len(self.seen))
                self.send('remove',id=self.app._assistant.store.active)

    def test_image_requires_second_consent_and_only_selected_pixels(self):
        self.bind()
        rows=self.send('ask',text='找海边日落')['chat']['rows']
        ids=[r['id'] for r in rows if not desk.screenshot(self.app.INDEX[r['id']])]
        def preview():
            return self.send('chat',text='看图',pictures=ids[:3])['review']
        self.rejected('chat',text='看图',pictures=ids[:4])
        self.rejected('chat',text='看图',pictures=list(set(self.ids)-set(ids)))
        self.rejected('approve',ticket=preview()['ticket'],agree=True,cap=1,budget=5)
        r=preview()
        self.assertFalse(self.seen)
        self.assertNotIn('base64',r['text'])
        self.replies.append(dict(output=[dict(type='message',content=[dict(type='output_text',text='测试结果')])]))
        self.accept(r,True)
        payload=json.loads(self.seen[0][0])['input'][-1]['content'][1:]
        self.assertEqual(len(payload),3)
        for pic,raw in zip(payload,r['pictures']):
            content=base64.b64decode(pic['image_url'].split(',')[1])
            self.assertEqual(content.hex(),raw)
            with Image.open(io.BytesIO(content)) as im:
                self.assertFalse(im.getexif())
                self.assertLessEqual(max(im.size),384)
        next_review=self.send('chat',text='你好')['review']
        self.assertNotIn('base64',next_review['text'])
        self.send('cancel_review')
        self.rejected('approve',ticket=next_review['ticket'],agree=True,cap=1,budget=5)
        self.assertEqual(len(self.seen),1)

    @staticmethod
    def clip(color='orange'):
        buf=io.BytesIO()
        Image.new('RGB',(360,180),color).save(buf,'JPEG')
        return 'clip:'+buf.getvalue().hex()

    def test_clip_history_repeated_sends_cancel_and_restart(self):
        self.send('open',currentOnly=True)
        self.bind()
        key=self.clip()
        def prepare():
            return self.send('chat',text='看看图片',pictures=[key])['review']
        canceled=prepare()
        self.assertFalse(self.send('cancel_review')['chat']['turns'])
        self.rejected('approve',ticket=canceled['ticket'],agree=True,imageConsent=True,noBudget=True)
        for reply in ['好','to=search_photos code:\n{"query":"这只猫"}','to=search_photos codeκoy”】 【json\n{"limit":1}']:
            r=prepare()
            self.replies.append(dict(output=[dict(type='message',content=[dict(type='output_text',text=reply)])]))
            turn=self.send('approve',ticket=r['ticket'],agree=True,imageConsent=True,noBudget=True)['chat']['turns'][-1]
            self.assertNotIn('search_photos',turn['reply'])
            self.assertNotIn('query',turn['reply'])
            self.assertEqual(turn['pictureOrder'],[''])
            self.assertNotIn('clip:',str(turn))
            preview=turn['picturePreviews'][0]
            with Image.open(io.BytesIO(bytes.fromhex(preview))) as image:
                self.assertEqual(image.size,(256,128))
            request=json.loads(self.seen[-1][0])
            self.assertEqual([t['name'] for t in request['tools']],['search_by_image'])
            self.assertEqual(list(request['tools'][0]['parameters']['properties']),['limit'])
            self.assertEqual(str(request).count('data:image/jpeg'),1)
            self.assertNotIn('search_photos',str(request))
        self.assertNotIn(preview.encode(),self.app._assistant.path.read_bytes())
        del self.app._assistant
        turns=self.send('open',currentOnly=True)['chat']['turns']
        self.assertEqual(len(turns),3)
        self.assertEqual(turns[0]['picturePreviews'],[preview])
        self.assertNotIn('base64',self.send('chat',text='再聊聊')['review']['text'])

    def test_local_reference_respects_scope_and_does_not_send(self):
        import visual_search as visual, sqlite3, numpy as np
        self.bind()
        ids=[k for k in self.ids if desk.shareable(self.app.INDEX[k])]
        self.send('new',kind='selected',ids=ids[:4])
        self.app.INDEX[ids[0]]['hidden']=True
        path=self.app.DATA/'sim.sqlite'
        with sqlite3.connect(path) as db:
            db.execute('create table photos(path,size,mtime,vec)')
            for i,k in enumerate(ids):
                row=self.app.INDEX[k]
                db.execute('insert into photos values(?,?,?,?)',(row['path'],row['size'],row['mtime']+int(i==1),np.array([1,i],dtype='f').tobytes()))
        db.close()
        engine=SimpleNamespace(status=dict(done=len(ids)),infer=lambda *args:np.array([[1,0]],dtype='f'))
        with patch.object(visual,'DATA',self.app.DATA),patch.object(visual,'DB',path),patch.object(self.app,'ENGINE',engine,create=True):
            def search():
                return self.send('chat',text='有这只猫吗？',pictures=[self.clip()])['chat']
            chat=search()
            self.assertEqual([r['id'] for r in chat['rows']],ids[2:4])
            self.assertIn('同一只猫',chat['turns'][-1]['reply'])
            self.assertEqual(len(search()['turns']),2)
            for q in ("我的相册中有这只猫猫吗？","在我的图库里面找找这只猫","那你找一下相似照片","用刚才那张图搜一下","那再帮我找相似的图片"):
                body={} if q.startswith(("用刚才","那再")) else {"pictures":[self.clip()]}
                out=self.send("chat",text=q,**body)["chat"]
                self.assertEqual(out["turns"][-1]["tools"],["本机以图搜图"])
                self.assertEqual([r["id"] for r in out["rows"]],ids[2:4])
            one=self.send('chat',text='那你再找出1张相似照片')['chat']
            self.assertEqual([r['id'] for r in one['rows']],ids[2:3])
            self.assertEqual(one['turns'][-1]['tools'],['本机以图搜图'])
            import assistant_mcp as mcp,base64,threading
            self.assertFalse("search_by_image" in mcp.Server(self.app,{},threading.Event(),mobile=True).tools)
            server=mcp.Server(self.app,self.app._assistant.chats[0],threading.Event())
            self.assertIn("search_by_image",[t["name"] for t in server.start()])
            encoded=base64.b64encode(bytes.fromhex(self.clip()[5:])).decode()
            result=server.tool("search_by_image",dict(image_base64=encoded,limit=1))
            self.assertEqual(result["编号"],[1])
            self.assertNotIn(ids[2],str(result))
            for bad in [dict(path="/tmp/a"),dict(image_base64="http://invalid"),dict(image_base64=encoded,limit=0),dict(image_base64="AAAA"),dict(image_base64="a"*1400000)]:
                with self.assertRaises(ValueError):server.tool("search_by_image",bad)
            self.assertFalse(self.seen)
            review=self.send('chat',text='这张能对得上吗？',pictures=[self.clip()])['review']
            self.assertEqual(review['toolCount'],1)
            self.assertIs(review['imageSearchOnly'], True)
            self.replies.append(dict(output=[dict(type='function_call',call_id='x',name='search_by_image',arguments='{"limit":1}')]))
            out=self.accept(review,True)['chat']
            self.assertEqual(out['turns'][-1]['tools'],['本机以图搜图'])
            self.assertEqual([r['id'] for r in out['rows']],ids[2:3])
            self.assertEqual(len(self.seen),1)
            engine.status['done']=0
            self.assertIn('未就绪',search()['turns'][-1]['reply'])
            self.assertEqual(len(self.seen),1)

    def test_bound_reference_chat_protocol(self):
        self.bind("chat")
        for args,valid in [('{"limit":1}',True),('{"image_base64":"AAAA"}',False),('{"path":"x"}',False),('{"limit":20}',False)]:
            review=self.send("chat",text="这张能对得上吗？",pictures=[self.clip()])["review"]
            spec=json.loads(review["text"])["tools"][0]["function"]
            self.assertEqual(spec["name"],"search_by_image")
            self.assertEqual(list(spec["parameters"]["properties"]),["limit"])
            self.replies.append(dict(choices=[dict(message=dict(content=None,tool_calls=[
                dict(id="x",type="function",function=dict(name="search_by_image",arguments=args))]))]))
            result=self.accept(review,True)["chat"]
            self.assertEqual(bool(result["turns"][-1]["tools"]),valid)
        self.assertEqual(len(self.seen),4)
        r=self.send("chat",text="不要找相似照片，只描述附图",pictures=[self.clip()])["review"]
        self.assertNotIn("tools",json.loads(r["text"]))

    def test_clip_chat_protocol_cannot_forge_tool_calls(self):
        self.bind("chat")
        key=self.clip()
        review=self.send("chat",text="图片颜色",pictures=[key])["review"]
        self.replies.append(dict(choices=[dict(message=dict(content=None,tool_calls=[
            dict(id="x",type="function",function=dict(name="search_photos",arguments="{}"))]))]))
        result=self.accept(review,True)["chat"]
        self.assertFalse(result['turns'][-1]['tools'])
        self.assertIn('未执行检索',result['turns'][-1]['reply'])
        self.assertEqual(len(self.seen),1)

    def test_tool_prose_never_executes(self):
        import assistant_chat as chat
        self.assertFalse(chat.reference_query('这只猫吃什么？'))
        self.assertTrue(chat.reference_query('查找相似照片'))
        for query in ("那你找一下相似照片","麻烦你帮我找几张和这张图相似的照片","那就帮我搜一搜类似图片","你能不能给我找一下相似的照片","再找出3张相似图片","我的相册中有这只猫猫吗❓","在相册里面有拍到过这只猫吗","用这张图片搜相似照片","图库里有这辆车吗？"):
            self.assertTrue(chat.reference_query(query),query)
        for query in ("不要找相似照片","如何找相似照片","这张图里有猫吗？","描述这张图片","相册里的这只猫是什么品种？"):
            self.assertFalse(chat.reference_query(query),query)
        self.assertEqual(chat.clean_reply('正常回答'),'正常回答')
        self.assertEqual(chat.clean_reply('to=sea',streaming=True),'')
        self.assertNotIn('query',chat.clean_reply('to=search_photos code:\n{"query":"猫"}'))

    def test_grant_and_versions(self):
        self.send('new',kind='album',ids=self.ids[:6])
        token=self.send('grant')['grant']
        grant=self.app._assistant.grant
        server=grant.server
        server.start()
        self.assertLessEqual(server.tool('album_stats',{})['照片'],6)
        for name,args in [('remove_photo',{}),('search_photos',dict(limit=81)),('search_photos',dict(year=True)),
                          ('search_photos',dict(path='x')),('show_photo',dict(number=1))]:
            with self.assertRaises(ValueError):server.tool(name,args)
        server.tool('search_photos',dict(limit=3))
        key=server.tool('show_photo',dict(number=2))
        self.assertEqual(key['打开候选'],2)
        server.tool('propose_favorites',{})
        rows=self.send('import_proposal')['chat']['rows']
        self.assertFalse(self.app.favorite_ids())
        ids=[r['id'] for r in rows]
        self.rejected('confirm_favorites',ids=ids[:-1])
        self.send('confirm_favorites',ids=ids)
        self.assertEqual(set(ids),set(self.app.favorite_ids()))
        with self.assertRaises(ValueError):grant.exchange(dict(token=token,rpc={}))
        self.send('grant')
        grant=self.app._assistant.grant
        self.send('new')
        with self.assertRaises(ValueError):grant.exchange(dict(token=grant.token,rpc={}))

    def test_offline_mobile(self):
        key='a'*64
        st=SimpleNamespace(tokens={key:{}},books_allowed=False,refresh=lambda:None)
        access=st.assistant=mobile.Access(self.app,st,standby.identifier(key),False)
        def send(action,**kw):
            return access.run(st,key,dict(action=action,sid=access.desk.chats[0]['sid'],**kw))
        for action in ('save','select','grant','confirm_favorites','import_proposal'):
            with self.assertRaises(PermissionError):send(action)
        with self.assertRaises(PermissionError):access.run(st,'b'*64,dict(action='open'))
        self.assertNotIn('connections',send('open'))
        self.assertNotEqual(self.sid,send('open')['chat']['sid'])
        for kind in ['album','all','selected']:
            send('new',kind=kind,ids=self.ids)
            for text in ['海边日落','只看去年','缩到 12 张']:
                chat=send('ask',text=text)['chat']
            self.assertEqual(12,len(chat['rows']))
        ids=[r['id'] for r in chat['rows']]
        with self.assertRaises(ValueError):send('confirm',title='手机',ids=ids)
        self.assertFalse(books.snapshot(self.app))
        st.books_allowed=True
        result=send('confirm',title='手机',ids=ids)
        self.assertEqual(set(ids),set(result['books']['手机']))
        self.assertEqual(books.snapshot(self.app),result['books'])
        send('confirm',title='再次',ids=ids)
        self.assertEqual(len(books.snapshot(self.app)),1)
        mobile.revoke(st)
        with self.assertRaises(PermissionError):send('open')

    def test_independent_mobile_grant_expiry_and_revocation(self):
        self.bind()
        key='b'*64
        st=SimpleNamespace(tokens={key:{}},books_allowed=False)
        access=st.assistant=mobile.Access(self.app,st,standby.identifier(key),True)
        sid=access.run(st,key,dict(action='open'))['chat']['sid']
        desktop=self.app._assistant
        self.assertTrue(desktop.call_limit_reached(dict(calls=12)))
        before=desktop.chats[0]['calls']
        for n in range(13):
            self.replies.append(dict(output=[dict(type="message",content=[dict(type="output_text",text="收到")])]))
            r=access.run(st,key,dict(action="chat",sid=sid,text="写个标题"+str(n)))
            answer=access.run(st,key,dict(action="approve",sid=sid,ticket=r["review"]["ticket"],agree=True,noBudget=True))
            self.assertEqual(len(answer["chat"]["turns"]),n+1)
        self.assertEqual(len(self.seen),13)
        self.assertEqual(desktop.chats[0]['calls'],before)
        self.assertIsNone(answer["maxCalls"])
        self.assertGreater(answer["grantSeconds"],0)
        access.until=0
        with self.assertRaises(PermissionError):access.run(st,key,dict(action="open"))
        mobile.revoke(st)
        self.assertFalse(access.valid(st))

    def test_mobile_connection_revocation(self):
        self.bind()
        key='b'*64
        st=SimpleNamespace(tokens={key:{}},books_allowed=False)
        access=st.assistant=mobile.Access(self.app,st,standby.identifier(key),True)
        current=access.run(st,key,dict(action='open'))
        res=access.run(st,key,dict(action='chat',text='hello',sid=current['chat']['sid']))
        self.assertNotIn('dummy-local-only',repr(res))
        self.assertNotIn('synthetic',repr(res))
        self.send('disable',id=self.app._assistant.store.active)
        with self.assertRaises(PermissionError):access.run(st,key,dict(action='open'))
        self.assertFalse(self.seen)

    def test_sequential_tool_calls_and_private_dates(self):
        self.bind()
        self.replies.extend([dict(output=[dict(type='function_call',call_id='a',name='search_photos',arguments='{"limit":2}')]),
                             dict(output=[dict(type='function_call',call_id='b',name='propose_album',arguments='{"title":"夏日"}')])])
        for key in self.ids[:4]:
            self.app.INDEX[key]['date']='2025-06-10 11:30:00'
        first=self.send('chat',text='查看2025年6月10日 11:30的照片')['review']
        self.assertNotIn('6月10日',first['text'])
        self.assertNotIn('11:30',first['text'])
        second=self.accept(first)['review']
        self.assertEqual(len(self.seen),1)
        self.assertTrue(json.loads(second['text'])['tools'])
        third=self.accept(second)['review']
        self.assertEqual(len(self.seen),2)
        chat=self.send('keep_results',ticket=third['ticket'])['chat']
        self.assertEqual(chat['title'],'夏日')
        self.assertTrue({r['id'] for r in chat['rows']} <= set(self.ids[:4]))
        self.assertEqual(chat['turns'][-1]['tools'],['检索照片','拟定相册'])
        self.assertEqual(chat['calls'],2)
        self.assertFalse(books.snapshot(self.app))

    def test_keep_tool_result_with_one_request(self):
        self.bind()
        self.replies.append(dict(output=[dict(type='function_call',call_id='t',name='search_photos',arguments='{"limit":2}')]))
        r=self.accept(self.send('chat',text='找两张')['review'])['review']
        self.assertTrue(r['hasResults'])
        result=self.send('keep_results',ticket=r['ticket'])
        self.assertEqual(len(result['chat']['rows']),2)
        self.assertEqual(len(self.seen),1)
        self.assertNotIn('本机查看',self.send('chat',text='继续')['review']['text'])
        self.assertFalse(books.snapshot(self.app))

    def test_local_commands_and_suggestions(self):
        with patch('assistant_local.available',return_value=False):
            view=self.send('chat',text='统计照片')
            self.assertEqual(view['chat']['turns'][-1]['tools'],['统计照片'])
            c=self.send('chat',text='找去年海边的日落，最多 3 张')['chat']
            self.assertEqual(len(c['rows']),3)
            self.assertEqual(self.send('chat',text='打开第 2 张')['focus'],c['rows'][1]['id'])
            self.assertEqual(self.send('chat',text='建册 海边时光')['chat']['title'],'海边时光')
            self.rejected('chat',text='删除第 2 张')
            self.assertFalse(books.snapshot(self.app))
        for i,k in enumerate(self.ids):
            self.app.INDEX[k]['date']=f'2024-10-11 12:{i:02}:00'
        with patch('assistant_connections.request_json',side_effect=AssertionError),patch.object(
                desk.insights,'events',wraps=desk.insights.events) as events:
            ideas=self.send('ideas')['ideas']
            self.assertEqual(1,len(ideas))
            self.assertEqual(self.send('ideas')['ideas'],ideas)
            self.assertEqual(events.call_count,1)
            c=self.send('new',idea=ideas[0]['code'])['chat']
            self.assertEqual(set(ideas[0]['ids']),{r['id'] for r in c['rows']})
            self.assertFalse(self.send('ideas')['ideas'])
            del self.app._assistant
            self.assertFalse(self.send('ideas')['ideas'])
            self.assertFalse(books.snapshot(self.app))

    def test_phone_request_scope_and_revoke(self):
        import hashlib
        key=hashlib.sha256(b'only-fixture').hexdigest()
        st=SimpleNamespace(tokens={key:{}},books_allowed=False)
        st.assistant=mobile.Access(self.app,st,standby.identifier(key),False)
        server=SimpleNamespace(state=st,local_ip='192.168.'+'8.2')
        def post(host,action,**kw):
            raw=json.dumps(dict(action=action,**kw)).encode()
            handler=SimpleNamespace(headers={'Authorization':'Bearer only-fixture','Content-Length':str(len(raw))},
                                    server=server,client_address=(host,0),rfile=io.BytesIO(raw),
                                    reply=lambda result=None,status=200:(status,result))
            return mobile.post(handler,self.app)
        host='192.168.'+'8.3'
        self.assertEqual(post('127.0.0.1','open')[0],403)
        self.assertEqual(post(host,'save')[0],403)
        view=post(host,'open')[1]
        self.assertNotEqual(self.sid,view['chat']['sid'])
        sid=view['chat']['sid']
        with patch('assistant_local.available',return_value=False):
            self.assertEqual(post(host,'chat',sid=sid,text='统计照片')[1]['chat']['turns'][-1]['tools'],['统计照片'])
        st.assistant.until=0
        self.assertEqual(post(host,'open')[0],403)

    def test_probes_do_not_use_library_or_history(self):
        self.bind()
        self.send('ask',text='海边日落，只看去年')
        with patch.object(self.app,'document_ids',side_effect=AssertionError):
            review=self.send('probe',kind='tools')['review']
            self.assertNotIn('只看去年',review['text'])
            self.assertEqual([t['name'] for t in json.loads(review['text'])['tools']],['album_stats'])
            self.replies.append(dict(output=[dict(type='function_call',call_id='t',name='album_stats',arguments='{}')]))
            self.assertIn('有效',self.accept(review)['note'])
            review=self.send('probe',kind='image')['review']
            self.assertEqual(1,len(review['pictures']))
            self.rejected('approve',ticket=review['ticket'],agree=True,cap=1,budget=5)
            self.assertEqual(1,len(self.seen))
            review=self.send('probe',kind='image')['review']
            color=self.app._assistant.turn.color
            self.replies.append(dict(output=[dict(type='message',content=[dict(type='output_text',text=color)])]))
            result=self.accept(review,True)
            self.assertIn('正确',result['note'])
            self.assertEqual(2,len(self.seen))
            self.assertEqual(1,len(result['chat']['turns']))
