//! Local conversations and single-use, visible text approvals.
use super::*;
#[path = "assistant_markdown.rs"]
mod markdown;
use crate::panels::primary;
use crate::ui::{accent, muted, thumb};
use std::sync::mpsc;
use std::thread;

#[derive(Default, PartialEq)]
enum Scene {
    #[default]
    Chat,
    History,
    Connections,
    Edit,
    Review,
    Confirm,
}

#[derive(Default)]
struct Form {
    id: String,
    name: String,
    base: String,
    model: String,
    key: String,
    actor: String,
    preset: bool,
    anonymous: bool,
    confirm_key: bool,
    responses: bool,
}

fn settings_card(u:&mut Ui, show:impl FnOnce(&mut Ui)) {
    let fill=layer(u,Layer::Panel);
    Frame::new().fill(fill).stroke(outline(u,fill,false)).corner_radius(16)
        .inner_margin(if u.available_width()<420. {12}else{18}).show(u,|u|{
            u.set_width(u.available_width());
            u.spacing_mut().item_spacing.y=9.;
            show(u);
        });
}
fn field(u:&mut Ui,label:&str,value:&mut String,hint:&str,hidden:bool,max:usize) {
    u.vertical(|u|{
        u.spacing_mut().item_spacing.y=5.;
        u.label(RichText::new(label).size(14.).strong());
        let fill=layer(u,Layer::Input);
        let stroke=outline(u,fill,true);
        let accent=accent(u);
        let v=&mut u.style_mut().visuals.widgets;
        v.inactive.bg_stroke=stroke;
        v.hovered.bg_stroke=Stroke::new(1_f32,accent);
        v.inactive.corner_radius=9.into();
        v.hovered.corner_radius=9.into();
        v.active.corner_radius=9.into();
        u.add(TextEdit::singleline(value).id_salt(label).password(hidden).char_limit(max)
            .font(FontId::proportional(15.)).margin(Margin::symmetric(11,9))
            .desired_width(f32::INFINITY).hint_text(RichText::new(hint).size(14.).color(muted(u))));
    });
}
fn small_note(u:&mut Ui,text:&str){
    u.label(RichText::new(text).size(13.).color(muted(u)));
}
fn section_title(u:&mut Ui,key:&str,title:&str) {
    u.horizontal(|u|{
        let (r,_)=u.allocate_exact_size(Vec2::splat(22.),Sense::hover());
        glyph(u.painter(),r.center(),key,accent(u),20.);
        u.label(RichText::new(title).font(crate::ui::heading(17.)));
    });
}
fn test_link(u:&mut Ui,icon:&str,title:&str,width:f32)->bool {
    let (r,res)=u.allocate_exact_size(vec2(width,40.),Sense::click());
    let hot=res.hovered()||res.has_focus();
    let fill=layer(u,if hot{Layer::Message}else{Layer::Code});
    u.painter().rect_filled(r,10,fill);
    let show=width>=90.;
    if show{glyph(u.painter(),r.center()-vec2(32.,0.),icon,accent(u),18.);}
    u.painter().text(r.center()+vec2(if show{12.}else{0.},0.),Align2::CENTER_CENTER,title,
        FontId::proportional(if width<75.{12.}else{14.}),u.visuals().text_color());
    res.widget_info(||WidgetInfo::labeled(WidgetType::Button,u.is_enabled(),title));
    res.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

impl Form {
    fn edit(row: &Value) -> Self {
        Self {
            id: st(&row["id"]),
            name: st(&row["name"]),
            base: st(&row["base"]),
            model: st(&row["model"]),
            key: String::new(),
            actor: String::new(),
            preset: false,
            anonymous: flag(&row["anonymous"]),
            confirm_key: false,
            responses: row["protocol"] == "responses",
        }
    }

    fn draw(&mut self, u: &mut Ui) -> Option<Value> {
        u.label(RichText::new(if self.preset{"个人预设"}else if self.id.is_empty(){"新建模型连接"}else{"编辑模型连接"}).font(crate::ui::heading(24.)));
        small_note(u,if self.preset{"服务信息已填好，输入 API Key 即可保存。"}else{"保存仅更新本机配置。连接测试可在保存后单独进行。"});
        u.add_space(6.);
        let old_base=self.base.clone();
        settings_card(u,|u|{
            section_title(u,"stack","服务信息");
            if u.available_width()>=470.{
                u.columns(2,|cols|{
                    field(&mut cols[0],"连接名称",&mut self.name,"例如  我的模型",false,2048);
                    field(&mut cols[1],"模型 ID",&mut self.model,"服务商提供的模型名称",false,2048);
                });
            }else{
                field(u,"连接名称",&mut self.name,"例如  我的模型",false,2048);
                field(u,"模型 ID",&mut self.model,"服务商提供的模型名称",false,2048);
            }
            field(u,"服务地址  ·  Base URL",&mut self.base,"https://example.com/v1",false,2048);
            if old_base!=self.base{
                self.actor.clear();self.key.clear();self.preset=false;self.confirm_key=false;
            }
            u.horizontal_wrapped(|u|{
                u.label(RichText::new("接口协议").size(14.));
                for (v,title) in [(true,"Responses"),(false,"Chat Completions")]{
                    if u.add(crate::ui::toggle_button(u,title,self.responses==v)).clicked(){self.responses=v;}
                }
            });
        });
        u.add_space(4.);
        settings_card(u,|u|{
            u.horizontal_wrapped(|u|{
                section_title(u,"lock","访问凭据");
                u.add_space(5.);
                if u.checkbox(&mut self.anonymous,RichText::new("无需鉴权").size(13.)).on_hover_text("仅适用于明确支持匿名访问的服务").changed(){
                    self.key.clear();
                }
            });
            if !self.anonymous{
                field(u,"API Key",&mut self.key,if self.id.is_empty(){"输入密钥，仅在本机加密保存"}else{"编辑连接需重新输入密钥"},true,4096);
            }
            let title=if self.actor.is_empty(){"高级设置"}else{"高级设置  ·  已配置附加请求头"};
            egui::CollapsingHeader::new(RichText::new(title).color(muted(u)).size(14.)).id_salt("actor").show(u,|u|{
                field(u,"x-openai-actor-authorization",&mut self.actor,"可选，编辑时需重新填写",true,128);
                small_note(u,"远端需使用 HTTPS。本机支持 http://127.0.0.1 加端口。");
            });
            if !self.id.is_empty()&&!self.anonymous{
                u.checkbox(&mut self.confirm_key,RichText::new("地址变更后，允许在新地址复用本次输入的密钥").size(13.));
            }
        });
        u.add_space(5.);
        let mut save=false;
        u.allocate_ui_with_layout(vec2(u.available_width(),40.),Layout::right_to_left(Align::Center),|u|{
            save=u.add_sized([116.,38.],primary(u,"保存连接",false)).clicked();
        });
        if save {
            return Some(
                json!({"action":"save","id":self.id,"confirmKey":self.confirm_key,"config":{
                "name":self.name,"base":self.base,"model":self.model,"key":self.key,"actor":self.actor,
                "protocol":if self.responses {"responses"} else {"chat"},"anonymous":self.anonymous}}),
            );
        }
        None
    }
}

struct Job {
    result: mpsc::Receiver<Result<Value, String>>,
    action: String,
    text: String,
    stopped: bool,
}

#[derive(Default)]
pub(super) struct Desk {
    state: Value,
    batch_next: Option<Instant>,
    batch: Value,
    batch_image: Option<TextureHandle>,
    batch_label: String,
    quick: bool,
    chat_tab: bool,
    focus_input: bool,
    scene: Scene,
    form: Form,
    draft: String,
    album: String,
    note: String,
    delete: String,
    agreed: bool,
    pictures: Vec<String>,
    previews: Vec<TextureHandle>,
    consent: bool,
    grant: String,
    checks: std::collections::HashMap<String,Value>,
    checking: String,
    ideas_revision: Option<Value>,
    idea: Value,
    budget: String,
    cap: String,
    saving: Option<Instant>,
    pending: Option<Job>,
    scope: Option<Value>,
    loaded: bool,
    jump: bool,
    was_here: bool,
    direct: bool,
    streaming: bool,
    partial: String,
    partial_rx: Option<mpsc::Receiver<Value>>,
    partial_at: Option<Instant>,
    composing: bool,
    follow: bool,
    below: bool,
}

fn call(body: &Value, token: &str) -> Result<Value, String> {
    let value = io::api("assistant", Some(body), token)?;
    if let Some(err) = value["error"].as_str() {
        return Err(err.to_string());
    }
    if !value["chat"]["sid"].is_string() {
        return Err("请重新启动电脑相册后台".into());
    }
    Ok(value)
}

impl Desk {
    pub(super) fn indices(&self, index: &HashMap<String, usize>) -> Vec<usize> {
        arr(&self.state["chat"]["rows"])
            .iter()
            .filter_map(|r| index.get(r["id"].as_str()?).copied())
            .collect()
    }
    fn active(&self) -> Option<&Value> {
        arr(&self.state["connections"])
            .iter()
            .find(|r| flag(&r["active"]))
    }
    fn switch(&mut self, scene: Scene) {
        self.scene = scene;
        self.quick = false;
        self.previews.clear();
        self.consent = false;
        self.delete.clear();
        self.agreed = false;
        self.budget.clear();
        self.cap.clear();
        self.form = Form::default();
        self.note.clear();
    }
    fn send(&mut self, c: &Context, token: &str, mut body: Value) {
        if self.pending.is_some() {
            return;
        }
        let action = st(&body["action"]);
        if action=="check_models"{self.checking=st(&body["id"]);}
        if matches!(action.as_str(),"save"|"remove"|"disable"){self.checks.remove(&st(&body["id"]));}
        let sid = st(&self.state["chat"]["sid"]);
        body["sid"] = json!(sid);
        if action == "chat" && !flag(&body["offline"]) {
            body["stream"] = json!(true);
        }
        self.direct = action=="chat" && !flag(&body["offline"]) && arr(&body["pictures"]).is_empty()
            && self.state["chat"]["budget"].is_null() && self.active().is_some_and(|m|m["id"]==self.state["chat"]["provider"]);
        self.streaming = action == "approve" && flag(&self.state["review"]["stream"]);
        if self.streaming || self.direct {
            self.scene = Scene::Chat;
            self.chat_tab = true;
            self.follow = true;
            self.jump = true;
            self.quick = false;
            self.partial.clear();
            self.partial_at = None;
        }
        let text = self.draft.clone();
        let prior = (!sid.is_empty()
            && !matches!(
                action.as_str(),
                "batch_state" | "stop_batch" | "ideas" | "ignore"
            )
            && text != st(&self.state["chat"]["draft"])
            && !matches!(action.as_str(), "draft" | "approve" | "open"))
        .then(|| json!({"action":"draft","sid":sid,"text":text}));
        self.saving = None;
        if action != "draft" {
            self.note.clear();
        }
        let token = token.to_owned();
        let ctx = c.clone();
        let (tx, result) = mpsc::channel();
        thread::spawn(move || {
            let r = prior
                .map_or(Ok(Value::Null), |p| call(&p, &token))
                .and_then(|_| call(&body, &token));
            let _ = tx.send(r);
            ctx.request_repaint();
        });
        self.pending = Some(Job {
            result,
            action,
            text,
            stopped: false,
        });
    }
    pub(super) fn flush(&self, token: &str) {
        if !self.loaded || self.draft == st(&self.state["chat"]["draft"]) {
            return;
        }
        if self.pending.as_ref().is_some_and(|j| j.action != "draft") {
            return;
        }
        if let Some(job) = &self.pending {
            let _ = job.result.recv_timeout(Duration::from_millis(500));
        }
        let _ = call(
            &json!({"action":"draft","sid":self.state["chat"]["sid"],"text":self.draft}),
            token,
        );
    }
    fn direct_text(&self,r:&Value)->bool {
        self.direct && flag(&r["stream"]) && flag(&r["chat"]) && !flag(&r["probe"])
            && r["hasResults"]==false && r["count"]==0 && r["pictures"].as_array().is_some_and(Vec::is_empty)
            && !st(&r["ticket"]).is_empty() && self.active().is_some_and(|m|
                m["id"]==self.state["chat"]["provider"] && m["url"]==r["url"] && m["model"]==r["model"])
    }
    fn advance(&mut self,ctx:&Context,token:&str)->bool {
        let changed=self.poll(ctx);
        if changed && self.scene==Scene::Review && flag(&self.state["review"]["localOnly"]){
            self.send(ctx,token,json!({"action":"keep_results","ticket":self.state["review"]["ticket"]}));
        }
        if self.pending.is_none() && self.direct {
            if changed && self.scene==Scene::Review && self.direct_text(&self.state["review"]){
                self.send(ctx,token,json!({"action":"approve","ticket":self.state["review"]["ticket"],"agree":true,"noBudget":true}));
            }
            self.direct=false;
        }
        changed
    }
    fn poll(&mut self, ctx: &Context) -> bool {
        let Some(job) = &self.pending else {
            return false;
        };
        let result = match job.result.try_recv() {
            Ok(v) => v,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(_) => Err("操作中断，请重试".into()),
        };
        let job = self.pending.take().unwrap();
        self.checking.clear();
        let streamed = self.streaming;
        self.streaming = false;
        self.partial.clear();
        self.partial_rx = None;
        self.partial_at = None;
        if job.stopped {
            self.state["review"] = Value::Null;
            self.switch(Scene::Chat);
            self.note = "已停止。已发出的请求可能仍会计费。".into();
            return false;
        }
        match result {
            Err(err) => {
                if job.action == "approve" {
                    self.switch(Scene::Chat);
                }
                if matches!(job.action.as_str(), "ideas" | "ignore") {
                    return false;
                }
                if job.action == "open" {
                    self.scope = None;
                }
                if job.action == "approve" {
                    self.state["review"] = Value::Null;
                }
                self.note = if job.action == "draft" {
                    format!("草稿未保存 · {err}")
                } else {
                    err
                };
            }
            Ok(mut value) => {
                let action = job.action.as_str();
                if matches!(action, "batch_state" | "stop_batch") {
                    self.batch = value["progress"].take();
                    if let Some(hex) = value["preview"].as_str() {
                        self.batch_label = match value["method"].as_str() {
                            Some("strong") => "C 细节加强",
                            Some("balanced") => "B 自然增强",
                            _ => "基础轻锐化",
                        }
                        .into();
                        self.batch_image = decode_preview(ctx, hex);
                    }
                    return false;
                }
                if value["progress"].is_object() {
                    self.batch = value["progress"].take();
                    self.batch_image = None;
                }
                if matches!(action, "ideas" | "ignore") {
                    self.idea = value["ideas"][0].clone();
                    return false;
                }
                if action=="check_models" {
                    let result=value["connectionCheck"].take();
                    self.checks.insert(st(&result["id"]),result);
                    return false;
                }
                self.loaded = true;
                if action == "draft" {
                    self.state["chat"]["draft"] = value["chat"]["draft"].clone();
                    self.state["sessions"] = value["sessions"].clone();
                    return false;
                }
                self.quick = false;
                if matches!(
                    action,
                    "chat"
                        | "keep_results"
                        | "approve"
                        | "resume"
                        | "open"
                        | "new"
                        | "ask"
                        | "exclude"
                        | "import_proposal"
                ) {
                    self.chat_tab = false;
                }
                if action == "confirm_plan" {
                    self.chat_tab = true;
                }
                let sid_changed = value["chat"]["sid"] != self.state["chat"]["sid"];
                if sid_changed {
                    self.batch = Value::Null;
                    self.batch_image = None;
                }
                if self.draft == job.text || sid_changed {
                    self.draft = st(&value["chat"]["draft"]);
                }
                if sid_changed
                    || matches!(
                        action,
                        "ask"
                            | "exclude"
                            | "chat"
                            | "approve"
                            | "import_proposal"
                            | "confirm_favorites"
                    )
                {
                    self.pictures.clear();
                }
                if action == "omit" {
                    self.pictures
                        .retain(|id| !arr(&value["chat"]["omitted"]).iter().any(|r| r == id));
                }
                if action == "grant" {
                    self.grant = st(&value["grant"]);
                    value["grant"] = Value::Null;
                }
                if sid_changed
                    || matches!(
                        action,
                        "ask"
                            | "chat"
                            | "omit"
                            | "revoke"
                            | "exclude"
                            | "import_proposal"
                            | "confirm"
                            | "confirm_favorites"
                    )
                {
                    self.grant.clear();
                }
                if sid_changed
                    || matches!(
                        action,
                        "chat" | "approve" | "keep_results" | "ask" | "import_proposal"
                    )
                    || action == "confirm"
                    || action == "omit"
                    || self.album.is_empty()
                {
                    self.album = st(&value["chat"]["title"]);
                }
                self.jump = matches!(
                    action,
                    "chat"
                        | "approve"
                        | "keep_results"
                        | "import_proposal"
                        | "ask"
                        | "new"
                        | "resume"
                        | "open"
                        | "select"
                );
                if streamed && !self.follow {
                    self.jump = false;
                }
                if action == "cancel_review" {
                    self.state = value;
                    return true;
                }
                self.switch(match action {
                    _ if value["review"].is_object() => Scene::Review,
                    "grant" | "revoke" | "save" | "remove" | "disable" => Scene::Connections,
                    "prepare" => Scene::Review,
                    "approve" if value["note"].is_string() => Scene::Connections,
                    _ => Scene::Chat,
                });
                self.note = match action {
                    "grant" => "已开启 10 分钟授权。展开「外部 MCP 客户端」复制临时令牌。".into(),
                    "revoke" => "已撤销临时授权".into(),
                    "save" => "连接已保存。选择「使用」后可测试文字。".into(),
                    "select" => "已切换。旧对话不会自动发送。".into(),
                    _ => st(&value["note"]),
                };
                if let Some(budget) = value["chat"]["budget"].as_u64() {
                    self.budget = budget.to_string();
                    if budget == 0 {
                        self.cap = "0".into();
                    }
                }
                self.state = value;
                return true;
            }
        }
        false
    }
    fn poll_stream(&mut self, ctx: &Context, token: &str) {
        if !self.streaming || self.pending.as_ref().is_none_or(|j| j.stopped) {
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(65));
        if let Some(rx) = &self.partial_rx {
            match rx.try_recv() {
                Ok(v) => {
                    let text = st(&v["partial"]);
                    if !text.is_empty() {
                        self.partial = text;
                    }
                    self.partial_rx = None;
                }
                Err(mpsc::TryRecvError::Empty) => return,
                Err(_) => self.partial_rx = None,
            }
        }
        if self.partial_at.is_some_and(|t| t.elapsed() < Duration::from_millis(90)) {
            return;
        }
        self.partial_at = Some(Instant::now());
        let body = json!({"action":"stream_state","sid":self.state["chat"]["sid"],"ticket":self.state["review"]["ticket"]});
        let token = token.to_owned();
        let (tx,rx) = mpsc::channel();
        self.partial_rx = Some(rx);
        thread::spawn(move || {
            if let Ok(v) = io::api("assistant",Some(&body),&token) {
                let _ = tx.send(v);
            }
        });
    }
    fn stop(&mut self, token: &str) {
        if let Some(job) = &mut self.pending {
            job.stopped = true;
            let token = token.to_owned();
            thread::spawn(move || {
                let _ = io::api("assistant", Some(&json!({"action":"stop"})), &token);
            });
        }
    }
    fn settings(&mut self, u: &mut Ui, data: &Value) -> Option<Value> {
        let mut cmd = None;
        let editing=self.scene==Scene::Edit;
        if u.add(Button::new(RichText::new(if editing{"‹ 返回模型连接"}else{"‹ 返回对话"}).size(14.).color(muted(u))).frame(false)).clicked() {
            self.switch(if editing{Scene::Connections}else{Scene::Chat});
            return None;
        }
        u.add_space(5.);
        ScrollArea::vertical().id_salt(("assistant settings",editing,st(&data["review"]["ticket"]))).show(u,|u|{
            match self.scene{
                Scene::History=>{
                    u.heading("本机对话");
                    u.weak("删除对话会清除它的草稿和选片记录，已建相册与照片不受影响。");
                    for r in arr(&data["sessions"]){
                        u.separator();
                        let id=st(&r["sid"]);
                        u.push_id(&id,|u|{
                            u.strong(st(&r["name"]));
                            u.horizontal_wrapped(|u|{
                                u.weak(st(&r["label"]));
                                if u.button("继续").clicked(){cmd=Some(json!({"action":"resume","id":id}));}
                                if self.delete_button(u,&id){cmd=Some(json!({"action":"erase","id":id}));}
                            });
                        });
                    }
                }
                Scene::Connections=>{
                    u.horizontal_wrapped(|u|{
                        u.label(RichText::new("模型连接").font(crate::ui::heading(24.)));
                        u.with_layout(Layout::right_to_left(Align::Center),|u|{
                            if u.add_sized([110.,36.],primary(u,"＋ 新增连接",false)).clicked(){self.switch(Scene::Edit);}
                            if let Some((base,model))=option_env!("ALBUM_PRESET_URL").zip(option_env!("ALBUM_PRESET_MODEL")){
                                if u.add(Button::new("个人预设").frame(false)).on_hover_text(model).clicked(){
                                    self.switch(Scene::Edit);
                                    self.form.preset=true;
                                    self.form.base=base.into();
                                    self.form.name="个人模型".into();
                                    self.form.model=model.into();
                                    self.form.responses=true;
                                    self.form.actor=option_env!("ALBUM_PRESET_ACTOR").unwrap_or_default().into();
                                }
                            }
                        });
                    });
                    small_note(u,"切换模型会新建对话。文字直接发送，分享图片或工具结果前会再询问。");
                    u.add_space(6.);
                    let mut rows=arr(&data["connections"]).iter().collect::<Vec<_>>();
                    rows.sort_by_key(|r|!flag(&r["active"]));
                    for r in rows{
                        let id=st(&r["id"]);
                        let enabled=flag(&r["enabled"]);
                        let active=flag(&r["active"])&&data["chat"]["provider"]==r["id"];
                        u.push_id(&id,|u|settings_card(u,|u|{
                            u.horizontal(|u|{
                                let (rct,_)=u.allocate_exact_size(Vec2::splat(42.),Sense::hover());
                                u.painter().rect_filled(rct,13,layer(u,Layer::Message));
                                glyph(u.painter(),rct.center(),"stack",accent(u),24.);
                                u.vertical(|u|{
                                    u.set_width((u.available_width()-80.).max(90.));
                                    u.spacing_mut().item_spacing.y=2.;
                                    u.add(Label::new(RichText::new(st(&r["name"])).font(crate::ui::heading(18.))).truncate()).on_hover_text(st(&r["name"]));
                                    u.add(Label::new(RichText::new(format!("{}   ·   {}",st(&r["model"]),if r["protocol"]=="responses"{"Responses"}else{"Chat Completions"})).color(muted(u)).size(14.)).truncate()).on_hover_text(st(&r["model"]));
                                });
                                if active{
                                    let color=accent(u);
                                    Frame::new().fill(layer(u,Layer::Message)).corner_radius(12).inner_margin(Margin::symmetric(9,4)).show(u,|u|{u.label(RichText::new("使用中").size(13.).color(color));});
                                }else if enabled{
                                    if u.add(primary(u,"使用",false)).clicked(){cmd=Some(json!({"action":"select","id":id}));}
                                }else{small_note(u,"已停用");}
                            });
                            u.add(Label::new(RichText::new(st(&r["url"])).color(muted(u)).size(13.)).truncate()).on_hover_text(st(&r["url"]));
                            if self.checking==id{
                                u.horizontal(|u|{u.spinner();small_note(u,"正在读取模型列表…");});
                            }else if let Some(status)=self.checks.get(&id){
                                let ink=match status["state"].as_str(){
                                    Some("ok")=>accent(u),Some("missing")=>u.visuals().warn_fg_color,_=>u.visuals().error_fg_color
                                };
                                let http=status["status"].as_u64().map(|v|format!("   ·   HTTP {v}")).unwrap_or_default();
                                u.label(RichText::new(format!("{}{}   ·   {} ms",st(&status["message"]),http,n(&status["ms"]))).color(ink).size(14.));
                            }
                            u.add_space(3.);
                            u.horizontal_wrapped(|u|{
                                if enabled && u.add(Button::new(RichText::new("测试连接").size(14.)).fill(layer(u,Layer::Message)).corner_radius(9))
                                    .on_hover_text("仅 GET /models 查询模型列表，不发送问题，不调用推理").clicked(){
                                    cmd=Some(json!({"action":"check_models","id":id}));
                                }
                                if u.add(Button::new(RichText::new(if enabled{"编辑连接"}else{"编辑并启用"}).color(accent(u)).size(14.)).frame(false)).clicked(){
                                    self.switch(Scene::Edit);self.form=Form::edit(r);
                                }
                                u.menu_button(RichText::new("更多操作").color(muted(u)).size(14.),|u|{
                                    if enabled&&u.button("停用连接").clicked(){cmd=Some(json!({"action":"disable","id":id}));u.close_menu();}
                                    if u.button(RichText::new("删除连接").color(u.visuals().error_fg_color)).clicked(){self.delete=id.clone();u.close_menu();}
                                });
                            });
                            if active && enabled {
                                u.collapsing(RichText::new("模型能力测试").size(14.).color(muted(u)),|u|{
                                    small_note(u,"使用合成内容，确认后才会调用模型，可能产生费用。");
                                    u.horizontal(|u|{
                                        let w=(u.available_width()-2.*u.spacing().item_spacing.x)/3.;
                                        if test_link(u,"book","测试文字",w){cmd=Some(json!({"action":"prepare","test":true}));}
                                        if test_link(u,"settings","测试工具",w){cmd=Some(json!({"action":"probe","kind":"tools"}));}
                                        if test_link(u,"image","测试看图",w){cmd=Some(json!({"action":"probe","kind":"image"}));}
                                    });
                                });
                            }
                            if self.delete==id{
                                u.horizontal_wrapped(|u|{
                                    u.label("删除此连接及本机保存的凭据？");
                                    if self.delete_button(u,&id){cmd=Some(json!({"action":"remove","id":id}));}
                                });
                            }
                        }));
                        u.add_space(4.);
                    }
                    settings_card(u,|u|{
                        u.horizontal(|u|{
                            section_title(u,"lock","本机模式");
                            u.with_layout(Layout::right_to_left(Align::Center),|u|{
                                if data["chat"]["provider"].is_null(){small_note(u,"使用中");}
                                else if u.button("只用本机").clicked(){cmd=Some(json!({"action":"select"}));}
                            });
                        });
                        small_note(u,"使用电脑上的筛选与整理功能，不向外部服务发送内容。");
                    });
                    u.add_space(7.);
                    u.collapsing("外部 MCP 客户端 · 仅限可信的本机程序",|u|{
                        u.label("允许程序读取当前范围内的脱敏统计、主题和候选，并提出草稿。它可能将这些信息转交其他服务。令牌仅在本机有效，10 分钟后过期。请勿发给他人。");
                        if u.button("启用 MCP · 10 分钟").clicked(){cmd=Some(json!({"action":"grant"}));}
                        if !self.grant.is_empty() && u.button("复制临时令牌").clicked(){u.ctx().copy_text(self.grant.clone());}
                        u.weak("使用 python -B assistant_mcp.py 启动标准输入输出桥，临时环境变量 SHIGUANG_MCP_TOKEN。");
                        if u.button("接收草稿并复核").clicked(){cmd=Some(json!({"action":"import_proposal"}));}
                        if u.button("撤销授权").clicked(){cmd=Some(json!({"action":"revoke"}));}
                    });
                }
                Scene::Edit=>cmd=self.form.draw(u),
                Scene::Review=>{
                    let r=&data["review"];
                    u.heading(if flag(&r["hasResults"]){"是否让模型继续分析？"}else if flag(&r["probe"]){"测试连接 · 仅使用合成样本"}else if flag(&r["test"]){"测试连接 · 合成文字"}else if flag(&r["chat"]){"发送前核对 · 对话"}else{"发送前核对 · 选片与命名"});
                    u.label(RichText::new(format!("{}    {}",st(&r["model"]),st(&r["url"]))).color(accent(u)).size(14.));
                    if !st(&r["question"]).is_empty(){
                        u.add_space(6.);
                        u.add(Label::new(RichText::new(st(&r["question"])).size(18.).strong()).wrap().selectable(true));
                        let mut detail=format!("{}    附带 {} 轮对话、{} 个工具说明",st(&r["purpose"]),n(&r["history"]),n(&r["toolCount"]));
                        if arr(&r["pictures"]).is_empty(){detail.push_str("，不含图片");}
                        else{detail.push_str(&format!("，含 {} 张小图",arr(&r["pictures"]).len()));}
                        u.label(RichText::new(detail).color(muted(u)).size(14.));
                    }
                    if flag(&r["hasResults"]) {
                        u.label(RichText::new(st(&r["summary"])).color(accent(u)).size(16.));
                        if u.button("只在本机查看结果，不回传").clicked(){
                            cmd=Some(json!({"action":"keep_results","ticket":r["ticket"]}));
                        }
                    }
                    let pics=arr(&r["pictures"]);
                    if flag(&r["chat"]){

                        if !pics.is_empty(){
                            if self.previews.is_empty(){
                                for p in pics{
                                    let bytes:Option<Vec<u8>>=p.as_str().unwrap_or_default().as_bytes().chunks_exact(2)
                                        .map(|x|u8::from_str_radix(std::str::from_utf8(x).ok()?,16).ok()).collect();
                                    if let Some(im)=bytes.and_then(|b|image::load_from_memory(&b).ok()){
                                        let size=[im.width() as usize,im.height() as usize];
                                        self.previews.push(u.ctx().load_texture("approval",ColorImage::from_rgba_unmultiplied(size,im.to_rgba8().as_raw()),TextureOptions::LINEAR));
                                    }
                                }
                            }
                            for im in &self.previews{u.add(egui::Image::new(im).max_width(u.available_width()));}
                            u.checkbox(&mut self.consent,"仅允许本次发送以上小图，图中可能仍能辨认人脸和文字");
                        }
                    }else{u.label(format!("{} 项  ·  仅发下方文字，不含图片或对话记录",n(&r["count"])));}
                    u.add_space(6.);
                    small_note(u,"主题可能透露隐私，服务商可能保留请求。");
                    u.collapsing("查看请求全文",|u|{
                    Frame::new().fill(layer(u,Layer::Code)).stroke(outline(u,layer(u,Layer::Code),false)).inner_margin(12).corner_radius(12).show(u,|u|{
                        ScrollArea::vertical().id_salt(("request",st(&r["ticket"]))).max_height(90.).show(u,|u|{
                            u.add(Label::new(RichText::new(st(&r["text"])).color(muted(u)).size(13.)).wrap().selectable(true));
                        });
                    });
                    });
                    u.add_space(9.);
                    if flag(&r["probe"]){u.weak("测试只需一次请求，不会读取图库内容或携带对话。");}
                    u.strong(st(&r["cost"]));
                    if flag(&r["stream"]) { u.weak("流式回复 · 完整接收后才执行工具"); }
                    let chat=&data["chat"];
                    let mut changed=false;
                    if !flag(&r["local"]){
                        u.label(format!("本对话已调用 {} / {} 次。每次最多输出 512 tokens。",n(&chat["calls"]),n(&data["maxCalls"])));
                        let fixed = !chat["budget"].is_null();
                        egui::CollapsingHeader::new("金额预算（选填）")
                            .id_salt(("budget", st(&chat["sid"])))
                            .default_open(fixed)
                            .show(u, |u| {
                                u.label(RichText::new(format!("按服务端上限填写人民币分，已预留 {} 分。超时也会预留。",n(&chat["reserved"]))).size(14.).color(muted(u)));
                                u.horizontal_wrapped(|u|{
                                    u.label("对话预算");
                                    changed|=u.add_enabled(!fixed,TextEdit::singleline(&mut self.budget).desired_width(72.).char_limit(7)).changed();
                                    u.label("单次上限");
                                    changed|=u.add(TextEdit::singleline(&mut self.cap).desired_width(72.).char_limit(7)).changed();
                                });
                            });
                    }
                    if changed{self.agreed=false;}
                    let budget=if flag(&r["local"]){Some(0)}else{self.budget.parse::<u32>().ok()};
                    let cap=if flag(&r["local"]){Some(0)}else{self.cap.parse::<u32>().ok()};
                    let unbounded=!flag(&r["local"]) && chat["budget"].is_null() && self.budget.is_empty() && self.cap.is_empty();
                    let fits=unbounded || budget.zip(cap).is_some_and(|(b,v)|b<=1_000_000 && v as usize+n(&chat["reserved"])<=b as usize);
                    if !fits {u.label("请核对金额，单次上限不能超过剩余预算。");}
                    u.add_space(7.);
                    u.checkbox(&mut self.agreed,if flag(&r["local"]){"我已核对本次内容"}else if unbounded{"我已核对目的地和内容，本次不设金额上限，可能扣费"}else{"我已核对目的地、内容和服务端的费用上限"});
                    u.horizontal_wrapped(|u|{
                        if u.add_enabled(self.agreed && fits && (pics.is_empty() || self.consent && pics.len()==self.previews.len()),primary(u,"仅发送这一次",false)).clicked(){
                            cmd=Some(json!({"action":"approve","ticket":r["ticket"],"agree":true,"imageConsent":self.consent,"cap":cap,"budget":budget,"noBudget":unbounded}));
                            self.agreed=false;
                        }
                        if u.button("取消").clicked(){self.switch(Scene::Chat);}
                    });
                }
                _=>{}
            }
        });
        cmd
    }
    fn delete_button(&mut self, u: &mut Ui, id: &str) -> bool {
        if self.delete == id {
            if u.button("取消").clicked() {
                self.delete.clear();
            }
            return u.add(primary(u, "确认删除", true)).clicked();
        }
        if u.button("删除").clicked() {
            self.delete = id.to_owned();
        }
        false
    }

    fn model_label(&self, data: &Value) -> String {
        if let Some(m) = self
            .active()
            .filter(|m| m["id"] == data["chat"]["provider"])
        {
            st(&m["model"])
        } else if flag(&data["localModel"]) && st(&data["chat"]["provider"]).is_empty() {
            "本机模型".into()
        } else {
            "连接模型".into()
        }
    }

    fn header(
        &mut self,
        u: &mut Ui,
        data: &Value,
        home: bool,
        busy: bool,
        token: &str,
    ) -> Option<Value> {
        let mut cmd = None;
        let model = self.model_label(data);
        u.horizontal_centered(|u| {
            u.spacing_mut().item_spacing.x = 5.;
            if home||self.scene!=Scene::Chat||busy||u.available_width()<=340. {
                u.label(RichText::new("时光助手").font(crate::ui::heading(18.)));
            }
            if busy {
                u.spinner();
                if !self.streaming && !self.direct && self.pending.as_ref().is_some_and(|j| {
                    matches!(j.action.as_str(), "chat" | "ask" | "exclude" | "approve")
                        && !j.stopped
                }) && u.button("停止").clicked()
                {
                    self.stop(token);
                }
            } else if !home && self.scene==Scene::Chat && u.available_width() > 340. {
                let available = (u.available_width() - 146.).clamp(105., 202.);
                if u.add_sized(
                    [available, 32.],
                    Label::new(RichText::new(format!("{model}  ﹀")).font(crate::ui::heading(16.)))
                        .truncate()
                        .sense(Sense::click()),
                )
                .on_hover_text("连接设置")
                .clicked()
                {
                    self.switch(Scene::Connections);
                }
            }
            u.with_layout(Layout::right_to_left(Align::Center), |u| {
                u.add_enabled_ui(!busy, |u| {
                    for (key, title) in [
                        ("settings", "连接设置"),
                        ("time", "历史"),
                        ("new", "新对话"),
                    ] {
                        if icon_button(u, key, title, 36.).clicked() {
                            match key {
                                "settings" => self.switch(Scene::Connections),
                                "time" => self.switch(Scene::History),
                                _ => cmd = Some(json!({"action":"new"})),
                            }
                        }
                    }
                });
            });
        });
        cmd
    }

    fn composer(&mut self, u: &mut Ui, data: &Value, home: bool) -> Option<Value> {
        let mut cmd = None;
        let label = st(&data["chat"]["label"]);
        let model = self.model_label(data);
        let hint = muted(u);
        let r = u.max_rect();
        let compact = r.height() < 90.;
        let narrow = r.width() < 510.;
        let radius = if home { 25 } else { 19 };
        let edge = outline(u, surface(u), true).color;
        let p = u.painter().clone();
        let shadow = p.with_clip_rect(r.expand(18.).intersect(u.ctx().screen_rect()));
        shadow.add(
            epaint::Shadow {
                offset: [0, 4],
                blur: 21,
                spread: 0,
                color: Color32::from_black_alpha(if u.visuals().dark_mode { 26 } else { 14 }),
            }
            .as_shape(r, CornerRadius::same(radius)),
        );
        p.rect_filled(r, radius, surface(u));
        let input = Rect::from_min_max(
            r.min + vec2(18., if compact { 2. } else { 10. }),
            r.right_bottom() - vec2(18., if compact { 40. } else { 53. }),
        );
        let mut text = region(u, "input", input);
        let send_key = text.input(|i| {
            i.key_pressed(Key::Enter) && i.modifiers.is_none() && !self.composing
                && !i.events.iter().any(|e|matches!(e, Event::Ime(_)))
        });
        for event in text.input(|i|i.events.clone()) {
            if let Event::Ime(ime) = event {
                self.composing = matches!(ime, egui::ImeEvent::Preedit(ref t) if !t.is_empty());
            }
        }
        let edit = ScrollArea::vertical().id_salt("draft-scroll").max_height(input.height())
            .auto_shrink([false, false]).show(&mut text, |u| {
                u.add(TextEdit::multiline(&mut self.draft)
                    .id_salt("assistant-message")
                    .return_key(KeyboardShortcut::new(Modifiers::SHIFT,Key::Enter))
                    .desired_rows(1)
                    .min_size(vec2(input.width()-10.,input.height()))
                    .font(FontId::proportional(if home { 17. } else { 16. }))
                    .frame(false).char_limit(1000)
                    .desired_width(u.available_width())
                    .hint_text(RichText::new(if home {
                        "描述照片，或问我一个问题"
                    } else {
                        "继续调整，或输入新要求"
                    }).color(hint)))
            }).inner;
        if self.focus_input {
            edit.request_focus();
            self.focus_input = false;
        }
        if edit.changed() {
            self.saving = Some(Instant::now());
        }
        let enter = edit.has_focus() && send_key;
        if !edit.has_focus() { self.composing = false; }
        p.rect_stroke(
            r,
            radius,
            Stroke::new(1_f32, if edit.has_focus() { accent(u) } else { edge }),
            StrokeKind::Inside,
        );
        let row = Rect::from_min_max(
            pos2(r.left() + 12., r.bottom() - if compact { 41. } else { 51. }),
            r.right_bottom() - vec2(12., if compact { 3. } else { 10. }),
        );
        let mut controls = region(u, "controls", row);
        let ready = !self.draft.trim().is_empty();
        controls.horizontal_centered(|u| {
            u.spacing_mut().item_spacing.x = 5.;
            if icon_button(u, "plus", "全部指令", 32.).clicked() {
                self.quick = !self.quick;
                self.chat_tab = self.quick;
            }
            u.separator();
            let (slot, _) = u.allocate_exact_size(vec2(22., 24.), Sense::hover());
            glyph(&p, slot.center(), "stack", hint, 19.);
            let space = (u.available_width() - if home && !narrow { 297. } else { 143. })
                .clamp(45., if label.chars().count() < 4 { 45. } else { 152. });
            u.add_sized(
                [space, 28.],
                Label::new(RichText::new(&label).size(14.).color(hint)).truncate(),
            )
            .on_hover_text(&label);
            u.with_layout(Layout::right_to_left(Align::Center), |u| {
                let (circle, send) = u.allocate_exact_size(
                    Vec2::splat(if compact { 33. } else { 38. }),
                    Sense::click(),
                );
                let fill = if ready { accent(u) } else { hint.gamma_multiply(0.55) };
                p.circle_filled(
                    circle.center(),
                    circle.width() / 2.,
                    if send.hovered() && ready {
                        fill.gamma_multiply(0.82)
                    } else {
                        fill
                    },
                );
                glyph(&p, circle.center(), "up", u.visuals().panel_fill, 21.);
                let send = send
                    .on_hover_text("Enter 发送 · Shift+Enter 换行")
                    .on_hover_cursor(CursorIcon::PointingHand);
                if ready && (send.clicked() || enter) {
                    cmd = Some(json!({"action":"chat","text":self.draft,"pictures":self.pictures}));
                }
                u.add_space(9.);
                if home && !narrow {
                    let button = u
                        .add(
                            Button::new(
                                RichText::new(if model.chars().count() > 18 {
                                    "当前模型"
                                } else {
                                    &model
                                })
                                .color(hint)
                                .size(14.),
                            )
                            .frame(false),
                        )
                        .on_hover_text(format!("{model} · 连接设置"));
                    if button.clicked() {
                        self.switch(Scene::Connections);
                    }
                }
                if home && !narrow {
                    u.add_space(13.);
                }
                if u.add_enabled(
                    ready && self.pictures.is_empty(),
                    Button::new(RichText::new("本机选片").size(14.).color(hint)).frame(false),
                )
                .on_hover_text("只执行本机指令，不发送给模型")
                .clicked()
                {
                    cmd = Some(json!({"action":"chat","offline":true,"text":self.draft}));
                }
            });
        });
        cmd
    }

    fn welcome(&mut self, u: &mut Ui, data: &Value) -> Option<Value> {
        let area = u.max_rect();
        let small = area.height() < 360. || area.width() < 540.;
        let width = (area.width() - 20.).clamp(280., 678.);
        let height = if small { 86. } else { 110. };
        let x = area.center().x;
        let y = area.top() + ((area.height() - if small { 218. } else { 264. }) * 0.43).max(0.);
        let ink = u.visuals().text_color();
        let hint = muted(u);
        u.painter().text(
            pos2(x, y + 19.),
            Align2::CENTER_CENTER,
            "今天想找什么照片？",
            crate::ui::heading(if small { 25. } else { 33. }),
            ink,
        );
        let field = Rect::from_min_size(
            pos2(x - width / 2., y + if small { 54. } else { 76. }),
            vec2(width, height),
        );
        let cmd = self.composer(&mut region(u, "compose", field), data, true);
        let gap = if small { 7. } else { 14. };
        let cw = ((width - 2. * gap) / 3.).min(146.);
        let top = field.bottom() + if small { 13. } else { 21. };
        for (i, (icon, label, sample)) in [
            ("search", "找照片", "找去年海边的日落，最多 12 张"),
            ("star", "挑选佳作", "优选照片"),
            ("book", "整理成册", "把这次旅行的照片整理成一本相册"),
        ]
        .into_iter()
        .enumerate()
        {
            let r = Rect::from_center_size(
                pos2(x + (i as f32 - 1.) * (cw + gap), top + 19.),
                vec2(cw, if small { 36. } else { 42. }),
            );
            let chip = u
                .interact(r, u.id().with(icon), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(sample);
            let hot = chip.hovered() || chip.has_focus();
            let p = u.painter();
            p.rect_filled(r, 22, layer(u, if hot {Layer::Message} else {Layer::Panel}));
            p.rect_stroke(
                r,
                22,
                Stroke::new(
                    1_f32,
                    if hot {
                        accent(u)
                    } else {
                        ink.gamma_multiply(0.17)
                    },
                ),
                StrokeKind::Inside,
            );
            let size = if cw < 116. { 13. } else { 15. };
            let show_icon = cw > 96.;
            if show_icon {
                let color = if i == 1 {
                    if u.visuals().dark_mode {
                        Color32::from_rgb(249, 190, 95)
                    } else {
                        Color32::from_rgb(174, 102, 18)
                    }
                } else {
                    accent(u)
                };
                glyph(
                    p,
                    r.center() - vec2(size * label.chars().count() as f32 * 0.5 + 4., 0.),
                    icon,
                    color,
                    19.,
                );
            }
            p.text(
                r.center() + vec2(if show_icon { 13. } else { 0. }, 0.),
                Align2::CENTER_CENTER,
                label,
                FontId::proportional(size),
                ink,
            );
            if chip.clicked() {
                self.draft = sample.into();
                self.focus_input = true;
                self.saving = Some(Instant::now());
            }
        }
        if area.bottom() - top > 77. {
            let y = area.bottom() - 19.;
            if width < 510. {
                let r = Rect::from_center_size(pos2(x, y), vec2(220., 30.));
                u.painter().text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    self.model_label(data),
                    FontId::proportional(14.),
                    accent(u),
                );
                if u.interact(r, u.id().with("model"), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    self.switch(Scene::Connections);
                }
            } else {
                glyph(u.painter(), pos2(x - 102., y), "lock", hint, 15.);
                u.painter().text(
                    pos2(x + 9., y),
                    Align2::CENTER_CENTER,
                    "发送给模型前，会先请你确认",
                    FontId::proportional(13.),
                    hint,
                );
            }
        }
        cmd
    }

    fn thread(&mut self, u: &mut Ui, data: &Value) -> Option<Value> {
        let chat = &data["chat"];
        let omitted = arr(&chat["omitted"]);
        let saved = !st(&chat["saved"]).is_empty();
        let mut cmd = None;
        let rect = u.available_rect_before_wrap();
        let scroll = ScrollArea::vertical()
            .stick_to_bottom(!self.quick)
            .id_salt(("conversation", st(&chat["sid"]), self.quick))
            .auto_shrink([false, false])
            .show(u, |u| {
                u.set_width(u.available_width());
                if self.quick {
                    if u.button("‹ 返回对话").clicked() {
                        self.quick = false;
                    }
                    u.add_space(10.);
                    u.heading("本机指令");
                    u.weak("点选示例即可修改。点「本机选片」可直接执行，不会发送给模型。");
                    for (label, examples) in [
                        (
                            "探索",
                            vec![
                                "往年今日",
                                "地点 武汉",
                                "文字 车票",
                                "人物 小明",
                                "找视频",
                                "最近活动",
                                "时间 2025-01-01 2025-12-31",
                            ],
                        ),
                        (
                            "整理",
                            vec![
                                "优选照片",
                                "查找重复",
                                "并排对比",
                                "推荐封面",
                                "检查日期",
                                "标签 旅行",
                                "智能相册 旅行时光 海边",
                            ],
                        ),
                        (
                            "画质",
                            vec![
                                "找低清照片",
                                "检查画质",
                                "增强建议",
                                "预览增强",
                                "批量增强 3 张",
                                "增强进度",
                            ],
                        ),
                        (
                            "浏览",
                            vec![
                                "打开页面 我的相册",
                                "切换瀑布流",
                                "从旧到新",
                                "播放幻灯片",
                                "放大第2张",
                                "旋转第1张",
                                "播放视频",
                                "跳到20秒",
                            ],
                        ),
                        (
                            "人物复核",
                            vec!["人物列表","复核人物 人物1","合影 人物1 人物2","移出人物 人物1 1","改归人物 人物1 人物2 1","补入人物 人物2 1"],
                        ),
                        (
                            "管理",
                            vec![
                                "图库占用",
                                "重复占用",
                                "手机连接状态",
                                "待备份数量",
                                "上次备份",
                                "最近操作",
                                "检查原图",
                                "导出去定位",
                            ],
                        ),
                    ] {
                        u.add_space(9.);
                        u.strong(label);
                        u.horizontal_wrapped(|u| {
                            for text in examples {
                                if u.button(text).clicked() {
                                    self.draft = text.into();
                                    self.quick = false;
                                    self.focus_input = true;
                                    self.saving = Some(Instant::now());
                                }
                            }
                        });
                    }

                    return;
                }
                for (turn_index, turn) in arr(&chat["turns"]).iter().enumerate() {
                    u.add_space(if turn_index == 0 {12.} else {26.});
                    u.with_layout(Layout::right_to_left(Align::TOP), |u| {
                        Frame::new()
                            .inner_margin(Margin::symmetric(16, 11))
                            .corner_radius(18)
                            .fill(layer(u, Layer::Message))
                            .stroke(outline(u, layer(u, Layer::Message), false))
                            .show(u, |u| {
                                let mut job = egui::text::LayoutJob::default();
                                job.append(&st(&turn["text"]), 0., TextFormat {
                                    font_id: FontId::proportional(16.),
                                    line_height: Some(23.),
                                    color: u.visuals().text_color(),
                                    ..Default::default()
                                });
                                job.wrap.max_width = u.available_width() * 0.86;
                                let width = u.fonts(|fonts| fonts.layout_job(job.clone()).size().x);
                                u.allocate_ui_with_layout(vec2(width.ceil()+1., 0.), Layout::top_down(Align::Min), |u|{
                                    u.add(Label::new(job).wrap().selectable(true));
                                });
                            });
                    });
                    u.with_layout(Layout::right_to_left(Align::TOP), |u| {
                        u.spacing_mut().item_spacing.x = 3.;
                        if !saved && !self.streaming && message_action(u, "pencil", "修改后重发").clicked() {
                            self.draft=st(&turn["text"]);
                            self.pictures.clear();
                            self.focus_input=true;
                            self.saving=Some(Instant::now());
                        }
                        markdown::copy(u,"复制原文",&st(&turn["text"]));
                    });
                    u.add_space(5.);
                    if !st(&turn["reply"]).is_empty() {
                        markdown::show(u, &st(&turn["reply"]));
                    } else if flag(&turn["pending"]) {
                        u.horizontal(|u|{u.spinner();u.weak("正在思考…");});
                    }
                    if !st(&turn["delta"]).is_empty() {
                        u.label(RichText::new(st(&turn["delta"])).size(14.).color(muted(u)));
                    }
                    let tools = arr(&turn["tools"]);
                    if !tools.is_empty() {
                        egui::CollapsingHeader::new(RichText::new(format!("已调用 {} 个相册工具",tools.len())).color(muted(u)).size(14.))
                            .id_salt(("tools", turn_index)).show(u, |u| {
                                for tool in tools {
                                    u.horizontal(|u|{
                                        let (r,_)=u.allocate_exact_size(Vec2::splat(18.),Sense::hover());
                                        glyph(u.painter(),r.center(),"check",accent(u),13.);
                                        u.label(RichText::new(st(tool)).size(14.));
                                    });
                                }
                            });
                    }
                    if !flag(&turn["pending"]) {
                        u.horizontal_wrapped(|u|{
                            u.spacing_mut().item_spacing.x = 3.;
                            markdown::copy(u,"复制回复",&st(&turn["reply"]));
                            if !st(&turn["usage"]).is_empty() {
                                u.add_space(7.);
                                u.label(RichText::new(st(&turn["usage"])).size(12.).color(muted(u)));
                            }
                        });
                    }
                }
                if !st(&data["conditions"]).is_empty() {
                    u.label(
                        RichText::new(st(&data["conditions"]))
                            .color(muted(u))
                            .size(14.),
                    );
                }
                if data["suggestion"].is_object() && !saved {
                    let proposal = &data["suggestion"];
                    u.label(format!(
                        "模型建议「{}」，选 {} 张。未送审的照片保持原选择。",
                        st(&proposal["title"]),
                        arr(&proposal["picks"]).len()
                    ));
                    if u.button("采用建议并复核").clicked() {
                        let mut ids = omitted.to_vec();
                        for id in arr(&proposal["reviewed"]) {
                            if !arr(&proposal["picks"]).contains(id) {
                                ids.push(id.clone());
                            }
                        }
                        cmd = Some(json!({"action":"omit","ids":ids,"title":proposal["title"]}));
                    }
                }
                if self.batch.is_object() {
                    Frame::group(u.style()).corner_radius(14).show(u, |u| {
                        u.strong(format!(
                            "{}  ·  {} / {}",
                            st(&self.batch["状态"]),
                            n(&self.batch["完成"]),
                            n(&self.batch["总数"])
                        ));
                        let pct = n(&self.batch["百分比"]);
                        u.add(ProgressBar::new(pct as f32 / 100.).show_percentage());
                        if flag(&self.batch["running"]) {
                            if let Some(eta) = self.batch["预计剩余秒"].as_i64() {
                                u.weak(format!("预计还需 {eta} 秒"));
                            }
                            if u.button("停止批量预览").clicked() {
                                cmd = Some(json!({"action":"stop_batch"}));
                            }
                        }
                        u.horizontal_wrapped(|u| {
                            for i in 0..n(&self.batch["完成"]) {
                                if u.button(format!("第 {} 张", i + 1)).clicked() {
                                    cmd = Some(json!({"action":"batch_state","image":i}));
                                }
                            }
                        });
                        if let Some(tex) = &self.batch_image {
                            u.label(format!("左侧原图    /    右侧 {}", self.batch_label));
                            u.add(egui::Image::new(tex).max_width(u.available_width()));
                        }
                    });
                }

                if !saved
                    && chat["proposal"] != "plan"
                    && arr(&chat["rows"]).len() > 3
                    && !arr(&chat["rows"]).iter().any(|r| flag(&r["video"]))
                {
                    u.add_space(16.);
                    if u.add(
                        Button::new(RichText::new("   再精简到 3 张   ").size(14.))
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::new(1_f32, muted(u).gamma_multiply(0.32)))
                            .corner_radius(18)
                            .min_size(vec2(0., 36.)),
                    )
                    .clicked()
                    {
                        self.draft = "缩到 3 张".into();
                        self.saving = Some(Instant::now());
                        self.focus_input = true;
                    }
                }
                u.add_space(13.);
                if self.jump {
                    u.scroll_to_cursor(Some(Align::BOTTOM));
                    self.jump = false;
                }
            });
        self.below = scroll.content_size.y - scroll.inner_rect.height() - scroll.state.offset.y > 25.;
        self.follow = !self.below;
        if self.below && !self.quick {
            let r=Rect::from_center_size(rect.center_bottom()-vec2(0.,21.),vec2(104.,32.));
            if u.put(r,Button::new("↓ 回到最新").corner_radius(16).fill(surface(u))).clicked(){
                self.jump=true;
                self.follow=true;
            }
        }
        cmd
    }

    fn draw_candidates(
        &mut self,
        u: &mut Ui,
        images: &mut Images,
        data: &Value,
        compact: bool,
    ) -> (Option<Value>, Option<String>) {
        let mut cmd = None;
        let mut open = None;
        let chat = &data["chat"];
        let rows = arr(&chat["rows"]);
        let omitted = arr(&chat["omitted"]);
        let saved = !st(&chat["saved"]).is_empty();
        let star = chat["proposal"] == "favorites";
        let planned = chat["proposal"] == "plan" && chat["plan"].is_object();
        let clips = rows.iter().any(|r| flag(&r["video"]));
        let can_use = self.active().is_some_and(|a| chat["provider"] == a["id"]);
        let connected = can_use || flag(&data["localModel"]) && st(&chat["provider"]).is_empty();
        let editable = !planned && !clips && !saved;
        let count = rows
            .iter()
            .filter(|r| {
                !omitted.contains(&r["id"])
                    && (!planned || arr(&chat["plan"]["ids"]).contains(&r["id"]))
            })
            .count();
        let title = if saved {
            st(&chat["saved"])
        } else if star {
            "待收藏".into()
        } else if planned {
            "待核对的操作".into()
        } else if self.album.is_empty() {
            "候选照片".into()
        } else {
            self.album.clone()
        };
        let area = u.max_rect();
        let pad = if compact {
            9.
        } else if area.width() < 400. {
            16.
        } else {
            24.
        };
        let h = if compact { 39. } else { 92. };
        let foot = if compact { 46. } else { 70. };
        let x = area.left() + pad;
        let width = area.width() - pad * 2.;
        if !compact {
            let fill = layer(u, Layer::Panel);
            u.painter().rect_filled(area, 18, fill);
            u.painter().rect_stroke(area, 18, outline(u,fill,false), StrokeKind::Inside);
        }
        let header = Rect::from_min_size(
            pos2(x, area.top() + if compact { 0. } else { 12. }),
            vec2(width, h),
        );
        let mut head = region(u, "candidate header", header);
        if !compact {
            head.horizontal(|u| {
                let tag = if saved {
                    "已创建"
                } else if clips {
                    "视频"
                } else {
                    "草稿"
                };
                let galley = u.painter().layout_no_wrap(
                    title.clone(),
                    crate::ui::heading(21.),
                    u.visuals().text_color(),
                );
                let max_width = (u.available_width() - 79.).max(60.);
                u.add_sized(
                    [galley.size().x.min(max_width), 31.],
                    Label::new(RichText::new(&title).font(crate::ui::heading(21.))).truncate(),
                )
                .on_hover_text(&title);
                Frame::new()
                    .fill(accent(u).gamma_multiply(0.11))
                    .inner_margin(Margin::symmetric(9, 4))
                    .corner_radius(7)
                    .show(u, |u| {
                        u.label(RichText::new(tag).size(13.).color(accent(u)));
                    });
            });
        }
        head.horizontal(|u| {
            let label = if clips {
                format!("{} 段视频", rows.len())
            } else {
                format!("已选 {count} 张")
            };
            u.label(RichText::new(label).size(14.).color(muted(u)));
            u.with_layout(Layout::right_to_left(Align::Center), |u| {
                if editable {
                    let all = count == rows.len();
                    if u.add(
                        Button::new(
                            RichText::new(if all { "全部取消" } else { "全选" })
                                .color(accent(u))
                                .size(14.),
                        )
                        .frame(false),
                    )
                    .clicked()
                    {
                        let ids = if all {
                            rows.iter().map(|r| r["id"].clone()).collect()
                        } else {
                            Vec::new()
                        };
                        cmd = Some(json!({"action":"omit","ids":ids,"title":title}));
                        self.pictures.clear();
                    }
                }
                if compact {
                    u.add(Label::new(RichText::new(&title).size(14.)).truncate());
                }
            });
        });
        let grid = Rect::from_min_max(
            pos2(x, area.top() + h),
            pos2(x + width, (area.bottom() - foot).max(area.top() + h + 24.)),
        );
        let mut grid_ui = region(u, "candidate gallery", grid);
        grid_ui.spacing_mut().item_spacing = vec2(11., 11.);
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .id_salt(("photos", st(&chat["sid"])))
            .show(&mut grid_ui, |u| {
                if planned {
                    u.label(st(&chat["plan"]["summary"]));
                }
                let columns = if compact {
                    (width / 142.).floor().clamp(2., 4.) as usize
                } else if rows.len() == 1 {
                    1
                } else if width >= 630. {
                    3
                } else {
                    2
                };
                let size =
                    ((u.available_width() - 11. * (columns - 1) as f32) / columns as f32).floor();
                for (j, line) in rows.chunks(columns).enumerate() {
                    u.horizontal(|u| {
                        for (i, r) in line.iter().enumerate() {
                            let id = st(&r["id"]);
                            let (tile, _) = u.allocate_exact_size(
                                vec2(size, (size * 0.765).min(if compact { 140. } else { 325. })),
                                Sense::hover(),
                            );
                            if !u.is_rect_visible(tile) {
                                continue;
                            }
                            let valid =
                                images.versions.get(&id).is_some_and(|v| r["version"] == *v);
                            if valid {
                                thumb(u, images, &id, tile, None);
                            } else {
                                u.painter().rect_filled(
                                    tile,
                                    14,
                                    u.visuals().widgets.inactive.weak_bg_fill,
                                );
                                u.painter().text(
                                    tile.center(),
                                    Align2::CENTER_CENTER,
                                    "已变化，请重选",
                                    FontId::proportional(13.),
                                    muted(u),
                                );
                            }
                            let key = u.id().with(&id);
                            let tick = tile.right_top() + vec2(-21., 21.);
                            let badge = tile.left_top() + vec2(22., 21.);
                            let more = tile.right_bottom() - vec2(22., 21.);
                            let hit = |pt| Rect::from_center_size(pt, Vec2::splat(38.));
                            let checked = !omitted.contains(&r["id"])
                                && (!planned || arr(&chat["plan"]["ids"]).contains(&r["id"]));
                            let preview = u
                                .interact(tile, key, Sense::click())
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text(st(&r["reason"]));
                            let p = u.painter().clone();
                            if valid && preview.clicked() {
                                open = Some(id.clone());
                            }
                            if !checked {
                                p.rect_filled(tile, 18, Color32::from_black_alpha(112));
                            }
                            p.rect_filled(
                                Rect::from_center_size(badge, vec2(28., 22.)),
                                10,
                                Color32::from_black_alpha(145),
                            );
                            p.text(
                                badge,
                                Align2::CENTER_CENTER,
                                (1 + j * columns + i).to_string(),
                                FontId::proportional(13.),
                                Color32::WHITE,
                            );
                            if valid && checked {
                                let last = arr(&chat["turns"]).last();
                                let tag = if let Some(i) = self.pictures.iter().position(|k| k == &id) {
                                    format!("待发图 {}", i + 1)
                                } else if let Some((turn, i)) = last.and_then(|turn| {
                                    arr(&turn["pictureOrder"]).iter().position(|k| k == &id).map(|i| (turn, i))
                                }) {
                                    if turn["suggested"] == id {
                                        format!("图 {} 推荐", i + 1)
                                    } else {
                                        format!("看图 {}", i + 1)
                                    }
                                } else {
                                    String::new()
                                };
                                if !tag.is_empty() && tile.width() >= 120. {
                                    let pos = tile.left_bottom() + vec2(40., -21.);
                                    p.rect_filled(Rect::from_center_size(pos, vec2(66., 24.)), 12,
                                                  Color32::from_black_alpha(180));
                                    p.text(pos, Align2::CENTER_CENTER, tag, FontId::proportional(13.), Color32::WHITE);
                                }
                            }
                            if editable && valid {
                                let mark = u
                                    .interact(hit(tick), key.with("chosen"), Sense::click())
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text(if checked { "取消选择" } else { "选中" });
                                p.circle_filled(
                                    tick,
                                    11.,
                                    if checked {
                                        accent(u)
                                    } else {
                                        Color32::from_black_alpha(115)
                                    },
                                );
                                p.circle_stroke(
                                    tick,
                                    11.,
                                    Stroke::new(
                                        if mark.hovered() { 2.5_f32 } else { 1.5_f32 },
                                        Color32::WHITE,
                                    ),
                                );
                                if checked {
                                    glyph(&p, tick, "check", u.visuals().panel_fill, 15.);
                                }
                                if mark.clicked() {
                                    let mut next = omitted.to_vec();
                                    if checked {
                                        next.push(r["id"].clone());
                                        self.pictures.retain(|x| x != &id);
                                    } else {
                                        next.retain(|v| v != &r["id"]);
                                    }
                                    cmd = Some(json!({"action":"omit","ids":next,"title":title}));
                                    open = None;
                                }
                                let picked = self.pictures.contains(&id);
                                let menu = u
                                    .interact(hit(more), key.with("details"), Sense::click())
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text("更多选项");
                                p.rect_filled(
                                    Rect::from_center_size(more, vec2(31., 24.)),
                                    12,
                                    if picked {
                                        accent(u)
                                    } else {
                                        Color32::from_black_alpha(145)
                                    },
                                );
                                for n in [-1., 0., 1.] {
                                    p.circle_filled(
                                        more + vec2(n * 5.5, 0.),
                                        1.5,
                                        if picked {
                                            u.visuals().panel_fill
                                        } else {
                                            Color32::WHITE
                                        },
                                    );
                                }
                                if menu.clicked() {
                                    u.memory_mut(|m| m.toggle_popup(menu.id));
                                    open = None;
                                }
                                egui::popup_below_widget(
                                    u,
                                    menu.id,
                                    &menu,
                                    PopupCloseBehavior::CloseOnClickOutside,
                                    |u| {
                                        u.set_min_width(145.);
                                        u.label(st(&r["reason"]));
                                        if connected
                                            && checked
                                            && u.add_enabled(
                                                picked || self.pictures.len() < 3,
                                                Button::new(if picked {
                                                    "取消看图"
                                                } else {
                                                    "让模型看图"
                                                }),
                                            )
                                            .clicked()
                                        {
                                            if picked {
                                                self.pictures.retain(|x| x != &id);
                                            } else {
                                                self.pictures.push(id.clone());
                                            }
                                            u.memory_mut(|m| m.close_popup());
                                        }
                                        if u.button("排除并补选").clicked() {
                                            cmd = Some(json!({"action":"exclude","id":id}));
                                            u.memory_mut(|m| m.close_popup());
                                        }
                                    },
                                );
                            }
                        }
                    });
                }
            });
        let bottom = Rect::from_min_size(pos2(x, area.bottom() - foot), vec2(width, foot));
        let mut bar = region(u, "candidate controls", bottom);
        bar.horizontal_centered(|u| {
            if saved {
                u.label("已创建虚拟相册，手机尚未确认同步");
            } else if clips {
                u.label("点视频可直接播放");
            } else {
                u.spacing_mut().button_padding = vec2(8., 5.);
                if planned {
                    if u.button("放弃方案").clicked() {
                        cmd = Some(json!({"action":"dismiss_plan"}));
                    }
                } else if !self.pictures.is_empty() {
                    if u.button(format!("清空待发小图 · {}", self.pictures.len()))
                        .clicked()
                    {
                        self.pictures.clear();
                    }
                } else if can_use {
                    if u.add(
                        Button::new(RichText::new("请模型复核文字").color(muted(u)).size(14.))
                            .frame(false),
                    )
                    .clicked()
                    {
                        cmd = Some(json!({"action":"prepare"}));
                    }
                } else {
                    let (r, _) = u.allocate_exact_size(vec2(18., 20.), Sense::hover());
                    glyph(u.painter(), r.center(), "lock", muted(u), 16.);
                    u.label(RichText::new("原图保留").size(14.).color(muted(u)));
                }
                u.with_layout(Layout::right_to_left(Align::Center), |u| {
                    let label = if planned {
                        "核对操作"
                    } else if star {
                        "核对收藏"
                    } else {
                        "核对成册"
                    };
                    if u.add_enabled(
                        planned || count > 0,
                        Button::new(RichText::new(label).size(16.).color(u.visuals().panel_fill))
                            .fill(accent(u))
                            .stroke(Stroke::NONE)
                            .corner_radius(12)
                            .min_size(vec2(
                                if compact { 108. } else { 126. },
                                if compact { 36. } else { 43. },
                            )),
                    )
                    .clicked()
                    {
                        self.switch(Scene::Confirm);
                    }
                });
            }
        });
        (cmd, open)
    }
    fn confirmation(
        &mut self,
        u: &mut Ui,
        images: &mut Images,
        data: &Value,
    ) -> (Option<Value>, Option<String>) {
        let mut cmd = None;
        let mut open = None;
        let chat = &data["chat"];
        let rows = arr(&chat["rows"]);
        let omitted = arr(&chat["omitted"]);
        let plan = &chat["plan"];
        let planned = chat["proposal"] == "plan" && plan.is_object();
        let star = chat["proposal"] == "favorites";
        let chosen: Vec<_> = rows
            .iter()
            .filter(|r| {
                !omitted.contains(&r["id"]) && (!planned || arr(&plan["ids"]).contains(&r["id"]))
            })
            .map(|r| st(&r["id"]))
            .collect();

        let room = u.available_height();
        ScrollArea::vertical()
            .id_salt(("check", st(&chat["sid"])))
            .auto_shrink([false, false])
            .max_height((room - 105.).max(60.))
            .show(u, |u| {
                if planned {
                    u.heading("核对操作");
                    u.label(st(&plan["summary"]));
                    if !chosen.is_empty() {
                        u.strong(format!("将处理下方 {} 张照片", chosen.len()));
                    }
                } else if star {
                    u.heading(format!("核对收藏 · {} 张", chosen.len()));
                } else {
                    u.heading(format!("核对入册照片 · {} 张", chosen.len()));
                    u.label("只创建虚拟相册，原件留在原处。手机需连接电脑更新预览。");
                }
                let columns = ((u.available_width() + 10.) / 160.).floor().clamp(1., 5.) as usize;
                let w = ((u.available_width() - u.spacing().item_spacing.x * (columns - 1) as f32)
                    / columns as f32)
                    .min(196.)
                    .floor();
                let visible: Vec<_> = rows
                    .iter()
                    .filter(|r| chosen.contains(&st(&r["id"])))
                    .collect();
                for (j, chunk) in visible.chunks(columns).enumerate() {
                    u.horizontal_top(|u| {
                        for (i, r) in chunk.iter().enumerate() {
                            let id = st(&r["id"]);
                            u.push_id(&id, |u| {
                                u.vertical(|u| {
                                    u.set_width(w);
                                    let (rect, res) =
                                        u.allocate_exact_size(vec2(w, w * 0.76), Sense::click());
                                    let valid = images
                                        .versions
                                        .get(&id)
                                        .is_some_and(|v| r["version"] == *v);
                                    if valid && u.is_rect_visible(rect) {
                                        thumb(u, images, &id, rect, None);
                                    }
                                    if valid && res.clicked() {
                                        open = Some(id.clone());
                                    }
                                    let badge = Rect::from_min_size(
                                        rect.min + vec2(7., 7.),
                                        vec2(25., 22.),
                                    );
                                    u.painter().rect_filled(
                                        badge,
                                        9,
                                        Color32::from_black_alpha(155),
                                    );
                                    u.painter().text(
                                        badge.center(),
                                        Align2::CENTER_CENTER,
                                        (1 + j * columns + i).to_string(),
                                        FontId::proportional(13.),
                                        Color32::WHITE,
                                    );
                                    if !valid {
                                        u.weak("已变化，请重选");
                                    } else {
                                        u.weak(st(&r["reason"]));
                                    }
                                })
                            });
                        }
                    });
                }
            });
        u.separator();
        u.horizontal_wrapped(|u| {
                if !star && !planned{u.label("相册名");
                u.add(
                    TextEdit::singleline(&mut self.album)
                        .char_limit(64)
                        .desired_width(206.),
                );
                }
                if u.button("返回调整").clicked() {
                    self.switch(Scene::Chat);
                }
                if u.add_enabled(
                    planned || (star || !self.album.trim().is_empty()) && !chosen.is_empty(),
                    primary(u, if planned{"确认执行"}else if star{"确认收藏"}else{"确认成册"}, false),
                )
                .clicked()
                {
                    cmd = Some(if planned{json!({"action":"confirm_plan","plan":plan,"agree":true})}
                    else{json!({"action":if star{"confirm_favorites"}else{"confirm"},"ids":chosen,"title":self.album})});
                }
            });

        (cmd, open)
    }

    fn draw(&mut self, u: &mut Ui, images: &mut Images, token: &str) -> Option<String> {
        u.spacing_mut().button_padding = vec2(10., 7.);
        u.spacing_mut().item_spacing = vec2(7., 6.);
        let field_color = layer(u, Layer::Input);
        u.visuals_mut().extreme_bg_color = field_color;
        let was_review = self.scene == Scene::Review;
        let mut data = self.state.clone();
        if self.streaming || self.direct {
            let question = st(&data["review"]["question"]);
            let text = if self.draft.trim().is_empty() {question} else {self.draft.clone()};
            if let Some(turns) = data["chat"]["turns"].as_array_mut() {
                turns.push(json!({"text":text,"reply":self.partial,"pending":true}));
            }
        }
        let chat = &data["chat"];
        let busy = self
            .pending
            .as_ref()
            .is_some_and(|j| !matches!(j.action.as_str(), "draft" | "batch_state"));
        // Do not flash the previous session's thumbnails during a scoped entry.
        if self.scope.is_some() && (self.loaded || self.note.is_empty())
            || self.pending.as_ref().is_some_and(|j| j.action == "new")
        {
            u.spinner();
            return None;
        }
        let results = self.scene == Scene::Chat
            && (!arr(&chat["rows"]).is_empty() || chat["proposal"] == "plan");
        let home =
            self.scene == Scene::Chat && !results && !self.quick && arr(&chat["turns"]).is_empty();
        let mut open = None;
        let area = u.available_rect_before_wrap();
        let split = results && area.width() >= 696. && area.height() > 305.;
        let x = if split {
            area.left() + (area.width() * 0.512).floor()
        } else {
            area.right()
        };
        let pad = if x - area.left() < 415. { 10. } else { 20. };
        let head = Rect::from_min_max(area.min + vec2(pad, 0.), pos2(x - pad, area.top() + 55.));
        // Fade only the artwork behind the toolbar, preserving a single continuous canvas.
        if u.visuals().widgets.inactive.weak_bg_fill.a()<255 {
            let mut mesh=Mesh::default();
            let panel=u.visuals().panel_fill;
            let w=u.ctx().screen_rect();
            for (dy,opacity) in [(-36.,0.80),(54.,0.80),(126.,0.)] {
                for x in [w.left(),w.right()] {
                    mesh.colored_vertex(pos2(x,area.top()+dy),panel.gamma_multiply(opacity));
                }
            }
            for a in [0,2]{mesh.add_triangle(a,a+1,a+2);mesh.add_triangle(a+1,a+2,a+3);}
            u.painter().add(Shape::mesh(mesh));
        }
        let mut cmd = self.header(&mut region(u, "header", head), &data, home, busy, token);
        if !self.loaded {
            let mut part = region(
                u,
                "loading",
                Rect::from_min_max(head.left_bottom(), area.max),
            );
            if busy {
                part.spinner();
            } else {
                part.label(&self.note);
                if part.button("重新载入").clicked() {
                    self.send(u.ctx(), token, json!({"action":"open"}));
                }
            }
            return None;
        }
        let mut top = head.bottom() + 5.;
        if !self.note.is_empty() {
            let mut note = region(
                u,
                "notice",
                Rect::from_min_max(head.left_bottom(), pos2(x - pad, area.bottom())),
            );
            let height = note
                .add(Label::new(RichText::new(&self.note).color(accent(&note)).size(14.)).wrap())
                .rect
                .height();
            top += height + 6.;
        }
        let inset = if !results && !home && self.scene == Scene::Chat {
            ((x - area.left() - 800.) / 2.).max(pad)
        } else {pad};
        let left = Rect::from_min_max(pos2(area.left() + inset, top), pos2(x - inset, area.bottom()));
        if self.scene == Scene::Chat {
            let mut body = region(u, "main", left);
            if busy && !self.streaming && !self.direct {
                body.disable();
            }
            if home {
                if let Some(v) = self.welcome(&mut body, &data) {
                    cmd = Some(v);
                }
            } else {
                let saved = !st(&chat["saved"]).is_empty();
                let tiny = left.height() < 345.;
                let compose_height = if saved {
                    0.
                } else if tiny {
                    82.
                } else {
                    let lines = self.draft.lines().count().max(self.draft.chars().count() / 32 + 1);
                    112. + (lines.saturating_sub(2).min(3) as f32 * 20.).min((left.height()-370.).max(0.))
                };
                let compose = Rect::from_min_size(
                    pos2(left.left(), left.bottom() - compose_height - 7.),
                    vec2(left.width(), compose_height),
                );
                if results && !split {
                    let tabs = Rect::from_min_size(left.min, vec2(left.width(), 34.));
                    let mut tabs = region(&mut body, "tabs", tabs);
                    tabs.horizontal(|u| {
                        if u.add(crate::ui::toggle_button(u, "对话", self.chat_tab))
                            .clicked()
                        {
                            self.chat_tab = true;
                        }
                        if u.add(crate::ui::toggle_button(
                            u,
                            format!("候选 · {}", arr(&chat["rows"]).len()),
                            !self.chat_tab,
                        ))
                        .clicked()
                        {
                            self.chat_tab = false;
                            self.quick = false;
                        }
                    });
                    top += 37.;
                }
                let content = Rect::from_min_max(
                    pos2(left.left(), top),
                    pos2(left.right(), compose.top() - 7.),
                );
                if split || !results || self.chat_tab {
                    let mut pane = region(&mut body, "dialogue", content);
                    if let Some(v) = self.thread(&mut pane, &data) {
                        cmd = Some(v);
                    }
                }
                if results && (split || !self.chat_tab) {
                    let gallery = if split {
                        Rect::from_min_max(pos2(x, area.top()), area.max)
                    } else {
                        content
                    };
                    let mut pane = region(u, "candidates", gallery);
                    if busy {
                        pane.disable();
                    }
                    let (action, id) = self.draw_candidates(&mut pane, images, &data, !split);
                    if action.is_some() {
                        cmd = action;
                    }
                    open = id;
                }
                if self.streaming || self.direct {
                    let mut bar = region(&mut body, "generating", compose);
                    bar.horizontal_centered(|u| {
                        u.spinner();
                        u.weak(if self.partial.is_empty() {"正在等待模型回复…"} else {"正在生成…"});
                        u.with_layout(Layout::right_to_left(Align::Center), |u| {
                            let stopped = self.pending.as_ref().is_some_and(|j|j.stopped);
                            if u.add_enabled(!stopped,Button::new(if stopped {"正在停止"}else{"停止生成"})).clicked() { self.stop(token); }
                        });
                    });
                } else if !saved {
                    let mut field = region(&mut body, "compose", compose);
                    if let Some(v) = self.composer(&mut field, &data, false) {
                        cmd = Some(v);
                    }
                }
            }
        } else {
            let w = left.width().min(752.);
            let rect = Rect::from_center_size(left.center(), vec2(w, left.height()));
            let fill = u.visuals().panel_fill;
            u.painter().rect_filled(rect, 16, fill);
            u.painter().rect_stroke(rect, 16, outline(u,fill,false),StrokeKind::Inside);
            let mut page = region(u, "assistant details", rect.shrink(if w<500. {8.} else {15.}));
            if busy {
                page.disable();
            }
            if self.scene == Scene::Confirm {
                let (action, id) = self.confirmation(&mut page, images, &data);
                if action.is_some() {
                    cmd = action;
                }
                open = id;
            } else if let Some(action) = self.settings(&mut page, &data) {
                cmd = Some(action);
            }
        }
        if was_review && self.scene != Scene::Review && cmd.is_none() {
            cmd = Some(json!({"action":"cancel_review"}));
        }
        if let Some(body) = cmd {
            if self.pending.is_none() {
                self.send(u.ctx(), token, body);
            } else {
                self.note = "正在保存草稿，请再点一次".into();
            }
        }
        open
    }
}

impl App {
    pub(super) fn assistant_scope(&mut self, selected: bool) {
        if self.assistant.pending.is_some(){
            self.say("助手正在处理上一条消息，完成后可更换范围");
            return;
        }
        let ids: Vec<_> = self
            .filtered
            .iter()
            .map(|&i| &self.photos[i])
            .filter(|p| !p.video && (!selected || self.selection.contains(&p.id)))
            .map(|p| p.id.clone())
            .collect();
        if ids.is_empty() {
            self.say("请先选择照片");
            return;
        }
        self.assistant.scope =
            Some(json!({"action":"new","kind":if selected{"selected"}else{"album"},"ids":ids}));
        self.finish_selection();
        self.go(Assistant);
    }
    pub(super) fn assistant_idea(&mut self, u: &mut Ui) {
        if self.assistant.pending.is_some() || !self.album.is_empty() {
            return;
        }
        if self.assistant.ideas_revision.as_ref() != Some(&self.revision) {
            self.assistant.ideas_revision = Some(self.revision.clone());
            self.assistant.idea = Value::Null;
            self.assistant
                .send(u.ctx(), &self.preview_token, json!({"action":"ideas"}));
            return;
        }
        let idea = &self.assistant.idea;
        if !idea.is_object() {
            return;
        }
        let code = idea["code"].clone();
        let label = format!(
            "成册建议 · {} · {} 张",
            st(&idea["title"]),
            arr(&idea["ids"]).len()
        );
        if u.button(label).on_hover_text(format!("依据{}，仅在电脑本地分析。点击查看并调整选片。", st(&idea["source"]))).clicked() {
            self.assistant.scope = Some(json!({"action":"new","idea":code}));
            self.assistant.idea = Value::Null;
            self.go(Assistant);
        } else if u.small_button("忽略建议").clicked() {
            self.assistant.send(
                u.ctx(),
                &self.preview_token,
                json!({"action":"ignore","code":code}),
            );
        }
    }
    pub(super) fn enter_assistant(&mut self) {
        self.go(Assistant);
    }
    pub(super) fn assistant_all(&mut self) {
        if self.assistant.pending.is_some() {
            self.go(Assistant);
            return;
        }
        self.assistant.scope = Some(json!({"action":"new"}));
        self.go(Assistant);
    }
    pub(super) fn assistant_tick(&mut self, c: &Context) {
        self.assistant.poll_stream(c, &self.preview_token);
        if self.assistant.advance(c,&self.preview_token) {
            if self.mode == Assistant && self.view.is_none() {
                self.filtered = self.assistant.indices(&self.index);
                self.apply_tools();
                if let Some(id) = self.assistant.state["focus"].as_str() {
                    if let Some(j) = self.filtered.iter().position(|&i| self.photos[i].id == id) {
                        self.open(j, true);
                    }
                }
            }
            if flag(&self.assistant.state["created"]) {
                if self.mode==People {self.client.get("people");}
                self.client.get("library");
            }
        }
        let here = self.mode == Assistant && self.ready;
        if !here && self.assistant.was_here && self.assistant.scene==Scene::Edit {
            self.assistant.switch(Scene::Connections);
        }
        self.assistant.was_here = here;
        if here
            && self.assistant.pending.is_none()
            && self.assistant.saving.is_none()
            && flag(&self.assistant.batch["running"])
            && self.assistant.scene == Scene::Chat
        {
            if self
                .assistant
                .batch_next
                .is_none_or(|t| t.elapsed() > Duration::from_millis(600))
            {
                self.assistant.batch_next = Some(Instant::now());
                self.assistant
                    .send(c, &self.preview_token, json!({"action":"batch_state"}));
            }
            c.request_repaint_after(Duration::from_millis(320));
        }
        if self.assistant.pending.is_none() {
            if here && !self.assistant.loaded && self.assistant.note.is_empty() {
                self.assistant
                    .send(c, &self.preview_token, json!({"action":"open"}));
            } else if here && self.assistant.loaded && self.assistant.scope.is_some() {
                let body = self.assistant.scope.take().unwrap();
                self.assistant.send(c, &self.preview_token, body);
            } else if let Some(at) = self.assistant.saving {
                let wait = Duration::from_millis(450).saturating_sub(at.elapsed());
                if wait.is_zero() {
                    let body = json!({"action":"draft","text":self.assistant.draft});
                    self.assistant.send(c, &self.preview_token, body);
                } else {
                    c.request_repaint_after(wait);
                }
            }
        }
    }
    pub(super) fn assistant_page(&mut self, u: &mut Ui) {
        let width = u.available_width().min(1220.);
        let pad = ((u.available_width() - width) * 0.5).max(0.);
        let open = u
            .scope_builder(
                UiBuilder::new().max_rect(Rect::from_min_size(
                    u.cursor().min + vec2(pad, 0.),
                    vec2(width, u.available_height()),
                )),
                |u| {
                    u.set_width(width);
                    self.assistant
                        .draw(u, &mut self.images, &self.preview_token)
                },
            )
            .inner;
        if let Some(key) = open {
            if let Some(j) = self.filtered.iter().position(|i| self.photos[*i].id == key) {
                self.open(j, true);
            }
        }
    }
}

// Opaque tints keep the same hierarchy even over the Aurora light field.
#[derive(Clone, Copy)]
enum Layer { Panel, Message, Input, Code }

fn layer(u: &Ui, kind: Layer) -> Color32 {
    let dark = u.visuals().dark_mode;
    let base = u.visuals().panel_fill;
    let tint = accent(u);
    let mix = match (kind, dark) {
        (Layer::Message, true) => 0.135,
        (Layer::Message, false) => 0.115,
        (Layer::Panel, true) => 0.042,
        (Layer::Panel, false) => 0.065,
        (Layer::Code, true) => 0.078,
        (Layer::Code, false) => 0.084,
        (Layer::Input, true) => 0.098,
        (Layer::Input, false) => 0.025,
    };
    base.lerp_to_gamma(tint, mix)
}

fn outline(u: &Ui, color: Color32, strong: bool) -> Stroke {
    let amount = match (strong, u.visuals().dark_mode) {
        (true, true) => 0.24,
        (true, false) => 0.23,
        (false, true) => 0.11,
        (false, false) => 0.105,
    };
    Stroke::new(1_f32, color.lerp_to_gamma(u.visuals().text_color(), amount))
}

fn surface(u: &Ui) -> Color32 {
    layer(u, Layer::Input)
}

fn decode_preview(c: &Context, s: &str) -> Option<TextureHandle> {
    if s.len() > 6_000_000 || !s.is_ascii() {
        return None;
    }
    let bytes: Option<Vec<_>> = s
        .as_bytes()
        .chunks_exact(2)
        .map(|x| u8::from_str_radix(std::str::from_utf8(x).ok()?, 16).ok())
        .collect();
    let im = image::load_from_memory(&bytes?).ok()?;
    let size = [im.width() as usize, im.height() as usize];
    Some(c.load_texture(
        "batch",
        ColorImage::from_rgba_unmultiplied(size, im.to_rgba8().as_raw()),
        TextureOptions::LINEAR,
    ))
}

fn region(u: &mut Ui, key: &str, rect: Rect) -> Ui {
    let mut page = u.new_child(
        UiBuilder::new()
            .id_salt(key)
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
    );
    page.set_clip_rect(rect.intersect(u.clip_rect()));
    page
}
fn message_action(u: &mut Ui, key: &str, label: &str) -> Response {
    let (r, res) = u.allocate_exact_size(Vec2::splat(30.), Sense::click());
    res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, u.is_enabled(), label));
    let hot = res.hovered() || res.has_focus();
    if hot {
        u.painter().rect_filled(r, 8, layer(u, Layer::Message));
    }
    let ink = if key == "check" {accent(u)} else if hot {u.visuals().text_color()} else {muted(u)};
    glyph(u.painter(),r.center(),key,ink,18.);
    res.on_hover_text(label).on_hover_cursor(CursorIcon::PointingHand)
}

fn icon_button(u: &mut Ui, key: &str, label: &str, size: f32) -> Response {
    let (r, res) = u.allocate_exact_size(Vec2::splat(size), Sense::click());
    res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, u.is_enabled(), label));
    if res.hovered() || res.has_focus() {
        u.painter()
            .rect_filled(r, 10, u.visuals().widgets.hovered.weak_bg_fill);
    }
    glyph(u.painter(), r.center(), key, u.visuals().text_color(), 21.);
    res.on_hover_text(label)
        .on_hover_cursor(CursorIcon::PointingHand)
}
fn glyph(p: &Painter, pt: Pos2, name: &str, color: Color32, size: f32) {
    let sc = size / 24.;
    let a = |x: f32, y: f32| pt + vec2((x - 12.) * sc, (y - 12.) * sc);
    let pen = Stroke::new(1.8_f32 * sc, color);
    let ln = |v: &[(f32, f32)]| {
        p.add(Shape::line(v.iter().map(|&(x, y)| a(x, y)).collect(), pen));
    };
    let ring = |x, y, r: f32| {
        p.circle_stroke(a(x, y), r * sc, pen);
    };
    let bx = |x, y, w, h, r: f32| {
        p.rect_stroke(
            Rect::from_min_size(a(x, y), vec2(w, h) * sc),
            r * sc,
            pen,
            StrokeKind::Middle,
        );
    };
    let dot = |x, y, r: f32| {
        p.circle_filled(a(x, y), r * sc, color);
    };
    match name {
        "copy" => {
            bx(8., 8., 13., 13., 2.8);
            ln(&[(5.,16.), (4.,16.), (3.,15.), (3.,5.), (3.5,3.7), (5.,3.), (15.,3.), (16.,4.), (16.,5.)]);
        }
        "pencil" => {
            ln(&[(3.,21.), (4.3,15.8), (16.6,3.5), (18.,3.), (19.4,3.5), (20.5,4.6),
                  (21.,6.), (20.5,7.4), (8.2,19.7), (3.,21.)]);
            ln(&[(14.7,5.4), (18.6,9.3)]);
        }
        "search" => {
            ring(10.3, 10.3, 7.);
            ln(&[(15.3, 15.3), (21., 21.)]);
        }
        "new" => {
            ln(&[
                (17., 3.),
                (21., 7.),
                (11., 17.),
                (6., 18.),
                (7., 13.),
                (17., 3.),
            ]);
            ln(&[
                (11., 4.),
                (5., 4.),
                (3., 6.),
                (3., 19.),
                (5., 21.),
                (18., 21.),
                (20., 19.),
                (20., 13.),
            ]);
        }
        "time" => {
            ring(12., 12., 9.);
            ln(&[(12., 6.5), (12., 12.), (16., 14.5)]);
        }
        "settings" => {
            ln(&[(2., 7.), (6., 7.)]);
            ring(9., 7., 2.8);
            ln(&[(12., 7.), (22., 7.)]);
            ln(&[(2., 17.), (12., 17.)]);
            ring(15., 17., 2.8);
            ln(&[(18., 17.), (22., 17.)]);
        }
        "up" => {
            ln(&[(12., 21.), (12., 3.)]);
            ln(&[(4., 11.), (12., 3.), (20., 11.)]);
        }
        "right" => {
            ln(&[(3., 12.), (21., 12.)]);
            ln(&[(13., 4.), (21., 12.), (13., 20.)]);
        }
        "down" => ln(&[(6., 9.), (12., 15.), (18., 9.)]),
        "plus" => {
            ln(&[(12., 3.), (12., 21.)]);
            ln(&[(3., 12.), (21., 12.)]);
        }
        "stack" => {
            bx(6., 3., 15., 15., 3.);
            ln(&[(2., 7.), (2., 18.), (5., 21.), (17., 21.)]);
            ln(&[(6., 15.), (11., 10.), (14., 13.), (16., 11.), (21., 16.)]);
            dot(16., 7., 1.5);
        }
        "image" => {
            bx(2., 3., 20., 18., 4.);
            ln(&[(2., 17.), (9., 10.), (16., 17.)]);
            ln(&[(14., 15.), (17., 12.), (22., 17.)]);
            dot(16., 8., 1.8);
        }
        "book" => {
            bx(4., 2., 16., 20., 3.);
            ln(&[(8., 3.), (8., 21.)]);
            ln(&[(11., 8.), (17., 8.)]);
        }
        "star" => {
            ln(&[
                (10., 3.),
                (12.3, 9.7),
                (19., 12.),
                (12.3, 14.3),
                (10., 21.),
                (7.7, 14.3),
                (1., 12.),
                (7.7, 9.7),
                (10., 3.),
            ]);
            ln(&[(19., 1.), (19., 8.)]);
            ln(&[(15.5, 4.5), (22.5, 4.5)]);
        }
        "check" => ln(&[(4., 12.), (10., 18.), (21., 5.)]),
        "lock" => {
            bx(5., 10., 14., 11., 2.);
            ln(&[
                (8., 10.),
                (8., 6.),
                (9., 4.),
                (12., 3.),
                (15., 4.),
                (16., 6.),
                (16., 10.),
            ]);
            dot(12., 15., 1.3);
        }
        "grid" => {
            for x in [3., 14.] {
                for y in [3., 14.] {
                    bx(x, y, 7., 7., 1.5);
                }
            }
        }
        _ => {}
    }
}
impl App {
    fn apply_tools(&mut self) {
        let commands = std::mem::take(&mut self.assistant.state["ui"]);
        let mut all = false;
        let mut show_grid = false;
        let mut layout = None;
        let mut sort = None;
        for op in arr(&commands) {
            let tool = st(&op["tool"]);
            let id = st(&op["id"]);
            if !all && flag(&op["whole"]) && matches!(tool.as_str(), "change_layout" | "set_sort") {
                self.go(All);
                all = true;
            }
            let at = self.filtered.iter().position(|&i| self.photos[i].id == id);
            match tool.as_str() {
                "navigate" => {
                    let page = st(&op["page"]);
                    if self.page_visible(&page) {
                        if let Some((m, _, _)) = NAV.iter().find(|(_, name, _)| *name == page) {
                            self.go(*m);
                            all = true;
                        }
                    } else {
                        self.say("此页面已隐藏");
                    }
                }
                "change_layout" => {
                    layout = mosaic::LABELS.iter().position(|&x| op["layout"] == x);
                    show_grid = true;
                }
                "set_sort" => {
                    sort = ["从新到旧", "从旧到新", "按文件名"]
                        .iter()
                        .position(|&x| op["order"] == x);
                    show_grid = true;
                }
                "open_album" => show_grid = true,
                "start_slideshow" => {
                    self.start_slides();
                }
                "compare_photos" => {
                    let old = std::mem::replace(
                        &mut self.selection,
                        [st(&op["left"]), st(&op["right"])].into_iter().collect(),
                    );
                    self.start_compare();
                    self.selection = old;
                }
                "rotate_view"
                | "zoom_photo"
                | "play_video"
                | "seek_video"
                | "preview_enhancement"
                | "compare_enhancement" => {
                    let Some(j) = at else {
                        self.say("候选已更新，请重新查找");
                        continue;
                    };
                    let p = &self.photos[self.filtered[j]];
                    if self.docs.contains(&id)
                        || !arr(&self.assistant.state["chat"]["rows"])
                            .iter()
                            .any(|r| r["id"] == id && r["version"] == p.version)
                    {
                        continue;
                    }
                    if self.view != Some(j) {
                        self.open(j, true);
                    }
                    match tool.as_str() {
                        "rotate_view" => {
                            for _ in 0..op["quarter_turns"].as_u64().unwrap_or(1).min(3) {
                                self.orientation.clockwise();
                            }
                        }
                        "zoom_photo" => {
                            self.zoom = (n(&op["percent"]) as f32 / 100.).clamp(0.25, 8.)
                        }
                        "seek_video" => {
                            if let Some(video) = &self.movie {
                                video.send(native_video::Command::Seek(n(&op["seconds"]) as f64));
                            }
                        }
                        "preview_enhancement" | "compare_enhancement" => {
                            let p = &self.photos[self.filtered[j]];
                            if enhance::supported(p) {
                                self.enhance = Some(
                                    enhance::Preview::new(
                                        p.id.clone(),
                                        p.version.clone(),
                                        self.scenery_model,
                                    )
                                    .with_dimensions(p.dimensions)
                                    .strength(op["strength"] != "B"),
                                );
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        if show_grid && self.view.is_none() {
            let picks: Vec<_> = self
                .filtered
                .iter()
                .map(|&i| self.photos[i].id.clone())
                .collect();
            if let Some(i) = sort {
                self.sort = i;
            }
            if let Some(i) = layout {
                self.layouts[0] = mosaic::STYLES[i];
            }
            if !all {
                if picks.is_empty() {
                    self.say("请先找到照片再调整布局或排序");
                } else {
                    self.reset_navigation(All);
                    self.work.scope = "助手选片".into();
                    self.work.rule = json!({"assistantIds":picks});
                    self.rebuild();
                }
            } else {
                self.rebuild();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(
        ctx: &Context,
        desk: &mut Desk,
        images: &mut Images,
        rect: Rect,
        events: Vec<Event>,
    ) -> FullOutput {
        ctx.run(
            RawInput {
                screen_rect: Some(rect),
                events,
                ..Default::default()
            },
            |c| {
                CentralPanel::default().show(c, |u| {
                    u.spacing_mut().button_padding = vec2(13., 9.);
                    desk.draw(u, images, "");
                });
            },
        )
    }
    fn pos(out: &FullOutput, needle: &str, area: Rect) -> Pos2 {
        let t = out
            .shapes
            .iter()
            .find_map(|s| {
                if let epaint::Shape::Text(t) = &s.shape {
                    if t.galley.text().contains(needle) {
                        return Some(t);
                    }
                }
                None
            })
            .unwrap_or_else(|| panic!("not visible: {needle}"));
        let label = Rect::from_min_size(t.pos, t.galley.size());
        assert!(
            area.contains_rect(label),
            "{needle} {label:?} outside {area:?}"
        );
        label.center()
    }

    #[test]
    fn narrow_chat_keeps_composer_and_confirmation_accessible() {
        for (w, h) in [(900., 600.), (1280., 800.)] {
            for scale in [1., 1.25] {
                for (aurora, theme) in [(true, 1), (true, 2), (false, 1), (false, 2)] {
                    let ctx = Context::default();
                    let mut fonts = FontDefinitions::default();
                    if let Ok(b) = fs::read(r"C:\Windows\Fonts\msyh.ttc") {
                        fonts
                            .font_data
                            .insert("test-cn".into(), FontData::from_owned(b).into());
                        fonts
                            .families
                            .get_mut(&FontFamily::Proportional)
                            .unwrap()
                            .push("test-cn".into());
                    }
                    fonts.families.insert(
                        FontFamily::Name("heading".into()),
                        fonts.families[&FontFamily::Proportional].clone(),
                    );
                    ctx.set_fonts(fonts);
                    App::palette(&ctx, aurora, theme);
                    ctx.set_pixels_per_point(scale);
                    let (w, h) = (w / scale - 230., h / scale - 98.);
                    let rect = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
                    let mut images = Images::new(ctx.clone());
                    let mut desk = Desk {
                        loaded: true,
                        state: json!({"chat":{"sid":"a","label":"全库","turns":[],"rows":[]}}),
                        ..Default::default()
                    };
                    let mut draw =
                        |desk: &mut Desk, events| screen(&ctx, desk, &mut images, rect, events);
                    draw(&mut desk, vec![]);
                    let out = draw(&mut desk, vec![]);
                    for word in [
                        "时光助手",
                        "找照片",
                        "整理成册",
                        "挑选佳作",
                        "描述照片",
                        "全库",
                        "本机选片",
                    ] {
                        pos(&out, word, rect);
                    }
                    desk.state["chat"]["turns"] = json!([{"text":"海边日落","reply":"找到 12 张"}]);
                    desk.state["chat"]["rows"] = json!((0..12)
                        .map(|i| json!({"id":format!("sample-{i}"),"version":"a"}))
                        .collect::<Vec<_>>());
                    desk.album = "合成选片".into();
                    draw(&mut desk, vec![]);
                    let out = draw(&mut desk, vec![]);
                    pos(&out, "本机选片", rect);
                    let chosen = pos(&out, "已选 12 张", rect);
                    if rect.width() - 16. >= 696. {
                        let reply = pos(&out, "找到 12 张", rect);
                        assert!(reply.x < rect.center().x && chosen.x > rect.center().x);
                    } else {
                        pos(&out, "候选 · 12", rect);
                    }
                    let p = pos(&out, "核对成册", rect);
                    draw(&mut desk, vec![Event::PointerMoved(p)]);
                    for pressed in [true, false] {
                        draw(
                            &mut desk,
                            vec![Event::PointerButton {
                                pos: p,
                                button: PointerButton::Primary,
                                pressed,
                                modifiers: Modifiers::NONE,
                            }],
                        );
                    }
                    assert!(desk.scene == Scene::Confirm && desk.pending.is_none());
                    let out = draw(&mut desk, vec![]);
                    pos(&out, "返回调整", rect);
                    pos(&out, "确认成册", rect);
                    desk.switch(Scene::Review);
                    desk.state["review"] = json!({"text":"synthetic item","url":"http://127.0.0.1:1234/v1/responses","count":1});
                    let out = draw(&mut desk, vec![]);
                    pos(&out, "发送前核对", rect);
                    assert!(!desk.agreed && desk.pending.is_none());
                }
            }
        }
    }
    #[test]
    fn session_changes_reset_the_pane_but_selection_keeps_the_draft() {
        let ctx = Context::default();
        let mut d = Desk {
            loaded: true,
            chat_tab: true,
            draft: "继续找".into(),
            pictures: vec!["a".into(), "b".into()],
            state: json!({"chat":{"sid":"one"}}),
            ..Default::default()
        };
        for (action, sid) in [("omit", "one"), ("resume", "two")] {
            let (tx, rx) = mpsc::channel();
            tx.send(Ok(json!({"chat":{"sid":sid,"draft":"继续找","omitted":["b"],"rows":[{"id":"a"},{"id":"b"}]}}))).unwrap();
            d.pending = Some(Job {
                action: action.into(),
                text: d.draft.clone(),
                result: rx,
                stopped: false,
            });
            assert!(d.poll(&ctx));
            assert_eq!(d.draft, "继续找");
            if action == "omit" {
                assert_eq!(d.pictures, vec!["a"]);
                assert!(d.chat_tab);
            } else {
                assert!(!d.chat_tab && d.pictures.is_empty());
            }
        }
    }

    #[test]
    fn copy_action_keeps_markdown_and_edit_only_fills_composer() {
        let ctx = Context::default();
        let mut fonts = FontDefinitions::default();
        fonts.families.insert(FontFamily::Name("heading".into()),fonts.families[&FontFamily::Proportional].clone());
        ctx.set_fonts(fonts);
        let mut desk=Desk::default();
        let data=json!({"chat":{"sid":"test","turns":[{"text":"question","reply":"**answer**"}]}});
        let mut buttons=Vec::new();
        let run=|events:Vec<Event>, d:&mut Desk|{
            ctx.run(RawInput{events,screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(480.,440.))),..Default::default()}, |c|{
                CentralPanel::default().show(c,|u|{
                    d.thread(u,&data);
                });
            })
        };
        let _=run(vec![],&mut desk);
        let out=run(vec![],&mut desk);
        for shape in out.shapes {
            if let epaint::Shape::Text(t)=shape.shape {
                if t.galley.text()=="answer" {
                    let y=t.pos.y+t.galley.size().y+27.;
                    buttons.push(pos2(23.,y));
                }
                if t.galley.text()=="question" {
                    let y=t.pos.y+t.galley.size().y+30.;
                    buttons.push(pos2(424.,y));
                    buttons.push(pos2(457.,y));
                }
            }
        }
        for (i,pos) in buttons.iter().copied().enumerate() {
            let click=|pressed|Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE};
            let _=run(vec![Event::PointerMoved(pos),click(true)],&mut desk);
            let clicked=run(vec![click(false)],&mut desk);
            if i!=1 {
                let expected=if i==0 {"question"} else {"**answer**"};
                assert!(clicked.platform_output.commands.iter().any(|op|matches!(op,OutputCommand::CopyText(t) if t==expected)), "copy {i} at {pos:?}");
            } else {
                assert_eq!(desk.draft,"question");
            }
        }
        assert_eq!(buttons.len(),3);
        assert_eq!(desk.draft,"question");
        assert!(desk.focus_input && desk.pending.is_none());
    }

    #[test]
    fn layers_have_readable_text_and_subtle_separation() {
        fn luminance(c: Color32) -> f32 {
            let rgb = Rgba::from(c);
            0.2126 * rgb.r() + 0.7152 * rgb.g() + 0.0722 * rgb.b()
        }
        fn ratio(a:Color32,b:Color32) -> f32 {
            let (x,y)=(luminance(a)+0.05,luminance(b)+0.05);
            x.max(y)/x.min(y)
        }
        for aurora in [true,false] {
            for theme in [1,2] {
                let ctx=Context::default();
                App::palette(&ctx,aurora,theme);
                let _ = ctx.run(RawInput::default(),|c|{
                    CentralPanel::default().show(c,|u|{
                        let dark=u.visuals().dark_mode;
                        let base=if aurora {aurora::colors(dark).0} else if dark {
                            Color32::from_rgb(18,23,27)
                        } else {Color32::from_rgb(250,251,250)};
                        for kind in [Layer::Panel,Layer::Input,Layer::Message,Layer::Code] {
                            let fill=layer(u,kind);
                            assert!(ratio(fill,u.visuals().text_color())>=4.5);
                            assert!(ratio(base,fill)<2.0);
                            let edge=outline(u,fill,matches!(kind,Layer::Input)).color;
                            assert!(ratio(edge,fill)>1.12 && ratio(edge,fill)<3.);
                            assert!(ratio(edge,base)>1.15);
                        }
                    });
                });
            }
        }
    }

    #[test]
    fn multiline_composer_distinguishes_send_newline_and_ime() {
        let ctx = Context::default();
        let mut desk = Desk { focus_input: true, draft: "draft".into(), ..Default::default() };
        let data = json!({"chat":{"label":"selected","provider":"local"}});
        let mut frame = |key: Option<Modifiers>, ime: bool| {
            let mut result = None;
            let mut events = vec![];
            if ime { events.push(Event::Ime(egui::ImeEvent::Preedit("z".into()))); }
            if let Some(modifiers)=key {
                events.push(Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers });
                events.push(Event::Key { key: Key::Enter, physical_key: None, pressed: false, repeat: false, modifiers });
            }
            let _=ctx.run(RawInput{events,modifiers:key.unwrap_or_default(),
                screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(500.,140.))),..Default::default()},|ctx|{
                CentralPanel::default().show(ctx,|u|{result=desk.composer(u,&data,false);});
            });
            (result,desk.draft.clone())
        };
        frame(None,false);
        let (none,draft)=frame(Some(Modifiers::SHIFT),false);
        assert!(none.is_none() && draft.contains('\n'));
        assert_eq!(frame(Some(Modifiers::NONE),false).0.unwrap()["action"],"chat");
        assert!(frame(Some(Modifiers::NONE),true).0.is_none());
    }

    #[test]
    fn direct_send_only_accepts_the_current_plain_text_turn() {
        let mut d=Desk::default();
        d.state=json!({"connections":[{"active":true,"id":"a","url":"url","model":"m"}],"chat":{"provider":"a"}});
        let r=json!({"stream":true,"chat":true,"probe":false,"hasResults":false,"pictures":[],"count":0,"url":"url","model":"m","ticket":"t"});
        assert!(!d.direct_text(&r));
        d.direct=true;
        assert!(d.direct_text(&r));
        for (k,v) in [("probe",json!(true)),("hasResults",json!(true)),("pictures",json!(["a"])),("count",json!(1)),("url",json!("other")),("model",json!("other")),("ticket",json!(""))]{
            let mut bad=r.clone();bad[k]=v;assert!(!d.direct_text(&bad));
        }
    }
    #[test]
    fn switching_views_forgets_key_and_approval() {
        let mut d = Desk::default();
        d.agreed = true;
        d.form.key = "dummy-test".into();
        d.switch(Scene::Chat);
        assert!(d.form.key.is_empty() && !d.agreed);
    }
}
