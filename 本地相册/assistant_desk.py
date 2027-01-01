"""Windows owner only. Local filtering and explicit, single-use text reviews."""
from contextlib import closing
from copy import deepcopy
from datetime import date
import json
import secrets
import re
import sqlite3
from threading import Event, Lock

import books
import catalog
import insights
from assistant_connections import Connection, Connections, _protect, save_private
from assistant_selection import Candidate, Selection, TOPICS

_INIT = Lock()
MAX_CALLS = 12


def check(stop):
    if stop.is_set():
        raise ValueError("已停止，未采用本次结果")


def visual_hits(app, topics, allowed, stop):
    """Use the existing local index only. Do not turn a full ranking into positive matches."""
    engine = getattr(app, 'ENGINE', None)
    if not topics or not engine or not engine.status.get('done'):
        return {}
    import visual_search
    if visual_search.DATA != app.DATA or not visual_search.DB.is_file():
        return {}
    try:
        import numpy as np
        with engine.lock:
            ids = engine.tokenizer.encode(' '.join(topics)).ids
        check(stop)
        vector = engine.infer(np.zeros((1, 3, 224, 224), dtype='f'), ids, 'text_embeds')[0]
        norm = np.linalg.norm(vector)
        if not np.isfinite(norm) or norm <= 0:
            return {}
        keys = {p: row for p, row in engine.keys.items() if row[0] in allowed}
        with closing(sqlite3.connect(visual_search.DB.as_uri() + '?mode=ro', uri=True)) as db:
            db.set_progress_handler(lambda: int(stop.is_set()), 500)
            scores = visual_search.ranked_rows(db, keys, vector / norm, cosine=True)
        # Conservative heuristic for suggestions, never a calibrated probability.
        if scores:
            cut = max(.39, scores[0][0] - .035)
            return {key: score for score, key, *_ in scores[:80] if score >= cut}
    except (ImportError, OSError, ValueError, RuntimeError, sqlite3.Error):
        pass
    return {}


def permitted(row, protected):
    return (not row.get('video') and row['id'] not in protected
            and row.get('category', '') in ('', '截屏')
            and not row.get('notes', {}).get('hide')
            and not row.get('hidden') and not row.get('protected'))


def screenshot(row):
    name = (row.get('name', '') + ' ' + row.get('album', '')).lower()
    return row.get('category') == '截屏' or any(t in name for t in ('screenshot', 'screen shot', '截屏', '截图'))


def shareable(row):
    return not (row.get('noMemory') or screenshot(row) or row.get('category')
                or any(t in row.get('path', '').lower() for t in ('聊天', '微信', 'wechat', '证件', 'qq/')))


# Only standalone dates. Don't reinterpret image filenames, long identifiers
# or phone numbers as search constraints.
_SEARCH_DATE = re.compile(
    r'(?<![A-Za-z0-9_])(?:(?P<y>19\d{2}|20\d{2}|2100)'
    r'(?:\s*(?P<sep>[-/.])\s*(?P<m>\d{1,2})(?:\s*(?P=sep)\s*(?P<d>\d{1,2}))?'
    r'|(?P<mm>\d{2})(?P<dd>\d{2})?'
    r'|\s*年\s*(?P<cm>\d{1,2})\s*月(?:\s*(?P<cd>\d{1,2})(?!\d|\s*张))?)'
    r'|(?P<mo>\d{1,2})(?:\s*月\s*|\s*[-/]\s*)(?P<day>\d{1,2})(?!\s*张))'
    r'(?:\s*[日号](?!落|出))?(?![A-Za-z0-9_]|[.][A-Za-z])')


def search_dates(text):
    dates = set()
    def replace(match):
        g = match.groupdict()
        y = int(g['y']) if g['y'] else None
        m = int(g['m'] or g['mm'] or g['cm'] or g['mo'])
        d = int(g['d'] or g['dd'] or g['cd'] or g['day'] or 0)
        has_day = any(g[k] for k in ('d','dd','cd','day'))
        try:
            date(y or 2000, m, d if has_day else 1)
        except ValueError:
            raise ValueError('日期无效，请检查年月日') from None
        dates.add((y,m,d))
        return (f'{y}年' if y else '') + f'{m}月' + (f'{d}日' if d else '')
    normalized = _SEARCH_DATE.sub(replace,text)
    if len(dates)>1:
        raise ValueError('请一次选择一个明确日期')
    return normalized, next(iter(dates), None)


def calendar_filter(text, previous):
    # Month/day constraints stay local even when the user asks for a model review.
    months = {int(v) for v in re.findall(r'([0-9]+)\s*月', text)}
    days = {int(v) for v in re.findall(r'([0-9]+)\s*[日号](?!落|出)', text)}
    if len(months) > 1 or len(days) > 1 or re.search(r'\d{4}[-/.]\d|\d{4}年?.{0,2}[到至].{0,2}\d', text):
        raise ValueError('请一次选择一个日期，例如 2025 年 6 月 1 日')
    m = next(iter(months), previous.get('month'))
    d = next(iter(days), None if months else previous.get('day'))
    if (m is not None and not 1 <= m <= 12) or d is not None and (not m or not 1 <= d <= 31):
        raise ValueError('请检查月份和日期')
    return m, d, bool(months or days)


def quality_stats(app,items):
    with catalog.connect(app.DATA) as db:
        hashes = list({r['sha256'] for r in items.values() if r.get('sha256')})
        stats = {}
        for start in range(0,len(hashes),400):
            batch=hashes[start:start+400]
            fields=','.join('?' for _ in batch)
            stats.update((h,json.loads(raw)) for h,raw in db.execute(
                "SELECT digest,body FROM analysis WHERE digest IN ("+fields+")",batch))
    stats = {k: stats[r['sha256']] for k, r in items.items() if r.get('sha256') in stats}
    return stats


def scoped_items(app, chat, stop):
    filters = chat['filters']
    scope = chat['ids']
    if chat.get('subset') is not None:
        allowed=set(scope) if scope is not None else None
        scope=[k for k in chat['subset'] if allowed is None or k in allowed]
    with app.LOCK:
        if not app.READY or app.SCANNING:
            raise ValueError("图库正在更新，请稍后重试")
        protected = set(app.document_ids())
        items = {k: app.INDEX[k] for k in (scope if scope is not None else app.INDEX)
                 if k in app.INDEX and permitted(app.INDEX[k], protected)}
        favorites = set(app.favorite_ids())
    check(stop)
    year = filters['year']
    omit = set(filters['excluded'])
    items = {k: r for k, r in items.items() if k not in omit
             and (not year or r.get('date', '')[:4] == str(year))
             and (not filters['skip'] or not screenshot(r))
             and (not filters.get('month') or r.get('date', '')[5:7] == f"{filters['month']:02}")
             and (not filters.get('day') or r.get('date', '')[8:10] == f"{filters['day']:02}")}
    if filters.get('favorites'):
        items={k:r for k,r in items.items() if k in favorites}
    if filters.get('album') and not chat.get('resolved'):
        keys=set(chat.get('album_members',[]))
        items={k:r for k,r in items.items() if k in keys}
    return items, favorites


def find(app, chat, stop):
    filters = chat['filters']
    topics = filters['topics']
    items, favorites = scoped_items(app,chat,stop)
    visual = visual_hits(app, topics or ([filters['keyword']] if filters.get('keyword') else []), items, stop) if items else {}
    check(stop)
    stats = quality_stats(app,items)
    groups = {}
    if filters['unique']:
        for i, group in enumerate(insights.clusters(items, stats, favorites)):
            groups.update({k: str(i) for k in group['ids']})
    check(stop)
    rows, reasons = [], {}
    order = sorted(items, key=lambda k: (k in favorites, stats.get(k, {}).get('sharp', 0),
                                          items[k].get('date', '')), reverse=True)
    for pos, key in enumerate(order):
        r = items[key]
        if pos % 256 == 0:
            check(stop)
        notes = r.get('notes', {})
        text = ' '.join([r.get('name', ''), r.get('album', ''), *notes.get('tags', []), *notes.get('albums', [])])
        keyword = filters.get('keyword','').strip()
        if keyword and keyword.casefold() not in text.casefold() and key not in visual:
            continue
        tags = {t for t in TOPICS if t in text}
        exact = set(topics) <= tags and (not keyword or keyword.casefold() in text.casefold())
        if key in visual:
            tags.update(topics)
        elif not exact:
            continue
        year = str(r.get('date', ''))[:4]
        rank = (2 if exact else 0) + visual.get(key, 0) - pos / max(1, len(order)) * .04
        rows.append(Candidate(key, r['version'], int(year) if year.isdigit() else 0,
                              frozenset(tags), groups.get(key, ''), rank, screenshot(r), shareable(r)))
        reasons[key] = ('画面近似' if not exact else '文字匹配' if topics else
                        '已收藏' if key in favorites else '本机筛选')
    picks = Selection.resume(rows, filters).candidates()
    return [dict(id=r.key, version=r.version, topics=sorted(r.tags), reason=reasons[r.key],
                 year=r.year) for r in picks]


def describe(f):
    date_label = ''.join(str(f[k])+unit for k,unit in
                         [('year','年'),('month','月'),('day','日')] if f.get(k))
    labels = [*f['topics'], f.get('keyword'), '只看收藏' if f.get('favorites') else '',
              f.get('album'), date_label, '排除截图' if f['skip'] else '',
              '相似留一张' if f['unique'] else '', f"最多 {f['limit']} 张",
              f"手动排除 {len(f['excluded'])} 张" if f['excluded'] else '']
    return '　'.join(label for label in labels if label)


def fresh(label='全库', ids=None, provider=None):
    return dict(sid=secrets.token_hex(12), label=label, ids=ids, provider=provider,
                draft='', turns=[], filters={}, rows=[], title='', calls=0, budget=None, reserved=0, saved='', omitted=[])


class Desk:
    def __init__(self, app, mobile=''):
        self.app = app
        self.guard=lambda:True
        self.can_write=self.guard
        self.mobile = mobile
        self.turn = self.grant = None
        root = app.DATA / '助手'
        if root.resolve() != root:
            raise ValueError('请检查助手数据目录')
        root.mkdir(exist_ok=True)
        if mobile:
            root = root / ('phone-'+mobile)
            if root.resolve()!=root:
                raise ValueError('请检查手机助手目录')
            root.mkdir(exist_ok=True)
        self.store = Connections(root / 'connections.bin')
        # Keep existing legacy data untouched once a current-only client opens it.
        self.path = root / 'current.bin'
        if not self.path.exists():
            self.path = root / 'sessions.bin'
        self.chats = json.loads(_protect(self.path.read_bytes(), True)) if self.path.exists() else []
        if not self.chats:
            self.chats = [fresh(provider=self.store.active)]
        elif (not mobile and self.store.active and not self.chats[0].get('provider')
              and not any(c.get('provider') == self.store.active for c in self.chats)
              and len(self.chats) < 40):
            self.chats.insert(0, fresh(provider=self.store.active))
        self.lock = Lock()
        self.stop = Event()
        self.review = None

    def ideas(self, dismiss=None):
        import assistant_ideas
        app=self.app
        path=self.path.with_name('ignored.bin')
        status=getattr(getattr(app,'ENGINE',None),'status',{})
        stamp=(app.REVISION,status.get('done',0))
        if app.SCANNING or not app.READY:
            return []
        if getattr(self,'_ideas_revision',None)!=stamp:
            with app.LOCK:
                docs=set(app.document_ids())
                items={k:r for k,r in app.INDEX.items() if permitted(r,docs) and shareable(r) and r.get('date')}
                stars=set(app.favorite_ids())
            self._ideas=assistant_ideas.discover(self,items,stars,stamp[0])
            self._ideas_revision=stamp
        hidden=json.loads(_protect(path.read_bytes(),True)) if path.exists() else []
        if dismiss and any(x['code']==dismiss for x in self._ideas) and dismiss not in hidden:
            save_private(path,hidden+[dismiss])
            hidden.append(dismiss)
        return [v for v in self._ideas if v['code'] not in hidden][:1]

    def call_limit_reached(self, chat):
        # Mobile access is a revocable, timed grant scoped to a paired device.
        # The desktop chat counter must never terminate an active mobile grant.
        return not self.mobile and chat['calls'] >= MAX_CALLS

    def view(self, **extra):
        chat = self.chats[0]
        summary = [{k: r[k] for k in ('sid', 'label', 'saved')} | dict(
            name=r['title'] or r['draft'][:32] or '新对话') for r in self.chats]
        visible = {k: v for k, v in chat.items() if k not in ('ids', 'filters','album_members','subset')}
        visible["turns"]=[{k:v for k,v in t.items() if k!="before"} for t in chat["turns"]]
        visible['omitted'] = sorted(set(chat['omitted']) & {r['id'] for r in chat['rows']})
        import assistant_local, assistant_chat
        for turn in visible["turns"]:
            if turn.get("reply"):
                turn["reply"]=assistant_chat.clean_reply(turn["reply"])
        return dict(chat=visible,localModel=assistant_local.available(),
                    conditions=describe(chat['filters']) if chat['filters'] else '',
                    connections=self.store.summaries(), sessions=summary, maxCalls=None if self.mobile else MAX_CALLS, **extra)

    def commit(self, chats, **extra):
        if self.path.name=="current.bin":
            chats=chats[:1]
        if len(chats) > 40:
            raise ValueError('已有 40 个对话，请先删除不需要的对话')
        if not self.guard():
            raise ValueError("临时权限已失效")
        save_private(self.path, chats)
        self.chats = chats
        return self.view(**extra)

    def candidates(self, chat, external=False):
        app = self.app
        rows = []
        with app.LOCK:
            if not app.READY or app.SCANNING:
                raise ValueError('请等待图库更新完成')
            docs = set(app.document_ids())
            scope = set(chat['ids']) if chat['ids'] is not None else None
            for item in chat['rows']:
                k = item['id']
                if scope is not None and k not in scope:
                    raise ValueError('照片不在本次范围内')
                row, _ = app.checked_item(k, item['version'])
                if not permitted(row, docs):
                    raise ValueError('照片状态已变，请重新筛选')
                if external and (k in chat['omitted'] or not item['topics'] or not shareable(row)):
                    continue
                rows.append(Candidate(k, item['version'], item['year'], frozenset(item['topics']),
                                      shareable=external))
        return rows

    def prepare(self, chat, test):
        if self.call_limit_reached(chat):
            raise ValueError('本对话已达调用上限')
        if not self.store.active or chat['provider'] != self.store.active:
            raise ValueError('请先选择连接，再从新对话发起')
        if test:
            rows = [Candidate('sample', '', 0, frozenset({'海边'}), shareable=True)]
        else:
            rows = self.candidates(chat, True)
            if not rows:
                raise ValueError('没有可供文字复核的主题候选，仍可在本机选择')
        selection = Selection(rows)
        selection.refine(f'最多 {len(rows)} 张', date.today().year)
        review = self.store.prepare(selection.batch())
        self.review = (review, test, rows)
        return self.view(review=dict(url=review.url, text=review.text, ticket=review.ticket,
                                     count=review.count, test=test, cost=review.cost, model=self.store.current().model))

    def charge(self,body):
        chats=deepcopy(self.chats)
        chat=chats[0]
        if self.call_limit_reached(chat):
            raise ValueError('本对话已达调用上限')
        # The user supplies a provider-enforced upper bound in cents. Never infer prices.
        budget, cap = body.get('budget'), body.get('cap')
        if ((not self.mobile or getattr(self, 'mobile_model_authorized', False)) and body.get('noBudget') is True and chat['budget'] is None
                and budget is None and cap is None):
            chat['calls'] += 1
            self.commit(chats)
            return
        if (type(budget) is not int or type(cap) is not int or not 0 <= cap <= budget <= 1_000_000
                or chat['budget'] not in (None, budget) or chat['reserved'] + cap > budget):
            raise ValueError('请核对单次费用上限和对话剩余预算')
        chat['budget'] = budget
        chat['reserved'] += cap
        chat['calls'] += 1
        self.commit(chats)  # Count even a timeout, never replay on restart.

    def approve(self, body, chats):
        chat = chats[0]
        pending, self.review = self.review, None
        if not pending or body.get('ticket') != pending[0].ticket or body.get('agree') is not True:
            raise ValueError('请重新核对文字和费用')
        review, test, rows = pending
        if not test and self.candidates(chat, True) != rows:
            raise ValueError('候选变化，请重新预览')
        check(self.stop)
        self.charge(body)
        check(self.stop)
        proposal = self.store.approve(review, accept_unknown_cost=True)
        check(self.stop)
        if test:
            return self.view(note='文字和结构化回复测试通过，未测试图片')
        if self.candidates(chat, True) != rows:
            raise ValueError('照片已变化，已丢弃建议')
        # A model may suggest but cannot write an album or change manual exclusions.
        return self.view(suggestion=dict(title=proposal.name, picks=[r.key for r in proposal.rows],
                                         reviewed=[r.key for r in rows]))

    def run(self, b):
        action = b['action']
        if action == 'stream_state':
            sid,ticket,text=getattr(self,'partial',(None,None,''))
            visible=bool(ticket and b.get('ticket')==ticket and b.get('sid')==sid and not self.stop.is_set())
            return dict(partial=text if visible else '')
        if action == 'stop':
            self.review = self.turn = None
            self.stop.set()
            self.store.cancel()
            return dict(stopped=True)
        if not self.lock.acquire(blocking=False):
            raise ValueError('助手仍在处理，请稍后再试')
        try:
            self.stop = Event()
            return self.command(action, b)
        finally:
            self.partial=(None,None,"")
            self.lock.release()

    def command(self, action, b, *, branch=None):
        if action in ('ideas','ignore'):
            return self.view(ideas=self.ideas(b.get('code') if action=='ignore' else None))
        if b.get("currentOnly") is True and self.path.name=="sessions.bin" and action in ("open","new"):
            self.path=self.path.with_name("current.bin")
            self.chats=self.chats[:1]
        if action in ('open','cancel_review'):
            self.review = self.turn = None
            self.store.cancel()
            return self.view()
        chats = deepcopy(self.chats) if branch is None else branch
        chat = chats[0]
        if b.get('sid') != chat['sid']:
            raise ValueError('对话已切换，请重新载入')
        if action in ('batch_state','stop_batch') and not self.mobile:
            import assistant_actions
            return assistant_actions.batch_state(self,chat,b)
        if action=='keep_results' and self.turn:
            turn,self.turn=self.turn,None
            return turn.keep(self,b)
        if action == 'approve':
            if self.turn:
                turn,self.turn=self.turn,None
                return turn.approve(self,b)
            return self.approve(b, chats)
        self.store.cancel()
        self.review = self.turn = None
        if action in ('chat','confirm_favorites','confirm_plan','dismiss_plan') and self.grant:
            self.grant.server.stop.set()
            self.grant=None
        if action=='confirm_plan' and not self.mobile:
            import assistant_actions
            return assistant_actions.confirm(self,chats,b)
        if action=='dismiss_plan' and not self.mobile:
            chat.update(plan=None,proposal='')
            return self.commit(chats)
        if action=='check_models' and not self.mobile:
            return self.view(connectionCheck=self.store.check_models(b.get('id')))
        if action=='probe' and not self.mobile:
            import assistant_chat
            return assistant_chat.probe(self,b)
        if action=='chat':
            import assistant_chat
            return assistant_chat.begin(self,b)
        if action in ('grant','revoke','import_proposal') and not self.mobile:
            from assistant_mcp import Grant
            if action=='import_proposal':
                session=self.grant
                if not session or session.sid!=chat['sid'] or session.until<=__import__('time').monotonic():
                    raise ValueError('临时连接已过期')
                with session.lock:
                    session.check_active()
                    if not session.server.trace:
                        raise ValueError('暂无工具结果')
                    draft=session.server.chat
                    for k in ('rows','filters','title','proposal','album_members'):
                        chat[k]=deepcopy(draft.get(k,'')) if k=='proposal' else deepcopy(draft.get(k,[]))
                    for k in ('plan','subset'):
                        chat[k]=deepcopy(draft.get(k))
                    if any(r.get('video') for r in chat['rows']):
                        import assistant_actions
                        clips=assistant_actions.videos(session.server)
                        if any(r['id'] not in clips or clips[r['id']]['version']!=r['version'] for r in chat['rows']):
                            raise ValueError('视频不在当前范围')
                    else:self.candidates(chat)
                    chat['turns'].append(dict(text='接收本次 MCP 选片',reply='请核对本机候选，尚未写入。'))
                self.grant=None
                return self.commit(chats,focus=session.server.focus,ui=session.server.ui)
            if action=='grant' and chat['saved']:
                raise ValueError('已成册，请新建对话')
            if self.grant:self.grant.server.stop.set()
            self.grant=Grant(self) if action=='grant' else None
            return self.view(grant=self.grant.token if self.grant else '')
        if action=='confirm_favorites' and not self.mobile:
            if chat.get('proposal')!='favorites':
                raise ValueError('尚无收藏建议')
            rows=[r for r in self.candidates(chat) if r.key not in chat['omitted']]
            if not rows or [r.key for r in rows]!=b['ids']:
                raise ValueError('请核对收藏列表')
            self.app.set_favorites(dict(ids=b['ids'],versions={r.key:r.version for r in rows},value=True))
            chat['proposal']=''
            return self.commit(chats,created=True,note='已确认收藏')
        if action in ('new','select','save','disable','remove','erase','resume','confirm','ask','exclude','omit') and self.grant:
            self.grant.server.stop.set()
            self.grant=None
        if action == 'draft':
            if not isinstance(b['text'], str) or len(b['text']) > 1000:
                raise ValueError('草稿最多 1000 字')
            chat['draft'] = b['text']
            return self.commit(chats)
        if action == 'new':
            idea=None
            if 'idea' in b:
                idea=next((v for v in self.ideas() if v['code']==b['idea']),None)
                if not idea:
                    raise ValueError('建议已变化，请刷新')
                b=dict(b,kind='selected',ids=idea['ids'])
            kind = b.get('kind', 'all')
            label = {'all': '全库', 'selected': '已选照片', 'album': '当前相册'}[kind]
            ids = None
            if kind != 'all':
                ids = b['ids']
                if not isinstance(ids, list) or not ids or len(set(ids)) != len(ids):
                    raise ValueError('请先选择照片')
                with self.app.LOCK:
                    if any(k not in self.app.INDEX or self.app.INDEX[k]['video'] for k in ids):
                        raise ValueError('范围已变化，请重新选择')
                label += f" · {len(ids)} 张"
            if not chat['turns'] and not chat['draft'] and not chat['calls']:
                chats.pop(0)
            chats.insert(0, fresh(label, ids, self.store.active))
            if idea:
                c=chats[0]
                c['title']=idea['title']
                c['filters']=Selection([]).filters()
                c['rows']=find(self.app,c,self.stop)
                c['turns']=[dict(text='查看成册建议',reply='依据'+idea['source']+'在电脑本地选出 '+str(len(c['rows']))+' 张，可继续筛选，尚未成册。')]
                self.commit(chats)
                self.ideas(idea['code'])
                return self.view()
        elif action in ('resume', 'erase'):
            other = next((x for x in chats if x['sid'] == b['id']), None)
            if not other:
                raise ValueError('对话已删除')
            if action=='erase' and getattr(self,'batch_sid',None)==other['sid']:
                self.batch_stop.set()
                self.batch_images=[]
                self.batch_sid=None
            chats.remove(other)
            if action == 'resume':
                chats.insert(0, other)
            if not chats:
                chats.append(fresh(provider=self.store.active))
        elif action in ('save', 'select', 'disable', 'remove'):
            key = b.get('id') or None
            old = self.store.active
            replacing = (action == 'select' and (key != old or chat['provider'] != key)
                         or action != 'select' and key and key == old)
            if replacing and len(chats) >= 40 and (chat['turns'] or chat['draft'] or chat['calls']):
                raise ValueError('请先删除一个不需要的旧对话，再切换连接')
            if action == 'save':
                data = b['config']
                conf = Connection(data['name'].strip(), data['base'].strip(), data['model'].strip(),
                                  data['protocol'], data['key'], data['anonymous'], actor=data.get('actor',''))
                self.store.save(conf, key, confirm_same_key=b.get('confirmKey') is True)
            elif action == 'select':
                self.store.select(key)
            elif action == 'disable':
                self.store.disable(key)
            else:
                self.store.remove(key)
            if action in ('save', 'remove', 'disable') and key:
                for session in chats:
                    if session['provider'] == key:
                        session['provider'] = None
            if old != self.store.active or action == 'save' and key and old == key or (
                    action == 'select' and chat['provider'] != self.store.active):
                if not chat['turns'] and not chat['draft'] and not chat['calls']:
                    chats.pop(0)
                chats.insert(0, fresh(provider=self.store.active))
        elif action == 'prepare':
            return self.prepare(chat, b.get('test') is True)
        elif action in ('ask', 'exclude'):
            from assistant_chat import selection_snapshot
            prior=selection_snapshot(chat)
            if chat['saved']:
                raise ValueError('已成册，请新建对话')
            chat.update(proposal='',plan=None)
            s = Selection.resume([], chat['filters'])
            if action == 'ask':
                text = b['text']
                if not isinstance(text, str) or not 1 <= len(text.strip()) <= 1000:
                    raise ValueError('请输入 1 到 1000 字的选片条件')
                if re.search('重新搜索|重新找|重新查|从头找',text):
                    keep=chat['filters'].get('excluded',[])
                    chat.pop('subset',None)
                    chat['filters']=dict(Selection([]).filters(),excluded=keep)
                elif re.search('改成|改为|换成|换为',text) and any(t in text for t in TOPICS):
                    chat['filters'].update(topics=[],keyword='')
                if re.search('所有年份|不限年份|跨年',text) and chat['filters']:
                    chat['filters'].update(year=None,month=None,day=None)
                s=Selection.resume([],chat['filters'])
                normalized, _ = search_dates(text)
                if re.fullmatch(r'(?:19|20)\d{2}|2100', normalized.strip()):
                    normalized = normalized.strip() + '年'
                month, day, dated = calendar_filter(normalized, chat['filters'])
                normalized = re.sub(r'(\d)\s+年', r'\1年', normalized.strip())
                if re.search('相似|类似|近似|连拍',text) and re.search('留一|留1|每组一',text):
                    normalized+=' 相似的留一张'
                if dated and not re.search(r'\d+\s*张', normalized):
                    normalized += f" 最多 {s.filters()['limit']} 张"
                s.refine(normalized, date.today().year)
                if day:
                    try:
                        date(s.filters()['year'] or 2000, month, day)
                    except ValueError:
                        raise ValueError('日期无效，请检查年月日') from None
            else:
                if b['id'] not in [r['id'] for r in chat['rows']]:
                    raise ValueError('候选已变化')
                month, day = chat['filters'].get('month'), chat['filters'].get('day')
                s.exclude(b['id'])
                text = '排除这张照片'
            chat['filters'] = dict(chat['filters'], **s.filters(), month=month, day=day)
            before = {r['id'] for r in chat['rows']}
            chat['rows'] = find(self.app, chat, self.stop)
            check(self.stop)
            now = {r['id'] for r in chat['rows']}
            answer = (f'找到 {len(now)} 张，增加 {len(now-before)} 张、移出 {len(before-now)} 张'
                      if now else '没有找到匹配照片，可以调整条件或新建对话')
            chat['turns'] = (chat['turns'] + [dict(before=prior,text=text, reply=answer)])[-40:]
            if action == 'ask':
                chat['draft'] = ''
            if not chat['title']:
                chat['title'] = ' · '.join(chat['filters']['topics']) or '我的选片'
        elif action == 'omit':
            if chat['saved']:
                raise ValueError('已成册，请新建对话')
            ids = b['ids']
            if not isinstance(ids, list) or not set(ids) <= {r['id'] for r in chat['rows']}:
                raise ValueError('请重新检查候选')
            if chat.get('proposal')=='plan':chat.update(plan=None,proposal='')
            outside = set(chat['omitted']) - {r['id'] for r in chat['rows']}
            chat['omitted'] = sorted(set(ids) | outside)
            chat['title'] = books.title(b['title'])
        elif action == 'confirm':
            if chat['saved']:
                return self.view(note='已成册，请在我的相册中查看')
            rows = [r for r in self.candidates(chat) if r.key not in chat['omitted']]
            if not rows or [r.key for r in rows] != b['ids']:
                raise ValueError('请核对入册照片')
            s = Selection(rows)
            s.refine(f'最多 {len(rows)} 张', date.today().year)
            p = s.review(name=b['title'])
            with self.app.LOCK:
                docs = set(self.app.document_ids())
                s.confirm(self.app, p, lambda k: self.can_write() and permitted(self.app.INDEX[k], docs), approved=True)
            chat['saved'] = chat['title'] = p.name
            return self.commit(chats, created=True)
        else:
            raise ValueError('未知助手操作')
        return self.commit(chats)


def handle(app, body):
    try:
        with _INIT:
            if not hasattr(app, '_assistant'):
                app._assistant = Desk(app)
        return app._assistant.run(body)
    except (json.JSONDecodeError, UnicodeError, OSError, RuntimeError, sqlite3.Error):
        return dict(error='无法读取本机助手数据或连接服务，请检查后重试')
    except ValueError as exc:
        return dict(error=str(exc))
    except Exception:
        return dict(error='未完成本次操作，请重新载入对话')
