//! Local conversations and single-use, visible text approvals.
use super::*;
use crate::panels::primary;
use crate::ui::{accent, thumb, title};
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
    fn poll(&mut self) -> bool {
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
        ScrollArea::vertical().id_salt("assistant settings").show(u,|u|{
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
                    u.label(st(&r["url"]));
                    if !flag(&r["chat"]){u.label(st(&r["model"]));}
                    if flag(&r["hasResults"]) {
                        u.weak(st(&r["summary"]));
                        if u.button("只在本机查看结果，不回传").clicked(){
                            cmd=Some(json!({"action":"keep_results","ticket":r["ticket"]}));
                        }
                    }
                    let pics=arr(&r["pictures"]);
                    if flag(&r["chat"]){
                        u.strong(format!("{} · {} · {} 张小图",st(&r["model"]),st(&r["purpose"]),pics.len()));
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
                    u.label("主题仍可能透露隐私。服务可能保留请求。");
                    Frame::group(u.style()).show(u,|u|{
                        u.add(Label::new(st(&r["text"])).wrap().selectable(true));
                    });
                    if flag(&r["probe"]){u.weak("测试只需一次请求，不会读取图库内容或携带对话。");}
                    u.strong(st(&r["cost"]));
                    let chat=&data["chat"];
                    let mut changed=false;
                    if !flag(&r["local"]){u.label(format!("本对话已调用 {} / {} 次，已预留 {} 分。输出上限 512 tokens。",n(&chat["calls"]),n(&data["maxCalls"]),n(&chat["reserved"])));
                    u.label("金额单位为人民币分。请按服务端保证的单次上限预留，免费填 0。无法确定时请取消。提交后即使超时也会扣减本地预算，实际账单由服务端决定。");
                    u.horizontal_wrapped(|u|{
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
                    if !fits {u.weak("请填写两项金额，单次上限不能超过剩余预算。");}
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
        let confirm = self.scene == Scene::Confirm;
        let star = chat["proposal"] == "favorites";
        let chosen: Vec<_> = rows
            .iter()
            .filter(|r| !omitted.contains(&r["id"]))
            .map(|r| st(&r["id"]))
            .collect();
        let can_use = self.active().is_some_and(|a| chat["provider"] == a["id"]);
        let connected = can_use || flag(&data["localModel"]) && st(&chat["provider"]).is_empty();
        let room = u.available_height();
        let bottom = if confirm {
            88.
        } else if saved {
            38.
        } else {
            if u.available_width() < 550. {
                106.
            } else {
                85.
            }
        };
        ScrollArea::vertical().id_salt(("assistant conversation",st(&chat["sid"]),confirm))
            .auto_shrink([false,false]).max_height((room-bottom).max(64.)).show(u,|u|{
            u.set_width(u.available_width());
            if confirm{
                if star{u.heading(format!("核对收藏 · {} 张",chosen.len()));}else{u.heading(format!("核对入册照片  ·  {} 张",chosen.len()));
                u.label("只创建虚拟相册，原件留在原处。手机需连接电脑更新预览。");}
            }else if arr(&chat["turns"]).is_empty(){
                u.add_space(10.);
                if connected{u.label("试试「统计收藏」「找去年日落并拟个相册名」或「打开第 2 张」。外发和写入都需你确认。");}
                else{u.strong("本机指令支持「统计照片」「列出相册」「打开第 2 张」「建册 海边时光」。自由聊天请先设置连接。");}
                u.label(RichText::new("想聊点什么，或找哪些照片？").size(21.).strong());
                u.label("先在本机按主题、年份和数量选片。可以接着说「只看去年」「排除截图」或「缩到 12 张」。");
                u.add_space(6.);
                u.horizontal_wrapped(|u|{
                    for s in ["海边的日落，类似的留一张","去年城市夜景","今年的照片，排除截图，最多 12 张"]{
                        if u.button(s).clicked(){self.draft=s.into();self.saving=Some(Instant::now());}
                    }
                });
                u.add_space(9.);
                u.weak("支持海边、日落、山景、城市、夜景、建筑、雪景、花卉、湖泊、海岛、草原、日出。画面近似结果请逐张核对。");
                if !connected && u.button("设置模型连接").clicked(){self.switch(Scene::Connections);}
            }else{
                for turn in arr(&chat["turns"]){
                    Frame::new().inner_margin(9).corner_radius(12).fill(accent(u).gamma_multiply(0.12)).show(u,|u|{
                        u.add(Label::new(st(&turn["text"])).wrap());
                    });
                    let tools=arr(&turn["tools"]).iter().map(st).collect::<Vec<_>>();
                    if !tools.is_empty(){u.weak(format!("已调用 · {}",tools.join(" → ")));}
                    u.add(Label::new(st(&turn["reply"])).wrap().selectable(true));
                    if !st(&turn["usage"]).is_empty(){u.weak(st(&turn["usage"]));}
                    if !st(&turn["delta"]).is_empty(){u.weak(st(&turn["delta"]));}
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
            let columns=((u.available_width()+8.)/128.).floor().clamp(1.,8.) as usize;
            let w=((u.available_width()-u.spacing().item_spacing.x*(columns-1) as f32)/columns as f32).min(196.).floor();
            let visible:Vec<_>=rows.iter().filter(|r|!confirm||!omitted.contains(&r["id"])).collect();
            for chunk in visible.chunks(columns){
                u.horizontal_top(|u|{
                    for r in chunk{
                        let id=st(&r["id"]);
                        u.push_id(&id,|u|u.vertical(|u|{
                            u.set_width(w);
                            let (rect,res)=u.allocate_exact_size(vec2(w,w*0.76),Sense::click());
                            let valid=images.versions.get(&id).is_some_and(|v|r["version"]==*v);
                            if valid && u.is_rect_visible(rect){thumb(u,images,&id,rect,None);}
                            if valid && res.clicked(){open=Some(id.clone());}
                            if !valid{u.weak("已变化，请重选");}
                            else if confirm||saved{u.weak(st(&r["reason"]));}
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
                if !star{u.label("相册名");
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
                    (star || !self.album.trim().is_empty()) && !chosen.is_empty(),
                    primary(u, if star{"确认收藏"}else{"确认成册"}, false),
                )
                .clicked()
                {
                    cmd = Some(json!({"action":if star{"confirm_favorites"}else{"confirm"},"ids":chosen,"title":self.album}));
                }
            });
        } else {
            u.horizontal_wrapped(|u| {
                if !rows.is_empty() {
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
                    u.weak("本机选片  ·  输入内容不会自动外发");
                }
            });
            u.horizontal(|u| {
                let edit = u.add(
                    TextEdit::singleline(&mut self.draft)
                        .hint_text("输入问题，回车发送")
                        .char_limit(1000)
                        .desired_width((u.available_width() - 196.).max(50.)),
                );
                if edit.changed() {
                    self.saving = Some(Instant::now());
                }
                let enter = edit.lost_focus() && u.input(|i| i.key_pressed(Key::Enter));
                let filled = !self.draft.trim().is_empty();
                if u.add_enabled(filled, Button::new("本机选片")).clicked() {
                    cmd = Some(json!({"action":"ask","text":self.draft}));
                }
                if u.add_enabled(filled, primary(u, "发送", false)).clicked() || enter && filled {
                    cmd = Some(json!({"action":"chat","text":self.draft,"pictures":self.pictures}));
                }
            });
        }
        (cmd, open)
    }

    fn draw(&mut self, u: &mut Ui, images: &mut Images, token: &str) -> Option<String> {
        let was_review = self.scene == Scene::Review;
        let data = self.state.clone();
        let mut cmd = None;
        let mut open = None;
        let busy = self.pending.as_ref().is_some_and(|j| j.action != "draft");
        u.horizontal_wrapped(|u| {
            title(u, "AI 助手");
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
            u.add_enabled_ui(!busy, |u| {
                u.horizontal_wrapped(|u| {
                    if u.button("新对话").clicked() {
                        cmd = Some(json!({"action":"new"}));
                    }
                    if u.button("历史").clicked() {
                        self.switch(Scene::History);
                    }
                    if u.button("连接设置").clicked() {
                        self.switch(Scene::Connections);
                    }
                })
            });
        });
        if !self.note.is_empty() {
            u.label(RichText::new(&self.note).color(accent(u)));
        }
        if !self.loaded {
            if !busy && u.button("重新载入").clicked() {
                self.send(u.ctx(), token, json!({"action":"open"}));
            }
            return None;
        }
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
        u.add(Label::new(format!("{}   /   {}", st(&data["chat"]["label"]), label)).truncate())
            .on_hover_text(label);
        u.separator();
        u.add_enabled_ui(!busy, |u| {
            if matches!(self.scene, Scene::Chat | Scene::Confirm) {
                let (action, id) = self.body(u, images, &data);
                if action.is_some() {
                    cmd = action;
                }
                open = id;
            } else if let Some(action) = self.settings(u, &data) {
                cmd = Some(action);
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
        if self.assistant.poll() {
            if self.mode == Assistant && self.view.is_none() {
                self.filtered = self.assistant.indices(&self.index);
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
        if let Some(key) = self
            .assistant
            .draw(u, &mut self.images, &self.preview_token)
        {
            if let Some(j) = self.filtered.iter().position(|i| self.photos[*i].id == key) {
                self.open(j, true);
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
                    for word in ["连接设置", "历史", "新对话", "本机选片", "回车发送"]
                    {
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
