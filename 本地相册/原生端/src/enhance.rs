//! Only a reviewed full image can be promoted from a temporary comparison.
use super::*;
use std::{
    io::{BufRead, BufReader, Read},
    net::{Shutdown, TcpStream},
    sync::{mpsc, Arc, Mutex},
    thread,
};

pub(super) fn supported(p: &Photo) -> bool {
    !p.video
        && p.path.rsplit_once('.').is_some_and(|(_, ext)| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "jpeg" | "jpg" | "png" | "webp"
            )
        })
}
type Render = Result<(ColorImage, String, String), String>;
#[derive(Default)]
struct Link {
    closed: bool,
    socket: Option<TcpStream>,
    progress: Option<(Value, Instant)>,
}
struct Pending {
    started: Instant,
    link: Arc<Mutex<Link>>,
    rx: mpsc::Receiver<Render>,
}
impl Drop for Pending {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.link.lock() {
            guard.closed = true;
            if let Some(s) = guard.socket.take() {
                let _ = s.shutdown(Shutdown::Both);
            }
        }
    }
}

fn fetch(link: Arc<Mutex<Link>>, body: Value, token: String) -> Render {
    let error = "预览连接中断，请重新打开相册后重试";
    let socket =
        super::io::connect("/api/scenery-preview", Some(&body), &token).map_err(|_| error)?;
    {
        let mut guard = link.lock().map_err(|_| error)?;
        if guard.closed {
            return Err("已取消".into());
        }
        guard.socket = Some(socket.try_clone().map_err(|_| error)?);
    }
    // Leave 15 seconds beyond the worker deadline for cleanup and delivery.
    let timeout = if body["center"].is_null() {
        12 * 60
    } else {
        6 * 60
    };
    socket
        .set_read_timeout(Some(Duration::from_secs(timeout + 15)))
        .map_err(|_| error)?;
    let mut reader = BufReader::new(socket.take(32 * 1024 * 1024));
    let mut status = String::new();
    reader.read_line(&mut status).map_err(|_| error)?;
    let mut header = String::new();
    loop {
        header.clear();
        if reader.read_line(&mut header).map_err(|_| error)? == 0 {
            return Err(error.into());
        }
        if header.trim().is_empty() {
            break;
        }
    }
    if !(status.starts_with("HTTP/1.0 200 ") || status.starts_with("HTTP/1.1 200 ")) {
        let msg = serde_json::from_reader::<_, Value>(reader)
            .ok()
            .and_then(|v| v["error"].as_str().map(str::to_owned));
        return Err(msg.unwrap_or("请重启相册后台后再试".into()));
    }
    read_preview(reader, &link)
}

// A complete metadata line ends the progress stream. Everything after it
// belongs to the PNG, which can itself contain arbitrary newline bytes.
fn read_preview(mut reader: impl BufRead, link: &Mutex<Link>) -> Render {
    let error = "预览连接中断，请重试";
    let mut packet = Vec::new();
    loop {
        packet.clear();
        (&mut reader)
            .take(8192)
            .read_until(b'\n', &mut packet)
            .map_err(|_| error)?;
        if packet.last() != Some(&b'\n') {
            return Err(error.into());
        }
        let meta: Value = serde_json::from_slice(&packet).map_err(|_| error)?;
        if let Some(msg) = meta["error"].as_str() {
            return Err(msg.to_owned());
        }
        if let Some(event) = meta.get("progress") {
            let mut guard = link.lock().map_err(|_| error)?;
            if guard.closed {
                return Err("已取消".into());
            }
            guard.progress = Some((event.clone(), Instant::now()));
        } else {
            reader.read_to_end(&mut packet).map_err(|_| error)?;
            return unpack(&packet);
        }
    }
}

fn progress_text(event: &Value, age: Duration) -> (f32, String, String) {
    let stage = event["stage"].as_str().unwrap_or("");
    let device = match event["device"].as_str() {
        Some("gpu") => "独显加速",
        Some("cpu_retry") => "已切换 CPU",
        Some("cpu") => "CPU",
        _ => "基础轻锐化",
    };
    let (fraction, label) = match stage {
        "retry" => (0., "独显不可用，正在切换 CPU".into()),
        "model" => (0., format!("正在加载模型  ·  {device}")),
        "tiles" => {
            let total = n(&event["total"]).max(1);
            let done = n(&event["done"]).min(total);
            (
                0.95 * (done as f32 / total as f32),
                format!("{device}  ·  已处理 {done} / {total} 块"),
            )
        }
        "encode" => (0.95, "正在生成完整增强图".into()),
        "compare" => (0.98, "正在生成对比图".into()),
        "finish" => (0.99, "正在载入预览".into()),
        _ => (0., "正在准备图片".into()),
    };
    let eta = match event["eta"].as_f64() {
        Some(seconds) => {
            let left = (seconds - age.as_secs_f64()).ceil() as u64;
            if left <= 2 {
                "预计剩余几秒".into()
            } else if left < 60 {
                format!("预计剩余 {left} 秒")
            } else {
                format!("预计剩余 {} 分 {:02} 秒", left / 60, left % 60)
            }
        }
        None if stage == "finish" => "即将完成".into(),
        None => "正在估算剩余时间…".into(),
    };
    (fraction, label, eta)
}

fn show_progress(u: &mut Ui, job: &Pending) {
    let snapshot = job
        .link
        .lock()
        .ok()
        .and_then(|guard| guard.progress.clone());
    let (event, at) = snapshot.unwrap_or((Value::Null, job.started));
    let (fraction, label, eta) = progress_text(&event, at.elapsed());
    u.horizontal_wrapped(|u| {
        if event["stage"]=="tiles" && n(&event["total"])>0 {
            let (r,_)=u.allocate_exact_size(vec2(28.,20.),Sense::hover());
            let done=n(&event["done"]).min(n(&event["total"]));
            for i in 0..12 {
                let cell=Rect::from_min_size(r.min+vec2((i%4) as f32*7.,(i/4) as f32*7.),Vec2::splat(5.));
                let filled=(12.*done as f64/n(&event["total"]) as f64-i as f64).clamp(0.,1.) as f32;
                u.painter().rect_filled(cell,1,u.visuals().hyperlink_color.gamma_multiply(0.16+0.84*filled));
            }
        }
        u.strong(format!("{}%", (fraction * 100.).round() as u32));
        u.label(label);
        u.add_space(6.);
        u.label(eta);
    });
    u.add(
        ProgressBar::new(fraction)
            .desired_width(u.available_width())
            .desired_height(12.),
    );
    u.ctx().request_repaint_after(Duration::from_millis(150));
}

fn unpack(data: &[u8]) -> Render {
    let err = "未收到完整的对比图";
    let n = data.iter().position(|x| *x == b'\n').ok_or(err)?;
    let meta: Value = serde_json::from_slice(&data[..n]).map_err(|_| err)?;
    let mut label = match meta["method"].as_str() {
        Some("strong") => "C 细节加强".to_owned(),
        Some("balanced") => "B 自然增强".to_owned(),
        Some("archive") => "旧照保真 · 保边降噪".to_owned(),
        Some("denoise") => "旧照保真 · 本机降噪（未用模型）".to_owned(),
        Some("basic") => format!("基础轻锐化  ·  {}", st(&meta["message"])),
        _ => return Err(err.into()),
    };
    if meta["method"] != "basic" {
        label.push_str(match meta["device"].as_str() {
            Some("gpu") => "  ·  独显加速",
            Some("cpu") => "  ·  CPU",
            Some("cpu_retry") => "  ·  独显不可用，已切换 CPU",
            _ => "",
        });
    }
    let png = &data[n + 1..];
    let (w, h) =
        image::ImageReader::with_format(std::io::Cursor::new(png), image::ImageFormat::Png)
            .into_dimensions()
            .map_err(|_| err)?;
    if w < 2 || w % 2 != 0 || w > 4096 || h == 0 || h > 2048 {
        return Err(err.into());
    }
    let im = image::load_from_memory_with_format(png, image::ImageFormat::Png).map_err(|_| err)?;
    Ok((
        ColorImage::from_rgb([w as usize, h as usize], &im.into_rgb8()),
        label,
        st(&meta["ticket"]),
    ))
}

pub(super) struct Preview {
    id: String,
    version: String,
    model: bool,
    dimensions: [usize; 2],
    strong: bool,
    archive: bool,
    local: bool,
    center: [f32; 2],
    split: f32,
    pending: Option<Pending>,
    result: Option<TextureHandle>,
    note: String,
    ticket: String,
    token: String,
    confirm_remove: Option<String>,
    pub(super) command: Option<Value>,
}
impl Preview {
    pub(super) fn new(id: String, version: String, model: bool) -> Self {
        Self {
            id,
            version,
            model,
            dimensions: [0, 0],
            strong: true,
            archive: false,
            local: true,
            center: [0.5, 0.5],
            split: 0.5,
            pending: None,
            result: None,
            note: String::new(),
            ticket: String::new(),
            token: String::new(),
            confirm_remove: None,
            command: None,
        }
    }
    pub(super) fn strength(mut self,strong:bool)->Self{self.strong=strong;self}
    pub(super) fn with_dimensions(mut self, dimensions: [usize; 2]) -> Self {
        self.dimensions = dimensions;
        self
    }
    fn source_label(&self) -> Option<String> {
        let [w, h] = self.dimensions;
        let pixels = w.checked_mul(h)?;
        (pixels > 0).then(|| format!("原图 {w} × {h}  ·  {:.1} 万像素", pixels as f64 / 10_000.))
    }
    pub(super) fn matches(&self, p: &Photo) -> bool {
        self.id == p.id && self.version == p.version
    }
    fn request(&self) -> Value {
        json!({"id":self.id,"version":self.version,"strength":if self.archive{"archive"}else if self.strong{"strong"}else{"balanced"},"center":self.local.then_some(self.center)})
    }
    fn change(&self, action: &str, ticket: &str) -> Value {
        json!({"action":action, "id":self.id, "version":self.version, "ticket":ticket})
    }
    pub(super) fn committed(&mut self, ticket: &str) {
        if self.ticket == ticket {
            self.ticket.clear();
        }
    }
    fn discard(&mut self) {
        if !self.ticket.is_empty() && !self.token.is_empty() {
            let body = self.change("discard", &self.ticket);
            let token = self.token.clone();
            self.ticket.clear();
            thread::spawn(move || {
                let _ = super::io::api("scenery-change", Some(&body), &token);
            });
        }
    }
    fn reset(&mut self) {
        self.discard();
        self.pending = None;
        self.result = None;
        self.note.clear();
        self.split = 0.5;
    }
    fn begin(&mut self, c: &Context, token: &str) {
        self.reset();
        let (tx, rx) = mpsc::channel();
        let link = Arc::new(Mutex::new(Link::default()));
        self.pending = Some(Pending {
            started: Instant::now(),
            link: link.clone(),
            rx,
        });
        self.token = token.to_owned();
        let (mut body, token, ctx) = (self.request(), token.to_owned(), c.clone());
        body["progress"] = json!(true);
        if !self.local {
            body["retain"] = Value::Bool(true);
        }
        thread::spawn(move || {
            let _ = tx.send(fetch(link, body, token));
            ctx.request_repaint();
        });
    }
    fn poll(&mut self, c: &Context) {
        if let Some(job) = self.pending.as_ref() {
            let response = match job.rx.try_recv() {
                Ok(r) => r,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(_) => Err("本次预览中断".to_owned()),
            };
            self.pending = None;
            match response {
                Ok((img, text, ticket)) => {
                    self.ticket = ticket;
                    self.result = Some(c.load_texture("scenery-pair", img, TextureOptions::LINEAR));
                    self.note = text;
                }
                Err(e) => self.note = e,
            }
        }
    }
    // Keep the viewer mounted. Management never starts a preview or a model.
    pub(super) fn manage(
        &mut self, c: &Context, ticket: &str, original: &mut bool, locked: bool,
    ) -> bool {
        use crate::panels::{primary, warning_color};
        use crate::ui::{accent, muted};
        let method = if ticket.ends_with("-archive") {
            "旧照保真"
        } else if ticket.ends_with("-denoise") {
            "旧照保真 · 本机降噪"
        } else if ticket.ends_with("-strong") {
            "C 细节加强"
        } else if ticket.ends_with("-balanced") {
            "B 自然增强"
        } else {
            "基础轻锐化"
        };
        if self.confirm_remove.as_deref() != Some(ticket) {
            self.confirm_remove = None;
        }
        let confirm = self.confirm_remove.is_some();
        let style = c.style();
        let dark = style.visuals.dark_mode;
        let fill = style.visuals.window_fill.to_opaque();
        let frame = Frame::window(&style).inner_margin(22).corner_radius(23)
            .fill(fill).stroke(Stroke::new(1_f32, fill.lerp_to_gamma(style.visuals.text_color(),0.14)));
        let width = (c.screen_rect().width()-72.).clamp(204.,364.);
        let mut close = false;
        let modal = Modal::new(Id::new("saved enhancement")).frame(frame)
            .backdrop_color(Color32::from_black_alpha(if dark {126} else {94}))
            .show(c, |u| crate::frost::lined(u,22.,23,|u|{
                u.set_width(width);
                if locked {u.disable();}
                u.spacing_mut().item_spacing = vec2(10.,12.);
                u.horizontal(|u| {
                    u.spacing_mut().button_padding=vec2(4.,2.);
                    u.spacing_mut().interact_size.y=32.;
                    u.label(RichText::new(if confirm {"移除增强版？"} else {"增强管理"}).size(21.).strong());
                    u.with_layout(Layout::right_to_left(Align::Center), |u| {
                        close = u.add_sized([30.,30.],Button::new(RichText::new("×").size(21.))
                            .corner_radius(15)).on_hover_text("关闭").clicked();
                    });
                });
                let ink = if confirm {warning_color(u)} else {accent(u)};
                let line = if confirm {"只移除电脑上的增强版，原图会保留。"} else {"已保存在本机，未纳入备份"};
                Frame::new().corner_radius(14).inner_margin(14)
                    .fill(fill.lerp_to_gamma(ink,if dark {0.10} else {0.065}))
                    .show(u, |u| {
                        u.set_width(width-28.);
                        u.spacing_mut().item_spacing.y=6.;
                        u.label(RichText::new(method).color(ink).size(16.).strong());
                        if let Some(s) = self.source_label() {
                            u.label(RichText::new(s).size(14.).color(muted(u)));
                        }
                        u.label(RichText::new(line).size(14.));
                    });
                let hint = if confirm {"再次增强需要重新处理。"} else {"下次打开照片时，默认显示增强版。"};
                u.label(RichText::new(hint).size(13.).color(muted(u)));
                u.add_space(2.);
                let stacked=width<286.;
                let w=if stacked {width} else {(width-10.)/2.};
                let (mut left,mut right)=(false,false);
                let layout=if stacked {Layout::top_down(Align::Min)} else {Layout::left_to_right(Align::Center)};
                u.with_layout(layout, |u| {
                    let secondary=if confirm {RichText::new("取消")} else {RichText::new("移除增强版").color(warning_color(u))};
                    left=u.add_sized([w,40.],Button::new(secondary).corner_radius(12)).clicked();
                    let label=if confirm {"确认移除增强版"} else if *original {"查看增强版"} else {"查看原图"};
                    right=u.add_sized([w,40.],primary(u,label,confirm).corner_radius(12)).clicked();
                });
                if locked {return;}
                if left {
                    self.confirm_remove=(!confirm).then(||ticket.to_owned());
                    c.request_repaint();
                } else if right && confirm {
                    self.command=Some(self.change("remove",ticket));
                    self.confirm_remove=None;
                } else if right {
                    *original=!*original;
                    close=true;
                }
            }));
        if locked {return false;}
        if modal.should_close() {
            if confirm {self.confirm_remove=None;c.request_repaint();} else {close=true;}
        }
        close
    }

    pub(super) fn show(
        &mut self,
        c: &Context,
        images: &mut Images,
        token: &str,
        locked: bool,
    ) -> bool {
        self.poll(c);
        let mut close = c.input(|i| i.key_pressed(Key::Escape));
        CentralPanel::default().show(c, |u| {
            if locked {
                u.disable();
                close = false;
            }
            u.horizontal_wrapped(|u| {
                close |= u.button("‹ 返回照片").clicked();
                u.heading("画质增强");
                u.label("本机处理  ·  原图保留");
                if let Some(label) = self.source_label() {
                    u.label(label);
                }
            });
            u.add_space(6.);
            let busy = self.pending.is_some();
            let old = (self.local, self.strong, self.archive);
            u.horizontal_wrapped(|u| {
                u.add_enabled_ui(!busy, |u| {
                    u.selectable_value(&mut self.local, true, "局部");
                    u.selectable_value(&mut self.local, false, "整图");
                    u.add_space(6.);
                    for (label, strong) in if self.model {
                        vec![("C 细节加强", true), ("B 自然增强", false)]
                    } else { vec![("基础轻锐化", true)] } {
                        if u.selectable_label(!self.archive && self.strong == strong, label).clicked() {
                            self.archive = false;
                            self.strong = strong;
                        }
                    }
                    if u.selectable_label(self.archive, "旧照保真").on_hover_text("减轻颗粒与压缩噪声，保护轮廓，不补画五官和文字").clicked() {
                        self.archive = true;
                    }
                });
                if old != (self.local, self.strong, self.archive) {
                    self.reset();
                }
                if let Some(job) = &self.pending {
                    u.spinner();
                    let elapsed = job.started.elapsed().as_secs();
                    u.label(format!("正在处理  {}:{:02}", elapsed / 60, elapsed % 60));
                    if u.button("取消").clicked() {
                        self.reset();
                        self.note = "已取消".into();
                    }
                } else if self.result.is_some() {
                    if !self.local
                        && !self.ticket.is_empty()
                        && u.button("确认保存增强版").clicked()
                    {
                        self.command = Some(self.change("save", &self.ticket));
                    }
                    if self.local && u.button("预览整图").clicked() {
                        self.local = false;
                        self.begin(c, token);
                    }
                    if u.button(if self.local {
                        "重新选区"
                    } else {
                        "返回原图"
                    })
                    .clicked()
                    {
                        self.reset();
                    }
                } else if u.button("开始预览").clicked() {
                    self.begin(c, token);
                }
            });
            if let Some(job) = &self.pending {
                show_progress(u, job);
            } else if self.result.is_some() {
                if !self.local {
                    u.label(
                        "保存完整 2 倍 PNG 到电脑，默认显示增强版 · 暂不备份。预览保留 30 分钟。",
                    );
                }
                u.label(format!(
                    "拖动分界线比较    左侧 普通放大    右侧 {}",
                    self.note
                ));
            } else if !self.note.is_empty() {
                u.label(&self.note);
            } else {
                u.label(if self.local {
                    "点选照片中的位置，预览附近 160 × 160 像素。"
                } else {
                    "整图按 2 倍保存，预览最长边 2048 像素。大图可能需要几分钟，可随时取消。"
                });
            }
            u.add_space(6.);
            let (area, _) = u.allocate_exact_size(u.available_size(), Sense::hover());
            let painter = u.painter_at(area);
            painter.rect_filled(area, 6, Color32::from_gray(24));
            let fit = |size: Vec2| {
                Rect::from_center_size(area.center(), size * (area.size() / size).min_elem())
            };
            if let Some(tex) = &self.result {
                let r = fit(tex.size_vec2() * vec2(0.5, 1.));
                let response = u
                    .interact(r, Id::new("scenery-wipe"), Sense::click_and_drag())
                    .on_hover_cursor(CursorIcon::ResizeHorizontal);
                if let Some(p) = response.interact_pointer_pos() {
                    self.split = ((p.x - r.left()) / r.width()).clamp(0., 1.);
                }
                let x = r.left() + r.width() * self.split;
                for (lo, hi, offset) in [(r.left(), x, 0.), (x, r.right(), 0.5)] {
                    let clip = Rect::from_min_max(pos2(lo, r.top()), pos2(hi, r.bottom()));
                    painter.with_clip_rect(clip).image(
                        tex.id(),
                        r,
                        Rect::from_min_max(pos2(offset, 0.), pos2(offset + 0.5, 1.)),
                        Color32::WHITE,
                    );
                }
                painter.vline(x, r.y_range(), Stroke::new(2.0_f32, Color32::WHITE));
                let at=pos2(x,r.center().y);
                let radius=motion::value(c,Id::new("wipe-handle"),if response.dragged(){20.}else if response.hovered(){18.}else{14.},0.19);
                for (left,label) in [(true,"原图"),(false,"增强版")]{
                    if (if left{x-r.left()}else{r.right()-x})>94. && r.height()>76. {
                        let center=if left {r.left_top()+vec2(48.,23.)}else{r.right_top()+vec2(-48.,23.)};
                        painter.rect_filled(Rect::from_center_size(center,vec2(72.,28.)),14,Color32::from_black_alpha(145));
                        painter.text(center,Align2::CENTER_CENTER,label,FontId::proportional(14.),Color32::WHITE);
                    }
                }
                // Re-sample only narrow strips inside the handle, using the two halves of the same texture.
                for row in -10..10 {
                    let dy=row as f32*radius/10.;
                    let half=(radius*radius-dy*dy).max(0.).sqrt();
                    for (dir,off) in [(-1_f32,0.),(1.,0.5)]{
                        let piece=Rect::from_two_pos(at+vec2(0.,dy),at+vec2(dir*half,dy+radius/10.)).intersect(r);
                        if piece.is_positive(){
                            let sample=|p:Pos2|pos2(off+(self.split+(p.x-x)*0.7/r.width())*0.5,0.5+(p.y-at.y)*0.7/r.height());
                            painter.image(tex.id(),piece,Rect::from_min_max(sample(piece.min),sample(piece.max)),Color32::WHITE);
                        }
                    }
                }
                painter.circle(at,radius,u.visuals().window_fill.gamma_multiply(0.58),Stroke::new(1.5_f32,Color32::WHITE));
                for dir in [-1_f32,1.] {
                        let pt=at+vec2(8.*dir,0.);
                        painter.add(Shape::line(vec![pt+vec2(-4.*dir,-4.),pt,pt+vec2(-4.*dir,4.)],Stroke::new(1.7_f32,u.visuals().text_color())));
                    }
            } else {
                if let Some((tex, size)) = images.enhancement_source(&self.id) {
                    let r = fit(size);
                    painter.image(
                        tex,
                        r,
                        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                        Color32::WHITE,
                    );
                    if !self.local && !images.masked(&self.id) && area.width()>260. && area.height()>180. {
                        if let Some(job)=self.pending.as_ref(){
                            let progress=job.link.lock().ok().and_then(|state|state.progress.clone());
                            if let Some((event,_))=progress.filter(|(e,_)|e["stage"]=="tiles"&&n(&e["total"])>0){
                                let value=n(&event["done"]) as f32/n(&event["total"]) as f32;
                                let k=motion::value(c,Id::new(("render tiles",&self.id)),value,0.18)*16.;
                                // Shade the source in place. This grid only reports processing progress.
                                let rect=r;
                                let size=rect.size();
                                for j in 0..16 {
                                    let cell=Rect::from_min_size(rect.min+size*vec2((j%4) as f32,(j/4) as f32)/4.,size/4.);
                                    let shade=(1.+j as f32-k).clamp(0.,1.);
                                    painter.rect_filled(cell,0,Color32::from_rgba_unmultiplied(9,18,25,(shade*98.) as u8));
                                    if shade>0. {painter.rect_stroke(cell,0,Stroke::new(1_f32,Color32::from_white_alpha((shade*38.) as u8)),StrokeKind::Inside);}
                                    if j==k.floor() as usize {
                                        painter.rect_stroke(cell,2,Stroke::new(3_f32,Color32::from_black_alpha(65)),StrokeKind::Inside);
                                        painter.rect_stroke(cell,2,Stroke::new(2_f32,u.visuals().hyperlink_color.lerp_to_gamma(Color32::WHITE,0.55)),StrokeKind::Inside);
                                    }
                                }
                            }
                        }
                    }
                    if self.local {
                        if !busy {
                            let response = u
                                .interact(r, Id::new("scenery-point"), Sense::click_and_drag())
                                .on_hover_cursor(CursorIcon::Crosshair);
                            if let Some(p) = response.interact_pointer_pos() {
                                let pos = (r.clamp(p) - r.min) / r.size();
                                self.center = [pos.x, pos.y];
                            }
                        }
                        let at = r.min + r.size() * vec2(self.center[0], self.center[1]);
                        for (w, col) in [(4., Color32::BLACK), (2.0_f32, Color32::WHITE)] {
                            painter.circle_stroke(at, 12., Stroke::new(w, col));
                        }
                    }
                } else if images.failed(&images.full) {
                    let retry = Rect::from_center_size(area.center(), vec2(220., 36.));
                    if u.put(retry, Button::new("高清原图加载失败，点击重试"))
                        .clicked()
                    {
                        images.retry();
                        c.request_repaint();
                    }
                } else {
                    painter.text(
                        area.center(),
                        Align2::CENTER_CENTER,
                        "正在加载高清原图…",
                        FontId::proportional(16.),
                        Color32::WHITE,
                    );
                }
            }
        });
        close
    }
}

impl Drop for Preview {
    fn drop(&mut self) {
        self.discard();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn progress_and_cancel_fit_a_small_window() {
        for dark in [false, true] {
            let ctx = Context::default();
            ctx.set_visuals(if dark {
                Visuals::dark()
            } else {
                Visuals::light()
            });
            ctx.set_pixels_per_point(1.25);
            let mut p =
                Preview::new("test".into(), "rev".into(), true).with_dimensions([4624, 3468]);
            p.local = false;
            let (_tx, rx) = mpsc::channel();
            let link = Arc::new(Mutex::new(Link {
                progress: Some((
                    json!({"stage":"tiles","device":"gpu","done":168,"total":336,"eta":78}),
                    Instant::now(),
                )),
                ..Default::default()
            }));
            p.pending = Some(Pending {
                started: Instant::now(),
                link: link.clone(),
                rx,
            });
            let mut images = Images::new(ctx.clone());
            let rect = Rect::from_min_size(Pos2::ZERO, vec2(720., 480.) / 1.25);
            let mut draw = |events| {
                ctx.run(
                    RawInput {
                        screen_rect: Some(rect),
                        events,
                        ..Default::default()
                    },
                    |c| {
                        p.show(c, &mut images, "", false);
                    },
                )
            };
            draw(vec![]);
            let out = draw(vec![]);
            let locate = |word: &str| {
                out.shapes
                    .iter()
                    .find_map(|s| {
                        if let epaint::Shape::Text(t) = &s.shape {
                            if t.galley.text().contains(word) {
                                let label = Rect::from_min_size(t.pos, t.galley.size());
                                assert!(rect.contains_rect(label), "{word} at {label:?}");
                                return Some(label.center());
                            }
                        }
                        None
                    })
                    .unwrap_or_else(|| panic!("missing {word}"))
            };
            locate("168 / 336");
            locate("预计剩余");
            locate("48%");
            let pos = locate("取消");
            draw(vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                draw(vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }]);
            }
            assert!(p.pending.is_none() && link.lock().unwrap().closed);
        }
    }
    #[test]
    fn progress_uses_live_tiles_and_resets_on_fallback() {
        let current = json!({"stage":"tiles","device":"gpu","done":50,"total":100,"eta":69});
        let (p, label, eta) = progress_text(&current, Duration::from_secs(4));
        assert_eq!(p, 0.475);
        assert!(label.contains("50 / 100") && label.contains("独显"));
        assert_eq!(eta, "预计剩余 1 分 05 秒");
        let reset = progress_text(&json!({"stage":"retry"}), Duration::ZERO);
        assert!(reset.0 == 0. && reset.1.contains("CPU") && reset.2.contains("估算"));
        for stage in ["encode", "compare", "finish"] {
            let (fraction, _, _) = progress_text(&json!({"stage":stage}), Duration::ZERO);
            assert!(fraction >= 0.95 && fraction < 1.);
        }
    }
    #[test]
    fn reads_fragmented_progress_then_binary_preview_or_error() {
        let link = Mutex::new(Link::default());
        let start = b"{\"progress\":{\"stage\":\"tiles\",\"done\":4,\"total\":8}}\n";
        let mut packet = start.to_vec();
        packet.extend_from_slice(b"{\"method\":\"strong\",\"ticket\":\"ok\"}\n");
        let mut out = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(60, 20)
            .write_to(&mut out, image::ImageFormat::Png)
            .unwrap();
        packet.extend(out.into_inner());
        let (img, _, ticket) =
            read_preview(BufReader::with_capacity(3, &packet[..]), &link).unwrap();
        assert_eq!(img.size, [60, 20]);
        assert_eq!(ticket, "ok");
        assert_eq!(link.lock().unwrap().progress.as_ref().unwrap().0["done"], 4);
        let mut failed = start.to_vec();
        failed.extend_from_slice(b"{\"error\":\"too large\"}\n");
        assert_eq!(read_preview(&failed[..], &link).err().unwrap(), "too large");
        assert!(read_preview(&start[..], &link).is_err());
        link.lock().unwrap().closed = true;
        assert_eq!(read_preview(&packet[..], &link).err().unwrap(), "已取消");
    }
    #[test]
    fn reports_source_dimensions_without_rounding_to_whole_megapixels() {
        let p = Preview::new("id".into(), "rev".into(), true);
        assert_eq!(p.source_label(), None);
        let p = p.with_dimensions([4624, 3468]);
        assert_eq!(
            p.source_label().unwrap(),
            "原图 4624 × 3468  ·  1603.6 万像素"
        );
        assert_eq!(
            p.with_dimensions([1080, 2412]).source_label().unwrap(),
            "原图 1080 × 2412  ·  260.5 万像素"
        );
    }
    #[test]
    fn starts_idle_with_local_c_and_switches_to_full_b() {
        let mut p = Preview::new("id".into(), "rev".into(), true);
        assert!(p.pending.is_none() && p.result.is_none());
        assert_eq!(
            p.request(),
            json!({"id":"id","version":"rev","strength":"strong","center":[0.5,0.5]})
        );
        p.local = false;
        p.strong = false;
        assert_eq!(p.request()["strength"], "balanced");
        assert_eq!(p.request()["center"], Value::Null);
    }
    #[test]
    fn wipe_drag_and_escape_without_network() {
        for (width, height) in [(900., 600.), (1280., 800.)] {
            for scale in [1.0, 1.25] {
                for dark in [false, true] {
                    let ctx = Context::default();
                    ctx.set_visuals(if dark {
                        Visuals::dark()
                    } else {
                        Visuals::light()
                    });
                    ctx.set_pixels_per_point(scale);
                    let mut images = Images::new(ctx.clone());
                    let mut p = Preview::new("test".into(), "rev".into(), dark);
                    let mut packet = b"{\"method\":\"basic\",\"message\":\"no model\"}\n".to_vec();
                    let mut bytes = std::io::Cursor::new(Vec::new());
                    image::RgbImage::new(128, 64)
                        .write_to(&mut bytes, image::ImageFormat::Png)
                        .unwrap();
                    packet.extend(bytes.into_inner());
                    let (image, label, _) = unpack(&packet).unwrap();
                    assert!(label.contains("基础"));
                    p.result = Some(ctx.load_texture("test", image, TextureOptions::LINEAR));
                    p.note = label;
                    let size = vec2(width, height) / scale;
                    let mut close = false;
                    let pos = pos2(size.x * 0.58, size.y * 0.6);
                    for events in [
                        vec![],
                        vec![Event::PointerMoved(pos)],
                        vec![Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed: true,
                            modifiers: Modifiers::NONE,
                        }],
                        vec![Event::PointerMoved(pos + vec2(38., 0.))],
                        vec![Event::Key {
                            key: Key::Escape,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers: Modifiers::NONE,
                        }],
                    ] {
                        let raw = RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                            events,
                            ..Default::default()
                        };
                        let _ = ctx.run(raw, |c| close = p.show(c, &mut images, "", false));
                    }
                    assert!(
                        p.split > 0.60 && p.pending.is_none() && close,
                        "split {}, close {}",
                        p.split,
                        close
                    );
                    p.reset();
                    assert!(p.result.is_none() && p.note.is_empty());
                }
            }
        }
    }
    #[test]
    fn saved_modal_switches_without_reprocessing_and_binds_removal_to_one_version() {
        for (width,height) in [(320.,440.),(720.,480.),(1366.,768.)] {
            let ctx=Context::default();
            let mut p=Preview::new("photo".into(),"v1".into(),true).with_dimensions([1080,800]);
            let mut original=false;
            let viewport=Rect::from_min_size(Pos2::ZERO,vec2(width,height));
            let mut draw=|p:&mut Preview,original:&mut bool,ticket:&str,events:Vec<Event>,locked:bool| {
                let mut close=false;
                let out=ctx.run(RawInput{screen_rect:Some(viewport),events,..Default::default()},|c|{
                    close=p.manage(c,ticket,original,locked);
                });
                (close,out)
            };
            let pos=|out:FullOutput,label:&str|{
                out.shapes.iter().find_map(|piece|{
                    if let epaint::Shape::Text(t)=&piece.shape {
                        if t.galley.text()==label {
                            let r=Rect::from_min_size(t.pos,t.galley.size());
                            assert!(viewport.contains_rect(r),"{label} {r:?}");
                            return Some(r.center());
                        }
                    }
                    None
                }).expect("visible action")
            };
            let click=|at:Pos2|vec![Event::PointerMoved(at),
                Event::PointerButton{pos:at,pressed:true,button:PointerButton::Primary,modifiers:Modifiers::NONE},
                Event::PointerButton{pos:at,pressed:false,button:PointerButton::Primary,modifiers:Modifiers::NONE}];
            let first="one-strong";
            for _ in 0..3 {draw(&mut p,&mut original,first,vec![],false);}
            let view=pos(draw(&mut p,&mut original,first,vec![],false).1,"查看原图");
            assert!(draw(&mut p,&mut original,first,click(view),false).0);
            assert!(original && p.pending.is_none() && p.command.is_none());
            let remove=pos(draw(&mut p,&mut original,first,vec![],false).1,"移除增强版");
            assert!(!draw(&mut p,&mut original,first,click(remove),false).0);
            assert_eq!(p.confirm_remove.as_deref(),Some(first));
            let confirm=pos(draw(&mut p,&mut original,first,vec![],false).1,"确认移除增强版");
            draw(&mut p,&mut original,first,click(confirm),true);
            assert!(p.command.is_none());
            draw(&mut p,&mut original,"two-balanced",vec![],false);
            assert!(p.confirm_remove.is_none() && p.command.is_none());
        }
    }
    #[test]
    fn save_and_removal_need_deliberate_clicks() {
        for (width, height) in [(720., 480.), (1280., 800.)] {
            let ctx = Context::default();
            let mut images = Images::new(ctx.clone());
            images.versions.insert("photo".into(), "v1".into());
            let mut p = Preview::new("photo".into(), "v1".into(), false);
            p.result = Some(ctx.load_texture(
                "preview",
                ColorImage::new([640, 320], Color32::BLUE),
                TextureOptions::LINEAR,
            ));
            let draw = |p: &mut Preview, images: &mut Images, events: Vec<Event>| {
                let input = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, height))),
                    events,
                    ..Default::default()
                };
                ctx.run(input, |c| {
                    if let Some(ticket)=images.enhanced.get("photo") {
                        p.manage(c,ticket,&mut false,false);
                    } else {
                        p.show(c, images, "", false);
                    }
                })
            };
            let button = |out: FullOutput, label: &str| {
                out.shapes.iter().find_map(|piece| {
                    if let epaint::Shape::Text(text) = &piece.shape {
                        if text.galley.text() == label {
                            return Some(text.pos + text.galley.size() * 0.5);
                        }
                    }
                    None
                })
            };
            let click = |p: &mut Preview, images: &mut Images, label: &str| {
                let pos = button(draw(p, images, vec![]), label).expect("visible button");
                assert!(pos.x > 0. && pos.x < width && pos.y > 0. && pos.y < height);
                for pressed in [true, false] {
                    draw(
                        p,
                        images,
                        vec![
                            Event::PointerMoved(pos),
                            Event::PointerButton {
                                pos,
                                button: PointerButton::Primary,
                                pressed,
                                modifiers: Modifiers::NONE,
                            },
                        ],
                    );
                }
            };
            assert!(button(draw(&mut p, &mut images, vec![]), "确认保存增强版").is_none());
            p.local = false;
            p.ticket = "test-basic".into();
            click(&mut p, &mut images, "确认保存增强版");
            assert_eq!(
                p.command.take().unwrap(),
                json!({"action":"save","id":"photo","version":"v1","ticket":"test-basic"})
            );
            p.committed("test-basic");
            images.enhanced.insert("photo".into(), "test-basic".into());
            assert_eq!(images.versioned("photo"), "photo?v=v1&enhanced=test-basic");
            assert_eq!(images.original("", "photo"), "photo?v=v1");
            assert_eq!(
                images.resource("/thumb/", "photo"),
                "/thumb/photo?v=v1&enhanced=test-basic"
            );
            for _ in 0..3 { draw(&mut p,&mut images,vec![]); }
            click(&mut p, &mut images, "移除增强版");
            assert!(p.command.is_none());
            click(&mut p, &mut images, "取消");
            assert!(p.command.is_none());
            click(&mut p, &mut images, "移除增强版");
            click(&mut p, &mut images, "确认移除增强版");
            assert_eq!(p.command.take().unwrap()["action"], "remove");
        }
    }
    #[test]
    fn reports_only_the_device_that_completed_processing() {
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(32, 16)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        for (device, suffix) in [
            ("gpu", "独显加速"),
            ("cpu", "CPU"),
            ("cpu_retry", "已切换 CPU"),
            ("", "细节加强"),
        ] {
            let mut packet = json!({"method":"strong","device":device})
                .to_string()
                .into_bytes();
            packet.push(b'\n');
            packet.extend(png.get_ref());
            let (_, label, _) = unpack(&packet).unwrap();
            assert!(label.starts_with("C 细节加强") && label.ends_with(suffix));
        }
    }
    #[test]
    fn rejects_truncated_or_unidentified_result() {
        assert!(unpack(b"{}\n").is_err());
        assert!(unpack(b"{\"method\":\"strong\"}\ninvalid").is_err());
    }
}
