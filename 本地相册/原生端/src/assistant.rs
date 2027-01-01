//! Local conversations, scoped photo consent and single-use approval tickets.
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
fn connection_row(u:&mut Ui,icon:&str,name:&str,detail:&str,active:bool,enabled:bool)->bool {
    let (row,_)=u.allocate_exact_size(vec2(u.available_width(),46.),Sense::hover());
    let badge=Rect::from_center_size(row.left_center()+vec2(21.,0.),Vec2::splat(42.));
    let action=Rect::from_center_size(row.right_center()-vec2(37.,0.),vec2(74.,34.));
    u.painter().rect_filled(badge,13,layer(u,Layer::Message));
    glyph(u.painter(),badge.center(),icon,accent(u),23.);
    let left=badge.right()+11.;
    let w=(action.left()-left-10.).max(20.);
    for (text,y,font,col) in [(name,-11.,crate::ui::heading(17.),u.visuals().text_color()),
        (detail,11.,FontId::proportional(13.),muted(u))] {
        let line=Rect::from_center_size(pos2(left+w/2.,row.center().y+y),vec2(w,22.));
        let mut label=u.new_child(UiBuilder::new().max_rect(line).layout(Layout::left_to_right(Align::Center)));
        label.set_clip_rect(u.clip_rect().intersect(line));
        label.add(Label::new(RichText::new(text).font(font).color(col)).truncate()).on_hover_text(text);
    }
    if enabled && !active {
        u.put(action,primary(u,"使用",false).corner_radius(12)).clicked()
    }else{
        u.painter().rect_filled(action,12,layer(u,Layer::Message));
        u.painter().text(action.center(),Align2::CENTER_CENTER,if active{"使用中"}else{"已停用"},
            FontId::proportional(14.),if active{accent(u)}else{muted(u)});
        false
    }
}

fn mcp_notes(u:&mut Ui) {
    u.label("外部程序可读取当前范围内的脱敏统计、主题和候选，并提交草稿。程序可能将信息转交其他服务。");
    u.label("令牌只在本机有效，10 分钟后失效。请勿分享。");
    u.label("启动命令");
    u.add(Label::new(RichText::new("python -B assistant_mcp.py").monospace()).selectable(true).wrap());
    u.label("将令牌写入该进程的临时环境变量");
    u.add(Label::new(RichText::new("SHIGUANG_MCP_TOKEN").monospace()).selectable(true).wrap());
}
fn section_title(u:&mut Ui,key:&str,title:&str) {
    u.horizontal(|u|{
        let (r,_)=u.allocate_exact_size(Vec2::splat(22.),Sense::hover());
        glyph(u.painter(),r.center(),key,accent(u),20.);
        u.label(RichText::new(title).font(crate::ui::heading(17.)));
    });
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

    fn fields(&mut self, u: &mut Ui) {
        u.label(RichText::new(if self.preset{"个人预设"}else if self.id.is_empty(){"新建模型连接"}else{"编辑模型连接"}).font(crate::ui::heading(24.)));
        small_note(u,if self.preset{"服务信息已填好，输入 API Key 即可保存。"}else{"保存仅更新本机配置。连接测试可在保存后单独进行。"});
        u.add_space(6.);
        let old_base=self.base.clone();
        settings_card(u,|u|{
            section_title(u,"stack","服务信息");
            if u.available_width()>=334.{
                u.columns(2,|cols|{
                    field(&mut cols[0],"连接名称",&mut self.name,"例如  我的模型",false,2048);
                    field(&mut cols[1],"模型 ID",&mut self.model,"服务商提供的模型名称",false,2048);
                });
            }else{
                field(u,"连接名称",&mut self.name,"例如  我的模型",false,2048);
                field(u,"模型 ID",&mut self.model,"服务商提供的模型名称",false,2048);
            }
            field(u,"服务地址（Base URL）",&mut self.base,"https://example.com/v1",false,2048);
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
                if u.add(crate::ui::option_switch(&mut self.anonymous,"无需鉴权",true)).on_hover_text("仅适用于明确支持匿名访问的服务").changed(){
                    self.key.clear();
                }
            });
            if !self.anonymous{
                field(u,"API Key",&mut self.key,if self.id.is_empty(){"输入密钥，仅在本机加密保存"}else{"编辑连接需重新输入密钥"},true,4096);
            }
            let title=if self.actor.is_empty(){"高级设置"}else{"高级设置（已配置请求头）"};
            egui::CollapsingHeader::new(RichText::new(title).color(muted(u)).size(14.)).id_salt("actor").show(u,|u|{
                field(u,"x-openai-actor-authorization",&mut self.actor,"可选，编辑时需重新填写",true,128);
                small_note(u,"远端需使用 HTTPS。本机支持 http://127.0.0.1 加端口。");
            });
            if !self.id.is_empty()&&!self.anonymous{
                u.add(crate::ui::option_switch(&mut self.confirm_key,"地址变更后，允许在新地址复用本次输入的密钥",false));
            }
        });
    }
    fn save_footer(&self,u:&mut Ui)->Option<Value>{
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
    review_album: bool,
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
    category: usize,
    command_query: String,
    chat_tab: bool,
    folded: bool,
    focus_input: bool,
    scene: Scene,
    form: Form,
    draft: String,
    album: String,
    note: String,
    delete: String,
    remember_tools:bool,
    tool_choice:Option<(Id,bool)>,
    pictures: Vec<String>,
    paste_focus: Option<Id>,
    clips: Vec<(String,TextureHandle)>,
    previews: Vec<TextureHandle>,
    sent_images: std::collections::HashMap<u64,(TextureHandle,String)>,
    prior_pictures: Vec<String>,
    in_flight: Vec<String>,
    enlarged: Option<(usize,usize)>,
    remember_photos: bool,
    photo_choice: Option<Id>,
    // Set only for a user-submitted chat with explicit attachments, consumed at review.
    photo_request: Option<(Id,usize)>,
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
    outgoing: Option<String>,
    editing: Option<usize>,
    prior_draft: String,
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
        self.remember_photos = false;
        self.delete.clear();
        self.remember_tools=false;
        self.budget.clear();
        self.cap.clear();
        self.form = Form::default();
        self.note.clear();
    }
    fn start_edit(&mut self, index:usize, text:String) {
        if self.editing.is_none() {
            self.prior_draft=std::mem::take(&mut self.draft);
            self.prior_pictures=std::mem::take(&mut self.pictures);
        }
        self.editing=Some(index);
        self.draft=text;
        self.pictures.clear();
        let chat=&self.state["chat"];
        let turn=&chat["turns"][index];
        for (i,k) in arr(&turn["pictureOrder"]).iter().take(3).enumerate(){
            if let Some((tex,raw))=turn["picturePreviews"][i].as_u64().and_then(|key|self.sent_images.get(&key)){
                let key=format!("clip:{raw}");
                if !self.clips.iter().any(|(id,_)|id==&key){self.clips.push((key.clone(),tex.clone()));}
                self.pictures.push(key);
            }else if !st(k).is_empty()&&arr(&chat["rows"]).iter().any(|r|r["id"]==*k)&&!arr(&chat["omitted"]).contains(k){
                self.pictures.push(st(k));
            }
        }
        if self.pictures.len()<n(&turn["images"]){self.note="部分旧图已不可用，请核对附件后再发送".into();}
        self.focus_input=true;
        self.saving=None;
    }
    fn cancel_edit(&mut self) {
        self.editing=None;
        self.draft=std::mem::take(&mut self.prior_draft);
        self.pictures=std::mem::take(&mut self.prior_pictures);
        self.saving=Some(Instant::now());
        self.focus_input=true;
    }
    fn annotate_edit(&self, body:&mut Value) {
        if let Some(i)=self.editing {
            let turns=&self.state["chat"]["turns"];
            body["editIndex"]=json!(i);
            body["editOriginal"]=turns[i]["text"].clone();
            body["editLength"]=json!(arr(turns).len());
        }
    }
    fn recover_question(&mut self) {
        if let Some(old)=self.outgoing.take() {
            if self.draft.is_empty() {
                self.draft=old;
                if self.pictures.is_empty(){self.pictures=std::mem::take(&mut self.in_flight);}
            } else { self.editing=None; self.prior_draft.clear(); self.prior_pictures.clear(); }
            self.saving=Some(Instant::now());
        }
        self.in_flight.clear();
    }
    fn send(&mut self, c: &Context, token: &str, mut body: Value) {
        if self.pending.is_some() {
            return;
        }
        let action = st(&body["action"]);
        // Only adoption requests a review. Ordinary checkbox changes stay in chat.
        let review_album = action == "omit" && body.as_object_mut()
            .and_then(|m| m.remove("reviewAlbum")) == Some(Value::Bool(true));
        if matches!(action.as_str(),"new"|"resume"|"select"|"save"|"disable"|"remove"|"import_proposal"){self.tool_choice=None;self.photo_choice=None;}
        if action=="check_models"{self.checking=st(&body["id"]);}
        if matches!(action.as_str(),"save"|"remove"|"disable"){self.checks.remove(&st(&body["id"]));}
        let sid = st(&self.state["chat"]["sid"]);
        body["sid"] = json!(sid);
        if matches!(action.as_str(),"open"|"new") {body["currentOnly"]=json!(true);}
        if action=="chat" {self.annotate_edit(&mut body);}
        if action == "chat" && !flag(&body["offline"]) {
            body["stream"] = json!(true);
        }
        self.direct = action=="chat" && !flag(&body["offline"]) && arr(&body["pictures"]).is_empty()
            && self.state["chat"]["budget"].is_null() && self.active().is_some_and(|m|m["id"]==self.state["chat"]["provider"]);
        self.photo_request = self.submitted_photos(&body);
        self.streaming = action == "approve" && flag(&self.state["review"]["stream"]);
        if self.streaming || self.direct {
            if self.streaming {
                self.in_flight=std::mem::take(&mut self.pictures);
                self.previews.clear();
            }
            self.scene = Scene::Chat;
            self.chat_tab = true;
            self.follow = true;
            self.jump = true;
            self.quick = false;
            self.partial.clear();
            self.partial_at = None;
        }
        let text = self.draft.clone();
        if (self.direct || self.streaming) && self.outgoing.is_none() {
            self.outgoing=Some(if self.direct {st(&body["text"])} else {st(&self.state["review"]["question"])});
            self.draft.clear();
            self.focus_input=true;
        }
        let prior = (!sid.is_empty() && self.editing.is_none()
            && !matches!(
                action.as_str(),
                "batch_state" | "stop_batch" | "ideas" | "ignore"
            )
            && text != st(&self.state["chat"]["draft"])
            && !matches!(action.as_str(), "draft" | "approve" | "open" | "keep_results" | "cancel_review"))
        .then(|| json!({"action":"draft","sid":sid,"text":text}));
        if action!="approve" { self.saving=None; }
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
            review_album,
            result,
            action,
            text,
            stopped: false,
        });
    }
    pub(super) fn flush(&self, token: &str) {
        if self.editing.is_some() || !self.loaded || self.draft == st(&self.state["chat"]["draft"]) {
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
    fn tool_result(r:&Value)->bool{
        flag(&r["localOnly"]) || (flag(&r["chat"]) && flag(&r["hasResults"])
            && !flag(&r["probe"]) && !st(&r["ticket"]).is_empty())
    }
    // Memory only. A new session, provider, endpoint, model or budget invalidates consent.
    fn tool_scope(&self)->Option<Id>{
        let r=&self.state["review"];let chat=&self.state["chat"];
        if !Self::tool_result(r)||flag(&r["localOnly"])||flag(&r["local"])||!chat["budget"].is_null()
            ||r["count"]!=0||!r["pictures"].as_array().is_some_and(Vec::is_empty)
            ||st(&chat["sid"]).is_empty()||st(&r["url"]).is_empty()||st(&r["model"]).is_empty(){return None}
        let a=self.active()?;
        if a["id"]!=chat["provider"]||a["url"]!=r["url"]||a["model"]!=r["model"]{return None}
        Some(Id::new((st(&chat["sid"]),st(&a["id"]),st(&a["url"]),st(&a["model"]))))
    }
    fn submitted_photos(&self, body: &Value) -> Option<(Id, usize)> {
        if body["action"] != "chat" || flag(&body["offline"]) || !(1..=3).contains(&self.pictures.len())
            || body["pictures"] != json!(self.pictures)
            || self.pictures.iter().any(|id| id.starts_with("clip:") && !self.clips.iter().any(|(key,_)| key == id)) {
            return None;
        }
        Some((self.photo_scope()?, self.pictures.len()))
    }
    fn photo_scope(&self)->Option<Id>{
        let chat=&self.state["chat"];
        let sid=chat["sid"].as_str().filter(|s|!s.is_empty())?;
        let a=self.active()?;
        if !chat["budget"].is_null() || a["id"]!=chat["provider"] || a["enabled"]!=true
            || ["id","url","model"].iter().any(|k|st(&a[*k]).is_empty()) {return None;}
        Some(Id::new(("photo consent",sid,st(&a["id"]),st(&a["url"]),st(&a["model"]),st(&a["protocol"]))))
    }
    fn photo_review(&self)->Option<(Id,usize)>{
        let scope=self.photo_scope()?;
        let r=&self.state["review"];
        let a=self.active()?;
        let pics=r["pictures"].as_array()?;
        let only_local_lookup = r["imageSearchOnly"] == true && r["toolCount"] == 1 && pics.len() == 1;
        if r["chat"]!=true || r["stream"]!=true || r["hasResults"]!=false
            || r["probe"]!=false || r["local"]!=false || flag(&r["test"]) || flag(&r["localOnly"])
            || (r["toolCount"]!=0 && !only_local_lookup) || r["url"]!=a["url"] || r["model"]!=a["model"]
            || st(&r["ticket"]).is_empty() || !(1..=3).contains(&pics.len()) || r["count"]!=pics.len()
            || pics.iter().any(|v|!v.as_str().is_some_and(|p|!p.is_empty()&&p.len()<=6_000_000&&p.len()%2==0&&p.bytes().all(|x|x.is_ascii_hexdigit()))){
            return None;
        }
        Some((scope,pics.len()))
    }
    fn photo_auto_approval(&mut self)->Option<Value>{
        let submitted=self.photo_request.take()?;
        if self.scene!=Scene::Review || self.photo_choice!=Some(submitted.0)
            || self.photo_review()!=Some(submitted) {return None;}
        Some(json!({"action":"approve","ticket":self.state["review"]["ticket"],"agree":true,
            "imageConsent":true,"noBudget":true}))
    }
    fn finish_tools(&mut self,forward:bool)->Value{
        let ticket=self.state["review"]["ticket"].clone();
        self.scene=Scene::Chat;
        self.remember_tools=false;
        if forward{json!({"action":"approve","ticket":ticket,"agree":true,"noBudget":true})}
        else{json!({"action":"keep_results","ticket":ticket})}
    }
    fn tool_prompt(&mut self,c:&Context,key:Id)->Option<Value>{
        let r=&self.state["review"];
        let mut choice=None;
        let frame=Frame::popup(&c.style()).corner_radius(21).inner_margin(22);
        let modal=egui::Modal::new(Id::new("tool decision")).frame(frame)
            .backdrop_color(Color32::from_black_alpha(if c.style().visuals.dark_mode{97}else{65}))
            .show(c,|u|{
                u.set_width((c.screen_rect().width()-80.).clamp(240.,438.));
                u.spacing_mut().item_spacing=vec2(9.,12.);
                u.spacing_mut().button_padding=vec2(14.,9.);
                u.label(RichText::new("继续分析这些结果？").font(crate::ui::heading(21.)));
                let summary=st(&r["summary"]);
                if !summary.is_empty(){
                    u.label(RichText::new(summary).color(accent(u)).strong());
                }
                let host=st(&r["url"]);
                let server=host.split("://").last().unwrap_or("").split('/').next().unwrap_or("");
                u.label(format!("继续会把工具返回的文字发给 {server} 的 {}，可能计费。不发送照片。",st(&r["model"])));
                CollapsingHeader::new("查看发送内容").id_salt(("details",st(&r["ticket"]))).show(u,|u|{
                    ScrollArea::vertical().max_height(112.).show(u,|u|{u.weak(host);u.label(st(&r["text"]));});
                });
                u.add(crate::ui::option_switch(&mut self.remember_tools,"本次对话不再提醒",false));
                u.weak("勾选后，后续工具结果会沿用这次选择。新对话重新询问。");
                u.horizontal_wrapped(|u|{
                    if u.button("仅在本机查看").clicked(){choice=Some(false);}
                    if u.add(primary(u,"继续分析",false)).clicked(){choice=Some(true);}
                });
            });
        if choice.is_none()&&modal.should_close(){return Some(self.finish_tools(false))}
        choice.map(|forward|{
            if self.remember_tools{self.tool_choice=Some((key,forward));}
            self.finish_tools(forward)
        })
    }
    fn advance(&mut self,ctx:&Context,token:&str)->bool {
        let changed=self.poll(ctx);
        if self.pending.is_none() {
            if changed {
                if let Some(body)=self.photo_auto_approval(){self.send(ctx,token,body);}
            }
            self.photo_request=None;
        }
        if changed && self.scene==Scene::Review && Self::tool_result(&self.state["review"]){
            let r=&self.state["review"];
            let choice=if flag(&r["localOnly"])||flag(&r["local"]){Some(false)}
                else{self.tool_scope().and_then(|key|self.tool_choice.filter(|p|p.0==key).map(|p|p.1))};
            if let Some(forward)=choice{
                let cmd=self.finish_tools(forward);
                self.send(ctx,token,cmd);
            }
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
            self.recover_question();
            self.state["review"] = Value::Null;
            self.switch(Scene::Chat);
            self.note = "已停止。已发出的请求可能仍会计费。".into();
            return false;
        }
        match result {
            Err(err) => {
                self.recover_question();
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
                    self.photo_choice=None;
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
                if matches!(action,"chat"|"approve") && value["chat"]["turns"].as_array().and_then(|t|t.last()).is_some_and(|t|n(&t["images"])>0)
                    || action == "confirm_plan" {
                    self.chat_tab = true;
                }
                self.in_flight.clear();
                self.cache_sent(ctx,&mut value);
                let sid_changed = value["chat"]["sid"] != self.state["chat"]["sid"];
                if sid_changed || matches!(action, "chat" | "approve" | "keep_results") && !value["review"].is_object() && (value["chat"]["rows"]!=self.state["chat"]["rows"] || value["chat"]["plan"]!=self.state["chat"]["plan"]) {
                    self.folded=false;
                }
                if sid_changed {
                    self.tool_choice=None;
                    self.photo_choice=None;
                    self.batch = Value::Null;
                    self.batch_image = None;
                }
                if sid_changed || (self.outgoing.is_none() && self.draft == job.text && self.editing.is_none()) {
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
                    if action!="chat" || !value["review"].is_object(){self.pictures.clear();}
                }
                if sid_changed {
                    self.editing=None;
                    self.prior_draft.clear();
                    self.prior_pictures.clear();
                    self.outgoing=None;
                } else if action=="cancel_review" {
                    self.recover_question();
                } else if matches!(action,"chat"|"keep_results"|"approve") && !value["review"].is_object() {
                    let was_generating=self.outgoing.take().is_some();
                    if self.editing.take().is_some() && (self.draft.is_empty() || !was_generating && self.draft==job.text) {
                        self.draft=std::mem::take(&mut self.prior_draft);
                        self.pictures=std::mem::take(&mut self.prior_pictures);
                    }
                    self.prior_pictures.clear();
                    self.prior_draft.clear();
                    self.saving=(self.draft!=st(&value["chat"]["draft"])).then(Instant::now);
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
                    "omit" if job.review_album && !sid_changed && arr(&value["chat"]["rows"]).iter()
                        .any(|r| !arr(&value["chat"]["omitted"]).contains(&r["id"])) => Scene::Confirm,
                    "approve" if value["note"].is_string() => Scene::Connections,
                    _ => Scene::Chat,
                });
                self.note = match action {
                    "grant" => "已开启 10 分钟授权。展开「外部 MCP 访问」复制临时令牌。".into(),
                    "revoke" => "已撤销临时授权".into(),
                    "save" => "连接已保存。可测试连接或选择「使用」。".into(),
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
    fn sharing_settings(&mut self,u:&mut Ui) {
        if self.photo_choice.is_none() && self.tool_choice.is_none(){return;}
        settings_card(u,|u|{
            section_title(u,"lock","本次对话");
            if self.photo_choice.is_some() {
                u.horizontal_wrapped(|u|{
                    small_note(u,"主动发图时直接发送");
                    if u.button("恢复发图提醒").clicked(){self.photo_choice=None;}
                });
            }
            if let Some((_,forward))=self.tool_choice{
                u.horizontal_wrapped(|u|{
                    small_note(u,if forward{"工具结果继续分析"}else{"工具结果只在本机查看"});
                    if u.button("恢复工具提醒").clicked(){self.tool_choice=None;}
                });
            }
        });
    }
    fn settings(&mut self, u: &mut Ui, data: &Value) -> Option<Value> {
        let mut cmd = None;
        let editing=self.scene==Scene::Edit;
        if crate::ui::back_button(u,if editing{"返回模型连接"}else{"返回对话"}).clicked() {
            self.switch(if editing{Scene::Connections}else{Scene::Chat});
            return None;
        }
        u.add_space(5.);
        let space=(u.available_height()-if editing{52.}else{0.}).max(60.);
        ScrollArea::vertical().id_salt(("assistant settings",editing,st(&data["review"]["ticket"])))
            .max_height(space).auto_shrink([false,!editing]).show(u,|u|{
            match self.scene{
                Scene::Connections=>{
                    u.horizontal_wrapped(|u|{
                        u.label(RichText::new("模型连接").font(crate::ui::heading(24.)));
                        u.with_layout(Layout::right_to_left(Align::Center),|u|{
                            if crate::ui::header_action(u,"新增连接","新增连接",true).clicked(){self.switch(Scene::Edit);}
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
                    small_note(u,"切换连接会新建对话。");
                    u.add_space(6.);
                    let mut rows=arr(&data["connections"]).iter().collect::<Vec<_>>();
                    rows.sort_by_key(|r|!flag(&r["active"]));
                    for r in rows{
                        let id=st(&r["id"]);
                        let enabled=flag(&r["enabled"]);
                        let active=flag(&r["active"])&&data["chat"]["provider"]==r["id"];
                        u.push_id(&id,|u|settings_card(u,|u|{
                            let detail=format!("{}   {}",st(&r["model"]),if r["protocol"]=="responses"{"Responses"}else{"Chat Completions"});
                            if connection_row(u,"stack",&st(&r["name"]),&detail,active,enabled){
                                cmd=Some(json!({"action":"select","id":id}));
                            }
                            u.add(Label::new(RichText::new(st(&r["url"])).color(muted(u)).size(13.)).truncate()).on_hover_text(st(&r["url"]));
                            if self.checking==id{
                                u.horizontal(|u|{u.spinner();small_note(u,"正在读取模型列表…");});
                            }else if let Some(status)=self.checks.get(&id){
                                let ink=match status["state"].as_str(){
                                    Some("ok")=>accent(u),Some("missing")=>u.visuals().warn_fg_color,_=>u.visuals().error_fg_color
                                };
                                let http=status["status"].as_u64().map(|v|format!("   HTTP {v}")).unwrap_or_default();
                                u.label(RichText::new(format!("{}{}   {} ms",st(&status["message"]),http,n(&status["ms"]))).color(ink).size(14.));
                            }
                            u.add_space(3.);
                            u.horizontal_wrapped(|u|{
                                if enabled && u.add(Button::new(RichText::new("测试连接").size(14.)).fill(layer(u,Layer::Message)).corner_radius(9))
                                    .on_hover_text("仅 GET /models 查询模型列表，不发送问题，不调用推理").clicked(){
                                    cmd=Some(json!({"action":"check_models","id":id}));
                                }
                                if u.add(Button::new(RichText::new(if enabled{"编辑连接"}else{"编辑并启用"}).color(accent(u)).size(14.)).fill(layer(u,Layer::Message)).corner_radius(9)).clicked(){
                                    self.switch(Scene::Edit);self.form=Form::edit(r);
                                }
                                u.menu_button(RichText::new("更多操作").color(muted(u)).size(14.),|u|crate::ui::menu_body(u,|u|{
                                    if enabled&&u.button("停用连接").clicked(){cmd=Some(json!({"action":"disable","id":id}));u.close_menu();}
                                    if u.button(RichText::new("删除连接").color(u.visuals().error_fg_color)).clicked(){self.delete=id.clone();u.close_menu();}
                                }));
                            });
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
                        if connection_row(u,"lock","本机模式","仅在电脑上筛选和整理",data["chat"]["provider"].is_null(),true){
                            cmd=Some(json!({"action":"select"}));
                        }
                    });
                    u.add_space(7.);
                    self.sharing_settings(u);
                    let open=u.id().with("mcp open");
                    let help=u.id().with("mcp help");
                    let mut expanded=u.data(|d|d.get_temp::<bool>(open).unwrap_or(false));
                    let mut pinned=u.data(|d|d.get_temp::<bool>(help).unwrap_or(false));
                    u.horizontal(|u|{
                        let label="外部 MCP 访问";
                    let font=TextStyle::Button.resolve(u.style());
                    let galley=u.painter().layout_no_wrap(label.into(),font,u.visuals().text_color());
                    let (r,hit)=u.allocate_exact_size(vec2(galley.size().x+48.,34.),Sense::click());
                    let hit=hit.on_hover_cursor(CursorIcon::PointingHand);
                    hit.widget_info(||WidgetInfo::labeled(WidgetType::Button,u.is_enabled(),label));
                    let style=u.style().interact(&hit);
                    let ink=style.fg_stroke.color;
                    u.painter().rect(r,13,style.weak_bg_fill,style.bg_stroke,StrokeKind::Inside);
                    let turn=motion::value(u.ctx(),open.with("turn"),expanded as u8 as f32,0.15);
                    let rotate=emath::Rot2::from_angle(turn*std::f32::consts::FRAC_PI_2);
                    let center=r.left_center()+vec2(17.,0.);
                    let points=[vec2(-2.5,-5.),vec2(2.5,0.),vec2(-2.5,5.)].map(|p|center+rotate*p);
                    u.painter().add(Shape::line(points.to_vec(),Stroke::new(1.65_f32,ink)));
                    u.painter().galley_with_override_text_color(r.left_center()+vec2(32.,-galley.size().y*0.5),galley,ink);
                    if hit.clicked(){
                            expanded=!expanded;
                            if !expanded{pinned=false;}
                        }
                        let info=u.add_sized([32.,32.],Button::new(RichText::new("?").size(16.)).corner_radius(16));
                        if info.clicked(){pinned=!pinned;}
                        if !pinned {info.on_hover_ui(|u|{u.set_max_width(300.);mcp_notes(u);});}
                    });
                    u.data_mut(|d|{d.insert_temp(open,expanded);d.insert_temp(help,pinned);});
                    if pinned{settings_card(u,mcp_notes);}
                    if expanded {
                        small_note(u,"仅授权可信程序。相册信息可能被转发。");
                        u.horizontal_wrapped(|u|{
                            if u.button("授权 10 分钟").clicked(){cmd=Some(json!({"action":"grant"}));}
                            if !self.grant.is_empty() && u.button("复制临时令牌").clicked(){u.ctx().copy_text(self.grant.clone());}
                            if u.button("接收草稿").on_hover_text("先复核，再决定是否应用").clicked(){cmd=Some(json!({"action":"import_proposal"}));}
                            if u.button("撤销授权").clicked(){cmd=Some(json!({"action":"revoke"}));}
                        });
                    }
                }
                Scene::Edit=>self.form.fields(u),
                _=>{}
            }
        });
        if editing && self.scene==Scene::Edit {
            cmd=self.form.save_footer(u);
        }
        cmd
    }
    fn review_prompt(&mut self,u:&mut Ui,data:&Value)->Option<Value>{
        let r=&data["review"];
        let pics=arr(&r["pictures"]);
        let photos=!pics.is_empty();
        let chat=&data["chat"];
        let local=flag(&r["local"]);
        let mut cmd=None;
        let mut valid=false;
        let title=if photos{format!("发送这 {} 张小图？",pics.len())}
            else if flag(&r["hasResults"]){"继续分析结果？".into()}else{"发送前核对".into()};
        u.label(RichText::new(title).font(crate::ui::heading(22.)));
        let url=st(&r["url"]);
        let host=url.split("://").last().unwrap_or("").split('/').next().unwrap_or("");
        u.add(Label::new(RichText::new(format!("{}    {host}",st(&r["model"]))).size(14.).color(muted(u))).truncate()).on_hover_text(&url);
        let room=(u.ctx().screen_rect().height()-208.).clamp(78.,525.);
        ScrollArea::vertical().id_salt(("outgoing review",st(&r["ticket"])))
            .max_height(room).auto_shrink([false,true]).show(u,|u|{
            u.set_width(u.available_width());
            if photos{
                if self.previews.is_empty(){
                    self.previews=pics.iter().filter_map(|p|decode_preview(u.ctx(),p.as_str()?)).collect();
                }
                let side=((u.available_width()-22.)/3.).min(140.);
                u.horizontal(|u|{
                    for im in &self.previews{
                        let (tile,_)=u.allocate_exact_size(Vec2::splat(side),Sense::hover());
                        u.painter().rect_filled(tile,12,layer(u,Layer::Code));
                        let size=im.size_vec2();
                        let fit=Rect::from_center_size(tile.center(),size*(tile.size()/size).min_elem());
                        egui::Image::new(im).corner_radius(10).paint_at(u,fit);
                    }
                });
                if self.previews.len()!=pics.len(){u.colored_label(u.visuals().error_fg_color,"无法读取全部预览，请取消后重选。");}
            }
            if !st(&r["question"]).is_empty(){
                u.add(Label::new(RichText::new(st(&r["question"])).size(16.)).wrap().selectable(true));
            }
            if flag(&r["hasResults"]){
                u.label(st(&r["summary"]));
                if u.button("仅在本机查看").clicked(){cmd=Some(json!({"action":"keep_results","ticket":r["ticket"]}));}
            }
            if photos{
                small_note(u,if local{"在本机分析小图。"}else{"仅发送本次附图的小图。粘贴的图片会在本机对话中保留预览。"});
            }else if !flag(&r["chat"]){
                small_note(u,&format!("仅发送 {} 项的文字信息，不含照片。",n(&r["count"])));
            }
            if n(&r["history"])>0 || n(&r["toolCount"])>0{
                small_note(u,&format!("附带 {} 轮对话和 {} 个工具说明。",n(&r["history"]),n(&r["toolCount"])));
            }
            if !local{small_note(u,&format!("服务商可能保留请求并收费。已调用 {} / {} 次。",n(&chat["calls"]),n(&data["maxCalls"])));}
            CollapsingHeader::new("查看完整请求").id_salt(("request",st(&r["ticket"]))).show(u,|u|{
                u.label(&url);
                u.add(Label::new(RichText::new(st(&r["text"])).size(13.)).wrap().selectable(true));
            });

                    if !flag(&r["local"]){

                        let fixed = !chat["budget"].is_null();
                        egui::CollapsingHeader::new("金额预算（选填）")
                            .id_salt(("budget", st(&chat["sid"])))
                            .default_open(fixed)
                            .show(u, |u| {
                                u.label(RichText::new(format!("按服务端上限填写人民币分，已预留 {} 分。超时也会预留。",n(&chat["reserved"]))).size(14.).color(muted(u)));
                                u.horizontal_wrapped(|u|{
                                    u.label("对话预算");
                                    u.add_enabled(!fixed,TextEdit::singleline(&mut self.budget).desired_width(72.).char_limit(7)).changed();
                                    u.label("单次上限");
                                    u.add(TextEdit::singleline(&mut self.cap).desired_width(72.).char_limit(7)).changed();
                                });
                            });
                    }

                    let budget=if flag(&r["local"]){Some(0)}else{self.budget.parse::<u32>().ok()};
                    let cap=if flag(&r["local"]){Some(0)}else{self.cap.parse::<u32>().ok()};
                    let unbounded=!flag(&r["local"]) && chat["budget"].is_null() && self.budget.is_empty() && self.cap.is_empty();
                    let fits=unbounded || budget.zip(cap).is_some_and(|(b,v)|b<=1_000_000 && v as usize+n(&chat["reserved"])<=b as usize);
                    if !fits {u.label("请核对金额，单次上限不能超过剩余预算。");}

            if photos && unbounded && self.photo_review().is_some(){
                u.add(crate::ui::option_switch(&mut self.remember_photos,"本次对话不再提醒",false));
                small_note(u,"之后向此模型主动发送小图时直接发送。可在模型连接中恢复提醒。");
            }else{
                self.remember_photos=false;
            }
            valid=fits && (!photos || pics.len()==self.previews.len() && pics.len()<=3);
        });
        u.add_space(4.);
        u.allocate_ui_with_layout(vec2(u.available_width(),38.),Layout::right_to_left(Align::Center),|u|{
            if u.add_enabled(valid,primary(u,"确认发送",false)).clicked(){
                let unbounded=!local && chat["budget"].is_null() && self.budget.is_empty() && self.cap.is_empty();
                let cap=if local{Some(0)}else{self.cap.parse::<u32>().ok()};
                let budget=if local{Some(0)}else{self.budget.parse::<u32>().ok()};
                if photos && unbounded && self.remember_photos{self.photo_choice=self.photo_review().map(|x|x.0);}
                cmd=Some(json!({"action":"approve","ticket":r["ticket"],"agree":true,"imageConsent":photos,"cap":cap,"budget":budget,"noBudget":unbounded}));
            }
            if u.button("取消").clicked(){self.switch(Scene::Chat);}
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
            let generating=self.streaming||self.direct;
            if home||self.scene!=Scene::Chat||busy && !generating||u.available_width()<=340. {
                u.label(RichText::new("AI 助手").font(crate::ui::heading(23.)));
            }
            if busy && !generating {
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
                let font=crate::ui::heading(16.);
                let width=u.painter().layout_no_wrap(model.clone(),font.clone(),u.visuals().text_color()).size().x;
                let (r,b)=u.allocate_exact_size(vec2((width+25.).min(available),32.),Sense::click());
                let ink=if b.hovered(){accent(u)}else{u.visuals().text_color()};
                let mut job=egui::text::LayoutJob::simple_singleline(model.clone(),font,ink);
                job.wrap.max_width=r.width()-23.;job.wrap.max_rows=1;job.wrap.break_anywhere=true;
                let g=u.painter().layout_job(job);
                u.painter().galley(r.left_center()-vec2(0.,g.size().y/2.),g,ink);
                crate::icons::draw(u.painter(),r.right_center()-vec2(10.,0.),16.,ink,"向下");
                b.widget_info(||WidgetInfo::labeled(WidgetType::Button,!busy,format!("{model} 连接设置")));
                if b.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("连接设置").clicked() && !busy {
                    self.switch(Scene::Connections);
                }
            }
            u.with_layout(Layout::right_to_left(Align::Center), |u| {
                u.add_enabled_ui(!busy, |u| {
                    if self.folded && self.scene==Scene::Chat && u.max_rect().width()>410. && (!arr(&data["chat"]["rows"]).is_empty() || data["chat"]["proposal"]=="plan") {
                        let count=arr(&data["chat"]["rows"]).len();
                        if u.button(format!("展开候选（{count}）")).clicked(){self.folded=false;self.chat_tab=false;}
                    }
                    if crate::ui::header_action(u,"新对话","新对话",true).clicked(){
                        cmd=Some(json!({"action":"new"}));
                    }
                    if crate::ui::header_tool(u,"相册管理","连接设置").clicked(){
                        self.switch(Scene::Connections);
                    }
                });
            });
        });
        cmd
    }

    pub(super) fn paste_picture(&mut self,ctx:&Context)->bool{
        if self.pending.is_some() || self.streaming || self.direct || !self.paste_focus.is_some_and(|id|ctx.memory(|m|m.has_focus(id))) {return false;}
        let Ok(mut clipboard)=arboard::Clipboard::new() else{return false};
        let Ok(img)=clipboard.get_image() else{return false};
        drop(clipboard);
        self.attach(ctx,clip_jpeg(img))
    }
    fn attach(&mut self,ctx:&Context,key:Option<String>)->bool{
        if self.pictures.len()>=3 {self.note="最多添加 3 张图片".into();return true;}
        let Some(key)=key else{self.note="图片过大或格式不支持".into();return true};
        if self.pictures.contains(&key){self.note="已添加这张图片".into();return true;}
        if let Some(tex)=decode_preview(ctx,&key[5..]){
            self.clips.push((key.clone(),tex));
            self.pictures.push(key);
            self.focus_input=true;
            self.note.clear();
            self.chat_tab=true;
        }
        true
    }
    fn attachment_height(&self, width: f32) -> f32 {
        if self.pictures.is_empty() { return 0.; }
        let side = ((width - 64.) / 3.).clamp(30., 56.);
        side + 12.
    }

    fn attachment_row(&mut self, u: &mut Ui, images: &mut Images, r: Rect, height: f32) {
        let side = height - 12.;
        let p = u.painter().clone();
        let mut remove = None;
        for (i, id) in self.pictures.iter().take(3).enumerate() {
            let start = r.min + vec2(17. + i as f32 * (side + 12.), 15.);
            let tile = Rect::from_min_size(start, Vec2::splat(side));
            let t = motion::appear(u.ctx(), u.id().with(("attachment", i)), 0.16);
            let tile = tile.shrink(2. * (1. - t));
            let clip = self.clips.iter().find(|(key, _)| key == id);
            if let Some((_, tex)) = clip {
                let size = tex.size_vec2();
                let uv = Rect::from_center_size(pos2(0.5, 0.5), Vec2::splat(size.min_elem()) / size);
                p.add(epaint::RectShape::filled(tile, 12, Color32::WHITE).with_texture(tex.id(), uv));
            } else {
                thumb(u, images, id, tile, None);
            }
            p.rect_stroke(tile, 12, outline(u, surface(u), false), StrokeKind::Inside);
            let at = tile.right_top() + vec2(-4., 4.);
            let close = Rect::from_center_size(at, Vec2::splat(22.));
            let res = u.interact(close, u.id().with(("remove photo", i)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, u.is_enabled(), format!("移除第 {} 张图片", i+1)));
            let hot = res.hovered() || res.has_focus();
            let fill = if hot { accent(u) } else { u.visuals().text_color() };
            p.circle_filled(at, 10., surface(u));
            p.circle_filled(at, 8.5, fill);
            for dy in [-2.9, 2.9] {
                let v = vec2(2.9, dy);
                p.line_segment([at-v, at+v], Stroke::new(1.45_f32, u.visuals().panel_fill));
            }
            if res.on_hover_text("移除图片").clicked() { remove = Some(i); }
            if clip.is_some() {
                u.interact(tile.shrink2(vec2(0., 15.)), u.id().with(("pasted image", i)), Sense::hover())
                    .on_hover_text("仅本轮使用，本机对话保留小图");
            }
        }
        if let Some(i) = remove {
            self.pictures.remove(i);
            self.note.clear();
            self.focus_input = true;
        }
    }

    // Measure wrapped lines (including a trailing newline) with the same font
    // and usable width as TextEdit. Beyond five lines the editor scrolls.
    fn draft_growth(&self,u:&Ui,width:f32,home:bool,space:f32)->f32 {
        if self.draft.is_empty() || space<=0. {return 0.;}
        let font=FontId::proportional(if home {17.} else {16.});
        let row=u.fonts(|f| f.row_height(&font));
        let layout=u.painter().layout(self.draft.clone(),font,Color32::WHITE,(width-54.).max(40.));
        (layout.size().y-row).ceil().clamp(0.,(row*4.).ceil().min(space))
    }
    fn composer(&mut self, u: &mut Ui, images: &mut Images, data: &Value, home: bool) -> Option<Value> {
        let mut cmd = None;
        let label = st(&data["chat"]["label"]);
        let model = self.model_label(data);
        let hint = muted(u);
        let r = u.max_rect();
        let attachments = self.attachment_height(r.width());
        let prompt = if home && (label.starts_with("已选照片") || label.starts_with("当前相册")) {
            format!("{}，想怎么选？", label.replace(" · ", " "))
        } else if home {
            "描述照片，或问我一个问题".to_owned()
        } else {
            "继续调整，或输入新要求".to_owned()
        };
        // Keep transient notices clear of the input, including its attachment strip.
        if !home {
            crate::ui::reserve_notice_space(u.ctx(), r.top());
        }
        let compact = r.height() - attachments < 90.;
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
        if attachments > 0. {
            self.attachment_row(u, images, r, attachments);
        }
        let input = Rect::from_min_max(
            r.min + vec2(18., attachments + if compact { 12. } else { 17. }),
            r.right_bottom() - vec2(18., if compact { 43. } else { 51. }),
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
        let edit = ScrollArea::vertical().id_salt("draft-scroll").animated(false).min_scrolled_height(1.).max_height(input.height())
            .auto_shrink([false, false]).show(&mut text, |u| {
                u.add(TextEdit::multiline(&mut self.draft)
                    .id_salt("assistant-message")
                    .return_key(KeyboardShortcut::new(Modifiers::SHIFT,Key::Enter))
                    .desired_rows(1)
                    .min_size(vec2(input.width()-10.,input.height()))
                    .font(FontId::proportional(if home { 17. } else { 16. }))
                    .frame(false).char_limit(1000)
                    .desired_width(u.available_width())
                    .hint_text(RichText::new(prompt).color(hint)))
            }).inner;
        self.paste_focus=(u.is_enabled() && edit.has_focus()).then_some(edit.id);
        if self.focus_input && u.is_enabled() {
            edit.request_focus();
            self.focus_input = false;
        }
        if edit.changed() {
            self.saving = Some(Instant::now());
        }
        let enter = u.is_enabled() && edit.has_focus() && send_key;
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
        let generating=self.streaming || self.direct;
        let stopping=self.pending.as_ref().is_some_and(|j| j.stopped);
        let ready = !generating && !self.draft.trim().is_empty();
        controls.horizontal_centered(|u| {
            u.spacing_mut().item_spacing.x = 5.;
            if self.editing.is_some() && !generating {
                if u.button("取消编辑").clicked() { self.cancel_edit(); }
            } else if u.add_enabled_ui(!generating, |u| icon_button(u, "plus", &if label.is_empty(){"全部指令".to_owned()}else{format!("全部指令\n检索范围　{}",label.replace(" · ","　"))}, 32.)).inner.clicked() {
                self.quick = !self.quick;
                self.chat_tab = self.quick;
            }
            if !generating && self.pending.is_none() && u.available_width()>180.
                && icon_button(u,"image","添加图片，也可按 Ctrl+V 粘贴",32.).clicked() {
                if let Some(path)=pick_reference(){self.attach(u.ctx(),load_reference(&path));}
            }
            u.with_layout(Layout::right_to_left(Align::Center), |u| {
                let (circle, send) = u.allocate_exact_size(
                    Vec2::splat(if compact { 33. } else { 38. }),
                    Sense::click(),
                );
                let fill = if generating && !stopping { u.visuals().text_color() } else if ready { accent(u) } else { hint.gamma_multiply(0.55) };
                p.circle_filled(
                    circle.center(),
                    circle.width() / 2.,
                    if send.hovered() && ready {
                        fill.gamma_multiply(0.82)
                    } else {
                        fill
                    },
                );
                if generating {
                    p.rect_filled(Rect::from_center_size(circle.center(),Vec2::splat(13.)),3,u.visuals().panel_fill);
                } else {
                    glyph(&p, circle.center(), "up", u.visuals().panel_fill, 21.);
                }
                let send = send
                    .on_hover_text(if generating {if stopping {"正在停止"} else {"停止生成"}}
                        else if self.editing.is_some() {"重新发送并替换这一轮及后续回复"}
                        else {"Enter 发送 · Shift+Enter 换行"})
                    .on_hover_cursor(CursorIcon::PointingHand);
                if generating && !stopping && send.clicked() {
                    cmd=Some(json!({"action":"stop"}));
                } else if ready && (send.clicked() || enter) {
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
                if generating { return; }
                if self.editing.is_some() {
                    u.label(RichText::new(if narrow {"重发"} else {"重发将替换此处及后续回复"}).size(12.).color(hint));
                    return;
                }
                if self.pictures.len()==1 {
                    if u.button("以图搜图").on_hover_text("用这张图在当前范围内找相似照片，仅在本机比对").clicked(){
                        cmd=Some(json!({"action":"chat","text":"以图搜图","pictures":self.pictures}));
                    }
                    return;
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

    fn welcome(&mut self, u: &mut Ui, images: &mut Images, data: &Value) -> Option<Value> {
        let area = u.max_rect();
        let small = area.height() < 360. || area.width() < 540.;
        let width = (area.width() - 20.).clamp(280., 678.);
        let attachments = self.attachment_height(width);
        let free=(area.height()-attachments-if small {218.}else{264.}).max(0.);
        let extra=self.draft_growth(u,width,true,free);
        let height = attachments + if small { 86. } else { 96. } + extra;
        let x = area.center().x;
        let y = area.top() + (free-extra)*0.43;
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
        let cmd = self.composer(&mut region(u, "compose", field), images, data, true);
        let gap = if small { 7. } else { 14. };
        let cw = ((width - 2. * gap) / 3.).min(146.);
        let top = field.bottom() + if small { 13. } else { 21. };
        for (i, (icon, label, sample)) in [
            ("search", "找照片", "找去年海边的日落，最多 12 张"),
            ("star", "挑选佳作", "优选照片"),
            ("book", "整理成册", "挑选最多 12 张照片，整理成一本相册"),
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

    // Store only small texture keys in the per-frame state. Drop previews when
    // switching conversations or truncating the conversation during an edit.
    fn cache_sent(&mut self,c:&Context,value:&mut Value) {
        self.enlarged=None;
        let mut old=std::mem::take(&mut self.sent_images);
        if let Some(turns)=value["chat"]["turns"].as_array_mut(){
            for turn in turns {
                if let Some(pics)=turn.get_mut("picturePreviews").and_then(Value::as_array_mut){
                    for pic in pics.iter_mut().take(3){
                        let raw=pic.take();
                        let Some(hex)=raw.as_str().filter(|s|!s.is_empty()&&s.len()<=600_000) else{continue};
                        let key=Id::new(hex).value();
                        if !self.sent_images.contains_key(&key){
                            let Some(entry)=old.remove(&key).or_else(||decode_preview(c,hex).map(|t|(t,hex.to_owned()))) else{continue};
                            self.sent_images.insert(key,entry);
                        }
                        if self.sent_images[&key].1==hex{
                            *pic=json!(key);
                        }
                    }
                }
            }
        }
    }
    fn message_image(&self,images:&mut Images,turn:&Value,i:usize)->Option<(TextureId,Vec2)>{
        let library=if flag(&turn["pending"]){
            let key=self.in_flight.get(i)?;
            if key.starts_with("clip:"){
                let (_,tex)=self.clips.iter().find(|(id,_)|id==key)?;
                return Some((tex.id(),tex.size_vec2()));
            }
            key.as_str()
        }else{
            let id=turn["pictureOrder"][i].as_str().unwrap_or("");
            if id.is_empty(){
                let (tex,_)=self.sent_images.get(&turn["picturePreviews"][i].as_u64()?)?;
                return Some((tex.id(),tex.size_vec2()));
            }
            id
        };
        if images.masked(library){return None;}
        images.image(images.resource("/thumb/",library))
    }
    fn message_pictures(&mut self,u:&mut Ui,images:&mut Images,turn:&Value,index:usize){
        let count=if flag(&turn["pending"]){self.in_flight.len()}else{
            arr(&turn["pictureOrder"]).len().max(turn["images"].as_u64().unwrap_or(0) as usize)
        }.min(3);
        if count==0{return;}
        let width=((u.available_width()-18.)/count as f32).clamp(36.,if count==1 {210.} else {135.});
        u.with_layout(Layout::right_to_left(Align::TOP),|u|{
            u.spacing_mut().item_spacing.x=7.;
            for i in (0..count).rev(){
                if let Some((id,size))=self.message_image(images,turn,i){
                    // Keep very small attachments visible and clickable in chat history.
                    let scale = (width / size.x).min(160. / size.y);
                    let fit = size * scale.min((64. / size.max_elem()).max(1.));
                    let response=u.add(egui::Image::new((id,fit)).corner_radius(14).sense(Sense::click()))
                        .on_hover_cursor(CursorIcon::ZoomIn);
                    if response.clicked(){self.enlarged=Some((index,i));}
                }else{
                    let label=if st(&turn["pictureOrder"][i]).is_empty(){"未保留预览"}else{"图片不可用"};
                    u.add_sized(vec2(width.min(100.),54.),Label::new(RichText::new(label).size(13.).color(muted(u))).truncate());
                }
            }
        });
    }
    fn thread(&mut self, u: &mut Ui, data: &Value, images:&mut Images) -> Option<Value> {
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
                    let t=motion::appear(u.ctx(),Id::new("attachment tools"),0.19);
                    u.multiply_opacity(0.6+0.4*t);
                    u.horizontal(|u|{
                        if crate::ui::back_button(u,"返回对话").clicked(){self.quick=false;}
                        u.label(RichText::new("本机指令").font(crate::ui::heading(21.)));
                        if u.available_width()>130.{u.with_layout(Layout::right_to_left(Align::Center),|u|{u.weak("仅在电脑上运行");});}
                    });
                    let groups=[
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
                    ];
                    u.add_space(14.);
                    let gap=if rect.width()<470.{9.}else{18.};
                    let side=(rect.width()*0.26).clamp(92.,156.);
                    let height=(rect.bottom()-u.cursor().top()-3.).max(176.);
                    let area=Rect::from_min_size(u.cursor().min,vec2(u.available_width(),height));
                    u.allocate_rect(area,Sense::hover());
                    let rail=Rect::from_min_size(area.min,vec2(side,height));
                    u.painter().rect_filled(rail,17,layer(u,Layer::Panel));
                    let mut left=region(u,"command categories",rail.shrink(7.));
                    ScrollArea::vertical().id_salt("command rail").show(&mut left,|u|{
                        u.spacing_mut().item_spacing.y=5.;
                        for (i,(label,_)) in groups.iter().enumerate(){
                            let (r,b)=u.allocate_exact_size(vec2(u.available_width(),40.),Sense::click());
                            let b=b.on_hover_cursor(CursorIcon::PointingHand);
                            if b.clicked(){self.category=i;self.command_query.clear();}
                            let on=self.category==i;
                            if on||b.hovered(){u.painter().rect_filled(r,12,layer(u,if on{Layer::Message}else{Layer::Panel}));}
                            let ink=if on{accent(u)}else{u.visuals().text_color()};
                            let glyphs=["搜索","我的相册","AI 助手","人脸","人物","相册管理"];
                if side>=120.{crate::icons::draw(u.painter(),r.left_center()+vec2(19.,0.),18.,ink,glyphs[i]);}
                u.painter().text(r.left_center()+vec2(if side>=120.{37.}else{6.},0.),Align2::LEFT_CENTER,*label,FontId::proportional(15.),ink);
                        }
                    });
                    let mut right=region(u,"command body",Rect::from_min_max(area.min+vec2(side+gap,0.),area.max));
                    let u=&mut right;
                    let (r,_)=u.allocate_exact_size(vec2(u.available_width(),40.),Sense::hover());
                    u.painter().rect_filled(r,14,layer(u,Layer::Panel));
                    glyph(u.painter(),r.left_center()+vec2(19.,0.),"search",muted(u),17.);
                    u.put(Rect::from_min_max(r.min+vec2(35.,7.),r.max-vec2(12.,7.)),TextEdit::singleline(&mut self.command_query).hint_text("搜索这组指令").frame(false));
                    let query=self.command_query.trim().to_lowercase();
                    u.add_space(5.);
                    ScrollArea::vertical().id_salt(("command list",self.category,query.is_empty())).max_height((height-56.).max(90.)).show(u,|u|{
                        let mut found=false;
                        for &sample in &groups[self.category].1 {
                            if !sample.to_lowercase().contains(&query){continue;}
                            found=true;
                            let (name,args)=sample.split_once(' ').unwrap_or((sample,""));
                            let width=u.available_width();
                            let (r,b)=u.allocate_exact_size(vec2(width,if width<255. && !args.is_empty(){58.}else{42.}),Sense::click());
                            let b=b.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(sample);
                            if b.hovered(){u.painter().rect_filled(r,11,layer(u,Layer::Message));}
                            let text=u.painter().with_clip_rect(r.shrink2(vec2(5.,2.)).intersect(u.clip_rect()));
                            let start=r.left_center()+vec2(10.,0.);
                            text.text(start-vec2(0.,if r.height()>50.{12.}else{0.}),Align2::LEFT_CENTER,name,FontId::proportional(15.),u.visuals().text_color());
                            if r.height()>50.{text.text(start+vec2(0.,12.),Align2::LEFT_CENTER,args,FontId::proportional(12.),muted(u));}
                            else{text.text(r.right_center()-vec2(34.,0.),Align2::RIGHT_CENTER,args,FontId::proportional(13.),muted(u));}
                            glyph(&text,r.right_center()-vec2(15.,0.),"right",muted(u),14.);
                            if b.clicked(){self.draft=sample.into();self.quick=false;self.focus_input=true;self.saving=Some(Instant::now());}
                        }
                        if !found {u.weak("没有匹配的指令");}
                    });
                    return;
                }
                for (turn_index, turn) in arr(&chat["turns"]).iter().enumerate() {
                    u.add_space(if turn_index == 0 {12.} else {26.});
                    self.message_pictures(u,images,turn,turn_index);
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
                        if !saved && !self.streaming && !self.direct && message_action(u, "pencil", "修改后重发").clicked() {
                            self.start_edit(turn_index,st(&turn["text"]));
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
                    if turn_index+1==arr(&chat["turns"]).len() && !flag(&turn["pending"]){
                        let pictures=arr(&turn["pictureOrder"]);
                        if !pictures.is_empty(){
                            u.horizontal_wrapped(|u|{
                                for (i,id) in pictures.iter().take(3).enumerate(){
                                    if !arr(&chat["rows"]).iter().any(|row|row["id"]==*id){continue;}
                                    let r=u.button(format!("{}第 {} 张",if turn["suggested"]==*id{"推荐 · "}else{""},i+1));
                                    if r.hovered()||r.has_focus()||r.clicked(){
                                        u.ctx().data_mut(|d|d.insert_temp(Id::new("reply target"),st(id)));
                                        if r.clicked(){self.folded=false;self.chat_tab=false;}
                                    }
                                }
                            });
                        }
                    }
                    let tools = arr(&turn["tools"]);
                    if !tools.is_empty() {
                        egui::CollapsingHeader::new(RichText::new(format!("已调用 {} 个相册工具",tools.len())).color(muted(u)).size(14.))
                            .id_salt(("tools", turn_index)).default_open(false).show(u, |u| {
                                let t=motion::appear(u.ctx(),u.id().with("tool steps"),0.22);
                                u.multiply_opacity(0.45+t*0.55);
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
                                let usage=st(&turn["usage"]);
                                u.label(RichText::new(usage.split(" · ").next().unwrap_or("")).size(12.).color(muted(u))).on_hover_text(usage);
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
                        cmd = Some(json!({"action":"omit","ids":ids,"title":proposal["title"],"reviewAlbum":true}));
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
                    "选片结果"
                };
                let galley = u.painter().layout_no_wrap(
                    title.clone(),
                    crate::ui::heading(21.),
                    u.visuals().text_color(),
                );
                let max_width = (u.available_width() - 147.).max(55.);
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
                u.with_layout(Layout::right_to_left(Align::Center),|u|{
                    if u.button("收起 ›").on_hover_text("保留当前候选和勾选").clicked(){self.folded=true;}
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
        let target=u.ctx().data_mut(|d|d.remove_temp::<String>(Id::new("reply target")));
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
                            let focus=target.as_ref()==Some(&id);
                            if focus && !u.clip_rect().contains_rect(tile){u.scroll_to_rect(tile,Some(Align::Center));}
                            if !u.is_rect_visible(tile) {
                                continue;
                            }
                            let valid =
                                images.versions.get(&id).is_some_and(|v| r["version"] == *v);
                            if valid {
                                thumb(u, images, &id, tile, None);
                                if focus {
                                    let t=motion::appear(u.ctx(),u.id().with(("reference",&id)),0.15);
                                    u.painter().rect_stroke(tile,crate::ui::thumb_radius(tile,false),Stroke::new(2.+t*2.,accent(u)),StrokeKind::Inside);
                                }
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
                            if valid && preview.hovered(){crate::ui::glow(u,tile,1.,crate::ui::thumb_radius(tile,false));}
                            if valid && preview.clicked() {
                                open = Some(id.clone());
                            }
                            if !checked {
                                p.rect_filled(tile, crate::ui::thumb_radius(tile,false), Color32::from_black_alpha(112));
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
                    if u.button(format!("清空 {} 张小图", self.pictures.len()))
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

        let room = u.ctx().screen_rect().height()-82.;
        ScrollArea::vertical()
            .id_salt(("check", st(&chat["sid"])))
            .auto_shrink([false, true])
            .max_height((room - 116.).clamp(62.,380.))
            .show(u, |u| {
                if planned {
                    u.heading("核对操作");
                    u.label(st(&plan["summary"]));
                    if !chosen.is_empty() {
                        u.strong(format!("将处理下方 {} 张照片", chosen.len()));
                    }
                } else if star {
                    u.heading(format!("核对收藏（{} 张）", chosen.len()));
                } else {
                    u.label(RichText::new("创建相册确认").font(crate::ui::heading(22.)));
                    small_note(u,&format!("将 {} 张照片加入新相册，原文件保留在原位置。",chosen.len()));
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
                                    } else if !st(&r["reason"]).is_empty() {
                                        u.add(Label::new(RichText::new(st(&r["reason"])).size(13.).color(muted(u))).truncate()).on_hover_text(st(&r["reason"]));
                                    }
                                })
                            });
                        }
                    });
                }
            });
        u.add_space(6.);
        u.horizontal_wrapped(|u| {
                if !star && !planned{u.label("相册名称");
                u.add(
                    TextEdit::singleline(&mut self.album)
                        .char_limit(64)
                        .desired_width(206.),
                );
                }
            });
            u.allocate_ui_with_layout(vec2(u.available_width(),38.),Layout::right_to_left(Align::Center),|u|{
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
        let prompt=if was_review{self.tool_scope()}else{None};
        let mut data = self.state.clone();
        if prompt.is_some()||self.streaming || self.direct || self.pending.as_ref().is_some_and(|p|p.action=="keep_results"){
            let question = st(&data["review"]["question"]);
            let text = self.outgoing.clone().unwrap_or(question);
            if self.editing.is_some() {
                data["chat"]["rows"]=json!([]);
                data["chat"]["proposal"]=Value::Null;
            }
            if let Some(turns) = data["chat"]["turns"].as_array_mut() {
                if let Some(i)=self.editing {turns.truncate(i);}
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
        let settings=matches!(self.scene,Scene::Connections|Scene::Edit);
        let confirm=self.scene==Scene::Confirm;
        let popup=confirm||was_review;
        // Give the IME, a menu or confirmation dialog first refusal on Esc.
        if self.editing.is_some() && self.scene == Scene::Chat && !busy && !self.composing
            && !u.memory(|m| m.any_popup_open())
            && u.input_mut(|i| !i.events.iter().any(|e| matches!(e, Event::Ime(_)))
                && i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.cancel_edit();
        }
        let results = !settings
            && (!arr(&chat["rows"]).is_empty() || chat["proposal"] == "plan");
        self.paste_focus=None;
        self.clips.retain(|(id,_)|self.pictures.contains(id)||self.in_flight.contains(id)||self.prior_pictures.contains(id));
        let home =
            !results && !self.quick && arr(&chat["turns"]).is_empty();
        let mut open = None;
        let area = u.available_rect_before_wrap();
        let wide = area.width() >= 696. && area.height() > 305.;
        let split = results && wide && !self.folded;
        let drawer=if wide{(area.width()*0.46).clamp(354.,482.).min(area.width()-332.)}else{area.width()};
        let x = if settings && wide {area.right()-drawer-14.}else if split {
            area.left() + (area.width() * 0.512).floor()
        } else {
            area.right()
        };
        let pad = if x - area.left() < 415. { 10. } else { 20. };
        let head = Rect::from_min_max(area.min + vec2(pad, 0.), pos2(x - pad, area.top() + 55.));
        // Fade only the artwork behind the toolbar, preserving a single continuous canvas.
        if !frost::active(u) && u.visuals().widgets.inactive.weak_bg_fill.a()<255 {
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
        let mut bar=region(u,"header",head);
        if settings||popup{bar.disable();}
        let mut cmd=if settings&&!wide {None}else{self.header(&mut bar,&data,home,busy,token)};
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
        if !self.note.is_empty() && !settings && !popup {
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
        let inset = if (!results || wide && !split) && !home {
            ((x - area.left() - 800.) / 2.).max(pad)
        } else {pad};
        let left = Rect::from_min_max(pos2(area.left() + inset, top), pos2(x - inset, area.bottom()));
        if !settings || wide {
            let mut body = region(u, "main", left);
            if settings||popup{body.disable();}
            if busy && !self.streaming && !self.direct {
                body.disable();
            }
            if home {
                if let Some(v) = self.welcome(&mut body, images, &data) {
                    cmd = Some(v);
                }
            } else {
                let saved = !st(&chat["saved"]).is_empty();
                let height = if saved {
                    0.
                } else {
                    // Leave space for the transcript, the candidates tab and the two 7px gaps.
                    let tabs = if results && !wide { 37. } else { 0. };
                    let attachments = self.attachment_height(left.width());
                    let available = left.height() - tabs - attachments - 14.;
                    let field = if available < 220. {
                        82.
                    } else {
                        96. + self.draft_growth(&body, left.width(), false, available - 96. - 124.)
                    };
                    field + attachments
                };
                let compose = Rect::from_min_size(
                    pos2(left.left(), left.bottom() - height - 7.),
                    vec2(left.width(), height),
                );
                if results && !wide {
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
                            format!("候选  {}", arr(&chat["rows"]).len()),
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
                if wide || !results || self.chat_tab {
                    let mut pane = region(&mut body, "dialogue", content);
                    if let Some(v) = self.thread(&mut pane, &data, images) {
                        cmd = Some(v);
                    }
                }
                if results && (split || !wide && !self.chat_tab) {
                    let gallery = if split {
                        Rect::from_min_max(pos2(x, area.top()), area.max)
                    } else {
                        content
                    };
                    let mut pane = region(u, "candidates", gallery);
                    if busy||popup {
                        pane.disable();
                    }
                    motion::reveal(&mut pane,Id::new("candidate drawer"),if split{24.}else{0.},if split{0.}else{20.},|pane|{
                        let (action,id)=self.draw_candidates(pane,images,&data,!split);
                        if action.is_some(){cmd=action}
                        open=id;
                    });
                }
                if !saved {
                    let mut field = region(&mut body, "compose", compose);
                    if let Some(v) = self.composer(&mut field, images, &data, false) {
                        cmd = Some(v);
                    }
                }
            }
        }
        if settings{
            let rect=Rect::from_min_max(pos2(area.right()-drawer,area.top()),area.max);
            let mut pane=region(u,"connection drawer",rect);
            let margin=if drawer<390.{14.}else{21.};
            if busy{pane.disable();}
            motion::reveal(&mut pane,Id::new("assistant connections"),30.,0.,|pane|{
                let fill=layer(pane,Layer::Panel);
                pane.painter().rect(rect,22,fill,outline(pane,fill,false),StrokeKind::Inside);
                let mut page=region(pane,"connection body",rect.shrink(margin));
                if !self.note.is_empty(){let ink=accent(&page);page.colored_label(ink,&self.note);}
                cmd=self.settings(&mut page,&data);
            });
            if !busy&&cmd.is_none()&&u.input_mut(|i|i.consume_key(Modifiers::NONE,Key::Escape)){
                self.switch(if self.scene==Scene::Edit{Scene::Connections}else{Scene::Chat});
            }
        }
        if let Some(key)=prompt{
            cmd=self.tool_prompt(u.ctx(),key);
            open=None;
        }else if popup {
            let c=u.ctx();
            let width=(c.screen_rect().width()-84.).clamp(250.,if confirm{528.}else{465.});
            let pad=if c.screen_rect().height()<460.{14}else{22};
            let frame=Frame::popup(&c.style()).corner_radius(22).inner_margin(pad);
            let modal=egui::Modal::new(Id::new(("assistant confirmation",confirm))).frame(frame)
                .backdrop_color(Color32::from_black_alpha(if c.style().visuals.dark_mode{95}else{64}))
                .show(c,|u|{
                    u.set_width(width);
                    u.spacing_mut().button_padding=vec2(14.,9.);
                    u.spacing_mut().item_spacing=vec2(9.,9.);
                    if busy{u.disable();}
                    frost::lined(u,pad as f32,22,|u|{
                        if !self.note.is_empty(){small_note(u,&self.note);}
                        if confirm{(cmd,open)=self.confirmation(u,images,&data);}
                        else{cmd=self.review_prompt(u,&data);}
                    });
                });
            if !busy && cmd.is_none() && open.is_none() && modal.should_close(){self.switch(Scene::Chat);}
        }
        if let Some((index,i))=self.enlarged {
            if let Some((id,size))=self.message_image(images,&chat["turns"][index],i){
                let available=(u.ctx().screen_rect().size()-Vec2::splat(90.)).max(Vec2::splat(32.));
                let fit=size*(available/size).min_elem().min(2.);
                let zoom=egui::Modal::new(Id::new("chat photo")).show(u.ctx(),|ui|
                    ui.add(egui::Image::new((id,fit)).corner_radius(12).sense(Sense::click()))
                      .on_hover_cursor(CursorIcon::ZoomOut).clicked());
                if zoom.inner||zoom.should_close(){self.enlarged=None;}
            }else{self.enlarged=None;}
        }
        if was_review && self.scene != Scene::Review && cmd.is_none() {
            cmd = Some(json!({"action":"cancel_review"}));
        }
        if let Some(body) = cmd {
            if body["action"]=="stop" {self.stop(token);}
            else if self.pending.is_none() {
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
        if u.button("成册建议").on_hover_text("先预览本机推荐的照片，关闭后保留建议").clicked(){
            let code=st(&idea["code"]);
            self.dialog("成册建议");
            self.dialog.choice=code;
        }
    }
    pub(super) fn idea_preview(&mut self,u:&mut Ui){
        let idea=&self.assistant.idea;
        let ids=arr(&idea["ids"]);
        if self.assistant.ideas_revision.as_ref()!=Some(&self.revision)
            || self.dialog.choice.is_empty() || idea["code"]!=self.dialog.choice || ids.is_empty()
            || ids.iter().any(|k|!self.index.contains_key(k.as_str().unwrap_or_default())) {
            u.label("图库已更新，请关闭后重新查看建议。");
            return;
        }
        let code=idea["code"].clone();
        let width=u.available_width();
        let gap=7.;
        let cols=6;
        let tile=((width-gap*(cols-1) as f32)/cols as f32).floor();
        let rows=ids.len().div_ceil(cols);
        let film_height=rows as f32*(tile+gap);
        let height=(u.ctx().screen_rect().height()-246.-film_height).clamp(96.,width*0.54);
        let title=st(&idea["title"]).replace(" · ","  ");
        let source=st(&idea["source"]);
        let ink=muted(u);
        u.horizontal(|u|{
            let (title_rect,hit)=u.allocate_exact_size(vec2(width-85.,30.),Sense::hover());
            let mut job=egui::text::LayoutJob::simple_singleline(title.clone(),crate::ui::heading(18.),u.visuals().text_color());
            job.wrap.max_width=title_rect.width();job.wrap.max_rows=1;job.wrap.break_anywhere=true;
            let text=u.painter().layout_job(job);
            u.painter().galley(title_rect.left_center()-vec2(0.,text.size().y*0.5),text,u.visuals().text_color());
            hit.on_hover_text(title);
            u.with_layout(Layout::right_to_left(Align::Center),|u|{
                u.colored_label(ink,format!("{} 张",ids.len()));
            });
        });
        let current=self.dialog.option.min(ids.len()-1);
        let (hero,_)=u.allocate_exact_size(vec2(width,height),Sense::hover());
        thumb(u,&mut self.images,&st(&ids[current]),hero,None);
        let (film,_)=u.allocate_exact_size(vec2(width,film_height),Sense::hover());
        for (i,k) in ids.iter().enumerate(){
            let r=Rect::from_min_size(film.min+vec2((i%cols) as f32,(i/cols) as f32)*(tile+gap),Vec2::splat(tile));
            let hit=u.interact(r,u.id().with(("idea tile",i)),Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            thumb(u,&mut self.images,&st(k),r,None);
            if current==i {
                u.painter().rect_stroke(r,12,Stroke::new(3_f32,accent(u)),StrokeKind::Inside);
            }else if hit.hovered(){crate::ui::glow(u,r,1.,12);}
            if hit.clicked(){self.dialog.option=i;u.ctx().request_repaint();}
        }
        u.label(RichText::new(format!("根据{source}推荐")).size(13.).color(ink));
        u.add_space(4.);
        u.horizontal(|u|{
            if self.assistant.pending.is_some(){u.disable();}
            if u.button("忽略这组").clicked(){
                self.assistant.send(u.ctx(),&self.preview_token,json!({"action":"ignore","code":code}));
                self.dialog=Default::default();
            }
            u.with_layout(Layout::right_to_left(Align::Center),|u|{
                if u.add(primary(u,"去选片",false).min_size(vec2(85.,35.))).on_hover_text("在助手里调整草稿，核对后再建相册").clicked(){
                    self.assistant.scope=Some(json!({"action":"new","idea":code}));
                    self.assistant.idea=Value::Null;
                    self.assistant.ideas_revision=None;
                    self.dialog=Default::default();
                    self.go(Assistant);
                }
                if u.button("稍后再看").clicked(){self.dialog=Default::default();}
            });
        });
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
            } else if let Some(at) = self.assistant.saving.filter(|_|self.assistant.editing.is_none() && self.assistant.scene!=Scene::Review) {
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
    if frost::active(u) {
        return match kind {
            Layer::Panel=>frost::tint(dark,145),
            Layer::Input=>frost::tint(dark,190),
            Layer::Message=>if dark {Color32::from_rgb(96,95,99).gamma_multiply(0.56)}else{Color32::from_rgb(218,217,216).gamma_multiply(0.77)},
            Layer::Code=>frost::tint(dark,155),
        };
    }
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
    if frost::active(u) {return Stroke::new(1_f32,frost::rim(u.visuals().dark_mode));}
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

// egui-winit emits Paste only for text. Observe the local window message without
// swallowing it, and read bitmap data only while the editable composer owns focus.
static PASTE:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
pub(super) fn observe_paste(msg:*const std::ffi::c_void)->bool {
    use windows_sys::Win32::UI::{WindowsAndMessaging::{MSG,WM_KEYDOWN},Input::KeyboardAndMouse::{GetKeyState,VK_CONTROL,VK_MENU}};
    let m=unsafe{&*msg.cast::<MSG>()};
    if m.message==WM_KEYDOWN && m.wParam==0x56 && m.lParam&(1<<30)==0
        && unsafe{GetKeyState(VK_CONTROL as i32)<0 && GetKeyState(VK_MENU as i32)>=0}{
        PASTE.store(true,std::sync::atomic::Ordering::Relaxed);
    }
    false
}
pub(super) fn take_paste()->bool{PASTE.swap(false,std::sync::atomic::Ordering::Relaxed)}
pub(super) fn pick_reference()->Option<std::path::PathBuf>{
    use windows_sys::Win32::UI::{Controls::Dialogs::*,Input::KeyboardAndMouse::GetActiveWindow};
    use std::os::windows::ffi::OsStringExt;
    let mut name=[0u16;32768];
    let filter:Vec<_>="图片文件\0*.jpg;*.jpeg;*.png;*.webp;*.bmp\0\0".encode_utf16().collect();
    let mut dialog:OPENFILENAMEW=unsafe{std::mem::zeroed()};
    dialog.lStructSize=std::mem::size_of::<OPENFILENAMEW>() as u32;
    dialog.hwndOwner=unsafe{GetActiveWindow()};
    dialog.lpstrFilter=filter.as_ptr();
    dialog.lpstrFile=name.as_mut_ptr();
    dialog.nMaxFile=name.len() as u32;
    dialog.Flags=OFN_NOCHANGEDIR|OFN_FILEMUSTEXIST|OFN_PATHMUSTEXIST|OFN_EXPLORER|OFN_DONTADDTORECENT;
    if unsafe{GetOpenFileNameW(&mut dialog)}==0{return None;}
    Some(std::ffi::OsString::from_wide(&name[..name.iter().position(|&v|v==0)?]).into())
}
pub(super) fn load_reference(path:&std::path::Path)->Option<String>{
    use image::ImageDecoder;
    if path.metadata().ok()?.len()>64*1024*1024{return None;}
    let mut decoder=image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.into_decoder().ok()?;
    let (w,h)=decoder.dimensions();
    if w.checked_mul(h)?>50_000_000{return None;}
    let orientation=decoder.orientation().ok()?;
    let mut img=image::DynamicImage::from_decoder(decoder).ok()?.thumbnail(384,384);
    img.apply_orientation(orientation);
    clip_jpeg(arboard::ImageData{width:img.width() as usize,height:img.height() as usize,bytes:img.into_rgba8().into_raw().into()})
}
pub(super) fn clipboard_reference()->Option<String>{
    clip_jpeg(arboard::Clipboard::new().ok()?.get_image().ok()?)
}
fn clip_jpeg(img:arboard::ImageData<'_>)->Option<String>{
    use std::fmt::Write;
    if img.width.checked_mul(img.height)?>50_000_000 || img.width==0 || img.height==0{return None;}
    let mut rgba=image::RgbaImage::from_raw(img.width as u32,img.height as u32,img.bytes.into_owned())?;
    for p in rgba.pixels_mut(){
        let a=p[3] as u32;
        for v in &mut p.0[..3]{*v=((*v as u32*a+255*(255-a)+127)/255) as u8;}
        p[3]=255;
    }
    let mut im=image::DynamicImage::ImageRgba8(rgba);
    if im.width().max(im.height())>384 {im=im.thumbnail(384,384);}
    let mut bytes=Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes,88).encode_image(&im.into_rgb8()).ok()?;
    let mut value=String::from("clip:");
    for byte in bytes{write!(value,"{byte:02x}").ok()?;}
    Some(value)
}
#[test]
fn clipboard_small_copy_has_bounded_dimensions(){
    let s=clip_jpeg(arboard::ImageData{width:1200,height:600,bytes:vec![255;1200*600*4].into()}).unwrap();
    let ctx=Context::default();
    assert_eq!(decode_preview(&ctx,s.strip_prefix("clip:").unwrap()).unwrap().size(),[384,192]);
}
pub(super) fn decode_preview(c: &Context, s: &str) -> Option<TextureHandle> {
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
        u.painter().rect_filled(r, 10, u.visuals().widgets.hovered.weak_bg_fill);
    }
    glyph(u.painter(), r.center(), key, u.visuals().text_color(), 21.);
    res.on_hover_text(label)
        .on_hover_cursor(CursorIcon::PointingHand)
}
fn glyph(p: &Painter, pt: Pos2, name: &str, color: Color32, size: f32) {
    let icon=match name{
        "copy"=>"复制", "pencil"|"new"=>"新对话", "search"=>"搜索",
        "time"=>"精选回忆", "settings"=>"相册管理", "up"=>"上箭头", "right"=>"右箭头",
        "down"=>"向下", "plus"=>"新增连接", "stack"=>"重复与连拍", "image"=>"全部照片",
        "book"=>"我的相册", "star"=>"AI 助手", "check"=>"完成", "lock"=>"疑似证件",
        "grid"=>"页面显示", _=>return,
    };
    crate::icons::draw(p,pt,size,color,icon);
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
                        if let Some((m, _)) = NAV.iter().find(|(_, name)| *name == page) {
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
    fn attachments_remove_only_from_close_button_and_preserve_draft() {
        let ctx = Context::default();
        let mut images = Images::new(ctx.clone());
        let tex = ctx.load_texture("clipboard", ColorImage::new([10, 5], Color32::RED), Default::default());
        let mut d = Desk { draft: "draft".into(), ..Default::default() };
        for size in [vec2(308., 166.), vec2(680., 180.)] {
            d.pictures = vec!["clip:a".into(), "clip:b".into(), "clip:c".into()];
            d.clips = d.pictures.iter().map(|k|(k.clone(), tex.clone())).collect();
            let mut frame = |events: Vec<Event>| {
                let _ = ctx.run(RawInput {
                    events, screen_rect:Some(Rect::from_min_size(Pos2::ZERO,size)), ..Default::default()
                }, |c| {
                    CentralPanel::default().show(c, |u| {
                        assert!(d.composer(u, &mut images, &json!({}), false).is_none());
                    });
                });
                d.pictures.clone()
            };
            frame(vec![]);
            for (pt, count) in [(pos2(51., 47.),3), (pos2(145., 27.),2)] {
                for pressed in [true,false] {
                    let pics = frame(vec![Event::PointerMoved(pt),Event::PointerButton{
                        pos:pt,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE
                    }]);
                    if !pressed {assert_eq!(pics.len(),count);}
                }
            }
            assert_eq!(d.pictures,vec!["clip:a","clip:c"]);
            assert_eq!(d.draft,"draft");
        }
    }

    #[test]
    fn narrow_chat_keeps_composer_and_confirmation_accessible() {
        for (w, h) in [(900., 600.), (1280., 800.)] {
            for scale in [1., 1.25] {
                for (aurora, theme, glass) in [(true, 1, false), (true, 2, false), (false, 1, false), (false, 2, false), (false, 1, true), (false, 2, true)] {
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
                    frost::style(&ctx, glass);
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
                        "AI 助手",
                        "找照片",
                        "整理成册",
                        "挑选佳作",
                        "描述照片",
                        "本机选片",
                    ] {
                        pos(&out, word, rect);
                    }
                    assert!(!out.shapes.iter().any(|s|matches!(&s.shape,epaint::Shape::Text(t) if t.galley.text().contains("全库"))));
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
                        for (button,expected) in [("收起 ›",true),("展开候选",false)] {
                            draw(&mut desk,vec![]);
                            let p=pos(&draw(&mut desk,vec![]),button,rect);
                            draw(&mut desk,vec![Event::PointerMoved(p)]);
                            for pressed in [true,false] {
                                draw(&mut desk,vec![Event::PointerButton{pos:p,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE}]);
                            }
                            assert_eq!(desk.folded,expected);
                            let after=draw(&mut desk,vec![]);
                            pos(&after,"海边日落",rect);
                            pos(&after,"找到 12 张",rect);
                            assert_eq!(arr(&desk.state["chat"]["rows"]).len(),12);
                        }
                        draw(&mut desk,vec![]);
                    } else {
                        pos(&out, "候选  12", rect);
                    }
                    let p = pos(&draw(&mut desk,vec![]), "核对成册", rect);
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
                    draw(&mut desk, vec![]);
                    let out = draw(&mut desk, vec![]);
                    pos(&out, "返回调整", rect);
                    pos(&out, "确认成册", rect);
                    desk.switch(Scene::Review);
                    desk.state["review"] = json!({"text":"synthetic item","url":"http://127.0.0.1:1234/v1/responses","count":1});
                    draw(&mut desk, vec![]);
                    let out = draw(&mut desk, vec![]);
                    pos(&out, "发送前核对", rect);
                    assert!(!desk.remember_photos && desk.pending.is_none());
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
                review_album: false,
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
    fn adopted_picks_open_review_only_with_same_chat_and_live_picks() {
        let ctx = Context::default();
        for (review_album, sid, omitted, expect) in [
            (true, "a", json!([]), true), (false, "a", json!([]), false),
            (true, "b", json!([]), false), (true, "a", json!(["1"]), false),
        ] {
            let mut d = Desk { state: json!({"chat":{"sid":"a"}}), ..Default::default() };
            let (tx, result) = mpsc::channel();
            tx.send(Ok(json!({"chat":{"sid":sid,"rows":[{"id":"1"}],"omitted":omitted}}))).unwrap();
            d.pending = Some(Job {review_album, action: "omit".into(), text: String::new(), result, stopped: false});
            assert!(d.poll(&ctx));
            assert_eq!(d.scene == Scene::Confirm, expect);
        }
    }

    #[test]
    fn copy_action_keeps_markdown_and_pencil_starts_edit() {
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
                    d.thread(u,&data,&mut Images::new(c.clone()));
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
        assert_eq!(desk.editing,Some(0));
        desk.cancel_edit();
        assert_eq!(desk.draft,"");
    }

    #[test]
    fn edit_generation_preserves_next_input() {
        let ctx=Context::default();
        let mut d=Desk{loaded:true,state:json!({"chat":{"sid":"s","turns":[{"text":"old","reply":"obsolete"}]}}),draft:"other".into(),..Default::default()};
        d.start_edit(0,"old".into());
        d.draft="edited".into();
        let mut body=json!({"action":"chat","text":d.draft});
        d.annotate_edit(&mut body);
        assert_eq!(body["editIndex"],0);assert_eq!(body["editOriginal"],"old");
        d.outgoing=Some(std::mem::take(&mut d.draft));
        d.streaming=true;d.focus_input=true;
        for events in [vec![],vec![Event::Text("next".into())],vec![Event::Key{key:Key::Enter,physical_key:None,pressed:true,repeat:false,modifiers:Modifiers::NONE}]] {
            let _=ctx.run(RawInput{events,screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(480.,132.))),..Default::default()},|ctx|{
                CentralPanel::default().show(ctx,|u|assert!(d.composer(u,&mut Images::new(ctx.clone()),&json!({"chat":{"label":"all"}}),false).is_none()));
            });
        }
        assert_eq!(d.draft,"next");
        let(tx,rx)=mpsc::channel();
        tx.send(Ok(json!({"chat":{"sid":"s","draft":"","turns":[{"text":"edited","reply":"new"}]}}))).unwrap();
        d.pending=Some(Job{review_album:false,action:"approve".into(),text:"next".into(),result:rx,stopped:false});
        assert!(d.poll(&ctx));assert_eq!(d.draft,"next");
        assert!(d.outgoing.is_none() && d.editing.is_none() && d.saving.is_some());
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
    fn drafts_measure_wrapping_trailing_newlines_and_height_limit(){
        let ctx=Context::default();
        let _=ctx.run(RawInput::default(),|ctx|{CentralPanel::default().show(ctx,|u|{
            let mut d=Desk::default();
            for home in [true,false] {
                d.draft="A".into();
                assert!(d.draft_growth(u,400.,home,100.)<=1.);
                d.draft.push('\n');
                let two=d.draft_growth(u,400.,home,100.);
                assert!(two>10.);
                d.draft.push_str("B\nC");
                assert!(d.draft_growth(u,400.,home,100.)>two);
                d.draft="long draft ".repeat(30);
                assert_eq!(d.draft_growth(u,280.,home,35.),35.);
            }
        });});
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
                CentralPanel::default().show(ctx,|u|{result=desk.composer(u,&mut Images::new(ctx.clone()),&data,false);});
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
    fn tool_results_stay_here_and_image_approval_stays_explicit(){
        let mut v=json!({"chat":true,"ticket":"x","hasResults":true});
        assert!(Desk::tool_result(&v));
        v["hasResults"]=json!(false);v["pictures"]=json!(["one"]);
        assert!(!Desk::tool_result(&v));
        v["probe"]=json!(true);v["hasResults"]=json!(true);
        assert!(!Desk::tool_result(&v));
    }
    #[test]
    fn result_prompt_renders_over_chat_without_sending(){
        let ctx=Context::default();
        let mut fonts=FontDefinitions::default();
        fonts.families.insert(FontFamily::Name("heading".into()),fonts.families[&FontFamily::Proportional].clone());
        ctx.set_fonts(fonts);
        App::palette(&ctx,false,2);
        let mut images=Images::new(ctx.clone());
        let mut d=Desk{scene:Scene::Review,loaded:true,..Default::default()};
        d.state=json!({"chat":{"sid":"one","provider":"p","turns":[],"rows":[]},"connections":[{"active":true,"id":"p","model":"m","url":"url"}],
            "review":{"question":"查找海边日落","summary":"检索照片 · 30 张","chat":true,"hasResults":true,"count":0,"pictures":[],"model":"m","url":"url","ticket":"one"}});
        let area=Rect::from_min_size(Pos2::ZERO,vec2(890.,550.));
        for _ in 0..3{screen(&ctx,&mut d,&mut images,area,vec![]);}
        let out=screen(&ctx,&mut d,&mut images,area,vec![]);
        pos(&out,"本次对话不再提醒",area);pos(&out,"仅在本机查看",area);
        pos(&out,"继续分析",area);pos(&out,"查找海边日落",area);
        assert!(d.scene==Scene::Review&&d.pending.is_none()&&!d.remember_tools);
    }
    #[test]
    fn remember_tools_only_for_matching_text_followups(){
        let mut d=Desk::default();
        d.state=json!({"chat":{"sid":"one","provider":"p"},"connections":[{"active":true,"id":"p","model":"m","url":"url"}],
            "review":{"chat":true,"hasResults":true,"count":0,"pictures":[],"model":"m","url":"url","ticket":"one"}});
        let original=d.tool_scope().unwrap();
        d.state["chat"]["sid"]=json!("two");assert_ne!(d.tool_scope(),Some(original));
        d.state["chat"]["sid"]=json!("one");d.state["review"]["ticket"]=json!("two");
        assert_eq!(d.tool_scope(),Some(original));
        for (k,v) in [("count",json!(1)),("pictures",json!(["photo"])),("model",json!("m2")),("url",json!("elsewhere")),("localOnly",json!(true))]{
            let old=d.state["review"][k].clone();d.state["review"][k]=v;
            assert_eq!(d.tool_scope(),None);d.state["review"][k]=old;
        }
        d.state["chat"]["budget"]=json!(5);assert_eq!(d.tool_scope(),None);
        assert_eq!(d.finish_tools(false)["action"],"keep_results");
        assert_eq!(d.finish_tools(true)["ticket"],"two");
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
    fn pending_photos() -> Desk {
        let mut d=Desk::default();
        d.switch(Scene::Review);
        d.state=json!({
            "chat":{"sid":"chat1","provider":"p","budget":null},
            "connections":[{"id":"p","active":true,"enabled":true,"model":"m","protocol":"responses","url":"https://example.invalid"}],
            "review":{"ticket":"t","stream":true,"chat":true,"hasResults":false,"toolCount":0,"probe":false,"local":false,
                "model":"m","url":"https://example.invalid","pictures":["ffd8ffd9"],"count":1}
        });
        d.photo_request=Some((d.photo_scope().unwrap(),1));
        d
    }
    #[test]
    fn photo_confirmation_click_then_next_clip_skips_only_the_prompt(){
        let ctx=Context::default();
        let mut fonts=FontDefinitions::default();
        fonts.families.insert(FontFamily::Name("heading".into()),fonts.families[&FontFamily::Proportional].clone());
        ctx.set_fonts(fonts);
        let mut d=pending_photos();
        let clip=clip_jpeg(arboard::ImageData{width:42,height:24,bytes:vec![140;42*24*4].into()}).unwrap();
        d.state["review"]["pictures"]=json!([&clip[5..]]);
        let area=Rect::from_min_size(Pos2::ZERO,vec2(570.,740.));
        let mut cmd=None;
        let mut draw=|events:Vec<Event>,d:&mut Desk|ctx.run(RawInput{events,screen_rect:Some(area),..Default::default()},|c|{
            CentralPanel::default().show(c,|u|{cmd=d.review_prompt(u,&d.state.clone());});
        });
        let _=draw(vec![],&mut d);
        for label in ["本次对话不再提醒","确认发送"]{
            let p=pos(&draw(vec![],&mut d),label,area);
            for pressed in [true,false]{
                let _=draw(vec![Event::PointerMoved(p),Event::PointerButton{pos:p,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE}],&mut d);
            }
        }
        assert_eq!(cmd.unwrap()["imageConsent"],true);
        assert!(d.photo_choice.is_some());
        let mut response=d.state.clone();
        response["review"]["ticket"]=json!("next");
        d.switch(Scene::Chat);
        d.pictures=vec![clip.clone()];
        d.clips=vec![(clip.clone(),decode_preview(&ctx,&clip[5..]).unwrap())];
        d.photo_request=d.submitted_photos(&json!({"action":"chat","pictures":[clip]}));
        let (tx,rx)=mpsc::channel();tx.send(Ok(response)).unwrap();
        d.pending=Some(Job{review_album:false,action:"chat".into(),text:"".into(),result:rx,stopped:false});
        assert!(d.poll(&ctx));
        assert_eq!(d.photo_auto_approval().unwrap()["ticket"],"next");
        assert!(d.photo_auto_approval().is_none());
    }
    #[test]
    fn image_history_roundtrip_edit_cancel_and_clear(){
        let ctx=Context::default();
        let mut d=Desk::default();
        let clip=clip_jpeg(arboard::ImageData{width:48,height:36,bytes:vec![255;48*36*4].into()}).unwrap();
        let mut data=json!({"chat":{"turns":[{"pictureOrder":[""],"picturePreviews":[&clip[5..]],"images":1},{"pictureOrder":[""],"images":1}]}});
        d.cache_sent(&ctx,&mut data);
        d.state=data;
        let mut images=Images::new(ctx.clone());
        assert!(d.message_image(&mut images,&d.state["chat"]["turns"][0],0).is_some());
        assert!(d.message_image(&mut images,&d.state["chat"]["turns"][1],0).is_none());
        d.pictures=vec!["draft".into()];
        d.start_edit(0,"q".into());assert_eq!(d.pictures,vec![clip]);
        d.cancel_edit();assert_eq!(d.pictures,vec!["draft"]);
        d.cache_sent(&ctx,&mut json!({"chat":{"turns":[]}}));assert!(d.sent_images.is_empty());
    }
    #[test]
    fn clipboard_consent_uses_the_same_scoped_repeat_path() {
        let ctx=Context::default();
        let mut d=pending_photos();
        d.photo_choice=d.photo_scope();
        for key in ["clip:aa","clip:aa","clip:bb"] {
            d.pictures=vec![key.into()];
            let body=json!({"action":"chat","pictures":d.pictures});
            d.clips.clear();
            assert_eq!(d.submitted_photos(&body),None);
            d.clips.push((key.into(),ctx.load_texture("sample",ColorImage::new([2,2],Color32::RED),Default::default())));
            assert!(d.submitted_photos(&json!({"action":"chat","pictures":["other"]})).is_none());
            d.photo_request=d.submitted_photos(&body);
            assert_eq!(d.photo_auto_approval().unwrap()["imageConsent"],true);
            assert!(d.photo_auto_approval().is_none());
        }
    }
    #[test]
    fn image_search_declaration_is_not_a_tool_result() {
        let mut d=pending_photos();
        let review=&mut d.state["review"];
        review["toolCount"]=json!(1);
        assert!(d.photo_review().is_none());
        d.state["review"]["imageSearchOnly"]=json!(true);
        assert!(d.photo_review().is_some());
        for (key, value) in [("hasResults",json!(true)),("toolCount",json!(2)),
            ("count",json!(2)),("localOnly",json!(true)),("probe",json!(true))] {
            let old=d.state["review"][key].take();
            d.state["review"][key]=value;
            assert!(d.photo_review().is_none(),"{key}");
            d.state["review"][key]=old;
        }
    }
    #[test]
    fn only_explicit_photos_can_skip_a_repeat_prompt() {
        let mut d=pending_photos();
        assert!(d.photo_auto_approval().is_none());
        d.photo_choice=d.photo_scope();
        assert!(d.photo_auto_approval().is_none());
        d.photo_request=d.photo_review();
        let cmd=d.photo_auto_approval().unwrap();
        assert_eq!(cmd["ticket"],"t");
        assert_eq!(cmd["imageConsent"],true);
        assert!(d.photo_auto_approval().is_none());
    }
    #[test]
    fn photo_reminder_is_scoped_to_one_chat_model_and_request_type() {
        for (path,v) in [
            ("/chat/sid",json!("other")),("/chat/budget",json!(100)),("/chat/provider",json!("other")),
            ("/connections/0/enabled",json!(false)),("/connections/0/model",json!("new")),
            ("/connections/0/protocol",json!("chat")),("/connections/0/url",json!("https://other.invalid")),
            ("/review/url",json!("https://other.invalid")),("/review/model",json!("other")),
            ("/review/chat",json!(false)),("/review/stream",json!(false)),("/review/local",json!(true)),
            ("/review/probe",json!(true)),("/review/hasResults",json!(true)),("/review/toolCount",json!(1)),
            ("/review/pictures",json!(["not hex"])),("/review/count",json!(2)),("/review/ticket",json!(""))
        ]{
            let mut d=pending_photos();
            d.photo_choice=d.photo_scope();
            *d.state.pointer_mut(path).unwrap()=v;
            assert!(d.photo_auto_approval().is_none(),"{path}");
        }
    }
    #[test]
    fn switching_views_forgets_key_and_approval() {
        let mut d = Desk::default();
        d.remember_photos = true;
        d.form.key = "dummy-test".into();
        d.switch(Scene::Chat);
        assert!(d.form.key.is_empty() && !d.remember_photos);
    }
}
