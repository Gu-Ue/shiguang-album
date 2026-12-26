"""One resumable preview per temporary paired LAN grant. No paths or save tickets from clients."""
import base64
import io
import json
import re
from threading import Event, RLock, Thread
from time import monotonic
from PIL import Image
import scenery_preview
import scenery_saved


def comparison(data):
    # Bound the JSON reply below the Android transport limit, including base64.
    with Image.open(io.BytesIO(data)) as im:
        im.thumbnail((1920, 960), Image.Resampling.LANCZOS)
        if im.width % 2:
            im = im.resize((im.width - 1, im.height))
        for quality in (91, 78, 62):
            buffer = io.BytesIO()
            im.save(buffer, "JPEG", quality=quality)
            if buffer.tell() < 710000:
                return base64.b64encode(buffer.getvalue()).decode("ascii")
        raise ValueError("预览过大，请稍后重试")


class Session:
    def __init__(self, app):
        self.app = app
        self.lock = RLock()
        self.job = None

    def close(self):
        with self.lock:
            job, self.job = self.job, None
            if job:
                job["cancel"].set()
                if job.get("draft"):
                    scenery_saved.change(self.app, dict(job["draft"], action="discard"))

    def _render(self, job):
        draft = None
        try:
            def report(event):
                with self.lock:
                    if self.job is job:
                        job["info"]["progress"] = event
            raw = scenery_preview.compare(self.app, job["body"], job["cancel"], report)
            header, data = raw.split(b"\n", 1)
            meta = json.loads(header)
            draft = dict(job["source"], ticket=meta["ticket"])
            preview = comparison(data)
            with self.lock:
                if self.job is job:
                    job.update(draft=draft, preview=preview, expires=monotonic()+scenery_saved.TTL-5)
                    draft = None
                    job["info"].update(state="ready", method=meta["method"], device=meta.get("device",""),
                                       message=meta.get("message",""))
        except Exception as exc:
            with self.lock:
                if self.job is job:
                    message = str(exc) if isinstance(exc, (ValueError, TimeoutError)) else "处理失败，请检查磁盘空间和原图"
                    job["info"].update(state="failed", error=message)
        finally:
            if draft:
                scenery_saved.change(self.app, dict(draft, action="discard"))

    def request(self, state, data):
        with self.lock:
            return self._handle(state, data)

    def _handle(self, state, data):
        op, uid = data.get("op"), data.get("job")
        if op not in ("start","status","cancel","save") or not isinstance(uid,str) or not re.fullmatch("[a-f0-9]{32}",uid):
            raise ValueError("请重新选择照片")
        source = dict(id=data.get("id"), version=data.get("version"))
        if set(data) - {"action","op","job","id","version","strength"} or not all(isinstance(v,str) for v in source.values()):
            raise ValueError("请求无效")
        job = self.job
        if job and monotonic() >= job["expires"]:
            self.close()
            job = None
        if not job or job["info"]["job"] != uid:
            if op != "start":
                return dict(state="expired", job=uid)
            if job and job["info"]["state"] in ("running","ready"):
                raise ValueError("还有未完成的预览，请先回到上一张照片保存或取消")
            strength = data.get("strength")
            if strength not in ("balanced","strong","archive"):
                raise ValueError("请选择增强模式")
            if not any(r["id"]==source["id"] and r.get("version")==source["version"] and not r["video"]
                       for r in state.catalog[0]):
                raise ValueError("请更新电脑预览后重试")
            with self.app.LOCK:
                self.app.checked_item(source["id"],source["version"])
                if source["id"] in scenery_saved.index(self.app):
                    raise ValueError("已有增强版，请更新预览")
            self.close()
            job = self.job = dict(source=source,body=dict(source,strength=strength,center=None,retain=True),
                                  info=dict(job=uid,state="running"),cancel=Event(),expires=monotonic()+1800)
            Thread(target=self._render,args=(job,),daemon=True).start()
        if job["source"] != source:
            raise ValueError("照片已变化")
        result = job["info"]
        if op=="cancel" and result["state"]!="saved":
            self.close()
            return dict(state="cancelled",job=uid)
        if op=="save" and result["state"]!="saved":
            if result["state"]!="ready":
                raise ValueError("请先等待整图预览完成")
            saved = scenery_saved.change(self.app, dict(job["draft"],action="save"))
            job.pop("draft")
            job.pop("preview")
            result.update(state="saved", enhanced=saved["ticket"])
        if result["state"]=="ready":
            return dict(result, comparison=job["preview"])
        return dict(result)
