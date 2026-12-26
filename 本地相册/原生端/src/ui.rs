use super::*;
pub fn accent(ui: &Ui) -> Color32 {
    ui.visuals().hyperlink_color
}
// egui 0.31 defaults selected buttons to square corners and a text-colored border.
pub(super) fn toggle_button(u: &Ui, label: impl Into<WidgetText>, selected: bool) -> Button<'static> {
    let button = Button::new(label)
        .selected(selected)
        .corner_radius(u.visuals().widgets.inactive.corner_radius);
    if selected {
        button.stroke(Stroke::new(1_f32, accent(u)))
    } else {
        button
    }
}

pub fn album_label(path: &str) -> &str {
    match path.rsplit('/').next().unwrap_or(path) {
        "Camera" => "相机",
        "Screenshots" | "Screenshot" => "屏幕截图",
        "ScreenRecords" | "ScreenRecorder" => "屏幕录制",
        "Download" => "下载",
        "BaiduNetdisk" => "百度网盘",
        "DCIM" => "相机目录",
        "Pictures" => "图片",
        "Movies" => "影片",
        "" => "根目录",
        s => s,
    }
}
pub fn heading(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("heading".into()))
}
// egui normally takes its initial row height from the first widget. Reserve
// the full action height before placing shorter titles, counters and icons.
pub(crate) fn toolbar<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), 38.),
        Layout::left_to_right(Align::Center),
        add,
    )
}
fn search_field(ui: &mut Ui, value: &mut String, hint: &str, outer_width: f32) -> Response {
    let r=ui.add(line_field(ui, value, hint, outer_width));
    motion::focus(ui,&r);
    r
}
pub(crate) fn line_field<'a>(ui: &Ui, value: &'a mut String, hint: &str, outer_width: f32) -> TextEdit<'a> {
    // The first control determines the row height. Match the adjacent buttons
    // even when the field contains only placeholder text.
    let margin = Margin::from(ui.spacing().button_padding);
    TextEdit::singleline(value)
        .font(TextStyle::Button)
        .hint_text(hint)
        .hint_text_font(TextStyle::Button)
        .margin(margin)
        .vertical_align(Align::Center)
        .min_size(ui.spacing().interact_size)
        .desired_width(outer_width - margin.sum().x)
}
pub fn glow(u: &Ui, r: Rect, t: f32, round: u8) {
    let p = u.painter();
    p.rect_filled(r, round, Color32::from_white_alpha((t * 7.) as u8));
    p.rect_stroke(
        r,
        round,
        Stroke::new(2.0_f32, accent(u).gamma_multiply(t * 0.65)),
        StrokeKind::Inside,
    );
}
pub fn muted(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_rgb(179, 196, 202)
    } else {
        Color32::from_rgb(88, 106, 111)
    }
}
pub fn title(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(title).font(heading(23.)).strong());
}
pub fn thumb(ui: &Ui, images: &mut Images, key: &str, r: Rect, face: Option<&Value>) {
    tile_thumb(ui,images,key,r,face,false);
}
fn tile_thumb(ui: &Ui, images: &mut Images, key: &str, r: Rect, face: Option<&Value>, fit: bool) {
    let p = ui.painter();
    let round = if face.is_some() {
        32
    } else if r.width() > r.height() + 1. {
        18
    } else {
        16
    };
    p.rect_filled(r, round, ui.visuals().faint_bg_color);
    let path=images.resource("/thumb/",key);
    let pending=images.previews.active();
    let preview_key=pending.then(||Id::new(&path));
    if let Some((id, size)) = images.image(path) {
        let r = if fit {
            Rect::from_center_size(r.center(),size * (r.size()/size).min_elem())
        } else { r };
        let mut crop = r.size() * (size / r.size()).min_elem();
        let mut center = size * 0.5;
        if let Some(b) = face {
            let v = |i: usize| b[i].as_f64().unwrap_or(0.) as f32;
            let wh = vec2(v(2), v(3)) * size;
            center = vec2(v(0), v(1)) * size + wh * 0.5;
            crop = Vec2::splat(size.min_elem().min((wh.max_elem() * 1.9).max(1.)));
        }
        crop = crop.min(size);
        center = (center - crop * 0.5).max(Vec2::ZERO).min(size - crop) + crop * 0.5;
        let uv = Rect::from_center_size((center / size).to_pos2(), crop / size);
        let tint=preview_key.map_or(Color32::WHITE,|key|{
            Color32::WHITE.gamma_multiply(images.previews.draw(ui,r,key,true))
        });
        p.add(egui::epaint::RectShape::filled(r, round, tint).with_texture(id, uv));
    } else if images.failed(&images.resource("/thumb/",key)) {
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            "预览不可用",
            FontId::proportional(13.),
            ui.visuals().weak_text_color(),
        );
    } else {
        let stamp=preview_key.unwrap_or_else(||Id::new(images.resource("/thumb/",key)));
        images.previews.draw(ui,r,stamp,false);
    }
}
fn count_label(u: &mut Ui, label: String) {
    let text = u.painter().layout_no_wrap(label, FontId::proportional(13.), muted(u));
    let (r, _) = u.allocate_exact_size(vec2(text.size().x + 18., 26.), Sense::hover());
    u.painter().rect_filled(r, 13, u.visuals().widgets.inactive.weak_bg_fill);
    u.painter().galley(r.center() - text.size() * 0.5, text, muted(u));
}
fn check(p: &Painter, center: Pos2, color: Color32) {
    let line = Stroke::new(1.9_f32, color);
    p.line_segment([center + vec2(-5., 0.), center + vec2(-1., 4.)], line);
    p.line_segment([center + vec2(-1., 4.), center + vec2(6., -4.)], line);
}
pub(crate) fn segments(u: &mut Ui, text: &[&str], active: usize) -> Option<usize> {
    let (r, _) = u.allocate_exact_size(vec2(u.available_width(), 42.), Sense::hover());
    u.painter().rect_filled(r, 11, u.visuals().extreme_bg_color);
    let w = (r.width() - 8.) / text.len() as f32;
    let x=motion::slide(u.ctx(),u.id().with(("segment",text)),active as f32);
    let moving=x!=active as f32;
    if active<text.len(){
        let pill=Rect::from_min_size(r.min+vec2(4.+w*x,4.),vec2(w,34.));
        u.painter().rect_filled(pill,8,accent(u).gamma_multiply(if moving{0.32}else{1.}));
    }
    let mut click = None;
    for (i, t) in text.iter().enumerate() {
        let b = Rect::from_min_size(r.min + vec2(4. + w * i as f32, 4.), vec2(w, 34.));
        let resp = u
            .interact(b, u.id().with(("opt", *t)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let on = active == i;
        if !on && !moving && resp.hovered() {
            u.painter().rect_filled(b,8,if resp.is_pointer_button_down_on() {
                accent(u).gamma_multiply(0.3)
            }else{u.visuals().widgets.hovered.weak_bg_fill});
        }
        if resp.has_focus() {
            u.painter().rect_stroke(b.expand(2.),9,Stroke::new(1.5_f32,accent(u)),StrokeKind::Inside);
        }
        let fg = if on && !moving {
            if u.visuals().dark_mode {
                u.visuals().extreme_bg_color
            } else {
                Color32::WHITE
            }
        } else {
            u.visuals().text_color()
        };
        let length = t.chars().count() as f32 * 14.;
        if on {
            check(u.painter(), b.center() - vec2(length / 2. + 7., 0.), fg)
        }
        u.painter().text(
            b.center() + vec2(if on { 8. } else { 0. }, 0.),
            Align2::CENTER_CENTER,
            *t,
            FontId::proportional(14.),
            fg,
        );
        if resp.clicked() {
            click = Some(i);
            u.ctx().request_repaint()
        }
    }
    click
}
const NAV_GAP: f32 = 5.;
const NAV_DIVIDER: f32 = 18.;

fn nav_height(height: f32) -> f32 {
    // Keep the label at 16 points. Short windows scroll rather than compressing 15 rows.
    ((height - 205.) / 15. - NAV_GAP).clamp(35., 42.)
}
fn nav_space(height: f32, available: f32) -> f32 {
    (available - 3. * nav_height(height) - 4. * NAV_GAP - NAV_DIVIDER - 2.).max(1.)
}
fn nav_divider(ui: &mut Ui, list: egui::scroll_area::ScrollAreaOutput<()>) {
    let max = (list.content_size.y - list.inner_rect.height()).max(0.);
    let scrollable = max > 1.;
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), NAV_DIVIDER),
        if scrollable { Sense::click() } else { Sense::hover() },
    );
    let mid = rect.center();
    let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    if !scrollable {
        ui.painter().hline(rect.x_range(), mid.y, stroke);
        return;
    }
    let mut state = list.state;
    let down = state.offset.y < max - 1.;
    let response = response.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(
        if down { "向下滚动侧栏，也可使用鼠标滚轮" } else { "回到侧栏顶部" }
    );
    let paint = ui.painter();
    paint.hline(rect.left()..=mid.x-17., mid.y, stroke);
    paint.hline((mid.x + 17.)..=rect.right(), mid.y, stroke);
    let y = if down { 2.5 } else { -2.5 };
    let color = if response.hovered() { accent(ui) } else { muted(ui) };
    paint.add(Shape::line(vec![mid+vec2(-5.,-y),mid+vec2(0.,y),mid+vec2(5.,-y)], Stroke::new(1.5_f32,color)));
    if response.clicked() {
        let step = (list.inner_rect.height() - nav_height(ui.ctx().screen_rect().height())).max(40.);
        state.offset.y = if down { (state.offset.y + step).min(max) } else { 0. };
        state.store(ui.ctx(), list.id);
        ui.ctx().request_repaint();
    }
}
fn chip(aurora: bool, ui: &mut Ui, s: &str, active: bool) -> Response {
    let (icon, label) = s.split_once("     ").unwrap_or(("", s));
    nav_row(aurora, ui, icon, label, active, None)
}
fn nav_row(aurora: bool, ui: &mut Ui, icon: &str, label: &str, active: bool, count: Option<usize>) -> Response {
    let height = nav_height(ui.ctx().screen_rect().height());
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let p = ui.painter();
    let color = if active {
        if ui.visuals().dark_mode {Color32::WHITE} else {Color32::from_rgb(45,40,112)}
    } else {
        ui.visuals().text_color()
    };
    let color=if !aurora && active {accent(ui)}else{color};
    // Move the paint in scroll-local coordinates. Labels and hit boxes stay put.
    let mut moving=p.clone();
    let capsule=if active{
        let y=r.top()-ui.max_rect().top();
        let dy=motion::slide(ui.ctx(),Id::new("sidebar capsule"),y)-y;
        if dy.abs()>0.5{moving.multiply_opacity(0.40)}
        r.translate(vec2(0.,dy))
    }else{r};
    {
    let p=&moving;
    let r=capsule;
    if active && aurora {
        let palette=if ui.visuals().dark_mode {
            [Color32::from_rgb(26,96,145),Color32::from_rgb(72,70,169),Color32::from_rgb(117,63,173)]
        }else{
            [Color32::from_rgb(165,230,252),Color32::from_rgb(186,203,255),Color32::from_rgb(227,194,255)]
        };
        aurora::capsule(p,r,palette);
        p.rect_stroke(r,16,Stroke::new(1_f32,Color32::from_rgb(118,126,208)),StrokeKind::Inside);
        if r.width()>135. {aurora::spark(p,r.right_center()-vec2(15.,0.),5.,color.gamma_multiply(0.86));}
    }else if active || resp.hovered() {
        p.rect_filled(
            r,
            15,
            if resp.is_pointer_button_down_on() {
                accent(ui).gamma_multiply(0.30)
            } else if active {
                if ui.visuals().dark_mode { Color32::from_rgb(38, 65, 66) } else { Color32::from_rgb(215, 233, 229) }
            } else {
                ui.visuals().widgets.hovered.weak_bg_fill
            },
        );
    }
    if active && !aurora {
        p.rect_filled(Rect::from_center_size(r.left_center()+vec2(3., 0.), vec2(3., 17.)), 2, accent(ui));
    }
    }
    let text = p.with_clip_rect(r.intersect(ui.clip_rect()));
    if let Some(count) = count {
        if ui.is_rect_visible(r) {
            let end = text.text(
                r.right_center() - vec2(10., 0.),
                Align2::RIGHT_CENTER,
                count.to_string(),
                FontId::proportional(13.),
                if active { color } else { muted(ui) },
            );
            let left = r.left() + 26.;
            let mut job = egui::text::LayoutJob::simple_singleline(
                label.to_owned(),
                if active { heading(15.) } else { FontId::proportional(15.) },
                color,
            );
            job.wrap.max_width = (end.left() - left - 8.).max(1.);
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = true;
            let galley = text.layout_job(job);
            let pos = pos2(left, r.center().y - galley.size().y / 2.);
            text.galley(pos, galley, color);
        }
        return resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(label);
    }
    text.text(
        r.left_center() + vec2(23., 0.),
        Align2::CENTER_CENTER,
        icon,
        FontId::proportional(18.),
        color,
    );
    text.text(
        r.left_center() + vec2(46., 0.),
        Align2::LEFT_CENTER,
        label,
        if active { heading(16.) } else { FontId::proportional(16.) },
        color,
    );
    resp.on_hover_cursor(CursorIcon::PointingHand)
}
pub(super) fn reveal_offset(y: f32, size: f32, top: f32, height: f32, pinned: f32, total: f32) -> Option<f32> {
    if y >= top + pinned && y + size <= top + height { return None; }
    let room = (height - pinned - size).max(0.);
    Some((y - pinned - room / 2.).clamp(0., (total - height).max(0.)))
}

// Register the background first so tiles and day controls win the hit test.
// Use a real click target: a release after dragging must not clear the selection.
pub(super) fn blank_clicked(u: &Ui, viewport: Rect) -> bool {
    let hit=u.interact(viewport, u.id().with("selection-background"), Sense::click());
    hit.clicked() || hit.secondary_clicked()
}

impl App {
    pub(super) fn can_deselect(&self, u: &Ui) -> bool {
        self.selecting && self.tour == 0 && self.busy.is_empty()
            && self.dialog.kind.is_empty() && !u.ctx().memory(|m| m.any_popup_open())
    }

    pub(super) fn finish_selection(&mut self) {
        self.selecting = false;
        self.anchor_pick = None;
        self.selection.clear();
    }

    pub(super) fn scroll_keys(u: &Ui, enabled: bool) {
        let c = u.ctx();
        if !enabled || c.wants_keyboard_input()
            || c.memory(|m| m.any_popup_open()) { return; }
        let dy = c.input_mut(|i| {
            if !i.modifiers.is_none() { return 0.; }
            if i.consume_key(Modifiers::NONE, Key::ArrowDown) { -108. }
            else if i.consume_key(Modifiers::NONE, Key::ArrowUp) { 108. }
            else { 0. }
        });
        if dy != 0. { u.scroll_with_delta(vec2(0., dy)); }
    }

    pub fn draw(&mut self, c: &Context) {
        self.images.previews.tick(c.cumulative_pass_nr());
        self.focus_rect = None;
        let dark = c.style().visuals.dark_mode;
        let bg = if dark {
            Color32::from_rgb(18, 23, 27)
        } else {
            Color32::from_rgb(250, 251, 250)
        };
        let panel = if dark {
            Color32::from_rgb(27, 34, 39)
        } else {
            Color32::from_rgb(239, 244, 244)
        };
        let (bg,panel)=if self.aurora{aurora::colors(dark)}else{(bg,panel)};
        c.layer_painter(LayerId::background())
            .rect_filled(c.screen_rect(), 0, panel);
        if self.movie_full {
            if self.movie.is_some() && self.view.is_some() {
                self.viewer(c);
                return;
            }
            self.movie_full = false;
            c.send_viewport_cmd(ViewportCommand::Fullscreen(false));
        }
        let maxim = c.input(|i| i.viewport().maximized.unwrap_or(false));
        TopBottomPanel::top("window")
            .show_separator_line(false)
            .exact_height(38.)
            .frame(Frame::new().fill(panel))
            .show(c, |ui| {
                toolbar(ui, |u| {
                    if self.view.is_none() && self.slides.is_none() && self.tour == 0 {
                        let toggle = u
                            .add_sized(
                                [36., 32.],
                                Button::new(RichText::new("\u{e700}").size(17.)).frame(false),
                            )
                            .on_hover_text(if self.collapsed {
                                "展开侧栏"
                            } else {
                                "收起侧栏"
                            });
                        if toggle.clicked() {
                            self.collapsed = !self.collapsed;
                            self.save_settings();
                        }
                    }
                    let (r, res) = u.allocate_exact_size(
                        vec2(u.available_width() - 161., 34.),
                        Sense::click_and_drag(),
                    );
                    let icon =
                        Rect::from_center_size(r.left_center() + vec2(24., 0.), Vec2::splat(21.));
                    if self.aurora {
                        aurora::spark(u.painter(),icon.center()-vec2(1.,0.),9.,if dark {Color32::from_rgb(129,218,255)}else{Color32::from_rgb(78,70,197)});
                        aurora::spark(u.painter(),icon.center()+vec2(7.,-6.),3.4,if dark{Color32::from_rgb(248,167,255)}else{Color32::from_rgb(154,66,208)});
                    }else{u.painter().image(
                        self.brand.id(),
                        icon,
                        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                        Color32::WHITE,
                    );}
                    u.painter().text(
                        r.left_center() + vec2(44., 0.),
                        Align2::LEFT_CENTER,
                        if self.aurora {"本机图库   /   极光"}else{"本机图库"},
                        FontId::proportional(14.),
                        if self.aurora {if dark{Color32::from_rgb(180,192,255)}else{Color32::from_rgb(66,60,157)}}else{accent(u)},
                    );
                    if res.double_clicked() {
                        c.send_viewport_cmd(ViewportCommand::Maximized(!maxim))
                    } else if res.drag_started() {
                        c.send_viewport_cmd(ViewportCommand::StartDrag)
                    }
                    u.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                    u.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
                    for (s, cmd) in [
                        ("\u{e921}", ViewportCommand::Minimized(true)),
                        (
                            if maxim { "\u{e923}" } else { "\u{e922}" },
                            ViewportCommand::Maximized(!maxim),
                        ),
                        ("\u{e8bb}", ViewportCommand::Close),
                    ] {
                        if u.add_sized([44., 33.], Button::new(s)).clicked() {
                            c.send_viewport_cmd(cmd)
                        }
                    }
                });
            });
        if self.slides.is_none() && self.view.is_none() && self.compare.is_none()
            && self.tour == 0 && self.ready && self.dialog.kind.is_empty() && self.photo_list()
            && !c.memory(|m| m.any_popup_open()) && c.input(|i| i.key_pressed(Key::F5)) {
            self.start_slides();
        }
        if self.slides.is_some() {
            self.slides_view(c)
        } else if self.compare.is_some() {
            self.compare_view(c)
        } else if self.view.is_some() {
            self.viewer(c)
        } else {
            let top_padding = if c.screen_rect().height() > 660. { 23 } else { 15 };
            if !self.collapsed || self.tour > 0 {
                SidePanel::left("side")
                    .show_separator_line(false)
                    .exact_width(if c.screen_rect().width() > 1100. {
                        218.
                    } else {
                        184.
                    })
                    .resizable(false)
                    .frame(Frame::new().fill(panel).inner_margin(Margin {
                        top: if c.screen_rect().height() < 600. { 12 } else { top_padding },
                        ..Margin::same(15)
                    }))
                    .show(c, |u| {
                        if self.aurora {
                            aurora::sidebar(u, panel);
                        }
                        u.spacing_mut().item_spacing.y = NAV_GAP;
                        u.spacing_mut().scroll = egui::style::ScrollStyle {
                            bar_width: 7.,
                            floating_width: 3.,
                            floating_allocated_width: 7.,
                            dormant_handle_opacity: 0.32,
                            active_handle_opacity: 0.58,
                            ..egui::style::ScrollStyle::floating()
                        };
                        toolbar(u, |u| {
                            u.add_space(6.);
                            if self.aurora {
                                aurora::brand(u);
                            } else {
                                u.image((self.brand.id(), vec2(34., 34.)));
                            }
                            title(u, "时光相册")
                        });
                        u.add_space(11.);
                        let extra=["连接手机","使用教程"].iter().filter(|label|!self.page_visible(label)).count();
                        let h=nav_space(c.screen_rect().height(),u.available_height())
                            +extra as f32*(nav_height(c.screen_rect().height())+NAV_GAP);
                        let list=ScrollArea::vertical()
                            .id_salt(("navigation", self.tour > 0))
                            .min_scrolled_height(1.)
                            .max_height(h)
                            .auto_shrink([false, false])
                            .show(u, |ui| {
                                for (m, t, i) in NAV {
                                    if !self.page_visible(t) {
                                        continue;
                                    }
                                    if m == People || (m==Visual && !self.page_visible("人物")) {
                                        ui.add_space(4.);
                                        ui.add(Separator::default().spacing(if c.screen_rect().height()<600. {2.} else {6.}));
                                    }
                                    let nav = chip(
                                        self.aurora,
                                        ui,
                                        &format!("{i}     {t}"),
                                        (self.mode == m
                                            && self.work.scope.is_empty()
                                            && self.folder.is_empty()
                                            && self.album.is_empty())
                                            || (m == Albums && !self.album.is_empty()),
                                    );
                                    self.mark(t, nav.rect);
                                    if self.focus_rect == Some(nav.rect)
                                        && !ui.clip_rect().contains_rect(nav.rect)
                                    {
                                        nav.scroll_to_me(Some(Align::Center))
                                    }
                                    if nav.clicked() {
                                        if m==Assistant{self.enter_assistant()}else{self.go(m)}
                                    }
                                }
                                let mut first_tool=true;
                                for (label,icon) in [("资料库","\u{e8a5}"),("重复与连拍","\u{e8c8}"),("日期修复","\u{e787}"),("精选回忆","\u{e734}")] {
                                    if !self.page_visible(label){continue;}
                                    if first_tool{first_tool=false;ui.add(Separator::default().spacing(if c.screen_rect().height()<600. {2.} else {6.}));}
                                    let r=nav_row(self.aurora,ui,icon,label,self.work.scope==label,None);
                                    self.mark(label,r.rect);
                                    if r.clicked(){self.work_open(label);}
                                    let show=self.work.reveal && self.work.scope==label;
                                    if show{self.work.reveal=false;}
                                    if (show||self.focus_rect==Some(r.rect)) && !ui.clip_rect().contains_rect(r.rect){r.scroll_to_me(Some(Align::Center));}
                                }
                                if !self.page_visible("文件夹"){return;}
                                ui.add(Separator::default().spacing(if c.screen_rect().height()<600. {2.} else {6.}));
                                let mut folder = None;
                                let key = ui.id().with("folders-open");
                                let mut expanded =
                                    ui.data(|d| d.get_temp::<bool>(key).unwrap_or(false));
                                let fbutton =
                                    chip(self.aurora,ui, "\u{e838}     文件夹", !expanded && !self.folder.is_empty());
                                if fbutton.clicked() {
                                    expanded = !expanded;
                                    if expanded {
                                        fbutton.scroll_to_me(Some(Align::Min));
                                    }
                                    ui.data_mut(|d| d.insert_temp(key, expanded));
                                }
                                ui.painter().text(
                                    fbutton.rect.right_center() - vec2(15., 0.),
                                    Align2::CENTER_CENTER,
                                    if expanded { "\u{e70e}" } else { "\u{e70d}" },
                                    FontId::proportional(12.),
                                    muted(ui),
                                );
                                self.mark("文件夹", fbutton.rect);
                                if self.bench.is_some(){
                                    ui.ctx().data_mut(|d|d.insert_temp(Id::new("folder-visible"),ui.clip_rect().contains_rect(fbutton.rect)));
                                }
                                if self.tour == guide::NEWS + 3 {
                                    fbutton.scroll_to_me(Some(Align::Center));
                                }
                                if expanded {
                                    for (f, k) in &self.folders {
                                        if nav_row(self.aurora,ui, "", f, &self.folder == f, Some(*k))
                                            .clicked()
                                        {
                                            folder = Some(f.clone())
                                        }
                                    }
                                }
                                if let Some(f) = folder {
                                    self.go(All);
                                    self.folder = f;
                                    self.rebuild()
                                }
                            });
                        if self.bench.is_some(){
                            u.ctx().data_mut(|d|d.insert_temp(Id::new("side-scroll"), (list.state.offset.y,list.content_size.y-list.inner_rect.height())));
                        }
                        nav_divider(u, list);
                        for (name, ic) in [
                            ("连接手机", "\u{e8ea}"),
                            ("相册管理", "\u{e713}"),
                            ("使用教程", "\u{e897}"),
                        ] {
                            if !self.page_visible(name){continue;}
                            let btn = chip(self.aurora,u, &format!("{ic}     {name}"), false);
                            if name=="使用教程" && self.bench.is_some(){
                                u.ctx().data_mut(|d|d.insert_temp(Id::new("help-rect"),btn.rect));
                            }
                            self.mark(name, btn.rect);
                            if btn.clicked() {
                                if name == "使用教程" {
                                    self.begin_guide();
                                    c.request_repaint()
                                } else {
                                    self.dialog(name);
                                    if name == "连接手机" {
                                        self.phone_cmd("status")
                                    }
                                }
                            }
                        }
                    });
            }
            CentralPanel::default()
                .frame(Frame::new().fill(bg).corner_radius(CornerRadius {nw: 23, ..Default::default()}).inner_margin(Margin::symmetric(
                    if c.screen_rect().width() > 1100. {
                        32
                    } else {
                        20
                    },
                    top_padding,
                )))
                .show(c, |ui| {
                    if self.aurora {
                        aurora::header(ui,&self.light_field,top_padding as f32);
                        aurora::plate(ui,dark);
                    }
                    if self.work.grouped() && self.ready {
                        self.group_page(ui);
                        return;
                    }
                    if self.mode == Assistant && self.ready {
                        self.assistant_page(ui);
                        return;
                    }
                    self.header(ui);
                    if !self.ready {
                        ui.spinner();
                        ui.label("正在连接本机图库…");
                        return;
                    }
                    // Register on the whole pane, outside virtual rows (including the empty tail).
                    if (self.mode == Albums || self.photo_list()) && self.can_deselect(ui)
                        && blank_clicked(ui, ui.available_rect_before_wrap()) {
                        self.finish_selection();
                    }
                    if self.mode == Albums || self.mode == People && self.person.is_empty() {
                        self.cards(ui)
                    } else if self.mode == Trash {
                        self.trash_ui(ui)
                    } else {
                        self.grid(ui)
                    }
                });
        }
        self.history_keys(c);
        self.panels(c);
        self.history_notice(c);
        if !maxim {
            if let Some(p) = c.pointer_hover_pos() {
                let screen = c.screen_rect();
                let x = if p.x < 5. {
                    -1
                } else if p.x > screen.right() - 5. {
                    1
                } else {
                    0
                };
                let y = if p.y < 5. {
                    -1
                } else if p.y > screen.bottom() - 5. {
                    1
                } else {
                    0
                };
                use egui::viewport::ResizeDirection::*;
                if x != 0 || y != 0 {
                    let (dir, cur) = match (x, y) {
                        (-1, -1) => (NorthWest, CursorIcon::ResizeNwSe),
                        (1, 1) => (SouthEast, CursorIcon::ResizeNwSe),
                        (-1, 1) => (SouthWest, CursorIcon::ResizeNeSw),
                        (1, -1) => (NorthEast, CursorIcon::ResizeNeSw),
                        (0, 1) => (South, CursorIcon::ResizeVertical),
                        (0, -1) => (North, CursorIcon::ResizeVertical),
                        (1, 0) => (East, CursorIcon::ResizeHorizontal),
                        _ => (West, CursorIcon::ResizeHorizontal),
                    };
                    c.set_cursor_icon(cur);
                    if c.input(|i| i.pointer.primary_pressed()) {
                        c.send_viewport_cmd(ViewportCommand::BeginResize(dir))
                    }
                }
            }
        }
        if self.tour == 0 && (self.until > Instant::now() || !self.busy.is_empty()) {
            Area::new("notice".into())
                .order(Order::Tooltip)
                .anchor(Align2::CENTER_BOTTOM, vec2(0., -42.))
                .show(c, |u| {
                    let width=(c.screen_rect().width()-94.).clamp(180.,552.);
                    let limit=(c.screen_rect().height()*0.28).clamp(84.,220.);
                    Frame::popup(u.style()).corner_radius(19).inner_margin(Margin::symmetric(16,13)).show(u, |u| {
                        u.set_max_width(width+24.);
                        u.horizontal(|u| {
                            if !self.busy.is_empty() {
                                u.spinner();
                                u.label("正在处理…");
                            } else {
                                crate::panels::mark(u,self.aurora,false);
                                u.vertical(|u|{
                                    notice_body(u, &self.msg, width, limit);
                                });
                            }
                        });
                    });
                });
        }
    }
    fn header(&mut self, u: &mut Ui) {
        let list = self.photo_list();
        let name = if !self.work.scope.is_empty() {
            self.work.scope.clone()
        } else if !self.person.is_empty() {
            let t = self.group().map(|v| st(&v["name"])).unwrap_or_default();
            if t.is_empty() {
                "未命名人物".into()
            } else {
                t
            }
        } else if self.mode == Visual && self.rank.is_some() && self.visual.is_empty() {
            "相似照片".into()
        } else if !self.album.is_empty() {
            album_label(&self.album).to_owned()
        } else if !self.folder.is_empty() {
            self.folder.clone()
        } else {
            NAV.iter().find(|x| x.0 == self.mode).unwrap().1.to_owned()
        };
        toolbar(u, |u| {
            if !self.album.is_empty() && u.button("‹ 返回我的相册").clicked() {
                self.go(Albums);
                self.layout.jump = None;
                return;
            }
            if !self.person.is_empty() && u.button("‹").clicked() {
                self.go(People)
            }
            let count = if list {
                Some(format!("{} 项", self.filtered.len()))
            } else if self.mode == Albums && self.search.is_empty() {
                Some(format!("{} 个文件夹", self.album_cards.len()))
            } else {
                None
            };
            let gap = u.spacing().item_spacing.x;
            let badge = count.as_ref().map_or(0., |s| {
                u.painter().layout_no_wrap(s.clone(), FontId::proportional(13.), muted(u)).size().x
                    + 18. + gap
            });
            if u.available_width()>636. && (!self.work.scope.is_empty() || self.mode!=All) {
                crate::panels::badge(u,&name,self.aurora,false);
            }
            // Preserve search, view and selection even for long mixed-script album names.
            let actions = if list || self.mode == Albums { 244. } else { 172. };
            let font = heading(if u.available_width() > 880. { 28. } else { 23. });
            let width = u.painter().layout_no_wrap(name.clone(), font.clone(), Color32::WHITE)
                .size().x.ceil().min((u.available_width() - actions - badge - gap).max(50.));
            u.add_sized(
                [width, 38.],
                Label::new(RichText::new(&name).font(font).strong()).truncate().halign(Align::Min),
            ).on_hover_text(name);
            if let Some(s) = count {
                count_label(u, s);
            }
            u.with_layout(Layout::right_to_left(Align::Center), |u| {
                if list || self.mode == Albums {
                    let sel = if self.aurora {
                        let (r,b)=u.allocate_exact_size(vec2(70.,38.),Sense::click());
                        let colors=if b.is_pointer_button_down_on(){
                            [Color32::from_rgb(14,83,150),Color32::from_rgb(49,52,170),Color32::from_rgb(117,44,163)]
                        }else{
                            [Color32::from_rgb(5,114,184),Color32::from_rgb(70,75,214),Color32::from_rgb(147,55,204)]
                        };
                        aurora::capsule(u.painter(),r,colors);
                        u.painter().rect_stroke(r,16,Stroke::new(1_f32,Color32::from_rgb(171,170,249)),StrokeKind::Inside);
                        u.painter().text(r.center(),Align2::CENTER_CENTER,if self.selecting{"完成"}else{"选择"},heading(16.),Color32::WHITE);
                        b.on_hover_cursor(CursorIcon::PointingHand)
                    }else{u.add(
                        Button::new(
                            RichText::new(if self.selecting { "完成" } else { "选择" }).color(
                                if u.visuals().dark_mode {
                                    Color32::from_rgb(10, 43, 32)
                                } else {
                                    Color32::WHITE
                                },
                            ),
                        )
                        .fill(accent(u))
                        .min_size(vec2(64., 38.)),
                    )};
                    self.mark("选择", sel.rect);
                    if sel.hovered() {
                        glow(u, sel.rect, 1., 12)
                    }
                    if sel.clicked() {
                        self.selecting = !self.selecting;
                        self.anchor_pick = None;
                        self.selection.clear()
                    }
                }
                let menu = u.menu_button("\u{e9e9}  视图", |ui| {
                    ui.multiply_opacity(motion::enter(ui.ctx(),Id::new("display motion")));
                    ui.set_width(if list && self.layout_scope().is_some() {368.} else {312.});
                    let height=ui.ctx().screen_rect().height();
                    let mut options=|ui: &mut Ui| {
                        ui.spacing_mut().item_spacing.y = if height<600. { 5. } else { 10. };
                        if list {
                            if !matches!(self.mode, Videos | Docs) {
                                if ui.button("幻灯片播放     F5").clicked() {
                                    ui.close_menu();
                                    self.start_slides();
                                }
                                ui.separator();
                            }
                            if let Some(scope) = self.layout_scope() {
                                if let Some(i)=segments(ui,&mosaic::LABELS,self.layouts[scope] as usize) {
                                    self.layouts[scope]=mosaic::STYLES[i];
                                    self.save_settings();
                                }
                            }
                            if ui.checkbox(&mut self.fit_tiles,"显示完整照片").changed() {
                                self.save_settings();
                            }
                            ui.strong("排列顺序");
                            let options = &["从新到旧", "从旧到新", "按文件名"];
                            if let Some(i) = segments(ui, options, self.order()) {
                                self.sort = i;
                                self.rebuild();
                                self.save_settings()
                            }
                            ui.separator();
                        }
                        ui.strong("视频打开方式");
                        if let Some(i) =
                            segments(ui, &["独立窗口", "相册内播放"], self.inside as usize)
                        {
                            self.inside = i == 1;
                            self.save_settings()
                        }
                        ui.separator();
                        ui.strong("外观");
                        if let Some(i)=segments(ui,&["极光","经典"],(!self.aurora) as usize){
                            self.aurora=i==0;
                            self.appearance(ui.ctx());
                            self.save_settings();
                            ui.ctx().request_repaint();
                        }
                        if let Some(i) = segments(ui, &["跟随系统", "亮色", "暗色"], self.theme)
                        {
                            self.theme = i;
                            self.appearance(ui.ctx());
                            self.save_settings()
                        }
                        if list || self.mode == Albums {
                            let albums = self.mode == Albums;
                            ui.separator();
                            let resp = ui
                                .vertical(|u| {
                                    u.strong(if albums {
                                        "相册封面大小"
                                    } else {
                                        "缩略图大小"
                                    });
                                    u.spacing_mut().slider_width = 240.;
                                    if u.add(
                                        Slider::new(
                                            if albums {
                                                &mut self.album_width
                                            } else {
                                                &mut self.density
                                            },
                                            if albums { 125.0..=450.0 } else { 115.0..=320.0 },
                                        )
                                        .integer()
                                        .suffix(" px"),
                                    )
                                    .changed()
                                    {
                                        self.save_settings()
                                    }
                                })
                                .response;
                            if resp.contains_pointer() {
                                self.wheel(ui, false)
                            }
                        }
                    };
                    if height<600. {
                        ScrollArea::vertical().max_height((height-48.).max(120.))
                            .auto_shrink([false,true]).show(ui, options);
                    } else {
                        options(ui);
                    }
                });
                self.mark("视图", menu.response.rect);
                if self.mode != Trash && u.add(Button::new("\u{e721}  搜索")).clicked() {
                    self.searching = !self.searching;
                    if !self.searching {
                        self.search.clear();
                        self.rebuild()
                    }
                }
                if matches!(self.work.rule["mode"].as_str(),Some("资料库"|"日期修复")) {
                    self.section_help(u);
                } else if list && !matches!(self.mode, Videos | Docs) && u.available_width() > 106. {
                    let play = u.button("\u{e768}  幻灯片").on_hover_text("播放所选照片或当前结果，跳过视频和疑似证件  ·  F5");
                    self.mark("幻灯片", play.rect);
                    if play.clicked() { self.start_slides(); }
                }
            });
        });
        u.add_space(if self.mode == Albums && !self.searching && !self.selecting {
            18.
        } else {
            12.
        });
        self.work_header(u);
        if self.searching {
            u.horizontal(|u| {
                let hint = if self.mode == People && self.person.is_empty() {
                    "搜索人物名字"
                } else {
                    "文件名、地点、日期，试试“往年今日”"
                };
                let resp = search_field(u, &mut self.search, hint, 368.);
                self.mark("筛选", resp.rect + Margin::from(u.spacing().button_padding));
                if resp.changed() {
                    self.rebuild()
                }
                if u.input(|i| i.key_pressed(Key::Escape)) {
                    self.searching = false;
                    self.search.clear();
                    self.rebuild()
                }
                if self.mode != People && u.available_width() > 195. {
                    let memory = u.selectable_label(self.search.split_whitespace().any(|s| s=="往年今日"), "往年今日");
                    self.mark("往年今日", memory.rect);
                    if memory.clicked() {
                        self.search = toggle_filter(&self.search, "往年今日");
                        self.rebuild();
                    }
                }
                if u.button("清除").clicked() {
                    self.search.clear();
                    self.rebuild();
                    resp.request_focus()
                }
            });
            if list {
                u.add_space(2.);
                let chips = u.horizontal_wrapped(|ui| {
                    let compact = ui.available_width() < 760.;
                    ui.spacing_mut().item_spacing.x = if compact { 5. } else { 7. };
                    ui.spacing_mut().button_padding = vec2(if compact { 8. } else { 11. }, 6.);
                    ui.visuals_mut().widgets.inactive.weak_bg_fill = ui.visuals().extreme_bg_color;
                    ui.visuals_mut().selection.stroke.color = accent(ui);
                    if ui.button("保存智能相册").clicked(){self.dialog("保存智能相册");}
                    for word in ["仅照片","仅视频","仅截屏","已收藏","未收藏","有地点","大文件","近7天","近30天"] {
                        if (self.mode == Videos && filter_group(word) == 1)
                            || (self.mode == Favorites && filter_group(word) == 2) { continue; }
                        let on = self.search.split_whitespace().any(|s| s == word);
                        let label = if on { RichText::new(word).color(accent(ui)) } else { RichText::new(word) };
                        let r = ui.add(toggle_button(ui, label, on)).on_hover_text(match word {
                            "大文件" => "文件大小至少 10 MB",
                            "近7天" | "近30天" => "含今天。自定日期可以输入 2025-07-01..2025-07-15",
                            "仅截屏" => "按截屏文件名和相册名识别",
                            "有地点" => "已有地点文字的项目",
                            _ => "再次点击可移除此条件",
                        });
                        if r.clicked() {
                            self.search = toggle_filter(&self.search, word);
                            self.rebuild();
                        }
                    }
                });
                self.mark("组合筛选", chips.response.rect);
            }
        }
        if self.mode == Visual {
            u.horizontal_wrapped(|ui| {
                if self.page_visible("资料库") && ui.button("图片文字").on_hover_text("识别和搜索截图、票据和文档").clicked(){self.work_open("资料库");}
                let r = search_field(ui, &mut self.visual, "例如 猫、海边、合照", 228.);
                self.mark("描述", r.rect + Margin::from(ui.spacing().button_padding));
                if (ui.button("画面搜索").clicked()
                    || r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
                    && !self.visual.trim().is_empty()
                {
                    self.post("visual", json!({"text":self.visual}))
                }
                if ui.button("清除").clicked() {
                    self.go(Visual)
                }
            });
            let v = &self.status["visual"];
            let message = st(&v["error"]);
            let progress = format!("已分析 {} / {}", n(&v["done"]), n(&v["total"]));
            let hint = if message.is_empty() {
                progress
            } else {
                format!("{progress}  ·  {message}")
            };
            u.add(Label::new(RichText::new(hint).color(muted(u))).wrap());
        }
        if self.mode != Visual && (!self.folder.is_empty() || !self.album.is_empty()) {
            u.horizontal(|ui| {
                if self.page_visible("画面搜索") && ui.button("在这里搜画面").clicked() {
                    self.mode = Visual;
                    self.rebuild()
                }
                if self.page_visible("AI 助手") && ui.button("在这里选片").clicked() {
                    self.assistant_scope(false);
                    return;
                }
                if ui.button("查看全部").clicked() {
                    self.folder.clear();
                    self.album.clear();
                    self.rebuild()
                }
            });
        }
        if self.mode == People {
            u.horizontal_wrapped(|ui| {
                if self.person.is_empty() {
                    ui.scope(|u| {
                        u.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1_f32, muted(u));
                        u.checkbox(&mut self.singles, "包含单张分组");
                    });
                    ui.label(RichText::new(format!(
                        "已分析 {} / {}",
                        n(&self.groups["done"]),
                        n(&self.groups["total"])
                    )).color(muted(ui)));
                } else if ui.button("修改名字").clicked() {
                    self.dialog("修改名字");
                    self.dialog.text = self.group().map(|v| st(&v["name"])).unwrap_or_default()
                }
                if flag(&self.groups["canUndo"]) && ui.button("撤销上次修正").clicked() {
                    self.post(
                        "person-correct",
                        json!({"revision":self.groups["revision"],"undo":true}),
                    )
                }
            });
        }
        if self.selecting {
            let t=motion::enter(u.ctx(),Id::new("selection rise"));
            let layer=u.layer_id();
            let start=(t<1.).then(||u.ctx().graphics_mut(|g|g.entry(layer).next_idx()));
            let row = u.horizontal_wrapped(|ui| {
                ui.multiply_opacity(t);
                let compact = ui.available_width() < 820.;
                ui.spacing_mut().item_spacing.x = if compact { 5. } else { 8. };
                ui.spacing_mut().button_padding = vec2(if compact { 7. } else { 12. }, 6.);
                ui.label(RichText::new(format!("已选 {} 项", self.selection.len()))
                    .font(TextStyle::Button.resolve(ui.style())).color(accent(ui)));
                if ui.button("全选").clicked() {
                    self.selection = self
                        .filtered
                        .iter()
                        .map(|&i| self.photos[i].id.clone())
                        .collect()
                }
                if ui.button("清空").clicked() {
                    self.anchor_pick = None;
                    self.selection.clear()
                }
                if !self.selection.is_empty() {
                    let free = !ui.ctx().wants_keyboard_input() && self.dialog.kind.is_empty()
                        && self.tour == 0 && !ui.ctx().memory(|m| m.any_popup_open());
                    if self.page_visible("AI 助手") && ui.button("AI 选片").clicked() {
                        self.assistant_scope(true);
                        return;
                    }
                    for label in ["加入相册","标签与备注","改日期","导出"] {
                        if ui.button(label).clicked(){self.work_open(label);}
                    }
                    let saved = self.selection.iter().all(|k| self.favorites.contains(k));
                    let star = ui.add_enabled(self.busy.is_empty(), Button::new(if saved {
                        "取消收藏"
                    } else { "收藏" })).on_hover_text("按 F 切换，混合选择会全部收藏");
                    if star.clicked() || (free && ui.input(|i| i.key_pressed(Key::F) && i.modifiers.is_none())) {
                        self.toggle_favorites(self.selection.iter().cloned().collect());
                    }
                    if self.selection.len() >= 2 {
                        let compare = ui.button("并排比较").on_hover_text("选两张或更多照片，按 C 比较");
                        self.mark("并排比较", compare.rect);
                        if compare.clicked() || (free && ui.input(|i| i.key_pressed(Key::C) && i.modifiers.is_none())) {
                            self.start_compare();
                        }
                    }
                    self.tools(ui, false)
                }
            });
            if let Some(first)=start {
                let raw=1.-(1.-t).sqrt();
                let shift=emath::TSTransform::from_translation(vec2(0.,(1.-motion::pop(raw))*12.));
                u.ctx().graphics_mut(|g|{
                    let paint=g.entry(layer);
                    paint.transform_range(first,paint.next_idx(),shift);
                });
            }
            self.mark("批量", row.response.rect);
        }
    }
    pub fn wheel(&mut self, u: &Ui, ctrl: bool) {
        if self.tour > 0 {
            return;
        }
        let dy = u.input(|i| {
            if !ctrl || i.modifiers.ctrl {
                i.raw_scroll_delta.y
            } else {
                0.
            }
        });
        if dy == 0. {
            return;
        }
        let albums = self.mode == Albums;
        let w = self.layout.width;
        let cols = self.layout.cols;
        let (gap, lo, hi) = if albums {
            (23., 125., 450.)
        } else {
            (10., 115., 320.)
        };
        if w <= 0. {
            return;
        }
        let mut v = if albums {
            self.album_width
        } else {
            self.density
        };
        loop {
            let next = (v + dy.signum() * 5.).clamp(lo, hi);
            if next == v {
                break;
            }
            v = next;
            if ((w + gap) / (v + gap)).floor().max(1.) as usize != cols {
                if albums {
                    self.album_width = v
                } else {
                    self.density = v
                };
                self.save_settings();
                break;
            }
        }
    }
    fn layout_scope(&self) -> Option<usize> {
        if self.mode != All {return None;}
        if self.work.rule["assistantIds"].is_array(){return Some(0);}
        if !self.album.is_empty() || !self.folder.is_empty() || self.work.rule["album"].is_string()
            || self.work.info["smart"].get(&self.work.scope).is_some() {Some(1)}
        else if self.work.scope.is_empty() {Some(0)} else {None}
    }
    pub(super) fn browse_anchor(&self) -> Option<(String,f32)> {
        let (j,y)=self.layout.anchor()?;
        Some((self.photos.get(*self.filtered.get(j)?)?.id.clone(),y))
    }
    pub fn arrange(&mut self, width: f32) {
        let style=self.layout_scope().map(|s| self.layouts[s]).unwrap_or_default();
        let variable=style!=mosaic::Style::Grid;
        let cols = (((width + 10.) / (self.density + 10.)).floor() as usize).max(1);
        if self.layout.cols == cols && self.layout.width == width && self.layout.style==style {
            return;
        }
        let old = self.layout.restore.take().and_then(|(id,y)|
            self.filtered.iter().position(|&i| self.photos[i].id==id).map(|j|(j,y))
        ).or_else(|| self.layout.jump.is_none().then(||self.layout.anchor()).flatten());
        let pitch = (width + 10.) / cols as f32;
        let mut lay = LayoutData {
            cols,
            width,
            cell: pitch - 10.,
            style,
            tiles: Vec::with_capacity(if variable {self.filtered.len()} else {0}),
            jump: self.layout.jump,
            ..Default::default()
        };
        let mut i = 0;
        let names = self.order() == 2;
        while i < self.filtered.len() {
            let p = &self.photos[self.filtered[i]];
            let key = if names {
                p.letter.to_string()
            } else {
                p.date.chars().take(10).collect()
            };
            let mut end = i;
            let mut places = vec![];
            while end < self.filtered.len() {
                let q = &self.photos[self.filtered[end]];
                if self.rank.is_none()
                    && if names {
                        q.letter != p.letter
                    } else {
                        !q.date.starts_with(&key)
                    }
                {
                    break;
                }
                if !q.place.is_empty() && places.len() < 2 && !places.contains(&q.place) {
                    places.push(q.place.clone())
                }
                end += 1;
            }
            if self.rank.is_none() {
                let mark = key.chars().take(7).collect::<String>();
                if lay.marks.last().is_none_or(|v| v.0 != mark) {
                    lay.marks.push((mark, lay.height))
                }
                let mut label = if names {
                    match key.as_str() {
                        "#" => "#  符号与其他".into(),
                        "汉" => "中文".into(),
                        _ => key,
                    }
                } else {
                    key
                };
                if !names && !places.is_empty() {
                    label.push_str("    ·    ");
                    label.push_str(&places.join("、"))
                }
                if !names {
                    lay.days.push(lay.rows.len());
                }
                lay.rows.push((i, end, lay.height, label));
                lay.height += 49.;
            }
            while i < end {
                let y=lay.height;
                let stop = if variable {
                    lay.band(i,end-i,|k| self.photos[self.filtered[i+k]].aspect)
                } else {
                    lay.height+=pitch;
                    (i+cols).min(end)
                };
                if let Some((j,offset))=old.filter(|&(j,_)| i<=j && j<stop) {
                    lay.jump=Some((lay.tile(j,i,y).center().y-offset).max(0.));
                }
                lay.rows.push((i,stop,y,String::new()));
                i = stop;
            }
            lay.height += 18.;
        }
        self.layout = lay;
    }
    pub(crate) fn empty_state(&mut self, ui: &mut Ui) {
        let prompt = self.mode == Visual && self.rank.is_none();
        let query = !self.search.trim().is_empty() && !prompt;
        let (icon, title, hint) = if query {
            let message = match self.mode {
                People if self.person.is_empty() => "没有找到匹配的人物",
                Albums => "没有找到匹配的相册",
                _ => "没有匹配的照片或视频",
            };
            ("\u{e721}", message, "试试更短的关键词，或减少筛选条件")
        } else {
            match self.mode {
                Visual if prompt => ("\u{e721}", "想找什么画面？", "输入画面里的内容，或试试下面的关键词"),
                Visual => ("\u{e721}", "没有找到相似画面", "试试其他关键词，或等待画面分析完成"),
                Favorites => ("\u{eb51}", "还没有收藏", "打开照片，点爱心或按 F 就能收藏"),
                Videos => ("\u{e714}", "还没有视频", "图库中的视频会在这里显示"),
                Docs => ("\u{e8d4}", "暂无疑似证件", "识别出的证件照片会在这里显示"),
                Trash => ("\u{e74d}", "回收站是空的", "移入这里的文件会保留 30 天"),
                People => ("\u{e716}", "暂无人物照片", "人物分析完成后，照片会按人物分组显示"),
                Albums => ("\u{e8f1}", "还没有相册", "图库里的照片会按所在目录分组"),
                _ => ("\u{eb9f}", "这里还没有照片或视频", "可在「相册管理」中扫描新增文件"),
            }
        };
        let space = ui.available_height();
        let show_icon = space > 204.;
        let height = 65. + if show_icon { 68. } else { 0. }
            + if prompt || query { 48. } else { 0. };
        ui.add_space(((space - height) * 0.38).max(0.));
        ui.vertical_centered(|u| {
            if show_icon {
                let (r, _) = u.allocate_exact_size(Vec2::splat(56.), Sense::hover());
                aurora::spark(u.painter(),r.right_top()+vec2(1.,6.),7.,accent(u));
                aurora::spark(u.painter(),r.left_bottom()-vec2(0.,9.),4.,accent(u).gamma_multiply(0.6));
                u.painter().circle_filled(r.center(), 28., accent(u).gamma_multiply(0.1));
                u.painter().text(r.center(), Align2::CENTER_CENTER, icon, FontId::proportional(26.), accent(u));
                u.add_space(4.);
            }
            u.label(RichText::new(title).font(heading(20.)).strong());
            u.label(RichText::new(hint).color(muted(u)));
            if query {
                u.add_space(5.);
                if u.button("清除搜索条件").clicked() {
                    self.search.clear();
                    self.rebuild();
                }
            } else if prompt {
                u.add_space(5.);
                let width = 4. * 64. + 3. * u.spacing().item_spacing.x;
                u.allocate_ui_with_layout(vec2(width, 36.), Layout::left_to_right(Align::Center), |u| {
                    for term in ["猫", "海边", "合照", "日落"] {
                        if u.add_sized([64., 36.], Button::new(term)).clicked() {
                            self.visual = term.into();
                            self.post("visual", json!({"text":term}))
                        }
                    }
                });
            }
        });
    }
    fn grid(&mut self, u: &mut Ui) {
        if self.mode == Visual && self.rank.is_none() || self.filtered.is_empty() {
            self.empty_state(u);
            return;
        }
        if self.dialog.kind.is_empty() && !u.ctx().memory(|m| m.any_popup_open()) {
            self.wheel(u, true)
        }
        let names = self.order() == 2;
        let width = u.available_width()
            - if self.rank.is_some() {
                12.
            } else if names {
                63.
            } else {
                89.
            };
        self.arrange(width);
        let h = u.available_height();
        self.layout.viewport=h;
        if let Some(id) = self.return_id.take() {
            self.return_mark = None;
            if let Some(j) = self.filtered.iter().position(|&i| self.photos[i].id == id) {
                let lay = &mut self.layout;
                if let Some(row) = lay.rows.iter().find(|r| r.3.is_empty() && r.0 <= j && j < r.1) {
                    let head = if lay.days.is_empty() { 0. } else { 49. };
                    let tile=lay.tile(j,row.0,row.2);
                    if let Some(y) = reveal_offset(tile.top(), tile.height(), lay.jump.unwrap_or(lay.top), h, head, lay.height) {
                        lay.jump = Some(y);
                    }
                    self.return_mark = Some((j, Instant::now()));
                    u.ctx().request_repaint_after(Duration::from_millis(1050));
                }
            }
        }
        let mark = self.return_mark.filter(|(_,t)| t.elapsed() < Duration::from_secs(1)).map(|(j,_)| j);
        let mut open = None;
        u.horizontal_top(|u| {
            let mut scroll = ScrollArea::vertical()
                .id_salt(("grid", self.tour > 0))
                .max_width(width + 11.)
                .auto_shrink([false, false]);
            if let Some(y) = self.layout.jump.take() {
                scroll = scroll.vertical_scroll_offset(y)
            }
            let mut pinned = None;
            let mut change_day = None;
            let out = scroll.show_viewport(u, |u, v| {
                Self::scroll_keys(u, self.tour == 0 && self.dialog.kind.is_empty());
                u.set_min_size(vec2(width, self.layout.height));
                let origin = u.min_rect().min;
                if self.can_deselect(u) && blank_clicked(u, u.clip_rect()) {
                    self.finish_selection();
                }
                let lay = &self.layout;
                let start = lay
                    .rows
                    .partition_point(|r| r.2 < v.min.y)
                    .saturating_sub(1);
                let day_controls = self.selecting && !names;
                let mut draw_title = |u: &Ui, pos: Pos2, label: &String, day: std::ops::Range<usize>, picked: &HashSet<String>| {
                    let painter = u.painter().with_clip_rect(
                        u.clip_rect()
                            .intersect(Rect::from_min_size(pos, vec2(width, 49.))),
                    );
                    let painter = if day_controls && !day.is_empty() {
                        let complete = self.filtered[day.clone()].iter().all(|&i| picked.contains(&self.photos[i].id));
                        let caption = if complete { "取消当天".to_owned() } else { format!("选这天 · {}", day.len()) };
                        let rect = Rect::from_min_size(pos + vec2(width - 116., 4.), vec2(112., 32.));
                        let resp = u.interact(rect, u.id().with(("day-group", day.start)), Sense::click())
                            .on_hover_cursor(CursorIcon::PointingHand);
                        let bg = accent(u).gamma_multiply(if resp.hovered() { 0.18 } else { 0.085 });
                        painter.rect_filled(rect, 16., bg);
                        painter.text(rect.center(), Align2::CENTER_CENTER, caption, FontId::proportional(14.), accent(u));
                        // A pushed-up sticky heading can be partly clipped at a day boundary.
                        if resp.clicked() && self.tour == 0 && self.dialog.kind.is_empty() && self.busy.is_empty() {
                            change_day = Some((day, complete));
                        }
                        let mut clip = painter.clip_rect();
                        clip.max.x = rect.left() - 8.;
                        painter.with_clip_rect(clip)
                    } else { painter };
                    let (date, place) = label.split_once("    ·    ").unwrap_or((label, ""));
                    let text = if !names && date.len() == 10 {
                        date_label(date)
                    } else {
                        date.to_owned()
                    };
                    let r = painter.text(
                        pos + vec2(1., 20.),
                        Align2::LEFT_CENTER,
                        text,
                        heading(16.),
                        if names {accent(u)} else {u.visuals().text_color()},
                    );
                    if !place.is_empty() {
                        painter.text(r.right_center() + vec2(15., 0.), Align2::LEFT_CENTER,
                            format!("\u{e707}  {place}"), FontId::proportional(14.), muted(u));
                    }
                };
                let k = lay.days.partition_point(|&idx| lay.rows[idx].2 <= v.min.y);
                let mut content_top = origin.y + v.min.y;
                if k > 0 {
                    let active = &lay.rows[lay.days[k - 1]];
                    let next = lay
                        .days
                        .get(k)
                        .map_or(f32::INFINITY, |&idx| lay.rows[idx].2);
                    let y = v.min.y.min(next - 49.);
                    pinned = Some((k - 1, y - v.min.y));
                    draw_title(u, origin + vec2(0., y), &active.3, active.0..active.1, &self.selection);
                    content_top = origin.y + y + 49.;
                }
                let mut clip = u.clip_rect();
                clip.min.y = content_top.max(clip.min.y);
                u.set_clip_rect(clip);
                for (a, b, y, label) in &lay.rows[start..] {
                    if *y > v.max.y + 80. {
                        break;
                    }
                    let pos = origin + vec2(0., *y);
                    if !label.is_empty() {
                        if names || *y > v.min.y {
                            draw_title(u, pos, label, *a..*b, &self.selection);
                        }
                        continue;
                    }
                    for j in *a..*b {
                        let p = &self.photos[self.filtered[j]];
                        let r = lay.tile(j,*a,*y).translate(origin.to_vec2());
                        if !r.intersects(clip) {
                            if lay.style!=mosaic::Style::Grid && r.intersects(clip.expand2(vec2(0.,80.))) {
                                self.images.image(self.images.resource("/thumb/",&p.id));
                            }
                            continue;
                        }
                        let response = u
                            .interact(r.intersect(clip), u.id().with(&p.id), Sense::click())
                            .on_hover_cursor(CursorIcon::PointingHand);
                        if self.dialog.kind.is_empty() && self.tour == 0 {
                            response.clone().on_hover_text(&p.name);
                        }
                        tile_thumb(u, &mut self.images, &p.id, r, None, self.fit_tiles);
                        if self.favorites.contains(&p.id) && !self.selecting {
                            let center = r.left_top() + vec2(19., 19.);
                            u.painter().circle_filled(center, 12., Color32::from_black_alpha(125));
                            u.painter().text(center, Align2::CENTER_CENTER, "\u{eb52}",
                                FontId::proportional(14.), Color32::WHITE);
                        }
                        let selected = self.selection.contains(&p.id);
                        let t =
                            u.ctx()
                                .animate_bool_with_time(response.id, response.hovered(), if self.aurora {0.23}else{0.12});
                        if t > 0. {
                            if self.aurora {
                                if response.hovered(){aurora::beam(u.painter(),r,t);}
                                u.painter().rect_stroke(r,16,Stroke::new(2.2_f32,Color32::from_rgb(128,167,255).gamma_multiply(t)),StrokeKind::Inside);
                            }else{glow(u, r, t, 16)}
                        }
                        if selected {
                            u.painter().rect_stroke(
                                r,
                                16,
                                Stroke::new(3.0_f32, if self.aurora{Color32::from_rgb(133,125,255)}else{accent(u)}),
                                StrokeKind::Inside,
                            );
                        }
                        if self.selecting {
                            let center = r.min + vec2(19., 19.);
                            u.painter().circle(
                                center,
                                11.,
                                if selected {
                                    if self.aurora {Color32::from_rgb(90,66,204)}else{Color32::from_rgb(30, 110, 103)}
                                } else {
                                    Color32::from_black_alpha(100)
                                },
                                Stroke::new(1_f32, Color32::WHITE),
                            );
                            if selected {
                                check(u.painter(), center, Color32::WHITE);
                            }
                        }
                        if p.video || names && self.rank.is_none() {
                            let mut caption = if p.video {
                                let t = p.secs;
                                let time = match t {
                                    0 => "视频".to_owned(),
                                    1..=3599 => format!("{:02}:{:02}", t / 60, t % 60),
                                    _ => format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60),
                                };
                                format!("\u{e768} {time}")
                            } else {
                                String::new()
                            };
                            let r2 = if names && self.rank.is_none() {
                                if p.video {caption.push_str("  ");}
                                Rect::from_min_max(r.left_bottom() + vec2(6., -32.), r.max - vec2(6., 6.))
                            } else {
                                let width = u.painter().layout_no_wrap(caption.clone(),
                                    FontId::proportional(12.),Color32::WHITE).size().x + 18.;
                                Rect::from_min_max(r.max - vec2(width+8., 32.), r.max - vec2(8., 8.))
                            };
                            u.painter().rect_filled(r2, 10, Color32::from_black_alpha(169));
                            if names && self.rank.is_none() {
                                let mut count = p.name.chars().count();
                                let measure = |txt: &str| {
                                    u.painter()
                                        .layout_no_wrap(
                                            txt.to_owned(),
                                            FontId::proportional(12.),
                                            Color32::WHITE,
                                        )
                                        .size()
                                        .x
                                };
                                let maxw = r.width() - 12. - measure(&caption);
                                let mut name = p.name.clone();
                                if measure(&name) > maxw {
                                    let tail = p
                                        .name
                                        .chars()
                                        .skip(count.saturating_sub(7))
                                        .collect::<String>();
                                    count =
                                        count.saturating_sub(8).min((maxw / 6.).max(0.) as usize);
                                    loop {
                                        name = format!(
                                            "{}…{}",
                                            p.name.chars().take(count).collect::<String>(),
                                            tail
                                        );
                                        if count == 0 || measure(&name) <= maxw {
                                            break;
                                        }
                                        count -= 1
                                    }
                                }
                                caption.push_str(&name);
                            }
                            u.painter()
                                .with_clip_rect(r2.intersect(u.clip_rect()))
                                .text(
                                    r2.center(),
                                    Align2::CENTER_CENTER,
                                    caption,
                                    FontId::proportional(12.),
                                    Color32::WHITE,
                                );
                        }
                        if mark == Some(j) {
                            u.painter().rect_stroke(r.shrink(1.), 12, Stroke::new(5_f32, Color32::BLACK), StrokeKind::Inside);
                            u.painter().rect_stroke(r.shrink(2.), 11, Stroke::new(3_f32, accent(u)), StrokeKind::Inside);
                        }
                        if response.clicked() || response.secondary_clicked() {
                            if response.secondary_clicked()
                                || self.selecting
                                || u.input(|i| i.modifiers.ctrl)
                            {
                                self.selecting = true;
                                let mods = u.input(|i| i.modifiers);
                                let start = self
                                    .anchor_pick
                                    .as_ref()
                                    .filter(|_| mods.shift && response.clicked())
                                    .and_then(|id| {
                                        self.filtered.iter().position(|&i| self.photos[i].id == *id)
                                    });
                                if let Some(a) = start {
                                    if !mods.ctrl {
                                        self.selection.clear()
                                    }
                                    self.selection.extend(
                                        self.filtered[a.min(j)..=a.max(j)]
                                            .iter()
                                            .map(|&i| self.photos[i].id.clone()),
                                    );
                                } else {
                                    self.anchor_pick = Some(p.id.clone());
                                    if !self.selection.remove(&p.id) {
                                        self.selection.insert(p.id.clone());
                                    }
                                }
                            } else {
                                open = Some(j)
                            }
                        }
                    }
                }
            });
            if let Some((range, remove)) = change_day {
                self.anchor_pick = None;
                for &i in &self.filtered[range] {
                    let id = &self.photos[i].id;
                    if remove { self.selection.remove(id); } else { self.selection.insert(id.clone()); }
                }
                u.ctx().request_repaint();
            }
            self.layout.pinned = pinned;
            self.layout.top = out.state.offset.y;
            if self.layout.marks.is_empty() {
                return;
            }
            let active = self
                .layout
                .marks
                .partition_point(|(_, y)| *y <= self.layout.top + 20.)
                .saturating_sub(1);
            self.mark("索引", u.available_rect_before_wrap());
            let marks = &self.layout.marks;
            u.vertical(|u| {
                if names {
                    let row = ((h - 4.) / marks.len() as f32).clamp(18., 34.);
                    u.spacing_mut().item_spacing.y = 0.;
                    ScrollArea::vertical()
                        .id_salt(("letters", self.tour > 0))
                        .max_height(h)
                        .show(u, |u| {
                            for (i, (k, y)) in marks.iter().enumerate() {
                                let (rect, b) =
                                    u.allocate_exact_size(vec2(37., row), Sense::click());
                                let b = b.on_hover_cursor(CursorIcon::PointingHand);
                                if b.hovered() {
                                    u.painter().rect_filled(
                                        rect,
                                        7,
                                        accent(u).gamma_multiply(0.13),
                                    );
                                }
                                let center = rect.center() - vec2(6., 0.);
                                u.painter().vline(
                                    rect.right() - 4.,
                                    rect.y_range(),
                                    Stroke::new(
                                        1.5_f32,
                                        u.visuals().widgets.noninteractive.bg_stroke.color,
                                    ),
                                );
                                if i == active {
                                    u.painter().rect_filled(
                                        Rect::from_center_size(
                                            pos2(rect.right() - 4., center.y),
                                            vec2(7., row.min(24.)),
                                        ),
                                        4,
                                        accent(u),
                                    );
                                }
                                u.painter().text(
                                    center,
                                    Align2::CENTER_CENTER,
                                    k,
                                    FontId::proportional(if i == active { 15. } else { 13. }),
                                    if i == active || b.hovered() {
                                        accent(u)
                                    } else {
                                        muted(u)
                                    },
                                );
                                if i == active
                                    && !u.rect_contains_pointer(u.max_rect())
                                    && !u.is_rect_visible(b.rect)
                                {
                                    b.scroll_to_me(None)
                                }
                                if b.clicked()
                                    || b.contains_pointer() && u.input(|x| x.pointer.primary_down())
                                {
                                    self.layout.jump = Some(*y);
                                    u.ctx().request_repaint();
                                }
                            }
                        });
                } else {
                    let (r, b) = u.allocate_exact_size(vec2(57., h - 8.), Sense::click_and_drag());
                    let line = r.shrink2(vec2(6., 20.));
                    let count = (marks.len() - 1).max(1) as f32;
                    u.painter().vline(
                        line.right(),
                        line.y_range(),
                        Stroke::new(2_f32, u.visuals().widgets.noninteractive.bg_stroke.color),
                    );
                    let mut last = -100.;
                    for (i, (k, _)) in marks.iter().enumerate() {
                        let y = line.top() + i as f32 / count * line.height();
                        if i > 0 && marks.len() > 12 && marks[i - 1].0.get(..4) == k.get(..4)
                            || y - last < 30.
                        {
                            continue;
                        }
                        last = y;
                        u.painter().text(
                            pos2(line.right() - 12., y),
                            Align2::RIGHT_CENTER,
                            k.chars()
                                .take(if marks.len() > 12 { 4 } else { 7 })
                                .collect::<String>(),
                            FontId::proportional(12.),
                            muted(u),
                        );
                    }
                    let y = line.top() + active as f32 / count * line.height();
                    u.painter().rect_filled(
                        Rect::from_center_size(pos2(line.right(), y), vec2(7., 23.)),
                        5,
                        accent(u),
                    );
                    if let Some(p) = b.interact_pointer_pos() {
                        let i = (((p.y - line.top()) / line.height()).clamp(0., 1.) * count).round()
                            as usize;
                        if let Some((mark, target)) = marks.get(i) {
                            self.layout.jump = Some(*target);
                            u.ctx().request_repaint();
                            u.painter().text(
                                p - vec2(18., 0.),
                                Align2::RIGHT_CENTER,
                                mark,
                                FontId::proportional(15.),
                                accent(u),
                            );
                        }
                    }
                }
            });
        });
        if let Some(i) = open {
            self.open(i, false)
        }
    }
}

#[test]
fn navigation_keeps_full_size_rows_and_fixed_footer() {
    for height in [550.,600.,660.,700.,725.,825.,900.,1080.] {
        let avail = height - if height < 660. {118.} else {126.};
        let h = nav_height(height);
        let list = nav_space(height,avail);
        assert!((35.0..=42.0).contains(&h));
        assert!(h + NAV_GAP >= 40.);
        assert!(list >= 6.*(h + NAV_GAP) + 15.);
        if height >= 825. { assert!(list >= 12.*h + 11.*NAV_GAP + 36.); }
        assert!(list + 3.*h + 4.*NAV_GAP + NAV_DIVIDER < avail);
    }
}

#[test]
fn viewer_return_preserves_visible_tiles_and_centers_distant_ones() {
    assert_eq!(reveal_offset(250.,130.,150.,600.,49.,4000.),None);
    assert_eq!(reveal_offset(2300.,151.,0.,600.,49.,4000.),Some(2051.));
    assert_eq!(reveal_offset(49.,180.,35.,600.,49.,4000.),Some(0.));
    assert_eq!(reveal_offset(3800.,180.,0.,600.,49.,4000.),Some(3400.));
}

#[test]
fn either_button_on_background_but_not_tiles_or_drags_deselects() {
    let ctx = Context::default();
    let tile = pos2(55., 55.);
    let gap = pos2(125., 55.);
    for (from, to, button, expected) in [
        (tile, tile, PointerButton::Primary, false),
        (tile, tile, PointerButton::Secondary, false),
        (gap, gap, PointerButton::Secondary, true),
        (gap, gap + vec2(0., 65.), PointerButton::Secondary, false),
        (gap, gap + vec2(0., 65.), PointerButton::Primary, false),
        (gap, gap, PointerButton::Primary, true),
    ] {
        let mut cleared = false;
        for (point, press) in [(from, None), (from, Some(true)), (to, Some(false))] {
            let mut raw = RawInput::default();
            raw.events.push(Event::PointerMoved(point));
            if let Some(pressed) = press {
                raw.events.push(Event::PointerButton { pos: point, button, pressed, modifiers: Modifiers::NONE });
            }
            let _ = ctx.run(raw, |c| {
                CentralPanel::default().show(c, |u| {
                    cleared |= blank_clicked(u, Rect::from_min_max(pos2(20., 20.), pos2(200., 200.)));
                    u.interact(Rect::from_center_size(tile, Vec2::splat(70.)), u.id().with("tile"), Sense::click());
                });
            });
        }
        assert_eq!(cleared, expected, "{from:?} -> {to:?} {button:?}");
    }
}

#[test]
fn gallery_arrows_drive_the_scroll_area_without_hover() {
    let c = Context::default();
    let mut offset = 0.;
    for frame in 0..65 {
        let mut raw = RawInput { time: Some(frame as f64 / 60.), ..Default::default() };
        if matches!(frame, 2 | 22 | 43) {
            raw.events.push(Event::Key {
                key: if frame == 2 { Key::ArrowDown } else { Key::ArrowUp },
                physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE,
            });
        }
        let _ = c.run(raw, |c| {
            CentralPanel::default().show(c, |u| {
                offset = ScrollArea::vertical().max_height(240.).show(u, |u| {
                    App::scroll_keys(u, frame != 22);
                    u.set_min_height(4000.);
                }).state.offset.y;
            });
        });
        if frame == 20 || frame == 41 { assert!(offset > 90., "frame {frame} offset {offset}"); }
    }
    assert!(offset < 1.);
}

// A horizontal row starts at button height. Reserve enough room for wrapped
// notices, but shrink to the text when it fits on a single line.
fn notice_body(u: &mut Ui, text: &str, width: f32, limit: f32) -> Rect {
    u.set_max_width(width);
    let galley = WidgetText::from(RichText::new(text).line_height(Some(22.)))
        .into_galley(u, Some(TextWrapMode::Wrap), width - 14., TextStyle::Body);
    let height = galley.size().y.min((limit / 22.).floor() * 22.);
    let out = ScrollArea::vertical()
        .id_salt(("notice", text))
        .min_scrolled_height(height)
        .max_height(height)
        .show(u, |u| u.add(Label::new(galley)));
    crate::panels::scroll_edges(u, out.inner_rect, out.state.offset.y, out.content_size.y);
    out.inner_rect
}

#[test]
fn toggle_buttons_stay_rounded_on_click_and_focus() {
    for dark in [false, true] {
        for radius in [14, 15] {
            let ctx = Context::default();
            let mut theme = if dark { Visuals::dark() } else { Visuals::light() };
            theme.widgets.inactive.corner_radius = radius.into();
            let accent = theme.hyperlink_color;
            ctx.set_visuals(theme);
            let mut selected = false;
            let mut draw = |events, focus| {
                let mut bounds = Rect::NOTHING;
                let mut active = false;
                let out = ctx.run(RawInput { events, ..Default::default() }, |c| {
                    CentralPanel::default().show(c, |u| {
                        active = selected;
                        let b = u.add_sized([90., 36.], toggle_button(u, "原图", selected));
                        bounds = b.rect;
                        if focus {
                            b.request_focus();
                        }
                        if b.clicked() {
                            selected = !selected;
                        }
                    });
                });
                let frame = out.shapes.iter().find_map(|s| match &s.shape {
                    epaint::Shape::Rect(r) if r.rect.center().distance(bounds.center()) < 1.
                        && (r.rect.width() - bounds.width()).abs() < 4. => Some(r),
                    _ => None,
                }).expect("button frame");
                assert_eq!(frame.corner_radius, CornerRadius::same(radius));
                if active {
                    assert_eq!(frame.stroke.color, accent);
                }
                (bounds.center(), active)
            };
            let (pos, on) = draw(vec![], false);
            assert!(!on);
            for expected in [true, false] {
                draw(vec![Event::PointerMoved(pos)], false);
                for pressed in [true, false] {
                    draw(vec![Event::PointerButton {
                        pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE,
                    }], false);
                }
                assert_eq!(draw(vec![Event::PointerGone], true).1, expected);
                assert_eq!(draw(vec![], false).1, expected);
            }
        }
    }
}

#[test]
fn notices_wrap_inside_a_bounded_viewport() {
    let ctx = Context::default();
    for (msg, long) in [("Saved".to_owned(), false), ("Retry the connection. ".repeat(80), true)] {
        let mut height = 0.;
        for _ in 0..3 {
            let _ = ctx.run(RawInput::default(), |c| {
                Area::new("notice-test".into())
                    .anchor(Align2::CENTER_BOTTOM, vec2(0., -42.))
                    .show(c, |u| {
                        u.horizontal(|u| {
                            u.vertical(|u| {
                                height = notice_body(u, &msg, 352., 154.).height();
                            });
                        });
                    });
            });
        }
        if long {
            assert!((150.0..=154.5).contains(&height), "long message height {height}");
        } else {
            assert!((19.0..=26.0).contains(&height), "short message height {height}");
        }
    }
}
