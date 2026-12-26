"""Incremental, local album suggestions. No model startup or requests here."""
from collections import defaultdict
from contextlib import closing
from datetime import datetime
import hashlib
import json
import sqlite3

import books
import insights
from assistant_connections import _protect, save_private
from assistant_selection import TOPICS


def digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True).encode()).hexdigest()


def labels(row):
    notes = row.get("notes", {})
    text = " ".join([row.get("name", ""), row.get("album", ""), row.get("place", ""),
                     *notes.get("tags", []), *notes.get("albums", [])])
    for alias, tag in (("海滩", "海边"), ("夕阳", "日落"), ("落日", "日落"), ("鲜花", "花卉")):
        text = text.replace(alias, tag)
    return sorted(t for t in TOPICS if t in text)


def anchors(engine):
    """Called only during explicit model preparation. No user data in these vectors."""
    import numpy as np
    result = {}
    for topic in sorted(TOPICS):
        with engine.lock:
            tokens = engine.tokenizer.encode(topic).ids
        vector = engine.infer(np.zeros((1, 3, 224, 224), dtype="f"), tokens, "text_embeds")[0]
        norm = np.linalg.norm(vector)
        if not np.isfinite(norm) or norm <= 0:
            raise ValueError("画面主题向量无效")
        result[topic] = (vector / norm).tolist()
    return result


def visual_index(app):
    engine = getattr(app, "ENGINE", None)
    if not engine or not engine.status.get("done"):
        return None
    import visual_search as vs
    path = app.DATA / "助手" / "topics.json"
    if vs.DATA != app.DATA or not path.is_file() or not vs.DB.is_file():
        return None
    try:
        vectors = json.loads(path.read_text("utf8"))
        if set(vectors) == TOPICS:
            return vs.DB, digest(vectors), vectors
    except (OSError, ValueError, TypeError):
        pass


def classify(index, items):
    if not index or not items:
        return {}
    import numpy as np
    db, _, anchors = index
    names = list(anchors)
    matrix = np.asarray(list(anchors.values()), dtype="f")
    out = {}
    paths = {row["path"]: k for k, row in items.items()}
    keys = list(paths)
    with closing(sqlite3.connect(db.as_uri() + "?mode=ro", uri=True)) as conn:
        for start in range(0, len(keys), 256):
            part = keys[start:start + 256]
            fields = ",".join("?" for _ in part)
            query = ("SELECT p.path,p.size,p.mtime,p.vec,o.id FROM photos p "
                     "JOIN owners o ON p.path=o.path WHERE p.path IN (" + fields + ")")
            for p, size, stamp, raw, k in conn.execute(query, part):
                if paths.get(p) != k or (items[k]["size"], items[k]["mtime"]) != (size, stamp):
                    continue
                if not isinstance(raw, bytes) or len(raw) != matrix.shape[1] * 4:
                    continue
                vector = np.frombuffer(raw, dtype="f")
                norm = np.linalg.norm(vector)
                if not np.isfinite(norm) or norm <= 0:
                    continue
                scores = matrix @ (vector / norm)
                # Conservative local hints, not confidence probabilities.
                out[k] = [names[i] for i in scores.argsort()[::-1][:2] if scores[i] >= .39]
    for k, tags in out.items():
        if set(tags) == {"日出", "日落"}:
            out[k] = ["晨昏"]
    return out


def blocks(items):
    block = []
    last = None
    for k in sorted(items, key=lambda k: (items[k]["date"], k)):
        when = datetime.fromisoformat(items[k]["date"])
        if last and (when - last).total_seconds() > 14400:
            yield block
            block = []
        block.append(k)
        last = when
    if block:
        yield block


def sample_years(keys, items, stats, stars):
    by_year = defaultdict(list)
    for k in sorted(keys, key=lambda k: (k in stars, stats.get(k, {}).get("sharp", 0),
                                         items[k]["date"], k), reverse=True):
        by_year[items[k]["date"][:4]].append(k)
    picks = []
    for i in range(max(map(len, by_year.values()))):
        for year in sorted(by_year, reverse=True):
            if len(by_year[year]) <= i:
                continue
            k = by_year[year][i]
            if any((items[k].get("sha256") and items[k]["sha256"] == items[p].get("sha256"))
                   or insights.distances(stats.get(k, {}), stats.get(p, {})) <= 10 for p in picks):
                continue
            picks.append(k)
            if len(picks) == 12:
                return picks
    return picks


def discover(desk, items, stars, revision):
    from assistant_desk import quality_stats
    app = desk.app
    path = desk.path.with_name("suggestions-v1.bin")
    try:
        cache = json.loads(_protect(path.read_bytes(), True)) if path.is_file() else {}
    except (ValueError, RuntimeError, OSError):
        cache = {}
    old = cache.get("items", {})
    current = {}
    index = visual_index(app)
    visual_key = index[1] if index else ""
    pending = {}
    grouped = defaultdict(list)
    for k, row in items.items():
        sig = digest([row.get(t) for t in ("version", "name", "album", "place", "notes")])
        prev = old.get(k, {})
        tags = prev["tags"] if prev.get("sig") == sig else labels(row)
        same = prev.get("version") == row["version"] and prev.get("index") == visual_key
        current[k] = dict(sig=sig, tags=tags, version=row["version"], index=visual_key if same else "",
                          visual=prev.get("visual", []) if same else [])
        if index and not same:
            pending[k] = row
    try:
        for k, topics in classify(index, pending).items():
            current[k].update(visual=topics, index=visual_key)
    except (ImportError, sqlite3.Error, OSError, ValueError, IndexError):
        pass
    for k, entry in current.items():
        for tag in set(entry["tags"] + entry["visual"]):
            grouped[tag].append(k)
    chunks = {}
    for tag, keys in sorted(grouped.items()):
        if len(keys) >= 3 and len({items[k]["date"][:4] for k in keys}) > 1:
            chunks["topic:" + tag] = keys
    for block in reversed(list(blocks(items))):
        if len(block) >= 5:
            chunks["event:" + block[0]] = block
    signatures = {k: digest([v, items[k]["date"], items[k].get("sha256"), k in stars])
                  for k, v in current.items()}
    groups = {}
    dirty = {}
    for name, keys in chunks.items():
        sig = digest([name, sorted((k, signatures[k]) for k in keys)])
        groups[sig] = cache.get("groups", {}).get(sig)
        if groups[sig] is None:
            dirty[sig] = (name, keys)
    affected = {k: items[k] for _, keys in dirty.values() for k in keys}
    stats = quality_stats(app, affected) if affected else {}
    faces = insights.face_counts(app.DATA, affected) if any(name.startswith("event:") for name, _ in dirty.values()) else {}
    for sig, (name, keys) in dirty.items():
        if name.startswith("topic:"):
            topic = name.split(":", 1)[1]
            ids = sample_years(keys, items, stats, stars)
            years = sorted({items[k]["date"][:4] for k in ids})
            if len(years) < 2:
                ids = []
            title = f"{topic} · {years[0]}–{years[-1]}" if ids else ""
            source = "画面索引与本地标签" if any(topic in current[k]["visual"] for k in ids) else "本地名称与标签"
        else:
            events = insights.events(app.DATA, {k: items[k] for k in keys}, stats, stars, faces)
            event = events[0]
            ids = event["picks"]
            title = event["name"][:48]
            tags = [t for t in sorted(grouped) if sum(t in current[k]["tags"] + current[k]["visual"] for k in ids) >= 2]
            if tags:
                title += " · " + "、".join(tags[:2])
            source = "拍摄时间与本地主题"
        groups[sig] = dict(title=title, ids=ids, source=source)
    existing = [set(ids) for ids in books.snapshot(app).values()]
    out, seen = [], set()
    for group in groups.values():
        ids = group["ids"]
        if len(ids) < 3 or any(set(ids) <= members for members in existing):
            continue
        code = digest(sorted((k, items[k]["version"]) for k in ids))
        if code not in seen:
            seen.add(code)
            out.append(dict(group, code=code))
    if app.REVISION != revision or app.SCANNING:
        return []
    updated = dict(items=current, groups=groups)
    if updated != cache:
        try:
            save_private(path, updated)
        except (OSError, RuntimeError):
            pass
    return out
