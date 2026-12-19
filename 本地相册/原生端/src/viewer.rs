use super::*;
use crate::ui::accent;
use std::{
    io::Write,
    os::windows::process::CommandExt,
    process::{Command, Stdio},
};
impl App {
    pub fn stop_player(&mut self) {
        self.command("quit");
        if let Some(mut proc) = self.player.take() {
            drop(proc.stdin.take());
            let id = proc.id();
            let cleanup = move || {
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
                let temp = std::env::temp_dir().join(format!("shiguang-clip-{id}.mp4"));
                if temp.is_file() {
                    let _ = fs::remove_file(temp);
                }
            };
            std::thread::spawn(cleanup);
        }
        self.clip.clear()
    }
    pub fn close_view(&mut self) {
        self.stop_player();
        self.images.clear_large();
        self.view = None;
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
        self.zoom = 1.;
        self.pan = Vec2::ZERO;
        if p.video {
            self.play(false)
        }
    }
    pub fn play(&mut self, compatible: bool) {
        self.stop_player();
        let id = &self.photos[self.filtered[self.view.unwrap()]].id;
        let mut cmd =
            Command::new(std::env::var_os("ALBUM_PYTHON").unwrap_or_else(|| "pythonw.exe".into()));
        cmd.arg(base().join("原生端/play.py"))
            .arg(id)
            .arg(self.hwnd.to_string())
            .arg(if compatible { "1" } else { "0" })
            .stdin(Stdio::piped())
            .creation_flags(0x08000000);
        if std::env::args().any(|s| s == "--mute") {
            cmd.args(["--mute", "--test"]);
        }
        match cmd.spawn() {
            Ok(child) => self.player = Some(child),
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
        let info = format!(
            "{}  {}  ·  {}\n{}",
            p.date,
            p.place,
            fmt_size(p.size),
            PathBuf::from(&self.root)
                .join(p.path.replace('/', r"\"))
                .display()
        );
        let path = PathBuf::from(&self.root)
            .join(p.path.replace('/', r"\"))
            .display()
            .to_string();
        let mut next = None;
        let mut quit = false;
        let mut scale = 1.;
        if self.tour == 0
            && self.dialog.kind.is_empty()
            && !c.memory(|m| m.any_popup_open())
            && !c.wants_keyboard_input()
        {
            if c.input(|i| i.key_pressed(Key::Escape)) {
                if self.sample {
                    self.sample = false;
                    self.face = None
                } else {
                    quit = true
                }
            }
            if !self.sample {
                if c.input(|i| i.key_pressed(Key::ArrowLeft)) {
                    next = j.checked_sub(1)
                }
                if c.input(|i| i.key_pressed(Key::ArrowRight)) {
                    next = Some(j + 1)
                }
                if c.input(|i| i.key_pressed(Key::Space)) && video {
                    self.command("toggle")
                }
            }
        }

        let canvas = Color32::from_rgb(16, 21, 18);
        let bar = Color32::from_rgb(18, 28, 25);
        let style = |u: &mut Ui| {
            let v = u.visuals_mut();
            v.dark_mode = true;
            v.override_text_color = Some(Color32::WHITE);
            v.window_fill = bar;
            v.window_stroke = Stroke::new(1_f32, Color32::from_rgb(53, 75, 66));
            for (w, fill) in [
                (&mut v.widgets.inactive, Color32::from_rgb(38, 55, 50)),
                (&mut v.widgets.hovered, Color32::from_rgb(57, 86, 72)),
                (&mut v.widgets.active, Color32::from_rgb(60, 100, 82)),
                (&mut v.widgets.open, Color32::from_rgb(57, 86, 72)),
            ] {
                w.weak_bg_fill = fill;
                w.bg_fill = fill;
                w.corner_radius = 9.into();
                w.bg_stroke = Stroke::NONE;
                w.fg_stroke.color = Color32::WHITE;
            }
            u.spacing_mut().button_padding = vec2(14., 10.);
            u.spacing_mut().item_spacing = vec2(10., 0.);
            u.style_mut().override_font_id = Some(FontId::proportional(15.));
        };
        TopBottomPanel::top("preview_head")
            .show_separator_line(false)
            .exact_height(68.)
            .frame(
                Frame::new()
                    .fill(bar)
                    .inner_margin(Margin::symmetric(22, 14)),
            )
            .show(c, |u| {
                style(u);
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
                        .layout_no_wrap(position.clone(), FontId::proportional(16.), Color32::WHITE)
                        .size()
                        .x;
                    let reserve = actions.iter().map(|(_, w)| w + 10.).sum::<f32>()
                        + pw
                        + if self.sample { 80. } else { 144. };
                    let (label, response) = u.allocate_exact_size(
                        vec2((u.available_width() - reserve).max(36.), 40.),
                        Sense::hover(),
                    );
                    response.on_hover_text(&name);
                    let mut job = egui::text::LayoutJob::simple_singleline(
                        name.clone(),
                        FontId::proportional(17.),
                        Color32::WHITE,
                    );
                    job.wrap.max_width = label.width();
                    job.wrap.max_rows = 1;
                    job.wrap.break_anywhere = true;
                    let galley = u.painter().layout_job(job);
                    u.painter_at(label).galley(
                        pos2(label.left(), label.center().y - galley.size().y / 2.),
                        galley,
                        Color32::WHITE,
                    );
                    u.label(
                        RichText::new(position)
                            .size(16.)
                            .color(Color32::from_rgb(194, 210, 202)),
                    );
                    u.add_space(10.);
                    for (action, w) in actions {
                        let btn = u.add_sized([w, 40.], Button::new(action));
                        self.mark(action, btn.rect);
                        if btn.clicked() {
                            match action {
                                "打开并选中文件" => self.post("reveal", json!({"id":id})),
                                "本机播放" => {
                                    self.stop_player();
                                    self.post("native", json!({"id":id}))
                                }
                                "兼容播放" => self.play(true),
                                "框选人脸" => {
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
                        u.menu_button("详情", |u| {
                            u.set_width(345.);
                            u.spacing_mut().item_spacing.y = 9.;
                            u.with_layout(Layout::top_down(Align::Min), |u| {
                                let mut text = egui::text::LayoutJob::simple(
                                    info.clone(),
                                    FontId::proportional(15.),
                                    Color32::from_rgb(229, 239, 233),
                                    345.,
                                );
                                text.wrap.break_anywhere = true;
                                text.justify = false;
                                u.label(text).on_hover_text(&path);
                            });
                            if u.button("复制路径").clicked() {
                                c.copy_text(path);
                                u.close_menu();
                            }
                            if video && u.button("原始播放").clicked() {
                                self.play(false);
                                u.close_menu();
                            }
                            if u.button("移动").clicked() {
                                self.dialog("移动到相册");
                                u.close_menu();
                            }
                            if u.button(
                                RichText::new("删除").color(Color32::from_rgb(255, 180, 168)),
                            )
                            .clicked()
                            {
                                self.dialog("移入回收站");
                                u.close_menu();
                            }
                        });
                    }
                    if u.add_sized([40., 40.], Button::new("\u{e8bb}"))
                        .on_hover_text("关闭预览")
                        .clicked()
                    {
                        quit = true;
                    }
                });
            });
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
        CentralPanel::default()
            .frame(Frame::new().fill(canvas))
            .show(c, |u| {
                style(u);
                let (r, res) = u.allocate_exact_size(u.available_size(), Sense::click_and_drag());
                let total = self.filtered.len();
                let controls = |u: &mut Ui, next: &mut Option<usize>| {
                    for (x, label, target) in [
                        (r.left() + 41., "‹", j.checked_sub(1)),
                        (r.right() - 41., "›", Some(j + 1).filter(|i| *i < total)),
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
                    if self
                        .player
                        .as_mut()
                        .is_some_and(|p| p.try_wait().ok().flatten().is_some())
                    {
                        self.stop_player();
                        self.say("播放已结束，可切换兼容播放")
                    }
                    if self.player.is_some() {
                        let clip =
                            if self.dialog.kind.is_empty() && !c.memory(|m| m.any_popup_open()) {
                                let r = r.shrink2(vec2(68., 0.));
                                format!(
                                    "{} {} {} {}",
                                    r.min.x as i32,
                                    r.min.y as i32,
                                    r.width() as i32,
                                    r.height() as i32
                                )
                            } else {
                                "hide".into()
                            };
                        if self.clip != clip {
                            self.command(&clip);
                            self.clip = clip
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
                }
                let ready = if name.to_lowercase().ends_with(".gif") {
                    self.images.animate(c, &id)
                } else {
                    self.images.image(path.clone())
                };
                let preview = ready.or_else(|| self.images.image(format!("/thumb/{id}")));
                if let Some((texture, size)) = preview {
                    let wh = size * (r.size() / size).min_elem() * self.zoom;
                    let extent = ((wh - r.size()) * 0.5).max(Vec2::ZERO);
                    self.pan = self.pan.clamp(-extent, extent);
                    let photo = Rect::from_center_size(r.center() + self.pan, wh);
                    let painter = u.painter_at(r);
                    painter.image(
                        texture,
                        photo,
                        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                        Color32::WHITE,
                    );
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
                        u.painter().text(
                            r.center_top() + vec2(0., 16.),
                            Align2::CENTER_CENTER,
                            "正在加载高清照片…",
                            FontId::proportional(14.),
                            accent(u),
                        );
                    }
                }
                if !self.sample {
                    controls(u, &mut next);
                    let z =
                        Rect::from_center_size(r.center_bottom() - vec2(0., 30.), vec2(181., 44.));
                    self.mark("预览", z);
                    u.painter().rect_filled(
                        z,
                        12,
                        Color32::from_rgba_unmultiplied(16, 23, 16, 202),
                    );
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
        if quit {
            self.close_view()
        } else if let Some(i) = next {
            self.open(i, true)
        }
    }
}
