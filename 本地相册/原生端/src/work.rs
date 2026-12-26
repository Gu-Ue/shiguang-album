use super::*;
use crate::ui::{accent, thumb};
use crate::panels::{primary, prose, section};
use std::collections::BTreeSet;

#[derive(Default)]
pub struct Tools {
    pub edited: bool,
    pub scope: String,
    pub rule: Value,
    pub running: bool,
    pub info: Value,
    data: Value,
    groups: Value,
    serial: u64,
    waiting: Option<Instant>,
    auto_note: String,
    auto_running: bool,
    visible: Vec<usize>,
    pages: HashMap<usize,usize>,
    pub members: HashSet<String>,
    pub reveal: bool,
    pub filter: usize,
    pub tip: usize,
    pub reload: bool,
    pub origin: String,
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
    pub fn grouped(&self)->bool {
        matches!(self.rule["mode"].as_str(),Some("重复与连拍"|"精选回忆"))
    }
    pub fn clear_scope(&mut self) {
        self.tip=0;
        self.reveal=false;
        self.origin.clear();
        self.pending.clear();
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
        if let Some(keys)=rule["assistantIds"].as_array(){return keys.iter().any(|k|*k==p.id);}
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
            "查看分组" => self.members.contains(&p.id),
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
        "最近操作"
            | "新建相册"
            | "加入相册"
            | "标签与备注"
            | "改日期"
            | "导出"
            | "备份与恢复"
            | "校验信息"
            | "索引与组件"
            | "保存智能相册"
            | "人物修正"
            | "回忆设置"
            | "任务结果"
    )
}
fn input(u: &mut Ui, s: &mut String, hint: &str) {
    u.add(
        crate::ui::line_field(u, s, hint, u.available_width()),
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
        if !self.page_visible(name){self.say("可在相册管理的页面显示中恢复此入口");return;}
        match name {
            "重复与连拍" | "精选回忆" => {
                self.work_scope(name,json!({"mode":name}));
                self.work.groups=Value::Null;
                self.work.visible.clear();
                self.work.filter=0;
                self.work.pages.clear();
                self.work.picks.clear();
                self.work.auto_note.clear();
                self.request_groups(true);
                return;
            }
            "日期修复" | "资料库" | "未整理" | "待删" => {
                self.work_scope(name, json!({"mode":name}));
                return;
            }
            _ => {}
        }
        self.dialog(name);
        self.work.data = Value::Null;
        self.work.pending.clear();
        match name {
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
        self.reset_navigation(All);
        self.work.scope = name.to_string();
        self.work.reveal=matches!(name,"资料库"|"重复与连拍"|"日期修复"|"精选回忆");
        self.search = st(&rule["query"]);
        self.searching = !self.search.is_empty();
        self.work.rule = rule;
        self.rebuild();
    }
    pub fn work_response(&mut self, mut v: Value) {
        let op = st(&v["operation"]);
        match op.as_str() {
            "history" => {
                if self.dialog.kind == "最近操作" {self.history.loaded(v);}
            }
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
                if self.work.running && flag(&v["job"]["automatic"]) && flag(&v["job"]["running"]) {
                    self.work.auto_running=true;
                }
                self.work.info = v;
                if std::mem::take(&mut self.work.reload) && self.work.grouped() {
                    self.request_groups(true);
                }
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
            "duplicates" | "events" => {
                if flag(&v["job"]["running"]){
                    self.work.running=true;
                    self.work.auto_running=flag(&v["job"]["automatic"]);
                    if self.work.auto_running {
                        self.work.message=format!("本机分析中  {} / {}",n(&v["job"]["done"]),n(&v["job"]["total"]));
                    }
                }
                if !self.work.grouped() || v["serial"].as_u64()!=Some(self.work.serial){return;}
                self.work.waiting=None;
                self.work.pending.clear();
                self.work.picks.retain(|i,id|arr(&v["groups"][*i]["ids"]).iter().any(|k| k.as_str()==Some(id.as_str())));
                self.work.groups=v["groups"].take();
                let kind=["全部","完全相同","画面相近","连续拍摄"][self.work.filter];
                self.work.visible=arr(&self.work.groups).iter().enumerate()
                    .filter(|(_,g)|self.work.filter==0||g["type"]==kind).map(|(i,_)|i).collect();
                if n(&v["job"]["total"])>0 && !flag(&v["job"]["running"]) {
                    self.request_groups(false);
                }
            }
            "people" | "fileInfo" => self.work.data = v,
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
                if !running && std::mem::take(&mut self.work.auto_running) {
                    self.work.message.clear();
                    self.work.auto_note=if n(&jt["failed"])>0 || !st(&jt["error"]).is_empty() {
                        format!("有 {} 张未完成分析，可点刷新重试",n(&jt["failed"]))
                    }else{String::new()};
                    self.client.post("studio",json!({"action":"overview","client":"native"}));
                    self.request_groups(false);
                    return;
                }
                if !running {
                    if self.work.grouped(){self.request_groups(false);}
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
                if v["change"]["token"].is_string() {
                    self.until = Instant::now();
                    self.history.notify(&v["change"]);
                    return;
                }
                if op=="undo"{
                    self.say(format!("已撤销 · {}",st(&v["undone"])));
                    return;
                }
                if v.get("change").is_some(){
                    self.history = Default::default();
                    self.say("没有实际变化，未新增记录");
                    return;
                }
                self.say(match op.as_str() {
                    "dedup" => "已合并收藏和相册，原件移入电脑回收站，可撤销",
                    "smart" => "智能相册已更新",
                    "book" => "已保存相册，原件位置不变",
                    _ => "已保存修改",
                });
            }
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
                if u.add(primary(u,"＋ 新建相册",false)).clicked() {
                    self.work_open("新建相册");
                }
                if self.page_visible("AI 助手") && u.button("一句话成册").clicked() {
                    self.assistant_all();
                }
                if self.page_visible("AI 助手") {self.assistant_idea(u);}
                if u.button("新建智能相册").clicked() {
                    self.dialog("保存智能相册");
                }
                for text in ["未整理", "待删"] {
                    if u.button(text).clicked() {
                        self.work_open(text);
                    }
                }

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
                if mode=="查看分组" {
                    let back=self.work.origin.clone();
                    if u.button(format!("‹ 返回{back}")).clicked(){self.work_open(&back);}
                } else if mode == "资料库" {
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
                        && self.page_visible("AI 助手") && u.button("在这里选片").clicked()
                    {
                        self.assistant_scope(false);
                        return;
                    }
                    if !self.selecting && !self.filtered.is_empty()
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

            });
            self.section_guide(u);
        }
    }

    fn work_edit(&mut self, field: &str, value: Value, remove: bool) {
        self.work_call(json!({"action":"edit","ids":self.dialog.ids,"field":field,"value":value,"remove":remove}));
    }
    fn backup_row(&mut self,u:&mut Ui,items:&[(&str,&str)]) {
        u.horizontal_wrapped(|u|{
            let size=vec2(((u.available_width()+9.)/items.len() as f32-10.).floor().max(164.),40.);
            for &(title,cmd) in items {
                if u.add_sized(size,Button::new(title)).clicked(){
                    self.work_call(json!({"action":cmd}));
                }
            }
        });
    }
    fn text_tools(&mut self, u:&mut Ui) {
        u.spacing_mut().item_spacing.x=8.;
        section(u,"标签",|u|{
            if !self.work.tags.is_empty() {
                ScrollArea::vertical().id_salt("available-tags").max_height(84.).min_scrolled_height(34.).show(u,|u|{
                    u.horizontal_wrapped(|u|{
                        for tag in &self.work.tags {
                            let chosen=self.dialog.text.split([',','，']).any(|s|s.trim()==tag);
                            let mut button=crate::ui::toggle_button(u, tag, chosen).truncate();
                            if self.dialog.ids.len()==1 && self.index.get(&self.dialog.ids[0]).is_some_and(|&i|
                                arr(&self.photos[i].notes["tags"]).iter().any(|x|x.as_str()==Some(tag))) {
                                button=button.stroke(Stroke::new(1_f32,accent(u)));
                            }
                            if u.add(button).on_hover_text(tag).clicked(){
                                let mut words=self.dialog.text.split([',','，']).map(str::trim)
                                    .filter(|s| !s.is_empty() && *s!=tag).collect::<Vec<_>>();
                                if !chosen {words.push(tag);}
                                self.dialog.text=words.join("，");
                            }
                        }
                    });
                });
            }
            input(u, &mut self.dialog.text, "输入标签，多个用逗号分隔");
            let words: Vec<_> = self.dialog.text.split([',','，']).map(str::trim)
                .filter(|s| !s.is_empty()).map(str::to_owned).collect();
            u.add_enabled_ui(!words.is_empty(),|u|{
                u.horizontal(|u|{
                    let size=vec2(((u.available_width()-8.)/2.).floor(),36.);
                    for t in ["添加标签","移除标签"]{
                        if u.add_sized(size,if t=="添加标签"{primary(u,t,false)}else{Button::new(t)}).clicked(){
                            self.work_edit("tags",json!(words),t=="移除标签");
                        }
                    }
                });
            });
        });
        section(u,"备注",|u|{
            u.add(TextEdit::multiline(&mut self.dialog.extra).margin(Margin::symmetric(12,9))
                .desired_rows(if u.ctx().screen_rect().height()<645. {3} else {4}).desired_width(u.available_width()-24.)
                .hint_text("输入备注，留空保存会清除原备注"));
            if u.add_sized([u.available_width(),38.],Button::new("保存备注").stroke(Stroke::new(1_f32,accent(u)))).clicked(){
                self.work_edit("note",json!(self.dialog.extra.trim()),false);
            }
        });
    }
    fn rating_tools(&mut self, u:&mut Ui) {
        u.spacing_mut().item_spacing.x=8.;
        let tone=accent(u);
        section(u,"评分",|u|{
            u.horizontal(|u|{
                let current=self.dialog.editor.rating;
                let gold=if u.visuals().dark_mode {Color32::from_rgb(255,199,98)} else {Color32::from_rgb(158,91,0)};
                u.spacing_mut().item_spacing.x=3.;
                let w=((u.available_width()-100.)/5.).floor().clamp(26.,43.);
                for i in 1..=5 {
                    let active=current.is_some_and(|x|x>=i);
                    let col=if active {gold} else {crate::ui::muted(u)};
                    let label=format!("{i} 星");
                    let star=RichText::new(if active {"\u{e735}"} else {"\u{e734}"}).size(23.).color(col);
                    let b=u.add_sized([w,34.],Button::new(star).frame(false)).on_hover_text(&label);
                    b.widget_info(||WidgetInfo::labeled(WidgetType::Button,true,label.clone()));
                    if b.clicked(){self.work_edit("rating",json!(i),false);}
                }
                u.spacing_mut().button_padding.x=4.;
                if u.add_sized([76.,34.],Button::new("清除评分").frame(false)).clicked(){
                    self.work_edit("rating",json!(0),false);
                }
            });
        });
        section(u,"整理标记",|u|{
            u.horizontal_wrapped(|u|{
                let width=((u.available_width()-8.)/2.).floor().max(127.);
                for (key,label,off,state) in [
                    ("reject","待删","取消待删",self.dialog.editor.reject),
                    ("hide","不进回忆","恢复回忆",self.dialog.editor.hide)
                ] {
                    let enabled=state==Some(true);
                    let color=if key=="reject" {crate::panels::warning_color(u)} else {tone};
                    let (r,response)=u.allocate_exact_size(vec2(width,37.),Sense::click());
                    let action=if enabled {off} else {label};
                    response.widget_info(||WidgetInfo::selected(WidgetType::Checkbox,true,enabled,action));
                    let response=response.on_hover_text(if state.is_none() {"部分已标记，点击全部标记"}else{action});
                    let p=u.painter();
                    p.text(r.left_center()+vec2(4.,0.),Align2::LEFT_CENTER,label,FontId::proportional(16.),u.visuals().text_color());
                    let center=r.right_center()-vec2(26.,0.);
                    let track=Rect::from_center_size(center,vec2(40.,22.));
                    let base=u.visuals().window_fill;
                    p.rect_filled(track,11,if enabled {color} else {base.lerp_to_gamma(u.visuals().text_color(),0.29)});
                    if response.hovered() {p.rect_stroke(track.expand(2.),13,Stroke::new(1_f32,color),StrokeKind::Inside);}
                    let kn=if enabled&&u.visuals().dark_mode {base} else {Color32::WHITE};
                    let dx=if state.is_none(){0.}else if enabled{9.}else{-9.};
                    p.circle_filled(center+vec2(dx,0.),8.,kn);
                    if state.is_none(){p.hline(center.x-4. ..= center.x+4.,center.y,Stroke::new(2_f32,Color32::DARK_GRAY));}
                    if response.clicked(){self.work_edit(key,json!(!enabled),false);}
                }
            });
        });

        section(u,"资料分类",|u|{
            for row in [&["自动","截屏","表情","文档"][..], &["票据","证件","生活照片"][..]] {
                u.horizontal(|u|{
                    let size=vec2(((u.available_width()+8.)/row.len() as f32-8.).floor(),34.);
                    u.spacing_mut().button_padding.x=4.;
                    for &t in row {
                        let value=if t=="生活照片"{""}else{t};
                        let active=self.dialog.editor.category.as_deref()==Some(value);
                        let button=if active{primary(u,t,false)}else{Button::new(t)};
                        let r=u.add_sized(size,button);
                        if active {
                            let col=if u.visuals().dark_mode {u.visuals().window_fill} else {Color32::WHITE};
                            u.painter().text(r.rect.left_center()+vec2(11.,0.),Align2::CENTER_CENTER,"\u{e73e}",FontId::proportional(11.),col);
                        }
                        if r.clicked() && !active {self.work_edit("category",json!(value),false);}
                    }
                });
            }
        });
    }


    pub(crate) fn selection_preview(&mut self,u:&mut Ui,caption:&str) {
        let n=self.dialog.ids.len().min(if u.available_width()>400.{3}else{1});
        u.horizontal(|u|{
            if n!=0 {
                let (r,_)=u.allocate_exact_size(vec2(46.+(n-1) as f32*32.,46.),Sense::hover());
                for (i,id) in self.dialog.ids.iter().take(n).enumerate().rev() {
                    let pos=r.min+vec2(i as f32*32.,0.);
                    let card=Rect::from_min_size(pos,Vec2::splat(46.));
                    u.painter().rect_filled(card.expand(2.),16,u.visuals().window_fill);
                    thumb(u,&mut self.images,id,card,None);
                }
            }
            u.add(Label::new(RichText::new(caption).strong()).wrap());
        });
    }

    pub fn work_panel(&mut self, u: &mut Ui, k: &str) {
        u.spacing_mut().item_spacing.y = 9.;
        let count = self.dialog.ids.len();
        match k {
            "最近操作" => self.history_panel(u),
            "新建相册" | "加入相册" => {
                if k == "新建相册" && self.page_visible("AI 助手") && u.button("一句话成册").clicked() {
                    self.dialog = Default::default();
                    self.assistant_all();
                    return;
                }
                if k == "加入相册" {
                    self.selection_preview(u,&format!("已选 {count} 项 · 可重复加入不同相册"));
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
                        primary(u,if new { "新建相册" } else { "加入相册" },false),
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
                let info=&self.dialog.editor;
                u.horizontal(|u|{
                    if let Some(id)=self.dialog.ids.first() {
                        let (r,_)=u.allocate_exact_size(vec2(40.,40.),Sense::hover());
                        thumb(u,&mut self.images,id,r,None);
                    }
                    u.strong(format!("已选 {count} 项"));
                    let summary=if count==1 {
                        let r=&self.photos[self.index[&self.dialog.ids[0]]].notes;
                        let tags=arr(&r["tags"]).iter().map(st).collect::<Vec<_>>().join(" · ");
                        if tags.is_empty() {"暂无标签".to_owned()} else {tags}
                    } else {"更改将应用到所选照片".to_owned()};
                    let space=(u.available_width()-124.).max(48.);
                    u.add_sized([space,28.],Label::new(summary.clone()).truncate().halign(Align::Min)).on_hover_text(summary);
                    let status=if self.busy=="annotation" {"保存中…"} else {&info.status};
                    let color=if status.starts_with("未保存") {crate::panels::warning_color(u)} else {accent(u)};
                    u.add(Label::new(RichText::new(status).color(color)).truncate()).on_hover_text(status);
                });
                if u.available_width()>=652. {
                    u.spacing_mut().item_spacing.x=16.;
                    u.columns(2,|cols|{
                        self.text_tools(&mut cols[0]);
                        self.rating_tools(&mut cols[1]);
                    });
                } else {
                    self.text_tools(u);
                    self.rating_tools(u);
                }
            }
            "改日期" => {
                if count == 1 {
                    let p = &self.photos[self.index[&self.dialog.ids[0]]];
                    u.label(format!("{}  ·  {}", p.date, p.source));
                }
                self.selection_preview(u,&format!("修改 {count} 项的日期，保留各自时分秒。原件不变。"));
                input(u, &mut self.dialog.text, "年-月-日，例如 2026-05-15");
                u.horizontal_wrapped(|u| {
                    if u.add_enabled(valid_iso_day(&self.dialog.text), primary(u,"保存日期",false))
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
                u.strong("相册名");
                input(u, &mut self.dialog.text, "例如 最近收藏");
                u.add_space(4.);u.strong("搜索词和组合条件");
                input(
                    u,
                    &mut self.dialog.extra,
                    "例如 近30天 已收藏、微信图片、未整理",
                );
                u.horizontal(|u| {
                    ComboBox::from_id_salt("book_tag")
                        .width((u.available_width()-10.)/2.).truncate()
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
                        .width(u.available_width()).truncate()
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
                prose(u,"照片符合条件时自动加入。名称相同会更新原有规则。");
                u.horizontal(|u| {
                    if u.add_enabled(
                        !title.is_empty(),
                        primary(u,if exists {"更新规则"} else {"保存规则"},false),
                    )
                    .clicked()
                    {
                        self.work_call(json!({"action":"smart","title":title,"filter":f}));
                    }
                    if exists && u.add(primary(u,"移除智能相册",true)).clicked() {
                        self.work_call(json!({"action":"smart","title":title,"remove":true}));
                    }
                });
            }
            "导出" => {
                let modes = ["去定位", "微信", "证件", "原图"];
                self.selection_preview(u,&format!("{count} 项 · 导出到本机 ZIP 文件"));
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
                u.separator();
                u.horizontal_wrapped(|u|{
                    let size=vec2(((u.available_width()-21.)/3.).floor().max(126.),40.);
                    if u.add_sized(size,primary(u,"导出 ZIP",false)).clicked(){
                        self.work_call(json!({"action":"export","mode":mode,"watermark":self.dialog.text,"share":self.dialog.confirm,"ids":self.dialog.ids}));
                    }
                    if u.add_sized(size,Button::new("打开导出目录")).clicked(){
                        self.work_call(json!({"action":"folder"}));
                    }
                    if u.add_sized(size,Button::new("撤销临时分享")).clicked(){
                        self.work_call(json!({"action":"revoke"}));
                    }
                });
            }
            "备份与恢复" => {
                section(u,"密钥与身份",|u|{
                    prose(u,"整理记录用恢复密钥加密，原件保持原格式。请先另存密钥，和备份盘分开保管。");
                    self.backup_row(u,&[("另存恢复密钥","key"),("另存签名和配对身份","identity")]);
                });
                section(u,"U 盘原件和整理记录",|u|{
                    self.backup_row(u,&[("备份到登记的 U 盘","backup"),("生成加密异地副本","offsite"),("恢复至新目录","restore")]);
                    prose(u,"异地副本需另选存储介质。手机标记在完成无线导入或数据线同步后进入备份。");
                });
            }
            "索引与组件" => {
                let info = &self.work.info;
                u.strong(concat!("时光相册 ", env!("CARGO_PKG_VERSION")));
                u.label(format!(
                    "SQLite · 分页读取  {} 项，已校验 {} 项",
                    n(&info["indexed"]),
                    n(&info["hashed"])
                ));
                prose(u,"新照片扫描时自动登记永久 ID。查看单张的编号和校验值，请打开照片信息。");
                u.separator();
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
                Frame::new().fill(u.visuals().extreme_bg_color).corner_radius(15)
                    .inner_margin(14).show(u,|u|{
                        u.set_min_width(u.available_width());
                        u.add(Label::new(RichText::new(&s).line_height(Some(22.))).wrap());
                    });
                if u.button("复制结果").clicked() {
                    u.ctx().copy_text(s.clone());
                }
                if s.starts_with("https://") && u.button("撤销分享").clicked() {
                    self.work_call(json!({"action":"revoke"}));
                }
                if self.work.photo_step == "export" && u.button("打开导出目录").clicked() {
                    self.work_call(json!({"action":"folder"}));
                }
                if u.add(primary(u,"完成",false)).clicked() {
                    self.work.message.clear();
                    self.dialog = Default::default();
                }
            }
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

    fn section_guide(&mut self, u: &mut Ui) {
        let tips = match self.work.rule["mode"].as_str().unwrap_or("") {
            "资料库" => [("自动归类", "根据文件夹、文件名和证件标记，自动找出截屏、表情、票据和文档。点分类可筛选。"),
                ("搜索图中文字", "点「识别图片文字」后再点「搜索文字」。识别在电脑完成，跳过受保护的证件。"),
                ("修正分类", "点「选择」勾选照片，在「标签与备注」里改分类。资料会保留在图库，不参加回忆和幻灯片。")],
            "重复与连拍" => [("看看分组", "同一文件夹里相隔不超过 5 秒的实拍照片归入连拍。相同文件和相近画面分开列出。"),
                ("决定留哪张", "优先推荐已收藏、清晰、拍摄信息完整的照片。点缩略图可改选，或点「并排比较」检查细节。"),
                ("确认后清理", "仅重复组可清理。确认后合并收藏、相册和标签，其余照片进电脑回收站。点「撤销」可恢复。")],
            "日期修复" => [("找到待核对的照片", "自动列出缺少拍摄时间、目前用文件名或修改时间排序的照片。点「微信 / QQ」缩小范围。"),
                ("一次改多张", "点「选择」勾选同一天的照片，再点「改日期」。每张照片原来的时分秒会保留。"),
                ("核对和撤销", "在大图详情核对日期来源。只修改相册显示的日期，原文件不变。需要时点「撤销」。")],
            "精选回忆" => [("自动发现活动", "按拍摄时间分组，间隔超过 4 小时另起一组。至少 5 张才推荐，地点变化会显示在标题里。"),
                ("看看精选", "每组最多选 12 张。优先收藏、有人脸和清晰的照片，同一场景尽量只留一张。"),
                ("保存或隐藏", "点「精选成册」保存推荐，也可整组成册。回忆设置能排除某段日期，人物页可隐藏某人。")],
            _ => return,
        };
        let i = self.work.tip;
        if i == 0 {return;}
        let tone = accent(u);
        Frame::new().fill(tone.gamma_multiply(0.08)).corner_radius(14)
            .inner_margin(Margin::symmetric(14, 10)).show(u, |u| {
                u.set_width(u.available_width());
                u.horizontal(|u| {
                    u.strong(tips[i-1].0);
                    u.weak(format!("{} / 3",i));
                    u.with_layout(Layout::right_to_left(Align::Center), |u| {
                        if u.button(if i==3 {"完成"} else {"下一步"}).clicked() {
                            self.work.tip=if i==3 {0} else {i+1};
                        }
                        if i>1 && u.button("上一步").clicked(){self.work.tip=i-1;}
                    });
                });
                u.label(tips[i-1].1);
            });
    }
    pub fn section_help(&mut self,u:&mut Ui){
        if self.page_visible("使用教程") && u.button(if self.work.tip>0 {"收起教程"} else {"使用教程"}).clicked(){
            self.work.tip=if self.work.tip==0 {1}else{0};
        }
    }
    pub fn request_groups(&mut self,auto:bool){
        if !self.work.grouped(){return;}
        let op=if self.work.rule["mode"]=="精选回忆" {"events"} else {"duplicates"};
        self.work.serial+=1;
        self.work.waiting=Some(Instant::now());
        self.client.post("studio",json!({"action":op,"automatic":auto,"client":"native","serial":self.work.serial}));
    }
    pub fn group_page(&mut self, u: &mut Ui) {
        let events=self.work.rule["mode"]=="精选回忆";
        let title=if events{"精选回忆"}else{"重复与连拍"};
        let total=arr(&self.work.groups).len();
        let waiting=self.work.waiting.is_some_and(|t|t.elapsed().as_secs()<12);
        crate::ui::toolbar(u, |u| {
            if u.available_width()>622. {crate::panels::badge(u,title,self.aurora,false);}
            u.label(RichText::new(title).font(crate::ui::heading(if u.available_width()>850. {28.}else{23.})));
            if !self.work.groups.is_null(){u.weak(format!("{total} 组"));}
            u.with_layout(Layout::right_to_left(Align::Center),|u|{
                self.section_help(u);
                if events && u.button("回忆设置").clicked(){self.work_open("回忆设置");}
                if u.add_enabled(!waiting && !self.work.running,Button::new("刷新")).clicked(){
                    self.request_groups(true);
                }
            });
        });
        u.add_space(6.);
        self.section_guide(u);
        if !events {
            let labels=["全部","完全相同","画面相近","连续拍摄"];
            let width=u.available_width().min(425.);
            u.allocate_ui(vec2(width,42.),|u|{
                if let Some(which)=crate::ui::segments(u,&labels,self.work.filter){
                    self.work.filter=which;
                    self.work.pending.clear();
                    self.work.visible=arr(&self.work.groups).iter().enumerate()
                        .filter(|(_,g)|which==0||g["type"]==labels[which]).map(|(i,_)|i).collect();
                }
            });
        }
        u.horizontal_wrapped(|u|{
            if self.work.running {
                u.spinner();
                u.weak(if self.work.message.is_empty() {"后台分析中，可继续浏览"} else {&self.work.message});
            }else if !self.work.auto_note.is_empty(){
                u.weak(&self.work.auto_note);
            }else{
                u.weak(if events{"本机自动精选 · 每组最多 12 张，成册后原件不动"}else{"本机自动分组 · 优先保留收藏和清晰的照片，连拍只供比较"});
            }

        });
        if self.work.groups.is_null(){
            if waiting{u.spinner();u.weak("正在读取本机分组…");}
            else {u.label("暂时无法读取分组，请在图库扫描完成后点「刷新」。");}
            return;
        }
        if self.work.visible.is_empty(){
            u.add_space(28.);
            u.strong(if self.work.running{"正在查找更多照片…"}else if events{"还没有可成册的活动"}else{"暂未发现这类照片"});
            u.weak(if events{"同一时段至少需要 5 张生活照片。资料、视频及已隐藏的照片会跳过。"}else{"新增照片导入后，进入这里会自动重新检查。"});
            return;
        }
        let w=u.available_width()-18.;
        let cols=((w+10.)/135.).floor().max(2.) as usize;
        let size=((w-10.*(cols-1) as f32)/cols as f32).floor();
        let h=(size*0.81).round().min(138.);
        let count=self.work.visible.len();
        let row_height=h+105.;
        u.add_space(4.);
        let mut area = ScrollArea::vertical().id_salt(("curated",title,self.work.filter));
        if let Some(id) = self.return_id.take() {
            for (row, &index) in self.work.visible.iter().enumerate() {
                let g = &self.work.groups[index];
                let ids = if events { arr(&g["picks"]) } else { arr(&g["ids"]) };
                if let Some(pos) = ids.iter().position(|v| v.as_str() == Some(&id)) {
                    self.work.pages.insert(index, pos / cols);
                    let y = row as f32 * (row_height + u.spacing().item_spacing.y);
                    if let Some(offset) = super::ui::reveal_offset(y, row_height, self.layout.top, u.available_height(), 0., count as f32 * (row_height + u.spacing().item_spacing.y)) {
                        area = area.vertical_scroll_offset(offset);
                    }
                    break;
                }
            }
        }
        let list = area
            .auto_shrink([false,false]).show_rows(u,row_height,count,|u,range|{
                Self::scroll_keys(u, self.tour == 0 && self.dialog.kind.is_empty());
                for j in range {
                    let i=self.work.visible[j];
                    let g=self.work.groups[i].clone();
                    let top=u.cursor().top();
                    u.push_id(("group",i),|u|{
                        u.set_max_width(w);
                        u.spacing_mut().item_spacing=vec2(10.,6.);
                        self.group_row(u,i,&g,events,cols,size,h);
                    });
                    let end=top+row_height;
                    let left=u.min_rect().left();
                    u.painter().hline(left..=left+w,end-2.,u.visuals().widgets.noninteractive.bg_stroke);
                    u.advance_cursor_after_rect(Rect::from_min_size(pos2(left,end-1.),vec2(w,1.)));
                    if !self.work.grouped(){break;}
                }
            });
        self.layout.top = list.state.offset.y;
    }
    fn group_row(&mut self,u:&mut Ui,i:usize,g:&Value,events:bool,cols:usize,size:f32,h:f32) {
        let ids=arr(&g["ids"]);
        let show=if events {arr(&g["picks"])}else{ids};
        if ids.is_empty() || show.is_empty(){return;}
        let clean=!events && g["type"]!="连续拍摄";
        let mut keep=self.work.picks.get(&i).cloned().unwrap_or_else(||st(&ids[0]));
        let mut page=self.work.pages.get(&i).copied().unwrap_or(0).min((show.len()-1)/cols);
        let pages=show.len().div_ceil(cols);
        let heading=if events {st(&g["name"])}else{
            let date=self.index.get(&st(&ids[0])).map(|j|self.photos[*j].date.get(..10).unwrap_or("")).unwrap_or("");
            format!("{}  ·  {}",st(&g["type"]),date)
        };
        u.horizontal(|u|{
            let width=(u.available_width()-if pages>1 {275.}else{155.}).max(120.);
            let galley=u.painter().layout_no_wrap(heading.clone(),FontId::proportional(18.),u.visuals().text_color());
            let (rect,response)=u.allocate_exact_size(vec2(galley.size().x.min(width),32.),Sense::hover());
            let painter=u.painter().with_clip_rect(rect.intersect(u.clip_rect()));
            painter.galley(rect.left_center()-vec2(0.,galley.size().y/2.),galley,u.visuals().text_color());
            response.on_hover_text(&heading);
            u.weak(if events{format!("精选 {} / {} 张",show.len(),ids.len())}else{format!("{} 张",ids.len())});
            if pages>1 {
                u.with_layout(Layout::right_to_left(Align::Center),|u|{
                    if u.add_enabled(page+1<pages,Button::new("›")).clicked(){page+=1;}
                    u.small(format!("{} / {pages}",page+1));
                    if u.add_enabled(page>0,Button::new("‹")).clicked(){page-=1;}
                });
            }
        });
        if pages>1 {self.work.pages.insert(i,page);}
        u.horizontal(|u|{
            for (x,key) in show.iter().skip(page*cols).take(cols).enumerate(){
                let id=st(key);
                let (r,b)=u.allocate_exact_size(vec2(size,h),Sense::click());
                thumb(u,&mut self.images,&id,r,None);
                let b=b.on_hover_cursor(CursorIcon::PointingHand);
                if b.clicked() {
                    if clean{keep=id.clone();self.work.pending.clear();}
                    else {self.open_group_photos(show,Some(&id));return;}
                }
                let chosen=clean && id==keep;
                if chosen||b.hovered(){
                    u.painter().rect_stroke(r,16,Stroke::new(if chosen{3_f32}else{1.5_f32},accent(u)),StrokeKind::Inside);
                }
                let label=if chosen{if id==st(&ids[0]){"建议保留"}else{"保留这张"}}
                    else if !clean && !events && x==0 && page==0 {"推荐"}else{""};
                if !label.is_empty(){
                    let box_size=vec2(20.+label.chars().count() as f32*13.,24.);
                    let tag=Rect::from_min_size(r.min+vec2(7.,7.),box_size);
                    u.painter().rect_filled(tag,10,if self.aurora {Color32::from_rgb(73,64,176)} else {Color32::from_rgb(15,101,91)});
                    u.painter().text(tag.center(),Align2::CENTER_CENTER,label,FontId::proportional(13.),Color32::WHITE);
                }
                if b.hovered(){
                    let score=self.work.info["stats"][&id]["sharp"].as_f64()
                        .map(|s|format!("清晰度 {s:.0}  ·  ")).unwrap_or_default();
                    b.on_hover_text(format!("{score}{}",if clean{"点击设为保留项"}else{"点击查看大图"}));
                }
            }
        });
        if !self.work.grouped(){return;}
        if clean{self.work.picks.insert(i,keep.clone());}
        u.horizontal(|u|{
            if self.work.pending==format!("clean{i}") && clean{
                if u.add(primary(u,&format!("确认移入电脑回收站 · {} 张",ids.len()-1),true)).clicked(){
                    self.work.pending.clear();
                    self.work_call(json!({"action":"dedup","keep":keep,"ids":ids,"confirm":"TRASH_COPIES"}));
                }
                if u.button("取消").clicked(){self.work.pending.clear();}
                u.weak("合并收藏、相册和标签，可撤销");
                return;
            }
            if events{
                for (label,photos) in [("精选成册",show),("整组成册",ids)]{
                    if u.button(label).clicked(){
                        self.dialog("加入相册");
                        self.dialog.text=st(&g["name"]).chars().take(64).collect();
                        self.dialog.ids=photos.iter().map(st).collect();
                    }
                }
            }else{
                if u.button("并排比较").clicked(){self.work_select(ids);self.start_compare();return;}
                if clean && u.button("合并并清理…").clicked(){self.work.pending=format!("clean{i}");}
            }
            if u.button("选中整组").clicked(){self.work_select(ids);}
            if !events && !clean {u.weak("连拍仅供比较");}
        });
    }
    fn open_group_photos(&mut self,ids:&[Value],focus:Option<&str>){
        self.dialog=Default::default();
        let origin=self.work.scope.clone();
        self.work.members=ids.iter().map(st).collect();
        self.work_scope("查看分组",json!({"mode":"查看分组"}));
        self.work.origin=origin;
        if let Some(k)=focus{
            if let Some(j)=self.filtered.iter().position(|i|self.photos[*i].id==k){self.open(j,true);}
        }
    }
    fn work_select(&mut self, ids:&[Value]){
        self.open_group_photos(ids,None);
        self.selection=ids.iter().map(st).collect();
        self.selecting=true;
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
                    if u.add(primary(u,"确认合并",true)).clicked(){request=Some(json!({"action":"merge","revision":self.work.data["revision"],"a":pair["a"],"b":pair["b"]}));}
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
// Values common to all selected items. None means that the selection is mixed.
#[derive(Default)]
pub(crate) struct Editor {
    rating: Option<usize>,
    category: Option<String>,
    reject: Option<bool>,
    hide: Option<bool>,
    pub status: String,
}

impl Editor {
    fn selection<'a>(mut rows: impl Iterator<Item=&'a Value>) -> Self {
        let Some(first)=rows.next() else {return Self::default()};
        let category=|row:&Value|row["category"].as_str().unwrap_or("自动").to_owned();
        let mut s=Self {
            rating:Some(n(&first["rating"])),category:Some(category(first)),
            reject:Some(flag(&first["reject"])),hide:Some(flag(&first["hide"])),status:String::new()
        };
        for row in rows {
            s.rating=s.rating.filter(|r|*r==n(&row["rating"]));
            s.reject=s.reject.filter(|v|*v==flag(&row["reject"]));
            s.hide=s.hide.filter(|v|*v==flag(&row["hide"]));
            if s.category.as_deref()!=Some(row["category"].as_str().unwrap_or("自动")) {s.category=None;}
        }
        s
    }
}

// Mirror only acknowledged fields until the next authoritative library refresh.
fn apply_note(notes:&mut Value, key:&str, value:&Value, remove:bool) {
    if key=="category" && value=="自动" {
        if let Some(map)=notes.as_object_mut(){map.remove(key);}
    } else if key=="tags" {
        let mut tags=arr(&notes[key]).to_vec();
        for item in arr(value) {
            if remove {tags.retain(|old|old!=item);}
            else if !tags.contains(item) {tags.push(item.clone());}
        }
        notes[key]=Value::Array(tags);
    } else {
        notes[key]=value.clone();
    }
}

#[test]
fn editing_preserves_other_fields_and_distinguishes_mixed_values() {
    let mut a=json!({"note":"草稿","tags":["风景"],"rating":4,"category":""});
    let mut b=Value::Null;
    let mixed=Editor::selection([&a,&b].into_iter());
    assert_eq!(mixed.category,None);
    assert_eq!(mixed.rating,None);
    assert_eq!(mixed.hide,Some(false));
    for notes in [&mut a,&mut b] {
        apply_note(notes,"tags",&json!(["风景","旅行"]),false);
        apply_note(notes,"tags",&json!(["旅行"]),true);
        apply_note(notes,"rating",&json!(5),false);
        apply_note(notes,"category",&json!("自动"),false);
    }
    let saved=Editor::selection([&a,&b].into_iter());
    assert_eq!(saved.rating,Some(5));
    assert_eq!(saved.category.as_deref(),Some("自动"));
    assert_eq!(a["note"],"草稿");
    assert_eq!(a["tags"],json!(["风景"]));
    assert_eq!(a["tags"],b["tags"]);
}

impl App {
    pub(crate) fn init_editor(&mut self) {
        self.dialog.editor=Editor::selection(self.dialog.ids.iter()
            .filter_map(|id|self.index.get(id).map(|i|&self.photos[*i].notes)));
    }
    pub fn annotation_saved(&mut self, mut v:Value) {
        let edit=v["applied"].take();
        let key=st(&edit["field"]);
        let value=&edit["value"];
        let remove=flag(&edit["remove"]);
        if self.dialog.kind!="标签与备注" || edit["ids"]!=json!(self.dialog.ids) {
            self.client.get("library");
            return;
        }
        for id in &self.dialog.ids {
            if let Some(&i)=self.index.get(id) {
                apply_note(&mut self.photos[i].notes,&key,value,remove);
            }
        }
        if key=="tags" {
            if !remove {self.work.tags.extend(arr(value).iter().map(st));}
            self.dialog.text.clear();
        }
        self.init_editor();
        if v["change"]["token"].is_string() {
            self.history.notify(&v["change"]);
            self.dialog.editor.status="已保存".into();
            self.work.edited=true;
        } else {
            self.dialog.editor.status="没有变化".into();
        }
    }
}
