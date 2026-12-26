"""Session-scoped MCP server. stdio relays require a short-lived desktop grant."""
import json
import os
import secrets
import sys
from datetime import date
from threading import Event, Lock
from time import monotonic

VERSION = "2025-11-25"
SUPPORTED = (VERSION, "2025-06-18", "2025-03-26", "2024-11-05")


def schema(name, desc, fields=None, required=()):
    return dict(name=name, description=desc, inputSchema=dict(
        type="object", properties=fields or {}, required=list(required), additionalProperties=False))


def string(limit=80):
    return dict(type="string", maxLength=limit)


def integer(low=1, high=80):
    return dict(type="integer", minimum=low, maximum=high)


TOOLS = [
    schema("album_stats", "统计授权范围内的照片、收藏、截图和当前候选数。"),
    schema("list_albums", "列出授权范围内的虚拟相册及照片数量。"),
    schema("search_photos", "按主题、标签、相册、日期查找，或继续调整上一批候选。只填写用户指定的条件。", {
        "query": string(), "year": integer(1900, 2100), "month": integer(1, 12), "day": integer(1, 31),
        "limit": integer(), "exclude_screenshots": {"type": "boolean"},
        "favorites_only": {"type": "boolean"}, "deduplicate": {"type": "boolean"},
        "album": string(), "reset": {"type": "boolean"}}),
    schema("inspect_selection", "查看当前候选的编号、主题和匹配理由，未实际看图。"),
    schema("similar_photos", "查看候选中某张照片的相似组，仅在本次范围内查找。", {"number":integer()}, ["number"]),
    schema("show_photo", "在相册里打开指定候选的大图，不传照片。", {"number":integer()}, ["number"]),
    schema("propose_album", "为当前候选拟相册名，只生成草稿，用户核对后才能创建。",
           {"title":string(64)}, ["title"]),
    schema("propose_favorites", "提议收藏当前候选。只有电脑用户点确认后才写入。"),
]


def validate(tool, args):
    spec = tool["inputSchema"]
    if not isinstance(args, dict) or not set(spec["required"]) <= set(args) <= set(spec["properties"]):
        raise ValueError("参数不匹配")
    for k, v in args.items():
        rule = spec["properties"][k]
        if rule["type"] == "integer":
            valid = type(v) is int and rule["minimum"] <= v <= rule["maximum"]
        elif rule["type"] == "boolean":
            valid = type(v) is bool
        else:
            valid = isinstance(v, str) and len(v) <= rule["maxLength"] and v.isprintable()
        if not valid or ('enum' in rule and v not in rule['enum']) or (rule.get('minLength') and not v.strip()):
            raise ValueError("请检查条件或编号")


class Server:
    def __init__(self, app, chat, stop, *, private=False, mobile=False):
        import assistant_actions as actions
        self.app, self.chat, self.stop = app, chat, stop
        self.private, self.mobile = private, mobile
        self.whole = chat.get("ids") is None
        self.tools = {t["name"]: t for t in TOOLS+actions.EXTRA if not mobile or
                      (t in TOOLS and t["name"]!="propose_favorites") or t["name"] in actions.MOBILE}
        self.ui=[]
        self.stage = 0
        self.trace = []
        self.focus = None
        self.calls = 0

    def rpc(self, msg):
        ident = msg.get("id") if isinstance(msg, dict) else None
        def error(code, reason):
            return dict(jsonrpc="2.0", id=ident, error=dict(code=code, message=reason))
        if not isinstance(msg, dict) or msg.get("jsonrpc") != "2.0" or not isinstance(msg.get("method"),str):
            return error(-32600, "Invalid Request")
        method, params = msg["method"], msg.get("params", {})
        if "id" not in msg:
            if method == "notifications/initialized" and self.stage == 1:
                self.stage = 2
            return None
        if not isinstance(params, dict):
            return error(-32602, "Invalid params")
        if method == "initialize" and self.stage == 0:
            self.stage = 1
            version = params.get("protocolVersion")
            result = dict(protocolVersion=version if version in SUPPORTED else VERSION,
                          capabilities={"tools":{"listChanged":False}},
                          serverInfo={"name":"shiguang-album","version":"1.0.0"})
        elif method == "ping":
            result = {}
        elif self.stage != 2:
            return error(-32002,"请先初始化会话")
        elif method == "tools/list":
            result = dict(tools=list(self.tools.values()))
        elif method == "tools/call":
            name = params.get("name")
            if not isinstance(name,str) or name not in self.tools:
                return error(-32602, "未授权的工具")
            args = params.get("arguments", {})
            self.calls += 1
            if self.calls > 24 or self.stop.is_set():
                return error(-32001, "请重新开始会话")
            try:
                validate(self.tools[name],args)
                content = self.invoke(name,args)
                result = dict(content=[dict(type="text",text=json.dumps(content,ensure_ascii=False))],isError=False)
                self.trace.append(name)
            except (ValueError, KeyError, OSError, TypeError, IndexError, StopIteration):
                result = dict(content=[dict(type="text",text="条件无效、没有候选或范围已变化，请调整后再试。")],isError=True)
        else:
            return error(-32601,"Method not found")
        return dict(jsonrpc="2.0", id=ident, result=result)

    def start(self):
        self.rpc(dict(jsonrpc="2.0", id=1, method="initialize",params=dict(protocolVersion=VERSION,
                      capabilities={},clientInfo={"name":"album-chat","version":"1"})))
        self.rpc(dict(jsonrpc="2.0",method="notifications/initialized"))
        return self.rpc(dict(jsonrpc="2.0",id=2,method="tools/list"))["result"]["tools"]

    def tool(self,name,arguments):
        response = self.rpc(dict(jsonrpc="2.0",id=3+self.calls,method="tools/call",
                                 params=dict(name=name,arguments=arguments)))
        if "error" in response or response["result"]["isError"]:
            raise ValueError("未执行该工具，请检查选片条件、范围或候选编号")
        return json.loads(response["result"]["content"][0]["text"])

    def allowed(self):
        import assistant_desk as desk
        app = self.app
        with app.LOCK:
            if not app.READY or app.SCANNING:
                raise ValueError("请等待扫描")
            protected = set(app.document_ids())
            omitted = set(self.chat["omitted"]) | set(self.chat["filters"].get("excluded",[]))
            scope = self.chat["ids"] if self.chat["ids"] is not None else app.INDEX
            return {k:app.INDEX[k] for k in scope if k not in omitted and k in app.INDEX
                    and desk.permitted(app.INDEX[k],protected)
                    and (not app.INDEX[k].get("noMemory") or app.INDEX[k].get("category")=="截屏")
                    and (self.private or desk.shareable(app.INDEX[k]))}

    def invoke(self, name, a):
        import assistant_actions as actions
        import assistant_desk as desk
        from assistant_selection import Selection, TOPICS
        import books, insights
        chat = self.chat
        items = self.allowed()
        stars = set(self.app.favorite_ids())
        rows = [r for r in chat["rows"] if r["id"] in items and items[r["id"]]["version"] == r["version"]]
        if name in actions.NAMES:
            return actions.invoke(self,name,a,items,rows)
        if name == "album_stats":
            return dict(照片=len(items),收藏=len(stars.intersection(items)),候选=len(rows),
                        截图=sum(desk.screenshot(r) for r in items.values()))
        if name == "list_albums":
            entries = [(title,len(set(keys).intersection(items))) for title,keys in books.snapshot(self.app).items()]
            return dict(相册=[dict(名称=title if self.private else f"相册{i+1}",数量=n)
                          for i,(title,n) in enumerate((x for x in entries if x[1])) if i<40])
        if name == "search_photos":
            if a.get("reset"):chat.pop("subset",None)
            self.ui=[]
            chat["plan"]=None
            prev = chat["filters"]
            f = Selection([]).filters() if a.get("reset") or not prev else dict(prev)
            f["excluded"] = prev.get("excluded",[])
            for k in ("year","month","day","limit"):
                if k in a:
                    f[k] = a[k]
            if f.get('day'):
                date(f.get('year') or 2000, f.get('month') or 0, f['day'])
            for field,key in (("exclude_screenshots","skip"),("deduplicate","unique"),("favorites_only","favorites")):
                if field in a:
                    f[key] = a[field]
            if a.get("album"):
                f["album"] = a["album"]
            if f.get("album"):
                table = [(title,set(keys).intersection(items)) for title,keys in books.snapshot(self.app).items()]
                table = {title if self.private else f"相册{i+1}":keys for i,(title,keys) in
                         enumerate((t,k) for t,k in table if k)}
                keys=table.get(f["album"],set())
                items = {k:r for k,r in items.items() if k in keys}
                chat['album_members']=list(keys)
            if f.get("favorites"):
                items = {k:r for k,r in items.items() if k in stars}
            q = a.get("query","").strip()
            if q:
                for old,new in (("海滩","海边"),("大海","海边"),("夕阳","日落"),("落日","日落"),("鲜花","花卉")):
                    q=q.replace(old,new)
                topics=sorted(t for t in TOPICS if t in q)
                f["topics"] = topics
                f["keyword"] = "" if topics or q in ("照片","所有照片","全部","全部照片") else q
            wanted = dict(chat, ids=list(items),filters=f,resolved=True)
            found = desk.find(self.app,wanted,self.stop)
            desk.check(self.stop)
            chat.update(rows=found,filters=f,proposal="",title=" · ".join(f["topics"]) or f.get("keyword") or "我的选片")
            rows = found
            self.focus=None
        if name in ("search_photos","inspect_selection"):
            return dict(候选数量=len(rows), 候选=[dict(编号=i+1,主题=r["topics"],依据=r["reason"])
                        for i,r in enumerate(rows[:20])])
        if not rows or not all(r["id"] in items for r in rows):
            raise ValueError("没有候选")
        if name in ("similar_photos","show_photo"):
            if a["number"] > len(rows):
                raise ValueError("编号越界")
            target = rows[a["number"]-1]["id"]
            if name=="show_photo":
                self.focus=target
                return dict(打开候选=a["number"])
            stats=desk.quality_stats(self.app,items)
            group=next((g["ids"] for g in insights.clusters(items,stats,stars) if target in g["ids"]),[])
            if group:
                chat["rows"]=[dict(id=k,version=items[k]["version"],topics=[],reason="画面相近",
                                    year=0) for k in group[:80]]
                chat.update(proposal="",plan=None,subset=group[:80])
            return dict(相似组照片数=len(group))
        if name in ("propose_album","propose_favorites"):
            chat["rows"]=rows
            chat["plan"]=None
        if name=="propose_album":
            chat["title"]=books.title(a["title"])
            chat["proposal"]="album"
        elif name=="propose_favorites":
            chat["proposal"]="favorites"
        return dict(草稿数量=len(rows),状态="等待用户确认，尚未写入")


# Optional standard stdio client bridge. Only a live, per-scope desktop grant works.
class Grant:
    def __init__(self, desk):
        import assistant_actions as actions
        from copy import deepcopy
        self.token=secrets.token_urlsafe(32)
        self.until=monotonic()+600
        self.desk=desk
        self.sid=desk.chats[0]['sid']
        self.lock=Lock()
        chat=deepcopy(desk.chats[0])
        self.server=Server(desk.app,chat,Event())
        chat["ids"]=list(self.server.allowed())+list(actions.videos(self.server))

    def exchange(self, body):
        if monotonic()>=self.until or not secrets.compare_digest(self.token,body.get('token','')):
            raise ValueError('MCP 授权不可用')
        with self.lock:
            if self.desk.grant is not self or self.desk.chats[0]['sid']!=self.sid or self.server.stop.is_set():
                raise ValueError("授权已撤回")
            reply=self.server.rpc(body.get('rpc'))
            if monotonic()>=self.until or self.desk.grant is not self or self.server.stop.is_set():
                raise ValueError("授权已失效")
            return dict(reply=reply)


def stdio(port=18764):
    import http.client
    token=os.environ.pop("SHIGUANG_MCP_TOKEN","")
    if not token:
        raise SystemExit("请在电脑端 AI 助手启用临时 MCP 授权，设置 SHIGUANG_MCP_TOKEN。")
    for line in sys.stdin.buffer:
        if len(line)>65536:
            break
        try:
            rpc=json.loads(line)
            body=json.dumps(dict(token=token,rpc=rpc))
            c=http.client.HTTPConnection("127.0.0.1",port,timeout=30)
            try:
                c.request("POST","/api/assistant-mcp",body,{"Content-Type":"application/json"})
                response=c.getresponse()
                if response.status!=200:
                    raise ValueError
                reply=json.loads(response.read(262144))["reply"]
            finally:
                c.close()
        except Exception:
            reply=dict(jsonrpc="2.0",id=None,error=dict(code=-32001,message="电脑端临时授权不可用"))
        if reply is not None:
            print(json.dumps(reply,ensure_ascii=True),flush=True)


if __name__=="__main__":
    stdio()
