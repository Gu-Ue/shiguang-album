"""Short lived per-pair access. Never proxy arbitrary PC commands or credentials."""
import hashlib
import json
from threading import Lock
from time import monotonic
import standby
import wireless

GATE=Lock()
ACTIONS={'open','resume','new','erase','draft','ask','exclude','omit','confirm',
         'stop','chat','approve','stream_state','keep_results','cancel_review','ideas','ignore'}


def revoke(state):
    with GATE:
        active=getattr(state,'assistant',None)
        state.assistant=None
        if active:
            if getattr(active,"enhancement",None):
                active.enhancement.close()
            active.desk.stop.set()
            active.desk.store.cancel()


class Access:
    def __init__(self,app,st,device,remote):
        from assistant_desk import Desk
        known={standby.identifier(k):k for k in st.tokens}
        if device not in known:
            raise ValueError('请重新核对配对设备')
        self.key=known[device]
        self.device=device
        self.until=monotonic()+1800
        self.owner=None
        self.config=None
        self.provider=None
        if remote:
            owner=getattr(app,'_assistant',None)
            if not owner or not owner.store.active:
                raise ValueError('请先在电脑 AI 助手选择模型连接')
            self.owner=owner
            self.config=owner.store.current()
            self.provider=owner.store.active
        identity=[self.key,self.provider]
        if self.config:
            identity.extend([self.config.url,self.config.model])
        channel=hashlib.sha256(json.dumps(identity).encode()).hexdigest()
        self.desk=Desk(app,channel)
        if self.config:
            # Only a borrowed, in-memory handle, never a second persistent secret.
            self.desk.store.borrow(self.provider,self.config)
            for chat in self.desk.chats:
                chat['provider']=self.provider
        self.desk.guard=lambda: self.valid(st)
        self.desk.mobile_model_authorized=bool(self.config)
        self.remaining=3

    def valid(self,st):
        if (getattr(st,'assistant',None) is not self or self.until<=monotonic()
                or self.key not in st.tokens or getattr(st,'sync_job',None)):
            return False
        if self.owner:
            try:
                return self.owner.store.active==self.provider and self.owner.store.current()==self.config
            except ValueError:
                return False
        return True

    def run(self,st,key,b):
        if not self.valid(st) or key!=self.key:
            raise PermissionError
        if not isinstance(b,dict) or b.get('action') not in ACTIONS:
            raise PermissionError
        action=b['action']
        if action=='confirm' and not getattr(st,'books_allowed',False):
            raise ValueError('请在电脑单独允许手机同步虚拟相册')
        if action=='approve' and self.config:
            with GATE:
                if self.remaining<=0:
                    raise ValueError('本次手机授权已达到 3 次请求上限')
                self.remaining-=1
        if action=='chat' and b.get('pictures'):
            raise ValueError('请在电脑核对要发送的小图')
        if action=='new' and len(b.get('ids',[]))>30000:
            raise ValueError('请缩小范围')
        self.desk.can_write=lambda: self.valid(st) and bool(getattr(st,'books_allowed',False))
        res=self.desk.run(b)
        if not self.valid(st):
            raise PermissionError
        if res.get('created'):
            st.refresh()
            import books
            res['books']=books.snapshot(self.desk.app)
        if action in ('open','ignore','ideas'):
            res['ideas']=self.desk.ideas()
        res.pop('connections',None)
        chat=res.get('chat')
        if chat:
            chat=dict(chat)
            chat.pop('provider',None)
            chat['turns']=[{k:t[k] for k in ('text','reply','tools','delta') if k in t} for t in chat['turns']]
            res['chat']=chat
        res['model']=self.config.model if self.config else '电脑本机模型' if res.get('localModel') else '本机指令'
        res['endpoint']=self.config.url if self.config else ''
        res['writable']=bool(getattr(st,'books_allowed',False))
        return res


def post(handler,app):
    st=handler.server.state
    local=getattr(handler.server,'local_ip','') or handler.server.server_address[0]
    if (not wireless.headers_ok(handler,st) or not standby.lan(local)
            or not standby.lan(handler.client_address[0]) or getattr(st,'sync_job',None)):
        return handler.reply(status=403)
    key=hashlib.sha256(handler.headers['Authorization'][7:].encode()).hexdigest()
    try:
        size=int(handler.headers['Content-Length'])
        if not 0<size<=1500000:
            return handler.reply(status=400)
        b=json.loads(handler.rfile.read(size))
        active=getattr(st,'assistant',None)
        if not active:
            raise PermissionError
        if isinstance(b,dict) and b.get("action")=="enhance":
            import scenery_mobile
            with GATE:
                if not active.valid(st) or key!=active.key:
                    raise PermissionError
                if not getattr(active,"enhancement",None):
                    active.enhancement=scenery_mobile.Session(app)
                result=active.enhancement.request(st,b)
        else:
            result=active.run(st,key,b)
    except PermissionError:
        return handler.reply(dict(error='请在电脑为本机开启助手授权'),status=403)
    except ValueError as exc:
        result=dict(error=str(exc) if not isinstance(exc,json.JSONDecodeError) else '请检查内容')
    except Exception:
        result=dict(error='本次操作失败，请检查连接或重新载入')
    return handler.reply(result)
