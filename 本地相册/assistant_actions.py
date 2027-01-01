"""Bounded album operations. Tools read snapshots and stage proposals only."""
from collections import Counter
from datetime import date, datetime
from pathlib import Path
import hashlib
import json
import re
import sys
import books
import catalog
import insights
import file_versions as fv

NAMES = {}
EXTRA = []
ROUTES = {}
MOBILE = set()


def register(name, label, hint, pattern, fields=None, required="", mobile=False):
    NAMES[name] = label
    ROUTES[name] = pattern
    if mobile:
        MOBILE.add(name)
    EXTRA.append(
        dict(
            name=name,
            description=label + "。" + hint,
            inputSchema=dict(
                type="object", properties=fields or {}, required=required.split(), additionalProperties=False
            ),
        )
    )


def word(n=64):
    return dict(type="string", minLength=1, maxLength=n)


def count(lo=1, hi=80):
    return dict(type="integer", minimum=lo, maximum=hi)


def choice(*values):
    return dict(type="string", enum=list(values), maxLength=32)


limit = dict(limit=count())
number = dict(number=count())
level = choice("C", "B")
register(
    "search_people",
    "按人物查找",
    "按本地已有的人物名或人物组编号，不返回人脸。",
    "人物|合影|谁|和.+一起",
    dict(query=word(), **limit),
    "query",
    True,
)
register(
    "search_location",
    "按地点查找",
    "按本机地名索引筛选。",
    "地点|位置|旅行|旅游|去过|在哪|拍的|附近|风景|城市",
    dict(query=word(), **limit),
    "query",
    True,
)
register(
    "search_text",
    "查找图中文字",
    "在已有 OCR 索引查找，不回传文字原文。",
    "文字|字样|写着|票据|截图|OCR|文本",
    dict(query=word(), **limit),
    "query",
    True,
)
register(
    "search_events",
    "查找活动",
    "按现有拍摄时间聚合活动，默认最近一组。",
    "活动|聚会|出游|旅行|事件|游玩",
    dict(number=count(), **limit),
    mobile=True,
)
register(
    "search_timeline",
    "按时间查找",
    "查询闭区间，日期用 YYYY-MM-DD，结果按月统计。",
    "时间|年|月|日期|期间|最近|那天",
    dict(start=word(10), end=word(10), **limit),
    mobile=True,
)
register(
    "find_memories",
    "往年今日",
    "往年同月同日的照片。",
    "回忆|往年|那年|今天",
    dict(month=count(1, 12), day=count(1, 31), **limit),
    mobile=True,
)
register(
    "search_video",
    "查找视频",
    "按扩展名、时长和年份检索视频。",
    "视频|录像|影片|3gp|mp4|播放|快进|跳到",
    dict(
        format=word(10),
        year=count(1900, 2100),
        min_seconds=count(0, 86400),
        max_seconds=count(0, 86400),
        **limit,
    ),
)
register("assess_quality", "检查画质", "评估候选的像素与已有清晰度评分，缺分数时不推断。", "画质|清晰|模糊|质量|分辨率|像素", mobile=True)
register("find_duplicates", "查找重复", "仅用已索引的相同文件摘要，不删除。", "重复|完全一样|相同|去重", limit, mobile=True)
register(
    "select_best_shot", "优选照片", "按收藏、清晰度和分辨率排序，每个相似组或连拍组保留一张。", "连拍|挑|优选|最好|最佳|精选|留一张", limit, mobile=True
)
register("compare_photos", "并排对比", "比较候选中的两张照片，编号从 1 开始。", "对比|比较|并排", dict(left=count(), right=count()))
register("propose_tags", "建议标签", "给当前候选添加一个标签，等待确认。", "标签|标记|归类", dict(tag=word()), "tag")
register("propose_album_cover", "推荐封面", "优选或指定一张作为封面候选，不改原件。", "封面", number, mobile=True)
register(
    "propose_smart_album",
    "拟定智能相册",
    "按关键词、标签或年份拟定动态规则，须确认。",
    "智能相册|自动归类|动态相册",
    dict(title=word(), query=word(), tag=word(), year=count(1900, 2100)),
    "title",
)
register(
    "propose_date_fix", "建议校正日期", "指定日期 YYYY-MM-DD，或查找文件名与现有日期冲突的照片。", "日期|时间错|校正|修正", dict(day=word(10))
)
register(
    "find_low_quality",
    "查找低清照片",
    "按像素或清晰度阈值筛选。",
    "低清|增强|模糊|画质|分辨率|像素|修复",
    dict(max_pixels=count(1, 100000000), sharp_below=count(1, 1000), **limit),
    mobile=True,
)
register("recommend_enhancement", "建议增强档位", "按截图、尺寸和格式判断适用性。", "增强|修复|画质|档位", number, mobile=True)
for tool, label, pat in [
    ("preview_enhancement", "预览画质增强", "增强|预览|修复"),
    ("compare_enhancement", "对比增强前后", "增强|对比|比较|原图"),
]:
    register(tool, label, "进入本机增强对比页，等待用户启动。", pat, dict(strength=level, **number))
register("enhancement_status", "查看增强进度", "读取助手批量增强的完成数、当前进度和预计剩余时间。", "进度|还要多久|剩余|处理到|增强")
register(
    "propose_batch_enhancement",
    "拟定批量增强",
    "最多 12 张，逐张制作对比预览，不覆盖原件。",
    "增强|批量|修复",
    dict(strength=level, limit=count(1, 12)),
)
register(
    "navigate",
    "打开页面",
    "在电脑上打开允许的页面。",
    "跳转|打开|进入|回到|切到|页面",
    dict(page=choice("全部照片", "我的相册", "个人收藏", "视频", "人物", "画面搜索", "AI 助手")),
    "page",
)
register("open_album", "打开相册", "使用 list_albums 的名称，受当前范围限制。", "打开|相册|看看", dict(album=word()), "album")
register(
    "change_layout",
    "切换照片布局",
    "切换当前结果或图库的布局。",
    "瀑布|布局|网格|拼贴|等高",
    dict(layout=choice("瀑布流", "大小拼贴", "等高变宽", "规则网格")),
    "layout",
)
register(
    "set_sort",
    "调整排序",
    "按日期或文件名排序。",
    "排序|顺序|排列|新到旧|旧到新|时间",
    dict(order=choice("从新到旧", "从旧到新", "按文件名")),
    "order",
)
register(
    "zoom_photo", "缩放照片", "打开候选并调整显示比例。", "放大|缩小|缩放|倍", dict(percent=count(25, 800), **number), "percent"
)
register(
    "rotate_view", "旋转视图", "顺时针旋转 1 至 3 个直角，不修改原件。", "旋转|转向|转正", dict(quarter_turns=count(1, 3), **number)
)
register("start_slideshow", "开始幻灯片", "按候选顺序播放。", "幻灯|轮播|自动播放")
register("play_video", "播放视频", "先检索视频，再按编号在电脑播放。", "视频|播放|录像|影片", number)
register(
    "seek_video",
    "定位视频",
    "打开候选视频并跳转到指定秒。",
    "视频|秒|分钟|快进|跳到",
    dict(seconds=count(0, 86400), **number),
    "seconds",
)
for key, label, pat in [
    ("device_status", "手机连接状态", "手机|设备|连接"),
    ("backup_status", "上次电脑备份", "备份|同步"),
    ("pending_backup", "待备份数量", "备份|同步"),
    ("album_storage", "统计图库大小", "空间|大小|占用|容量"),
    ("duplicate_storage", "重复文件占用", "重复|占用|空间|容量"),
    ("check_media", "检查原图与预览", "缺失|丢失|损坏|原图|预览|缩略图"),
    ("recent_actions", "最近操作记录", "最近|操作|历史|撤销|记录"),
]:
    register(key, label, "只读统计，不显示路径、密钥或设备地址。", pat)
register(
    "propose_export", "拟定本机导出", "只在电脑创建 ZIP，不共享或上传。", "导出|打包|去定位|压缩", dict(mode=choice("去定位", "微信", "原图"))
)


PERSON_PATTERN = r"人物|人脸|合照|合影|同框|错分|误分|分错|归错|归类|归属|错认|认错|不属于|移出|改归|改到|纠正|复核|调到|和.+一起"
PERSON_EDITS = {"propose_person_remove", "propose_person_move", "propose_person_add"}
register("list_people", "列出人物分组", "返回当前范围内的人物编号及张数，姓名仅在本机显示。", PERSON_PATTERN,
         dict(start=count(1, 100000), limit=count(1, 40)), mobile=True)
register("review_person", "复核人物归类", "按姓名或人物编号找出与本组差异较大的候选，供人工核对，不断言错分。",
         PERSON_PATTERN, dict(person=word(), **limit), "person", True)
register("people_together", "查找两人合影", "仅选择同时属于两个不同人物组的照片。", PERSON_PATTERN,
         dict(first=word(), second=word(), **limit), "first second", True)
for tool, label, hint, fields in [
    ("propose_person_remove", "提议移出人物", "从原人物组移出，不删照片。", ["source"]),
    ("propose_person_move", "提议改归人物", "从原人物组改归另一人。", ["source", "target"]),
    ("propose_person_add", "提议补充人物", "将漏分照片补入人物组，保留其他归属。", ["target"]),
]:
    register(tool, label, hint+"先查找候选。numbers 必填，如 2,4 表示当前第2和4张。仅生成待用户确认的草稿。",
             PERSON_PATTERN, dict(numbers=word(255), **{k:word() for k in fields}), " ".join(["numbers"]+fields))

def route(tools, text):
    names = {k for k, v in ROUTES.items() if re.search(v, text, re.I) or re.search(r"\b" + re.escape(k) + r"\b", text)}
    if names.intersection(PERSON_EDITS) or "search_people" in names:
        names.update(PERSON_EDITS | {"list_people", "review_person", "search_people", "people_together"})
    if names & {"seek_video", "play_video"}:
        names.add("search_video")
    return [t for t in tools if t["name"] not in ROUTES or t["name"] in names]


def videos(server):
    import assistant_desk as core

    app = server.app
    with app.LOCK:
        ids = server.chat["ids"]
        excluded = set(server.chat["omitted"]) | set(server.chat["filters"].get("excluded", []))
        if ids is None:
            ids = app.INDEX
        docs = set(app.document_ids())
        return {
            k: app.INDEX[k]
            for k in ids
            if k in app.INDEX
            and app.INDEX[k].get("video")
            and core.permitted(dict(app.INDEX[k], video=False), docs)
            and core.shareable(app.INDEX[k])
            and k not in excluded
        }


def pixels(x):
    return (x.get("width") or 0) * (x.get("height") or 0)


def supported(x):
    return Path(x["name"]).suffix.lower() in (".jpg", ".jpeg", ".png", ".webp") and 0 < pixels(x) <= 16036032


# A filename may include a time suffix, a long numeric ID, or two
# conflicting dates. Only one unambiguous calendar date is actionable.
_FILE_DAY = re.compile(
    r"(?<!\d)((?:19|20)\d{2})[-_]?(\d{2})[-_]?(\d{2})"
    r"(?:(?:[01]\d|2[0-3])[0-5]\d[0-5]\d(?:\d{3})?)?(?!\d)"
)


def stamp(day):
    parsed = date.fromisoformat(day)
    if day != parsed.isoformat():
        raise ValueError("日期格式不正确")
    return parsed


def group_exact(items):
    groups = {}
    for key, x in items.items():
        if x.get("sha256"):
            groups.setdefault(x["sha256"], []).append(key)
    return [g for g in groups.values() if len(g) > 1]


def backup(app, items, name, private):
    folder = app.DATA / "U盘备份"
    status = folder / "状态.json"
    manifest = folder / "原件清单.json"
    if name == "backup_status":
        if not status.exists():
            return dict(状态="尚无备份记录")
        row = json.loads(status.read_text("utf8"))
        when = datetime.fromtimestamp(status.stat().st_mtime)
        return dict(
            状态={"complete": "已完成", "verify": "校验中"}.get(row.get("phase"), "未完成"),
            记录更新时间=when.strftime("%Y-%m-%d %H:%M" if private else "%Y-%m"),
            文件数=row.get("files", 0),
        )
    log = folder / "传输记录.jsonl"
    if not manifest.exists() or not log.exists():
        return dict(状态="尚无完整备份记录，无法核对")
    old = {p: (s, t) for p, s, t in json.loads(manifest.read_text("utf8"))}
    done = dict(json.loads(line) for line in log.read_text("utf8").splitlines() if line.strip())
    path = folder / "待备份.json"
    pending = set(json.loads(path.read_text("utf8"))) if path.exists() else set()
    n = 0
    for r in items.values():
        p = r["path"]
        try:
            s = app.safe_path(p).stat()
            if p not in done or p in pending or old.get(p) != (s.st_size, s.st_mtime_ns):
                n += 1
        except (OSError, ValueError):
            n += 1
    return dict(待备份或待核对=n, 核对范围=len(items))


def people_in_scope(app, items):
    data = app.people.visible_groups(app.INDEX.copy())
    groups = [dict(g, ids=[k for k in g["ids"] if k in items]) for g in data["groups"]]
    return data.get("revision"), [g for g in groups if g["ids"]]


def person_review(app, group, revision, stop):
    """Rank outliers against other scoped members, without returning embeddings."""
    import numpy as np
    import sqlite3
    from contextlib import closing
    import assistant_desk
    people = app.people
    with people.lock:
        if not people.cache or people.cache["revision"] != revision:
            raise ValueError("人物分组已变化")
        members = next(g["members"] for g in people.cache["groups"] if g["id"] == group["id"])
        allowed = set(group["ids"])
        faces = {face for k, face, _, _ in members if k in allowed and not face.startswith("manual:")}
    vectors = {}
    with closing(sqlite3.connect(people.DB.as_uri()+"?mode=ro", uri=True)) as db:
        for k in group["ids"]:
            assistant_desk.check(stop)
            row = db.execute("SELECT faces FROM files WHERE id=?", (k,)).fetchone()
            for face in json.loads(row[0]) if row and row[0] else []:
                v = np.array(face["vec"], dtype="f")
                if k+":"+hashlib.sha256(v.tobytes()).hexdigest()[:24] in faces:
                    vectors.setdefault(k, []).append(v/np.linalg.norm(v))
    # A single image, even with several faces, has one vote. Unknowns stay reviewable.
    if len(vectors) < 3:
        return [(k, "样本不足，需人工核对") for k in group["ids"]]
    centres = {k:np.mean(v, axis=0) for k,v in vectors.items()}
    total = sum(centres.values())
    scores = {}
    for k, v in centres.items():
        other = total-v
        scores[k] = min(float(x @ other / max(float(np.linalg.norm(other)), 1e-8)) for x in vectors[k])
    mid = float(np.median(list(scores.values())))
    return [(k, "与组内其他照片差异较大" if scores[k] < mid-.12 else "按组内相似度排序")
            for k in sorted(scores, key=scores.get)] + [
                (k, "缺少可比较的特征") for k in group["ids"] if k not in scores]


def person_tools(server, name, a, items, select):
    chat = server.chat
    revision, groups = people_in_scope(server.app, items)

    def resolve(q):
        q = q.strip().casefold()
        matches = [(i,g) for i,g in enumerate(groups,1)
                   if q and q in (f"人物{i}", g.get("name","").strip().casefold())]
        if len(matches) != 1:
            raise ValueError("请明确指定人物")
        i, g = matches[0]
        return g, g.get("name") or f"人物{i}"

    if name == "list_people":
        start = a.get("start",1)
        entries = [dict(编号=f"人物{i}", 张数=len(g["ids"]),
                         **({"名字":g["name"]} if server.private and g.get("name") else {}))
                   for i,g in enumerate(groups,1) if start<=i<start+a.get("limit",20)]
        return dict(人物=entries, 总组数=len(groups))
    if name == "people_together":
        one, _ = resolve(a["first"])
        two, _ = resolve(a["second"])
        if one is two:
            raise ValueError("请选择两位不同的人物")
        second = set(two["ids"])
        return select(k for k in one["ids"] if k in second)
    if name == "review_person":
        g, label = resolve(a["person"])
        order = person_review(server.app,g,revision,server.stop)
        reasons = dict(order)
        result = select(reasons, title=f"待核对 · {label}")
        for row in chat["rows"]:
            row["reason"] = reasons[row["id"]]
        return dict(result, 提示="仅供人工核对，差异不代表归错")
    if server.mobile or not revision or not re.fullmatch(r"\s*[1-9]\d?(?:\s*[,，、]\s*[1-9]\d?)*\s*", a["numbers"]):
        raise ValueError("请明确提供候选编号")
    nums = list(dict.fromkeys(map(int,re.findall(r"\d+",a["numbers"]))))
    rows = chat["rows"]
    if not rows or max(nums)>len(rows):
        raise ValueError("候选编号越界")
    chosen = [rows[i-1] for i in nums]
    ids = [r["id"] for r in chosen]
    if any(r["id"] not in items or r["version"]!=items[r["id"]]["version"] for r in chosen):
        raise ValueError("候选已变化")
    args = dict(revision=revision)
    if "source" in a:
        src, label = resolve(a["source"])
        if not set(ids)<=set(src["ids"]):
            raise ValueError("原人物归属不匹配")
        args.update(source=src["id"],target=None)
        summary=f"从「{label}」移出"
    if "target" in a:
        dst, label = resolve(a["target"])
        if set(ids).intersection(dst["ids"]):
            raise ValueError("目标人物已包含所选照片")
        if "source" in a:
            args.update(target=dst["id"])
            summary+=f"，改归「{label}」"
        else:
            args.update(addTo=[dst["id"]])
            summary=f"补入「{label}」，保留已有归属"
    summary+=f" · 第 {', '.join(map(str,nums))} 张。只修改人物归属，保留原图"
    chat.update(proposal="plan",plan=dict(tool=name, summary=summary, args=args, ids=ids))
    return dict(操作=NAMES[name], 数量=len(ids), 状态="草稿，待电脑用户核对")


def invoke(server, name, a, items, rows):
    import assistant_desk as core
    import assistant_selection

    app, chat = server.app, server.chat
    label = NAMES[name]
    stars = set(app.favorite_ids())
    limit = a.get("limit", 80)
    keys = [r["id"] for r in rows]
    pool = {k: items[k] for k in keys} if chat["rows"] or chat["filters"] else items
    if not keys and name.startswith("search_"):
        pool = items

    def select(ids, source=None, title=None, reason=None):
        source = items if source is None else source
        ids = list(dict.fromkeys(ids))[:limit]
        results = []
        for k in ids:
            r = source[k]
            results.append(
                dict(
                    id=k,
                    version=r["version"],
                    topics=[],
                    reason=reason or label,
                    year=int(r["date"][:4]),
                    video=bool(r.get("video")),
                )
            )
        chat.update(
            rows=results,
            title=title or label,
            filters=assistant_selection.Selection([]).filters()
            | dict(excluded=chat["filters"].get("excluded", [])),
            proposal="",
            plan=None,
        )
        chat["subset"] = ids
        server.focus = None
        server.ui = []
        return dict(候选数量=len(ids))

    def one(i=None):
        i = i or a.get("number", 1)
        if not 1 <= i <= len(keys):
            raise ValueError("编号无效")
        return keys[i - 1]

    def view(**params):
        server.ui.append(dict(tool=name, **params))
        return dict(操作=label, 状态="等待相册显示")

    def plan(summary, **args):
        if not keys:
            raise ValueError("请先选片")
        chat["plan"] = dict(tool=name, summary=summary, args=args, ids=keys)
        chat["proposal"] = "plan"
        return dict(操作=label, 数量=len(keys), 状态="等待用户核对，尚未执行")

    if name in PERSON_EDITS or name in {"list_people", "review_person", "people_together"}:
        return person_tools(server, name, a, items, select)
    if name in ("search_people", "search_location", "search_text"):
        q = a["query"].strip().casefold()
        if not q:
            raise ValueError("请输入检索词")
        if name == "search_people":
            _, groups = people_in_scope(app, items)
            hit = {
                k
                for i, g in enumerate(groups, 1)
                if q in [g.get("name", "").casefold(), f"人物{i}"]
                for k in g["ids"]
            }
            return select(k for k in pool if k in hit)
        if name == "search_text":
            stats = core.quality_stats(app, pool)
            return select(k for k in pool if q in stats.get(k, {}).get("ocr", "").casefold())
        return select(k for k, r in pool.items() if q in r.get("place", "").casefold())
    if name == "search_events":
        events = insights.events(app.DATA, pool, core.quality_stats(app, pool), stars)
        idx = a.get("number", 1) - 1
        return dict(select(events[idx]["ids"] if idx < len(events) else []), 活动数=len(events))
    if name == "search_timeline":
        lo = stamp(a.get("start", "0001-01-01"))
        hi = stamp(a.get("end", "9999-12-31"))
        if lo > hi:
            raise ValueError("时间范围无效")
        found = sorted(
            (k for k in pool if lo <= stamp(pool[k]["date"][:10]) <= hi), key=lambda k: pool[k]["date"]
        )
        return dict(select(found), 按月=dict(Counter(pool[k]["date"][:7] for k in found[:limit])))
    if name == "find_memories":
        today = date.today()
        suffix = date(2000, a.get("month", today.month), a.get("day", today.day)).isoformat()[4:]
        return select(
            k
            for k, r in pool.items()
            if r["date"][4:10] == suffix and int(r["date"][:4]) < today.year and not r.get("noMemory")
        )
    if name == "search_video":
        movies = videos(server)
        ext = a.get("format", "").lower().lstrip(".")
        return select(
            (
                k
                for k, r in movies.items()
                if (not ext or r["name"].lower().endswith("." + ext))
                and (not a.get("year") or r["date"].startswith(str(a["year"])))
                and a.get("min_seconds", 0) <= (r.get("seconds") or 0) <= a.get("max_seconds", 86400)
            ),
            movies,
        )
    if name in ("play_video", "seek_video"):
        movies = videos(server)
        clips = [r for r in chat["rows"] if r["id"] in movies and movies[r["id"]]["version"] == r["version"]]
        if len(clips) != len(chat["rows"]):
            raise ValueError("视频候选已变化，请重新查找")
        clip = clips[a.get("number", 1) - 1]
        return view(id=clip["id"], seconds=a.get("seconds", 0))
    if name == "find_duplicates" or name == "duplicate_storage":
        groups = group_exact(items)
        if name == "duplicate_storage":
            return dict(重复组数=len(groups), 额外字节=sum(items[k]["size"] for group in groups for k in group[1:]))
        return dict(select(k for group in groups for k in group), 重复组数=len(groups))
    if name in ("assess_quality", "select_best_shot", "find_low_quality", "propose_album_cover"):
        stats = core.quality_stats(app, pool)
        if name == "assess_quality":
            return dict(
                质量=[
                    dict(编号=i, 像素=pixels(pool[k]), 清晰度=stats.get(k, {}).get("sharp", "未分析"))
                    for i, k in enumerate(pool, 1)
                    if i <= 20
                ],
                范围数量=len(pool),
            )
        if name == "find_low_quality":
            return select(
                k
                for k, r in pool.items()
                if 0 < pixels(r) <= a.get("max_pixels", 1500000)
                or stats.get(k, {}).get("sharp", 100000) < a.get("sharp_below", 45)
            )
        def pick_rank(k):
            # A tiny, downsampled copy often has more Laplacian contrast.
            # Weight only below the 640x640 feature resolution. Keep the
            # original grouping order and favorite priority untouched.
            t = stats.get(k)
            if not t:
                return (k in stars, 0, 0, 0, pool[k]["size"])
            area = t.get("area", 0)
            weight = area if 0 < area < 409600 else 409600
            return (k in stars, t.get("sharp", 0) * weight, t.get("exif", 0), area, pool[k]["size"])

        if not pool:
            if name == "select_best_shot":
                return select([])
            raise ValueError("当前没有可选照片")
        if name == "propose_album_cover":
            chosen = one() if a.get("number") else max(pool, key=pick_rank)
            result = {} if keys else select([chosen])
            server.focus = chosen
            return dict(result, 建议封面=keys.index(chosen) + 1 if keys else 1, 状态="已推荐，未修改相册")
        if limit == 1:
            return select([max(pool, key=pick_rank)])
        ordered = sorted(pool, key=pick_rank, reverse=True)
        groups = {k: i for i, g in enumerate(insights.clusters(pool, stats, stars)) for k in g["ids"]}
        selected = []
        seen = set()
        recent = {}
        for k in ordered:
            row = pool[k]
            group = groups.get(k, k)
            if group in seen:
                continue
            t = datetime.fromisoformat(row["date"])
            if row.get("dateSource") == "拍摄时间" and any(
                abs((t - prev).total_seconds()) <= 5 for prev in recent.get(row["album"], [])
            ):
                continue
            seen.add(group)
            recent.setdefault(row["album"], []).append(t)
            selected.append(k)
            if len(selected) >= limit:
                break
        return select(selected)
    if name == "compare_photos":
        left, right = one(a.get("left", 1)), one(a.get("right", 2))
        if left == right:
            raise ValueError("请选择两张不同的照片")
        return view(left=left, right=right)
    if name == "propose_tags":
        return plan("给所选照片添加标签「" + a["tag"] + "」", tag=a["tag"])
    if name == "propose_smart_album":
        if not server.whole or not any(a.get(k) for k in ("year", "query", "tag")):
            raise ValueError("仅支持在全库会话中拟定明确规则")
        year = a.get("year")
        rule = dict(
            query=a.get("query", ""),
            tag=a.get("tag", ""),
            start=f"{year}-01-01" if year else "",
            end=f"{year}-12-31" if year else "",
        )
        chat["plan"] = dict(
            tool=name,
            args=dict(title=books.title(a["title"]), filter=rule),
            ids=[],
            summary="新建全库动态相册「"
            + a["title"]
            + "」 · 关键词 "
            + (rule["query"] or "不限")
            + " · 标签 "
            + (rule["tag"] or "不限")
            + " · 年份 "
            + str(year or "不限"),
        )
        chat["proposal"] = "plan"
        return dict(状态="等待用户核对动态规则")
    if name == "propose_date_fix":
        if "day" in a:
            day = stamp(a["day"]).isoformat()
        else:
            mismatch = {}
            for k, r in pool.items():
                days = _FILE_DAY.findall(r["name"])
                if len(days) != 1:
                    continue
                d = "-".join(days[0])
                if r["date"][:10] == d:
                    continue
                try:
                    date.fromisoformat(d)
                except ValueError:
                    continue
                mismatch[k] = d
            if not mismatch:
                return select([])
            day = next(iter(mismatch.values()))
            keys = [k for k, v in mismatch.items() if v == day][:80]
            select(keys)
        return plan("把所选照片的相册日期改为 " + day + "，不改原文件", day=day)
    if name == "recommend_enhancement":
        r = items[one()] if keys else next(iter(pool.values()))
        return dict(
            适用=supported(r),
            档位=("C 细节加强" if core.screenshot(r) or pixels(r) < 1500000 else "B 自然增强")
            if supported(r)
            else "不适用",
        )
    if name in ("preview_enhancement", "compare_enhancement"):
        k = one()
        if not supported(items[k]):
            raise ValueError("不支持增强")
        return view(id=k, strength=a.get("strength", "C"))
    if name == "propose_batch_enhancement":
        keys = [k for k in keys if supported(items[k])][: a.get("limit", 3)]
        strength = a.get("strength", "C")
        return plan("按 " + strength + " 档逐张生成局部增强对比预览，最多 12 张，不自动保存", strength=strength)
    if name == "enhancement_status":
        return getattr(app, "assistant_progress", dict(状态="没有助手批量预览"))
    if name == "navigate":
        if not server.whole and a["page"] != "AI 助手":
            raise ValueError("当前是限定范围")
        return view(**a)
    if name == "open_album":
        titles = [
            (title, set(ids) & set(items))
            for title, ids in books.snapshot(app).items()
            if set(ids) & set(items)
        ]
        matches = [
            ks for i, (t, ks) in enumerate(titles, 1) if a["album"] == (t if server.private else f"相册{i}")
        ]
        if not matches:
            raise ValueError("未找到相册")
        select(k for k in items if k in matches[0])
        return view()
    if name in ("change_layout", "set_sort"):
        if not keys and (not server.whole or chat["filters"] or chat["rows"]):
            raise ValueError("请先查找候选")
        return view(whole=not keys, **a)
    if name in ("zoom_photo", "rotate_view"):
        return view(id=one(), **a)
    if name == "start_slideshow":
        if not keys:
            raise ValueError("没有播放候选")
        return view()
    if name == "device_status":
        hub = getattr(sys.modules.get("phone_control"), "hub", None)
        st = getattr(hub, "state", None)
        import time

        return dict(已开启连接=bool(st), 近期手机活动=bool(st and st.last_seen and time.monotonic() - st.last_seen < 65))
    if name in ("backup_status", "pending_backup", "album_storage", "check_media"):
        all_items = items | videos(server)
        if name == "album_storage":
            return dict(
                照片数=len(items),
                视频数=len(all_items) - len(items),
                原件字节=sum(x["size"] for x in all_items.values()),
            )
        if name == "check_media":
            missing = thumbs = 0
            for k, r in all_items.items():
                core.check(server.stop)
                try:
                    missing += not app.safe_path(r["path"]).is_file()
                except (OSError, ValueError):
                    missing += 1
                thumbs += not (app.DATA / "缩略图" / fv.thumb_name(k, r["version"])).is_file()
            return dict(缺失原件=missing, 尚无缓存缩略图=thumbs, 检查数=len(all_items))
        return backup(app, all_items, name, server.private)
    if name == "recent_actions":
        import organizer_history

        records = organizer_history.history(app, {})["records"]
        return dict(
            近期操作数=len(records), 操作=[r["title"] for r in records[:8]] if server.private else "详情仅在本机显示"
        )
    if name == "propose_export":
        mode = a.get("mode", "去定位")
        return plan("本机导出 ZIP · " + mode + ("，原图可能携带定位" if mode == "原图" else "") + "，不对外共享", mode=mode)
    raise ValueError("未支持的工具")


def start_batch(desk, chat, ids, versions, level):
    import threading, time, io
    import scenery_preview
    from PIL import Image

    app = desk.app
    if getattr(app, "assistant_progress", {}).get("running"):
        raise ValueError("已有批量任务在运行")
    cancelled = threading.Event()
    desk.batch_stop = cancelled
    desk.batch_sid = chat["sid"]
    desk.batch_images = []
    started = time.monotonic()

    def report(state, n, partial=0, active=True):
        fraction = (n + partial) / len(ids)
        eta = round((time.monotonic() - started) * (1 - fraction) / fraction) if fraction > 0 else None
        app.assistant_progress = dict(
            running=active,
            状态=state,
            完成=n,
            总数=len(ids),
            百分比=round(100 * fraction),
            预计剩余秒=eta if active else None,
        )

    def run():
        import assistant_desk as core

        done = 0
        try:
            for k in ids:
                if cancelled.is_set():
                    break
                with app.LOCK:
                    r, _ = app.checked_item(k, versions[k])
                    if not core.permitted(r, set(app.document_ids())):
                        raise ValueError()

                def progress(e):
                    if e.get("total"):
                        report("生成预览", done, e.get("done", 0) / e["total"])

                packet = scenery_preview.compare(
                    app,
                    dict(id=k, version=versions[k], strength="strong" if level == "C" else "balanced"),
                    cancelled,
                    progress,
                )
                if cancelled.is_set():
                    break
                raw, png = packet.split(b"\n", 1)
                meta = json.loads(raw)
                with Image.open(io.BytesIO(png)) as im:
                    im.thumbnail((1100, 550))
                    out = io.BytesIO()
                    im.save(out, "PNG")
                desk.batch_images.append((k, versions[k], meta["method"], out.getvalue()))
                done += 1
                report("生成预览", done)
            report("已停止" if cancelled.is_set() else "预览完成", done, active=False)
        except Exception:
            report("已停止" if cancelled.is_set() else "处理失败，请核对原图与模型", done, active=False)

    report("准备中", 0)
    threading.Thread(target=run, daemon=True).start()


def batch_state(desk, chat, b):
    if getattr(desk, "batch_sid", None) != chat["sid"]:
        return desk.view()
    if b["action"] == "stop_batch":
        desk.batch_stop.set()
    data = dict(progress=dict(desk.app.assistant_progress))
    if b.get("image") is not None:
        i = b["image"]
        if type(i) != int or not 0 <= i < len(desk.batch_images):
            raise ValueError("预览尚未完成")
        k, v, method, raw = desk.batch_images[i]
        import assistant_desk as core

        with desk.app.LOCK:
            r, _ = desk.app.checked_item(k, v)
            if not core.permitted(r, set(desk.app.document_ids())):
                raise ValueError("权限已变化")
        data.update(preview=raw.hex(), method=method)
    return desk.view(**data)


def confirm(desk, chats, b):
    import studio

    c = chats[0]
    app = desk.app
    p = c.get("plan")
    if not p or c.get("proposal") != "plan" or b.get("agree") is not True or p != b.get("plan") or c["saved"]:
        raise ValueError("请重新核对操作、范围与内容")
    name = p["tool"]
    a = p["args"]
    ids = p["ids"]
    if not desk.can_write() or desk.mobile:
        raise ValueError("需要电脑用户确认")
    note = "已完成 · " + NAMES[name]
    with app.LOCK:
        if not app.READY or app.SCANNING:
            raise ValueError("请等待扫描")
        if name == "propose_smart_album":
            if c["ids"] is not None:
                raise ValueError("请切换至全库会话")
            with catalog.connect(app.DATA) as db:
                if a["title"] in catalog.setting(db, "smart", {}):
                    raise ValueError("已有同名智能相册")
            studio.write_settings(app, dict(action="smart", **a))
        else:
            versions = {r.key: r.version for r in desk.candidates(c) if r.key not in c["omitted"]}
            if not ids or not set(ids) <= versions.keys():
                raise ValueError("候选已变化，请重新核对")
            body = dict(ids=ids, versions={k: versions[k] for k in ids})
            if name in PERSON_EDITS:
                if not app.ENGINE:
                    raise ValueError("人物功能尚未就绪")
                with app.people.lock:
                    groups = app.people.visible_groups(app.INDEX.copy())
                    visible = {g["id"] for g in groups["groups"]}
                    needed = {v for v in [a.get("source"), a.get("target"), *a.get("addTo", [])] if v}
                    if (a["revision"] != groups.get("revision") or not needed <= visible
                            or any(app.INDEX[k].get("noMemory") for k in ids)):
                        raise ValueError("人物分组已变化，请重新核对")
                    app.person_change("/api/person-correct", dict(body, **a))
                    note = "已更新人物归属。可在人物修正中撤销最近一次修正。"
            elif name in ("propose_tags", "propose_date_fix"):
                field, value = ("tags", [a["tag"]]) if name == "propose_tags" else ("date", a["day"])
                studio.edit(app, dict(body, field=field, value=value))
            elif name == "propose_export":
                studio.handle(app, dict(body, action="export", mode=a["mode"], share=False))
                note = "导出任务已提交，请在相册管理中查看结果"
            elif name == "propose_batch_enhancement":
                start_batch(desk, c, ids, versions, a["strength"])
                note = "正在逐张生成对比预览"
            else:
                raise ValueError("不支持的操作")
    c["plan"] = None
    c["proposal"] = ""
    c["turns"] = (c["turns"] + [dict(text="确认操作", reply=note)])[-40:]
    return desk.commit(
        chats,
        created=True,
        note=note,
        progress=getattr(app, "assistant_progress", None) if name == "propose_batch_enhancement" else None,
    )


def describe(chat, name, result):
    if name == "list_people":
        entries = [f"{g['编号']}  {g.get('名字','未命名')}  ·  {g['张数']} 张" for g in result["人物"]]
        return f"当前范围有 {result['总组数']} 组人物。" + "\n\n" + "\n\n".join(entries)
    if name == "review_person":
        return f"已按组内差异排列 {result['候选数量']} 张照片，排在前面的可以先检查。差异较大不代表归错。"
    if name.startswith("propose_") and chat.get("proposal") == "plan" and chat.get("plan"):
        return chat["plan"]["summary"] + "。请点「核对操作」查看详情，确认后生效。"
    if "候选数量" in result:
        n = result["候选数量"]
        unit = "段视频" if name == "search_video" else "张照片"
        if not n:
            return f"没有找到匹配的{unit[1:]}。可以换个条件，或新建对话重新找。"
        return f"找到了 {n} {unit}。"
    if name == "assess_quality":
        lines = [f"共 {result['范围数量']} 张，按候选顺序显示前 20 张的画质信息。"]
        for row in result["质量"]:
            lines.append(f"第 {row['编号']} 张    {row['像素']:,} 像素    清晰度 {row['清晰度']}")
        return "\n".join(lines)
    if name == "album_storage":
        return f"当前范围有 {result['照片数']} 张照片、{result['视频数']} 段视频，共 {result['原件字节']/1048576:,.1f} MB。"
    if name == "device_status":
        return (
            "最近一分钟有手机活动。" if result["近期手机活动"] else ("已开启连接，最近一分钟没有手机活动。" if result["已开启连接"] else "未开启手机连接。")
        )
    if name == "recommend_enhancement":
        return "建议使用 " + result["档位"] + "。" if result["适用"] else "这张照片的格式或尺寸暂不支持增强。"

    def text(v):
        if isinstance(v, list):
            return "、".join(map(str, v)) or "无"
        return str(v)

    return "，".join(f"{k} {text(v)}" for k, v in result.items() if v is not None and k != "running")[:1300]


_SHORTCUTS = {
    "往年今日": "find_memories",
    "最近活动": "search_events",
    "找视频": "search_video",
    "检查画质": "assess_quality",
    "查找重复": "find_duplicates",
    "优选照片": "select_best_shot",
    "并排对比": "compare_photos",
    "推荐封面": "propose_album_cover",
    "检查日期": "propose_date_fix",
    "找低清照片": "find_low_quality",
    "增强建议": "recommend_enhancement",
    "预览增强": "preview_enhancement",
    "对比增强": "compare_enhancement",
    "增强进度": "enhancement_status",
    "播放幻灯片": "start_slideshow",
    "手机连接状态": "device_status",
    "上次备份": "backup_status",
    "待备份数量": "pending_backup",
    "图库占用": "album_storage",
    "重复占用": "duplicate_storage",
    "检查原图": "check_media",
    "最近操作": "recent_actions",
}


def display_intent(text):
    """Share the exact display grammar between standalone and compound requests."""
    m = re.fullmatch(
        r"(?:并|再|然后)?(?:请)?(?:切换(?:为|到)?|用|改成)?\s*"
        r"(规则网格|瀑布流|大小拼贴|等高变宽|按文件名|从新到旧|从旧到新)(?:排序)?",
        text,
    )
    if not m:
        return None
    if m[1] in ("从新到旧", "从旧到新", "按文件名"):
        return "set_sort", dict(order=m[1])
    return "change_layout", dict(layout=m[1])


def local_intent(text):
    """Conservative offline shortcuts. Richer requests use the configured model."""
    t = text.strip("。？！!？ ")
    shortcut = _SHORTCUTS.get(t)
    if shortcut:
        return shortcut, {}
    if t in ("人物列表","列出人物","有哪些人物","查看人物"):
        return "list_people", {}
    m = t.startswith("复核人物") and re.fullmatch(r"复核人物\s*(.+)", t)
    if m:
        return "review_person", dict(person=m[1])
    m = t.startswith("合影") and re.fullmatch(r"合影\s+(\S+)\s+(\S+)", t)
    if m:
        return "people_together", dict(first=m[1], second=m[2])
    m = t.startswith(("移出人物","补入人物","改归人物")) and re.fullmatch(r"(移出人物|补入人物|改归人物)\s+(\S+)\s+(?:(\S+)\s+)?第?([\d、,，]+)张?", t)
    if m:
        if m[1]=="改归人物" and m[3]:
            return "propose_person_move", dict(source=m[2],target=m[3],numbers=m[4])
        if not m[3] and m[1]=="移出人物":
            return "propose_person_remove", dict(source=m[2],numbers=m[4])
        if not m[3] and m[1]=="补入人物":
            return "propose_person_add", dict(target=m[2],numbers=m[4])
        raise ValueError("请指定人物和候选编号")
    for prefix, key, field in [
        ("人物 ", "search_people", "query"),
        ("地点 ", "search_location", "query"),
        ("文字 ", "search_text", "query"),
        ("标签 ", "propose_tags", "tag"),
        ("打开相册 ", "open_album", "album"),
        ("改日期 ", "propose_date_fix", "day"),
        ("打开页面 ", "navigate", "page"),
    ]:
        if t.startswith(prefix):
            return key, {field: t[len(prefix) :].strip()}
    if t.startswith("智能相册 ") and len(t.split()) == 3:
        _, title, q = t.split()
        return "propose_smart_album", dict(title=title, query=q)
    if re.fullmatch(r"时间 \d{4}-\d\d-\d\d \d{4}-\d\d-\d\d", t):
        return "search_timeline", dict(start=t.split()[1], end=t.split()[2])
    # Only treat a full layout/sort command as an action, never its mention.
    if display := display_intent(t):
        return display
    if re.search("不要|别|不想|禁止|无需|不用|请勿|取消|能否|可以吗|不需要|不许|不必", t):
        return None
    if "批量增强" in t:
        limit = re.search(r"(\d+)\s*张", t)
        return "propose_batch_enhancement", dict(
            strength="B" if "B" in t.upper() else "C", limit=int(limit[1]) if limit else 3
        )
    if t.startswith("导出"):
        return "propose_export", dict(mode="原图" if "原图" in t else "去定位")
    n = 1
    if "第" in t:
        m = re.search(r"第\s*(\d+|[一二三四五六七八九十])\s*张", t)
        if not m:
            return None
        n = int(m[1]) if m[1].isdecimal() else "零一二三四五六七八九十".index(m[1])
    if t.startswith("播放视频"):
        return "play_video", dict(number=n)
    m = re.search(r"跳到\s*(\d+)\s*秒", t)
    if m:
        return "seek_video", dict(number=n, seconds=int(m[1]))
    if t.startswith("放大") or t.startswith("缩小"):
        match = re.search(r"(\d+)%", t)
        return "zoom_photo", dict(number=n, percent=int(match[1]) if match else (200 if "放大" in t else 75))
    if t.startswith("旋转"):
        return "rotate_view", dict(number=n)
    return None
