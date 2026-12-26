//! Local conversations and single-use, visible text approvals.
use super::*;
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
        u.heading(if self.id.is_empty() {
            "新增自定义连接"
        } else {
            "编辑连接"
        });
        u.label("支持文字、工具调用与选定小图。保存不会访问服务，地址变更需重新填写凭据。");
        if self.preset {
            u.strong("个人预设已填好。只需输入新密钥，再保存连接。");
        }
        let old_base = self.base.clone();
        for (label, field, hint) in [
            ("服务名称", &mut self.name, "例如  个人服务器"),
            (
                "基础地址  ·  Base URL",
                &mut self.base,
                "https://example.com/v1",
            ),
            ("模型 ID", &mut self.model, "填写服务提供的模型名称"),
        ] {
            u.strong(label);
            u.add(
                TextEdit::singleline(field)
                    .hint_text(hint)
                    .desired_width(540.)
                    .char_limit(2048),
            );
        }
        if old_base != self.base {
            self.actor.clear();
            self.key.clear();
            self.preset = false;
            self.confirm_key = false;
        }
        u.horizontal_wrapped(|u| {
            u.selectable_value(&mut self.responses, false, "Chat Completions");
            u.selectable_value(&mut self.responses, true, "Responses");
        });
        u.strong("API Key");
        if u.checkbox(&mut self.anonymous, "无需鉴权（仅适用于明确允许的服务）")
            .changed()
        {
            self.key.clear();
        }
        if !self.anonymous {
            u.add(
                TextEdit::singleline(&mut self.key)
                    .password(true)
                    .char_limit(4096)
                    .desired_width(540.)
                    .hint_text("密钥仅在电脑加密保存，编辑时请重新输入"),
            );
        }
        u.strong("附加请求头 · x-openai-actor-authorization");
        u.add(
            TextEdit::singleline(&mut self.actor)
                .password(true)
                .desired_width(540.)
                .char_limit(128)
                .hint_text("可选，编辑时请重新输入"),
        );
        u.weak("远端需要 HTTPS。本机可用 http://127.0.0.1 加端口。");
        if !self.id.is_empty() && !self.anonymous {
            u.checkbox(
                &mut self.confirm_key,
                "地址有变时，允许在新地址使用这次重新输入的同一密钥",
            );
        }
        if u.add(primary(u, "保存连接", false)).clicked() {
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
        let sid = st(&self.state["chat"]["sid"]);
        body["sid"] = json!(sid);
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
                self.quick = false;
                if matches!(action, "ideas" | "ignore") {
                    self.idea = value["ideas"][0].clone();
                    return false;
                }
                self.loaded = true;
                if action == "draft" {
                    self.state["chat"]["draft"] = value["chat"]["draft"].clone();
                    self.state["sessions"] = value["sessions"].clone();
                    return false;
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
        if u.button("‹ 返回对话").clicked() {
            self.switch(Scene::Chat);
            return None;
        }
        u.add_space(5.);
        ScrollArea::vertical().id_salt(("assistant settings",st(&data["review"]["ticket"]))).show(u,|u|{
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
                    u.heading("模型连接");
                    u.label("本机筛选随时可用。每次外发都要核对并确认。切换连接会新开对话。");
                    u.horizontal_wrapped(|u|{
                        if u.add(primary(u,"新增自定义连接",false)).clicked(){self.switch(Scene::Edit);}
                        if let Some((base,model))=option_env!("ALBUM_PRESET_URL").zip(option_env!("ALBUM_PRESET_MODEL")){
                            if u.button(format!("个人预设 · {model}")).clicked(){
                                self.switch(Scene::Edit);
                                self.form.preset=true;
                                self.form.base=base.into();
                                self.form.name="个人模型".into();
                                self.form.model=model.into();
                                self.form.responses=true;
                                self.form.actor=option_env!("ALBUM_PRESET_ACTOR").unwrap_or_default().into();
                            }
                        }
                        if u.button("只用本机").clicked(){cmd=Some(json!({"action":"select"}));}
                    });
                    u.collapsing("外部 MCP 客户端 · 仅限可信的本机程序",|u|{
                        u.label("允许程序读取当前范围内的脱敏统计、主题和候选，并提出草稿。它可能将这些信息转交其他服务。令牌仅在本机有效，10 分钟后过期。请勿发给他人。");
                        if u.button("启用 MCP · 10 分钟").clicked(){cmd=Some(json!({"action":"grant"}));}
                        if !self.grant.is_empty() && u.button("复制临时令牌").clicked(){u.ctx().copy_text(self.grant.clone());}
                        u.weak("使用 python -B assistant_mcp.py 启动标准输入输出桥，临时环境变量 SHIGUANG_MCP_TOKEN。");
                        if u.button("接收草稿并复核").clicked(){cmd=Some(json!({"action":"import_proposal"}));}
                        if u.button("撤销授权").clicked(){cmd=Some(json!({"action":"revoke"}));}
                    });
                    for r in arr(&data["connections"]){
                        u.separator();
                        let id=st(&r["id"]);
                        u.push_id(&id,|u|{
                            let active=flag(&r["active"]);
                            u.strong(format!("{}  ·  {}  ·  {}",st(&r["name"]),st(&r["model"]),
                                if active {"使用中"}else if flag(&r["enabled"]){"可用"}else{"已禁用"}));
                            u.label(st(&r["url"]));
                            u.horizontal_wrapped(|u|{
                                if flag(&r["enabled"]) {
                                    if !active || data["chat"]["provider"]!=r["id"] {
                                        if u.button("使用").clicked(){cmd=Some(json!({"action":"select","id":id}));}
                                    }else{
                                        if u.button("测试文字").clicked(){cmd=Some(json!({"action":"prepare","test":true}));}
                                        if u.button("测试工具").clicked(){cmd=Some(json!({"action":"probe","kind":"tools"}));}
                                        if u.button("测试看图").clicked(){cmd=Some(json!({"action":"probe","kind":"image"}));}
                                    }
                                    if u.button("禁用").clicked(){cmd=Some(json!({"action":"disable","id":id}));}
                                }
                                if u.button(if flag(&r["enabled"]){"编辑"}else{"编辑并启用"}).clicked(){
                                    self.switch(Scene::Edit);
                                    self.form=Form::edit(r);
                                }
                                if self.delete_button(u,&id){cmd=Some(json!({"action":"remove","id":id}));}
                            });
                        });
                    }
                }
                Scene::Edit=>cmd=self.form.draw(u),
                Scene::Review=>{
                    let r=&data["review"];
                    u.heading(if flag(&r["probe"]){"测试连接 · 仅使用合成样本"}else if flag(&r["test"]){"测试连接 · 合成文字"}else if flag(&r["chat"]){"发送前核对 · 对话"}else{"发送前核对 · 选片与命名"});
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
                    u.label(RichText::new("本次请求全文    主题可能透露隐私，服务商可能保留请求").color(muted(u)).size(14.));
                    Frame::new().fill(surface(u)).inner_margin(12).corner_radius(12).show(u,|u|{
                        ScrollArea::vertical().id_salt(("request",st(&r["ticket"]))).max_height(90.).show(u,|u|{
                            u.add(Label::new(RichText::new(st(&r["text"])).color(muted(u)).size(13.)).wrap().selectable(true));
                        });
                    });
                    u.add_space(9.);
                    if flag(&r["probe"]){u.weak("测试只需一次请求，不会读取图库内容或携带对话。");}
                    u.strong(st(&r["cost"]));
                    let chat=&data["chat"];
                    let mut changed=false;
                    if !flag(&r["local"]){u.label(format!("本对话已调用 {} / {} 次，已预留 {} 分。输出上限 512 tokens。",n(&chat["calls"]),n(&data["maxCalls"]),n(&chat["reserved"])));
                    u.label(RichText::new("按服务端上限填写人民币分。超时也会预留，实际收费以服务商为准。").size(14.).color(muted(u)));
                    u.horizontal_wrapped(|u|{
                        if u.button("我已确认接口免费").clicked(){
                            if chat["budget"].is_null(){self.budget="0".into();}
                            self.cap="0".into();
                            changed=true;
                        }
                        u.label("对话预算");
                        changed|=u.add_enabled(chat["budget"].is_null(),TextEdit::singleline(&mut self.budget).desired_width(72.).char_limit(7)).changed();
                        u.label("单次上限");
                        changed|=u.add(TextEdit::singleline(&mut self.cap).desired_width(72.).char_limit(7)).changed();
                    });
                    }
                    if changed{self.agreed=false;}
                    let budget=if flag(&r["local"]){Some(0)}else{self.budget.parse::<u32>().ok()};
                    let cap=if flag(&r["local"]){Some(0)}else{self.cap.parse::<u32>().ok()};
                    let fits=budget.zip(cap).is_some_and(|(b,v)|b<=1_000_000 && v as usize+n(&chat["reserved"])<=b as usize);
                    if !fits && (!self.cap.is_empty() || !self.budget.is_empty()) {u.label("请核对金额，单次上限不能超过剩余预算。");}
                    u.add_space(7.);
                    u.checkbox(&mut self.agreed,if flag(&r["local"]){"我已核对本次内容"}else{"我已核对目的地、内容和服务端的费用上限"});
                    u.horizontal_wrapped(|u|{
                        if u.add_enabled(self.agreed && fits && (pics.is_empty() || self.consent && pics.len()==self.previews.len()),primary(u,"仅发送这一次",false)).clicked(){
                            cmd=Some(json!({"action":"approve","ticket":r["ticket"],"agree":true,"imageConsent":self.consent,"cap":cap,"budget":budget}));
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

    fn welcome(&mut self, u: &mut Ui, chat: &Value, connected: bool) -> Option<Value> {
        let mut cmd = None;
        let size = u.available_size();
        let short = size.y < 490.;
        let tiny = size.y < 380.;
        let w = (size.x - 20.).clamp(275., 660.);
        let pad = ((size.x - w) / 2.).max(0.);
        let height = if short {
            if tiny {
                246.
            } else {
                321.
            }
        } else {
            468.
        };
        let origin = u.cursor().min + vec2(pad, ((size.y - height) * 0.40).max(3.));
        let rect = Rect::from_min_size(origin, vec2(w, size.y));
        let model = self
            .active()
            .filter(|_| connected)
            .map(|r| st(&r["model"]))
            .unwrap_or_else(|| {
                if connected {
                    "本机模型".into()
                } else {
                    "连接模型".into()
                }
            });
        u.scope_builder(UiBuilder::new().max_rect(rect), |u| {
            u.set_width(w);
            u.spacing_mut().item_spacing = vec2(8., 4.);
            let ink = u.visuals().strong_text_color();
            let quiet = muted(u);
            let color = accent(u);
            let dark = u.visuals().dark_mode;
            u.vertical_centered(|u| {
                if !short {
                    prints(u);
                    u.add_space(11.);
                }
                u.label(
                    RichText::new("想找哪段回忆？")
                        .color(ink)
                        .strong()
                        .size(if short { 24. } else { 31. }),
                );
            });
            u.add_space(if tiny { 8. } else { 20. });
            let panel = if dark {
                u.visuals().panel_fill.lerp_to_gamma(Color32::WHITE, 0.07)
            } else {
                Color32::WHITE
            };
            let edge = if dark {
                panel.lerp_to_gamma(Color32::WHITE, 0.17)
            } else {
                panel.lerp_to_gamma(ink, 0.21)
            };
            let frame = Frame::new()
                .corner_radius(20)
                .inner_margin(Margin::symmetric(18, 12))
                .fill(panel)
                .stroke(Stroke::new(1_f32, edge))
                .shadow(epaint::Shadow {
                    offset: [0, 5],
                    blur: 22,
                    spread: 0,
                    color: Color32::from_black_alpha(if dark { 32 } else { 15 }),
                });
            let mut focused = false;
            let mut edit_id = Id::NULL;
            let response = frame.show(u, |u| {
                u.set_width(w - 38.);
                u.visuals_mut().widgets.noninteractive.fg_stroke.color = quiet;
                let edit = u.add(
                    TextEdit::singleline(&mut self.draft)
                        .id_salt("ask-album")
                        .frame(false)
                        .font(FontId::proportional(17.))
                        .vertical_align(Align::Center)
                        .min_size(vec2(0., if tiny { 32. } else { 43. }))
                        .hint_text(RichText::new("描述时间、地点或画面，回车发送").color(quiet))
                        .char_limit(1000)
                        .desired_width(u.available_width()),
                );
                if edit.changed() {
                    self.saving = Some(Instant::now());
                }
                focused = edit.has_focus();
                edit_id = edit.id;
                let enter = edit.lost_focus() && u.input(|i| i.key_pressed(Key::Enter));
                let filled = !self.draft.trim().is_empty();
                u.add_space(if tiny { 1. } else { 11. });
                u.horizontal(|u| {
                    u.spacing_mut().button_padding = vec2(7., 6.);
                    let scope = st(&chat["label"]);
                    if w > 520. {
                        u.add_sized(
                            [if scope.chars().count() > 4 { 136. } else { 52. }, 30.],
                            Label::new(RichText::new(&scope).size(14.).color(quiet)).truncate(),
                        )
                        .on_hover_text(scope);
                        u.separator();
                    }
                    if u.add(
                        Button::new(
                            RichText::new(if model.chars().count() > 19 {
                                "当前模型"
                            } else {
                                &model
                            })
                            .color(color)
                            .size(14.),
                        )
                        .frame(false),
                    )
                    .on_hover_text(&model)
                    .clicked()
                    {
                        self.switch(Scene::Connections);
                    }
                    u.with_layout(Layout::right_to_left(Align::Center), |u| {
                        let fill = if filled { color } else { edge };
                        let text = if filled {
                            if dark {
                                Color32::from_rgb(17, 26, 35)
                            } else {
                                Color32::WHITE
                            }
                        } else {
                            ink
                        };
                        if u.add_enabled(
                            filled,
                            Button::new(RichText::new("发送").size(15.).strong().color(text))
                                .corner_radius(17)
                                .min_size(vec2(71., 34.))
                                .stroke(Stroke::NONE)
                                .fill(fill),
                        )
                        .clicked()
                            || enter && filled
                        {
                            cmd = Some(
                                json!({"action":"chat","text":self.draft,"pictures":self.pictures}),
                            );
                        }
                        if u.add_enabled(
                            filled,
                            Button::new(RichText::new("本机选片").size(14.).color(quiet))
                                .frame(false),
                        )
                        .on_hover_text("只执行本机指令，不发送给模型")
                        .clicked()
                        {
                            cmd = Some(json!({"action":"chat","offline":true,"text":self.draft}));
                        }
                    });
                });
            });
            if focused {
                u.painter().rect_stroke(
                    response.response.rect,
                    20,
                    Stroke::new(1.4_f32, color),
                    StrokeKind::Inside,
                );
            }
            u.add_space(if tiny { 5. } else { 15. });
            let actions = [
                ("找去年海边的日落", "找去年海边的日落，最多 12 张"),
                ("看看往年今日", "往年今日"),
                ("挑出清晰的照片", "优选照片"),
            ];
            u.spacing_mut().item_spacing.y = 1.;
            for (i, (label, prompt)) in actions.iter().enumerate().take(if tiny { 2 } else { 3 }) {
                let (r, res) =
                    u.allocate_exact_size(vec2(w, if tiny { 30. } else { 40. }), Sense::click());
                let hot = res.hovered() || res.has_focus();
                let p = u.painter();
                if hot {
                    p.rect_filled(r, 10, color.gamma_multiply(0.09));
                }
                let x = r.left_center() + vec2(21., 0.);
                let pen = Stroke::new(1.55_f32, if hot { color } else { quiet });
                match i {
                    0 => {
                        p.circle_stroke(x - vec2(1.5, 1.5), 6., pen);
                        p.line_segment([x + vec2(3., 3.), x + vec2(8., 8.)], pen);
                    }
                    1 => {
                        p.circle_stroke(x, 7.5, pen);
                        p.add(Shape::line(
                            vec![x - vec2(0., 4.), x, x + vec2(3., 2.)],
                            pen,
                        ));
                    }
                    _ => {
                        p.rect_stroke(
                            Rect::from_center_size(x, vec2(15., 14.)),
                            3,
                            pen,
                            StrokeKind::Inside,
                        );
                        p.add(Shape::line(
                            vec![x - vec2(4., 0.), x + vec2(-1., 3.), x + vec2(4., -3.)],
                            pen,
                        ));
                    }
                }
                p.text(
                    x + vec2(22., 0.),
                    Align2::LEFT_CENTER,
                    *label,
                    FontId::proportional(15.),
                    if hot { color } else { u.visuals().text_color() },
                );
                let z = r.right_center() - vec2(20., 0.);
                p.line_segment([z + vec2(5., 5.), z - vec2(5., 5.)], pen);
                p.add(Shape::line(
                    vec![z + vec2(3., -5.), z - vec2(5., 5.), z + vec2(-5., 3.)],
                    pen,
                ));
                if res.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    self.draft = prompt.to_string();
                    self.saving = Some(Instant::now());
                    u.memory_mut(|m| m.request_focus(edit_id));
                }
            }
            u.add_space(if tiny { 2. } else { 11. });
            u.horizontal(|u| {
                u.add_space(6.);
                if u.add(Button::new(RichText::new("全部指令").color(color).size(13.)).frame(false))
                    .clicked()
                {
                    self.quick = true;
                }
                if w <= 520. {
                    u.label(RichText::new(st(&chat["label"])).size(13.).color(quiet));
                }
                u.with_layout(Layout::right_to_left(Align::Center), |u| {
                    u.add_space(10.);
                    u.label(
                        RichText::new(if connected {
                            "发送给模型前会请你确认"
                        } else {
                            "当前仅在本机选片"
                        })
                        .size(13.)
                        .color(quiet),
                    );
                });
            });
        });
        cmd
    }

    fn body(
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
        let saved = !st(&chat["saved"]).is_empty();
        let plan = &chat["plan"];
        let planned = chat["proposal"] == "plan" && plan.is_object();
        let clips = rows.iter().any(|r| flag(&r["video"]));
        let confirm = self.scene == Scene::Confirm;
        let star = chat["proposal"] == "favorites";
        let chosen: Vec<_> = rows
            .iter()
            .filter(|r| {
                !omitted.contains(&r["id"]) && (!planned || arr(&plan["ids"]).contains(&r["id"]))
            })
            .map(|r| st(&r["id"]))
            .collect();
        let can_use = self.active().is_some_and(|a| chat["provider"] == a["id"]);
        let connected = can_use || flag(&data["localModel"]) && st(&chat["provider"]).is_empty();
        if !confirm
            && !saved
            && !self.quick
            && !planned
            && rows.is_empty()
            && arr(&chat["turns"]).is_empty()
        {
            return (self.welcome(u, chat, connected), None);
        }
        let room = u.available_height();
        let bottom = if confirm {
            100.
        } else if saved {
            46.
        } else if u.available_width() < 510. {
            122.
        } else {
            110.
        };

        ScrollArea::vertical().id_salt(("assistant conversation",st(&chat["sid"]),confirm))
            .auto_shrink([false,false]).max_height((room-bottom).max(64.)).show(u,|u|{
            u.set_width(u.available_width());
            if confirm{
                if planned{
                    u.heading("核对操作");
                    u.label(st(&plan["summary"]));
                    if !chosen.is_empty(){u.strong(format!("将处理下方 {} 张照片",chosen.len()));}
                }else if star{u.heading(format!("核对收藏 · {} 张",chosen.len()));}else{
                    u.heading(format!("核对入册照片 · {} 张",chosen.len()));
                    u.label("只创建虚拟相册，原件留在原处。手机需连接电脑更新预览。");
                }
            }else if self.quick{
                u.add_space(10.);
                u.heading("本机指令");
                u.weak("点选示例即可修改。点「本机选片」可直接执行，不会发送给模型。");
                for (label,examples) in [
                    ("探索",vec!["往年今日","地点 武汉","文字 车票","人物 小明","找视频","最近活动","时间 2025-01-01 2025-12-31"]),
                    ("整理",vec!["优选照片","查找重复","并排对比","推荐封面","检查日期","标签 旅行","智能相册 旅行时光 海边"]),
                    ("画质",vec!["找低清照片","检查画质","增强建议","预览增强","批量增强 3 张","增强进度"]),
                    ("浏览",vec!["打开页面 我的相册","切换瀑布流","从旧到新","播放幻灯片","放大第2张","旋转第1张","播放视频","跳到20秒"]),
                    ("管理",vec!["图库占用","重复占用","手机连接状态","待备份数量","上次备份","最近操作","检查原图","导出去定位"]) ]{
                    u.add_space(9.);u.strong(label);
                    u.horizontal_wrapped(|u|{for text in examples{if u.button(text).clicked(){self.draft=text.into();self.quick=false;self.saving=Some(Instant::now());}}});
                }
            }else{
                for turn in arr(&chat["turns"]){
                    u.add_space(10.);
                    u.with_layout(Layout::right_to_left(Align::TOP),|u|{
                        Frame::new().inner_margin(Margin::symmetric(15,10)).corner_radius(17)
                        .fill(accent(u).gamma_multiply(if u.visuals().dark_mode{0.21}else{0.12})).show(u,|u|{
                            u.set_max_width(u.available_width()*0.82);
                            u.add(Label::new(st(&turn["text"])).wrap().selectable(true));
                        });
                    });
                    u.add_space(9.);
                    u.horizontal(|u|{
                        emblem(u,29.);
                        u.strong("时光助手");
                        let tools=arr(&turn["tools"]).iter().map(st).collect::<Vec<_>>();
                        if !tools.is_empty(){u.add(Label::new(RichText::new(tools.join("  ›  ")).color(accent(u)).size(13.)).truncate());}
                    });
                    u.add_space(3.);
                    Frame::new().inner_margin(Margin{left:35,right:4,top:0,bottom:4}).show(u,|u|{
                        u.add(Label::new(st(&turn["reply"])).wrap().selectable(true));
                        if !st(&turn["delta"]).is_empty(){u.weak(st(&turn["delta"]));}
                        if !st(&turn["usage"]).is_empty(){u.weak(st(&turn["usage"]));}
                    });
                    u.add_space(5.);
                }
                let conditions=u.strong(st(&data["conditions"]));
                if self.jump {conditions.scroll_to_me(Some(Align::Center));self.jump=false;}
                if data["suggestion"].is_object() && !saved {
                    let proposal=&data["suggestion"];
                    u.label(format!("模型建议「{}」，选 {} 张。未送审的照片保持原选择。",st(&proposal["title"]),arr(&proposal["picks"]).len()));
                    if u.button("采用建议并复核").clicked(){
                        let mut ids=omitted.to_vec();
                        for id in arr(&proposal["reviewed"]){
                            if !arr(&proposal["picks"]).contains(id){ids.push(id.clone());}
                        }
                        cmd=Some(json!({"action":"omit","ids":ids,"title":proposal["title"]}));
                    }
                }
            }
            if !confirm && self.batch.is_object(){
                Frame::group(u.style()).corner_radius(14).show(u,|u|{
                    u.strong(format!("{}  ·  {} / {}",st(&self.batch["状态"]),n(&self.batch["完成"]),n(&self.batch["总数"])));
                    let pct=n(&self.batch["百分比"]);
                    u.add(ProgressBar::new(pct as f32/100.).show_percentage());
                    if flag(&self.batch["running"]){
                        if let Some(eta)=self.batch["预计剩余秒"].as_i64(){u.weak(format!("预计还需 {eta} 秒"));}
                        if u.button("停止批量预览").clicked(){cmd=Some(json!({"action":"stop_batch"}));}
                    }
                    u.horizontal_wrapped(|u|{for i in 0..n(&self.batch["完成"]){
                        if u.button(format!("第 {} 张",i+1)).clicked(){cmd=Some(json!({"action":"batch_state","image":i}));}
                    }});
                    if let Some(tex)=&self.batch_image{
                        u.label(format!("左侧原图    /    右侧 {}",self.batch_label));
                        u.add(egui::Image::new(tex).max_width(u.available_width()));
                    }
                });
            }
            if planned && !confirm{u.colored_label(accent(u),st(&plan["summary"]));}
            let columns=((u.available_width()+10.)/160.).floor().clamp(1.,5.) as usize;
            let w=((u.available_width()-u.spacing().item_spacing.x*(columns-1) as f32)/columns as f32).min(196.).floor();
            let visible:Vec<_>=rows.iter().filter(|r|!confirm||chosen.contains(&st(&r["id"]))).collect();
            for (j,chunk) in visible.chunks(columns).enumerate(){
                u.horizontal_top(|u|{
                    for (i,r) in chunk.iter().enumerate(){
                        let id=st(&r["id"]);
                        u.push_id(&id,|u|u.vertical(|u|{
                            u.set_width(w);
                            let (rect,res)=u.allocate_exact_size(vec2(w,w*0.76),Sense::click());
                            let valid=images.versions.get(&id).is_some_and(|v|r["version"]==*v);
                            if valid && u.is_rect_visible(rect){thumb(u,images,&id,rect,None);}
                            if valid && res.clicked(){open=Some(id.clone());}
                            let badge=Rect::from_min_size(rect.min+vec2(7.,7.),vec2(25.,22.));
                            u.painter().rect_filled(badge,9,Color32::from_black_alpha(155));
                            u.painter().text(badge.center(),Align2::CENTER_CENTER,(1+j*columns+i).to_string(),FontId::proportional(13.),Color32::WHITE);
                            if !valid{u.weak("已变化，请重选");}
                            else if confirm||saved||clips||planned{u.weak(st(&r["reason"]));}
                            else{
                                let mut yes=!omitted.contains(&r["id"]);
                                if u.checkbox(&mut yes,st(&r["reason"])).changed(){
                                    let mut next=omitted.to_vec();
                                    if yes {next.retain(|v|v!=&r["id"]);}else{next.push(r["id"].clone());}
                                    cmd=Some(json!({"action":"omit","ids":next,"title":if self.album.trim().is_empty(){st(&chat["title"])}else{self.album.clone()}}));
                                }
                                if connected && yes {
                                    let picked=self.pictures.contains(&id);
                                    if u.add_enabled(picked||self.pictures.len()<3,Button::new(if picked{"取消看图"}else{"让模型看图"}).small()).clicked(){
                                        if picked{self.pictures.retain(|x|x!=&id);}else{self.pictures.push(id.clone());}
                                    }
                                }
                                if u.small_button("排除并补选").clicked(){cmd=Some(json!({"action":"exclude","id":id}));}
                            }
                        }));
                    }
                });
            }
        });
        u.separator();
        if saved {
            u.strong(format!(
                "已创建「{}」 · 手机尚未确认同步",
                st(&chat["saved"])
            ));
        } else if confirm {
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
        } else {
            u.horizontal_wrapped(|u| {
                if planned {
                    if u.button("核对操作").clicked() {
                        self.switch(Scene::Confirm);
                    }
                    if u.button("放弃方案").clicked() {
                        cmd = Some(json!({"action":"dismiss_plan"}));
                    }
                } else if !rows.is_empty() && !clips {
                    if u.add_enabled(
                        !chosen.is_empty(),
                        Button::new(format!(
                            "{} · {} 张",
                            if star { "核对收藏" } else { "核对成册" },
                            chosen.len()
                        )),
                    )
                    .clicked()
                    {
                        self.switch(Scene::Confirm);
                    }
                    if !self.pictures.is_empty() {
                        if u.button(format!("清空待发小图 · {}", self.pictures.len()))
                            .clicked()
                        {
                            self.pictures.clear();
                        }
                    } else if can_use && u.button("请模型复核文字").clicked() {
                        cmd = Some(json!({"action":"prepare"}));
                    }
                } else {
                    if u.button(if self.quick {
                        "‹ 返回对话"
                    } else {
                        "指令示例"
                    })
                    .clicked()
                    {
                        self.quick = !self.quick;
                    }
                    u.weak(if clips {
                        "点视频可播放"
                    } else if connected {
                        "每次发送给模型前都能核对"
                    } else {
                        "本机处理，不上传照片"
                    });
                }
            });
            Frame::new()
                .corner_radius(19)
                .inner_margin(Margin::symmetric(12, 7))
                .stroke(Stroke::new(1_f32, accent(u).gamma_multiply(0.4)))
                .fill(surface(u))
                .show(u, |u| {
                    u.horizontal(|u| {
                        let edit = u.add(
                            TextEdit::singleline(&mut self.draft)
                                .frame(false)
                                .vertical_align(Align::Center)
                                .min_size(vec2(0., 36.))
                                .hint_text("输入问题，回车发送")
                                .char_limit(1000)
                                .desired_width((u.available_width() - 154.).max(50.)),
                        );
                        if edit.changed() {
                            self.saving = Some(Instant::now());
                        }
                        let enter = edit.lost_focus() && u.input(|i| i.key_pressed(Key::Enter));
                        let filled = !self.draft.trim().is_empty();
                        if u.add_enabled(filled, Button::new("本机选片")).clicked() {
                            cmd = Some(json!({"action":"chat","offline":true,"text":self.draft}));
                        }
                        if u.add_enabled(filled, primary(u, "发送", false)).clicked()
                            || enter && filled
                        {
                            cmd = Some(
                                json!({"action":"chat","text":self.draft,"pictures":self.pictures}),
                            );
                        }
                    });
                });
        }
        (cmd, open)
    }

    fn draw(&mut self, u: &mut Ui, images: &mut Images, token: &str) -> Option<String> {
        u.spacing_mut().button_padding = vec2(10., 7.);
        u.spacing_mut().item_spacing = vec2(7., 6.);
        let was_review = self.scene == Scene::Review;
        let data = self.state.clone();
        let mut cmd = None;
        let mut open = None;
        let busy = self.pending.as_ref().is_some_and(|j| j.action != "draft");
        let home = self.scene == Scene::Chat
            && !self.quick
            && arr(&data["chat"]["turns"]).is_empty()
            && arr(&data["chat"]["rows"]).is_empty();
        u.add_space(7.);
        u.horizontal(|u| {
            u.add_space(9.);
            u.label(RichText::new("AI 助手").size(21.).strong());
            if busy {
                u.spinner();
                if self.pending.as_ref().is_some_and(|j| {
                    matches!(j.action.as_str(), "chat" | "ask" | "exclude" | "approve")
                        && !j.stopped
                }) && u.button("停止").clicked()
                {
                    self.stop(token);
                }
            }
            u.with_layout(Layout::right_to_left(Align::Center), |u| {
                u.add_space(7.);
                u.spacing_mut().item_spacing.x = if busy { 10. } else { 20. };
                let link =
                    |s: &str| Button::new(RichText::new(s.to_owned()).size(14.)).frame(false);
                if u.add_enabled(!busy, link("连接设置")).clicked() {
                    self.switch(Scene::Connections);
                }
                if u.add_enabled(!busy, link("历史")).clicked() {
                    self.switch(Scene::History);
                }
                if u.add_enabled(
                    !busy,
                    Button::new(RichText::new("+  新对话").color(accent(u)).size(14.))
                        .corner_radius(10)
                        .stroke(Stroke::NONE)
                        .fill(accent(u).gamma_multiply(0.10)),
                )
                .clicked()
                {
                    cmd = Some(json!({"action":"new"}));
                }
            });
        });
        u.add_space(4.);
        if !self.note.is_empty() {
            u.label(RichText::new(&self.note).color(accent(u)));
        }
        if !self.loaded {
            if !busy && u.button("重新载入").clicked() {
                self.send(u.ctx(), token, json!({"action":"open"}));
            }
            return None;
        }
        if !home && self.scene != Scene::Review {
            let label = if let Some(r) = self
                .active()
                .filter(|r| data["chat"]["provider"] == r["id"])
            {
                format!("{} · {}", st(&r["name"]), st(&r["model"]))
            } else {
                if flag(&data["localModel"]) {
                    "本机模型".into()
                } else {
                    "本机指令 · 未连接模型".into()
                }
            };
            u.horizontal(|u| {
                let (r, _) = u.allocate_exact_size(vec2(9., 12.), Sense::hover());
                u.painter().circle_filled(r.center(), 3.5, accent(u));
                u.add(
                    Label::new(
                        RichText::new(format!("{}   ·   {}", st(&data["chat"]["label"]), label))
                            .color(muted(u))
                            .size(13.),
                    )
                    .truncate(),
                )
                .on_hover_text(label);
            });
            u.separator();
        }
        u.add_enabled_ui(!busy, |u| {
            if matches!(self.scene, Scene::Chat | Scene::Confirm) {
                let (action, id) = self.body(u, images, &data);
                if action.is_some() {
                    cmd = action;
                }
                open = id;
            } else {
                let w = u.available_width().min(752.);
                let pad = (u.available_width() - w) * 0.5;
                let rect = Rect::from_min_size(
                    u.cursor().min + vec2(pad, 0.),
                    vec2(w, u.available_height()),
                );
                u.scope_builder(UiBuilder::new().max_rect(rect), |u| {
                    u.set_width(w);
                    if let Some(action) = self.settings(u, &data) {
                        cmd = Some(action);
                    }
                });
            }
        });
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
            "本机建议 · {} · {} 张",
            st(&idea["title"]),
            arr(&idea["ids"]).len()
        );
        if u.button(label).clicked() {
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
    pub(super) fn assistant_all(&mut self) {
        self.assistant.scope = Some(json!({"action":"new"}));
        self.go(Assistant);
    }
    pub(super) fn assistant_tick(&mut self, c: &Context) {
        if self.assistant.poll(c) {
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
                self.client.get("library");
            }
        }
        let here = self.mode == Assistant && self.ready;
        if !here && self.assistant.was_here {
            self.assistant.switch(Scene::Chat);
            if self.assistant.pending.as_ref().is_some_and(|j| {
                matches!(j.action.as_str(), "chat" | "ask" | "exclude" | "approve")
            }) {
                self.assistant.stop(&self.preview_token);
            }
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
        let width = u.available_width().min(932.);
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

fn surface(u: &Ui) -> Color32 {
    if u.visuals().dark_mode {
        u.visuals().panel_fill.lerp_to_gamma(Color32::WHITE, 0.07)
    } else {
        Color32::from_rgb(252, 254, 253)
    }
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
// A miniature stack of original travel prints, drawn at display scale.
// No thumbnails or library queries are needed on the welcome screen.
fn prints(u: &mut Ui) {
    let (rect, _) = u.allocate_exact_size(vec2(218., 122.), Sense::hover());
    let p = u.painter();
    let rgb = Color32::from_rgb;
    for (i, dx, dy, angle) in [
        (0, -55., 7., -0.22_f32),
        (1, 55., 6., 0.21),
        (2, 0., -3., -0.04),
    ] {
        let (s, c) = angle.sin_cos();
        let at = |x: f32, y: f32| rect.center() + vec2(dx + c * x - s * y, dy + s * x + c * y);
        let poly = |xy: &[(f32, f32)], col: Color32| {
            p.add(Shape::convex_polygon(
                xy.iter().map(|&(x, y)| at(x, y)).collect(),
                col,
                Stroke::NONE,
            ));
        };
        let block = |x, y, w: f32, h: f32, col| {
            poly(&[(x, y), (x + w, y), (x + w, y + h), (x, y + h)], col)
        };
        for j in (1..7).rev() {
            let d = j as f32 * 0.65;
            block(
                -42. - d,
                -46. - d,
                84. + 2. * d,
                97. + 2. * d,
                Color32::from_black_alpha(8),
            );
        }
        block(-42., -49., 84., 98., rgb(251, 250, 243));
        let (top, base) = [
            ([92, 159, 202], [246, 231, 203]),
            ([91, 156, 174], [254, 243, 200]),
            ([236, 130, 99], [255, 219, 147]),
        ][i];
        let blend = |a: u8, b: u8, k: f32| (a as f32 * (1. - k) + b as f32 * k) as u8;
        for j in 0..36 {
            let k = j as f32 / 35.;
            block(
                -37.,
                -44. + j as f32 * 1.5,
                74.,
                1.65,
                rgb(
                    blend(top[0], base[0], k),
                    blend(top[1], base[1], k),
                    blend(top[2], base[2], k),
                ),
            );
        }
        if i == 0 {
            block(-37., 9., 74., 24., rgb(66, 107, 108));
            poly(&[(-37., 9.), (-9., -31.), (26., 9.)], rgb(50, 96, 127));
            poly(&[(-37., 9.), (-9., -31.), (-15., -8.)], rgb(148, 185, 198));
            poly(
                &[(-22., -12.), (-9., -31.), (6., -14.), (-9., -19.)],
                rgb(255, 253, 237),
            );
            poly(
                &[(-37., -5.), (37., 21.), (37., 33.), (-37., 33.)],
                rgb(40, 76, 76),
            );
            for j in 0..8 {
                let x = -32. + j as f32 * 5.;
                poly(
                    &[(x - 4., 21.), (x, 3. + (j * 7 % 11) as f32), (x + 4., 21.)],
                    rgb(24, 63, 66),
                );
            }
        } else if i == 1 {
            block(-37., -2., 74., 35., rgb(34, 154, 163));
            poly(
                &[(-37., 30.), (37., 9.), (37., 33.), (-37., 33.)],
                rgb(163, 219, 197),
            );
            poly(&[(-25., 33.), (37., 15.), (37., 33.)], rgb(254, 229, 183));
            for &(x, y, r) in &[(14., -27., 4.), (19., -28., 6.), (25., -26., 3.)] {
                p.circle_filled(at(x, y), r, rgb(254, 248, 231));
            }
            poly(&[(9., 7.), (15., -8.), (15., 7.)], Color32::WHITE);
            poly(&[(16., 7.), (16., -6.), (24., 7.)], rgb(255, 243, 211));
            poly(
                &[(8., 8.), (25., 8.), (21., 11.), (11., 11.)],
                rgb(39, 79, 98),
            );
        } else {
            p.circle_filled(at(9., -14.), 12., rgb(255, 246, 191));
            block(-37., 7., 74., 26., rgb(192, 126, 113));
            poly(&[(-37., -16.), (15., 7.), (-37., 7.)], rgb(135, 101, 117));
            poly(&[(-37., -9.), (0., 7.), (-37., 7.)], rgb(80, 80, 106));
            poly(&[(37., -11.), (37., 8.), (-2., 8.)], rgb(96, 79, 101));
            for j in 0..11 {
                let x = 9. + (j * 5 % 7) as f32 - 3.;
                let w = 3. + (j * 7 % 10) as f32;
                block(x - w * 0.5, 9. + 2. * j as f32, w, 1., rgb(255, 215, 137));
            }
            poly(&[(-37., 15.), (4., 33.), (-37., 33.)], rgb(45, 55, 75));
            poly(&[(37., 21.), (37., 33.), (12., 33.)], rgb(62, 63, 82));
            for (x, y) in [(-18., -28.), (-9., -32.), (-5., -24.)] {
                p.line(
                    vec![at(x - 3., y), at(x, y + 1.5), at(x + 3., y - 0.4)],
                    Stroke::new(1_f32, rgb(95, 63, 74)),
                );
            }
        }
    }
}

fn emblem(u: &mut Ui, size: f32) {
    let (r, _) = u.allocate_exact_size(vec2(size, size), Sense::hover());
    let p = u.painter();
    let pt = |x: f32, y: f32| r.min + size * vec2(x, y);
    p.rect_filled(
        Rect::from_two_pos(pt(0.04, 0.12), pt(0.87, 0.90)),
        size * 0.21,
        accent(u).gamma_multiply(0.18),
    );
    p.rect_filled(
        Rect::from_two_pos(pt(0.12, 0.20), pt(0.94, 0.96)),
        size * 0.21,
        Color32::from_rgb(19, 132, 121),
    );
    p.circle_filled(
        pt(0.37, 0.46),
        size * 0.095,
        Color32::from_rgb(255, 206, 114),
    );
    p.add(Shape::convex_polygon(
        vec![pt(0.20, 0.76), pt(0.42, 0.55), pt(0.66, 0.79)],
        Color32::from_rgb(140, 226, 193),
        Stroke::NONE,
    ));
    p.add(Shape::convex_polygon(
        vec![pt(0.32, 0.8), pt(0.67, 0.46), pt(0.86, 0.79)],
        Color32::from_rgb(234, 255, 244),
        Stroke::NONE,
    ));
    let star = Color32::from_rgb(255, 181, 70);
    for (x, y) in [(0., 1.), (1., 0.), (0., -1.), (-1., 0.)] {
        let a = pt(0.81, 0.18);
        p.add(Shape::convex_polygon(
            vec![
                a + size * vec2(x, y) * 0.17,
                a + size * vec2(y, -x) * 0.052,
                a - size * vec2(y, -x) * 0.052,
            ],
            star,
            Stroke::NONE,
        ));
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
                        "连接设置",
                        "历史",
                        "新对话",
                        "本机选片",
                        "回车发送",
                        "全库",
                        "全部指令",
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
    fn switching_views_forgets_key_and_approval() {
        let mut d = Desk::default();
        d.agreed = true;
        d.form.key = "dummy-test".into();
        d.switch(Scene::Chat);
        assert!(d.form.key.is_empty() && !d.agreed);
    }
}
