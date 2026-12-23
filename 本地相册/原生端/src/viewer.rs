use super::*;
use crate::ui::{accent, muted};
use crate::video_host::VideoHost;
use std::{
    io::Write,
    os::windows::process::CommandExt,
    process::{Command, Stdio},
};
/// Preview coordinates only. Never change the bytes or the face box coordinate system.
#[derive(Default, Clone, Copy)]
pub struct Orientation { turns: usize, mirrored: bool }
impl Orientation {
    fn clockwise(&mut self) {
        self.turns=(self.turns+if self.mirrored {3}else{1})%4;
    }
    fn size(self, size: Vec2) -> Vec2 {
        if self.turns%2==1 {vec2(size.y,size.x)} else {size}
    }
    fn uv(self, corner: usize) -> Pos2 {
        let index=if self.mirrored {corner^1}else{corner};
        [pos2(0.,0.),pos2(1.,0.),pos2(1.,1.),pos2(0.,1.)][(index+4-self.turns)%4]
    }
    fn draw(self, painter:&Painter, texture:TextureId, r:Rect) {
        let mut mesh=Mesh::with_texture(texture);
        for (i,pos) in [r.left_top(),r.right_top(),r.right_bottom(),r.left_bottom()].into_iter().enumerate(){
            mesh.vertices.push(egui::epaint::Vertex {pos,uv:self.uv(i),color:Color32::WHITE});
        }
        mesh.add_triangle(0,1,2);mesh.add_triangle(0,2,3);
        painter.add(mesh);
    }
}

fn video_bounds(area: Rect, pixels: f32) -> [i32; 4] {
    let inset = if area.width() < 680. { 48. } else { 68. };
    let r = area.shrink2(vec2(inset, 0.)) * pixels;
    let x = r.left().ceil() as i32;
    let y = r.top().ceil() as i32;
    [
        x,
        y,
        (r.right().floor() as i32 - x).max(1),
        (r.bottom().floor() as i32 - y).max(1),
    ]
}

impl App {
    pub fn stop_player(&mut self) {
        self.movie = None;
        let host = self.video_host.take();
        if let Some(slot) = &host {
            slot.hide();
        }
        if let Some(mut proc) = self.player.take() {
            let id = proc.id();
            let cleanup = move || {
                // EOF is the same shutdown request as quit, even if the pipe is full.
                drop(proc.stdin.take());
                for _ in 0..40 {
                    if proc.try_wait().ok().flatten().is_some() {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(50))
                }
                if proc.try_wait().ok().flatten().is_none() {
                    let _ = proc.kill();
                }
                let _ = proc.wait();
                drop(host);
                let temp = std::env::temp_dir().join(format!("shiguang-clip-{id}.mp4"));
                if temp.is_file() {
                    let _ = fs::remove_file(temp);
                }
            };
            std::thread::spawn(cleanup);
        }
        self.clip = None;
    }
    // Only a real exit should reposition the underlying grid. open() also
    // calls close_view() when replacing the previous image.
    pub(super) fn leave_viewer(&mut self) {
        let id = self.view.and_then(|j| self.filtered.get(j))
            .map(|&i| self.photos[i].id.clone());
        self.close_view();
        let want_favorite = !self.search.split_whitespace().any(|s| s == "未收藏");
        if self.favorite_filter() && self.filtered.iter().any(|i| self.favorites.contains(&self.photos[*i].id) != want_favorite) {
            self.rebuild();
        }
        self.return_id = id;
    }
    pub fn close_view(&mut self) {
        self.stop_player();
        self.images.clear_large();
        self.view = None;
        self.details = false;
        self.sample = false;
        self.face = None;
        self.start = None
    }
    pub fn open(&mut self, j: usize, force: bool) {
        if j >= self.filtered.len() {
            return;
        }
        self.close_view();
        let p = &self.photos[self.filtered[j]];
        if p.video && !self.inside && !force {
            self.post("native", json!({"id":p.id}));
            return;
        }
        self.view = Some(j);
        self.orientation=Default::default();
        self.zoom = 1.;
        self.pan = Vec2::ZERO;
        if p.video {
            self.play(false)
        }
    }
    pub fn play(&mut self, compatible: bool) {
        self.stop_player();
        if !compatible {
            let item = &self.photos[self.filtered[self.view.unwrap()]];
            self.movie =
                native_video::Session::start(self.hwnd, self.root.clone(), item, self.movie_volume);
            if self.movie.is_some() {
                return;
            }
        }
        self.play_qt(compatible);
    }
    fn play_qt(&mut self, compatible: bool) {
        self.stop_player();
        let host = match VideoHost::new(self.hwnd) {
            Ok(h) => h,
            Err(e) => {
                self.say(format!("无法打开播放窗口（{e}）"));
                return;
            }
        };
        let id = &self.photos[self.filtered[self.view.unwrap()]].id;
        let mut cmd =
            Command::new(std::env::var_os("ALBUM_PYTHON").unwrap_or_else(|| "pythonw.exe".into()));
        cmd.arg(base().join("原生端/play.py"))
            .arg(id)
            .arg(host.handle().to_string())
            .arg(if compatible { "1" } else { "0" })
            .arg("--hosted")
            .stdin(Stdio::piped())
            .creation_flags(0x08000000);
        if std::env::args().any(|s| s == "--mute") {
            cmd.args(["--mute", "--test"]);
        }
        match cmd.spawn() {
            Ok(child) => {
                self.player = Some(child);
                self.video_host = Some(host);
            }
            Err(e) => self.say(e.to_string()),
        }
    }
    fn command(&mut self, s: &str) {
        if let Some(stdin) = self.player.as_mut().and_then(|p| p.stdin.as_mut()) {
            let _ = writeln!(stdin, "{}", s);
        }
    }
    pub fn viewer(&mut self, c: &Context) {
        let j = self.view.unwrap();
        let idx = self.filtered[j];
        let p = &self.photos[idx];
        let id = p.id.clone();
        let video = p.video;
        let name = p.name.clone();
        let date = format!("{}   ·   {}",p.date,p.source);
        let photo_id=p.id.clone();
        let rating=if n(&p.notes["rating"])>0{format!("{} 星",n(&p.notes["rating"]))}else{String::new()};
        let album_names=arr(&p.notes["albums"]).iter().map(st).collect::<Vec<_>>().join(" · ");
        let tags=arr(&p.notes["tags"]).iter().map(st).collect::<Vec<_>>().join(" · ");
        let note=st(&p.notes["note"]);
        let place = p.place.clone();
        let size = fmt_size(p.size);
        let path = PathBuf::from(&self.root)
            .join(p.path.replace('/', r"\"))
            .display()
            .to_string();
        if let Some(session) = self.movie.as_mut() {
            if let Err(error) = session.update() {
                match error {
                    native_video::Failure::Source => {
                        self.stop_player();
                        self.say("视频版本或路径无法确认，请重新扫描后再打开");
                    }
                    native_video::Failure::Decoder => self.play_qt(false),
                }
                c.request_repaint();
            }
        }
        let mut next = None;
        let mut quit = false;
        let mut scale = 1.;
        if self.tour == 0
            && self.dialog.kind.is_empty()
            && !c.memory(|m| m.any_popup_open())
            && !c.wants_keyboard_input()
        {
            if c.input(|i| i.key_pressed(Key::Escape)) {
                if self.movie_full {
                    self.toggle_movie_fullscreen(c);
                } else if self.details {
                    self.details = false;
                } else if self.sample {
                    self.sample = false;
                    self.face = None
                } else {
                    quit = true
                }
            }
            if !self.sample {
                if !video && c.input(|i| i.key_pressed(Key::F) && i.modifiers.is_none()) {
                    self.toggle_favorites(vec![id.clone()]);
                }
                if !video && c.input(|i| i.modifiers.is_none()) {
                    if c.input(|i| i.key_pressed(Key::ArrowUp)) { scale = 1.2; }
                    if c.input(|i| i.key_pressed(Key::ArrowDown)) { scale = 1. / 1.2; }
                }
                if c.input(|i| i.key_pressed(Key::ArrowLeft)) {
                    next = j.checked_sub(1)
                }
                if c.input(|i| i.key_pressed(Key::ArrowRight)) {
                    next = Some(j + 1)
                }
                if c.input(|i| i.key_pressed(Key::Space)) && video {
                    if let Some(movie) = &self.movie {
                        movie.send(native_video::Command::Toggle);
                    } else {
                        self.command("toggle");
                    }
                }
                if self.movie.is_some() && c.input(|i| i.key_pressed(Key::F)) {
                    self.toggle_movie_fullscreen(c);
                }
            }
        }

        let visuals = &c.style().visuals;
        let dark = visuals.dark_mode;
        let canvas = if dark {
            Color32::from_rgb(16, 20, 23)
        } else {
            visuals.extreme_bg_color
        };
        let bar = if dark && !self.aurora {
            Color32::from_rgb(27, 34, 39)
        } else {
            visuals.window_fill
        };
        let ink = visuals.text_color();
        let style = |u: &mut Ui| {
            u.spacing_mut().button_padding = vec2(14., 10.);
            u.spacing_mut().item_spacing = vec2(10., 0.);
            u.style_mut().override_font_id = Some(FontId::proportional(15.));
        };
        if !self.movie_full {
            let alpha=motion::enter(c,Id::new("viewer toolbar"));
            TopBottomPanel::top("preview_head")
                .show_separator_line(false)
                .exact_height(68.)
                .frame(
                    Frame::new()
                        .fill(canvas)
                        .inner_margin(Margin::symmetric(22, 14)),
                )
                .show(c, |u| {
                    u.multiply_opacity(alpha);
                    motion::gradient(u.painter(),u.max_rect().expand2(vec2(22.,14.)),bar,bar.gamma_multiply(0.88));
                    style(u);
                    // Keep the larger heart glyph within the same 40-point box as its neighbours.
                    u.spacing_mut().button_padding = vec2(9., 7.);
                    u.horizontal_centered(|u| {
                        let mut actions = vec![];
                        if !self.sample {
                            actions.push(("打开并选中文件", 133.));
                            if video {
                                actions.extend([("本机播放", 88.), ("兼容播放", 88.)]);
                            } else {
                                actions.push(("框选人脸", 88.));
                                if self.person.is_empty() {
                                    actions.push(("添加到人物", 103.));
                                }
                            }
                            if !self.person.is_empty() {
                                actions.extend([("归到其他人物", 118.), ("移出此人物", 103.)]);
                            }
                        }
                        let position = format!("{} / {}", j + 1, self.filtered.len());
                        let pw = u
                            .painter()
                            .layout_no_wrap(position.clone(), FontId::proportional(16.), ink)
                            .size()
                            .x;
                        let reserve = actions.iter().map(|(_, w)| w + 10.).sum::<f32>()
                            + pw
                            + if self.sample { 80. } else { 195. };
                        let (label, response) = u.allocate_exact_size(
                            vec2((u.available_width() - reserve).max(36.), 40.),
                            Sense::hover(),
                        );
                        response.on_hover_text(&name);
                        let mut job = egui::text::LayoutJob::simple_singleline(
                            name.clone(),
                            FontId::proportional(17.),
                            ink,
                        );
                        job.wrap.max_width = label.width();
                        job.wrap.max_rows = 1;
                        job.wrap.break_anywhere = true;
                        let galley = u.painter().layout_job(job);
                        u.painter_at(label).galley(
                            pos2(label.left(), label.center().y - galley.size().y / 2.),
                            galley,
                            ink,
                        );
                        u.label(RichText::new(position).size(16.).color(muted(u)));
                        u.add_space(10.);
                        for (action, w) in actions {
                            let btn = u.add_sized([w, 40.], Button::new(action));
                            self.mark(action, btn.rect);
                            if btn.clicked() {
                                self.details = false;
                                match action {
                                    "打开并选中文件" => {
                                        self.post("reveal", json!({"id":id}))
                                    }
                                    "本机播放" => {
                                        self.stop_player();
                                        self.post("native", json!({"id":id}))
                                    }
                                    "兼容播放" => self.play(true),
                                    "框选人脸" => {
                                        self.orientation=Default::default();
                                        self.sample = true;
                                        self.face = None;
                                        self.zoom = 1.;
                                        self.pan = Vec2::ZERO
                                    }
                                    "移出此人物" => self.dialog("移出人物"),
                                    x => self.dialog(x),
                                }
                            }
                        }
                        if !self.sample {
                            let saved = self.favorites.contains(&id);
                            let heart = if saved { RichText::new("\u{eb52}").color(Color32::from_rgb(224, 82, 102)) }
                                        else { RichText::new("\u{eb51}") };
                            let label = if saved { "取消收藏" } else { "加入个人收藏" };
                            if u.add_sized([40., 40.], Button::new(heart.size(20.)))
                                .on_hover_text(if video {label.to_owned()} else {format!("{label}  F")}).clicked() {
                                self.toggle_favorites(vec![id.clone()]);
                            }
                            let mut toggle = Button::new("详情");
                            if self.details {
                                toggle = toggle
                                    .fill(u.visuals().widgets.hovered.weak_bg_fill)
                                    .stroke(Stroke::new(1_f32, accent(u)))
                                    .corner_radius(10);
                            }
                            if u.add_sized([58., 40.], toggle).clicked() {
                                self.details = !self.details;
                            }
                        }
                        if u.add_sized([40., 40.], Button::new("\u{e8bb}"))
                            .on_hover_text("关闭预览")
                            .clicked()
                        {
                            quit = true;
                        }
                    });
                });
        }
        if quit {
            self.leave_viewer();
            c.request_repaint();
            return;
        }
        if self.details {
            // Reserve space in the layout before placing the native video window.
            SidePanel::right("viewer_details")
                .resizable(false)
                .exact_width((c.screen_rect().width() * 0.27).clamp(260., 346.))
                .frame(Frame::new().fill(bar).inner_margin(18))
                .show(c, |u| {
                    crate::ui::toolbar(u, |u| {
                        crate::ui::title(u, "文件详情");
                        u.with_layout(Layout::right_to_left(Align::Center), |u| {
                            if u.button("收起").clicked() {
                                self.details = false;
                                c.request_repaint();
                            }
                        });
                    });
                    u.separator();
                    let reserved = 102.;
                    ScrollArea::vertical()
                        .id_salt(&id)
                        .max_height((u.available_height() - reserved).max(40.))
                        .auto_shrink([false, true])
                        .show(u, |u| {
                            u.horizontal_wrapped(|u|{
                                for label in ["加入相册","标签与备注","改日期","导出"] {
                                    if u.button(label).clicked(){self.work_open(label);}
                                }
                                if u.button("校验信息").clicked(){self.dialog("校验信息");self.work_call(json!({"action":"fileInfo","ids":[photo_id]}));}
                            });
                            u.add_space(6.);
                            for (label, value) in [
                                ("日期", &date),
                                ("地点", &place),
                                ("所在相册",&album_names),
                                ("标签",&tags),
                                ("评分",&rating),
                                ("备注",&note),
                                ("大小", &size),
                                ("永久 ID",&photo_id),
                                ("路径", &path),
                            ] {
                                if value.trim().is_empty() {
                                    continue;
                                }
                                u.label(RichText::new(label).size(13.).color(muted(u)));
                                let mut text = egui::text::LayoutJob::simple(
                                    value.clone(),
                                    FontId::proportional(15.),
                                    ink,
                                    u.available_width(),
                                );
                                text.wrap.break_anywhere = true;
                                u.label(text);
                                u.add_space(6.);
                            }
                        });
                    u.separator();
                    if !video && !self.sample {
                        let similar = u.add_enabled(self.busy.is_empty(), Button::new("查找相似照片"));
                        self.mark("查找相似照片", similar.rect);
                        if similar.clicked() && self.tour == 0 {
                            self.post("similar", json!({"id":id,"version":self.photos[idx].version}));
                        }
                    }
                    if video
                        && u.button(if self.movie.is_some() {
                            "备用播放"
                        } else {
                            "原始播放"
                        })
                        .clicked()
                    {
                        self.details = false;
                        if self.movie.is_some() {
                            self.play_qt(false);
                        } else {
                            self.play(false);
                        }
                    }
                    u.spacing_mut().button_padding.x = 10.;
                    u.horizontal_wrapped(|u| {
                        if u.button("复制路径").clicked() {
                            c.copy_text(path);
                            self.say("已复制路径");
                        }
                        if u.button("移动").clicked() {
                            self.details = false;
                            self.dialog("移动到文件夹");
                        }
                        let danger = if dark {
                            Color32::from_rgb(255, 180, 168)
                        } else {
                            Color32::from_rgb(160, 49, 42)
                        };
                        if u.button(RichText::new("删除").color(danger)).clicked() {
                            self.details = false;
                            self.dialog("移入回收站");
                        }
                    });
                });
        }
        if self.sample {
            TopBottomPanel::bottom("sample_controls")
                .show_separator_line(false)
                .exact_height(66.)
                .frame(Frame::new().fill(bar).inner_margin(12))
                .show(c, |u| {
                    style(u);
                    u.horizontal_centered(|u| {
                        u.label("拖动框住整张脸");
                        if u.add_enabled(self.face.is_some(), Button::new("创建人物"))
                            .clicked()
                        {
                            self.dialog("新建人物")
                        }
                        if u.button("取消").clicked() {
                            self.sample = false;
                            self.face = None
                        }
                    });
                });
        }
        self.movie_controls(c, bar);
        CentralPanel::default()
            .frame(Frame::new().fill(canvas))
            .show(c, |u| {
                style(u);
                let (r, res) = u.allocate_exact_size(u.available_size(), Sense::click_and_drag());
                let total = self.filtered.len();
                let controls = |u: &mut Ui, next: &mut Option<usize>| {
                    let edge = if video && r.width() < 680. { 24. } else { 41. };
                    for (x, label, target) in [
                        (r.left() + edge, "‹", j.checked_sub(1)),
                        (r.right() - edge, "›", Some(j + 1).filter(|i| *i < total)),
                    ] {
                        let rect =
                            Rect::from_center_size(pos2(x, r.center().y + 14.), vec2(42., 59.));
                        if u.put(rect, Button::new(RichText::new(label).size(25.)))
                            .clicked()
                        {
                            *next = target;
                        }
                    }
                };
                if video {
                    if let Some(movie) = self.movie.as_mut() {
                        let showing =
                            self.dialog.kind.is_empty() && !c.memory(|m| m.any_popup_open());
                        let ready = movie.state.length > 0.;
                        let bounds = video_bounds(r, c.pixels_per_point());
                        movie.layout((ready && showing).then_some(bounds));
                        if !ready {
                            loading(u, &mut self.images, &id, r);
                        }
                        c.request_repaint_after(Duration::from_millis(if !ready {
                            12
                        } else if movie.state.playing {
                            42
                        } else {
                            100
                        }));
                        if res.double_clicked() {
                            self.toggle_movie_fullscreen(c);
                        }
                        controls(u, &mut next);
                        return;
                    }
                    if self
                        .player
                        .as_mut()
                        .is_some_and(|p| p.try_wait().ok().flatten().is_some())
                    {
                        self.stop_player();
                        self.say("播放已结束，可切换兼容播放")
                    }
                    if self.player.is_some() {
                        let clip = (self.dialog.kind.is_empty()
                            && !c.memory(|m| m.any_popup_open()))
                        .then(|| (video_bounds(r, c.pixels_per_point()), dark));
                        let changed = self.clip != clip;
                        if changed {
                            if let Some((bounds, dark)) = clip {
                                let theme = match (self.aurora,dark) {
                                    (true,true) => "aurora-dark",
                                    (true,false) => "aurora-light",
                                    (false,true) => "dark",
                                    (false,false) => "light",
                                };
                                self.command(&format!("0 0 {} {} {theme}", bounds[2], bounds[3]));
                            } else if let Some(slot) = &self.video_host {
                                slot.hide();
                            }
                            self.clip = clip;
                        }
                        if let (Some((bounds, _)), Some(slot)) = (clip, &self.video_host) {
                            if slot.child_ready() {
                                if changed || !slot.visible() {
                                    slot.show(bounds);
                                }
                            } else {
                                loading(u, &mut self.images, &id, r);
                                c.request_repaint_after(Duration::from_millis(16));
                            }
                        }
                    } else {
                        u.painter().text(
                            r.center(),
                            Align2::CENTER_CENTER,
                            "选择上方播放方式",
                            FontId::proportional(18.),
                            accent(u),
                        );
                    }
                    controls(u, &mut next);
                    return;
                }
                if self.tour == 0 && !self.sample && self.dialog.kind.is_empty() && res.hovered() {
                    let scroll = u.input(|i| i.raw_scroll_delta.y);
                    if scroll != 0. {
                        scale = if scroll > 0. { 1.2 } else { 1. / 1.2 }
                    }
                    if res.double_clicked() {
                        self.zoom = if self.zoom == 1. { 2. } else { 1. };
                        self.pan = Vec2::ZERO
                    }
                    if res.dragged() {
                        self.pan += res.drag_motion()
                    }
                }
                let z = (self.zoom * scale).clamp(0.25, 8.);
                let pivot = res.hover_pos().unwrap_or(r.center()) - r.center();
                self.pan = pivot - (pivot - self.pan) * (z / self.zoom);
                self.zoom = z;
                let dims = r.size() * c.pixels_per_point();
                let id = self.images.versioned(&id);
                let fit = format!(
                    "/fit/{}x{}/{}",
                    (dims.x as usize).clamp(640, 9999),
                    (dims.y as usize).clamp(480, 9999),
                    id
                );
                let full = format!("/media/{id}");
                let jpg =
                    name.to_lowercase().ends_with(".jpg") || name.to_lowercase().ends_with(".jpeg");
                let path = if !jpg
                    || self.zoom > 1.
                    || self.sample
                    || self.images.failed(&fit)
                    || self.images.full == full
                {
                    full
                } else {
                    fit
                };
                if self.images.full != path {
                    self.images.clear_large();
                    self.images.full = path.clone();
                    self.images.requested_at = Instant::now();
                }
                let ready = if name.to_lowercase().ends_with(".gif") {
                    self.images.animate(c, &id)
                } else {
                    self.images.image(path.clone())
                };
                let preview = ready.or_else(|| self.images.image(format!("/thumb/{id}")));
                if let Some((texture, size)) = preview {
                    let size=self.orientation.size(size);
                    let wh = size * (r.size() / size).min_elem() * self.zoom;
                    let extent = ((wh - r.size()) * 0.5).max(Vec2::ZERO);
                    self.pan = self.pan.clamp(-extent, extent);
                    let photo = Rect::from_center_size(r.center() + self.pan, wh);
                    let painter = u.painter_at(r);
                    self.orientation.draw(&painter,texture,photo);
                    if self.sample && ready.is_some() && self.dialog.kind.is_empty() {
                        if res.drag_started() {
                            self.start = c
                                .input(|i| i.pointer.press_origin())
                                .filter(|p| photo.contains(*p));
                            self.face = None
                        }
                        if let (Some(a), Some(b)) = (self.start, res.interact_pointer_pos()) {
                            let rect = Rect::from_two_pos(a, photo.clamp(b));
                            self.face = Some(Rect::from_min_max(
                                ((rect.min - photo.min) / wh).to_pos2(),
                                ((rect.max - photo.min) / wh).to_pos2(),
                            ));
                        }
                        if res.drag_stopped() {
                            self.start = None;
                            if self.face.is_some_and(|r| r.size().min_elem() < 0.012) {
                                self.face = None
                            }
                        }
                        if let Some(b) = self.face {
                            let face = Rect::from_min_size(
                                photo.min + b.min.to_vec2() * wh,
                                b.size() * wh,
                            );
                            painter.rect_stroke(
                                face,
                                3,
                                Stroke::new(2.5_f32, Color32::LIGHT_GREEN),
                                StrokeKind::Inside,
                            );
                        }
                    }
                }
                if ready.is_none() {
                    if self.images.failed(&path) {
                        if u.put(
                            Rect::from_center_size(r.center(), vec2(220., 40.)),
                            Button::new("加载失败，点击重试"),
                        )
                        .clicked()
                        {
                            self.images.retry()
                        }
                    } else {
                        // Avoid flashing a message over the preview on every quick page turn.
                        let wait = Duration::from_millis(180)
                            .saturating_sub(self.images.requested_at.elapsed());
                        if preview.is_some() && !wait.is_zero() {
                            c.request_repaint_after(wait);
                        } else {
                            let badge = Rect::from_center_size(
                                r.center_top() + vec2(0., 27.),
                                vec2(148., 32.),
                            );
                            let painter = u.painter_at(r);
                            painter.rect_filled(badge, 16, Color32::from_black_alpha(174));
                            painter.text(
                                badge.center(),
                                Align2::CENTER_CENTER,
                                "正在加载高清照片…",
                                FontId::proportional(14.),
                                Color32::WHITE,
                            );
                        }
                    }
                }
                if !self.sample {
                    controls(u, &mut next);
                    let z =
                        Rect::from_center_size(r.center_bottom() - vec2(0., 30.), vec2(181., 44.));
                    self.mark("预览", z);
                    // Discrete buttons leave the photograph visible in each gap.
                for (dx,label,help,active) in [
                    (-136., "旋转","顺时针旋转 90°，仅当前查看",self.orientation.turns!=0),
                    (136., "镜像","左右翻转，再点一次还原",self.orientation.mirrored),
                ] {
                    let at=Rect::from_center_size(z.center()+vec2(dx,0.),vec2(65.,34.));
                    let key=u.put(at,Button::new(label).selected(active)).on_hover_text(help);
                    self.mark(label,key.rect);
                    if key.clicked(){
                        if dx<0. {self.orientation.clockwise();}
                        else {self.orientation.mirrored=!self.orientation.mirrored;}
                        self.zoom=1.;self.pan=Vec2::ZERO;
                        c.request_repaint();
                    }
                }
                    u.spacing_mut().button_padding = vec2(5., 4.);
                    for (dx, w, label, factor) in [
                        (-71., 39., "−".to_string(), 0.8),
                        (0., 80., format!("{:.0}%", self.zoom * 100.), 0.),
                        (71., 39., "＋".to_string(), 1.25),
                    ] {
                        if u.put(
                            Rect::from_center_size(z.center() + vec2(dx, 0.), vec2(w, 34.)),
                            Button::new(RichText::new(label).size(17.)),
                        )
                        .clicked()
                        {
                            if factor == 0. {
                                self.orientation=Default::default();
                                self.zoom = 1.;
                                self.pan = Vec2::ZERO
                            } else {
                                self.zoom = (self.zoom * factor).clamp(0.25, 8.);
                                self.pan *= factor;
                            }
                            c.request_repaint();
                        }
                    }
                }
            });
        if let Some(i) = next {
            self.open(i, true)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_video_stays_inside_the_viewport_with_details_open() {
        for (width, rail) in [(890., 260.), (1150., 311.), (1536., 346.)] {
            let area = Rect::from_min_max(pos2(0., 106.), pos2(width - rail, 550.));
            for scale in [1., 1.25, 1.5, 2.] {
                let [x, y, w, h] = video_bounds(area, scale);
                assert!(w > 0 && h > 0);
                assert!(x as f32 >= 48. * scale && y as f32 >= area.top() * scale);
                assert!((x + w) as f32 <= (area.right() - 48.) * scale);
                assert!((y + h) as f32 <= area.bottom() * scale);
            }
        }
    }
}

fn clock(t: f64) -> String {
    let seconds = t.max(0.) as u64;
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

impl App {
    fn toggle_movie_fullscreen(&mut self, c: &Context) {
        self.movie_full = !self.movie_full;
        self.details = false;
        c.send_viewport_cmd(ViewportCommand::Fullscreen(self.movie_full));
        c.request_repaint();
    }
    fn movie_controls(&mut self, c: &Context, bar: Color32) {
        use crate::native_video::Command::*;
        let Some(session) = &self.movie else { return };
        let st = session.state;
        let mut expand = false;
        let mut save = false;
        TopBottomPanel::bottom("movie_controls")
            .frame(
                Frame::new()
                    .fill(bar)
                    .inner_margin(Margin::symmetric(18, 10)),
            )
            .show_separator_line(false)
            .show(c, |u| {
                let width = u.available_width();
                let color = accent(u);
                u.visuals_mut().selection.bg_fill = color;
                if st.length == 0. {
                    u.disable();
                }
                u.spacing_mut().slider_width = width;
                u.spacing_mut().button_padding = vec2(12., 8.);
                let mut t = st.position;
                let seek = u
                    .add(
                        Slider::new(&mut t, 0.0..=st.length.max(0.001))
                            .show_value(false)
                            .trailing_fill(true),
                    )
                    .on_hover_text("调整播放进度");
                if seek.changed() {
                    session.send(Seek(t));
                }
                u.horizontal(|u| {
                    if u.button(if st.length == 0. {
                        "加载中"
                    } else if st.playing {
                        "暂停"
                    } else if st.position >= st.length - 0.02 {
                        "重播"
                    } else {
                        "播放"
                    })
                    .clicked()
                    {
                        session.send(Toggle);
                    }
                    u.label(format!("{}  /  {}", clock(t), clock(st.length)));
                    u.with_layout(Layout::right_to_left(Align::Center), |u| {
                        expand = u
                            .button(if self.movie_full {
                                "退出全屏"
                            } else {
                                "全屏"
                            })
                            .clicked();
                        u.spacing_mut().slider_width = 92.;
                        let volume = u
                            .add(
                                Slider::new(&mut self.movie_volume, 0.0..=1.0)
                                    .show_value(false)
                                    .trailing_fill(true),
                            )
                            .on_hover_text("音量");
                        save = volume.drag_stopped() || volume.changed() && !volume.dragged();
                        if volume.changed() {
                            session.send(Volume(self.movie_volume));
                        }
                        if u.button(if st.muted { "开启声音" } else { "静音" })
                            .clicked()
                        {
                            session.send(Mute(!st.muted));
                        }
                        if u.button(format!("{}×", if st.length == 0. { 1. } else { st.rate }))
                            .on_hover_text("切换倍速")
                            .clicked()
                        {
                            let rates = [1., 1.25, 1.5, 2., 0.5, 0.75];
                            let i = rates
                                .iter()
                                .position(|v| (*v - st.rate).abs() < 0.01)
                                .unwrap_or(0);
                            session.send(Rate(rates[(i + 1) % rates.len()]));
                        }
                    });
                });
            });
        if save {
            self.save_settings();
        }
        if expand {
            self.toggle_movie_fullscreen(c);
        }
    }
}
fn loading(u: &mut Ui, images: &mut Images, id: &str, r: Rect) {
    let key = images.versioned(id);
    if let Some((tex, size)) = images.image(format!("/thumb/{key}")) {
        let crop = r.shrink2(vec2(if r.width() < 680. { 48. } else { 68. }, 0.));
        let wh = size * (crop.size() / size).min_elem();
        u.painter_at(r).image(
            tex,
            Rect::from_center_size(r.center(), wh),
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
    }
    let pill = Rect::from_center_size(r.center_bottom() - vec2(0., 40.), vec2(154., 38.));
    u.painter().rect_filled(pill, 12, u.visuals().window_fill);
    u.painter().text(
        pill.center(),
        Align2::CENTER_CENTER,
        "正在打开视频…",
        FontId::proportional(15.),
        u.visuals().text_color(),
    );
}

#[test]
fn viewer_orientation_preserves_source_corners() {
    let mut o=Orientation::default();
    o.clockwise();
    assert_eq!(o.uv(0),pos2(0.,1.));
    assert_eq!(o.size(vec2(300.,120.)),vec2(120.,300.));
    o.mirrored=true;
    assert_eq!(o.uv(0),Pos2::ZERO);
    o.clockwise();
    assert_eq!(o.uv(0),pos2(1.,0.));
    o.mirrored=false;
    for _ in 0..4 {o.clockwise();}
    for i in 0..4 {assert_eq!(o.uv(i),Orientation::default().uv(i));}
}
