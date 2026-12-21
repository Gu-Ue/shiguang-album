use super::*;
use crate::ui::{accent, thumb};
use std::collections::BTreeSet;

#[derive(Default)]
pub struct Tools {
    pub scope: String,
    pub rule: Value,
    pub running: bool,
    pub info: Value,
    data: Value,
    message: String,
    photo_step: String,
    choices: BTreeSet<String>,
    counts: HashMap<String, usize>,
    keep_selection: HashMap<String, String>,
    picks: HashMap<usize, String>,
    pending: String,
    keep_top: Option<f32>,
    tags: BTreeSet<String>,
}
impl Tools {
    pub fn clear_scope(&mut self) {
        self.scope.clear();
        self.rule = Value::Null;
    }
    pub fn has_text(&self, p: &Photo, s: &str) -> bool {
        match s {
            "微信图片" => ["微信", "wechat", "mmexport", "weixin"]
                .iter()
                .any(|v| p.search.contains(v)),
            "未整理" => unfiled(&p.notes),
            "待删" => flag(&p.notes["reject"]),
            _ => self.info["stats"][&p.id]["ocr"]
                .as_str()
                .is_some_and(|x| x.to_lowercase().contains(s)),
        }
    }
    pub fn matches(&self, p: &Photo, stars: &HashSet<String>) -> bool {
        if self.scope.is_empty() {
            return true;
        }
        let rule = &self.rule;
        let r = &p.notes;
        let day = p.date.get(..10).unwrap_or("");
        for (key, field) in [("album", "albums"), ("tag", "tags")] {
            if let Some(word) = rule[key].as_str().filter(|s| !s.is_empty()) {
                if !arr(&r[field]).iter().any(|x| x == word) {
                    return false;
                }
            }
        }
        let min = rule["rating"]
            .as_str()
            .and_then(|s| s.chars().next())
            .and_then(|c| c.to_digit(10))
            .unwrap_or(0);
        if n(&r["rating"]) < min as usize
            || rule["start"].as_str().is_some_and(|x| day < x)
            || rule["end"]
                .as_str()
                .is_some_and(|x| !x.is_empty() && day > x)
        {
            return false;
        }
        if rule["category"]
            .as_str()
            .is_some_and(|s| !s.is_empty() && s != p.category)
        {
            return false;
        }
        if flag(&rule["chat"])
            && !["微信", "qq", "wechat", "mmexport", "weixin"]
                .iter()
                .any(|t| p.search.contains(t))
        {
            return false;
        }
        if rule["folder"]
            .as_str()
            .is_some_and(|t| !t.is_empty() && p.album != t)
        {
            return false;
        }
        match rule["mode"].as_str().unwrap_or("") {
            "资料库" => !p.category.is_empty(),
            "个人收藏" => stars.contains(&p.id),
            "日期修复" | "日期待核对" => {
                !p.video && matches!(p.source.as_str(), "文件修改时间" | "文件名日期")
            }
            "待删" => flag(&r["reject"]),
            "未整理" => unfiled(r),
            "仅视频" => p.video,
            _ => true,
        }
    }
}
fn unfiled(r: &Value) -> bool {
    arr(&r["albums"]).is_empty()
        && arr(&r["tags"]).is_empty()
        && n(&r["rating"]) == 0
        && st(&r["note"]).is_empty()
}
pub fn panel(name: &str) -> bool {
    matches!(
        name,
        "新建相册"
            | "加入相册"
            | "标签与备注"
            | "改日期"
            | "导出"
            | "备份与恢复"
            | "校验信息"
            | "索引与组件"
            | "保存智能相册"
            | "重复与连拍"
            | "精选回忆"
            | "人物修正"
            | "回忆设置"
            | "任务结果"
    )
}
fn input(u: &mut Ui, s: &mut String, hint: &str) {
    u.add(
        TextEdit::singleline(s)
            .hint_text(hint)
            .desired_width(u.available_width() - 24.),
    );
}
pub fn ratings() -> [&'static str; 6] {
    [
        "全部评分",
        "1 星以上",
        "2 星以上",
        "3 星以上",
        "4 星以上",
        "5 星",
    ]
}
impl App {
    pub fn work_call(&mut self, mut data: Value) {
        data["client"] = json!("native");
        self.post("studio", data)
    }
    pub fn work_open(&mut self, name: &str) {
        match name {
            "日期修复" | "资料库" | "未整理" | "待删" => {
                self.work_scope(name, json!({"mode":name}));
                return;
            }
            _ => {}
        }
        self.dialog(name);
        self.work.data = Value::Null;
        self.work.picks.clear();
        self.work.pending.clear();
        match name {
            "重复与连拍" => self.work_call(json!({"action":"duplicates"})),
            "精选回忆" => self.work_call(json!({"action":"events"})),
            "人物修正" => self.work_call(json!({"action":"people"})),
            "改日期" => {
                if let Some(p) = self
                    .dialog
                    .ids
                    .first()
                    .and_then(|k| self.index.get(k))
                    .map(|i| &self.photos[*i])
                {
                    self.dialog.text = p.date[..10].to_owned()
                }
            }
            "标签与备注" if self.dialog.ids.len() == 1 => {
                let k = &self.dialog.ids[0];
                self.dialog.extra = st(&self.photos[self.index[k]].notes["note"]);
            }
            _ => {}
        }
    }
    pub fn work_scope(&mut self, name: &str, rule: Value) {
        self.go(All);
        self.work.scope = name.to_string();
        self.search = st(&rule["query"]);
        self.searching = !self.search.is_empty();
        self.work.rule = rule;
        self.rebuild();
    }
    pub fn work_response(&mut self, v: Value) {
        let op = st(&v["operation"]);
        match op.as_str() {
            "overview" => {
                self.work.choices = arr(&v["bookNames"]).iter().map(st).collect();
                self.work.tags.clear();
                self.work.counts.clear();
                for p in &self.photos {
                    for name in arr(&p.notes["albums"]).iter().map(st) {
                        self.work.choices.insert(name.clone());
                        *self.work.counts.entry(name).or_default() += 1;
                    }
                    self.work.tags.extend(arr(&p.notes["tags"]).iter().map(st));
                }
                self.work.running = flag(&v["job"]["running"]) || flag(&v["task"]["running"]);
                self.work.info = v;
                if !self.search.is_empty()
                    && !self.selecting
                    && self.view.is_none()
                    && self.dialog.kind.is_empty()
                {
                    let top = self.layout.top;
                    self.rebuild();
                    self.layout.jump = Some(top);
                }
                if let Some(top) = self.work.keep_top.take() {
                    self.layout.jump = Some(top);
                }
                let saved = std::mem::take(&mut self.work.keep_selection);
                if !saved.is_empty() && !self.selecting && self.view.is_none() {
                    for i in &self.filtered {
                        let p = &self.photos[*i];
                        if saved.get(&p.id) == Some(&p.version) {
                            self.selection.insert(p.id.clone());
                        }
                    }
                    self.selecting = !self.selection.is_empty();
                }
            }
            "duplicates" | "events" | "people" | "fileInfo" => self.work.data = v,
            "ocr" | "analyze" | "backup" | "export" => {
                self.work.running = true;
                self.work.photo_step = op;
                self.work.message = "正在处理，可继续浏览…".into();
                self.dialog = Default::default();
                self.say("任务已开始，进度显示在图库上方")
            }
            "status" => {
                let jt = &v["job"];
                let task = &v["task"];
                let running = flag(&jt["running"]) || flag(&task["running"]);
                self.work.message = if flag(&jt["running"]) {
                    format!(
                        "{}  {} / {}",
                        st(&jt["kind"]),
                        n(&jt["done"]),
                        n(&jt["total"])
                    )
                } else if flag(&task["running"]) {
                    "正在处理，请稍候…".into()
                } else if matches!(self.work.photo_step.as_str(), "ocr" | "analyze")
                    || task["message"].is_null()
                {
                    format!(
                        "{}  完成 {} 项，失败 {} 项  {}",
                        st(&jt["kind"]),
                        n(&jt["done"]),
                        n(&jt["failed"]),
                        st(&jt["error"])
                    )
                } else {
                    st(&task["message"])
                };
                self.work.running = running;
                if !running {
                    self.client
                        .post("studio", json!({"action":"overview","client":"native"}));
                    if self.dialog.kind.is_empty() && self.view.is_none() {
                        self.dialog("任务结果");
                    }
                }
            }
            "folder" | "key" | "restore" | "offsite" | "identity" => {}
            "revoke" => {
                self.work.message.clear();
                self.say("临时分享已撤销");
            }
            _ => {
                if op == "smart"
                    && self.dialog.text.trim() == self.work.scope
                    && !self.work.scope.is_empty()
                {
                    self.go(Albums);
                }
                let saved = self.layout.top;
                self.dialog = Default::default();
                self.work.keep_top = Some(saved);
                if self.selecting && matches!(op.as_str(), "edit" | "book") {
                    self.work.keep_selection = self
                        .selection
                        .iter()
                        .filter_map(|k| {
                            self.index
                                .get(k)
                                .map(|i| (k.clone(), self.photos[*i].version.clone()))
                        })
                        .collect();
                }
                self.selection.clear();
                self.selecting = false;
                if self.view.is_some() {
                    self.close_view();
                }
                self.client.get("library");
                if self.mode == People {
                    self.client.get("people");
                }
                self.say(match op.as_str() {
                    "undo" => "已撤销上一次整理",
                    "dedup" => "已合并收藏和相册，原件移入电脑回收站，可撤销",
                    "smart" => "智能相册已更新",
                    "book" => "已保存相册，原件位置不变",
                    _ => "已保存修改",
                });
            }
        }
    }
    pub fn work_undo(&mut self, u: &mut Ui) {
        let desc = st(&self.work.info["undo"]);
        if !desc.is_empty() && u.button(format!("撤销 · {desc}")).clicked() {
            self.work_call(json!({"action":"undo"}));
        }
    }
    pub fn work_header(&mut self, u: &mut Ui) {
        if self.tour > 0 {
            return;
        }
        if self.work.running {
            u.horizontal(|u| {
                u.spinner();
                u.label(&self.work.message);
            });
        } else if !self.work.message.is_empty() {
            u.horizontal(|u| {
                if u.button("查看处理结果").clicked() {
                    self.dialog("任务结果");
                }
                if u.small_button("收起").clicked() {
                    self.work.message.clear();
                }
            });
        }
        if !self.album.is_empty() && !self.selecting && !self.filtered.is_empty() {
            if u.button("整本导出").clicked() {
                self.work_open("导出");
                self.dialog.ids = self
                    .filtered
                    .iter()
                    .map(|&i| self.photos[i].id.clone())
                    .collect();
            }
        }
        if self.mode == Albums && !self.selecting {
            let mut clicked = None;
            u.horizontal_wrapped(|u| {
                if u.button("＋ 新建相册").clicked() {
                    self.work_open("新建相册");
                }
                if u.button("新建智能相册").clicked() {
                    self.dialog("保存智能相册");
                }
                for text in ["未整理", "待删"] {
                    if u.button(text).clicked() {
                        self.work_open(text);
                    }
                }
                self.work_undo(u);
            });
            if !self.work.choices.is_empty()
                || self.work.info["smart"]
                    .as_object()
                    .is_some_and(|o| !o.is_empty())
            {
                ScrollArea::horizontal()
                    .id_salt("book_names")
                    .max_height(53.)
                    .show(u, |u| {
                        u.horizontal(|u| {
                            for title in &self.work.choices {
                                let count =
                                    self.work.counts.get(title).copied().unwrap_or_default();
                                if u.button(format!("{title}  ·  {count}"))
                                    .on_hover_text("虚拟相册，原件保留在原文件夹")
                                    .clicked()
                                {
                                    clicked = Some((title.clone(), json!({"album":title})));
                                }
                            }
                            if let Some(rules) = self.work.info["smart"].as_object() {
                                for (name, rule) in rules {
                                    if u.button(format!("智能 · {name}")).clicked() {
                                        clicked = Some((name.clone(), rule.clone()));
                                    }
                                }
                            }
                        });
                    });
            }
            u.weak("下方按原文件夹浏览。选照片后点「加入相册」，可加入多本相册。");
            if let Some((t, r)) = clicked {
                self.work_scope(&t, r);
            }
        } else if self.mode == People {
            u.horizontal_wrapped(|u| {
                if u.button("人物修正与合并建议").clicked() {
                    self.work_open("人物修正");
                }
                if !self.person.is_empty() && u.button("隐藏此人").clicked() {
                    self.work_call(json!({"action":"preferences","person":self.person}));
                }
            });
        } else if !self.work.scope.is_empty() {
            u.horizontal_wrapped(|u| {
                let mode = st(&self.work.rule["mode"]);
                if mode == "资料库" {
                    for kind in ["全部资料", "截屏", "表情", "票据", "文档", "证件"] {
                        let key = if kind == "全部资料" { "" } else { kind };
                        if u.selectable_label(st(&self.work.rule["category"]) == key, kind)
                            .clicked()
                        {
                            self.work.rule["category"] = json!(key);
                            self.rebuild()
                        }
                    }
                    if u.button("识别图片文字").clicked() {
                        self.work_call(json!({"action":"ocr"}));
                    }
                    if u.button("搜索文字").clicked() {
                        self.searching = true;
                    }
                } else if mode == "日期修复" || mode == "日期待核对" {
                    u.weak("缺少拍摄时间 · 选片后可批量修改日期，原件不变");
                    if u.selectable_label(flag(&self.work.rule["chat"]), "微信 / QQ")
                        .clicked()
                    {
                        self.work.rule["chat"] = json!(!flag(&self.work.rule["chat"]));
                        self.rebuild();
                    }
                } else {
                    if u.button("‹ 我的相册").clicked() {
                        self.go(Albums);
                    }
                    if !self.selecting
                        && !self.filtered.is_empty()
                        && u.button("整本导出").clicked()
                    {
                        self.work_open("导出");
                        self.dialog.ids = self
                            .filtered
                            .iter()
                            .map(|&i| self.photos[i].id.clone())
                            .collect();
                    }
                    if self.work.info["smart"].get(&self.work.scope).is_some()
                        && u.button("编辑规则").clicked()
                    {
                        self.dialog("保存智能相册");
                        self.dialog.text = self.work.scope.clone();
                    }
                }
                self.work_undo(u);
            });
        } else if self.mode == All && !self.selecting && !st(&self.work.info["undo"]).is_empty() {
            self.work_undo(u);
        }
    }

    fn work_edit(&mut self, field: &str, value: Value, remove: bool) {
        self.work_call(json!({"action":"edit","ids":self.dialog.ids,"field":field,"value":value,"remove":remove}));
    }
    pub fn work_panel(&mut self, u: &mut Ui, k: &str) {
        u.spacing_mut().item_spacing.y = 9.;
        let count = self.dialog.ids.len();
        match k {
            "新建相册" | "加入相册" => {
                if k == "加入相册" {
                    u.label(format!("已选 {count} 项 · 可重复加入不同相册"));
                    let mut selected = None;
                    u.horizontal_wrapped(|u| {
                        for t in &self.work.choices {
                            if u.selectable_label(self.dialog.text == *t, t).clicked() {
                                selected = Some(t.clone());
                            }
                        }
                    });
                    if let Some(t) = selected {
                        self.dialog.text = t;
                    }
                }
                input(u, &mut self.dialog.text, "相册名称");
                let name = self.dialog.text.trim().to_owned();
                let new = k == "新建相册";
                u.horizontal(|u| {
                    if u.add_enabled(
                        !name.is_empty(),
                        Button::new(if new { "新建相册" } else { "加入相册" }),
                    )
                    .clicked()
                    {
                        if new && self.work.choices.contains(&name) {
                            self.say("已有同名相册");
                        } else {
                            let ids = if new {
                                Vec::new()
                            } else {
                                self.dialog.ids.clone()
                            };
                            self.work_call(json!({"action":"book","name":name,"ids":ids}));
                        }
                    }
                    if !new && self.work.choices.contains(&name) && u.button("从这本移出").clicked()
                    {
                        self.work_edit("albums", json!([name]), true);
                    }
                });
                u.weak("不移动原件。手机连上后可查看，电脑「连接手机 → Wi-Fi 备份」可允许手机同步相册。");
            }
            "标签与备注" => {
                u.label(format!("已选 {count} 项"));
                let mut tags = None;
                u.horizontal_wrapped(|u| {
                    for t in &self.work.tags {
                        if u.button(t).clicked() {
                            tags = Some(t.clone());
                        }
                    }
                });
                if let Some(v) = tags {
                    self.dialog.text = v;
                }
                input(u, &mut self.dialog.text, "输入标签，多个用逗号分隔");
                let words: Vec<String> = self
                    .dialog
                    .text
                    .split([',', '，'])
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
                    .map(str::to_string)
                    .collect();
                u.horizontal(|u| {
                    for t in ["添加标签", "移除标签"] {
                        if u.add_enabled(!words.is_empty(), Button::new(t)).clicked() {
                            self.work_edit("tags", json!(words), t == "移除标签");
                        }
                    }
                });
                u.separator();
                if count == 1 {
                    let r = &self.photos[self.index[&self.dialog.ids[0]]].notes;
                    u.weak(format!(
                        "当前标签  {}     评分  {} 星",
                        arr(&r["tags"])
                            .iter()
                            .map(st)
                            .collect::<Vec<_>>()
                            .join(" · "),
                        n(&r["rating"])
                    ));
                }
                u.horizontal_wrapped(|u| {
                    for i in 0..=5 {
                        if u.button(if i == 0 {
                            "清除评分".into()
                        } else {
                            format!("{i} 星")
                        })
                        .clicked()
                        {
                            self.work_edit("rating", json!(i), false);
                        }
                    }
                });
                u.horizontal_wrapped(|u| {
                    for (label, field, b) in [
                        ("待删", "reject", true),
                        ("取消待删", "reject", false),
                        ("不进回忆", "hide", true),
                        ("恢复回忆", "hide", false),
                    ] {
                        if u.button(label).clicked() {
                            self.work_edit(field, json!(b), false);
                        }
                    }
                });
                u.label("资料分类");
                u.horizontal_wrapped(|u| {
                    for t in ["自动", "截屏", "表情", "文档", "票据", "证件", "生活照片"]
                    {
                        if u.button(t).clicked() {
                            self.work_edit(
                                "category",
                                json!(if t == "生活照片" { "" } else { t }),
                                false,
                            );
                        }
                    }
                });
                u.label("备注");
                u.add(
                    TextEdit::multiline(&mut self.dialog.extra)
                        .desired_rows(2)
                        .desired_width(425.)
                        .hint_text("输入备注，留空保存会清除原备注"),
                );
                if u.button("保存备注").clicked() {
                    self.work_edit("note", json!(self.dialog.extra), false);
                }
            }
            "改日期" => {
                if count == 1 {
                    let p = &self.photos[self.index[&self.dialog.ids[0]]];
                    u.label(format!("{}  ·  {}", p.date, p.source));
                }
                u.label(format!("修改 {count} 项的日期，保留各自时分秒。原件不变。"));
                input(u, &mut self.dialog.text, "年-月-日，例如 2026-05-15");
                u.horizontal_wrapped(|u| {
                    if u.add_enabled(valid_iso_day(&self.dialog.text), Button::new("保存日期"))
                        .clicked()
                    {
                        self.work_edit("date", json!(self.dialog.text), false);
                    }
                    if u.button("恢复自动日期").clicked() {
                        self.work_edit("date", json!(""), false);
                    }
                });
            }
            "保存智能相册" => {
                u.label("相册名");
                input(u, &mut self.dialog.text, "例如 最近收藏");
                u.label("搜索词和组合条件");
                input(
                    u,
                    &mut self.dialog.extra,
                    "例如 近30天 已收藏、微信图片、未整理",
                );
                u.horizontal(|u| {
                    ComboBox::from_id_salt("book_tag")
                        .width(170.)
                        .selected_text(if self.dialog.choice.is_empty() {
                            "全部标签"
                        } else {
                            &self.dialog.choice
                        })
                        .show_ui(u, |u| {
                            u.selectable_value(&mut self.dialog.choice, String::new(), "全部标签");
                            for tag in &self.work.tags {
                                u.selectable_value(&mut self.dialog.choice, tag.clone(), tag);
                            }
                        });
                    ComboBox::from_id_salt("book_rating")
                        .width(150.)
                        .selected_text(ratings()[self.dialog.option])
                        .show_ui(u, |u| {
                            for (i, s) in ratings().iter().enumerate() {
                                u.selectable_value(&mut self.dialog.option, i, *s);
                            }
                        });
                });
                let title = self.dialog.text.trim().to_string();
                let mut f = self.work.rule.clone();
                if !f.is_object() {
                    f = json!({});
                }
                if self.mode == Favorites {
                    f["mode"] = json!("个人收藏");
                }
                if self.mode == Videos {
                    f["mode"] = json!("仅视频");
                }
                f["query"] = json!(self.dialog.extra.trim());
                f["rating"] = json!(ratings()[self.dialog.option]);
                f["tag"] = json!(self.dialog.choice);
                let exists = self.work.info["smart"].get(&title).is_some();
                if !self.album.is_empty() {
                    f["folder"] = json!(self.album);
                }
                u.weak("照片符合条件时自动加入。名称相同会更新原有规则。");
                u.horizontal(|u| {
                    if u.add_enabled(
                        !title.is_empty(),
                        Button::new(if exists {
                            "更新规则"
                        } else {
                            "保存规则"
                        }),
                    )
                    .clicked()
                    {
                        self.work_call(json!({"action":"smart","title":title,"filter":f}));
                    }
                    if exists && u.button("移除智能相册").clicked() {
                        self.work_call(json!({"action":"smart","title":title,"remove":true}));
                    }
                });
            }
            "导出" => {
                let modes = ["去定位", "微信", "证件", "原图"];
                u.label(format!("{count} 项 · 导出到本机 ZIP 文件"));
                if let Some(i) = crate::ui::segments(u, &modes, self.dialog.option) {
                    self.dialog.option = i;
                }
                let mode = modes[self.dialog.option];
                u.label(match mode {
                    "微信" => "缩到最长边 1920 像素，移除照片元数据。",
                    "原图" => "原始文件可能带位置、拍摄设备和其他私人信息。",
                    "证件" => "移除定位并加用途水印。请检查画面中可见的信息。",
                    _ => "另存为静态 JPEG，移除拍摄元数据。视频和动图请选原图。",
                });
                if mode == "证件" {
                    input(u, &mut self.dialog.text, "填写证件用途");
                }
                u.checkbox(
                    &mut self.dialog.confirm,
                    "生成 10 分钟局域网 / Tailscale 下载链接",
                );
                if self.dialog.confirm {
                    u.weak("仅供可访问该网络且信任本机证书的设备。勿忽略证书警告。");
                }
                if u.button("导出 ZIP").clicked() {
                    self.work_call(json!({"action":"export","mode":mode,"watermark":self.dialog.text,"share":self.dialog.confirm,"ids":self.dialog.ids}));
                }
                if u.button("打开导出目录").clicked() {
                    self.work_call(json!({"action":"folder"}));
                }
                if u.button("撤销临时分享").clicked() {
                    self.work_call(json!({"action":"revoke"}));
                }
            }
            "备份与恢复" => {
                u.strong("U 盘原件和整理记录");
                u.label("整理记录用恢复密钥加密，原件保持原格式。请先另存密钥，和备份盘分开保管。");
                for (title, cmd) in [
                    ("另存恢复密钥", "key"),
                    ("备份到登记的 U 盘", "backup"),
                    ("生成加密异地副本", "offsite"),
                    ("恢复至新目录", "restore"),
                    ("另存签名和配对身份", "identity"),
                ] {
                    if u.add_sized([420., 36.], Button::new(title)).clicked() {
                        self.work_call(json!({"action":cmd}));
                    }
                }
                u.weak("异地副本需另选存储介质。手机标记在完成无线导入或数据线同步后进入备份。");
            }
            "索引与组件" => {
                let info = &self.work.info;
                u.strong(concat!("时光相册 ", env!("CARGO_PKG_VERSION")));
                u.label(format!(
                    "SQLite · 分页读取  {} 项，已校验 {} 项",
                    n(&info["indexed"]),
                    n(&info["hashed"])
                ));
                u.label("新照片扫描时自动登记永久 ID。查看单张的编号和校验值，请打开照片信息。");
                let missing = arr(&info["missing"]);
                if missing.is_empty() {
                    u.label(format!(
                        "离线组件检查通过 · {} 个模型及数据文件",
                        n(&info["models"])
                    ));
                } else {
                    u.label("以下模型缺失或大小不符");
                    for x in missing {
                        u.label(st(x));
                    }
                }
                u.weak("依赖版本锁定清单与 GitHub Actions 测试记录见源码仓库。");
            }
            "校验信息" => {
                if self.work.data["id"].is_null() {
                    u.spinner();
                } else {
                    for (label, field) in [
                        ("永久 ID", "id"),
                        ("文件位置", "path"),
                        ("SHA-256", "sha256"),
                    ] {
                        u.strong(label);
                        let value = st(&self.work.data[field]);
                        u.label(&value);
                        if u.button(format!("复制{label}")).clicked() {
                            u.ctx().copy_text(value);
                        }
                    }
                }
            }
            "任务结果" => {
                let s = self.work.message.clone();
                u.label(&s);
                if u.button("复制结果").clicked() {
                    u.ctx().copy_text(s.clone());
                }
                if s.starts_with("https://") && u.button("撤销分享").clicked() {
                    self.work_call(json!({"action":"revoke"}));
                }
                if self.work.photo_step == "export" && u.button("打开导出目录").clicked() {
                    self.work_call(json!({"action":"folder"}));
                }
                if u.button("完成").clicked() {
                    self.work.message.clear();
                    self.dialog = Default::default();
                }
            }
            "重复与连拍" | "精选回忆" => self.work_groups(u, k == "精选回忆"),
            "人物修正" => self.work_people(u),
            "回忆设置" => {
                u.label("排除此日期范围，含开始和结束当天");
                input(u, &mut self.dialog.text, "开始日期 YYYY-MM-DD");
                input(u, &mut self.dialog.extra, "结束日期 YYYY-MM-DD");
                if u.button("排除时间段").clicked() {
                    self.work_call(json!({"action":"preferences","start":self.dialog.text,"end":self.dialog.extra}));
                }
                if u.button("恢复全部隐藏人物和时间段").clicked() {
                    self.work_call(json!({"action":"preferences","reset":true}));
                }
            }
            _ => {}
        }
    }

    fn work_groups(&mut self, u: &mut Ui, events: bool) {
        u.horizontal_wrapped(|u| {
            if u.button("分析清晰度和相似度").clicked() {
                self.work_call(json!({"action":"analyze"}));
            }
            if events && u.button("回忆设置").clicked() {
                self.work_open("回忆设置");
            }
            self.work_undo(u);
        });
        if self.work.data.is_null() {
            u.spinner();
            return;
        }
        let len = arr(&self.work.data["groups"]).len();
        if len == 0 {
            u.weak("还没有符合条件的分组");
            return;
        }
        let p = &mut self.dialog.option;
        *p = (*p).min(len - 1);
        u.horizontal(|u| {
            if u.add_enabled(*p > 0, Button::new("上一组")).clicked() {
                *p -= 1;
            }
            u.label(format!("{} / {} 组", *p + 1, len));
            if u.add_enabled(*p + 1 < len, Button::new("下一组")).clicked() {
                *p += 1;
            }
        });
        let i = *p;
        let g = self.work.data["groups"][i].clone();
        let ids = arr(&g["ids"]);
        let show = if events { arr(&g["picks"]) } else { ids };
        let clean = !events && g["type"] != "连续拍摄";
        let mut keep = self
            .work
            .picks
            .get(&i)
            .cloned()
            .unwrap_or_else(|| st(&ids[0]));
        u.strong(format!(
            "{}   {}  ·  共 {} 张",
            st(&g["type"]),
            st(&g["name"]),
            ids.len()
        ));
        if clean {
            u.label("第一张为建议保留项。点击缩略图更换，确认后其余照片移入电脑回收站。");
        }
        let mut view = false;
        if events {
            u.horizontal_wrapped(|u| {
                if u.button("选中整组").clicked() {
                    view = true;
                }
                for (label, photos) in [("精选成册", &g["picks"]), ("整组成册", &g["ids"])]
                {
                    if u.button(label).clicked() {
                        self.dialog("加入相册");
                        self.dialog.text = st(&g["name"]).chars().take(64).collect();
                        self.dialog.ids = arr(photos).iter().map(st).collect();
                    }
                }
            });
        }
        // Child UIs in a wrapped horizontal layout can expand a modal beyond the screen.
        // Allocate bounded rows regardless of the number of images in the group.
        for row in show.chunks(3) {
            u.horizontal(|u| {
                for key in row {
                    let id = st(key);
                    u.vertical(|u| {
                        u.set_width(131.);
                        let (r, b) = u.allocate_exact_size(vec2(130., 105.), Sense::click());
                        thumb(u, &mut self.images, &id, r, None);
                        if b.clicked() && clean {
                            keep = id.clone();
                            self.work.pending.clear();
                        }
                        if clean && id == keep {
                            u.painter().rect_stroke(
                                r,
                                15,
                                Stroke::new(3_f32, accent(u)),
                                StrokeKind::Inside,
                            );
                            u.strong("保留这张");
                        } else if events {
                            u.weak("精选");
                        }
                        if let Some(s) = self.work.info["stats"][&id]["sharp"].as_f64() {
                            u.small(format!("清晰度 {s:.0}"));
                        }
                    });
                }
            });
        }
        self.work.picks.insert(i, keep.clone());
        if !events {
            u.horizontal_wrapped(|u| {
                if u.button("选中整组").clicked(){view=true;}
                if u.button("并排比较").clicked(){
                    self.work_select(ids);
                    self.start_compare();
                    return;
                }
                if clean {
                    if self.work.pending==format!("clean{i}") {
                        if u.button(format!("确认移入回收站 · {} 项",ids.len()-1)).clicked(){
                            self.work_call(json!({"action":"dedup","keep":keep,"ids":ids,"confirm":"TRASH_COPIES"}));
                        }
                        if u.button("取消").clicked(){self.work.pending.clear();}
                    } else if u.button("合并收藏、相册和标签并清理…").clicked(){
                        self.work.pending=format!("clean{i}");
                    }
                }
            });
        }
        if view {
            self.work_select(ids);
        }
    }
    fn work_select(&mut self, ids: &[Value]) {
        self.dialog = Default::default();
        self.go(All);
        self.selection = ids.iter().map(st).collect();
        self.selecting = true;
    }
    fn work_people(&mut self, u: &mut Ui) {
        if self.work.data.is_null() {
            u.spinner();
            return;
        }
        let groups = arr(&self.work.data["groups"]);
        let mut request = None;
        let pairs = arr(&self.work.data["pairs"]);
        u.strong(format!("合并建议 · {} 组", pairs.len()));
        u.weak("先核对头像。移出误认的人脸会保留修正，后续分组继续生效。");
        for (i, pair) in pairs.iter().enumerate() {
            u.horizontal(|u|{
                for key in ["a","b"]{
                    if let Some(g)=groups.iter().find(|g|g["id"]==pair[key]){
                        let(r,_)=u.allocate_exact_size(vec2(54.,54.),Sense::hover());
                        thumb(u,&mut self.images,&st(&g["cover"]),r,Some(&g["box"]));
                        u.add_sized([64.,26.],Label::new(if st(&g["name"]).is_empty(){"未命名".into()}else{st(&g["name"])}).truncate());
                    }
                }
                if self.work.pending==format!("merge{i}"){
                    if u.button("确认合并").clicked(){request=Some(json!({"action":"merge","revision":self.work.data["revision"],"a":pair["a"],"b":pair["b"]}));}
                }else if u.button("合并…").clicked(){self.work.pending=format!("merge{i}");}
            });
        }
        if u.button("恢复全部隐藏人物和时间段").clicked() {
            request = Some(json!({"action":"preferences","reset":true}));
        }
        for g in groups {
            u.horizontal(|u| {
                let (r, _) = u.allocate_exact_size(vec2(54., 54.), Sense::hover());
                thumb(u, &mut self.images, &st(&g["cover"]), r, Some(&g["box"]));
                u.add_sized(
                    [180., 28.],
                    Label::new(format!("{} · {} 张", st(&g["name"]), arr(&g["ids"]).len()))
                        .truncate(),
                );
                let hidden = arr(&self.work.info["prefs"]["people"]).contains(&g["id"]);
                if u.add_enabled(
                    !hidden,
                    Button::new(if hidden { "已隐藏" } else { "隐藏人物" }),
                )
                .clicked()
                {
                    request = Some(json!({"action":"preferences","person":g["id"]}));
                }
            });
        }
        if let Some(data) = request {
            self.work_call(data);
        }
    }
}
