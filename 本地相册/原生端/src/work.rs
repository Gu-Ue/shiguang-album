use super::*;
use crate::ui::{accent, thumb};
use crate::panels::{primary, prose};
use std::collections::BTreeSet;

// A vertical gesture turns a whole collection. Horizontal gestures belong to the photo stack.
#[derive(Clone,Copy,Default)]
struct MemoryPager {
    drag_start:Option<Pos2>,
    index:usize, old:usize, start:f64, last_wheel:f64, wheel:f32, pass:u64, offset:f32,
}
impl MemoryPager {
    fn drag_step(&mut self, pos:Option<Pos2>, pressed:bool, down:bool, released:bool, viewport:Rect)->i32 {
        // egui clears press_origin on release. Keep the start across frames.
        if pressed {self.drag_start=pos.filter(|p|viewport.contains(*p));}
        if !released {
            if !down || pos.is_none() {self.drag_start=None;}
            return 0;
        }
        let Some((from,to))=self.drag_start.take().zip(pos) else{return 0;};
        let delta=to-from;
        if delta.y.abs()>40. && delta.y.abs()>delta.x.abs()*1.15 {
            if delta.y<0. {1}else{-1}
        }else{0}
    }
    fn wheel_step(&mut self,now:f64,delta:f32)->i32 {
        if delta==0. {return 0;}
        if now-self.last_wheel>0.18 || self.wheel.signum()!=delta.signum() {self.wheel=0.;}
        self.last_wheel=now;
        if self.wheel.abs()>=12. {return 0;}
        self.wheel+=delta;
        if self.wheel.abs()>=12. {-(self.wheel.signum() as i32)}else{0}
    }
}
#[test]
fn memory_drag_requires_vertical_release_inside_gesture() {
    let mut p=MemoryPager::default();
    let r=Rect::from_min_size(Pos2::ZERO,vec2(240.,240.));
    for (start,end,step) in [(r.center(),pos2(120.,20.),1),(r.center(),pos2(120.,220.),-1),
                             (r.center(),pos2(210.,145.),0),(pos2(-10.,100.),pos2(20.,20.),0)] {
        assert_eq!(p.drag_step(Some(start),true,true,false,r),0);
        assert_eq!(p.drag_step(Some(end),false,false,true,r),step);
        assert_eq!(p.drag_step(Some(end),false,false,true,r),0);
    }
}
#[test]
fn one_gesture_turns_one_collection(){
    let mut p=MemoryPager::default();
    assert_eq!(p.wheel_step(1.,-7.),0);assert_eq!(p.wheel_step(1.02,-8.),1);
    assert_eq!(p.wheel_step(1.06,-15.),0);assert_eq!(p.wheel_step(1.30,-30.),1);
    assert_eq!(p.wheel_step(1.36,21.),-1);
}
// Two concentric perimeters feather the rotated edges by one physical pixel.
pub(super) fn print_shape(p:&Painter,r:Rect,radius:f32,rot:emath::Rot2,color:Color32,photo:Option<(TextureId,Rect)>){
    let edge=1./p.ctx().pixels_per_point();
    let mut mesh=Mesh::default();
    if let Some((id,_))=photo {mesh.texture_id=id;}
    let inside=r.shrink(radius);
    let corners=[inside.right_bottom(),inside.left_bottom(),inside.left_top(),inside.right_top()];
    let uv=|v:Pos2|photo.map_or(egui::epaint::WHITE_UV,|(_,uv)|uv.min+uv.size()*((v-r.min)/r.size()));
    let center=r.center();mesh.vertices.push(egui::epaint::Vertex{pos:center,uv:uv(center),color});
    for (i,corner) in corners.iter().enumerate(){
        for j in 0..=9 {
            let dir=Vec2::angled((i as f32+j as f32/9.)*std::f32::consts::FRAC_PI_2);
            let v=*corner+dir*radius;
            for (d,tint) in [(-0.5*edge,color),(0.5*edge,Color32::TRANSPARENT)] {
                mesh.vertices.push(egui::epaint::Vertex{pos:center+rot*(v+dir*d-center),uv:uv(v),color:tint});
            }
        }
    }
    for i in 0..40 {
        let a=1+i*2;let b=1+(i+1)%40*2;
        mesh.add_triangle(0,a,b);mesh.add_triangle(a,b,a+1);mesh.add_triangle(a+1,b,b+1);
    }
    p.add(Shape::mesh(mesh));
}
#[derive(Clone,Copy,Default)]
struct MemoryTurn {
    front:usize, direction:i32, start:f64, progress:f32, returning:bool, playing:bool,
}
impl MemoryTurn {
    fn index(self,depth:usize,count:usize)->usize {
        (self.front as i32+self.direction*depth as i32).rem_euclid(count as i32) as usize
    }
    fn frame(&mut self,now:f64,count:usize)->(f32,f32) {
        if !self.playing {return (self.progress,0.)}
        let t=((now-self.start) as f32).max(0.);
        let smooth=|x:f32|{let k=x.clamp(0.,1.);k*k*(3.-2.*k)};
        let (x,y)=if self.returning {
            (self.progress*(1.-smooth(t/0.17)),0.)
        }else{
            let out=0.32*(1.-self.progress);
            (self.progress+(1.-self.progress)*smooth(t/out.max(0.001)),smooth((t-out)/0.16))
        };
        if self.returning && t>=0.17 || y>=1. {
            if !self.returning {self.front=self.index(1,count);}
            self.playing=false;self.progress=0.;
            return (0.,0.);
        }
        (x,y)
    }
}
#[test]
fn memory_turn_goes_behind_then_settles_and_reverses(){
    let mut d=MemoryTurn{direction:1,playing:true,..Default::default()};
    assert_eq!(d.frame(0.,5),(0.,0.));
    let (x,y)=d.frame(0.4,5);
    assert!(x>0.99 && (y-0.5).abs()<0.01);
    assert_eq!(d.frame(0.49,5),(0.,0.));assert_eq!(d.front,1);
    d.direction=-1;d.playing=true;d.frame(0.6,5);assert_eq!(d.front,0);
    d.progress=0.12;d.playing=true;d.returning=true;d.frame(0.2,5);assert_eq!(d.front,0);
    assert_eq!(d.index(1,5),4);
}

#[derive(Default)]
pub struct Tools {
    pub edited: bool,
    pub scope: String,
    pub rule: Value,
    pub running: bool,
    pub info: Value,
    pub ocr_indexed: bool,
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
    task_running: bool,
    choices: BTreeSet<String>,
    counts: HashMap<String, usize>,
    book_covers: HashMap<String, String>,
    export_selection: Vec<String>,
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
            .is_some_and(|t| !t.is_empty() && !p.in_album(t))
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
    arr(&r["albums"]).is_empty() && arr(&r["folderAlbums"]).is_empty()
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
fn input(u: &mut Ui, s: &mut String, hint: &str) -> bool {
    crate::ui::entered(&u.add(crate::ui::line_field(u,s,hint,u.available_width())))
}
fn memory_range_error(start:&str,end:&str)->Option<&'static str>{
    if start.is_empty() && end.is_empty(){Some("请填写开始和结束日期")}
    else if start.is_empty(){Some("请填写开始日期")}
    else if !valid_iso_day(start){Some("开始日期无效，请按 2026-01-01 的格式填写")}
    else if end.is_empty(){Some("请填写结束日期")}
    else if !valid_iso_day(end){Some("结束日期无效，请按 2026-01-31 的格式填写")}
    else if start>end{Some("结束日期不能早于开始日期")}
    else {None}
}
#[test]
fn memories_require_two_valid_ordered_dates(){
    assert_eq!(memory_range_error("",""),Some("请填写开始和结束日期"));
    assert_eq!(memory_range_error("2024-02-29",""),Some("请填写结束日期"));
    assert!(memory_range_error("2025-02-29","2025-03-01").unwrap().contains("开始日期"));
    assert!(memory_range_error("2024-02-29","2024/03/01").unwrap().contains("结束日期"));
    assert_eq!(memory_range_error("2024-02-29","2024-02-28"),Some("结束日期不能早于开始日期"));
    assert_eq!(memory_range_error("2024-02-29","2024-02-29"),None);
}

const SHARE_REVOKED: &str = "临时分享已撤销，导出的文件仍保留在本机。";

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
    pub(super) fn album_export(&mut self) {
        // Resolve the saved membership, even when the page has a transient search or ranking.
        let ids: Vec<_> = if let Some(kind)=self.scope_album() {
            let query=st(&self.work.rule["query"]).to_lowercase();
            let today=day();
            let terms=search_terms(&query,&today);
            self.orders[self.order()].iter().map(|&i| &self.photos[i]).filter(|p| {
                if kind=="folder" { p.in_album(&self.album) }
                else {self.work.matches(p,&self.favorites) && self.matches_query(p,&terms)}
            }).map(|p|p.id.clone()).collect()
        } else {self.filtered.iter().map(|&i|self.photos[i].id.clone()).collect()};
        if ids.is_empty(){self.say("没有可导出的照片或视频");return;}
        self.work_open("导出");
        if self.dialog.kind=="导出" {
            if self.scope_album().is_some(){self.dialog.choice="整本相册，不受临时筛选影响".into();}
            self.dialog.ids=ids;
        }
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
                self.work.book_covers.clear();
                for p in &self.photos {
                    for name in arr(&p.notes["albums"]).iter().map(st) {
                        self.work.choices.insert(name.clone());
                        if !self.docs.contains(&p.id) {
                            self.work.book_covers.entry(name.clone()).or_insert_with(||p.id.clone());
                        }
                        *self.work.counts.entry(name).or_default() += 1;
                    }
                    self.work.tags.extend(arr(&p.notes["tags"]).iter().map(st));
                }
                self.work.task_running = flag(&v["task"]["running"]);
                self.work.running = flag(&v["job"]["running"]) || self.work.task_running;
                if self.work.running && flag(&v["job"]["automatic"]) && flag(&v["job"]["running"]) {
                    self.work.auto_running=true;
                }
                self.work.ocr_indexed=v["stats"].as_object()
                    .is_some_and(|rows|rows.values().any(|row|row["ocr"].is_string()));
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
                if op=="export" && self.selecting && self.view.is_none() {
                    self.work.export_selection=self.dialog.ids.clone();
                }
                self.work.task_running = matches!(op.as_str(), "backup" | "export");
                self.work.photo_step = op;
                self.work.message = "正在处理，可继续浏览…".into();
                self.dialog = Default::default();
                self.say(if self.work.photo_step=="export" {"正在导出…"}else{"任务已开始，进度显示在图库上方"})
            }
            "status" => {
                let jt = &v["job"];
                let task = &v["task"];
                self.work.task_running = flag(&task["running"]);
                let running = flag(&jt["running"]) || self.work.task_running;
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
                if !flag(&task["running"]) && !self.work.export_selection.is_empty() {
                    let submitted=std::mem::take(&mut self.work.export_selection);
                    if task["running"]==false && !flag(&task["error"]) && task["message"].is_string()
                        && self.selecting && self.view.is_none() && self.dialog.kind.is_empty()
                        && same_selection(&self.selection,submitted.iter().map(String::as_str)) {
                        self.finish_selection();
                    }
                }
                if !running && std::mem::take(&mut self.work.auto_running) && self.work.photo_step!="export" {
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
                    if self.dialog.kind.is_empty() && (self.view.is_none() || self.work.photo_step=="export") {
                        self.dialog("任务结果");
                    }
                }
            }
            "folder" | "key" | "restore" | "offsite" | "identity" => {}
            "revoke" => {
                // Only retire a share link. Preserve unrelated task results.
                if self.work.message.starts_with("https://") {
                    self.work.message = SHARE_REVOKED.into();
                }
                if self.dialog.kind != "任务结果" {
                    self.say("临时分享已撤销");
                }
            }
            _ => {
                if op=="renameAlbum" {self.go(Albums);}
                if op == "smart"
                    && self.dialog.text.trim() == self.work.scope
                    && !self.work.scope.is_empty()
                {
                    self.go(Albums);
                }
                if op=="book" && (v.get("change").is_none() || v["change"]["token"].is_string()) {
                    if let Some(id)=self.dialog.ids.first(){self.arrival=Some((id.clone(),self.dialog.text.trim().to_owned(),self.dialog.ids.len(),Instant::now()));}
                }
                if (op=="edit" && v["change"]["token"].is_string() || op=="undo") && self.work.rule["album"].is_string(){
                    self.flights.previous=self.flights.tiles.clone();
                    self.flights.move_at=None;
                }
                let saved = self.layout.top;
                self.dialog = Default::default();
                self.work.keep_top = Some(saved);
                self.finish_selection();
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
                if u.button("收起").clicked() {
                    self.work.message.clear();
                }
            });
        }
        if self.mode == Albums && !self.selecting {
            let mut rename=None;
            let can_f2=self.dialog.kind.is_empty() && self.tour==0 && self.busy.is_empty()
                && !u.ctx().wants_keyboard_input() && !u.ctx().memory(|m|m.any_popup_open()) && crate::ui::shortcut(u.ctx(),Key::F2,Modifiers::NONE);
            let mut clicked = None;
            u.horizontal_wrapped(|u| {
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
                                let r=u.button(format!("{title}  ·  {count}")).on_hover_text("右键或 F2 改名 · 原件保留在原文件夹");
                                    if r.secondary_clicked() || can_f2 && r.hovered(){rename=Some(("book",title.clone()));}
                                    if r.clicked() {
                                        clicked = Some((title.clone(), json!({"album":title})));
                                }
                            }
                            if let Some(rules) = self.work.info["smart"].as_object() {
                                for (name, rule) in rules {
                                    let r=u.button(format!("智能 · {name}")).on_hover_text("右键或 F2 改名");
                                        if r.secondary_clicked() || can_f2 && r.hovered(){rename=Some(("smart",name.clone()));}
                                        if r.clicked() {
                                        clicked = Some((name.clone(), rule.clone()));
                                    }
                                }
                            }
                        });
                    });
            }
            u.weak("下方按原文件夹浏览。选照片后点「加入相册」，可加入多本相册。");
            if let Some((kind,key))=rename{if can_f2 {motion::key_hint(u.ctx(),"F2");}self.album_rename(kind,&key);}
            if let Some((t, r)) = clicked {
                self.work_scope(&t, r);
            }
        } else if !self.work.scope.is_empty() && self.scope_album().is_none() {
            u.horizontal_wrapped(|u| {
                let mode = st(&self.work.rule["mode"]);
                if mode=="查看分组" {
                    let back=self.work.origin.clone();
                    if crate::ui::back_button(u,&format!("返回{back}")).clicked(){
                        // Match navigation history. The async group response reads this filter.
                        let filter=self.work.filter;
                        self.work_open(&back);
                        if back=="重复与连拍" {self.work.filter=filter;}
                    }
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
                        self.focus_search(u.ctx());
                    }
                } else if mode == "日期修复" || mode == "日期待核对" {
                    // The label and filter share the same line box, including at fractional scales.
                    let font=TextStyle::Button.resolve(u.style());
                    let hint="缺少拍摄时间的照片可批量改日期，原件不变";
                    let label="微信 / QQ";
                    let ink=u.visuals().text_color();
                    let text=u.painter().layout_no_wrap(hint.into(),font.clone(),crate::ui::muted(u));
                    let filter=u.painter().layout_no_wrap(label.into(),font,ink);
                    let width=text.size().x+filter.size().x+44.;
                    let (r,_)=u.allocate_exact_size(vec2(width,34.),Sense::hover());
                    let button=Rect::from_min_size(r.right_top()-vec2(filter.size().x+28.,0.),vec2(filter.size().x+28.,r.height()));
                    let hit=u.interact(button,u.id().with("date chat filter"),Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                    let on=flag(&self.work.rule["chat"]);
                    hit.widget_info(||WidgetInfo::selected(WidgetType::SelectableLabel,u.is_enabled(),on,label));
                    let center=r.center().y;
                    let y=center-text.size().y*0.5;
                    u.painter().galley(pos2(r.left(),y),text,ink);
                    let fill=if on {accent(u).gamma_multiply(0.21)}else{u.style().interact(&hit).weak_bg_fill};
                    u.painter().rect_filled(button,12,fill);
                    u.painter().galley_with_override_text_color(pos2(button.left()+14.,y),filter,if on{accent(u)}else{ink});
                    if hit.clicked() {
                        self.work.rule["chat"] = json!(!flag(&self.work.rule["chat"]));
                        self.rebuild();
                    }
                } else {
                    if crate::ui::back_button(u,"返回我的相册").clicked(){self.go(Albums);}
                    if !self.selecting && u.button("导出结果").clicked() {
                        self.album_export();
                    }
                }

            });
            self.section_guide(u);
        }
    }

    fn work_edit(&mut self, field: &str, value: Value, remove: bool) {
        self.work_call(json!({"action":"edit","ids":self.dialog.ids,"field":field,"value":value,"remove":remove}));
    }
    fn editor_patch(&self)->Value {
        let mut patch=json!({});
        let e=&self.dialog.editor;
        let old=Editor::selection(self.dialog.ids.iter().filter_map(|id|self.index.get(id).map(|i|&self.photos[*i].notes)));
        if old.rating!=e.rating {patch["rating"]=json!(e.rating);}
        if old.reject!=e.reject {patch["reject"]=json!(e.reject);}
        if old.hide!=e.hide {patch["hide"]=json!(e.hide);}
        if old.category!=e.category {patch["category"]=json!(e.category);}
        if e.note_changed {patch["note"]=json!(self.dialog.extra.trim());}
        let mut add=e.add.clone();
        add.extend(self.dialog.text.split([',','，']).map(str::trim).filter(|s|!s.is_empty()).map(str::to_owned));
        let remove=e.remove.difference(&add).collect::<Vec<_>>();
        if !add.is_empty(){patch["tags"]=json!(add);}
        if !remove.is_empty(){patch["untag"]=json!(remove);}
        patch
    }
    fn inspector_body(&mut self,u:&mut Ui,dirty:bool) {
        let n=self.dialog.ids.len();
        let id=self.dialog.ids[0].clone();
        let width=u.available_width();
        let (r,_)=u.allocate_exact_size(vec2(width,(u.ctx().screen_rect().height()*0.205).clamp(88.,178.)),Sense::hover());
        thumb(u,&mut self.images,&id,r,None);
        if n==1 && self.view.is_none() && self.mode!=Albums && self.filtered.len()>1 {
            let pos=self.filtered.iter().position(|i|self.photos[*i].id==id);
            if let Some(j)=pos{
                for (x,t,d) in [(r.left()+24.,"向左",-1isize),(r.right()-24.,"向右",1)]{
                    let at=Rect::from_center_size(pos2(x,r.center().y),vec2(32.,36.));
                    let b=u.new_child(UiBuilder::new().id_salt(("flip",d)).max_rect(at)).put(at,Button::new("").fill(Color32::from_black_alpha(158)).corner_radius(16))
                        .on_hover_text(if dirty{"请先保存修改"}else{"切换照片"});
                    crate::icons::draw(u.painter(),at.center(),19.,Color32::WHITE,t);
                    if b.clicked() && !dirty {
                        let next=(j as isize+d).rem_euclid(self.filtered.len() as isize) as usize;
                        let key=self.photos[self.filtered[next]].id.clone();
                        self.selection.clear();self.selection.insert(key.clone());
                        self.dialog.ids=vec![key];self.dialog.text.clear();self.dialog.confirm=false;
                        self.init_editor();u.ctx().request_repaint();return;
                    }
                }
            }
        }
        let mut totals=std::collections::BTreeMap::<String,usize>::new();
        for key in &self.dialog.ids{
            if let Some(i)=self.index.get(key){
                for t in arr(&self.photos[*i].notes["tags"]){*totals.entry(st(t)).or_default()+=1;}
            }
        }
        let e=&mut self.dialog.editor;
        for tag in &e.add{totals.insert(tag.clone(),n);}
        u.horizontal_wrapped(|u|{
            for (tag,count) in &totals{
                if e.remove.contains(tag){continue;}
                let caption=if *count==n{format!("{tag}  ×")}else{format!("{tag} · {count}  ×")};
                if u.add(Button::new(RichText::new(caption).color(accent(u))).fill(accent(u).gamma_multiply(0.12)).truncate()).on_hover_text(format!("移除「{tag}」")).clicked(){
                    if !e.add.remove(tag){e.remove.insert(tag.clone());}
                }
            }
            let plus=u.add(Button::new("＋ 添加").frame(false));
            if plus.clicked(){e.show_tags=!e.show_tags;}
        });
        if e.show_tags || !self.dialog.text.is_empty(){
            let entry=u.add(TextEdit::singleline(&mut self.dialog.text).desired_width(f32::INFINITY).hint_text("输入标签，逗号分隔"));
            let end=self.dialog.text.rsplit([',','，']).next().unwrap_or("").trim().to_owned();
            let choices=self.work.tags.iter().filter(|s|s.starts_with(&end) && (totals.get(*s)!=Some(&n)||e.remove.contains(*s))).take(6).cloned().collect::<Vec<_>>();
            let mut accept=crate::ui::entered(&entry);
            u.horizontal_wrapped(|u|{
                for s in choices {
                    if u.add(Button::new(&s).truncate()).clicked(){
                        let split=self.dialog.text.rfind([',','，']).map_or(0,|i|i+self.dialog.text[i..].chars().next().unwrap().len_utf8());
                        self.dialog.text.truncate(split);self.dialog.text.push_str(&s);accept=true;
                    }
                }
            });
            if accept{
                for t in self.dialog.text.split([',','，']).map(str::trim).filter(|s|!s.is_empty()){
                    e.remove.remove(t);if totals.get(t)!=Some(&n){e.add.insert(t.into());}
                }
                self.dialog.text.clear();e.show_tags=false;
            }
        }
        let note=u.add(TextEdit::multiline(&mut self.dialog.extra).char_limit(1000).margin(Margin::symmetric(12,10))
            .desired_rows(3).desired_width(width-24.)
            .hint_text(if n>1{"批量备注 · 留空不修改"}else{"写下备注…"}));
        if note.changed(){e.note_changed=true;}
        if n>1 {
            if u.add(crate::ui::option_switch(&mut e.note_changed,"为所有选中项替换备注（空白将清除）",false)).changed() && !e.note_changed{self.dialog.extra.clear();}
        }
        u.horizontal(|u|{
            u.label(if e.rating.is_none() { "评分不同" } else { "评分" });
            u.with_layout(Layout::right_to_left(Align::Center),|u|{
                u.spacing_mut().item_spacing.x=1.;
                if u.add(Button::new(RichText::new("清除").size(13.).color(crate::ui::muted(u))).frame(false)).clicked(){e.rating=Some(0);}
                for i in (1..=5).rev(){
                    let on=e.rating.is_some_and(|v|v>=i);
                    let star=if on{"亮星"}else{"评分"};
                        if crate::icons::button(u,star,&format!("{i} 星"),vec2(30.,33.),22.,if on{accent(u)}else{crate::ui::muted(u)}).clicked(){e.rating=Some(i);}
                }
            });
        });
        u.horizontal(|u|{
            u.label("资料分类");
            u.with_layout(Layout::right_to_left(Align::Center),|u|{
                let value=match e.category.as_deref(){None=>"多种",Some("")=>"生活照片",Some(v)=>v};
                egui::ComboBox::from_id_salt("category").selected_text(value).show_ui(u,|u|{
                    // The reopened modal and its combo share the foreground order.
                    u.ctx().move_to_top(u.layer_id());
                    for t in ["自动","生活照片","截屏","表情","文档","票据","证件"]{
                        let v=if t=="生活照片"{""}else{t};
                        u.selectable_value(&mut e.category,Some(v.to_owned()),t);
                    }
                });
            });
        });
        u.add_space(6.);
        let tone=accent(u);
            u.horizontal_wrapped(|u|{
                let width=((u.available_width()-8.)/2.).floor().max(127.);
                for (key,label,off,state) in [
                    ("reject","待删","取消待删",e.reject),
                    ("hide","不进回忆","恢复回忆",e.hide)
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
                    if response.clicked(){if key=="reject"{e.reject=Some(!enabled);}else{e.hide=Some(!enabled);}}
                }
            });
    }
    pub(super) fn inspector(&mut self,c:&Context) {
        if self.dialog.ids.is_empty() || self.dialog.ids.iter().any(|id|!self.index.contains_key(id)){
            self.dialog=Default::default();self.say("所选项目已变化，请重新选择");return;
        }
        let screen=c.screen_rect();
        let w=(screen.width()*0.31).clamp(375.,450.).min(screen.width()-30.);
        let h=(screen.height()-82.).max(256.);
        let id=Id::new("annotation inspector");
        let alpha=motion::enter(c,id);
        let mut close=false;
        let mut discard=false;
        let area=Modal::default_area(id).anchor(Align2::RIGHT_TOP,vec2(-16.+(1.-alpha)*40.,55.)).constrain(false);
        let frame=Frame::window(&c.style()).corner_radius(22).inner_margin(20);
        let busy=!self.busy.is_empty();
        let outcome=Modal::new(id).area(area).frame(frame).backdrop_color(Color32::from_black_alpha((32.*alpha) as u8)).show(c,|u|crate::frost::lined(u,20.,21,|u|{
            u.multiply_opacity(alpha);
            let width=w-42.;
            u.set_width(width);
            u.spacing_mut().item_spacing=vec2(7.,12.);
            u.spacing_mut().button_padding=vec2(10.,6.);
            u.horizontal(|u|{
                u.label(RichText::new("标签与备注").size(20.).strong());
                u.with_layout(Layout::right_to_left(Align::Center),|u|{
                    if u.add_enabled_ui(!busy,|u|crate::icons::close(u,"关闭",32.)).inner.clicked(){close=true;}
                });
            });
            let dirty=self.editor_patch()!=json!({});
            let space=(h-142.).max(100.);
            u.add_enabled_ui(!busy,|u|{
                ScrollArea::vertical().id_salt("inspect fields").min_scrolled_height(space).max_height(space).auto_shrink([false,false]).show(u,|u|{
                    u.set_width(width-10.);
                    self.inspector_body(u,dirty);
                });
            });
            let patch=self.editor_patch();
            let changed=patch!=json!({});
            u.horizontal(|u|{
                let status=&self.dialog.editor.status;
                let mut message=format!("已选 {} 项",self.dialog.ids.len());
                if !status.is_empty() && (!changed||status.starts_with("未保存")){message=status.clone();}
                if self.dialog.confirm && changed {
                    if u.add_enabled(!busy,Button::new("放弃修改")).clicked(){discard=true;close=true;}
                    if u.button("继续编辑").clicked(){self.dialog.confirm=false;}
                }else{
                    let label=if status.starts_with("未保存"){RichText::new(&message).color(crate::panels::warning_color(u))}else{RichText::new(&message).color(crate::ui::muted(u))};
                    u.add_sized([width-100.,35.],Label::new(label).truncate().halign(Align::Min)).on_hover_text(message);
                }
                u.with_layout(Layout::right_to_left(Align::Center),|u|{
                    if u.add_enabled(changed&&!busy,primary(u,if busy{"保存中"}else{"保存"},false).min_size(vec2(76.,36.))).clicked(){
                        self.dialog.confirm=false;self.work_edit("annotation",patch,false);
                    }
                });
            });
        }));
        if !busy && (close||outcome.should_close()){
            if self.editor_patch()!=json!({}) && !discard{
                self.dialog.confirm=true;
            }else{self.dialog=Default::default();}
        }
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

    // Folder keys are independent of aliases and of user-created albums with the same name.
    pub(super) fn picker_empty(&self)->bool{self.work.choices.is_empty() && self.albums.is_empty()}
    pub(super) fn picker_targets(&self)->Vec<(String,bool)>{
        let mut keys:Vec<_>=self.albums.keys().map(|s|s.as_str()).collect();
        keys.sort_by_key(|path|(!path.ends_with("/DCIM/Camera"),!path.contains("/DCIM/MyAlbums/"),self.album_alias(path)));
        self.work.choices.iter().map(|s|(s.clone(),false)).chain(keys.into_iter().map(|s|(s.to_owned(),true))).collect()
    }
    pub(super) fn choose_book(&mut self,key:String,folder:bool){
        self.dialog.text=if folder{self.album_alias(&key).into()}else{key.clone()};
        self.dialog.album_key=folder.then_some(key);
    }
    fn book_picker(&mut self,u:&mut Ui){
        let targets=self.picker_targets();
        if targets.is_empty(){
            u.weak("输入名称即可新建普通相册并加入所选照片。");
            return;
        }
        let w=u.available_width();
        let columns=if w>=444.{2}else{1};
        let width=((w-12.-(columns-1) as f32*8.)/columns as f32).floor();
        let rows=targets.len().div_ceil(columns);
        let visible_rows=(((u.ctx().screen_rect().height()-414.)/66.).floor() as usize).clamp(1,3);
        let mut selected=None;
        u.label("已有相册");
        u.scope(|u|{
            u.spacing_mut().item_spacing=vec2(8.,6.);
            ScrollArea::vertical().id_salt(("book-picker",self.tour!=0))
                .max_height((visible_rows*66-6) as f32)
                .show_rows(u,60.,rows,|u,range|{
                let mut names=targets.iter().skip(range.start*columns);
                for _ in range{
                    u.horizontal(|u|{
                        for (key,folder) in names.by_ref().take(columns){
                            let name=if *folder{self.album_alias(key).to_owned()}else{key.clone()};
                            let chosen=if *folder{self.dialog.album_key.as_ref()==Some(key)}else{self.dialog.album_key.is_none()&&self.dialog.text==name};
                            let (cell,hit)=u.allocate_exact_size(vec2(width,60.),Sense::click());
                            hit.widget_info(||WidgetInfo::selected(WidgetType::SelectableLabel,u.is_enabled(),chosen,&name));
                            let ink=u.visuals().text_color();
                            let tint=accent(u);
                            let muted=crate::ui::muted(u);
                            let bg=if chosen{tint.gamma_multiply(0.17)}else{
                                ink.gamma_multiply(if hit.hovered()||hit.has_focus(){0.115}else{0.055})};
                            u.painter().rect_filled(cell,14,bg);
                            let art=Rect::from_min_size(cell.min+vec2(8.,8.),Vec2::splat(44.));
                            let cover=if *folder {
                                self.flights.covers.get(key).filter(|id|self.index.get(*id).is_some_and(|&i|self.photos[i].in_album(key))&&!self.docs.contains(*id))
                                    .or_else(||self.albums[key].iter().map(|&i|&self.photos[i].id).find(|id|!self.docs.contains(*id)))
                            }else{self.work.book_covers.get(key)};
                            if let Some(id)=cover
                                .filter(|id|self.index.contains_key(*id)&&!self.docs.contains(*id)){
                                thumb(u,&mut self.images,id,art,None);
                            }else{
                                u.painter().rect_filled(art,10,ink.gamma_multiply(0.06));
                                crate::icons::draw(u.painter(),art.center(),21.,muted,"我的相册");
                            }
                            let text=Rect::from_min_max(cell.min+vec2(63.,9.),cell.max-vec2(28.,7.));
                            let mut job=egui::text::LayoutJob::simple_singleline(name.clone(),FontId::proportional(15.),ink);
                            job.wrap=egui::text::TextWrapping::truncate_at_width(text.width().max(8.));
                            let title=u.painter().layout_job(job);
                            u.painter().galley(text.min,title,ink);
                            let count=if *folder{self.albums[key].len()}else{self.work.counts.get(key).copied().unwrap_or_default()};
                            let quantity=if *folder{format!("{count} 项   文件夹")}else if count==0{"空相册".into()}else{format!("{count} 项   普通相册")};
                            u.painter().text(text.left_bottom(),Align2::LEFT_BOTTOM,quantity,FontId::proportional(13.),muted);
                            if chosen{
                                crate::icons::draw(u.painter(),cell.right_center()-vec2(17.,0.),16.,tint,"完成");
                            }
                            if self.tour==50 && u.ctx().input(|i|i.pointer.primary_clicked()
                                &&i.pointer.interact_pos().is_some_and(|p|cell.intersect(u.clip_rect()).contains(p))){
                                self.guide_book=Some((key.clone(),*folder));
                            }
                            if hit.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(key).clicked(){
                                selected=Some((key.clone(),*folder));
                            }
                        }
                    });
                }
            });
        });
        if let Some((key,folder))=selected {self.choose_book(key,folder);}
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
                    self.selection_preview(u,&format!("已选 {count} 项"));
                    self.book_picker(u);
                }
                if let Some(key)=self.dialog.album_key.clone(){
                    let member=|id:&String| self.index.get(id).map(|&i|&self.photos[i]);
                    let add=self.dialog.ids.iter().filter_map(member).filter(|p|!p.in_album(&key)).count();
                    let remove=self.dialog.ids.iter().filter_map(member).any(|p|p.linked_albums().any(|n|n==key));
                    u.horizontal(|u|{
                        if u.button("新建相册").clicked(){ self.dialog.album_key=None; self.dialog.text.clear(); }
                        u.add(Label::new(RichText::new(&key).weak()).truncate()).on_hover_text(&key);
                    });
                    u.horizontal(|u|{
                        if u.add_enabled(add>0,primary(u,if add>0{"加入相册"}else{"已在相册中"},false)).clicked(){
                            self.work_edit("folderAlbums",json!([key]),false);
                        }
                        if remove && u.button("移出手动加入的照片").clicked(){
                            self.work_edit("folderAlbums",json!([key]),true);
                        }
                    });
                    u.weak("仅在电脑相册中展示，原文件不移动。");
                    return;
                }
                let hint=if k!="加入相册"{"相册名称"}else if self.work.choices.is_empty()&&self.albums.is_empty(){"新相册名称"}else{"选择已有相册，或输入新名称"};
                let submit=input(u, &mut self.dialog.text,hint);
                let name = self.dialog.text.trim().to_owned();
                let new = k == "新建相册";
                u.horizontal(|u| {
                    if u.add_enabled(
                        !name.is_empty(),
                        primary(u,if new { "新建相册" } else { "加入相册" },false),
                    )
                    .clicked() || submit && !name.is_empty()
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
                    if !new && self.work.choices.contains(&name) && self.dialog.ids.iter().any(|id|
                        self.index.get(id).is_some_and(|&i|arr(&self.photos[i].notes["albums"]).iter().any(|v|v.as_str()==Some(name.as_str()))))
                        && u.button("从这本移出").clicked()
                    {
                        self.work_edit("albums", json!([name]), true);
                    }
                });
                u.weak("原件保留在原位置。");
            }
            "改日期" => {
                if count == 1 {
                    let p = &self.photos[self.index[&self.dialog.ids[0]]];
                    u.label(format!("{}  ·  {}", p.date, p.source));
                }
                self.selection_preview(u,&format!("修改 {count} 项的日期，保留各自时分秒。原件不变。"));
                let submit=input(u, &mut self.dialog.text, "年-月-日，例如 2026-05-15");
                let valid=valid_iso_day(&self.dialog.text);
                u.horizontal_wrapped(|u| {
                    if u.add_enabled(valid, primary(u,"保存日期",false))
                        .clicked() || submit && valid
                    {
                        self.work_edit("date", json!(self.dialog.text), false);
                    }
                    if u.button("恢复自动日期").clicked() {
                        self.work_edit("date", json!(""), false);
                    }
                    if !valid && !self.dialog.text.trim().is_empty() {
                        u.colored_label(crate::panels::warning_color(u),"日期无效，请按 2026-05-15 填写");
                    }
                });
            }
            "保存智能相册" => {
                u.spacing_mut().item_spacing=vec2(12.,14.);
                let field=|u:&mut Ui,label:&str,value:&mut String,hint:&str|{
                    u.horizontal(|u|{
                        u.add_sized([76.,34.],Label::new(label).halign(Align::Min));
                        input(u,value,hint)
                    }).inner
                };
                let submit=field(u,"相册名称",&mut self.dialog.text,"例如 最近收藏");
                let submit=field(u,"搜索条件",&mut self.dialog.extra,"例如 近30天 已收藏") || submit;
                u.horizontal(|u| {
                    let width=(u.available_width()-u.spacing().item_spacing.x)*0.5;
                    let dropdown=|key:&str|ComboBox::from_id_salt(key).width(width).truncate()
                        .icon(|u,r,v,open,_|{
                            let m=r.center();
                            let dy=if open {-2.4}else{2.4};
                            u.painter().add(Shape::line(vec![m+vec2(-5.,-dy),m+vec2(0.,dy),m+vec2(5.,-dy)],Stroke::new(1.65_f32,v.fg_stroke.color)));
                        });
                    dropdown("book_tag").selected_text(if self.dialog.choice.is_empty(){"全部标签"}else{&self.dialog.choice})
                        .show_ui(u,|u|{
                            u.selectable_value(&mut self.dialog.choice,String::new(),"全部标签");
                            for tag in &self.work.tags {u.selectable_value(&mut self.dialog.choice,tag.clone(),tag);}
                        });
                    dropdown("book_rating").selected_text(ratings()[self.dialog.option])
                        .show_ui(u,|u|{
                            for (i,s) in ratings().iter().enumerate(){u.selectable_value(&mut self.dialog.option,i,*s);}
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
                if exists {u.colored_label(crate::ui::muted(u),"已有同名相册，保存将更新它的规则");}
                u.horizontal(|u|u.with_layout(Layout::right_to_left(Align::Center),|u|{
                    if u.add_enabled(!title.is_empty(),primary(u,if exists{"更新规则"}else{"保存"},false).min_size(vec2(72.,35.))).clicked()
                        || submit && !title.is_empty() && !exists {
                        self.work_call(json!({"action":"smart","title":title,"filter":f}));
                    }
                    if u.button("取消").clicked(){self.dialog=Default::default();}
                    if exists {
                        if u.add(primary(u,"移除智能相册",true)).clicked(){
                            self.work_call(json!({"action":"smart","title":title,"remove":true}));
                        }
                    }else{
                        u.with_layout(Layout::left_to_right(Align::Center),|u|{
                            u.label(RichText::new("符合条件的照片会自动加入").size(13.).color(crate::ui::muted(u)));
                        });
                    }
                }));
            }
            "导出" => {
                let modes = ["去定位", "微信", "证件", "原图"];
                self.selection_preview(u,&format!("{count} 项   {}",if self.dialog.choice.is_empty(){"导出到本机 ZIP 文件"}else{&self.dialog.choice}));
                let videos=self.dialog.ids.iter().any(|id|self.index.get(id).is_some_and(|&i|self.photos[i].video));
                if videos {
                    u.label("包含视频，仅支持原图导出。");
                    self.dialog.option=3;
                } else if let Some(i) = crate::ui::segments(u, &modes, self.dialog.option) {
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
                u.add(crate::ui::option_switch(&mut self.dialog.confirm,"生成 10 分钟局域网 / Tailscale 下载链接",false));
                if self.dialog.confirm {
                    u.weak("仅供可访问该网络且信任本机证书的设备。勿忽略证书警告。");
                }
                u.add_space(6.);
                u.horizontal_wrapped(|u|{
                    let size=vec2(((u.available_width()-21.)/3.).floor().max(126.),40.);
                    let ready=self.busy.is_empty() && !self.work.task_running && count>0 && (mode!="证件" || !self.dialog.text.trim().is_empty() && self.dialog.text.chars().count()<=60);
                    let label=if self.work.task_running {"任务进行中"}else if videos{"导出原件 ZIP"}else{"导出 ZIP"};
                    if u.add_enabled_ui(ready,|u|u.add_sized(size,primary(u,label,false))).inner.clicked(){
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

                for (icon,label,hint,action) in [
                    ("U盘","备份到登记的 U 盘","原件保持原格式，已同步的整理记录加密保存","backup"),
                    ("疑似证件","生成加密异地副本","请另选存储介质","offsite"),
                    ("恢复","恢复至新目录","保留当前图库","restore"),
                ] {
                    let before=u.next_widget_position();
                    let blocked = crate::panels::backup_blocked(&self.backup).filter(|_|action=="backup");
                    if let Some(reason)=blocked {
                        u.add_enabled_ui(false, |u|crate::panels::task_row(u,icon,reason,hint));
                    } else if crate::panels::task_row(u,icon,label,hint) {
                        self.work_call(json!({"action":action}));
                    }
                    if self.tour==42 && action=="restore" {
                        u.painter().rect_stroke(Rect::from_min_size(before,vec2(u.available_width(),46.)),14,Stroke::new(2_f32,accent(u)),StrokeKind::Inside);
                    }
                }
                crate::panels::disclose(u,"恢复密钥与配对身份",|u|{
                    prose(u,"请先另存恢复密钥，与备份盘分开保管。手机标记需先通过无线导入或数据线同步。");
                    u.horizontal_wrapped(|u|{
                        for (label,cmd) in [("另存恢复密钥","key"),("另存签名和配对身份","identity")] {
                            if u.button(label).clicked(){self.work_call(json!({"action":cmd}));}
                        }
                    });
                });
            }
            "索引与组件" => {
                let info=&self.work.info;
                if info.is_null(){u.spinner();return;}
                u.label(concat!("时光相册  ",env!("CARGO_PKG_VERSION")));
                u.columns(2,|cols|{
                    for (col,(label,k)) in cols.iter_mut().zip([("已登记","indexed"),("已校验","hashed")]){
                        crate::panels::stat_card(col,label,&n(&info[k]).to_string(),false);
                    }
                });
                let missing=arr(&info["missing"]);
                if missing.is_empty() {
                    u.label("离线组件正常").on_hover_text(format!("已检查 {} 个模型及数据文件",n(&info["models"])));
                } else {
                    u.colored_label(u.visuals().warn_fg_color,"以下组件缺失或大小不符");
                    for x in missing {u.label(st(x));}
                }
                crate::panels::disclose(u,"查看索引说明",|u|{
                    prose(u,"文件详情中，「文件」可查永久 ID，「操作」可查校验值。");
                });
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
                if !s.is_empty() && s != SHARE_REVOKED && u.button("复制结果").clicked() {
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
                let enter=u.horizontal_top(|u|{
                    u.spacing_mut().item_spacing.x=14.;
                    let w=(u.available_width()-14.)*0.5;
                    let mut field=|name:&str,text:&mut String,hint:&str|{
                        u.allocate_ui_with_layout(vec2(w,58.),Layout::top_down(Align::Min),|u|{
                            u.set_width(w);
                            u.label(name);
                            input(u,text,hint)
                        }).inner
                    };
                    let start=field("开始日期",&mut self.dialog.text,"例如 2026-01-01");
                    let end=field("结束日期",&mut self.dialog.extra,"例如 2026-01-31");
                    start || end
                }).inner;
                let start=self.dialog.text.trim();
                let end=self.dialog.extra.trim();
                let error=memory_range_error(start,end);
                let message=u.allocate_exact_size(vec2(u.available_width(),24.),Sense::hover()).0;
                let (apply,reset)=u.horizontal(|u|{
                    let reset=u.button("恢复全部隐藏人物和时间段").clicked();
                    let apply=u.with_layout(Layout::right_to_left(Align::Center),|u|{
                        u.add(primary(u,"排除时间段",false).min_size(vec2(108.,36.))).clicked()
                    }).inner;
                    (apply || enter,reset)
                }).inner;
                if apply {self.dialog.confirm=true;}
                let problem=error.filter(|_|self.dialog.confirm);
                let color=if problem.is_some(){crate::panels::warning_color(u)}else{crate::ui::muted(u)};
                u.painter().text(message.left_center(),Align2::LEFT_CENTER,problem.unwrap_or("排除范围包含开始和结束当天"),FontId::proportional(14.),color);
                if reset {
                    self.work_call(json!({"action":"preferences","reset":true}));
                }else if apply && error.is_none(){
                    self.work_call(json!({"action":"preferences","start":start,"end":end}));
                }
            }
            _ => {}
        }
    }

    fn section_guide(&mut self, u: &mut Ui) {
        let tips = match self.work.rule["mode"].as_str().unwrap_or("") {
            "资料库" => [("自动归类", "根据文件夹、文件名和证件标记，自动找出截屏、表情、票据和文档。点分类可筛选。"),
                ("搜索图中文字", "点「识别图片文字」后再点「搜索文字」。识别在电脑完成，跳过受保护的证件。"),
                ("修正分类", "点右上角的四角勾选中照片，在「更多 → 标签与备注」里改分类。资料会保留在图库，不参加回忆和幻灯片。")],
            "重复与连拍" => [("看看分组", "同一文件夹里相隔不超过 5 秒的实拍照片归入连拍。相同文件和相近画面分开列出。"),
                ("决定留哪张", "优先推荐已收藏、清晰、拍摄信息完整的照片。点缩略图可改选，或点「并排比较」检查细节。"),
                ("确认后清理", "仅重复组可清理。确认后合并收藏、相册和标签，其余照片进电脑回收站。点「撤销」可恢复。")],
            "日期修复" => [("找到待核对的照片", "自动列出缺少拍摄时间、目前用文件名或修改时间排序的照片。点「微信 / QQ」缩小范围。"),
                ("一次改多张", "点右上角的四角勾选中同一天的照片，再点「更多 → 改日期」。每张照片原来的时分秒会保留。"),
                ("核对和撤销", "在大图详情核对日期来源。只修改相册显示的日期，原文件不变。需要时点「撤销」。")],
            "精选回忆" => [("自动发现活动", "按拍摄时间分组，间隔超过 4 小时另起一组。至少 5 张才推荐，地点变化会显示在标题里。"),
                ("看看精选", "滚轮上下换组，左右键换片。每组精选最多 12 张，优先选收藏、有人脸或清晰的照片。"),
                ("保存或隐藏", "点「精选成册」或「整组成册」。在「回忆设置」输入起止日期可排除这段时间，首尾两天都算。")],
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
        if self.page_visible("使用教程") && crate::ui::header_tool(u,"使用教程",if self.work.tip>0 {"收起教程"} else {"使用教程"}).clicked(){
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
            u.label(RichText::new(title).font(crate::ui::heading(23.)));
            if !self.work.groups.is_null(){u.weak(format!("{total} 组"));}
            u.with_layout(Layout::right_to_left(Align::Center),|u|{
                self.section_help(u);
                if events && crate::ui::header_tool(u,"相册管理","回忆设置").clicked(){self.work_open("回忆设置");}
                if u.add_enabled_ui(!waiting && !self.work.running,|u|crate::ui::header_tool(u,"刷新","刷新")).inner.clicked(){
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
        let h=if events {
            // A dedicated deck viewport, independent of thumbnail column count.
            (u.available_height()-116.).clamp(225.,593.).min(w*0.86)
        }else{(size*0.81).round().min(138.)};
        let count=self.work.visible.len();
        if events {
            let viewport=u.available_rect_before_wrap();
            let key=u.id().with("collection pager");
            let pass=u.ctx().cumulative_pass_nr();
            let mut page=u.ctx().data(|d|d.get_temp::<MemoryPager>(key)).unwrap_or_default();
            let now=u.input(|i|i.time);
            page.index=page.index.min(count-1);
            if page.pass+1<pass || page.old>=count {page.old=page.index;page.offset=0.;page.drag_start=None;}
            page.pass=pass;
            if let Some(id)=self.return_id.take(){
                if let Some(j)=self.work.visible.iter().position(|&i|arr(&self.work.groups[i]["picks"]).iter().any(|v|v.as_str()==Some(&id))){
                    page.index=j;page.old=j;page.offset=0.;
                }
            }
            let can=self.tour==0&&self.dialog.kind.is_empty()&&!u.ctx().memory(|m|m.any_popup_open());
            let mut step=0;
            if can {
                let (wheel,drag_step,key_step)=u.input(|i|{
                    let here=i.pointer.hover_pos().is_some_and(|p|viewport.contains(p));
                    let drag=page.drag_step(i.pointer.interact_pos(),i.pointer.primary_pressed(),
                        i.pointer.primary_down(),i.pointer.primary_released(),viewport);
                    (if here{i.raw_scroll_delta.y}else{0.},drag,
                     if i.key_pressed(Key::PageDown)||i.key_pressed(Key::ArrowDown){1}else if i.key_pressed(Key::PageUp)||i.key_pressed(Key::ArrowUp){-1}else{0})
                });
                step=page.wheel_step(now,wheel);
                if key_step!=0 {step=key_step;}
                if drag_step!=0 {step=drag_step;}
            }else{page.drag_start=None;}
            let nav=Rect::from_min_size(viewport.right_top()-vec2(155.,0.),vec2(155.,32.));
            let mut bar=u.new_child(UiBuilder::new().max_rect(nav).layout(Layout::right_to_left(Align::Center)));
            if bar.add_enabled_ui(page.index+1<count,|u|crate::icons::button(u,"下箭头","下一组  Page Down",Vec2::splat(30.),17.,u.visuals().text_color())).inner.clicked(){step=1;}
            bar.label(format!("{} / {}",page.index+1,count));
            if bar.add_enabled_ui(page.index>0,|u|crate::icons::button(u,"上箭头","上一组  Page Up",Vec2::splat(30.),17.,u.visuals().text_color())).inner.clicked(){step=-1;}
            let next=(page.index as i32+step).clamp(0,count as i32-1) as usize;
            if next!=page.index && (page.old==page.index||now-page.start>0.18) {
                page.old=page.index;page.index=next;page.start=now;page.offset=if motion::enabled(){step as f32}else{0.};
            }
            let t=((now-page.start)/0.285).clamp(0.,1.) as f32;
            if t>=1.||page.offset==0. {page.old=page.index;page.offset=0.;}
            let dy=page.offset*viewport.height();
            let shift=dy*(1.-t*t*(3.-2.*t));
            let h=(viewport.height()-91.).max(94.);
            for (j,y,old) in [(page.old,shift-dy,true),(page.index,shift,false)] {
                if old&&page.old==page.index{continue}
                let i=self.work.visible[j];
                let g=self.work.groups[i].clone();
                let mut body=u.new_child(UiBuilder::new().id_salt(("collection",i)).max_rect(viewport.translate(vec2(0.,y))));
                body.set_clip_rect(viewport.intersect(u.clip_rect()));
                body.spacing_mut().item_spacing=vec2(9.,5.);
                if page.old!=page.index {body.disable();body.set_opacity(1.);u.ctx().request_repaint();}
                self.group_row(&mut body,i,&g,true,cols,size,h);
                if !self.work.grouped(){break;}
            }
            self.layout.top=page.index as f32*viewport.height();
            u.ctx().data_mut(|d|d.insert_temp(key,page));
            return;
        }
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
        let pages=if events {1} else {show.len().div_ceil(cols)};
        let heading=if events {st(&g["name"])}else{
            let date=self.index.get(&st(&ids[0])).map(|j|self.photos[*j].date.get(..10).unwrap_or("")).unwrap_or("");
            format!("{}  ·  {}",st(&g["type"]),date)
        };
        u.horizontal(|u|{
            let width=(u.available_width()-if events {325.}else if pages>1 {275.}else{155.}).max(32.);
            let galley=u.painter().layout_no_wrap(heading.clone(),FontId::proportional(18.),u.visuals().text_color());
            let (rect,response)=u.allocate_exact_size(vec2(galley.size().x.min(width),32.),Sense::hover());
            let painter=u.painter().with_clip_rect(rect.intersect(u.clip_rect()));
            painter.galley(rect.left_center()-vec2(0.,galley.size().y/2.),galley,u.visuals().text_color());
            response.on_hover_text(&heading);
            u.weak(if events{format!("精选 {} / {} 张",show.len(),ids.len())}else{format!("{} 张",ids.len())});
            if pages>1 {
                u.with_layout(Layout::right_to_left(Align::Center),|u|{
                    if u.add_enabled_ui(page+1<pages,|u|crate::icons::button(u,"向右","下一页",Vec2::splat(32.),16.,u.visuals().text_color())).inner.clicked(){page+=1;}
                    u.small(format!("{} / {pages}",page+1));
                    if u.add_enabled_ui(page>0,|u|crate::icons::button(u,"向左","上一页",Vec2::splat(32.),16.,u.visuals().text_color())).inner.clicked(){page-=1;}
                });
            }
        });
        if pages>1 {self.work.pages.insert(i,page);}
        if events {
            let key=u.id().with(("memory cards",i,show[0].as_str()));
            let sense=Sense::click_and_drag();
            let (area,hit)=u.allocate_exact_size(vec2(u.available_width(),h),sense);
            let width=((h-38.)/1.34).clamp(40.,490.).min(area.width()*0.46);
            let mid=area.center()+vec2(0.,-11.);
            let count=show.len();
            let mut turn=u.ctx().data(|d|d.get_temp::<MemoryTurn>(key))
                .unwrap_or(MemoryTurn{direction:1,..Default::default()});
            turn.front=turn.front.min(count-1);
            let now=u.input(|i|i.time);
            let (mut x,mut y)=turn.frame(now,count);
            let mut go=if count>1 && u.is_enabled() && self.tour==0 && self.dialog.kind.is_empty()
            && self.view.is_none() && !u.ctx().wants_keyboard_input() && !u.ctx().memory(|m|m.any_popup_open()){
            u.input_mut(|input|{
                if input.consume_key(Modifiers::NONE,Key::ArrowRight){1}
                else if input.consume_key(Modifiers::NONE,Key::ArrowLeft){-1}else{0}
            })
        }else{0};
            let mut painter=u.painter_at(area);
            painter.set_fade_to_color(None);
            let arrows=if count>1 {Some([-1,1].map(|d|{
                let center=mid+vec2(d as f32*(width*0.59+31.),0.);
                let rect=Rect::from_center_size(center,Vec2::splat(38.));
                let btn=u.interact(rect,key.with(d),Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                if btn.clicked(){go=d;}
                (center,btn.hovered(),if d<0 {"向左"}else{"向右"})
            }))}else{None};
            if hit.dragged() && !turn.playing {
                let dx=u.input(|i|i.pointer.interact_pos().zip(i.pointer.press_origin()).map_or(0.,|(p,o)|if (p.x-o.x).abs()>(p.y-o.y).abs(){p.x-o.x}else{0.}));
                if dx.abs()>1. {turn.direction=if dx<0.{1}else{-1};}
                turn.progress=(dx.abs()/(1.09*width)).min(1.);
                x=turn.progress;
            }
            if hit.drag_stopped() && !turn.playing {
                if turn.progress>=0.14 {go=turn.direction;}
                else {turn.returning=true;turn.playing=true;turn.start=now;}
            }
            if go!=0 {
                if turn.playing && !turn.returning {turn.front=turn.index(1,count);}
                turn.direction=go;turn.returning=false;turn.playing=true;turn.start=now;
                x=turn.progress;y=0.;
            }
            if turn.playing && !motion::enabled(){(x,y)=turn.frame(now+1.,count);}
            if turn.playing {u.ctx().request_repaint();}
            u.ctx().data_mut(|d|d.insert_temp(key,turn));
            // Move the front print out, lower it behind the other prints, then
            // bring it back into the stack. Change the image only once hidden.
            let depth_count=count.min(3);
            let mut order=[2usize,1,0];
            if x>0.83 {order.rotate_right(1);}
            for depth in order.into_iter().filter(|&d|d<depth_count) {
                let id=st(&show[turn.index(depth,count)]);
                let z=if depth==0{(depth_count-1) as f32*y}else{depth as f32-x};
                let travel=if depth==0{-(turn.direction as f32)*x*(1.-y)}else{0.};
                // Leave room for the rotated outer corners and their shadow.
                let excursion=(1.09*width).min((area.width()*0.5-width*0.63-5.).max(0.));
                let center=mid+vec2(excursion*travel+width*0.03*z,-width*0.051*z);
                let card=Rect::from_center_size(center,vec2(width,width*1.021)*(1.-0.055*z));
                let angle=(4.*z+14.*travel).to_radians();
                let rot=emath::Rot2::from_angle(angle);
                let radius=(width*0.062).clamp(9.,28.);
                for (dy,spread,alpha) in [(8.,6.,12),(5.,2.,21)] {
                    print_shape(&painter,card.expand(spread).translate(vec2(0.,dy)),radius+spread,rot,Color32::from_black_alpha(alpha),None);
                }
                print_shape(&painter,card,radius,rot,Color32::from_gray(241),None);
                let inset=(width*0.015).clamp(3.,6.);
                let inner=card.shrink(inset);
                if self.images.masked(&id) {
                    print_shape(&painter,inner,radius-inset,rot,Color32::from_rgb(48,63,65),None);
                    if depth==0 && x<0.01 {crate::ui::document_mask(u,inner.shrink(5.));}
                } else if let Some((texture,dim))=self.images.image(self.images.resource("/thumb/",&id)) {
                    let uv=Rect::from_center_size(pos2(0.5,0.5),inner.size()/dim/(inner.size()/dim).max_elem());
                    print_shape(&painter,inner,radius-inset,rot,Color32::WHITE,Some((texture,uv)));
                }
            }
            for (center,over,symbol) in arrows.into_iter().flatten() {
                if x<0.02 {
                    painter.circle_filled(center,18.,accent(u).gamma_multiply(if over{0.23}else{0.09}));
                    crate::icons::draw(&painter,center,20.,accent(u),symbol);
                }
            }
            if hit.clicked() && !turn.playing && hit.interact_pointer_pos().is_some_and(|p|
                Rect::from_center_size(mid,vec2(width,width*1.021)).contains(p)) {
                self.open_group_photos(show,Some(&st(&show[turn.front])));return;
            }
            let shown=if x>0.83 {turn.index(1,count)}else{turn.front};
            painter.text(area.center_bottom()-vec2(0.,3.),Align2::CENTER_BOTTOM,
                if count>1{format!("↑ ↓ 换组      ← → 换片      {} / {count}",shown+1)}else{"点击查看大图".to_owned()},FontId::proportional(14.),crate::ui::muted(u));
        }else{
        let burst=g["type"]=="连续拍摄";
        let fan=Id::new(("burst open",show[0].as_str(),page));
        let expanded=!burst || u.ctx().data(|d|d.get_temp::<bool>(fan).unwrap_or(false));
        let spread=motion::value(u.ctx(),fan.with("spread"),expanded as u8 as f32,0.46);
        u.horizontal(|u|{
            let left=u.cursor().left();
            for (x,key) in show.iter().skip(page*cols).take(cols).enumerate(){
                let id=st(key);
                let (dest,_)=u.allocate_exact_size(vec2(size,h),Sense::hover());
                let count=cols.min(show.len()-page*cols);
                let axis=(x as f32-(count-1) as f32*0.5)/(count as f32*0.5).max(1.);
                let r=if burst {
                    let pile=Rect::from_center_size(pos2(left+(size+10.)*count as f32*0.5+axis*12.,dest.center().y),dest.size()*0.9);
                    let spread_tile=Rect::from_center_size(dest.center()+vec2(0.,axis*axis*7.-3.),dest.size()*(1.-axis.abs()*0.085));
                    flights::blend(pile,spread_tile,spread)
                }else{dest};
                let b=u.interact(r,fan.with(x),Sense::click());
                if burst && !self.images.masked(&id){
                    let rot=emath::Rot2::from_angle(axis*lerp(0.16..=0.068,spread));
                    let p=u.painter();
                    print_shape(p,r.translate(vec2(0.,2.)).expand(1.),12.,rot,Color32::from_black_alpha(52),None);
                    if let Some((texture,dim))=self.images.image(self.images.resource("/thumb/",&id)){
                        let uv=Rect::from_center_size(pos2(0.5,0.5),r.size()/dim/(r.size()/dim).max_elem());
                        print_shape(p,r,11.,rot,Color32::WHITE,Some((texture,uv)));
                    }else{print_shape(p,r,11.,rot,u.visuals().faint_bg_color,None);}
                }else{thumb(u,&mut self.images,&id,r,None);}
                if burst && !expanded && b.clicked(){u.ctx().data_mut(|d|d.insert_temp(fan,true));continue;}
                let b=b.on_hover_cursor(CursorIcon::PointingHand);
                if b.clicked() {
                    if clean{keep=id.clone();self.work.pending.clear();}
                    else {self.open_group_photos(show,Some(&id));return;}
                }
                let chosen=clean && id==keep;
                if chosen||b.hovered(){
                    u.painter().rect_stroke(r,crate::ui::thumb_radius(r,false),Stroke::new(if chosen{3_f32}else{1.5_f32},accent(u)),StrokeKind::Inside);
                }
                let label=if chosen{if id==st(&ids[0]){"建议保留"}else{"保留这张"}}
                    else if !clean && !events && expanded && spread>0.86 && x==0 && page==0 {"推荐"}else{""};
                if !label.is_empty(){
                    let box_size=vec2(20.+label.chars().count() as f32*13.,24.);
                    let tag=Rect::from_min_size(r.min+vec2(7.,7.),box_size);
                    u.painter().rect_filled(tag,10,if self.frost {Color32::from_rgba_unmultiplied(35,34,37,213)} else if self.aurora {Color32::from_rgb(73,64,176)} else {Color32::from_rgb(15,101,91)});
                    u.painter().text(tag.center(),Align2::CENTER_CENTER,label,FontId::proportional(13.),Color32::WHITE);
                }
                if b.hovered(){
                    let score=self.work.info["stats"][&id]["sharp"].as_f64()
                        .map(|s|format!("清晰度 {s:.0}  ·  ")).unwrap_or_default();
                    b.on_hover_text(format!("{score}{}",if clean{"点击设为保留项"}else{"点击查看大图"}));
                }
            }
        });
        }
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
            if !events && !clean {
                let fan=Id::new(("burst open",show[0].as_str(),page));
                let expanded=u.ctx().data(|d|d.get_temp::<bool>(fan).unwrap_or(false));
                if u.button(if expanded{"收起连拍"}else{"展开连拍"}).clicked(){u.ctx().data_mut(|d|d.insert_temp(fan,!expanded));}
            }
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
        let loading=self.work.data.is_null();
        let groups = arr(&self.work.data["groups"]);
        let mut request = None;
        let pairs = arr(&self.work.data["pairs"]);
        let title=if loading{"合并建议".to_owned()}else{format!("合并建议  {}",pairs.len())};
        if let Some(tab)=crate::ui::segments(u,&[&title,"人物管理"],self.dialog.option){
            self.dialog.option=tab;
            self.work.pending.clear();
        }
        let manage=self.dialog.option==1;
        let ink=crate::ui::muted(u);
        u.add_space(4.);
        let height=(u.ctx().screen_rect().height()-282.).clamp(100.,442.);
        let rows=if loading {1} else if manage {groups.len()} else {pairs.len().max(1)};
        ScrollArea::vertical().id_salt(("people corrections",manage)).max_height(height)
            .auto_shrink([false,false]).show_rows(u,58.,rows,|u,range|{
            if loading {
                u.horizontal(|u|{u.spinner();u.weak("正在读取合并建议");});
                return;
            }
            u.set_width((u.available_width()-10.).max(220.));
            let draw=|u:&mut Ui,images:&mut Images,g:&Value,width:f32|{
                let (r,_)=u.allocate_exact_size(vec2(width,58.),Sense::hover());
                let tile=Rect::from_min_size(r.min+vec2(0.,3.),Vec2::splat(52.));
                thumb(u,images,&st(&g["cover"]),tile,Some(&g["box"]));
                let label=crate::panels::label(g);
                let mut info=u.new_child(UiBuilder::new().max_rect(Rect::from_min_max(r.min+vec2(63.,6.),r.max)).layout(Layout::top_down(Align::Min)));
                info.spacing_mut().item_spacing.y=3.;
                info.add(Label::new(RichText::new(&label).strong()).truncate()).on_hover_text(label);
                info.label(RichText::new(format!("{} 张",arr(&g["ids"]).len())).size(13.).color(ink));
            };
            if manage {
                for g in &groups[range] {
                    u.horizontal(|u|{
                        let hidden=arr(&self.work.info["prefs"]["people"]).contains(&g["id"]);
                        draw(u,&mut self.images,g,u.available_width()-110.);
                        if u.add_enabled(!hidden,Button::new(if hidden{"已隐藏"}else{"隐藏人物"}).min_size(vec2(98.,34.))).clicked(){
                            request=Some(json!({"action":"preferences","person":g["id"]}));
                        }
                    });
                }
                return;
            }
            if pairs.is_empty(){u.label("暂无合并建议");return;}
            for i in range {
                let pair=&pairs[i];
                let group=|key:&str|groups.iter().find(|g|g["id"]==pair[key]);
                let (Some(a),Some(b))=(group("a"),group("b")) else{continue;};
                let pending=self.work.pending==format!("merge{i}");
                u.horizontal(|u|{
                    u.spacing_mut().item_spacing.x=10.;
                    let col=(u.available_width()-30.-32.-96.)*0.5;
                    draw(u,&mut self.images,a,col);
                    let (r,_)=u.allocate_exact_size(vec2(32.,52.),Sense::hover());
                    let m=r.center();
                    for dir in [-1.,1.] {
                        let tip=m+vec2(10.,-4.)*dir;
                        let stroke=Stroke::new(1.5_f32,ink);
                        u.painter().line_segment([m+vec2(-10.,-4.)*dir,tip],stroke);
                        u.painter().add(Shape::line(vec![tip+vec2(-4.,-4.)*dir,tip,tip+vec2(-4.,4.)*dir],stroke));
                    }
                    draw(u,&mut self.images,b,col);
                    if pending {
                        if u.add_sized([96.,35.],primary(u,"确认合并",true)).clicked(){
                            request=Some(json!({"action":"merge","revision":self.work.data["revision"],"a":pair["a"],"b":pair["b"]}));
                        }
                    }else if u.add_sized([96.,35.],Button::new("合并…")).clicked(){self.work.pending=format!("merge{i}");}
                });
            }
        });
        u.horizontal(|u|{
            u.set_min_height(36.);
            if manage {
                if u.button("恢复全部隐藏人物和时间段").clicked(){request=Some(json!({"action":"preferences","reset":true}));}
            }else{
                u.label(RichText::new("核对头像后再合并，原图保留").color(ink).size(13.));
                if self.work.pending.starts_with("merge") && u.button("取消合并").clicked(){self.work.pending.clear();}
            }
        });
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
    add: BTreeSet<String>,
    remove: BTreeSet<String>,
    show_tags: bool,
    note_changed: bool,
}

impl Editor {
    fn selection<'a>(mut rows: impl Iterator<Item=&'a Value>) -> Self {
        let Some(first)=rows.next() else {return Self::default()};
        let category=|row:&Value|row["category"].as_str().unwrap_or("自动").to_owned();
        let mut s=Self {
            rating:Some(n(&first["rating"])),category:Some(category(first)),
            reject:Some(flag(&first["reject"])),hide:Some(flag(&first["hide"])),status:String::new(),..Default::default()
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
        self.dialog.extra=if self.dialog.ids.len()==1{self.index.get(&self.dialog.ids[0]).map(|i|st(&self.photos[*i].notes["note"])).unwrap_or_default()}else{String::new()};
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
                if key=="annotation" {
                    if value["category"]=="证件"{
                        self.images.documents.insert(id.clone());self.docs.insert(id.clone());
                        if let Some(note)=self.photos[i].notes.as_object_mut(){note.remove("notDocument");}
                    }
                    if let Some(patch)=value.as_object(){
                        for (field,v) in patch{
                            let normalized=if field=="untag"{"tags"}else{field};
                            apply_note(&mut self.photos[i].notes,normalized,v,field=="untag");
                        }
                    }
                }else{apply_note(&mut self.photos[i].notes,&key,value,remove);}
            }
        }
        if key=="annotation" {
            self.work.tags.extend(arr(&value["tags"]).iter().map(st));
            self.dialog.text.clear();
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
            if self.selecting && self.view.is_none() && same_selection(&self.selection,self.dialog.ids.iter().map(String::as_str)) {
                self.finish_selection();
                self.dialog=Default::default();
                self.client.get("library");
            }
        } else {
            self.dialog.editor.status="没有变化".into();
        }
    }
}
