"""Local photo filtering, temporary aliases and review-only album proposals."""
from dataclasses import dataclass
import json
import re
import secrets
from threading import Event

import books

TOPICS = frozenset("海边 日落 山景 城市 夜景 建筑 雪景 花卉 湖泊 海岛 草原 日出".split())


@dataclass(frozen=True)
class Candidate:
    key: str
    version: str
    year: int
    tags: frozenset
    group: str = ""
    quality: float = 0
    screenshot: bool = False
    # Set only by a local policy check, never by the model or a remote client.
    shareable: bool = False


@dataclass(frozen=True)
class Batch:
    rows: tuple
    limit: int
    revision: str
    aliases: tuple
    cancelled: Event

    def prompt(self):
        if self.cancelled.is_set() or not self.rows or len(self.rows) > 80 or not 1 <= self.limit <= 80:
            raise ValueError("请先缩小范围或调整数量")
        if (len(self.aliases) != len(self.rows) or len(set(self.aliases)) != len(self.rows)
                or any(not re.fullmatch(r"[0-9a-f]{8}-[0-9]{2}", a) for a in self.aliases)
                or any(type(r) is not Candidate or r.shareable is not True for r in self.rows)):
            raise ValueError("该批次不允许外发")
        data = [dict(编号=a, 主题=sorted(TOPICS.intersection(row.tags)))
                for a, row in zip(self.aliases, self.rows)]
        return (f"只从候选中挑选最多 {self.limit} 张，可少选或不选。"
                '只回复 JSON 对象，title 是相册标题，picks 是编号字符串数组。候选为 '
                + json.dumps(data, ensure_ascii=False))

    def parse(self, text):
        try:
            data = json.loads(text)
            if not isinstance(data, dict) or set(data) != {"title", "picks"}:
                raise ValueError
            name = books.title(data["title"])
            ids = data["picks"]
            if (not isinstance(ids, list) or len(ids) > self.limit or
                    not all(isinstance(i, str) for i in ids) or len(set(ids)) != len(ids)):
                raise ValueError
            by_alias = dict(zip(self.aliases, self.rows))
            chosen = tuple(by_alias[i] for i in ids)
        except (ValueError, RecursionError, TypeError, KeyError):
            raise ValueError("无效建议，已保留本机候选") from None
        return Proposal(name, chosen, self.revision)


@dataclass(frozen=True)
class Proposal:
    name: str
    rows: tuple
    revision: str


class Selection:
    """One local conversation over a fixed scope. No raw user text leaves this class."""
    def __init__(self, rows):
        self._scope = tuple(rows)
        self._excluded = set()
        self._topics = set()
        self._year = None
        self._skip_shots = False
        self._unique = False
        self._limit = 30
        self._changed()

    def _changed(self):
        if getattr(self, "_batch", None):
            self._batch.cancelled.set()
        self._revision = secrets.token_hex(16)
        self._batch = None
        self._proposal = None
        self._confirmed = None

    def exclude(self, key):
        self._excluded.add(key)
        self._changed()

    def refine(self, text, year):
        if not isinstance(text, str):
            raise ValueError("请描述选片条件")
        topics = {t for t in TOPICS if t in text}
        years = {int(x) for x in re.findall(r"(?<!\d)((?:19|20)\d{2})年", text)}
        if "去年" in text:
            years.add(year - 1)
        if "今年" in text:
            years.add(year)
        counts = {int(x) for x in re.findall(r"(?<!\d)(\d+)\s*张", text)}
        skip = "排除截图" in text
        unique = "类似的留一张" in text or "相似的留一张" in text
        if (len(years) > 1 or len(counts) > 1 or any(n < 1 or n > 80 for n in counts)
                or not (topics or years or counts or skip or unique)
                or any(x in text.replace("排除截图", "") for x in ("不要", "排除", "除了", "不含", "或"))):
            raise ValueError("条件有歧义，请确认主题、年份和数量")
        self._topics.update(topics)
        if years:
            self._year = years.pop()
        if counts:
            self._limit = counts.pop()
        self._skip_shots |= skip
        self._unique |= unique
        self._changed()
        return self.candidates()

    def filters(self):
        return dict(topics=sorted(self._topics), year=self._year, skip=self._skip_shots,
                    unique=self._unique, limit=self._limit, excluded=sorted(self._excluded))

    @classmethod
    def resume(cls, rows, filters):
        s = cls(rows)
        if filters:
            s._topics = set(filters['topics'])
            s._year = filters['year']
            s._skip_shots = filters['skip']
            s._unique = filters['unique']
            s._limit = filters['limit']
            s._excluded = set(filters['excluded'])
        return s

    def candidates(self):
        seen, rows = set(), []
        for row in sorted(self._scope, key=lambda x: -x.quality):
            if row.key in self._excluded or (self._year and row.year != self._year):
                continue
            if self._skip_shots and row.screenshot or not self._topics.issubset(row.tags):
                continue
            if self._unique and row.group and row.group in seen:
                continue
            seen.add(row.group)
            rows.append(row)
        return tuple(rows[:self._limit])

    def batch(self):
        self._changed()
        rows = tuple(r for r in self.candidates() if r.shareable is True)
        prefix = secrets.token_hex(4)
        aliases = tuple(f"{prefix}-{i:02}" for i in range(1, len(rows) + 1))
        self._batch = Batch(rows, self._limit, self._revision, aliases, Event())
        return self._batch

    def review(self, proposal=None, *, name=None):
        if self._confirmed is not None:
            raise ValueError("本次已确认")
        if proposal is None:
            rows = self.candidates()
        else:
            if (not self._batch or proposal.revision != self._revision
                    or not set(proposal.rows).issubset(self._batch.rows)
                    or len(set(proposal.rows)) != len(proposal.rows)):
                raise ValueError("选片已更新，请重新检查")
            rows = proposal.rows
            if name is None:
                name = proposal.name
        if not rows:
            raise ValueError("没有可入册的候选")
        self._proposal = Proposal(books.title(name), rows, self._revision)
        return self._proposal

    def confirm(self, app, proposal, permitted, *, approved=False):
        """PC caller supplies the live permission check and the exact reviewed proposal."""
        if approved is not True or proposal is None or proposal != self._proposal:
            raise ValueError("请先检查并确认成册")
        with app.LOCK:
            if self._confirmed is not None:
                return self._confirmed
            if app.SCANNING or not app.READY:
                raise ValueError("请等待相册就绪")
            ids = []
            for row in proposal.rows:
                if not permitted(row.key):
                    raise ValueError("访问权限已变化")
                item, _ = app.checked_item(row.key, row.version)
                if item["video"]:
                    raise ValueError("仅允许照片")
                ids.append(row.key)
            if proposal.name in books.snapshot(app):
                raise ValueError("已有同名相册，请修改名称")
            self._confirmed = books.add(app, {proposal.name: ids})
            return self._confirmed
