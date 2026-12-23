"""Offscreen gallery regression. Uses an anonymous Qt profile and synthetic loopback responses.
Run with Python 3.11 and the same PySide6 runtime as the desktop client.
"""
import datetime as dt
import json
import os
import re
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

BASE = Path(__file__).resolve().parent
CHECKS = r"""(()=>{
 const passed=[]
 function check(ok,label){if(!ok)throw Error(label);passed.push(label)}
 const tiles=()=>Array.from(document.querySelectorAll('.tile'))
 const press=(el,key,extra={})=>el.dispatchEvent(new KeyboardEvent('keydown',{bubbles:true,cancelable:true,key,...extra}))
 const click=(el,extra={})=>el.dispatchEvent(new MouseEvent('click',{bubbles:true,...extra}))
 const input=text=>{$('#search').value=text;$('#search').dispatchEvent(new Event('input'))}
 const chip=word=>[...$('#smartFilters').children].find(b=>b.textContent===word)
 const sort=value=>{$('#sort').value=value;$('#sort').dispatchEvent(new Event('change'))}
 try{
  navigate('all');sort('new')
  input('星港 2025年10月18日')
  check(filtered.length===1&&filtered[0].name==='spring0.jpg','date and location')
  check(parseSearch('往年今日',new Date(2026,9,18))[0](filtered[0]),'previous anniversary')
  check(!parseSearch('往年今日',new Date(2025,9,18))[0](filtered[0]),'exclude today')
  check(parseSearch('昨天',new Date(2024,2,1))[0]({date:'2024-02-29'}),'leap date')
  const matches=(q,d)=>parseSearch(q,new Date(2024,2,1))[0]({date:d+' 23:59:59',path:'test',album:'mock'})
  check(matches('近7天','2024-02-24')&&matches('近7天','2024-03-01')&&!matches('近7天','2024-02-23')&&!matches('近7天','2024-03-02'),'last seven days')
  check(matches('近30天','2024-02-01')&&!matches('近30天','2024-01-31'),'last thirty days')
  const days='2024-02-29..2024-03-01'
  check(matches(days,'2024-02-29')&&matches(days,'2024-03-01')&&!matches(days,'2024-03-02'),'inclusive date range')
  for(const literal of ['2023-02-29..2023-03-12','2024-02-29..2024-02-28','0000-01-01..2024-02-29']){
   const term=parseSearch(literal)[0]
   check(term({date:'2024-03-01',path:literal,album:'mock'})&&!term({date:'2023-03-01',path:'test',album:'mock'}),'literal invalid range')
  }
  input('星港 2025年10月');chip('仅照片').click();chip('有地点').click()
  check(!$('#smartFilters').hidden&&filtered.length===1&&chip('有地点').getAttribute('aria-pressed')==='true','combined filters')
  chip('仅视频').click()
  check(!filtered.length&&query==='星港 2025年10月 有地点 仅视频','exclusive type')
  chip('仅视频').click();chip('有地点').click()
  check(query==='星港 2025年10月'&&filtered.length===1,'toggle chips')
  input('仅照片 今天');chip('近7天').click();chip('近30天').click();$('#memory').click()
  check(query==='仅照片 往年今日'&&$('#memory').getAttribute('aria-pressed')==='true','exclusive relative day')
  $('#memory').click();chip('已收藏').click();chip('未收藏').click()
  check(query==='仅照片 未收藏'&&filtered.every(x=>!x.video),'exclusive favorites')
  input('仅截屏 大文件 格式：.PNG')
  check(filtered.length===1&&filtered[0]===library[12],'exact type format screenshot and size')
  check(!isScreenshot({video:true,name:'Screenshot_000.mp4',album:'Screenshots'})&&isScreenshot({video:false,name:'x.jpg',album:'sub/Screen Shots'}),'screenshot names and albums')
  input('格式:jpg');check(filtered.length&&filtered.every(x=>x.name.endsWith('.jpg')),'ascii extension')
  input('格式:pg');check(!filtered.length,'extension is not substring')
  input('')
  const grid=sheet.node.getBoundingClientRect()
  const top=scrollY+grid.top,next=sheet.headers[1].y
  scrollTo(0,top+next-20);updateSheet()
  check($('.pinDay h2').title===filtered[0].date.slice(0,10)&&parseFloat($('.pinDay').style.top)<0,'day push')
  scrollTo(0,top+next+5);updateSheet()
  check($('.pinDay h2').title===filtered[sheet.rows[sheet.days[1]].start].date.slice(0,10),'day change')
  const day=sheet.rows[sheet.days[1]],pickDay=$('.pinDay .pickDay')
  check(pickDay.hidden,'no day action outside selection')
  $('#select').click();toggleSelect(filtered[0].id);toggleSelect(filtered[day.start].id)
  check(!pickDay.hidden&&pickDay.textContent==='选这天 · '+(day.end-day.start),'partial pinned day')
  pickDay.click()
  check(selected.size===day.end-day.start+1&&pickDay.textContent==='取消当天'&&pickDay.getAttribute('aria-pressed')==='true','complete pinned day')
  pickDay.click();check(selected.size===1&&selected.has(filtered[0].id),'remove only this day')
  $('#cancelSelect').click()
  input('仅照片 2025年10月17日');scrollTo(0,0);updateSheet()
  $('#select').click();$('.pickDay').click()
  check(selected.size===filtered.length&&filtered.every(x=>selected.has(x.id))&&!selected.has(library[2].id),'select only matching day photos')
  $('#cancelSelect').click();input('')
  sort('old');scrollTo(0,sheet.node.getBoundingClientRect().top+50);updateSheet()
  check($('.pinDay h2').title===filtered[0].date.slice(0,10),'oldest first')
  sort('name');check(!$('.datehead')&&$('.fileCaption'),'filename sort')
  sort('new');check(!$('.fileCaption')&&tiles().length<60,'windowed grid')
  click(tiles()[1],{ctrlKey:true});click(tiles()[5],{shiftKey:true})
  const ids=[...selected],body=versionedBody('/api/delete',{ids})
  check(ids.every(id=>body.versions[id]&&body.versions[id]===library.find(x=>x.id===id).version),'selection versions')
  check(versionedBody('/api/person-sample',{id:ids[0]}).versions[ids[0]]===body.versions[ids[0]],'sample version')
  check(thumb(filtered[0]).includes('?v='+filtered[0].version),'versioned preview')
  check(selected.size===5&&tiles()[3].getAttribute('aria-pressed')==='true','range')
  click(tiles()[7],{ctrlKey:true});click(tiles()[9],{ctrlKey:true,shiftKey:true})
  check(selected.size===8,'add range')
  scrollTo(0,30000);updateSheet();scrollTo(0,0);updateSheet()
  check(tiles().filter(el=>el.getAttribute('aria-pressed')==='true').length===8,'remount')
  $('#cancelSelect').click()
  check(!selecting&&!selected.size&&!$('.tile[aria-pressed]'),'cancel')
  $('#showSearch').focus();press($('#showSearch'),'/')
  check(document.activeElement===$('#search')&&!$('.search').hidden,'shortcut')
  input('海岸 照片')
  check(filtered.length>0&&filtered.every(x=>!x.video&&x.album.includes('海岸')),'terms')
  input('no such item');$('#resetFilter').click()
  check(!query&&filtered.length===library.length&&document.activeElement===$('#search'),'clear')
  press($('#search'),'Escape',{isComposing:true});check(!$('.search').hidden,'IME')
  press($('#search'),'Escape');check($('.search').hidden&&document.activeElement===$('#showSearch'),'Escape')
  navigate('albums');searchBar(true,true);input('no such album')
  check($('#slideStart').hidden&&$('#smartFilters').hidden,'buttons hidden for album covers')
  check(!!$('#resetFilter')&&$('#content').textContent.includes('没有找到匹配的相册'),'empty albums')
  $('#resetFilter').click()
  const cards=document.querySelectorAll('.album')
  click(cards[0],{ctrlKey:true});click(cards[2],{shiftKey:true})
  check(document.querySelectorAll('.album[aria-pressed=true]').length===3,'album range')
  $('#cancelSelect').click()
  navigate('docs');check(filtered.length===1&&documentIds.has(filtered[0].id),'document filter')
  press(document.body,'F5');check($('#slideStart').hidden&&!slideModal.open,'no document slideshow')
  navigate('videos');searchBar(true)
  check($('#slideStart').hidden&&chip('仅照片').hidden&&!chip('有地点').hidden,'hide conflicting video chips')
  navigate('visual');ranking=new Map(library.slice(0,80).map((x,i)=>[x.id,i]));render()
  check(filtered.length===60&&!$('.datehead')&&rail.hidden,'visual top 60')
  navigate('all');openViewer(0)
  const originalSource=$('#stage img').src
  $('#turnPhoto').click();$('#mirrorPhoto').click()
  check(photoTurns===1&&photoMirrored&&$('#stage img').src===originalSource,'non-destructive orientation')
  $('#zoomReset').click()
  check(photoTurns===0&&!photoMirrored&&scalePhoto===1,'restore preview')
  check($('#stage img').hasAttribute('data-fit')&&$('#stage img').src.endsWith('?v='+filtered[0].version),'fit')
  zoomTo(2);check($('#stage img').getAttribute('src').startsWith('/media/'),'full')
  closeViewer()
  touring=true;openViewer(filtered.findIndex(x=>x.video))
  check($('#stage video').muted&&!$('#turnPhoto'),'muted video element')
  closeViewer();touring=false
  navigate('all');startGuide()
  check(mode==='all'&&spot.dataset.nav==='favorites'&&!$('#guideFilm').hidden,'empty favorites guide and local movie')
  $('#guideChapter').click()
  check(tourIndex===newGuideSteps.length,'basic guide')
  $('#guideChapter').click()
  check(tourIndex===0,'new features guide')
  guideAt(1)
  check(selected.size===3&&spot===$('#batchPair')&&!selected.has(library[2].id),'pair guide')
  guideAt(3)
  check($('#viewer').open&&spot===$('#similarPhoto')&&!$('#fileMenu').hidden,'similar guide')
  guideAt(4)
  check(!$('.search').hidden&&spot===$('#memory'),'memory guide')
  guideAt(6)
  check(spot===$('#smartFilters')&&!spot.hidden,'smart filter guide')
  guideAt(7)
  check(spot===$('#slideStart')&&!spot.hidden,'slideshow guide')
  press($('#guideNext'),'F5');check(!slideModal.open,'guide blocks F5')
  guideAt(guideSteps.length-1);endGuide()
  check(!touring&&!$('#tutorial').open&&mode==='all'&&!selected.size,'guide restore')
  selecting=true;pickAnchor=filtered[8].id;selected.add(pickAnchor);render()
  startGuide();guideAt(1);guideAt(3);endGuide()
  check(selecting&&selected.size===1&&pickAnchor===filtered[8].id&&selected.has(pickAnchor),'restore shift range')
  $('#cancelSelect').click()
  return {passed}
 }catch(e){return {passed,error:String(e),line:e.stack}}
})()"""


def run():
    os.environ['QT_QPA_PLATFORM'] = 'offscreen'
    os.environ['QTWEBENGINE_CHROMIUM_FLAGS'] = '--disable-gpu --disable-background-networking --no-proxy-server'
    sys.path.insert(0, str(BASE / '桌面端' / 'runtime'))
    from PySide6.QtWidgets import QApplication
    from PySide6.QtCore import QUrl
    from PySide6.QtWebEngineWidgets import QWebEngineView

    html = (BASE / 'index.html').read_text(encoding='utf8')
    html, hits = re.subn(r'(?<=id="priorDocHints">).*?(?=</script>)', '[]', html, flags=re.S)
    assert hits == 1
    page = html.encode()
    items = []
    for i in range(1200):
        video = i % 11 == 2
        album = ['海岸', '山谷', '湖边', '公园'][i // 8 % 4]
        date = dt.datetime(2025, 10, 18) - dt.timedelta(days=i // 8, seconds=i % 8)
        name = f"spring{i}.{'mp4' if video else 'jpg'}"
        if i == 12:
            name = 'Screenshot_012.png'
        items.append(dict(version=f'{i+1:032x}', id=f'{i+1:024x}', name=name, path=album+'/'+name, album=album,
                          place="星港" if i==0 else "", date=str(date), video=video,
                          size=10000000 if i==12 else 2400000, dateSource='test', seconds=61))
    items[18]['version'] = ''
    payload = json.dumps(dict(ready=True, items=items, documents=[items[10]['id']],
                              revision=1, guideVideo=True, root='mock', token='mock')).encode()
    state = {'mode': 'offline', 'requests': 0}
    release_frame = threading.Event()
    stop = threading.Event()

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_POST(self):
            state['post'] = (self.path,json.loads(self.rfile.read(int(self.headers['Content-Length']))))
            if self.path == '/api/studio':
                b=state['post'][1]
                keys=[x['id'] for x in items[:3]]
                g=dict(ids=keys,type='完全相同')
                if b['action']=='events':g.update(picks=keys[:2],name='公园',type='活动候选')
                self.send_response(200)
                self.send_header('Content-Type','application/json')
                self.end_headers()
                self.wfile.write(json.dumps(dict(groups=[g],job=dict(running=False))).encode())
                return
            if self.path == '/api/guide-video':
                self.send_response(200)
                self.send_header('Content-Type','application/json')
                self.end_headers()
                self.wfile.write(b'{"ok":true}')
                return
            if self.path == '/api/favorites':
                b = state['post'][1]
                self.send_response(200)
                self.send_header('Content-Type','application/json')
                self.end_headers()
                self.wfile.write(json.dumps(dict(ids=b['ids'],value=b['value'],previous=1,revision=1)).encode())
                return
            if self.path == '/api/similar':
                key = state['post'][1]
                body = dict(source=key['id'],version=key['version'],
                            matches=[dict(id=items[i]['id'],version=items[i]['version'] if i!=4 else 'stale')
                                     for i in (0,3,4,1)])
                self.send_response(200)
                self.send_header('Content-Type', 'application/json')
                self.end_headers()
                self.wfile.write(json.dumps(body).encode())
                return
            self.send_response(409)
            self.send_header('Content-Type', 'application/json')
            self.end_headers()
            self.wfile.write(json.dumps(dict(error='冲突 1 项，请刷新后重新选择')).encode())

        def do_GET(self):
            code, mime = 200, 'application/json'
            if self.path == '/':
                body, mime = page, 'text/html; charset=utf-8'
            elif self.path == '/api/session':
                self.send_response(200)
                self.send_header('Content-Type', 'text/event-stream')
                self.end_headers()
                self.wfile.write(b':mock\n\n')
                stop.wait(30)
                return
            elif self.path == '/api/status':
                body = b'{"revision":1,"visual":{}}'
            elif self.path.split('?')[0] == '/api/library':
                state['requests'] += 1
                time.sleep(.18)
                if state['mode'] == 'offline':
                    code, body = 503, b'{"error":"offline"}'
                elif state['mode'] == 'waiting':
                    body = b'{"ready":false}'
                else:
                    body = payload
            elif self.path == '/api/people':
                body = b'{"groups":[],"done":0,"total":0}'
            elif self.path.startswith(('/media/', '/thumb/', '/fit/', '/compare/')) and not self.path.split('?')[0].endswith('007'):
                if self.path.startswith('/fit/1600x1000/'+items[15]['id']):
                    release_frame.wait(timeout=5)
                body = b'<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32"><circle cx="16" cy="16" r="10"/></svg>'
                mime = 'image/svg+xml'
            else:
                code, body = 404, b''
            self.send_response(code)
            self.send_header('Content-Type', mime)
            self.send_header('Content-Length', str(len(body)))
            self.end_headers()
            try:
                self.wfile.write(body)
            except OSError:
                pass

    class Server(ThreadingHTTPServer):
        request_queue_size = 64

    app = QApplication([])
    view = QWebEngineView()
    view.resize(1280, 800)
    assert view.page().profile().isOffTheRecord()

    def wait_until(predicate):
        end = time.monotonic() + 10
        while not predicate():
            if time.monotonic() > end:
                raise TimeoutError('Timed out waiting for the mock page')
            app.processEvents()
            time.sleep(.005)

    def js(code):
        results = []
        view.page().runJavaScript(code, results.append)
        wait_until(lambda: bool(results))
        return results[0]

    with Server(('127.0.0.1', 0), Handler) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            view.show()
            view.load(QUrl(f'http://127.0.0.1:{server.server_port}/#mock'))
            wait_until(lambda: js("!!document.querySelector('#retryLibrary')"))
            assert state['requests'] == 1, state
            state['mode'] = 'waiting'
            js("$('#retryLibrary').click()")
            wait_until(lambda: js("$('#content').textContent.includes('正在读取拍摄时间')"))
            state['mode'] = 'ready'
            wait_until(lambda: js("!!$('.tile .fallback') && $('.tile img')?.naturalWidth>0"))
            assert js("$('.tile .fallback').closest('button').getAttribute('aria-label').includes('预览不可用')")
            result = json.loads(js('JSON.stringify(' + CHECKS + ')'))
            assert 'error' not in result, result
            print('PASS: load, retry, pending, preview error and', len(result['passed']), 'gallery checks')
            js("navigate('all');openViewer(0);openViewer(731);window.lastId=filtered[viewIndex].id;closeViewer()")
            wait_until(lambda: js("document.querySelector('.lastViewed')?.dataset.id===window.lastId"))
            assert js("(()=>{const r=$('.lastViewed').getBoundingClientRect();return r.top>=42&&r.bottom<=innerHeight})()")
            js("window.arrow=k=>document.body.dispatchEvent(new KeyboardEvent('keydown',{key:k,cancelable:true,bubbles:true}));window.oldY=scrollY;arrow('ArrowDown')")
            assert js("scrollY>oldY")
            js("arrow('ArrowUp')")
            assert js("Math.abs(scrollY-oldY)<2")
            js("openViewer(1);openViewer(filtered.findIndex(x=>!x.video));arrow('ArrowUp')")
            assert js("scalePhoto>1")
            js("arrow('ArrowDown');window.albumNavigate(false)")
            wait_until(lambda: js("!$('#viewer').open&&!!$('.lastViewed')"))
            assert js("scrollY<innerHeight")
            print('PASS: viewer return and keyboard wheel')
            js("startGuide();guideAt(2);$('#guideFilm').click()")
            wait_until(lambda: state.get('post') == ('/api/guide-video', {}))
            assert js("!touring&&mode==='all'&&!selected.size")
            js("navigate('all');openViewer(0);$('#moreFile').click();$('#similarPhoto').click()")
            wait_until(lambda: js("mode==='visual' && !$('#viewer').open && filtered.length===2"))
            assert js("filtered[0]===library[3] && filtered[1]===library[1]")
            print('PASS: similar search filters stale matches and the original')
            js("""navigate('all');openViewer(0);$('#viewerHeart').click()""")
            wait_until(lambda: js("favorites.has(filtered[0].id)"))
            post, body = state['post']
            assert post == '/api/favorites' and body['versions'][body['ids'][0]] == items[0]['version']
            js("closeViewer();navigate('favorites')")
            assert js("filtered.length===1 && $('.tile').classList.contains('loved')")
            js("""navigate('all');$('#select').click()
               for(const t of [...document.querySelectorAll('.tile')].slice(0,5))t.click()
               $('#batchPair').click()""")
            wait_until(lambda: js("pairModal.open && document.querySelectorAll('.pairPane img').length===2 && [...document.querySelectorAll('.pairPane img')].every(x=>x.naturalWidth>0)"))
            assert js("pair.items.length===4&&pair.items.every(x=>!x.video)")
            js("$('#pairNext').click()")
            assert js("pair.right===2 && pair.left===0")
            wait_until(lambda: js("[...document.querySelectorAll('.pairPane img')].every(x=>x.naturalWidth>0)"))
            js("""const im=$('.pairPane img');im.parentElement.dispatchEvent(new WheelEvent('wheel',{deltaY:-120,clientX:235,clientY:300}))""")
            assert js("pair.zoom>1 && [...document.querySelectorAll('.pairPane img')].every(img=>img.clientWidth>img.parentElement.clientWidth)")
            js("$('#pairReset').click();$('#pairSwap').click()")
            assert js("pair.zoom===1&&pair.left===2&&pair.right===0")
            js("$('#pairBack').click()")
            wait_until(lambda: js("!pair && selected.size===5"))
            print('PASS: version-bound favorites and comparison, video filtering, pin, zoom, swap and return')
            js("""navigate('all');toggleFilter('已收藏');openViewer(0);$('#viewerHeart').click()""")
            wait_until(lambda: js("!savingHearts&&!favorites.size"))
            assert js("$('#viewer').open&&filtered.length===1")
            js("closeViewer()")
            wait_until(lambda: js("!filtered.length"))
            js("""toggleFilter('未收藏');$('#select').click();$('.tile').click();$('#batchHeart').click()""")
            wait_until(lambda: js("!savingHearts&&favorites.size===1&&!selected.size"))
            assert js("!filtered.includes(library[0])&&filtered.length===library.length-1")
            print('PASS: favorite filters refresh after viewer or batch updates')
            js("""navigate('all');selecting=true;for(const i of [18,16,15,10,2])selected.add(library[i].id)
                refreshSelection();scrollTo(0,1200);updateSheet();window.playbackTop=scrollY
                window.slideKey=key=>document.body.dispatchEvent(new KeyboardEvent('keydown',{bubbles:true,key,cancelable:true}))
                window.slideKey('F5')""")
            assert js("""slideModal.open&&slides.items.length===2&&slides.items[0]===library[15]
                      &&slides.items[1]===library[16]&&!slides.ready&&!slides.timer&&!slides.next&&slides.seconds===5""")
            release_frame.set()
            wait_until(lambda: js("slides.ready&&slides.timer>0&&slides.next?.naturalWidth>0"))
            assert js("""$('#slideStage img').src.endsWith('?v='+library[15].version)&&slides.next.src.endsWith('?v='+library[16].version)""")
            js("window.slideKey(' ')")
            assert js("!slides.playing&&!slides.timer")
            js("window.slideKey('ArrowRight')")
            assert js("slides.index===1&&!slides.playing&&$('#slidePlay').textContent==='重播'")
            js("""$('#slideLoop').click();window.slideKey('ArrowRight')""")
            assert js("slides.index===0&&slides.loop")
            js("""window.slideKey('ArrowLeft')""")
            assert js("slides.index===1")
            js("""$('#slideLoop').click();$('[data-seconds="8"]').click();window.slideKey(' ')""")
            assert js("slides.index===0&&slides.playing&&slides.seconds===8")
            js("window.dispatchEvent(new Event('blur'))")
            assert js("!slides.playing&&!slides.timer")
            js("""$('[data-seconds="3"]').click();window.slideKey(' ')""")
            wait_until(lambda: js("slides.index===1&&slides.ready&&!slides.playing&&!slides.timer"))
            js("window.slideKey('Escape')")
            assert js("!slideModal.open&&!slides&&selected.size===5&&!$('#slideStage img')&&selecting&&window.playbackTop===scrollY")
            wait_until(lambda: js("!scrollFrame"))
            assert js("window.playbackTop===scrollY")
            js("""navigate('all');toggleFilter('spring6.jpg');$('#slideStart').click()""")
            wait_until(lambda: js("slides?.ready&&slideStage.textContent.includes('预览不可用')"))
            assert js("slides.items.length===1&&!slides.timer&&$('#slidePlay').disabled")
            js("$('#slideBack').click()")
            print('PASS: F5 selection, fit wait, prefetch, pause, loop, replay, timer, focus, missing preview and return')
            js("navigate('all');$('#select').click();$('.tile').click()")
            key = js("[...selected][0]")
            stamp = js("fileVersions.get([...selected][0])")
            for row in items:
                row['version'] = 'f'*32
            payload = json.dumps(dict(ready=True,items=items,documents=[],revision=2,root='mock',token='mock')).encode()
            js("load()")
            wait_until(lambda: js("!libraryPending"))
            assert js("fileVersions.get([...selected][0])") == stamp
            js("$('#delete').click();$('#confirmDelete').click()")
            wait_until(lambda: js("!busy&&!selecting&&$('#toast').textContent.includes('冲突 1 项')"))
            assert state['post'] == ('/api/delete',dict(ids=[key],versions={key:stamp}))
            assert js("!$('#deleteDialog').open&&!selected.size&&fileVersions.get(library[0].id)==='f'.repeat(32)")
            print('PASS: selection survives a late rescan, POST binds original, 409 clears and reloads')
            js("""window.testRect=s=>$(s).getBoundingClientRect()
                window.testMiddle=s=>testRect(s).top+testRect(s).height/2""")
            for width in (320, 390, 680, 760, 1280):
                view.resize(width, 800)
                wait_until(lambda: js('innerWidth') == width)
                js("navigate('all');$('#select').click();$('.tile').click()")
                assert js("document.documentElement.scrollWidth<=innerWidth && $('#title').clientHeight<50"), width
                assert js("$('#selectionbar').getBoundingClientRect().right<=innerWidth"), width
                js("searchBar(true);$('#slideStart').click()")
                assert js("slideModal.open&&slideModal.scrollWidth<=innerWidth&&$('#slideBar').getBoundingClientRect().bottom<=innerHeight+1"), width
                js("$('#slideBack').click()")
                assert js("!$('#smartFilters').hidden&&document.documentElement.scrollWidth<=innerWidth"), width
                assert js("$('#clear').getBoundingClientRect().right<=rail.getBoundingClientRect().left"), width
                js("pageTitle('模拟相册长标题'.repeat(30))")
                assert js("""testRect('#title').width>20&&testRect('#count').width>0&&
                          Math.abs(testMiddle('#title')-testMiddle('#toggleSidebar'))<2&&
                          Math.abs(testMiddle('#title')-testMiddle('#count'))<2"""), width
                js("$('#cancelSelect').click();openViewer(0);fileMenu(true)")
                assert js("""Math.abs(testMiddle('#closeViewer')-testMiddle('#moreFile'))<2&&
                         testRect('#fileMenu').left>=0&&testRect('#fileMenu').right<=innerWidth&&
                         testRect('#stage').height>0&&$('#viewer').scrollWidth<=$('#viewer').clientWidth"""), width
                js("closeViewer();navigate('visual')")
                assert js("!testRect('#count').width&&testRect('#visualQuery').width>0"), width
                js("navigate('docs')")
                assert js("testRect('#count').width>0&&testRect('#subtitle').height>0"), width
            print('PASS: 5 viewport widths')
            for width in (320, 720, 1080):
                view.resize(width, 570)
                wait_until(lambda: js('innerWidth') == width)
                js("""navigate('all','海岸');$('#select').click();$('#sort').value='name';render()""")
                assert js("""$('#title').clientWidth>0&&$('#title').scrollWidth<=$('#title').clientWidth+1&&
                         document.documentElement.scrollWidth<=innerWidth"""), width
                js("$('#sort').value='new';navigate('all')")
            view.resize(720, 480)
            wait_until(lambda: js('innerWidth===720 && innerHeight===480'))
            js("navigate('all');pageTitle('LongName'.repeat(20));themeChoice='dark';systemAppearance()")
            assert js("$('#title').clientHeight<50 && $('#title').title.length===160")
            assert js("!getComputedStyle($('#showSearch')).transitionProperty.split(', ').includes('color')")
            wait_until(lambda: js("!$('#navStep').disabled"))
            assert js("""testRect('#guide').bottom<=innerHeight &&
                      testRect('[data-nav=all]').height>=35 && testRect('#phoneHub').height>=35""")
            js("window.fixedFooterTop=testRect('#phoneHub').top;window.listY=scrollY;$('#navStep').click()")
            wait_until(lambda: js("$('.navScroll').scrollTop>0"))
            js("$('.navScroll').scrollTop=$('.navScroll').scrollHeight")
            wait_until(lambda: js("$('#navStep').classList.contains('up')"))
            assert js("""testRect('#folders summary').bottom<=testRect('.navScroll').bottom+1&&
                      testRect('#phoneHub').top===fixedFooterTop&&scrollY===listY""")
            js("$('#navStep').click()")
            wait_until(lambda: js("$('.navScroll').scrollTop<1"))
            assert js("testRect('#phoneHub').top===fixedFooterTop&&scrollY===listY")
            print('PASS: sidebar scrolls independently, fixed controls and full-height rows')
            js("layoutOptions(true)")
            assert js("testRect('#displayOptions').top>=testRect('#display').bottom&&testRect('#displayOptions').bottom<=innerHeight")
            for skin in ('classic','aurora'):
                js(f"""document.querySelector('[data-option="skin"][value="{skin}"]').click()""")
                assert js(f"""document.documentElement.dataset.skin==='{skin}'&&
                         document.querySelector('[data-option="skin"][aria-pressed="true"]').value==='{skin}'""")
            print('PASS: Aurora and Classic share one view, theme controls stay anchored')
            js("""layoutOptions(false);pane(true)
                drawHub({paired:false,choices:[],pin:'',host:'',active:false,running:false,usb:false})
                $('#hub').showModal()""")
            assert js("testRect('#wireRead').bottom<=testRect('#hub').bottom")
            js("""pane(false,true)
                drawHub({paired:true,choices:[['192.168.2.1','WLAN']],pin:'',host:'',active:false,running:false,usb:false})""")
            assert js("""!$('#uploadPane').hidden&&$('#wifiPane').hidden&&$('#usbPane').hidden&&
                !$('#acceptWifi').disabled&&!$('#allowBooks').checked&&$('#uploadNic').value==='192.168.2.1'""")
            assert js("""testRect('#guide').bottom<=innerHeight && !$('#studioNav') &&
                $('#hub').scrollWidth<=$('#hub').clientWidth+2""")
            js("""$('#hub').close();navigate('albums')""")
            assert js("""!!$('#workBar [data-tool="新建相册"]')&&!!$('#workBar [data-tool="保存智能相册"]')""")
            js("""navigate('all');$('#select').click();$('.tile').click()""")
            assert js("""['加入相册','标签与备注','改日期','导出'].every(t=>!!$('#selectionbar [data-tool="'+t+'"]'))""")
            js("""$('#cancelSelect').click();$('[data-scope="资料库"]').click()""")
            assert js("""mode==='work'&&!!$('#workBar [data-tool=ocr]')&&location.pathname==='/'""")
            js("""$('[data-scope="日期修复"]').click()""")
            assert js("""mode==='work'&&organizer.scope.title==='日期修复'&&location.pathname==='/'""")
            for section in ['资料库','日期修复','重复与连拍','精选回忆']:
                js("document.querySelector('[data-scope="+section+"]').click()")
                wait_until(lambda: js("organizer.scope.title==='"+section+"'"))
                if section in ('重复与连拍','精选回忆'):
                    wait_until(lambda: js("!!document.querySelector('#workCards section .shot')"))
                    assert js("!document.querySelector('dialog[open]') && $('#select').hidden && $('.search').hidden")
                    assert state['post'][1]['automatic'] is True
                    if section=='重复与连拍':
                        js("document.querySelectorAll('#workCards .shot')[1].click()")
                        assert js("document.querySelectorAll('#workCards .shot')[1].getAttribute('aria-pressed')==='true'")
                js("document.querySelector('[data-tool=栏目教程]').click()")
                for i in range(1,4):
                    assert js("!!document.querySelector('#workBar .howTo')&&organizer.scope.tip==="+str(i))
                    js("document.querySelector('[data-tool=教程下一步]').click()")
                assert js("!document.querySelector('.howTo') && !document.querySelector('dialog[open]')")
            print('PASS: all four in-place guides and automatic suggestions')
            print('PASS: visible tutorial, third phone tab, albums, selection tools and in-place filters')
            js("$('#hub').close();navigate('all');searchBar(true);toggleFilter('无此记录')")
            assert js("testRect('#resetFilter').bottom<=innerHeight")
            js("navigate('all')")
            print('PASS: title baselines, count updates, viewer actions, compact options, USB and empty state')
            js('''adding=true; correctionIds=[library[0].id]
              additionData={groups:Array.from({length:38},(_,i)=>({id:'p'+i,ids:[],
                name:'长名字'.repeat(14),cover:library[i].id,box:[0,0,1,1],present:0}))}
              $('#correctionTitle').textContent='添加到人物'
              $('#correctionHint').textContent='已选择若干照片。'.repeat(6)
              $('#targetSearch').hidden=$('#targetFaces').hidden=false
              drawTargets();$('#correction').showModal();$('.face[data-target]').click()''')
            assert js("$('#targetFaces').children.length===38 && !$('#applyCorrection').disabled")
            assert js("$('#correction').scrollHeight<=$('#correction').clientHeight+1")
            assert js("$('#applyCorrection').getBoundingClientRect().bottom<=innerHeight")
            assert js("$('.face strong').clientHeight<30 && $('.face').title.length===42")
            wait_until(lambda: js("!!$('#targetFaces .unavailable')"))
            assert js("$('#targetFaces .unavailable').textContent==='无预览'")
            js('''$('#correction').close();$('#crossPanel').showModal()
              $('#crossList').innerHTML='<label><input type="checkbox" checked><span>'+('test'.repeat(400))+'</span></label>'
              $('#crossActions').hidden=false;updateReview()''')
            assert js("!$('#crossApply').disabled && $('#crossApply').getBoundingClientRect().bottom<=innerHeight")
            js("reviewAsk(true)")
            assert js("!$('#crossAsk').hidden && $('#crossDelete').getBoundingClientRect().bottom<=innerHeight")
            print('PASS: missing portrait, short review and permanent-deletion warning')
            print('PASS: short viewport, dark switch, 38 long names and visible confirmation')
        finally:
            stop.set()
            view.close()
            view.deleteLater()
            app.processEvents()
            server.shutdown()


if __name__ == '__main__':
    run()
