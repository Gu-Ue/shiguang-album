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

// egui resets padding to (2, 0) when it creates a menu, even if the
// toolbar has already set it. Apply spacing inside the popup, in every theme.
pub(crate) fn menu_body<R>(u:&mut Ui, add:impl FnOnce(&mut Ui)->R)->R {
    u.spacing_mut().button_padding=vec2(12.,8.);
    u.spacing_mut().item_spacing=vec2(8.,7.);
    u.spacing_mut().interact_size.y=35.;
    let frame=Frame::menu(u.style());
    let radius=frame.corner_radius.nw.saturating_sub(frame.stroke.width.round() as u8);
    frost::lined(u,frame.inner_margin.left as f32,radius,add)
}

pub(super) fn selection_menu_id()->Id {Id::new("photo selection actions")}

// Capture the entire outside gesture on the popup layer. Closing on release alone
// lets an underlying card handle that same click later in the frame.
fn block_behind_menu(u:&mut Ui) {
    u.memory_mut(|m|m.set_modal_layer(u.layer_id()));
    u.interact(u.ctx().screen_rect(),u.id().with("dismiss"),Sense::click_and_drag());
}

// One popup per toolbar button. A tour keeps it open under the input-blocking guide.
fn header_menu(button:&Response,teaching:bool,filter:bool,show:impl FnOnce(&mut Ui))->Option<Rect> {
    let c=&button.ctx;
    let id=button.id.with("header-menu");
    if !teaching {
        if button.clicked(){c.memory_mut(|m|m.toggle_popup(id));}
        if !c.memory(|m|m.is_popup_open(id)){return None;}
    }
    let at=button.rect;
    let right=at.center().x>c.screen_rect().center().x;
    let (pivot,mut corner)=if right {(Align2::RIGHT_TOP,at.right_bottom())}else{(Align2::LEFT_TOP,at.left_bottom())};
    if teaching && filter && !right {corner.x=corner.x.min((c.screen_rect().right()-822.).max(14.));}
    let response=Area::new(id).order(if teaching{Order::Middle}else{Order::Foreground}).fade_in(false)
        .movable(false).pivot(pivot).fixed_pos(corner+vec2(0.,5.))
        .show(c,|u|{
            if !teaching {block_behind_menu(u);}
            if u.is_sizing_pass(){c.request_discard("measure toolbar menu");}
            Frame::menu(u.style()).show(u,|u|menu_body(u,|u|{
                if teaching {u.disable();}
                show(u)
            }));
        }).response;
    if !teaching && (c.input(|i|i.key_pressed(Key::Escape)) || response.clicked_elsewhere() && !button.clicked()){
        c.memory_mut(|m|m.close_popup());
    }
    Some(response.rect)
}

fn slide_action(u:&mut Ui)->Response {
    let (r,resp)=u.allocate_exact_size(vec2(u.available_width(),38.),Sense::click());
    if resp.hovered() || resp.has_focus() {
        u.painter().rect_filled(r,11,u.visuals().widgets.hovered.weak_bg_fill);
    }
    let font=FontId::proportional(15.);
    u.painter().text(r.left_center()+vec2(12.,0.),Align2::LEFT_CENTER,"幻灯片播放",font.clone(),u.visuals().text_color());
    u.painter().text(r.right_center()-vec2(12.,0.),Align2::RIGHT_CENTER,"F5",font,muted(u));
    resp.widget_info(||WidgetInfo::labeled(WidgetType::Button,u.is_enabled(),"幻灯片播放"));
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// A whole-row switch. The compact variant can sit alongside other toolbar controls.
pub(crate) fn option_switch<'a>(on:&'a mut bool,label:&'a str,compact:bool)->impl Widget+'a {
    move |u:&mut Ui|{
        let font=FontId::proportional(if compact {14.}else{15.});
        let fg=u.visuals().text_color();
        let pad=if compact{9.}else{12.};
        let extra=32.+12.+pad*2.;
        let width=u.available_width().max(extra+20.);
        let text=u.painter().layout(label.into(),font,fg,(width-extra).max(20.));
        let w=if compact{(text.size().x+extra).min(width)}else{width};
        let (r,mut resp)=u.allocate_exact_size(vec2(w,(text.size().y+14.).max(if compact{34.}else{38.})),Sense::click());
        if resp.clicked(){*on=!*on;resp.mark_changed();}
        resp.widget_info(||WidgetInfo::selected(WidgetType::Checkbox,u.is_enabled(),*on,label));
        let p=u.painter();
        if resp.hovered()||resp.has_focus(){p.rect_filled(r,10,u.visuals().widgets.hovered.weak_bg_fill);}
        p.galley(pos2(r.left()+pad,r.center().y-text.size().y/2.),text,fg);
        switch_rail(u,r.right_center()-vec2(pad+16.,0.),resp.id,*on);
        resp.on_hover_cursor(CursorIcon::PointingHand)
    }
}
pub(crate) fn switch_rail(u:&Ui,center:Pos2,id:Id,on:bool){
    let k=motion::value(u.ctx(),id.with("switch"),on as u8 as f32,0.14);
    let fg=u.visuals().text_color();
    let rail=Rect::from_center_size(center,vec2(32.,18.));
    u.painter().rect_filled(rail,9,fg.gamma_multiply(0.18).lerp_to_gamma(accent(u),k));
    let knob=if u.visuals().dark_mode{u.visuals().window_fill}else{Color32::WHITE};
    u.painter().circle_filled(center+vec2(14.*k-7.,0.),6.2,fg.lerp_to_gamma(knob,k));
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
// Same 24-unit outlines and theme hierarchy as the phone. Only interaction
// paints a surface; the hit target stays fixed while the icon is at rest.
fn draw_header_action(u:&Ui,b:&Response,icon:&str,primary:bool) {
    let center=b.rect.center();
    let hovered=b.hovered()||b.has_focus();
    if hovered || b.is_pointer_button_down_on() {
        let strength=if b.is_pointer_button_down_on(){0.18}else{0.10};
        u.painter().circle_filled(center,17.,accent(u).gamma_multiply(strength));
    }
    let ink=if primary||hovered {accent(u)}else if frost::active(u){muted(u)}else{u.visuals().text_color()};
    let drawn=crate::icons::draw(u.painter(),center,21.,ink,icon);
    debug_assert!(drawn,"missing header icon: {icon}");
}
pub(crate) fn header_action(u:&mut Ui,icon:&str,tip:&str,primary:bool)->Response {
    let (_,b)=u.allocate_exact_size(Vec2::splat(38.),Sense::click());
    draw_header_action(u,&b,icon,primary);
    b.widget_info(||WidgetInfo::labeled(WidgetType::Button,b.enabled(),tip));
    b.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip)
}
pub(crate) fn header_tool(u:&mut Ui,name:&str,tip:&str)->Response {
    header_action(u,name,tip,false)
}
pub(crate) fn back_button(u:&mut Ui, destination:&str)->Response {
    header_tool(u,"返回",destination)
}
pub(super) fn window_buttons(u:&mut Ui,maximized:bool) {
    u.spacing_mut().item_spacing.x=0.;
    u.spacing_mut().button_padding=vec2(3.,2.);
    let mut buttons=[
        ("\u{e921}",ViewportCommand::Minimized(true),"最小化"),
        (if maximized{"\u{e923}"}else{"\u{e922}"},ViewportCommand::Maximized(!maximized),if maximized{"还原"}else{"最大化"}),
        ("\u{e8bb}",ViewportCommand::Close,"退出时光相册")
    ];
    if u.layout().main_dir==Direction::RightToLeft {buttons.reverse();}
    for (glyph,cmd,tip) in buttons {
        if u.add_sized([39.,32.],Button::new(RichText::new(glyph).size(11.)).frame(false)
            .corner_radius(9)).on_hover_text(tip).clicked(){u.ctx().send_viewport_cmd(cmd);}
    }
}
// Step to the next visible grid density, including at the slider limits.
fn wheel_size(current:f32,delta:f32,albums:bool,width:f32)->f32 {
    if delta==0. {return current;}
    let (gap,lo,hi)=if albums{(23.,125.,450.)}else{(mosaic::GAP,115.,320.)};
    let cols=|v:f32| ((width+gap)/(v+gap)).floor().max(1.);
    let mut v=current;
    loop{
        let next=(v+delta.signum()*5.).clamp(lo,hi);
        if width<=0. || next==v || cols(next)!=cols(current) {return next;}
        v=next;
    }
}
#[test]
fn wheel_zooms_even_without_a_layout_and_at_last_column() {
    assert_eq!(wheel_size(145.,1.,false,0.),150.);
    assert_eq!(wheel_size(125.,-1.,true,0.),125.);
    assert_eq!(wheel_size(315.,1.,false,240.),320.);
    assert_eq!(wheel_size(320.,1.,false,960.),320.);
    for w in [510.,915.,1240.] {
        let cols=|v:f32| ((w+mosaic::GAP)/(v+mosaic::GAP)).floor();
        let next=wheel_size(145.,1.,false,w);
        assert_eq!(cols(next),cols(145.)-1.);
        assert_eq!(cols(wheel_size(next,-1.,false,w)),cols(145.));
    }
}

fn search_field(ui: &mut Ui, value: &mut String, hint: &str, outer_width: f32) -> Response {
    ui.add(line_field(ui, value, hint, outer_width))
}
// Submit only the text field that lost focus to an unmodified Enter.
// An IME commit belongs to the editor, not the dialog's default action.
pub(crate) fn entered(r:&Response)->bool {
    r.enabled() && r.lost_focus() && r.ctx.input(|i| {
        i.modifiers.is_none() && !i.events.iter().any(|e|matches!(e,Event::Ime(_))) &&
        i.events.iter().any(|e|matches!(e,Event::Key{key:Key::Enter,pressed:true,repeat:false,modifiers,..} if modifiers.is_none()))
    })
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
    p.rect_filled(r, round, Color32::WHITE.gamma_multiply(t * 0.09));
    p.rect_stroke(
        r,
        round,
        Stroke::new(2.0_f32, accent(u).gamma_multiply(t * 0.65)),
        StrokeKind::Inside,
    );
}
pub fn muted(ui: &Ui) -> Color32 {
    if frost::active(ui){return if ui.visuals().dark_mode {Color32::from_rgb(211,210,212)}else{Color32::from_rgb(79,78,81)};}
    if ui.ctx().data(|d|d.get_temp::<bool>(Id::new("aurora-mode")).unwrap_or(false)) {
        return if ui.visuals().dark_mode {Color32::from_rgb(184,191,220)}else{Color32::from_rgb(81,91,125)};
    }
    if ui.visuals().dark_mode {
        Color32::from_rgb(179, 196, 202)
    } else {
        Color32::from_rgb(88, 106, 111)
    }
}
pub fn title(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(title).font(heading(20.)).strong());
}
// One outer contour for the texture, placeholder, privacy mask and pointer states.
pub(crate) fn thumb_radius(r:Rect,face:bool)->u8 {
    let radius=if face {32} else if r.width()>r.height()+1. {13} else {12};
    radius.min((r.size().min_elem()*0.5).floor() as u8)
}
pub fn thumb(ui: &Ui, images: &mut Images, key: &str, r: Rect, face: Option<&Value>) {
    tile_thumb(ui,images,key,r,face,0.);
}
fn tile_thumb(ui: &Ui, images: &mut Images, key: &str, r: Rect, face: Option<&Value>, fit: f32) {
    if images.masked(key) { document_mask_at(ui,r,thumb_radius(r,face.is_some()));return; }
    let p = ui.painter();
    let round = thumb_radius(r,face.is_some());
    if fit>0. {p.rect_filled(r, round, ui.visuals().faint_bg_color);}
    let path=images.resource("/thumb/",key);
    let pending=images.previews.active();
    let preview_key=pending.then(||Id::new(&path));
    let trim=if fit==0. && face.is_none() {
        images.mist.get(&path).map_or([0;4],|m|m.trim)
    }else{[0;4]};
    if let Some((id, size)) = images.image(path) {
        let r = if fit>0. {
            Rect::from_center_size(r.center(),r.size()*(1.-fit)+size * (r.size()/size).min_elem()*fit)
        } else { r };
        let [l,t,right,b]=trim.map(f32::from);
        let content=size-vec2(l+right,t+b);
        let mut crop = r.size() * (content / r.size()).min_elem();
        let mut center = vec2(l,t)+content * 0.5;
        if let Some(b) = face.filter(|b| b[2].as_f64().unwrap_or(0.)>0. && b[3].as_f64().unwrap_or(0.)>0.) {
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
        if fit>0. && fit<1. && r.size().min_elem()>36. {
            let opacity=(fit*(1.-fit)*5.).min(1.);
            for dir in [vec2(1.,1.),vec2(-1.,1.),vec2(-1.,-1.),vec2(1.,-1.)] {
                let corner=r.center()+dir*(r.size()*0.5-Vec2::splat(4.));
                let pts=[corner-vec2(dir.x*13.,0.),corner,corner-vec2(0.,dir.y*13.)];
                p.add(Shape::line(pts.to_vec(),Stroke::new(4_f32,Color32::from_black_alpha(120).gamma_multiply(opacity))));
                p.add(Shape::line(pts.to_vec(),Stroke::new(2_f32,Color32::WHITE.gamma_multiply(opacity))));
            }
        }
    } else if images.failed(&images.resource("/thumb/",key)) {
        if fit==0. {p.rect_filled(r,round,ui.visuals().faint_bg_color);}
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            "预览不可用",
            FontId::proportional(13.),
            ui.visuals().weak_text_color(),
        );
    } else {
        if fit==0. {p.rect_filled(r,round,ui.visuals().faint_bg_color);}
        let stamp=preview_key.unwrap_or_else(||Id::new(images.resource("/thumb/",key)));
        images.previews.draw(ui,r,stamp,false);
    }
}
fn return_highlight(u:&Ui,r:Rect,corner:u8) {
    // Trace the exact texture perimeter, including its anti-aliased outer edge.
    u.painter().rect_stroke(r,corner,Stroke::new(3_f32,accent(u)),StrokeKind::Middle);
}
fn count_label(u: &mut Ui, label: String) {
    let text = u.painter().layout_no_wrap(label, FontId::proportional(13.), muted(u));
    let (r, _) = u.allocate_exact_size(vec2(text.size().x + 18., 26.), Sense::hover());
    u.painter().galley(r.center() - text.size() * 0.5, text, muted(u));
}
pub(super) fn pick_rect(u:&Ui,id:Id,r:Rect,selected:bool)->Rect {
    let amount=motion::value(u.ctx(),id.with("pick inset"),selected as u8 as f32,0.155);
    r.shrink((r.size().min_elem()*0.046).min(10.)*amount)
}
fn preview_target(tile:Rect)->Rect{
    let side=38_f32.min(tile.width()*0.48).min(tile.height()*0.55);
    Rect::from_min_size(tile.right_top()-vec2(side,0.),Vec2::splat(side))
}
#[test]
fn preview_target_does_not_steal_selection() {
    for (w,h) in [(114.,72.),(180.,180.),(80.,105.)] {
        let tile=Rect::from_min_size(pos2(34.,71.),vec2(w,h));
        let hit=preview_target(tile);
        assert!(tile.contains_rect(hit) && hit.contains(tile.right_top()-vec2(16.,-16.)));
        assert!(!hit.contains(tile.center()) && !hit.contains(tile.min+Vec2::splat(19.)));
    }
}
pub(super) fn pick_mark(u:&Ui,id:Id,r:Rect,corner:u8,selected:bool,picking:bool,frost:bool,aurora:bool){
    if selected {
        u.painter().rect_stroke(
            r,
            corner,
            Stroke::new(3.0_f32, if aurora{Color32::from_rgb(133,125,255)}else{accent(u)}),
            StrokeKind::Inside,
        );
    }
    if picking {
        let active=motion::value(u.ctx(),id.with("check"),selected as u8 as f32,0.16);
        let center = r.min + Vec2::splat(if corner>20 {23.}else{19.});
        if active>0. {
            u.painter().rect_stroke(r,corner,Stroke::new(2_f32,accent(u).gamma_multiply(active)),StrokeKind::Inside);
        }
        u.painter().circle(
            center,
            11.+(active*(1.-active))*9.,
            if selected {
                if frost {Color32::from_rgb(43,42,45)}else if aurora {Color32::from_rgb(90,66,204)}else{Color32::from_rgb(30, 110, 103)}
            } else {
                Color32::from_black_alpha(100)
            },
            Stroke::new(1_f32, Color32::WHITE),
        );
        if selected {
            check(u.painter(), center, Color32::WHITE);
        }
    }
}
fn check(p: &Painter, center: Pos2, color: Color32) {
    let line = Stroke::new(1.9_f32, color);
    p.line_segment([center + vec2(-5., 0.), center + vec2(-1., 4.)], line);
    p.line_segment([center + vec2(-1., 4.), center + vec2(6., -4.)], line);
}
pub(crate) fn segments(u: &mut Ui, text: &[&str], active: usize) -> Option<usize> {
    let (r, _) = u.allocate_exact_size(vec2(u.available_width(), 42.), Sense::hover());
    let glass=frost::active(u);
    let dark=u.visuals().dark_mode;
    let track=if glass {frost::tint(dark,if dark{110}else{145})} else {u.visuals().extreme_bg_color};
    u.painter().rect_filled(r, 13, track);
    let w = (r.width() - 8.) / text.len() as f32;
    let x=motion::slide(u.ctx(),u.id().with(("segment",text)),active as f32);
    let moving=x!=active as f32;
    if active<text.len(){
        let pill=Rect::from_min_size(r.min+vec2(4.+w*x,4.),vec2(w,34.));
        let fill=if glass {if dark{Color32::WHITE.gamma_multiply(0.16)}else{Color32::WHITE.gamma_multiply(0.78)}}else{accent(u)};
        u.painter().rect_filled(pill,10,fill.gamma_multiply(if moving{0.65}else{1.}));
    }
    let mut click = None;
    for (i, t) in text.iter().enumerate() {
        let b = Rect::from_min_size(r.min + vec2(4. + w * i as f32, 4.), vec2(w, 34.));
        let resp = u
            .interact(b, u.id().with(("opt", *t)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let on = active == i;
        if !on && !moving && resp.hovered() {
            u.painter().rect_filled(b,10,if resp.is_pointer_button_down_on() {
                accent(u).gamma_multiply(0.3)
            }else{u.visuals().widgets.hovered.weak_bg_fill});
        }
        if resp.has_focus() {
            u.painter().rect_stroke(b.expand(2.),9,Stroke::new(1.5_f32,accent(u)),StrokeKind::Inside);
        }
        let fg = if on && glass {accent(u)} else if on && !moving {
            if u.visuals().dark_mode {
                u.visuals().extreme_bg_color
            } else {
                Color32::WHITE
            }
        } else {
            u.visuals().text_color()
        };
        u.painter().text(
            b.center(),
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
const NAV_RAIL: f32 = 68.;
const NAV_GAP: f32 = 5.;
const NAV_DIVIDER: f32 = 18.;

const NAV_TITLE_HEIGHT: f32 = 30.;
fn explore_height(labels:f32)->f32 {
    egui::lerp(3. ..=NAV_TITLE_HEIGHT + NAV_GAP,labels.clamp(0.,1.))
}
#[test]
fn folded_rail_releases_group_title_space() {
    assert_eq!(explore_height(0.),3.);
    assert_eq!(explore_height(0.5),19.);
    assert_eq!(explore_height(1.)-NAV_TITLE_HEIGHT/2.,NAV_TITLE_HEIGHT/2.+NAV_GAP);
}
fn nav_height(height: f32) -> f32 {
    // Short windows scroll instead of compressing the navigation rows.
    ((height - 222.) / 13. - NAV_GAP).clamp(35., 42.)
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
    if !scrollable {
        return;
    }
    let mut state = list.state;
    let down = state.offset.y < max - 1.;
    let response = response.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(
        if down { "向下滚动侧栏，也可使用鼠标滚轮" } else { "回到侧栏顶部" }
    );
    let paint = ui.painter();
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
    nav_row(aurora, ui, s, active, None)
}
// Reference 07: a single moving surface behind the labels. Position is
// local to the scrolling content. Hit targets never move with the paint.
#[derive(Clone,Copy)]
struct Glide {
    from:f32, to:f32, start:f64, duration:f32,
}
impl Glide {
    fn at(self,now:f64)->f32 {
        let t=((now-self.start) as f32/self.duration).clamp(0.,1.);
        lerp(self.from..=self.to,t*t*(3.-2.*t))
    }
    fn retarget(self,now:f64,to:f32)->Self{
        let from=self.at(now);
        Self{from,to,start:now,duration:(0.215+(from-to).abs()*0.00035).min(0.370)}
    }
}
// One clock for the panel, its labels and the space occupied by section titles.
// A reversal starts at the last painted position, not a projected extra frame.
fn sidebar_width(c:&Context, key:Id, target:f32, drag:Option<f32>, span:f32)->(f32,bool) {
    let now=c.input(|i|i.time);
    let pass=c.cumulative_pass_nr();
    let (width,moved)=c.data_mut(|d|{
        let old=d.get_temp::<(u64, Glide, f32)>(key).filter(|(last, ..)|*last+1>=pass);
        let (slide,width)=match (drag,old) {
            (None,Some((_,slide,_))) if slide.to==target => (slide,if slide.from==target{target}else{slide.at(now)}),
            (None,Some((_,_,x))) if x!=target && motion::enabled()=>{
                let duration=0.24*((x-target).abs()/span).sqrt().clamp(0.4,1.);
                (Glide{from:x,to:target,start:now,duration},x)
            }
            _=>{
                let x=drag.unwrap_or(target);
                (Glide{from:x,to:x,start:now,duration:0.24},x)
            }
        };
        d.insert_temp(key,(pass,slide,width));
        (width,old.is_some_and(|(_,_,last)|last!=width))
    });
    if drag.is_none() && width!=target { c.request_repaint(); }
    // The final frame can still have moved since the last row measurement.
    (width,moved || drag.is_some() || width!=target)
}
// A click follows the rail clock. A manually held divider can stop anywhere:
// finish the short dissolve independently so no stacked images remain at rest.
fn photo_mix(c:&Context, progress:f32)->f32 {
    let key=Id::new("sidebar drag");
    let id=key.with("photo blend");
    let pass=c.cumulative_pass_nr();
    let manual=c.data_mut(|d|{
        let held=d.get_temp::<(f32,f32)>(key).is_some();
        let settling=d.get_temp::<u64>(id).is_some_and(|n|n+1>=pass);
        if held || settling {d.insert_temp(id,pass);}
        held || settling
    });
    if manual {
        motion::value(c,id.with("opacity"),(progress>=0.5) as u8 as f32,0.095)
    } else {progress}
}
fn rail_text(width:f32)->f32 {
    let t=((width-98.)/66.).clamp(0.,1.);
    t*t*(3.-2.*t)
}
fn rail_icon(row:Rect)->Pos2 {
    // The folded rail is 68 points with 11 points of padding on either side.
    row.left_center()+vec2(NAV_RAIL*0.5-11.,0.)
}

// Only a press which started on a visible navigation row can scrub.
// Direct clicks use the original egui click response and Glide animation.
#[derive(Clone,Copy,Default)]
struct NavPress {
    origin: Pos2,
    time: f64,
    last: u64,
    dragging: bool,
    cancelled: bool,
}
#[derive(Clone,Copy,Default)]
struct NavDrag {
    cursor: Option<Pos2>,
    release: bool,
    suppress_click: bool,
}
impl NavDrag {
    fn begin(ui:&Ui, enabled:bool) -> Self {
        let c=ui.ctx();
        let pass=c.cumulative_pass_nr();
        let key=Id::new("sidebar primary press");
        let prior=c.data_mut(|d|d.remove_temp::<NavPress>(key));
        let Some(mut p)=prior.filter(|p|p.last+1>=pass) else{return Self::default()};
        let (now,pos,down,up,cancel)=c.input(|i|(
            i.time,i.pointer.interact_pos(),i.pointer.primary_down(),i.pointer.primary_released(),
            i.key_pressed(Key::Escape)||i.events.iter().any(|e|matches!(e,Event::WindowFocused(false)))
        ));
        p.cancelled|=cancel||!enabled;
        p.dragging|=now-p.time>=0.18 || pos.is_some_and(|v|v.distance(p.origin)>6.);
        if down && !up {
            p.last=pass;
            c.data_mut(|d|d.insert_temp(key,p));
            if !p.dragging && !p.cancelled {
                c.request_repaint_after(Duration::from_secs_f64((p.time+0.18-now).max(0.)));
            }
        }
        let cursor=pos.filter(|_|p.dragging && !p.cancelled && (down||up));
        if up && p.dragging {c.request_repaint();}
        Self{cursor,release:up,suppress_click:p.cancelled||p.dragging}
    }
    fn activate(&self,ui:&Ui,r:&Response)->bool {
        if rail_visibility(r.rect,ui.clip_rect())==0. {return false;}
        let c=ui.ctx();
        if r.is_pointer_button_down_on() && c.input(|i|i.pointer.primary_pressed()){
            if let Some(origin)=c.input(|i|i.pointer.press_origin()){
                let p=NavPress{origin,time:c.input(|i|i.time),last:c.cumulative_pass_nr(),dragging:false,cancelled:false};
                c.data_mut(|d|d.insert_temp(Id::new("sidebar primary press"),p));
                c.request_repaint_after(Duration::from_millis(180));
            }
        }
        if !self.suppress_click {return r.clicked()}
        self.release && self.cursor.is_some_and(|p|r.rect.intersect(ui.clip_rect()).contains(p))
    }
    fn paint(&self,u:&Ui){
        let Some(pos)=self.cursor else{return};
        let height=nav_height(u.ctx().screen_rect().height());
        let b=u.max_rect();
        let y=pos.y.clamp(u.cursor().top()+height/2.,(b.bottom()-height/2.).max(u.cursor().top()+height/2.));
        let r=Rect::from_center_size(pos2(b.center().x,y),vec2(b.width()+5.,height+5.));
        let p=u.painter();
        let dark=u.visuals().dark_mode;
        for (spread,alpha) in [(5.,7),(2.,14)] {
            p.rect_filled(r.expand(spread).translate(vec2(0.,3.)),22,Color32::from_black_alpha(alpha));
        }
        p.rect_filled(r,20,accent(u).gamma_multiply(if dark{0.27}else{0.16}));
        p.rect_filled(r.shrink(1.),19,Color32::WHITE.gamma_multiply(if dark{0.095}else{0.42}));
        p.rect_stroke(r,20,Stroke::new(1.2_f32,Color32::WHITE.gamma_multiply(if dark{0.52}else{0.94})),StrokeKind::Inside);
    }
}
fn begin_navigation(ui:&Ui,target:Option<&str>,drag:NavDrag,folding:bool){
    let id=ui.id().with("nav track");
    let ctx=ui.ctx();
    let pass=ctx.cumulative_pass_nr();
    let now=ctx.input(|i|i.time);
    if let Some(pos)=drag.cursor {
        let y=pos.y-ui.max_rect().top()-nav_height(ctx.screen_rect().height())/2.;
        ctx.data_mut(|d|{
            d.insert_temp(id.with("current"),y);
            d.insert_temp(id,(pass,Glide{from:y,to:y,start:now,duration:0.2}));
        });
        return;
    }
    // Row positions from the previous frame are stale while the section folds.
    // Paint selection with its row instead of chasing it with another glide.
    if folding {
        ctx.data_mut(|d|{
            d.remove::<(u64,Glide)>(id);
            d.remove::<f32>(id.with("current"));
        });
        return;
    }
    let to=target.and_then(|label|ctx.data(|d|d.get_temp::<f32>(id.with(label))));
    let moving=ctx.data_mut(|d|{
        let prev=d.get_temp::<(u64,Glide)>(id);
        d.remove::<f32>(id.with("current"));
        let Some(to)=to else{d.remove::<(u64,Glide)>(id);return None};
        let mut slide=prev.filter(|(last,_)|*last+1>=pass).map(|(_,v)|v)
            .unwrap_or(Glide{from:to,to,start:now,duration:0.2});
        if (slide.to-to).abs()>0.5 {
            slide=slide.retarget(now,to);
            if !motion::enabled(){slide.from=to;}
        }
        let y=slide.at(now);
        d.insert_temp(id,(pass,slide));
        if (y-to).abs()<0.35 {return None}
        d.insert_temp(id.with("current"),y);
        Some(y)
    });
    if let Some(y)=moving{
        let r=Rect::from_min_size(ui.max_rect().min+vec2(0.,y),vec2(ui.available_width(),nav_height(ctx.screen_rect().height())));
        let p=ui.painter();
        let dark=ui.visuals().dark_mode;
        let ink=accent(ui);
        p.rect_filled(r.translate(vec2(0.,3.)),19,Color32::from_black_alpha(if dark{22}else{9}));
        p.rect_filled(r,19,ink.gamma_multiply(if dark{0.24}else{0.14}));
        p.rect_filled(r.shrink(1.),18,Color32::WHITE.gamma_multiply(if dark{0.06}else{0.22}));
        p.rect_stroke(r,19,Stroke::new(1_f32,Color32::WHITE.gamma_multiply(if dark{0.36}else{0.74})),StrokeKind::Inside);
        ctx.request_repaint();
    }
}
#[test]
fn sidebar_pointer_scrubs_only_after_press_and_commits_on_release(){
    let ctx=Context::default();
    let mut rows=[Rect::NOTHING;3];
    let mut draw=|t:f64,slot:usize,down:Option<bool>,esc:bool|{
        let pos=if slot<3{rows[slot].center()}else{pos2(455.,222.)};
        let mut events=vec![Event::PointerMoved(pos)];
        if let Some(pressed)=down {
            events.push(Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE});
        }
        if esc {events.push(Event::Key{key:Key::Escape,physical_key:None,pressed:true,repeat:false,modifiers:Modifiers::NONE});}
        let mut out=(false,None);
        let _=ctx.run(RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(500.,500.))),time:Some(t),events,..Default::default()},|c|{
            SidePanel::left("test").exact_width(180.).show(c,|u|{
                let gesture=NavDrag::begin(u,true);
                out.0=gesture.cursor.is_some();
                gesture.paint(u);
                ScrollArea::vertical().show(u,|ui|{
                    for (i,label) in ["A","B","C"].iter().enumerate(){
                        let r=nav_row(false,ui,label,false,None);
                        rows[i]=r.rect;
                        if gesture.activate(ui,&r){assert!(out.1.is_none());out.1=Some(i);}
                    }
                });
            });
        });
        out
    };
    draw(0.,3,None,false);
    draw(0.05,0,None,false);
    assert_eq!(draw(0.1,0,Some(true),false),(false,None));
    assert_eq!(draw(0.36,0,None,false),(true,None));
    assert_eq!(draw(0.4,1,None,false),(true,None));
    assert_eq!(draw(0.45,2,None,false),(true,None));
    assert_eq!(draw(0.5,2,Some(false),false),(true,Some(2)));
    assert_eq!(draw(0.55,2,None,false),(false,None));
    draw(0.6,2,Some(true),false);
    assert_eq!(draw(0.65,2,Some(false),false),(false,Some(2)));
    draw(0.7,2,Some(true),false);
    assert_eq!(draw(0.75,1,None,false),(true,None));
    assert_eq!(draw(0.8,3,Some(false),false).1,None);
    draw(0.9,0,Some(true),false);
    assert_eq!(draw(1.1,2,None,true),(false,None));
    assert_eq!(draw(1.15,2,Some(false),false),(false,None));
    draw(1.2,3,Some(true),false);
    assert_eq!(draw(1.5,1,None,false),(false,None));
    assert_eq!(draw(1.55,1,Some(false),false),(false,None));
}
#[test]
fn navigation_follows_crossed_rows_and_reverses_without_jump(){
    let idle=Glide{from:0.,to:0.,start:0.,duration:0.2};
    let leg=idle.retarget(1.,360.);
    let middle=1.+leg.duration as f64/2.;
    assert!((leg.at(middle)-180.).abs()<0.01);
    let back=leg.retarget(middle,0.);
    assert_eq!(leg.at(middle),back.at(middle));
    assert_eq!(back.at(2.),0.);
    assert_eq!(leg.at(2.),360.);
}
// Fade the entire row at the scrolling edge before the outline itself gets cut.
fn rail_visibility(row:Rect,clip:Rect)->f32 {
    let room=(row.bottom().min(clip.bottom())-row.top().max(clip.top())).max(0.);
    ((room-row.height()*0.5-10.)/6.).clamp(0.,1.)
}
#[test]
fn clipped_rail_glyphs_do_not_leave_strokes(){
    let row=Rect::from_min_size(Pos2::ZERO,vec2(190.,36.));
    assert_eq!(rail_visibility(row,row),1.);
    for n in [-1.,1.] {
        assert_eq!(rail_visibility(row,row.translate(vec2(0.,n*12.))),0.);
        assert!((0.1..0.9).contains(&rail_visibility(row,row.translate(vec2(0.,n*5.)))));
    }
}
fn folder_rows(
    ui: &mut Ui, aurora: bool, tree: &FolderTree, parent: &str, selected: &str,
    depth: usize, picked: &mut Option<String>,
) {
    let Some(children) = tree.get(parent) else { return };
    for (path, count) in children {
        let key = Id::new(("sidebar folder", path));
        let mut open = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
        let branch = tree.contains_key(path);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.;
            ui.add_space((depth.min(4) as f32 * 12.).min((ui.available_width() - 128.).max(0.)));
            if branch {
                let arrow = crate::icons::button(
                    ui, if open { "向下" } else { "向右" },
                    if open { "收起子目录" } else { "展开子目录" },
                    vec2(24., nav_height(ui.ctx().screen_rect().height())), 16., muted(ui),
                );
                if arrow.clicked() {
                    open = !open;
                    ui.data_mut(|d| d.insert_temp(key, open));
                }
            } else {
                ui.add_space(24.);
            }
            let row = nav_row(aurora, ui, path, selected == path, Some(*count));
            if row.clicked() { *picked = Some(path.clone()); }
        });
        if branch && open {
            folder_rows(ui, aurora, tree, path, selected, depth + 1, picked);
        }
    }
}

fn nav_row(aurora: bool, ui: &mut Ui, label: &str, active: bool, count: Option<usize>) -> Response {
    let height = nav_height(ui.ctx().screen_rect().height());
    let sense=if count.is_some(){Sense::click()}else{Sense::click_and_drag()};
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), sense);
    let mut painter=ui.painter().clone();
    if resp.has_focus() && !ui.clip_rect().contains_rect(r) {
        resp.scroll_to_me(Some(Align::Center));
    }
    let visibility=rail_visibility(r,ui.clip_rect());
    painter.multiply_opacity(visibility);
    let p=&painter;
    let id=ui.id().with("nav track");
    let top=r.top()-ui.max_rect().top();
    let scrub=ui.ctx().data(|d|d.get_temp::<Pos2>(Id::new("sidebar lens")));
    let pos=if count.is_none() {ui.ctx().data_mut(|d|{
        d.insert_temp(id.with(label),top);
        d.get_temp::<f32>(id.with("current"))
    })}else{None};
    if visibility==0. {return resp;}
    let k=pos.map_or(if active{1.}else{0.},|y|(1.-(top-y).abs()/(height+NAV_GAP)).max(0.));
    let selected=if aurora && pos.is_none(){
        if ui.visuals().dark_mode {Color32::WHITE} else {Color32::from_rgb(45,40,112)}
    }else{accent(ui)};
    let lit=scrub.map_or(k>0.50,|v|r.contains(v));
    let color=if lit{if scrub.is_some(){accent(ui)}else{selected}}else{ui.visuals().text_color()};
    if pos.is_none() && scrub.is_none(){
    if active && frost::active(ui) {
        let dark=ui.visuals().dark_mode;
        // The selected surface picks up the colour of the frosted sidebar.
        // Accent colour belongs to the glyph and label, never the button fill.
        p.rect_filled(r.translate(vec2(0.,2.)),13,Color32::from_black_alpha(if dark{14}else{6}));
        p.rect_filled(r,13,Color32::WHITE.gamma_multiply(if dark{0.145}else{0.50}));
        p.rect_stroke(r,13,Stroke::new(1_f32,Color32::WHITE.gamma_multiply(if dark{0.042}else{0.36})),StrokeKind::Inside);
    }else if active && aurora {
        let palette=if ui.visuals().dark_mode {
            [Color32::from_rgb(26,96,145),Color32::from_rgb(72,70,169),Color32::from_rgb(117,63,173)]
        }else{
            [Color32::from_rgb(165,230,252),Color32::from_rgb(186,203,255),Color32::from_rgb(227,194,255)]
        };
        aurora::capsule(p,r,palette);
        p.rect_stroke(r,16,Stroke::new(1_f32,Color32::from_rgb(118,126,208)),StrokeKind::Inside);
        if count.is_none() && r.width()>154. {
            let fade=((r.width()-154.)/22.).min(1.);
            aurora::spark(p,r.right_center()-vec2(15.,0.),5.,color.gamma_multiply(0.86*fade));
        }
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
            let left = r.left() + 6.;
            let mut job = egui::text::LayoutJob::simple_singleline(
                label.rsplit('/').next().unwrap_or(label).to_owned(),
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
    let depth=scrub.map_or(0.,|p|(1.-(p.y-r.center().y).abs()/(height+NAV_GAP)).clamp(0.,1.));
    let depth=if scrub.is_some()&&motion::enabled(){depth*depth*(3.-2.*depth)}else{0.};
    let shift=depth*1.38;
    let reveal=rail_text(r.width()+22.);
    let r=r.translate(vec2(6.*shift*reveal,0.));
    let center=rail_icon(r);
    crate::icons::draw(&text,center,21.-1.5*depth,color,label);
    if reveal<=0. {
        return resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(label);
    }
    let font=if active { heading(15.-depth) } else { FontId::proportional(15.-depth) };
    let galley=text.layout_no_wrap(label.to_owned(),font,color);
    let pos=r.left_center()+vec2(46.,-galley.size().y*0.5);
    // Do not expose half a glyph when the user pauses a drag mid-label.
    let room=text.clip_rect().right()-pos.x-galley.size().x;
    let fade_span=(100.-galley.size().x).clamp(7.,32.);
    let reveal=reveal.min((room/fade_span).clamp(0.,1.));
    if reveal>0. {
        let mut text=text;
        text.multiply_opacity(reveal);
        text.galley(pos,galley,color);
    }
    if reveal<1. {resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(label)}else{resp.on_hover_cursor(CursorIcon::PointingHand)}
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
        if !enabled || keyboard_owned(c) || c.memory(|m| m.any_popup_open()) { return; }
        let page=(u.clip_rect().height()-49.).max(108.);
        let dy = c.input_mut(|i| {
            if !i.modifiers.is_none() { return 0.; }
            if i.consume_key(Modifiers::NONE, Key::ArrowDown) { -108. }
            else if i.consume_key(Modifiers::NONE, Key::ArrowUp) { 108. }
            else if i.consume_key(Modifiers::NONE, Key::PageDown) { -page }
            else if i.consume_key(Modifiers::NONE, Key::PageUp) { page }
            else { 0. }
        });
        if dy != 0. { u.scroll_with_delta(vec2(0., dy)); }
    }

    fn desktop_keys(&mut self,c:&Context) {
        if !self.ready || self.enhance.is_some() || self.tour!=0 || !self.dialog.kind.is_empty() || !self.busy.is_empty()
            || self.movie_full || self.sample || self.slides.is_some() || self.compare.is_some()
            || self.mode==Assistant || keyboard_owned(c) || c.memory(|m|m.any_popup_open()) { return; }
        let key=|k| shortcut(c,k,Modifiers::NONE);
        if self.mode==People && self.people_log && self.view.is_none() && key(Key::Escape) {
            c.input_mut(|i|i.consume_key(Modifiers::NONE,Key::Escape));
            self.people_log=false;c.request_repaint();return;
        }
        let ctrl=|k| shortcut(c,k,Modifiers::CTRL);
        let viewing=self.view.is_some();
        let list=self.photo_list();
        if !viewing {
            if self.similar_source.is_some() && !self.selecting && !self.searching && key(Key::Escape) {
                c.input_mut(|i|i.consume_key(Modifiers::NONE,Key::Escape));
                self.nav.return_source=true;
                return;
            }
            if key(Key::F1) { self.begin_guide(); return; }
            if ctrl(Key::F) && self.mode!=Trash && !self.work.grouped() {
                motion::key_hint(c,"Ctrl + F");self.focus_search(c);
                return;
            }
            if ctrl(Key::N) && self.page_visible("我的相册") { self.work_open("新建相册"); return; }
            if self.mode==Trash {
                if ctrl(Key::A) && !arr(&self.trash).is_empty(){self.trash_select_all();}
                if key(Key::Escape){self.finish_selection();}
                return;
            }
            if self.mode==Albums && self.selecting && key(Key::Escape) {
                c.input_mut(|i|i.consume_key(Modifiers::NONE,Key::Escape));
                self.finish_selection();
                return;
            }
            if !list { self.collection_keys(c);return; }
            if key(Key::F5) { self.start_slides(); return; }
            if ctrl(Key::A) && !self.filtered.is_empty() { motion::key_hint(c,"Ctrl + A");self.select_filtered(); return; }
            if self.selecting && key(Key::Escape) {
                c.input_mut(|i|i.consume_key(Modifiers::NONE,Key::Escape));
                motion::key_hint(c,"Esc");self.finish_selection();
                return;
            }
            if key(Key::Enter) && self.selection.len()==1 {
                if let Some(j)=self.filtered.iter().position(|&i|self.selection.contains(&self.photos[i].id)) {
                    self.open(j,true);
                }
                return;
            }
        }
        if key(Key::F2) {
            if viewing || self.selection.len()==1 { motion::key_hint(c,"F2");self.details=false; self.dialog("重命名"); }
            else if self.selection.is_empty() && self.mode==People && !self.person.is_empty() {
                motion::key_hint(c,"F2");self.rename_person();
            } else if self.selection.is_empty() && self.scope_album().is_some(){ motion::key_hint(c,"F2");self.rename_scope(); } else { self.say("请先选中一项再重命名"); }
        } else if key(Key::Delete) && (viewing || !self.selection.is_empty()) {
            self.details=false;
            self.dialog(if self.person.is_empty() {"移入回收站"}else{"移出人物"});
        } else if viewing && ctrl(Key::I) { self.details=self.clean_view || !self.details; self.clean_view=false; }
    }
    fn select_filtered(&mut self) {
        self.anchor_pick=None;
        self.selecting=true;
        self.selection=self.filtered.iter().map(|&i|self.photos[i].id.clone()).collect();
    }
    fn rename_person(&mut self) {
        self.rename_group(&self.person.clone());
    }
    pub fn draw(&mut self, c: &Context) {
        self.images.previews.tick(c.cumulative_pass_nr());
        self.focus_rect = None;
        let dark = c.style().visuals.dark_mode;
        let mode=motion::value(c,Id::new("theme light"),dark as u8 as f32,0.25);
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
        let change=(mode-dark as u8 as f32).abs();
        let from=if dark{Color32::WHITE}else{Color32::BLACK};
        let panel=panel.lerp_to_gamma(from,change*0.22);
        let bg=bg.lerp_to_gamma(from,change*0.28);
        motion::sky(c,dark,mode);
        if self.frost { frost::backdrop(c,dark); }
        else { c.layer_painter(LayerId::background()).rect_filled(c.screen_rect(),0,bg); }
        if self.movie_full {
            if self.movie.is_some() && self.view.is_some() {
                self.viewer(c);
                return;
            }
            self.movie_full = false;
            viewer::set_movie_fullscreen(c,false);
        }
        let maxim = c.input(|i| i.viewport().maximized.unwrap_or(false));
        if self.view.is_none() || self.enhance.is_some() && self.view.and_then(|j|self.filtered.get(j)).is_none_or(|&i|!self.images.enhanced.contains_key(&self.photos[i].id)) {
        TopBottomPanel::top("window")
            .show_separator_line(false)
            .exact_height(if c.screen_rect().height()>660. {46.}else{38.})
            .frame(Frame::new())
            .show(c, |ui| {
                toolbar(ui, |u| {
                    let (r, res) = u.allocate_exact_size(
                        vec2(u.available_width() - 128., 34.),
                        Sense::click_and_drag(),
                    );
                    if self.ready || self.opening.is_none() {
                        let icon =
                            Rect::from_center_size(r.left_center() + vec2(33., 5.), Vec2::splat(21.));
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
                            r.left_center() + vec2(54., 5.),
                            Align2::LEFT_CENTER,
                            "时光相册", heading(16.), u.visuals().text_color(),
                        );
                        if self.view.is_none() && self.slides.is_none() && self.tour==0 {
                            let toggle=u.interact(icon.expand(6.),Id::new("toggle sidebar"),Sense::click())
                                .on_hover_cursor(CursorIcon::PointingHand)
                                .on_hover_text(if self.collapsed {"展开侧栏"} else {"收起侧栏"});
                            if toggle.clicked(){self.collapsed=!self.collapsed;self.save_settings();}
                        }
                    }
                    if res.double_clicked() {
                        c.send_viewport_cmd(ViewportCommand::Maximized(!maxim))
                    } else if res.drag_started() {
                        c.send_viewport_cmd(ViewportCommand::StartDrag)
                    }
                    window_buttons(u,maxim);
                });
            });
        }
        if self.opening(c, bg, dark) { return; }
        // An interrupted hold owns this press until release. Otherwise the
        // same press can immediately lift the tile again or toggle selection.
        let (pressed,down,released,focused)=c.input(|i|(
            i.pointer.primary_pressed(),i.pointer.primary_down(),i.pointer.primary_released(),i.focused
        ));
        if pressed || !down && !released {self.flights.cancelled_hold=false;}
        if self.flights.lift.is_some() && (down || released) &&
            (!focused || c.input_mut(|i|i.consume_key(Modifiers::NONE,Key::Escape))) {
            self.flights.lift=None;
            self.flights.cancelled_hold=true;
        }
        self.desktop_keys(c);
        if self.slides.is_some() {
            self.slides_view(c)
        } else if self.compare.is_some() {
            self.compare_view(c)
        } else if self.view.is_some() {
            self.viewer(c)
        } else {
            let top_padding = if c.screen_rect().height() > 660. { 21 } else { 15 };
            // Same shell, scroll state, and hit targets at every width. Reference #08:
            // 18 px inset + 68..216 px glass + 33 px to the content.
            let roomy=c.screen_rect().width()>1100.;
            let inset=if roomy {18}else{10};
            let wide=if roomy {216.}else{168.};
            let rail=Id::new("sidebar drag");
            let shown=!self.collapsed || self.tour>0;
            let target=if shown{wide}else{NAV_RAIL};
            let handle_enabled=self.tour==0 && self.dialog.kind.is_empty();
            let grab=c.data(|d|d.get_temp::<(f32,f32)>(rail));
            if !handle_enabled && grab.is_some() { c.data_mut(|d|d.remove::<(f32,f32)>(rail)); }
            // Read the pointer before layout, including the last move on release.
            let drag=grab.filter(|_|handle_enabled).map(|(offset,last)|{
                c.input(|i|i.pointer.interact_pos().map_or(last,|at|at.x+offset)).clamp(NAV_RAIL,wide)
            });
            let (width,folding)=sidebar_width(c,rail.with("size"),target,drag,wide-NAV_RAIL);
            let width=width.clamp(NAV_RAIL,wide);
            let progress=(width-NAV_RAIL)/(wide-NAV_RAIL);
            let labels=rail_text(width);
            let footprint=inset as f32+width+3.;
            self.flow.resizing(folding);
            let panel_out=SidePanel::left("side")
                    .show_separator_line(false)
                    .exact_width(footprint)
                    .resizable(false)
                    .frame(Frame::new().inner_margin(Margin {
                        top: if c.screen_rect().height() < 600. { 12 } else { top_padding },
                        left:inset+11,right:14,bottom:30
                    }))
                    .show(c, |u| {
                        let r=u.max_rect().expand2(vec2(11.,10.));
                        for i in 1..=5 {
                            u.painter().rect_filled(r.translate(vec2(0.,2.)).expand(i as f32),23+i,Color32::from_black_alpha(if dark{4}else{2}));
                        }
                        if self.frost {
                            frost::panel(u,r,23,if dark{110}else{185});
                        } else {
                            u.painter().rect_filled(r,23,panel);
                            if self.aurora {aurora::sidebar(u,panel);}
                            u.painter().rect_stroke(r,23,Stroke::new(1_f32,if dark{Color32::from_white_alpha(22)}else{Color32::from_black_alpha(14)}),StrokeKind::Inside);
                        }
                        u.spacing_mut().item_spacing.y = NAV_GAP;
                        u.spacing_mut().scroll = egui::style::ScrollStyle {
                            bar_width: 7.,
                            floating_width: 3.,
                            floating_allocated_width: 0.,
                            dormant_handle_opacity: 0.0,
                            active_handle_opacity: 0.58,
                            ..egui::style::ScrollStyle::floating()
                        };
                        let (header,_)=u.allocate_exact_size(vec2(u.available_width(),NAV_TITLE_HEIGHT),Sense::hover());
                        if labels>0. {
                            u.painter().with_clip_rect(header).text(header.left_center()+vec2(12.,0.),Align2::LEFT_CENTER,
                                "资料库",FontId::proportional(13.),muted(u).gamma_multiply(labels));
                        }
                        let gear=Rect::from_center_size(pos2(header.right()-18.-(1.-labels)*5.,header.center().y),vec2(34.,30.));
                        let settings=u.interact(gear,u.id().with("page visibility"),Sense::click())
                            .on_hover_cursor(CursorIcon::PointingHand).on_hover_text("页面显示");
                        if settings.hovered(){u.painter().rect_filled(gear,12,if self.frost {u.visuals().widgets.hovered.weak_bg_fill}else{accent(u).gamma_multiply(0.12)});}
                        crate::icons::draw(u.painter(),gear.center(),18.,muted(u),"筛选");
                        if settings.clicked(){self.dialog("页面显示");}
                        let extra=["连接手机","使用教程"].iter().filter(|label|!self.page_visible(label)).count();
                        let h=nav_space(c.screen_rect().height(),u.available_height())
                            +extra as f32*(nav_height(c.screen_rect().height())+NAV_GAP);
                        let gesture=NavDrag::begin(u,self.tour==0 && self.dialog.kind.is_empty());
                        u.ctx().data_mut(|d|{
                            let key=Id::new("sidebar lens");
                            if let Some(pos)=gesture.cursor{d.insert_temp(key,pos)}else{d.remove::<Pos2>(key)}
                        });
                        gesture.paint(u);
                        let list=ScrollArea::vertical()
                            .id_salt(("navigation", self.tour > 0))
                            .min_scrolled_height(1.)
                            .max_height(h)
                            .auto_shrink([false, false])
                            .show(u, |ui| {
                                let target=if !self.work.scope.is_empty(){Some(self.work.scope.as_str())}
                                else if !self.album.is_empty(){Some("我的相册")}
                                else if !self.folder.is_empty(){None}
                                else{NAV.iter().find(|(m,_)|*m==self.mode).map(|(_,s)|*s)};
                                begin_navigation(ui,target.filter(|name|self.page_visible(name)),gesture,folding);
                                let mut first_explore=true;
                                let mut explore_header=|ui:&mut Ui|{
                                    if !first_explore {return;}
                                    first_explore=false;
                                    // The title occupies only the space it uses while the rail folds.
                                    let height=explore_height(progress);
                                    let top=ui.next_widget_position();
                                    if labels>0. {
                                        let box_=Rect::from_min_size(top,vec2(ui.available_width(),height-NAV_GAP*progress));
                                        ui.painter().with_clip_rect(box_).text(box_.left_center()+vec2(12.,0.),
                                            Align2::LEFT_CENTER,"探索",FontId::proportional(13.),muted(ui).gamma_multiply(labels));
                                    }
                                    ui.add_space(height);
                                };
                                for (m, t) in NAV {
                                    if m==Trash{continue;}
                                    if !self.page_visible(t) {
                                        continue;
                                    }
                                    if matches!(m,People|Visual|Assistant) { explore_header(ui); }
                                    let nav = chip(
                                        self.aurora,
                                        ui,
                                        t,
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
                                    if gesture.activate(ui,&nav) {
                                        if m==Assistant{self.enter_assistant()}else{self.go(m)}
                                    }
                                }
                                if self.page_visible("回收站"){
                                    explore_header(ui);
                                    let r=nav_row(self.aurora,ui,"回收站",self.mode==Trash,None);
                                    self.mark("回收站",r.rect);
                                    if gesture.activate(ui,&r){self.go(Trash);}
                                }
                                if self.page_visible("重复与连拍"){
                                    explore_header(ui);
                                    let label="重复与连拍";
                                    let r=nav_row(self.aurora,ui,label,self.work.scope==label,None);
                                    self.mark(label,r.rect);
                                    if gesture.activate(ui,&r){self.work_open(label);}
                                    if self.work.reveal && self.work.scope==label || self.focus_rect==Some(r.rect) {
                                        self.work.reveal=false;r.scroll_to_me(Some(Align::Center));
                                    }
                                }
                                if self.page_visible("精选回忆"){
                                    explore_header(ui);
                                    let r=nav_row(self.aurora,ui,"精选回忆",self.work.scope=="精选回忆",None);
                                    self.mark("精选回忆",r.rect);
                                    if gesture.activate(ui,&r){self.work_open("精选回忆");}
                                    if self.work.reveal && self.work.scope=="精选回忆" || self.focus_rect==Some(r.rect){
                                        self.work.reveal=false;r.scroll_to_me(Some(Align::Center));
                                    }
                                }
                                let mut first_tool=true;
                                for label in ["资料库","日期修复"] {
                                    if !self.page_visible(label){continue;}
                                    if first_tool{first_tool=false;ui.add_space(if c.screen_rect().height()<600. {3.} else {10.});}
                                    let r=nav_row(self.aurora,ui,label,self.work.scope==label,None);
                                    self.mark(label,r.rect);
                                    if gesture.activate(ui,&r){self.work_open(label);}
                                    let show=self.work.reveal && self.work.scope==label;
                                    if show{self.work.reveal=false;}
                                    if (show||self.focus_rect==Some(r.rect)) && !ui.clip_rect().contains_rect(r.rect){r.scroll_to_me(Some(Align::Center));}
                                }
                                if !self.page_visible("文件夹"){return;}
                                ui.add_space(if c.screen_rect().height()<600. {3.} else {10.});
                                let mut folder = None;
                                let key = ui.id().with("folders-open");
                                let mut expanded =
                                    ui.data(|d| d.get_temp::<bool>(key).unwrap_or(false));
                                let fbutton =
                                    chip(self.aurora,ui, "文件夹", !expanded && !self.folder.is_empty());
                                let folders_clicked=gesture.activate(ui,&fbutton);
                                if folders_clicked && width<150. {
                                    self.collapsed=false;
                                    expanded=true;
                                    ui.data_mut(|d| d.insert_temp(key,true));
                                    self.save_settings();
                                } else if folders_clicked {
                                    expanded = !expanded;
                                    if expanded {
                                        fbutton.scroll_to_me(Some(Align::Min));
                                    }
                                    ui.data_mut(|d| d.insert_temp(key, expanded));
                                }
                                if width>=150. && rail_visibility(fbutton.rect,ui.clip_rect())>0. {
                            crate::icons::draw(ui.painter(),fbutton.rect.right_center()-vec2(15.,0.),16.,muted(ui),if expanded{"向上"}else{"向下"});
                        }
                        self.mark("文件夹", fbutton.rect);
                                if self.bench.is_some(){
                                    ui.ctx().data_mut(|d|d.insert_temp(Id::new("folder-visible"),ui.clip_rect().contains_rect(fbutton.rect)));
                                }
                                if self.tour == guide::NEWS + 3 {
                                    fbutton.scroll_to_me(Some(Align::Center));
                                }
                                if expanded && width>=150. {
                                    folder_rows(ui, self.aurora, &self.folders, "", &self.folder, 0, &mut folder);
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
                        for name in ["连接手机","相册管理","使用教程"] {
                        if !self.page_visible(name){continue;}
                            let btn = chip(self.aurora,u, name, false);
                            if name=="使用教程" && self.bench.is_some(){
                                u.ctx().data_mut(|d|d.insert_temp(Id::new("help-rect"),btn.rect));
                            }
                            self.mark(name, btn.rect);
                            if gesture.activate(u,&btn) {
                                if name == "使用教程" {
                                    self.begin_guide();
                                    c.request_repaint()
                                } else {
                                    self.dialog(name);

                                }
                            }
                        }
                    });
            if self.bench.is_some(){
                c.data_mut(|d|d.insert_temp(Id::new("rail geometry"),(width,panel_out.response.rect.width(),footprint)));
            }
            if handle_enabled {
                let bounds=c.available_rect();
                let edge=Rect::from_center_size(pos2(bounds.left()+7.,bounds.center().y),vec2(16.,bounds.height()-40.));
                Area::new(rail.with("handle")).fixed_pos(edge.min).order(Order::Middle).movable(false)
                    .show(c,|u|{
                        let (r,response)=u.allocate_exact_size(edge.size(),Sense::drag());
                        let response=response.on_hover_cursor(CursorIcon::ResizeHorizontal);
                        let grip=Rect::from_center_size(r.center(),vec2(9.,112.));
                        let over=response.hovered()||response.dragged();
                        let tint=if dark{Color32::WHITE}else{Color32::BLACK};
                        u.painter().rect_filled(grip,5,tint.gamma_multiply(if over{0.25}else{0.085}));
                        u.painter().rect_stroke(grip,5,Stroke::new(1_f32,tint.gamma_multiply(0.16)),StrokeKind::Inside);
                        if over{u.painter().rect_filled(Rect::from_center_size(r.center(),vec2(3.,36.)),2,accent(u));}
                        if response.dragged(){
                            if let Some(at)=response.interact_pointer_pos(){
                                let offset=grab.map_or_else(||width-c.input(|i|i.pointer.press_origin().unwrap_or(at).x),|g|g.0);
                                c.data_mut(|d|d.insert_temp(rail,(offset,width)));
                                if grab.is_none() {c.request_repaint();}
                            }
                        }
                        if response.drag_stopped() || (drag.is_some() && !c.input(|i|i.pointer.primary_down())) {
                            self.collapsed=width<(wide+NAV_RAIL)/2.;
                            c.data_mut(|d|d.remove::<(f32,f32)>(rail));
                            self.save_settings();c.request_repaint();
                        }
                    });
            }
            // The toolbar toggle is outside the drawer. Apply outside dismissal
            // after the button handles the same click so it cannot reopen it.
            let dismiss_log=self.mode==People && self.tour==0 && self.people_sidebar(c);
            let people_shelf=self.mode==People && self.person.is_empty() && self.picking_people;
            if (people_shelf || self.selecting) && self.ready && self.mode!=Assistant && !self.work.grouped() {
                let view=c.available_rect().shrink2(vec2(22.,24.));
                Area::new(Id::new("selection shelf")).order(Order::Middle).movable(false)
                    .pivot(Align2::CENTER_BOTTOM).fixed_pos(view.center_bottom()).constrain_to(view)
                    .default_width(view.width()).show(c,|u|{
            u.set_max_width(view.width());
            let t=if self.tour!=0 {1.}else{motion::appear(u.ctx(),Id::new("selection rise"),0.18)};
            let layer=u.layer_id();
            let start=(t<1.).then(||u.ctx().graphics_mut(|g|g.entry(layer).next_idx()));
            let compact=view.width()<865.;
            u.multiply_opacity(t);
            let dark=u.visuals().dark_mode;
            let tint=if self.frost {frost::tint(dark,if people_shelf{233}else if dark{172}else{196})}
                else if self.aurora {u.visuals().window_fill.gamma_multiply(if dark{0.84}else{0.88})}
                else if dark {Color32::from_rgba_unmultiplied(24,31,39,164)}
                else {Color32::from_rgba_unmultiplied(248,252,255,179)};
            let row=Frame::new().fill(if people_shelf && !self.frost {tint.lerp_to_gamma(u.visuals().window_fill.to_opaque(),0.68)}else{tint})
                .shadow(egui::epaint::Shadow{offset:[0,0],blur:16,spread:1,color:Color32::from_black_alpha(46)})
                .stroke(Stroke::new(1_f32,Color32::WHITE.gamma_multiply(0.32)))
                .corner_radius(23).inner_margin(Margin::symmetric(14,10)).show(u,|u|{
                u.horizontal_wrapped(|ui| {
                ui.visuals_mut().widgets.inactive.weak_bg_fill=ui.visuals().text_color().gamma_multiply(0.09);
                if t<0.95 {ui.disable();}

                ui.spacing_mut().item_spacing.x = if compact { 5. } else { 8. };
                ui.spacing_mut().button_padding = vec2(if compact { 10. } else { 12. }, 8.);
                if self.mode==Trash {self.trash_shelf(ui);return;}
                if people_shelf {
                                self.people_toolbar(ui);
                                return;
                            }
                            ui.label(RichText::new(format!("已选 {} 项", self.selection.len()))
                    .font(TextStyle::Button.resolve(ui.style())).color(accent(ui)));
                if self.selection.is_empty(){
                    if ui.button("全选").clicked(){self.select_filtered();}
                    return;
                }
                let free = !ui.ctx().wants_keyboard_input() && self.dialog.kind.is_empty()
                    && self.tour == 0 && !ui.ctx().memory(|m| m.any_popup_open());
                let icon=|ui:&mut Ui,glyph:&str,tip:&str|{
                            let ink=if glyph=="已收藏"{Color32::from_rgb(252,107,125)}else{ui.visuals().text_color()};
                            crate::icons::button(ui,glyph,tip,vec2(40.,36.),20.,ink)
                        };
                        let correction=if self.mode==Docs {Some("移出证件")} else if self.selection.iter().all(|id|
                    self.index.get(id).is_some_and(|&i| document_action(self.docs.contains(id),&self.photos[i].notes)==Some("恢复证件"))
                ){Some("恢复证件")}else{None};
                if let Some(label)=correction {
                    if ui.add_enabled(self.busy.is_empty(),Button::new(label)).clicked(){self.dialog(label);}
                }
                let add_book=icon(ui,"新建相册","加入相册");
                self.mark("加入入口",add_book.rect);
                if add_book.clicked(){self.work_open("加入相册");}
                let saved=self.selection.iter().all(|k|self.favorites.contains(k));
                let heart=ui.add_enabled_ui(self.busy.is_empty(),|u|{
                    if saved {icon(u,"已收藏","取消收藏  F")}else{icon(u,"个人收藏","收藏  F")}
                }).inner;
                if heart.clicked() || (free && ui.input(|i|i.key_pressed(Key::F)&&i.modifiers.is_none())){
                    self.toggle_favorites(self.selection.iter().cloned().collect(),true);
                }
                let photos=self.selection.iter().filter_map(|id|self.index.get(id).map(|&i|&self.photos[i]))
                    .filter(|p|!p.video);
                let has_photo=photos.clone().next().is_some();
                if photos.filter(|p|!p.version.is_empty()).take(2).count()==2{
                    let compare=icon(ui,"对比","并排比较照片  C");
                    self.mark("并排比较",compare.rect);
                    if compare.clicked() || (free && ui.input(|i|i.key_pressed(Key::C)&&i.modifiers.is_none())){
                        self.start_compare();
                    }
                }
                if icon(ui,"整本导出","导出").clicked(){self.work_open("导出");}
                let more=ui.add(Button::new("").min_size(vec2(40.,36.)).frame(false));
                #[cfg(test)]
                c.data_mut(|d|d.insert_temp(Id::new("test selection anchor"),more.rect));
                let id=selection_menu_id();
                // The menu belongs to this selection, never to the next shelf or a tutorial.
                if self.tour==0 && more.clicked(){c.memory_mut(|m|m.toggle_popup(id));}
                let opened=self.tour==0 && c.memory(|m|m.is_popup_open(id));
                draw_header_action(ui,&more,"更多",opened);
                more.widget_info(||WidgetInfo::labeled(WidgetType::Button,true,"更多操作"));
                if opened {
                    // Position above the anchor, including on the first measurement frame.
                    let mut room=c.screen_rect().shrink(6.);
                    room.max.y=more.rect.top()-8.;
                    let menu=Area::new(id).order(Order::Foreground).movable(false)
                        .pivot(Align2::RIGHT_BOTTOM).fixed_pos(more.rect.right_top()-vec2(0.,8.))
                        .constrain_to(room).show(c,|u|{
                            block_behind_menu(u);
                            if u.is_sizing_pass(){c.request_discard("measure selection actions");}
                            Frame::menu(u.style()).show(u,|u|menu_body(u,|u|{
                                let close=||c.memory_mut(|m|m.close_popup());
                                if u.button("全选").clicked(){close();self.select_filtered();}
                                if u.button("清空选择").clicked(){close();self.anchor_pick=None;self.selection.clear();}
                                for label in ["标签与备注","改日期"]{
                                    if u.button(label).clicked(){close();self.work_open(label);}
                                }
                                if self.page_visible("AI 助手") && u.add_enabled(has_photo, Button::new("用助手挑选照片"))
                                    .on_disabled_hover_text("请至少选一张照片，视频不参与选片")
                                    .on_hover_text("仅带入选中的照片，跳过视频").clicked(){
                                    close();self.assistant_scope(true);
                                }
                                self.tools(u);
                            }));
                        }).response;
                    if !more.clicked() && menu.clicked_elsewhere(){c.memory_mut(|m|m.close_popup());}
                }
                more.on_hover_text("更多操作");
            });
            });
            c.data_mut(|d|d.insert_temp(Id::new("glass shelf"),row.response.rect));
            reserve_notice_space(c,row.response.rect.top());
            if let Some(first)=start {
                let raw=1.-(1.-t).sqrt();
                let shift=emath::TSTransform::from_translation(vec2(0.,(1.-motion::pop(raw))*65.));
                u.ctx().graphics_mut(|g|{
                    let paint=g.entry(layer);
                    paint.transform_range(first,paint.next_idx(),shift);
                });
            }
            self.mark("批量", row.response.rect);
                    });
            }
            CentralPanel::default()
                .frame(Frame::new().inner_margin(Margin::symmetric(
                    if roomy {30} else {22},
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
                    // Register before the header and grid so their buttons, cards and
                    // drag handles take priority over empty space in the content pane.
                    let people_cards=self.mode==People && self.person.is_empty();
                    let ready_to_clear=if people_cards {
                        self.picking_people && self.tour==0 && self.busy.is_empty()
                            && self.dialog.kind.is_empty() && !ui.ctx().memory(|m|m.any_popup_open())
                    } else {
                        (matches!(self.mode,Albums|Trash) || self.photo_list()) && self.can_deselect(ui)
                    };
                    if self.ready && ready_to_clear && ui.interact(ui.clip_rect(),ui.id().with("pane-blank"),Sense::click()).clicked() {
                        if people_cards {
                            self.picking_people=false;
                            self.picked_people.clear();
                        } else {
                            self.finish_selection();
                        }
                    }
                    self.header(ui);
                    if !self.ready {
                        ui.spinner();
                        if self.connecting_since.elapsed() < Duration::from_secs(5) {
                            ui.label("正在连接本机图库…");
                        } else if self.connection_failed {
                            ui.label("暂时无法连接本机图库，正在自动重试");
                            ui.weak("如果长时间没有恢复，请检查相册后台能否启动。");
                        } else {
                            ui.label("正在读取本机图库，请稍候…");
                        }
                        return;
                    }
                    // Register on the whole pane, outside virtual rows (including the empty tail).
                    if (matches!(self.mode,Albums|Trash) || self.photo_list()) && self.can_deselect(ui)
                        && blank_clicked(ui, ui.available_rect_before_wrap()) {
                        self.finish_selection();
                    }
                    if self.mode == Albums || self.mode == People && self.person.is_empty() {
                        self.cards(ui)
                    } else if self.mode == Trash {
                        self.trash_ui(ui)
                    } else {
                        let clip=ui.available_rect_before_wrap();
                        // Match the panel's logical pixel rounding before deriving both
                        // endpoint widths. A fractional error can flip a floor() at capacity.
                        use egui::emath::GuiRounding;
                        self.grid(ui,folding.then_some((wide-width.round_ui(),wide-NAV_RAIL)));
                        if let Some((start,tiles))=self.filter_fade.take(){
                            let t=(start.elapsed().as_secs_f32()/0.16).min(1.);
                            if t<1. && !c.input(|i|i.smooth_scroll_delta.y.abs()>0.1 || i.pointer.any_pressed()){
                                let mut overlay=ui.new_child(UiBuilder::new().max_rect(clip));
                                overlay.set_clip_rect(clip);
                                overlay.multiply_opacity((1.-t)*0.96);
                                for (key,r) in &tiles{
                                    let dest=Rect::from_center_size(r.center(),r.size()*(1.-t*0.06));
                                    thumb(&overlay,&mut self.images,key,dest,None);
                                }
                                self.filter_fade=Some((start,tiles));c.request_repaint();
                            }
                        }
                    }
                });
            if dismiss_log {self.people_log=false;c.request_repaint();}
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
        if let Some((id,book,count,born))=self.arrival.take(){
            let age=born.elapsed().as_secs_f32();
            if age<1.18 && motion::enabled() {
                let mid=c.screen_rect().center();
                let t=(age/0.43).min(1.);
                let k=t*t*(3.-2.*t);
                let arc=(t*std::f32::consts::PI).sin();
                let fade=((1.18-age)/0.16).min(1.);
                let to=mid+vec2(107.,22.);
                let at=(mid-vec2(108.,-22.)).lerp(to,k)-vec2(0.,96.*arc);
                let layer=LayerId::new(Order::Tooltip,Id::new("destination folder"));
                let p=c.layer_painter(layer);
                let style=c.style();
                let ink=style.visuals.text_color();
                let accent=style.visuals.hyperlink_color;
                let panel=style.visuals.window_fill;
                let bounds=Rect::from_center_size(mid,vec2(396.,248.));
                motion::plate(&p,bounds,panel,ink.gamma_multiply(0.19),25,fade);
                p.text(bounds.left_top()+vec2(22.,20.),Align2::LEFT_TOP,"加入相册",heading(17.),ink.gamma_multiply(fade));
                let back=accent.lerp_to_gamma(Color32::from_rgb(60,142,244),0.58);
                p.rect_filled(Rect::from_min_size(to-vec2(55.,45.),vec2(47.,26.)),9,back.gamma_multiply(fade));
                p.rect_filled(Rect::from_center_size(to,vec2(110.,71.)),12,back.gamma_multiply(fade));
                if t<0.985 {
                    let size=Vec2::splat(73.-25.*k);
                    let r=Rect::from_center_size(at,size);
                    if self.images.masked(&id) {
                        let u=Ui::new(c.clone(),layer.id.with("masked"),UiBuilder::new().layer_id(layer).max_rect(r));
                        document_mask(&u,r);
                    } else if let Some((texture,dim))=self.images.image(self.images.resource("/thumb/",&id)) {
                        let rot=emath::Rot2::from_angle(0.32*arc);
                        let corners=[r.left_top(),r.right_top(),r.right_bottom(),r.left_bottom()].map(|v|at+rot*(v-at));
                        p.add(Shape::convex_polygon(corners.map(|v|v+vec2(0.,4.)).to_vec(),Color32::from_black_alpha(44),Stroke::NONE));
                        p.add(Shape::convex_polygon(corners.to_vec(),Color32::WHITE,Stroke::NONE));
                        let mut mesh=Mesh::with_texture(texture);
                        let uv=Rect::from_center_size(pos2(0.5,0.5),Vec2::splat(dim.min_elem())/dim);
                        mesh.add_rect_with_uv(r.shrink(2.),uv,Color32::WHITE);
                        for v in &mut mesh.vertices {v.pos=at+rot*(v.pos-at);}
                        p.add(Shape::mesh(mesh));
                    }
                }
                let flap=Rect::from_center_size(to+vec2(0.,4.+9.*arc),vec2(118.+14.*arc,66.-18.*arc));
                let face=back.lerp_to_gamma(Color32::from_rgb(28,117,211),0.82);
                // A single rounded mesh keeps the folded lip and the pocket on the same curve.
                let sky=Color32::from_rgb(138,214,255);
                let mut pocket=Mesh::default();
                let radius=12.;
                pocket.colored_vertex(flap.center(),sky.lerp_to_gamma(face,0.53).gamma_multiply(fade));
                let inside=flap.shrink(radius);
                for (i,corner) in [inside.right_bottom(),inside.left_bottom(),inside.left_top(),inside.right_top()].iter().enumerate() {
                    for j in 0..=5 {
                        let pos=*corner+Vec2::angled((i as f32+j as f32/5.)*std::f32::consts::FRAC_PI_2)*radius;
                        let y=((pos.y-flap.top())/flap.height()).clamp(0.,1.);
                        pocket.colored_vertex(pos,sky.lerp_to_gamma(face,y).gamma_multiply(fade));
                    }
                }
                for i in 1..=24 {pocket.add_triangle(0,i,i%24+1);}
                p.rect_filled(flap.translate(vec2(0.,3.)),12,Color32::from_black_alpha(34).gamma_multiply(fade));
                p.add(Shape::mesh(pocket));
                p.rect_stroke(flap,12,Stroke::new(1_f32,Color32::from_white_alpha(148).gamma_multiply(fade)),StrokeKind::Inside);
                let done=motion::out(((age-0.36)/0.16).clamp(0.,1.));
                p.text(flap.center()+vec2(0.,9.*(1.-done)),Align2::CENTER_CENTER,format!("+ {count}"),heading(18.),Color32::WHITE.gamma_multiply(fade*done));
                p.text(to+vec2(0.,61.),Align2::CENTER_CENTER,book.chars().take(9).collect::<String>(),FontId::proportional(14.),ink.gamma_multiply(fade));
                p.text(bounds.left_bottom()+vec2(23.,-22.),Align2::LEFT_BOTTOM,"✓  添加成功",FontId::proportional(15.),accent.gamma_multiply(done*fade));
                if age<0.53 || age>1.01 {c.request_repaint();} else {c.request_repaint_after(Duration::from_secs_f32(1.02-age));}
                self.arrival=Some((id,book,count,born));
            }
        }
        if self.returning_photo.as_ref().is_some_and(|(_,_,at)|at.elapsed()>=Duration::from_millis(320)){
            self.returning_photo=None;
        }
        if let Some((revision,at))=self.undo_person.clone(){
            let age=at.elapsed();
            if age>=Duration::from_secs(7)||revision!=self.groups["revision"]||self.mode!=People{
                self.undo_person=None;
            }else if self.busy.is_empty()&&self.dialog.kind.is_empty()&&self.view.is_none()&&!self.people_log{
                c.request_repaint_after(if motion::enabled(){Duration::from_millis(100)}else{Duration::from_secs(7)-age});
                let t=motion::appear(c,Id::new("undo person"),0.21);
                Area::new(Id::new("undo person card")).order(Order::Foreground).movable(false)
                 .anchor(Align2::CENTER_BOTTOM,vec2(0.,notice_offset(c,30.,t))).show(c,|u|{
                    Frame::popup(u.style()).corner_radius(17).inner_margin(11).show(u,|u|{u.horizontal(|u|{
                        let (arc,_)=u.allocate_exact_size(Vec2::splat(28.),Sense::hover());
                        motion::ring(u.painter(),arc.center(),11.,1.-age.as_secs_f32()/7.,accent(u));
                        let row=arr(&self.groups["recent"]).first();
                        let what=row.map(|r|st(&r["title"])).unwrap_or_default();
                        let count=row.map(|r|n(&r["count"])).unwrap_or(0);
                        let what=if what.is_empty(){"人物归属已更新".to_string()}else{what.chars().take(22).collect()};
                        u.label(if count>0 {format!("{what} · {count} 张")}else{what});
                        if u.add(crate::panels::primary(u,"撤销",false)).clicked(){
                            self.undo_person=None;
                            self.post("person-correct",json!({"revision":revision,"undo":true}));
                        }
                        if crate::icons::close(u,"关闭提示",28.).clicked(){self.undo_person=None;}
                    });});
                });
            }
        }
        // The heart reflects the acknowledged state. Do not mount a generic
        // progress popup for a single favourite toggle in the viewer.
        let inline_heart=self.view.is_some() && self.busy=="favorites";
        if self.tour == 0 && !inline_heart && !c.memory(|m|m.is_popup_open(selection_menu_id())) && (self.until > Instant::now() || !self.busy.is_empty()) {
            let inset=notice_inset(c);
            Area::new("notice".into())
                .order(Order::Tooltip)
                .movable(false)
                .anchor(Align2::CENTER_BOTTOM, vec2(0., -inset))
                .show(c, |u| {
                    let width=(c.screen_rect().width()-94.).clamp(80.,552.);
                    let limit=(c.screen_rect().height()*0.28).clamp(84.,220.);
                    Frame::popup(u.style()).corner_radius(19).inner_margin(Margin::same(14)).show(u, |u| frost::lined(u,14.,18,|u| {
                        u.set_max_width(width+24.);
                        if !self.busy.is_empty() {
                            u.horizontal(|u| {
                                u.spinner();
                                u.label("正在处理…");
                            });
                        } else {
                            // Keep notices selectable. Dismiss them without clicking the photo underneath.
                            u.horizontal(|u| {
                                u.spacing_mut().item_spacing.x=8.;
                                notice_body(u,&self.msg,width-34.,limit);
                                if crate::icons::close(u,"关闭提示",26.).clicked() {
                                    self.until=Instant::now();
                                }
                            });
                        }
                    }));
                });
        }
    }
    pub(super) fn focus_search(&mut self,c:&Context){
        self.searching=true;
        c.data_mut(|d|d.insert_temp(Id::new("focus search"),true));
        c.request_repaint();
    }
    fn close_search(&mut self,c:&Context){
        self.searching=false;
        c.memory_mut(|m|m.surrender_focus(Id::new("library search field")));
        if !self.search.is_empty(){self.search.clear();self.rebuild();}
        c.request_repaint();
    }
    // Keep the title row and the first visible photo stationary while searching.
    fn search_filters(&mut self,u:&mut Ui) {
        let active=filter_terms(&self.search);
        let hint=if active.is_empty(){"筛选".to_owned()}else{format!("筛选（{}）",active.len())};
        let button=header_action(u,"筛选",&hint,!active.is_empty());
        let teaching=matches!(self.tour,5|7) && !self.guide_menu;
        let mut change=None;
        let popup=header_menu(&button,teaching,true,|u|{
            u.set_width((u.ctx().screen_rect().width()-56.).clamp(224.,388.));
            u.spacing_mut().item_spacing=vec2(8.,9.);
            u.spacing_mut().button_padding=vec2(12.,8.);
            for (group,words) in [
                ("类型",&["仅照片","仅视频","仅截屏"][..]),
                ("日期",&["往年今日","今天","昨天","近7天","近30天"][..]),
                ("更多",&["已收藏","未收藏","有地点","大文件"][..]),
            ]{
                if group=="类型" && self.mode==Videos {continue;}
                u.label(RichText::new(group).color(muted(u)).size(13.));
                u.horizontal_wrapped(|u|{
                    for &word in words{
                        if self.mode==Favorites && filter_group(word)==2 {continue;}
                        let selected=active.iter().any(|x|x==word);
                        let button=filter_chip(u,word,selected);
                        if teaching && self.tour==5 && word=="往年今日" {
                            u.painter().rect_stroke(button.rect.expand(2.),12,Stroke::new(1.5_f32,accent(u)),StrokeKind::Outside);
                        }
                        if button.on_hover_text(match word{
                            "大文件"=>"文件大小至少 10 MB",
                            "仅截屏"=>"按截屏文件名和相册名识别",
                            "近7天"|"近30天"=>"含今天，也可直接输入 2025-07-01..2025-07-15",
                            _=>"再次点击可取消",
                        }).clicked(){change=Some(word.to_string());}
                    }
                });
            }

            u.horizontal_wrapped(|u|{
                for word in &active{
                    if filter_chip(u,&format!("{word}   ×"),true).on_hover_text("移除此条件").clicked(){change=Some(word.clone());}
                }

                let save=u.add(Button::new(crate::icons::caption(u,"保存智能相册",muted(u))).corner_radius(12));
                    crate::icons::draw(u.painter(),save.rect.left_center()+vec2(20.,0.),16.,muted(u),"保存");
                    if teaching && self.tour==7 {
                        u.painter().rect_stroke(save.rect.expand(2.),12,Stroke::new(1.5_f32,accent(u)),StrokeKind::Outside);
                    }
                    if save.clicked(){u.ctx().memory_mut(|m|m.close_popup());self.dialog("保存智能相册");}
                if u.add_enabled(!self.search.is_empty(),Button::new(RichText::new("清除条件").color(muted(u))).corner_radius(12)).clicked(){
                    self.search.clear();self.rebuild();
                }

            });
        });
        // Keep the whole menu visible, including the conditions above Save.
        self.mark("往年今日",popup.unwrap_or(button.rect));
        self.mark("组合筛选",popup.unwrap_or(button.rect));
        if let Some(word)=change{
            let before:Vec<_>=self.flow.visible().iter().filter_map(|&(j,r)|Some((*self.filtered.get(j)?,r))).collect();
            self.search=toggle_filter(&self.search,&word);
            self.rebuild();
            if motion::enabled() && !before.is_empty(){
                let keep:HashSet<_>=self.filtered.iter().copied().collect();
                let old=before.into_iter().filter(|(i,_)|!keep.contains(i)).map(|(i,r)|(self.photos[i].id.clone(),r)).collect();
                self.filter_fade=Some((Instant::now(),old));
            }
        }
    }

    fn header(&mut self, u: &mut Ui) {
        let menu_was_open=u.ctx().memory(|m|m.any_popup_open());
        let list = self.photo_list();
        let yielding=list && self.tour==0 && !self.searching && !self.selecting && self.layout.top>1.
            && self.layout.pace.compact(u.input(|i|i.time));
        if yielding {u.ctx().request_repaint_after(self.layout.pace.remaining(u.input(|i|i.time)));}
        let compact=motion::value(u.ctx(),Id::new("fast grid scroll"),yielding as u8 as f32,0.20);
        let mut inline_search=None;
        let mut search_text=if list && self.searching {search_words(&self.search)}else{self.search.clone()};
        let reveal=if self.tour>0 {self.searching as u8 as f32}else{motion::value(u.ctx(),Id::new(("search slide",self.mode as usize)),self.searching as u8 as f32,0.20)};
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
            self.album_alias(&self.album).to_owned()
        } else if !self.folder.is_empty() {
            self.folder.clone()
        } else {
            NAV.iter().find(|x| x.0 == self.mode).unwrap().1.to_owned()
        };
        let album_kind=self.scope_album();
        let is_album=album_kind.is_some();
        u.allocate_ui_with_layout(vec2(u.available_width(),38.),Layout::left_to_right(Align::Center),|u| {
            if self.similar_source.is_some() && !self.selecting && back_button(u,"返回原图  Esc").clicked() {
                self.nav.return_source=true;
            }
            if is_album && back_button(u,"返回我的相册").clicked() {
                let back=self.flights.book.as_ref().filter(|(key,..)|*key==self.album).cloned();
                self.go(Albums);
                self.layout.jump=back.as_ref().map(|b|b.2);
                if let Some((key,r,y,_,_))=back{self.flights.book=Some((key,r,y,Instant::now(),true));}
                return;
            }
            if !self.person.is_empty() && back_button(u,"返回人物").clicked() {
                self.go(People)
            }
            let count = if self.mode==Trash {self.trash.as_array().map(|items|format!("{} 项",items.len()))} else if self.mode==Visual && list {
                Some(format!("共 {} 项",self.filtered.len()))
            } else if list {
                Some(format!("{} 项", self.filtered.len()))
            } else if self.mode == Albums && self.search.is_empty() {
                Some(format!("{} 个文件夹", self.album_cards.len()))
            } else {
                None
            };
            let gap = u.spacing().item_spacing.x;
            let badge = count.as_ref().map_or(0., |s| {
                u.painter().layout_no_wrap(s.clone(), if self.mode==Visual {heading(15.)} else {FontId::proportional(13.)}, muted(u)).size().x
                    + 18. + gap
            });
            let people_home=self.mode==People && self.person.is_empty();
            let show_export=is_album && !self.selecting && !self.searching && reveal==0. && u.available_width()>438.;
            let trash_pick=self.mode==Trash && self.selecting;
            let name=if trash_pick{format!("已选 {} 项",self.selection.len())}else{name};
            let slots=if self.mode==Trash{2.}else if people_home||self.mode==Albums||matches!(self.mode,Videos|Docs){3.}
                else if list{if show_export{5.}else{4.}}else{3.};
            let editing=self.searching || reveal>0.;
            let actions=if editing && (list || self.mode==Albums || people_home) {
                (if list {3.}else{2.})*(38.+gap)+175.
            }else{slots*(38.+gap)};
            let count=count.filter(|_|!trash_pick && u.available_width()>actions+badge+145.);
            let badge=if count.is_some(){badge}else{0.};
            let font=heading(23.-3.*compact);
            let width=u.painter().layout_no_wrap(name.clone(),font.clone(),Color32::WHITE)
                .size().x.ceil().min((u.available_width()-actions-badge-gap).max(50.));
            u.add_sized([width,38.],Label::new(RichText::new(&name).font(font).strong())
                .truncate().halign(Align::Min)).on_hover_text(name);
            if let Some(s)=count {
                if self.mode==Visual {
                    u.label(RichText::new(s).font(heading(15.)).color(muted(u)));
                } else { count_label(u,s); }
            }
            u.with_layout(Layout::right_to_left(Align::Center), |u| {
                if list || matches!(self.mode,Albums|Trash) || people_home {
                    let choosing=if people_home {self.picking_people}else{self.selecting};
                    let create=self.mode==Albums && !choosing;
                    let (icon,tip)=if choosing{("完成","完成选择")}else if create{("新建相册","新建相册")}
                        else if people_home{("选择","选择人物")}else{("选择","选择项目")};
                    let sel=header_action(u,icon,tip,true);
                    self.mark(if create{"新建相册"}else{"选择"},sel.rect);
                    if sel.clicked() && create {self.work_open("新建相册");} else if sel.clicked() && people_home {
                        self.picking_people=!self.picking_people;
                        self.picked_people.clear();
                    } else if sel.clicked() {
                        self.selecting = !self.selecting;
                        self.anchor_pick = None;
                        self.selection.clear()
                    }
                }
                if trash_pick {
                    let all=!self.selection.is_empty() && self.selection.len()==arr(&self.trash).len();
                    let action=if all{"取消全选"}else{"全选"};
                    if header_tool(u,action,action).clicked(){
                        if all{self.selection.clear();}else{self.trash_select_all();}
                    }
                    return;
                }
                let step=self.tour;
                let teaching=matches!(step,19|21)&&!self.guide_menu;
                let display=|ui:&mut Ui|{
                    if !teaching {ui.multiply_opacity(motion::enter(ui.ctx(),Id::new("display motion")));}
                    ui.set_width(if list && self.layout_scope().is_some() {368.} else {312.});
                    let height=ui.ctx().screen_rect().height();
                    let mut options=|ui: &mut Ui| {
                        ui.spacing_mut().item_spacing.y = if height<785. { 6. } else { 9. };
                        if self.mode==Trash {
                            ui.label("移入时间");
                            if let Some(i)=segments(ui,&["最近优先","最早优先"],self.trash_oldest as usize){
                                if (i==1)!=self.trash_oldest {
                                    self.trash_oldest=i==1;
                                    if let Some(rows)=self.trash.as_array_mut(){rows.reverse();}
                                }
                            }
                        }
                        if self.mode==Albums && !self.selecting && ui.button("选择相册").clicked(){
                            ui.memory_mut(|m|m.close_popup());self.selecting=true;self.selection.clear();
                        }
                        if is_album && !self.selecting && !show_export && ui.button("整本导出").clicked(){
                            ui.memory_mut(|m|m.close_popup()); self.album_export();
                        }
                        if album_kind==Some("smart") && ui.button("编辑规则").clicked(){
                            ui.memory_mut(|m|m.close_popup());self.dialog("保存智能相册");
                            self.dialog.text=self.work.scope.clone();
                            self.dialog.extra=st(&self.work.rule["query"]);
                        }
                        if ui.add(option_switch(&mut self.images.mask_docs,"遮挡疑似证件缩略图",false)).changed(){
                            self.save_settings();ui.ctx().request_repaint();
                        }
                        ui.add_space(if height<785. {1.} else {4.});
                        if list {
                            if !matches!(self.mode, Videos | Docs) {
                                if slide_action(ui).clicked() {
                                    ui.memory_mut(|m|m.close_popup());
                                    self.start_slides();
                                }
                                ui.add_space(if height<785. {1.} else {4.});
                            }
                            if let Some(scope) = self.layout_scope() {
                                ui.strong("照片布局");
                                if let Some(i)=segments(ui,&mosaic::LABELS,self.layouts[scope] as usize) {
                                    self.layouts[scope]=mosaic::STYLES[i];
                                    self.save_settings();
                                }
                            }
                            if ui.add(option_switch(&mut self.fit_tiles,"显示完整照片",false)).changed() {
                                self.save_settings();
                            }
                            ui.strong("排列顺序");
                            let options = &["从新到旧", "从旧到新", "按文件名"];
                            if let Some(i) = segments(ui, options, self.order()) {
                                self.sort = i;
                                self.rebuild();
                                self.save_settings()
                            }
                            ui.add_space(if height<785. {1.} else {4.});
                        }
                        ui.strong("视频打开方式");
                        if let Some(i) =
                            segments(ui, &["独立窗口", "相册内播放"], self.inside as usize)
                        {
                            self.inside = i == 1;
                            self.save_settings()
                        }
                        ui.add_space(if height<785. {1.} else {4.});
                        ui.strong("外观");
                        if let Some(i)=segments(ui,&["极光","经典","磨砂"],if self.frost{2}else{(!self.aurora) as usize}){
                            self.aurora=i==0;
                            self.frost=i==2;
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
                        if list || self.mode == Albums || self.mode == Trash {
                            let albums = self.mode == Albums;
                            ui.add_space(if height<785. {1.} else {4.});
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
                            if !teaching && ui.rect_contains_pointer(resp.rect) {
                                self.wheel(ui, false)
                            }
                        }
                    };
                    if height<710. {
                        let room=(height-145.).max(120.);
                        let scroll=ScrollArea::vertical().min_scrolled_height(room).max_height(room);
                        // Follow the measured bottom. A forced offset past the last row
                        // can clip every widget before the end-of-pass clamp.
                        let scroll=if teaching {scroll.id_salt(("guide view",step)).stick_to_bottom(step==21)}else{scroll};
                        scroll.auto_shrink([false,true]).show(ui,options);
                    } else {
                        options(ui);
                    }
                };
                let menu = u.add(Button::new("").min_size(Vec2::splat(38.)).frame(false).fill(Color32::TRANSPARENT).stroke(Stroke::NONE));
                let popup=header_menu(&menu,teaching,false,display);
                self.mark("视图",popup.unwrap_or(menu.rect));
                let tool=if self.mode==Albums{"更多"}else{"视图"};
                let hint=if self.mode==Albums{"更多与视图"}else{tool};
                menu.widget_info(||WidgetInfo::labeled(WidgetType::Button,true,hint));
                menu.clone().on_hover_cursor(CursorIcon::PointingHand).on_hover_text(hint);
                draw_header_action(u,&menu,tool,popup.is_some());
                if self.mode != Trash {
                    let search=if editing {
                        let t=reveal;
                        let reserve=if list {38.+u.spacing().item_spacing.x}else{0.};
                        let max=(u.available_width()-reserve-4.).clamp(88.,367.);
                        let (box_rect,_)=u.allocate_exact_size(vec2(lerp(38.0..=max,t),38.),Sense::hover());
                        let tint=u.visuals().window_fill.to_opaque().lerp_to_gamma(accent(u),0.09).gamma_multiply(t);
                        u.painter().rect_filled(box_rect.shrink(1.),18,tint);
                        let mut input=u.new_child(UiBuilder::new().max_rect(box_rect).layout(Layout::left_to_right(Align::Center)));
                        input.set_clip_rect(u.clip_rect().intersect(box_rect));
                        if !self.searching {input.disable();}
                        input.multiply_opacity(t);
                        input.spacing_mut().item_spacing.x=0.;
                        input.spacing_mut().button_padding=vec2(3.,4.);
                        input.add_space(12.);
                        let (lens,_)=input.allocate_exact_size(Vec2::splat(19.),Sense::hover());
                        crate::icons::draw(input.painter(),lens.center(),19.,accent(u),"搜索");
                        input.add_space(5.);
                        let field=input.add(TextEdit::singleline(&mut search_text)
                            .id(Id::new("library search field")).frame(false).hint_text(RichText::new(if people_home{"搜索人物名字"}else if self.work.scope=="资料库"{"图片文字或文件名"}else if self.mode==Albums && box_rect.width()<300.{"名称、地点或日期"}else if self.mode==Albums{"相册名、文件名、地点或日期"}else{"文件名、地点或日期"}).color(muted(u)))
                            .desired_width((box_rect.width()-76.).max(5.)));
                        let close=u.interact(Rect::from_center_size(box_rect.right_center()-vec2(17.,0.),Vec2::splat(30.)),u.id().with("end search"),Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text("关闭搜索");
                        crate::icons::draw(u.painter(),close.rect.center(),16.,muted(u).gamma_multiply(t),"关闭");
                        if t<1. {
                            crate::icons::draw(u.painter(),box_rect.center(),19.,u.visuals().text_color().gamma_multiply((1.-t).powi(3)),"搜索");
                        }
                        inline_search=Some(field);
                        let mut hit=close;hit.rect=box_rect;hit
                    }else{header_tool(u,"搜索","搜索  Ctrl+F")};
                    if list && self.searching {self.search_filters(u);}
                    self.mark("搜索",search.rect);
                    if search.clicked() {
                        if self.searching {self.close_search(u.ctx());}
                        else {self.focus_search(u.ctx());}
                    }
                }
                if matches!(self.work.rule["mode"].as_str(),Some("资料库"|"日期修复")) {
                    self.section_help(u);
                } else if list && !matches!(self.mode, Videos | Docs) && !self.searching && reveal==0. && u.available_width()>48. {
                    let play=header_tool(u,"幻灯片","播放幻灯片  F5");
                    self.mark("幻灯片", play.rect);
                    if play.clicked() { self.start_slides(); }
                }
                if show_export && header_tool(u,"整本导出","导出整本相册，不受临时筛选影响").clicked(){self.album_export();}
            });
        });
        u.add_space(if self.mode==Albums && !self.selecting {18.}else{12.-compact*10.});
        self.work_header(u);
        if let Some(resp)=inline_search {
            if u.ctx().data_mut(|d|d.remove_temp::<bool>(Id::new("focus search"))).unwrap_or(false) {
                resp.request_focus();
            }
            self.mark("筛选",resp.rect);
            if self.searching && resp.changed() {
                self.search=if list {merge_search_edit(&self.search,&search_text)}else{search_text};
                self.rebuild();
            }
            if self.searching && !menu_was_open && u.input(|i|i.key_pressed(Key::Escape)) {
                self.close_search(u.ctx());
            }
        }
        if self.mode == Visual {
            u.horizontal_wrapped(|ui| {
                if self.page_visible("资料库") && ui.button("图片文字").on_hover_text("识别和搜索截图、票据和文档").clicked(){self.work_open("资料库");}
                ui.menu_button("以图搜图", |ui|{
                    if ui.button("选择图片…").clicked(){
                        ui.close_menu();
                        if let Some(path)=assistant::pick_reference(){
                            self.reference_search(ui.ctx(),assistant::load_reference(&path));
                        }
                    }
                    if ui.button("粘贴图片    Ctrl+V").clicked(){
                        ui.close_menu();self.reference_search(ui.ctx(),assistant::clipboard_reference());
                    }
                }).response.on_hover_text("用一张参考图在本机找相似照片");
                let w=(ui.max_rect().width()-if self.page_visible("资料库"){368.}else{276.}).clamp(180.,426.);
                let r = search_field(ui, &mut self.visual, "输入画面描述，如海边合照", w);
                self.mark("描述", r.rect + Margin::from(ui.spacing().button_padding));
                if (ui.button("画面搜索").clicked()
                    || entered(&r))
                    && !self.visual.trim().is_empty()
                {
                    if self.busy.is_empty(){
                        self.reference=None;
                        self.clear_notice(NoticeScope::Visual);
                        self.post("visual", json!({"text":self.visual}))
                    }
                }
                if ui.button("清除").clicked() {
                    self.go(Visual)
                }
            });
            if let Some(id)=&self.similar_source {
                u.horizontal(|u|{
                    if let Some(&i)=self.index.get(id) {
                        let (r,hit)=u.allocate_exact_size(Vec2::splat(40.),Sense::click());
                        thumb(u,&mut self.images,id,r,None);
                        let name=if self.images.masked(id){"受保护的照片"}else{&self.photos[i].name};
                        let label=u.add(Label::new(format!("原图  {name}")).truncate().sense(Sense::click()));
                        if !self.selecting && (hit.on_hover_text("返回原图").clicked() || label.on_hover_text("返回原图").clicked()) {
                            self.nav.return_source=true;
                        }
                    } else {u.label("原图已不在图库中");}
                });
            } else if let Some(tex)=&self.reference {
                u.horizontal(|u|{
                    let size=tex.size_vec2();
                    u.add(egui::Image::new((tex.id(),size*(48./size.x.max(size.y)))).corner_radius(7));
                    u.label(if self.rank.as_ref().is_some_and(|r|!r.is_empty()){"参考图　按画面相似度排列"}else{"参考图"});
                });
            }
            let v = &self.status["visual"];
            let message = st(&v["error"]);
            let progress = format!("已分析 {} / {}", n(&v["done"]), n(&v["total"]));
            let hint = if self.missing_component("画面搜索/") {
                "画面搜索组件缺失，请在相册管理中查看「索引与组件」".to_owned()
            } else if message.is_empty() {
                progress
            } else {
                format!("{progress}  ·  {message}")
            };
            u.add(Label::new(RichText::new(hint).color(muted(u))).wrap());
        }
        if self.mode==People {
            let narrow=u.available_width()<670.;
            let tiny=u.available_width()<490.;
            u.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x=if narrow {6.}else{10.};
                ui.spacing_mut().button_padding=vec2(if narrow {10.}else{14.},8.);
                if ui.button(if narrow{"人物修正"}else{"人物修正与合并建议"}).clicked(){
                    self.work_open("人物修正");
                }
                if self.person.is_empty() {
                    if ui.add(option_switch(&mut self.singles,if tiny{"含单张"}else{"包含单张分组"},true)).changed(){self.picked_people.clear();}
                    let progress=if self.missing_component("人物/") {
                        "人物分析组件缺失".to_owned()
                    }else{format!("已分析 {} / {}",n(&self.groups["done"]),n(&self.groups["total"]))};
                    if !tiny {ui.colored_label(muted(ui),progress);}
                    else {ui.label("ⓘ").on_hover_text(progress);}
                } else {
                    if ui.button("修改名字").on_hover_text("F2").clicked(){self.rename_person();}
                    if narrow {
                        ui.menu_button("更多",|u|menu_body(u,|u| self.person_actions(u,true)));
                    }else{self.person_actions(ui,false);}
                }
                let history=if narrow{"操作记录"}else{"人物操作记录"};
                let log=ui.add(toggle_button(ui,history,self.people_log));
                if log.clicked() {
                    self.people_log=!self.people_log;
                    ui.ctx().request_repaint();
                }
            });
        }
    }
    fn person_actions(&mut self,u:&mut Ui,menu:bool) {
        if u.button("隐藏此人").clicked() {
            if menu {u.close_menu();}
            self.work_call(json!({"action":"preferences","person":self.person}));
        }
        if u.button("删除人物分组…").clicked() {
            if menu {u.close_menu();}
            self.dialog("删除人物分组");
            if let Some(g)=self.group().cloned() {
                self.dialog.ids=arr(&g["ids"]).iter().map(st).collect();
                self.dialog.text=st(&g["name"]);
                self.dialog.extra=st(&self.groups["revision"]);
            }
        }
    }
    pub fn wheel(&mut self, u: &Ui, ctrl: bool) {
        if self.tour > 0 {
            return;
        }
        let dy=u.input_mut(|i|{
            if ctrl && !i.modifiers.ctrl {return 0.;}
            let dy=i.raw_scroll_delta.y;
            if !ctrl || dy!=0. {i.smooth_scroll_delta.y=0.;}
            dy
        });
        if dy==0. {return;}
        let albums=self.mode==Albums;
        let current=if albums{self.album_width}else{self.density};
        let next=wheel_size(current,dy,albums,self.layout.width);
        if next!=current{
            if albums{self.album_width=next;}else{self.density=next;}
            self.save_settings();
            u.ctx().request_repaint();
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
        self.arrange_grid(width,None)
    }
    fn arrange_grid(&mut self, width:f32, rail:Option<(f32,f32)>) {
        let style=self.layout_scope().map(|s| self.layouts[s]).unwrap_or_default();
        let variable=style!=mosaic::Style::Grid;
        let cols = (((width + mosaic::GAP) / (self.density + mosaic::GAP)).floor() as usize).max(1);
        if self.layout.cols == cols && self.layout.width == width && self.layout.style==style
            && (rail.is_some() || !self.layout.grid.blending()) {
            return;
        }
        let old = self.layout.restore.take().and_then(|(id,y)|
            self.filtered.iter().position(|&i| self.photos[i].id==id).map(|j|(j,y))
        ).or_else(|| {
            if self.layout.jump.is_some() {None}
            else if rail.is_some() && !variable {self.layout.rail_anchor().or_else(||self.layout.anchor())}
            else {self.layout.anchor()}
        });
        let grid=mosaic::GridRows::new(width,self.density,if variable {None}else{rail});
        let stride=grid.stride(cols);
        let mut lay = LayoutData {
            cols,
            width,
            cell: grid.pitch - mosaic::GAP,
            grid,
            style,
            tiles: Vec::with_capacity(if variable {self.filtered.len()} else {0}),
            jump: self.layout.jump,
            ..Default::default()
        };
        lay.height=self.album_banner(width);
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
            lay.grid.group(i,end,old.map(|v|v.0));
            while i < end {
                let y=lay.height;
                let stop = if variable {
                    lay.band(i,end-i,|k| self.photos[self.filtered[i+k]].aspect)
                } else {
                    lay.height+=lay.grid.advance(i);
                    (i+stride).min(end)
                };
                if let Some((j,offset))=old.filter(|&(j,_)| i<=j && j<stop) {
                    lay.jump=Some((lay.tile(j,i,y).center().y-offset).max(0.));
                }
                lay.rows.push((i,stop,y,String::new()));
                i = stop;
            }
            lay.height += 7.;
        }
        self.layout = lay;
    }
    pub(crate) fn empty_state(&mut self, ui: &mut Ui) {
        let prompt = self.mode == Visual && self.rank.is_none() && self.reference.is_none();
        let query = !self.search.trim().is_empty() && !prompt;
        let (title, hint) = if query && self.work.scope=="资料库" {
            if self.work.ocr_indexed {
                ("没有匹配的文字或文件", "试试更短的关键词，或检查分类筛选")
            }else if self.missing_component("文字依赖/") {
                ("文字识别组件缺失", "请在相册管理中查看「索引与组件」")
            }else if flag(&self.work.info["job"]["running"]) && self.work.info["job"]["kind"]=="文字识别" {
                ("正在识别图片文字", "处理完成后会更新搜索结果")
            }else{
                ("暂无已识别的图片文字", "点「识别图片文字」处理截屏、票据和文档，受保护的证件会跳过")
            }
        } else if query {
            let message = match self.mode {
                People if self.person.is_empty() => "没有找到匹配的人物",
                Albums => "没有找到匹配的相册",
                _ => "没有匹配的照片或视频",
            };
            (message, "试试更短的关键词，或减少筛选条件")
        } else {
            match self.mode {
                Visual if self.reference.is_some() && self.busy=="visual" => ("正在查找相似照片", "仅在本机比对已分析的照片"),
                Visual if self.reference.is_some() => ("暂无可比对的照片", "请检查画面分析进度或更换参考图"),
                Visual if prompt && self.missing_component("画面搜索/") => ("暂时无法分析新照片", "仍可在全部照片中搜索文件名、地点和日期"),
                Visual if prompt => ("想找什么画面？", "输入画面描述，或按 Ctrl+V 粘贴一张参考图"),
                Visual => ("没有找到相似画面", "试试其他关键词，或等待画面分析完成"),
                Favorites => ("还没有收藏", "打开照片，点爱心或按 F 就能收藏"),
                Videos => ("还没有视频", "图库中的视频会在这里显示"),
                Docs => ("暂无疑似证件", "识别出的证件照片会在这里显示"),
                Trash => ("回收站是空的", "移入这里的文件会保留 30 天"),
                People if self.missing_component("人物/") => ("人物分析组件缺失", "请在相册管理中查看「索引与组件」"),
                People => ("暂无人物照片", "人物分析完成后，照片会按人物分组显示"),
                Albums => ("还没有相册", "图库里的照片会按所在目录分组"),
                All if self.scope_album()==Some("smart") => ("暂时没有符合规则的照片或视频", "可在「视图」中编辑规则，或调整照片的标签和评分"),
                All if self.scope_album()==Some("book") => ("这本相册还是空的", "在「全部照片」中选好照片或视频，再点「加入相册」"),
                _ => ("这里还没有照片或视频", "可在「相册管理」中扫描新增文件"),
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
                let page=if query||self.mode==Visual{"搜索"}else{NAV.iter().find(|x|x.0==self.mode).map_or("",|x|x.1)};
                crate::icons::draw(u.painter(),r.center(),27.,accent(u),page);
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
    fn album_banner(&self,width:f32)->f32{
        if self.scope_album().is_some() && self.mode==All && !self.filtered.is_empty() {
            (width*0.345).clamp(148.,316.)+20.
        }else{0.}
    }
    fn grid(&mut self, u: &mut Ui, rail:Option<(f32,f32)>) {
        if self.mode == Visual && self.rank.is_none() || self.filtered.is_empty() {
            self.empty_state(u);
            return;
        }
        if self.dialog.kind.is_empty() && !u.ctx().memory(|m| m.any_popup_open()) {
            self.wheel(u, true)
        }
        let names = self.order() == 2;
        let width=u.available_width()-if names && self.rank.is_none(){63.}else{1.};
        self.arrange_grid(width,rail);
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
        let banner=self.album_banner(width);
        let mut open = None;
        self.flights.grid(u.ctx());
        let allow=self.dialog.kind.is_empty() && self.tour==0 && !u.ctx().memory(|m|m.any_popup_open());
        if u.input(|i|i.pointer.any_pressed() || !i.focused || i.key_pressed(Key::Escape)){self.flights.lift=None;}
        // A long press owns the gesture until release. Do not let ScrollArea
        // drag the source row or apply kinetic scrolling at the same time.
        let holding=self.flights.lift.is_some() || self.flights.cancelled_hold;
        u.horizontal_top(|u| {
            let jumped=self.layout.jump.is_some();
            let mut scroll = ScrollArea::vertical()
                .id_salt(("grid", self.tour > 0))
                .enable_scrolling(!holding)
                .max_width(if names{width+11.}else{width})
                .auto_shrink([false, false]);
            if !names&&self.layout.marks.len()>1&&h>=90.{
                scroll=scroll.scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
            }
            if let Some(y) = self.layout.jump.take() {
                scroll = scroll.vertical_scroll_offset(y)
            }
            let mut pinned = None;
            let mut change_day = None;
            let out = scroll.show_viewport(u, |u, v| {
                Self::scroll_keys(u, !holding && self.tour == 0 && self.dialog.kind.is_empty());
                let shelf=if self.selecting {u.ctx().data(|d|d.get_temp::<Rect>(Id::new("glass shelf")))}else{None};
                u.set_min_size(vec2(width, self.layout.height+shelf.map_or(0.,|r|r.height()+30.)));
                let origin = u.min_rect().min;
                if banner>0. && v.min.y<banner {
                    let hero=Rect::from_min_size(origin,vec2(width,banner-20.));
                    let offset=v.min.y*0.25;
                    let name=if self.album.is_empty(){&self.work.scope}else{&self.album};
                    let cover=self.flights.covers.get(name).and_then(|id|self.index.get(id)).copied().filter(|&i|self.photos[i].in_album(name))
                        .or_else(||self.album_cards.iter().find(|row|row.0==*name).and_then(|row|self.index.get(&row.1)).copied())
                        .unwrap_or(self.filtered[0]);
                    let mut pane=u.new_child(UiBuilder::new().max_rect(hero));
                    pane.set_clip_rect(u.clip_rect().intersect(hero));
                    let id=&self.photos[cover].id;
                    if let Some(ids)=self.collage(name).cloned().filter(|_|!self.images.mask_docs||!["卡证","证件","卡包","钱包"].iter().any(|x|album_label(name).contains(x))){
                        let w=(hero.width()-12.)/4.;
                        for (j,key) in ids.iter().enumerate(){
                            let tile=Rect::from_min_size(hero.min+vec2(j as f32*(w+4.),offset),vec2(w,hero.height()));
                            thumb(&pane,&mut self.images,key,tile,None);
                        }
                    }else if self.images.masked(id) || self.images.mask_docs && ["卡证","证件","卡包","钱包"].iter().any(|x|album_label(name).contains(x)){
                        pane.painter().rect_filled(hero,18,pane.visuals().faint_bg_color);
                        document_mask(&pane,Rect::from_center_size(hero.center(),Vec2::splat(96.)));
                    }else{
                        let path=self.images.resource("/thumb/",id);
                        let fit=self.images.original("/fit/1600x1000/",id);
                        let high=if !self.photos[cover].video && !self.images.enhanced.contains_key(id) && !self.images.failed(&fit) {
                            self.images.set_pair(&fit,"");
                            self.images.image(fit)
                        }else{None};
                        if let Some((tex,size))=high.or_else(||self.images.image(path)){
                            let uv_size=hero.size()*(size/hero.size()).min_elem()/size;
                            let mid=pos2(0.5,0.5-(offset/hero.height()*uv_size.y).min((1.-uv_size.y)*0.5));
                            pane.painter().add(egui::epaint::RectShape::filled(hero,18,Color32::WHITE).with_texture(tex,Rect::from_center_size(mid,uv_size)));
                        }
                    }
                }
                self.flow.begin(u.ctx(),(self.layout.cols,self.layout.style as usize,self.collapsed),v.min.y);
                let fit=motion::value(u.ctx(),Id::new("fit tiles"),self.fit_tiles as u8 as f32,0.22);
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
                        heading(18.),
                        if names {accent(u)} else {u.visuals().text_color()},
                    );
                    if !place.is_empty() {
                        painter.text(r.right_center() + vec2(15., 0.), Align2::LEFT_CENTER,
                            place, FontId::proportional(13.), muted(u));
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
                let mix=if lay.grid.blending() {
                    // The incoming column is progressively uncovered within
                    // the grid, never in the timeline or window margin.
                    clip.max.x=clip.max.x.min(origin.x+width);
                    photo_mix(u.ctx(),lay.grid.mix)
                }else{0.};
                u.set_clip_rect(clip);
                self.flights.bounds=Some(clip);
                let mut returning=None;
                let unfolding=self.flights.book.as_ref().and_then(|(name,cover,_,at,reverse)|{
                    if *reverse || name!=&self.album || at.elapsed().as_millis()>=480 {return None;}
                    let t=flights::step(u.ctx(),*at,0.48);
                    (t<1.).then_some((*cover,t))
                });
                let opacity=u.painter().opacity();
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
                    let scale=lay.grid.scale(*a);
                    if scale<1. {
                        if scale<0.16 {continue;}
                        let row=lay.tile(*a,*a,*y).translate(origin.to_vec2());
                        let mut bounds=clip;
                        bounds.min.y=bounds.min.y.max(row.top());
                        bounds.max.y=bounds.max.y.min(row.bottom());
                        u.set_clip_rect(bounds);
                        u.multiply_opacity(((scale-0.16)/0.84).clamp(0.,1.));
                    }
                    let (next,stop)=lay.grid.paired(*a,*b);
                    for col in 0..(*b-*a).max(stop-next) {
                        let old=(*a+col<*b).then_some(*a+col);
                        let new=(next+col<stop).then_some(next+col);
                        let r = lay.tile(*a+col,*a,*y).translate(origin.to_vec2());
                        // Exactly one interactive ID per photo, even where a
                        // wrapping photo is visible in two slots for a moment.
                        let Some(j)=(if mix<0.5 {old}else{new}) else {
                            if mix>0. && mix<1. && r.intersects(clip) {
                                if let Some(i)=old.or(new) {
                                    let alpha=u.painter().opacity();
                                    u.multiply_opacity(if old.is_some(){1.-mix}else{mix});
                                    tile_thumb(u,&mut self.images,&self.photos[self.filtered[i]].id,r,None,fit);
                                    u.set_opacity(alpha);
                                }
                            }
                            continue;
                        };
                        let p = &self.photos[self.filtered[j]];
                        if !r.intersects(clip) {
                            if !self.images.masked(&p.id) && lay.style!=mosaic::Style::Grid && r.intersects(clip.expand2(vec2(0.,80.))) {
                                self.images.image(self.images.resource("/thumb/",&p.id));
                            }
                            continue;
                        }
                        let response = u
                            .interact(r.intersect(clip), u.id().with(&p.id), Sense::click())
                            .on_hover_cursor(CursorIcon::PointingHand);
                        if self.dialog.kind.is_empty() && self.tour == 0 && !self.selecting && self.flights.lift.is_none() && !u.input(|i|i.pointer.primary_down()) {
                            response.clone().on_hover_text(&p.name);
                        }
                        let r=self.flow.tile(j,r);
                        let r=self.flights.tile(u.ctx(),&p.id,r);
                        // Use the tile's click response so a gesture cannot both open and toggle it.
                        let preview=self.selecting && allow && self.tour==0;
                        let preview_press=preview && u.input(|i|i.pointer.press_origin().is_some_and(|pt|preview_target(r).contains(pt)));
                        let preview_click=preview && response.clicked() && response.interact_pointer_pos().is_some_and(|pt|preview_target(r).contains(pt));
                        if allow && !holding && !preview_press && self.flights.lift.is_none() && u.input(|i|i.focused && i.pointer.primary_down() && i.pointer.press_origin().is_some_and(|x|r.intersect(clip).contains(x))) && (!self.selecting||self.selection.contains(&p.id)){
                            let (dt,pos)=u.input(|i|(i.time-i.pointer.press_start_time().unwrap_or(i.time),i.pointer.interact_pos().unwrap_or(r.center())));
                            if dt>=0.27 && response.is_pointer_button_down_on(){
                                motion::seed(u.ctx(),Id::new(("held pictures",&p.id)),0.);
                                self.flights.lift=Some((p.id.clone(),pos,self.selecting));
                            }else if dt<0.27{u.ctx().request_repaint_after(Duration::from_millis(25));}
                        }
                        if let Some((cover,t))=unfolding{
                            let from=flights::folded(cover,clip,r);
                            tile_thumb(u,&mut self.images,&p.id,flights::blend(from,r,t),None,fit);
                            continue;
                        }
                        let selected=self.selection.contains(&p.id);
                        let r=pick_rect(u,response.id,r,selected);
                        if self.tour==48 && self.guide_item.as_ref()==Some(&p.id) && clip.contains_rect(r) {
                            self.focus_rect=Some(r);
                        }
                        let corner=thumb_radius(r,false);
                        if self.flights.still.as_ref().is_some_and(|(key,..)|key==&p.id) {
                            returning=Some((j,r));
                            continue;
                        }
                        if old==new || mix==0. || mix==1. {
                            tile_thumb(u, &mut self.images, &p.id, r, None, fit);
                        } else {
                            let alpha=u.painter().opacity();
                            if let Some(i)=old {
                                if new.is_none(){u.multiply_opacity(1.-mix);}
                                tile_thumb(u,&mut self.images,&self.photos[self.filtered[i]].id,r,None,fit);
                            }
                            if let Some(i)=new {
                                u.multiply_opacity(mix);
                                tile_thumb(u,&mut self.images,&self.photos[self.filtered[i]].id,r,None,fit);
                            }
                            u.set_opacity(alpha);
                        }
                        if let Some(glass)=shelf.filter(|s|s.intersects(r)) {
                            if !self.images.masked(&p.id) {
                                let key=self.images.resource("/thumb/",&p.id);
                                if let Some(meta)=self.images.mist.get_mut(&key){
                                    let tex=meta.texture.get_or_insert_with(||u.ctx().load_texture("shelf tint",meta.tint.clone(),TextureOptions::LINEAR));
                                    let clip=glass.shrink2(vec2(8.,2.)).intersect(u.clip_rect());
                                    u.painter().with_clip_rect(clip).add(egui::epaint::RectShape::filled(r,corner,Color32::WHITE).with_texture(tex.id(),Rect::from_min_max(Pos2::ZERO,pos2(1.,1.))));
                                }
                            }
                        }
                        if self.favorites.contains(&p.id) && !self.images.masked(&p.id) {
                            let center = if self.selecting && (p.video||names) {r.left_bottom()+vec2(19.,-19.)}else if p.video || names {r.right_top()+vec2(-19.,19.)} else {r.right_bottom()-vec2(19.,19.)};
                            u.painter().circle_filled(center, 12., Color32::from_black_alpha(125));
                            crate::icons::draw(u.painter(),center,15.,Color32::WHITE,"已收藏");
                        }

                        let t =
                            u.ctx()
                                .animate_bool_with_time(response.id, response.hovered(), if self.aurora {0.23}else{0.12});
                        if t > 0. {
                            if self.aurora {
                                if response.hovered(){aurora::beam(u.painter(),r,t,corner);}
                                u.painter().rect_stroke(r,corner,Stroke::new(2.2_f32,Color32::from_rgb(128,167,255).gamma_multiply(t)),StrokeKind::Inside);
                            }else{glow(u, r, t, corner)}
                        }
                        pick_mark(u,response.id,r,corner,selected,self.selecting,self.frost,self.aurora);
                        if p.video || names && self.rank.is_none() {
                            let mut caption = if p.video {
                                if p.secs==0 {"视频".to_owned()}else{viewer::clock(p.secs as f64)}
                            } else {
                                String::new()
                            };
                            let r2 = if names && self.rank.is_none() {
                                if p.video {caption.push_str("  ");}
                                Rect::from_min_max(r.left_bottom() + vec2(6., -32.), r.max - vec2(6., 6.))
                            } else {
                                let width = u.painter().layout_no_wrap(caption.clone(),
                                    FontId::proportional(12.),Color32::WHITE).size().x + 33.;
                                Rect::from_min_max(r.max - vec2(width+8., 32.), r.max - vec2(8., 8.))
                            };
                            u.painter().rect_filled(r2, 10, Color32::from_black_alpha(169));
                        let r2=if p.video{
                            crate::icons::draw(&u.painter_at(r2),r2.left_center()+vec2(13.,0.),13.,Color32::WHITE,"幻灯片");
                            Rect::from_min_max(r2.min+vec2(15.,0.),r2.max)
                        }else{r2};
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
                                let maxw = r2.width() - measure(&caption);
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
                        if preview {
                            let hit=preview_target(r);
                            let over=response.hovered() && u.ctx().pointer_hover_pos().is_some_and(|p|hit.contains(p));
                            let radius=(hit.width()*0.36).min(13.);
                            u.painter().circle_filled(hit.center(),radius,Color32::from_black_alpha(if over{211}else{144}));
                            crate::icons::draw(u.painter(),hit.center(),radius*1.36,Color32::WHITE,"放大查看");
                            if over{response.clone().on_hover_text("放大查看，保留选择");}
                        }
                        if mark==Some(j) {
                            return_highlight(u,r,corner);
                        }
                        let held=self.flights.lift.as_ref().is_some_and(|(k,..)|k==&p.id) && !response.secondary_clicked();
                        if allow && !self.flights.cancelled_hold && !held && (response.clicked() || response.secondary_clicked()) {
                            if preview_click {
                                if !p.video{self.flights.still=Some((p.id.clone(),r,Instant::now()));}
                                open=Some(j);
                            }else if response.secondary_clicked()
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
                                    }else if self.selection.is_empty(){
                                        self.selecting=false;self.anchor_pick=None;
                                    }
                                }
                            } else {
                                if !p.video{self.flights.still=Some((p.id.clone(),r,Instant::now()));}
                                open = Some(j)
                            }
                        }
                    }
                    if scale<1. {
                        u.set_clip_rect(clip);
                        u.set_opacity(opacity);
                    }
                }
                // Draw the moving photo last so later grid cells never cut into it.
                if let Some((j,r))=returning {
                    let key=&self.photos[self.filtered[j]].id;
                    tile_thumb(u,&mut self.images,key,r,None,fit);
                    if mark==Some(j) {return_highlight(u,r,thumb_radius(r,false));}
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
            if allow && self.layout.jump.is_none() {
                self.layout.jump=self.flights.edge_scroll(u,out.inner_rect,out.state.offset.y,
                    out.content_size.y-out.inner_rect.height());
            }
            self.flights.lifted(u,&mut self.images,&self.selection,allow,out.inner_rect,out.state.offset.y);
            let y=out.state.offset.y;
            if jumped || !allow || self.searching || self.selecting || y<=1. {
                self.layout.pace=Default::default();
            } else if (y-self.layout.top).abs()>=0.1 {
                let now=u.input(|i|i.time);
                self.layout.pace.sample(now,y-self.layout.top);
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
            if !names {
                if self.layout.marks.len()<2 || h<90. {return;}
                let view=out.inner_rect;
                let gutter=Rect::from_min_max(pos2(view.right()-18.,view.top()+18.),pos2(view.right()+18.,view.bottom()-18.));
                self.mark("索引",gutter);
                let id=u.id().with("month float");
                let c=u.ctx().clone();
                let pointer=c.input(|i|i.pointer.hover_pos());
                let near=pointer.is_some_and(|pt|pt.x>=view.right()-58.&&pt.x<=view.right()+40.&&pt.y>=view.top()&&pt.y<=view.bottom());
                let enabled=self.flights.lift.is_none()&&self.dialog.kind.is_empty()&&!c.memory(|m|m.any_popup_open())&&self.view.is_none();
                let tracking=c.is_being_dragged(id);
                let shown=enabled&&if self.tour>0 {self.tour==20 && !self.guide_menu}else{near||tracking||c.drag_stopped_id()==Some(id)};
                let t=motion::value(&c,id.with("visible"),if shown{1.}else{0.},0.17);
                if t<=0. && !shown{return;}
                u.set_clip_rect(u.clip_rect().union(gutter));
                let b=u.interact(gutter,id,if shown{Sense::click_and_drag()}else{Sense::hover()}).on_hover_cursor(CursorIcon::PointingHand);
                let line=gutter.shrink2(vec2(0.,12.));
                let count=self.layout.marks.len()-1;
                let mut which=active;
                // On the release frame egui no longer reports is_being_dragged.
                // Commit the release position, even if it left the narrow rail.
                let released=enabled && b.drag_stopped_by(PointerButton::Primary);
                if released || shown&&(b.hovered()||tracking||b.is_pointer_button_down_on()||b.clicked()){
                    let release_pos=released.then(||c.input(|i|i.events.iter().rev().find_map(|e|match e {
                        Event::PointerButton{pos,button:PointerButton::Primary,pressed:false,..}=>Some(*pos),
                        _=>None,
                    }))).flatten();
                    if let Some(pt)=release_pos.or(b.interact_pointer_pos()).or(pointer){
                        which=month_at(pt.y,line,count);
                        if released||b.is_pointer_button_down_on()||tracking||b.clicked(){
                            self.layout.jump=Some(self.layout.marks[which].1);
                            c.request_repaint();
                        }
                    }
                }
                let (label,target)=&self.layout.marks[which];
                let row=self.layout.rows.partition_point(|r|r.2<*target);
                let photo=self.layout.rows.get(row).and_then(|r|self.filtered.get(r.0)).map(|&j|&self.photos[j].id);
                let y=line.top()+which as f32/count as f32*line.height();
                let x=view.right()-7.+(1.-t)*8.;
                let bubble=Rect::from_center_size(pos2(x-73.,y),vec2(112.,48.));
                let mut layer=u.new_child(UiBuilder::new().max_rect(bubble));
                layer.set_clip_rect(c.screen_rect());layer.multiply_opacity(t);
                let paint=layer.painter();
                let tint=accent(u);
                paint.vline(x,line.y_range(),Stroke::new(3_f32,Color32::from_black_alpha(70)));
                paint.vline(x,line.y_range(),Stroke::new(1_f32,Color32::from_white_alpha(200)));
                paint.circle_filled(pos2(x,y),9.,Color32::from_black_alpha(85));
                paint.circle_filled(pos2(x,y),if tracking{7.5}else{6.},tint);
                paint.rect_filled(bubble.translate(vec2(0.,2.)),14,Color32::from_black_alpha(42));
                let bg=u.visuals().window_fill.to_srgba_unmultiplied();
                paint.rect_filled(bubble,14,Color32::from_rgba_unmultiplied(bg[0],bg[1],bg[2],219));
                paint.rect_stroke(bubble,14,Stroke::new(1_f32,Color32::from_white_alpha(55)),StrokeKind::Inside);
                let tile=Rect::from_min_size(bubble.min+vec2(6.,6.),Vec2::splat(36.));
                if let Some(key)=photo{thumb(&layer,&mut self.images,key,tile,None);}
                let (year,month)=label.split_once('-').unwrap_or(("未知",""));
                let ink=u.visuals().text_color();
                paint.text(bubble.min+vec2(50.,14.),Align2::LEFT_CENTER,format!("{year} 年"),heading(13.),ink);
                paint.text(bubble.min+vec2(50.,32.),Align2::LEFT_CENTER,if month.is_empty(){"日期".to_owned()}else{format!("{month} 月")},FontId::proportional(13.),ink);
                return;
            }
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
                }
            });
        });
        if let Some(i) = open {
            self.open(i, self.selecting)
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
        if height >= 825. { assert!(list >= 9.*h + 8.*NAV_GAP + 48.); }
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

// Reserve space for controls actually painted in this pass. A hidden
// filmstrip or a different page must not leave a stale bottom offset.
pub(super) fn reserve_notice_space(c:&Context,top:f32) {
    let pass=c.cumulative_pass_nr();
    let inset=notice_inset(c).max(c.screen_rect().bottom()-top+16.);
    c.data_mut(|d|d.insert_temp(Id::new("notice clearance"),(pass,inset)));
}
// Even on the first frame of a slide-in, keep the whole card above the controls.
pub(super) fn notice_offset(c:&Context, margin:f32, appear:f32)->f32 {
    let clearance=notice_inset(c);
    if clearance>42. { -clearance-appear*18. } else { -margin+(1.-appear)*18. }
}
fn notice_inset(c:&Context)->f32 {
    let pass=c.cumulative_pass_nr();
    c.data(|d|d.get_temp::<(u64,f32)>(Id::new("notice clearance")))
        .filter(|(frame,_)|*frame==pass).map_or(42.,|(_,v)|v)
}

// Keep the text in a single measured row. A nested vertical Ui in a
// button-height horizontal layout would pin the text to its top edge.
fn notice_body(u:&mut Ui,text:&str,width:f32,limit:f32)->Rect {
    let galley=WidgetText::from(RichText::new(text).line_height(Some(22.)))
        .into_galley(u,Some(TextWrapMode::Wrap),width-14.,TextStyle::Body);
    let height=galley.size().y.min((limit/22.).floor()*22.);
    let overflow=galley.size().y>height;
    let w=if overflow {width} else {galley.size().x};
    let (body,_)=u.allocate_exact_size(vec2(w,height.max(22.)),Sense::hover());
    // Center the visible glyphs, not the font line box: the Windows CJK
    // fallback reserves extra space below its baseline. Keep selectable text.
    let ink=galley.mesh_bounds;
    let adjust=if !overflow && ink.is_finite() && ink.is_positive() {
        (height*0.5-ink.center().y).clamp(-4.,4.)
    }else{0.};
    let mut inner=u.new_child(UiBuilder::new().max_rect(body.translate(vec2(0.,adjust))).layout(Layout::top_down(Align::Min)));
    if overflow {
        let out=ScrollArea::vertical().id_salt(("notice",text))
            .min_scrolled_height(height).max_height(height)
            .show(&mut inner,|u|u.add(Label::new(galley)));
        crate::panels::scroll_edges(u,out.inner_rect,out.state.offset.y,out.content_size.y);
    }else{
        inner.add(Label::new(galley));
    }
    body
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
                assert_eq!(notice_inset(c),42.);
                reserve_notice_space(c,c.screen_rect().bottom()-52.);
                reserve_notice_space(c,c.screen_rect().bottom()-126.);
                assert_eq!(notice_inset(c),142.);
                Area::new("notice-test".into())
                    .anchor(Align2::CENTER_BOTTOM, vec2(0., -notice_inset(c)))
                    .show(c, |u| {
                        let reply=Frame::popup(u.style()).inner_margin(Margin::symmetric(16,13))
                            .show(u, |u|notice_body(u,&msg,352.,154.));
                        let body=reply.inner;
                        let center=reply.response.rect.center();
                        assert!(reply.response.rect.contains_rect(body));
                        assert!((center.y-body.center().y).abs()<0.6);
                        assert!((center.x-body.center().x).abs()<0.6);
                        height=body.height();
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

// Exact modifiers: egui also mirrors Ctrl into command on Windows.
// egui's wants_keyboard_input also covers ordinary buttons. Only an editor,
// focused drag value or IME should reserve navigation keys from the gallery.
pub(super) fn keyboard_owned(c:&Context)->bool {
    if c.input(|i|i.events.iter().any(|e|matches!(e,Event::Ime(ImeEvent::Preedit(_)|ImeEvent::Commit(_))))) {return true;}
    let Some(id)=c.memory(|m|m.focused()) else {return false;};
    // Auto IDs can be reused by a button after the editor disappears.
    c.read_response(id).is_some_and(|r|r.enabled() && r.sense.senses_drag())
}
pub(super) fn keyboard_outline(c:&Context) {
    let key=Id::new("desktop keyboard focus visibility");
    let toggle=c.input(|i|if i.pointer.any_pressed(){Some(false)}else if i.key_pressed(Key::Tab){Some(true)}else{None});
    let show=c.data_mut(|d|{
        if let Some(on)=toggle {d.insert_temp(key,on);}
        d.get_temp::<bool>(key).unwrap_or(false)
    });
    if !show || !c.input(|i|i.focused) {return;}
    let Some(id)=c.memory(|m|m.focused()) else {return;};
    let Some(r)=c.read_response(id).filter(|r|r.enabled() && r.interact_rect.is_positive()) else {return;};
    let p=c.layer_painter(r.layer_id);
    let rect=r.interact_rect.expand(2.);
    let rounding=(rect.height()*0.25).clamp(3.,12.) as u8;
    let ink=c.style().visuals.hyperlink_color;
    p.rect_stroke(rect,rounding,Stroke::new(3_f32,if c.style().visuals.dark_mode {Color32::BLACK}else{Color32::WHITE}),StrokeKind::Middle);
    p.rect_stroke(rect,rounding,Stroke::new(1.8_f32,ink),StrokeKind::Middle);
}
pub(super) fn shortcut(c:&Context,key:Key,want:Modifiers)->bool {
    c.input(|i|!i.events.iter().any(|e|matches!(e,Event::Ime(_))) &&
        i.events.iter().any(|e|matches!(e,Event::Key{key:k,pressed:true,repeat:false,modifiers:m,..}
            if *k==key && m.alt==want.alt && m.ctrl==want.ctrl && m.shift==want.shift
                && !m.mac_cmd && (!m.command || m.ctrl))))
}
#[test]
fn exact_shortcuts_ignore_repeats_and_composition() {
    let ctx=Context::default();
    let check=|mods,repeat,ime|{
        let mut raw=RawInput::default();
        raw.events.push(Event::Key{key:Key::F,physical_key:None,pressed:true,repeat,modifiers:mods});
        if ime { raw.events.push(Event::Ime(egui::ImeEvent::Enabled)); }
        let mut hit=false;
        let _=ctx.run(raw,|c|hit=shortcut(c,Key::F,Modifiers::CTRL));
        hit
    };
    assert!(check(Modifiers::CTRL|Modifiers::COMMAND,false,false));
    assert!(!check(Modifiers::CTRL,true,false));
    assert!(!check(Modifiers::CTRL|Modifiers::ALT,false,false));
    assert!(!check(Modifiers::CTRL,false,true));
}

pub fn document_mask(ui:&Ui,r:Rect){
    document_mask_at(ui,r,thumb_radius(r,false));
}
fn document_mask_at(ui:&Ui,r:Rect,radius:u8){
    let p=ui.painter_at(r);
    // The photo is deliberately absent. Frost may reveal the theme backdrop only.
    let ink=accent(ui);
    let side=r.size().min_elem();
    let base=if frost::active(ui) {
        if ui.visuals().dark_mode {Color32::from_rgba_unmultiplied(62,61,65,170)}
        else {Color32::from_white_alpha(140)}
    }else{ui.visuals().panel_fill.to_opaque().lerp_to_gamma(ink.to_opaque(),0.085)};
    p.rect_filled(r,radius,base);
    let h=(side*0.167).min(32.);
    let line=Stroke::new((h*0.126).clamp(0.8,4.),ink);
    let center=r.center();
    let at=|x:f32,y:f32|center+vec2(x*h,y*h);
    // One closed contour, including both shoulder joints. The head is independent.
    let mut outline=vec![at(-1.,1.),at(-1.,-1.),at(1.,-1.),at(1.,1.)];
    outline.extend((0..=32).map(|i|{
        let a=std::f32::consts::PI*i as f32/32.;
        at(0.64*a.cos(),1.-0.57*a.sin())
    }));
    p.add(Shape::closed_line(outline,line));
    p.circle_stroke(at(0.,-0.25),h*0.406,line);
}
#[test]
fn header_actions_share_hit_targets_and_only_paint_icons_at_rest(){
    let ctx=Context::default();
    let output=ctx.run(RawInput::default(),|c|{
        CentralPanel::default().frame(Frame::NONE).show(c,|u|{
            toolbar(u,|u|{
                let search=header_tool(u,"搜索","搜索");
                let select=header_action(u,"选择","选择",true);
                assert_eq!(search.rect.size(),Vec2::splat(38.));
                assert_eq!(search.rect.size(),select.rect.size());
                assert_eq!(search.rect.center().y,select.rect.center().y);
                assert!(!search.rect.intersects(select.rect));
            });
        });
    });
    assert!(!output.shapes.iter().any(|s|matches!(&s.shape,Shape::Circle(c) if c.radius>12. && c.fill!=Color32::TRANSPARENT)));
}

#[test]
fn people_and_photo_selection_share_the_same_inset() {
    let ctx=Context::default();
    let cell=Rect::from_min_size(pos2(30.,55.),vec2(190.,190.));
    let _=ctx.run(RawInput::default(),|c|{
        CentralPanel::default().show(c,|u|{
            let plain=pick_rect(u,Id::new("plain"),cell,false);
            let face=pick_rect(u,Id::new("face"),cell,true);
            let photo=pick_rect(u,Id::new("photo"),cell,true);
            assert_eq!(plain,cell);
            assert_eq!(face,photo);
            assert_eq!(face.center(),cell.center());
            assert!(face.width()<cell.width()*0.94 && face.width()>cell.width()*0.88);
        });
    });
}

#[test]
fn document_previews_skip_texture_loads_but_allow_opt_out(){
    let ctx=Context::default();
    let mut images=Images::new(ctx.clone());
    images.documents.insert("doc".into());
    assert!(images.masked("doc?v=x"));
    assert!(!images.masked("other"));
    let out=ctx.run(RawInput::default(),|c|{
        CentralPanel::default().show(c,|u|{
            thumb(u,&mut images,"doc",Rect::from_min_size(pos2(20.,20.),Vec2::splat(120.)),None);
        });
    });
    assert!(out.shapes.iter().any(|s|matches!(s.shape,Shape::Circle(_))));
    assert!(out.shapes.iter().any(|s|matches!(&s.shape,Shape::Path(path) if path.closed && path.points.len()>=32)));
    images.mask_docs=false;assert!(!images.masked("doc"));
}

fn month_at(y:f32,track:Rect,last:usize)->usize {
    (((y-track.top())/track.height().max(1.)).clamp(0.,1.)*last as f32).round() as usize
}
#[test]
fn month_position_clamps_and_rounds(){
    let r=Rect::from_min_size(pos2(20.,30.),vec2(30.,200.));
    for (y,i) in [(0.,0),(30.,0),(80.,1),(129.,2),(189.,3),(300.,4)]{assert_eq!(month_at(y,r,4),i);}
    assert_eq!(month_at(50.,r,0),0);
}

fn quick_filter(s:&str)->bool {filter_group(s)!=0 || matches!(s,"有地点"|"大文件")}
// Typed filters and the dropdown share the same mutually exclusive groups.
// Keep literal spacing while editing normal text. Last typed token wins.
fn merge_search_edit(previous:&str, edited:&str)->String {
    let mut filters=filter_terms(previous);
    for word in edited.split_whitespace().filter(|s|quick_filter(s)) {
        let group=filter_group(word);
        filters.retain(|old| old!=word && (group==0 || filter_group(old)!=group));
        filters.push(word.to_owned());
    }
    let mut text=search_words(edited);
    if !filters.is_empty() {
        if !text.is_empty(){text.push(' ');}
        text.push_str(&filters.join(" "));
    }
    text
}
#[test]
fn typed_filters_replace_only_their_own_group() {
    let mut q="已收藏 有地点".to_owned();
    for word in ["今天","近7天","昨天","昨天"] {q=merge_search_edit(&q,word);}
    assert_eq!(q,"已收藏 有地点 昨天");
    assert_eq!(merge_search_edit("","今天 昨天 今天"),"今天");
    assert_eq!(merge_search_edit(&q,"杭州  车站 "),"杭州  车站  已收藏 有地点 昨天");
    assert_eq!(merge_search_edit("仅视频 未收藏 昨天","今天 近7天 仅照片"),"未收藏 近7天 仅照片");
}
fn filter_terms(query:&str)->Vec<String>{
    let mut seen=HashSet::new();
    query.split_whitespace().filter(|s|quick_filter(s)&&seen.insert(*s)).map(str::to_owned).collect()
}
fn filter_chip(u:&mut Ui,text:&str,on:bool)->Response {
    let color=if on{accent(u)}else{u.visuals().text_color()};
    u.add(Button::new(RichText::new(text).color(color)).min_size(vec2(0.,35.)).corner_radius(16)
        .stroke(Stroke::NONE).fill(color.gamma_multiply(if on{0.15}else{0.055})))
}
#[test]
fn filter_summary_preserves_dates_and_deduplicates(){
    assert_eq!(filter_terms("海边 2026-12-01 已收藏 近7天 有地点 已收藏"),["已收藏","近7天","有地点"]);
    assert_eq!(toggle_filter("海边 近7天 仅视频","近30天"),"海边 仅视频 近30天");
}

fn search_words(q:&str)->String {
    let filters=filter_terms(q);
    if filters.is_empty(){return q.to_owned();}
    if let Some(prefix)=q.strip_suffix(filters.join(" ").as_str()){
        if prefix.is_empty(){return String::new();}
        if let Some(rest)=prefix.strip_suffix(' '){return rest.to_owned();}
    }
    q.split_whitespace().filter(|s|!quick_filter(s)).collect::<Vec<_>>().join(" ")
}
#[test]
fn filter_keeps_spaces_and_literal_names(){
    assert_eq!(search_words("长江  大桥  仅照片"),"长江  大桥 ");
    assert_eq!(search_words("昨天 仅视频"),"");
    assert_eq!(search_words("去年今天"),"去年今天");
}

#[test]
fn sidebar_and_controls_recover_after_theme_switches() {
    let c=Context::default();
    for theme in [1,2] {
        let mut classic=None;
        for (aurora,glass) in [(false,false),(true,false),(false,true),(true,false),(false,false)] {
            App::palette(&c,aurora,theme);
            frost::style(&c,glass);
            let _=c.run(RawInput::default(),|ctx|{
                CentralPanel::default().show(ctx,|u|{
                    let v=u.visuals();
                    let sample=(muted(u),accent(u),v.window_fill,v.widgets.hovered.weak_bg_fill,v.widgets.noninteractive.bg_fill);
                    if aurora {
                        for color in [sample.0,sample.1,sample.2,sample.3,sample.4] {assert!(color.b()>color.g());}
                    } else if glass {
                        for color in [sample.0,sample.1,sample.2,sample.3,sample.4] {assert!(color.r().abs_diff(color.b())<=7);}
                    } else {
                        assert_eq!(sample,*classic.get_or_insert(sample));
                        assert!(sample.1.g()>sample.1.b());
                    }
                });
            });
        }
    }
}

#[test]
fn menu_padding_survives_egui_popup_defaults(){
    for dark in [true,false] {
        let ctx=Context::default();
        App::palette(&ctx,false,if dark{2}else{1});
        let _=ctx.run(RawInput::default(),|c| {
            CentralPanel::default().show(c,|u|{
                u.spacing_mut().button_padding=vec2(2.,0.);
                menu_body(u,|u|{
                    let width=u.painter().layout_no_wrap("仅照片".into(),TextStyle::Button.resolve(u.style()),Color32::WHITE).size().x;
                    let chip=filter_chip(u,"仅照片",false).rect;
                    assert!(chip.width()>=width+23. && chip.height()>=35.);
                    let mut checked=false;
                    let option=u.add(option_switch(&mut checked,"遮挡疑似证件缩略图",false)).rect;
                    let play=slide_action(u).rect;
                    assert_eq!(option.size(),play.size());
                    assert!(option.height()>=38.);
                });
            });
        });
    }
}

// Drive the actual widgets without starting a gallery session, network or image decoder.
#[cfg(test)]
mod desktop_regressions {
    use super::*;
    #[test]
    fn playback_notice_ends_with_attempt_without_hiding_other_messages() {
        let mut app=fixture(&Context::default(),2);
        app.say_playback("本次播放失败");
        app.open(1,true);
        assert!(app.msg.is_empty() && app.until<=Instant::now());
        app.say_playback("已取消兼容播放");
        app.stop_player();
        assert!(app.msg.is_empty());
        app.say_playback("中止");
        app.say("导出完成");
        app.close_view();
        assert_eq!(app.msg,"导出完成");
        assert!(app.until>Instant::now());
    }
    #[test]
    fn new_reference_clears_stale_rejection_only() {
        let c=Context::default();
        let mut app=fixture(&c,1);
        app.go(Visual);
        app.reference_search(&c,None);
        assert!(!app.msg.is_empty());
        app.go(Visual);
        assert!(app.msg.is_empty());
        app.say("扫描完成");
        app.go(All);
        assert_eq!(app.msg,"扫描完成");
    }
    fn fixture(c:&Context,n:usize)->App {
        App::configure_fonts(c);
        let mut a=App::from_parts(c,0,false,Value::Null,Client::disconnected(),Images::with_workers(c.clone(),0));
        a.ready=true;
        for i in 0..n {
            let id=format!("fixture-{i}");
            let date=format!("{}-{:02}-12 08:00",2026-i/12,12-i%12);
            a.photos.push(Photo::new(&json!({"id":id,"date":date,"name":"test.jpg","path":"mock/test.jpg","width":640,"height":480})));
            a.index.insert(id,i);
        }
        for order in &mut a.orders { *order=(0..n).collect(); }
        a.rebuild();
        a
    }
    #[test]
    fn sidebar_icons_hold_one_axis_and_groups_track_the_panel() {
        for wide in [168.,216.] {
            let axis=rail_icon(Rect::from_min_size(pos2(29.,0.),vec2(46.,40.))).x;
            let mut last=0.;
            for i in 0..=100 {
                let progress=i as f32/100.;
                let width=lerp(NAV_RAIL..=wide,progress);
                let row=Rect::from_min_size(pos2(29.,explore_height(progress)),vec2(width-22.,40.));
                assert_eq!(rail_icon(row).x,axis);
                assert!((row.top()-(3.+32.*progress)).abs()<0.001);
                assert!(rail_text(width)>=last && rail_text(width)<=1.);
                last=rail_text(width);
            }
            assert_eq!(last,1.);
        }
    }
    #[test]
    fn folding_keeps_selection_attached_through_the_last_frame() {
        let c=Context::default();
        App::configure_fonts(&c);
        for n in 0..8 {
            let _=c.run(RawInput{time:Some(n as f64/15.),..Default::default()},|c|{
                let (w,folding)=sidebar_width(c,Id::new("test rail"),if n==0{216.}else{68.},None,148.);
                CentralPanel::default().show(c,|u|{
                    begin_navigation(u,Some("人物"),NavDrag::default(),folding);
                    u.add_space(explore_height((w-NAV_RAIL)/148.));
                    nav_row(false,u,"人物",true,None);
                    let id=u.id().with("nav track").with("current");
                    assert!(u.data(|d|d.get_temp::<f32>(id)).is_none(),"late glide at {n}");
                });
            });
        }
    }
    #[test]
    fn sidebar_reversal_and_drag_release_resume_from_the_visible_edge() {
        let c=Context::default();
        let paint=|time,target,drag|{
            let mut width=0.;
            let _=c.run(RawInput{time:Some(time),..Default::default()},|c|{
                width=sidebar_width(c,Id::new("rail"),target,drag,148.).0;
            });
            width
        };
        assert_eq!(paint(0.,216.,None),216.);
        let start=paint(0.05,68.,None);
        let mid=paint(0.17,68.,None);
        let turn=paint(0.18,216.,None);
        if motion::enabled() {
            assert_eq!(start,216.);
            assert!((mid-142.).abs()<0.01);
            assert_eq!(turn,mid);
        } else {
            assert_eq!((start,mid,turn),(68.,68.,216.));
        }
        assert_eq!(paint(0.5,216.,None),216.);
        assert_eq!(paint(0.52,216.,Some(96.)),96.);
        assert_eq!(paint(0.54,68.,None),if motion::enabled(){96.}else{68.});
        assert_eq!(paint(0.9,68.,None),68.);
    }
    #[test]
    fn grid_bottom_does_not_snap_at_the_column_boundary() {
        let c=Context::default();
        let mut a=fixture(&c,60);
        for p in &mut a.photos {p.date="2026-12-16".into();}
        a.density=115.;
        a.layouts[0]=mosaic::Style::Grid;
        a.rebuild();
        let mut last:Option<(f32,f32)>=None;
        for x in [0.,28.,55.,56.9,57.,57.1,72.,148.,80.,57.,56.9,0.] {
            a.arrange_grid(1238.+x,Some((x,148.)));
            let lay=&a.layout;
            assert_eq!(lay.cols,if x<57. {10}else{11});
            let (start,_,y,_)=lay.rows[5];
            let r=lay.tile(start,start,y);
            if x==0. || x==148. {assert!((r.width()-r.height()).abs()<0.01);}
            if let Some((old_x,old_y))=last {
                let dy:f32=r.bottom()-old_y;
                assert!(dy*(x-old_x)>=-0.01);
                if (x-old_x).abs()<1. {assert!(dy.abs()<0.1);}
            }
            last=Some((x,r.bottom()));
        }
    }
    #[test]
    fn grid_last_row_yields_space_without_covering_the_next_day() {
        let c=Context::default();
        let mut a=fixture(&c,26);
        for (i,p) in a.photos.iter_mut().enumerate() {
            p.date=if i<22 {"2026-12-16"} else {"2026-12-15"}.into();
        }
        a.density=115.;
        a.layouts[0]=mosaic::Style::Grid;
        a.rebuild();
        let mut last=f32::INFINITY;
        for x in [0.,10.,40.,70.,88.,88.9,89.,100.,148.] {
            a.arrange_grid(852.+x,Some((x,148.)));
            let lay=&a.layout;
            let next=lay.days[1];
            let title=lay.rows[next].2;
            assert!(title<=last+0.01);
            if x==89. {assert!((title-last).abs()<0.1);}
            for &(start,end,y,_) in &lay.rows[1..next] {
                let tile=lay.tile(end-1,start,y);
                assert!(tile.bottom()<=title && tile.right()<=lay.width+0.01);
                if tile.width()>0.01 {assert!((0.75..1.3).contains(&(tile.height()/tile.width())));}
            }
            last=title;
        }
    }
    #[test]
    fn sidebar_reflow_keeps_the_middle_of_a_scrolled_row_in_view() {
        let c=Context::default();
        let mut a=fixture(&c,110);
        for p in &mut a.photos {p.date="2026-12-16".into();}
        a.density=115.;
        a.layouts[0]=mosaic::Style::Grid;
        a.rebuild();
        a.arrange(1294.);
        a.layout.top=165.;
        a.layout.viewport=660.;
        a.layout.jump=None;
        let (id,y)=a.layout.rail_anchor().unwrap();
        assert_eq!(id,35);
        a.arrange_grid(1296.,Some((58.,148.)));
        let lay=&a.layout;
        let row=&lay.rows[4];
        assert!(row.0<=id && id<row.1);
        assert!((lay.tile(id,row.0,row.2).center().y-lay.jump.unwrap()-y).abs()<0.01);
    }
    #[test]
    fn fold_blends_slots_without_deforming_or_duplicating_targets() {
        let c=Context::default();
        let mut a=fixture(&c,102);
        for p in &mut a.photos {p.date="2026-12-16".into();}
        a.density=115.;
        a.layouts[0]=mosaic::Style::Grid;
        a.rebuild();
        let mut last:Option<Rect>=None;
        for step in (0..=148).chain((0..148).rev()) {
            let x=step as f32;
            a.arrange_grid(1238.+x,Some((x,148.)));
            let g=&a.layout;
            let r=g.tile(9,0,49.).translate(vec2(-x,0.));
            assert!((r.width()-r.height()).abs()<0.001);
            if let Some(prev)=last {
                assert!((r.left()-prev.left()).abs()<=1.01);
                assert!((r.width()-prev.width()).abs()<0.025);
            }
            last=Some(r);
            for wide in [false,true] {
                let mut cursor=0;
                for &(start,end,_,ref label) in &g.rows {
                    if !label.is_empty(){continue;}
                    let (i,j)=if wide{g.grid.paired(start,end)}else{(start,end)};
                    if i!=j {assert_eq!(cursor,i);cursor=j;}
                }
                assert_eq!(cursor,102);
            }
        }
    }
    #[test]
    fn scrolled_day_survives_two_column_change_and_reversal() {
        let c=Context::default();
        let mut a=fixture(&c,1100);
        for p in &mut a.photos {p.date="2026-12-16".into();}
        a.density=90.;
        a.layouts[0]=mosaic::Style::Grid;
        a.rebuild();
        a.arrange(1010.);
        // Consume the initial scroll-to-top request as show_viewport does.
        assert_eq!(a.layout.jump.take(),Some(0.));
        a.layout.top=4800.;
        a.layout.viewport=620.;
        let (first,y)=a.layout.rail_anchor().unwrap();
        for x in [1.,68.,41.,133.,147.,148.] {
            a.arrange_grid(1010.+x,Some((x,148.)));
            let g=&mut a.layout;
            g.top=g.jump.take().unwrap();
            g.viewport=620.;
            let row=g.rows.iter().find(|r|r.3.is_empty() && r.0<=first && first<r.1).unwrap();
            let (i,j)=g.grid.paired(row.0,row.1);
            assert!(i<=first && first<j);
            assert!((g.tile(first,row.0,row.2).center().y-g.top-y).abs()<0.01);
        }
        assert_eq!(a.layout.cols,12);
    }
    #[test]
    fn holding_rail_mid_drag_does_not_leave_double_exposure() {
        let c=Context::default();
        for (ms,t,expected) in [(0,0.1,0.),(10,0.51,0.),(120,0.51,1.),(130,0.45,1.),(240,0.45,0.)] {
            let _=c.run(RawInput{time:Some(ms as f64/1000.),..Default::default()},|c|{
                c.data_mut(|d|d.insert_temp(Id::new("sidebar drag"),(0_f32,120_f32)));
                // Windows can disable animations (including on CI). In that
                // case switching the visible photo must be immediate.
                let target=if motion::enabled(){expected}else{(t>=0.5) as u8 as f32};
                assert_eq!(photo_mix(c,t),target);
            });
        }
    }
    fn key(k:Key)->Event {
        Event::Key{key:k,physical_key:None,pressed:true,repeat:false,modifiers:Modifiers::NONE}
    }
    fn frame(c:&Context,events:Vec<Event>,mut f:impl FnMut(&Context))->Vec<String>{
        let raw=RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(1360.,804.))),events,..Default::default()};
        c.run(raw,|c|f(c)).shapes.into_iter().filter_map(|s|match s.shape {
            Shape::Text(t)=>Some(t.galley.text().to_owned()),_=>None,
        }).collect()
    }
    #[test]
    fn selection_shelf_reserves_room_for_messages_and_undo() {
        for (width,height) in [(890.,550.),(1360.,804.)] {
            let c=Context::default();
            let mut a=fixture(&c,4);
            a.selecting=true;
            a.selection.insert(a.photos[0].id.clone());
            for _ in 0..3 {
                let input=RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(width,height))),..Default::default()};
                let _=c.run(input,|ctx|{
                    a.draw_navigable(ctx);
                    let top=ctx.data(|d|d.get_temp::<Rect>(Id::new("glass shelf"))).unwrap().top();
                    assert!(height-notice_inset(ctx)<=top-15.);
                    for t in [0.,0.5,1.] {
                        assert!(height+notice_offset(ctx,26.,t)<=top-15.);
                    }
                });
            }
            a.selecting=false;
            a.selection.clear();
            frame(&c,vec![],|ctx|{
                a.draw_navigable(ctx);
                assert_eq!(notice_offset(ctx,26.,1.),-26.);
                assert_eq!(notice_inset(ctx),42.);
            });
        }
    }
    #[test]
    fn empty_albums_suggest_the_right_action() {
        let c=Context::default();
        let mut a=fixture(&c,0);
        let rule=json!({"rating":"4 星以上"});
        a.work.info=json!({"smart":{"佳作":rule}});
        a.work_scope("佳作",rule);
        for hint in ["编辑规则","清除搜索条件","加入相册","扫描新增文件"] {
            match hint {
                "清除搜索条件"=>a.search="测试".into(),
                "加入相册"=>a.work_scope("旅行",json!({"album":"旅行"})),
                "扫描新增文件"=>a.go(All),
                _=>{}
            }
            let labels=frame(&c,vec![],|c| {CentralPanel::default().show(c,|u|a.empty_state(u));});
            assert!(labels.iter().any(|s|s.contains(hint)),"{hint} {labels:?}");
        }
    }
    #[test]
    fn compact_guide_view_menu_exposes_the_requested_control() {
        for width in [890.,1150.] {
            let c=Context::default();
            let mut a=fixture(&c,12);
            a.begin_guide();
            for (step,label) in [(21,"缩略图大小"),(19,"照片布局"),(21,"缩略图大小")] {
                a.visit(step);
                let mut visible=false;
                for _ in 0..16 {
                    let input=RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(width,550.))),..Default::default()};
                    let out=c.run(input,|c|a.draw_navigable(c));
                    visible=out.shapes.iter().any(|s|match &s.shape {
                        Shape::Text(t) if t.galley.text()==label => {
                            let box_=Rect::from_min_size(t.pos,t.galley.size());
                            s.clip_rect.contains_rect(box_) && c.screen_rect().contains_rect(box_)
                                && a.focus_rect.is_some_and(|r|r.contains_rect(box_))
                        }
                        _=>false,
                    });
                }
                assert!(visible,"{label} must be visible inside guide at {width}");
            }
        }
    }
    #[test]
    fn search_keeps_header_height_during_open_and_close(){
        for width in [580., 1100.] {
            for page in 0..3 {
                let c=Context::default();
                let mut a=fixture(&c,10);
                a.albums.insert("测试".into(),(0..10).collect());
                if page==1 {a.go(Albums);}
                if page==2 {a.album="测试".into();}
                a.rebuild();
                let mut baseline=None;
                for step in 0..42 {
                    if step==6 {a.searching=true;}
                    let input=RawInput {
                        screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(width,550.))),
                        time:Some(step as f64/45.),
                        events:if step==24 {vec![key(Key::Escape)]}else{vec![]},
                        ..Default::default()
                    };
                    let mut bottom=0.;
                    let _=c.run(input,|c|{
                        CentralPanel::default().show(c,|ui|{
                            a.header(ui);
                            bottom=ui.available_rect_before_wrap().top();
                        });
                    });
                    if step>=4 {
                        let y=*baseline.get_or_insert(bottom);
                        assert!((bottom-y).abs()<0.5,"page={page} width={width} {step}: {bottom} vs {y}");
                        assert_eq!(a.searching,(6..24).contains(&step));
                    }
                }
            }
        }
    }
    #[test]
    fn escape_cancels_hold_until_pointer_release(){
        let c=Context::default();
        let mut a=fixture(&c,12);
        a.selecting=true;
        a.selection.insert("fixture-0".into());
        let step=|a:&mut App,events|{
            frame(&c,events,|c|a.draw_navigable(c));
        };
        for _ in 0..24 {step(&mut a,vec![]);}
        let pos=a.flights.tiles["fixture-0"].center();
        step(&mut a,vec![Event::PointerMoved(pos)]);
        step(&mut a,vec![press(pos,true)]);
        for _ in 0..24 {step(&mut a,vec![]);}
        assert!(a.flights.lift.is_some());
        step(&mut a,vec![key(Key::Escape)]);
        for _ in 0..4 {
            step(&mut a,vec![]);
            assert!(a.flights.lift.is_none());
        }
        step(&mut a,vec![press(pos,false)]);
        assert!(a.selecting && a.selection.contains("fixture-0") && a.view.is_none());
    }
    #[test]
    fn ranked_heading_tiles_and_last_viewer_have_same_count(){
        let c=Context::default();
        let mut a=fixture(&c,12);
        a.mode=Visual;
        a.rank=Some((0..17).map(|i|format!("fixture-{i}")).collect::<Vec<_>>().into());
        a.rebuild();
        let titles=frame(&c,vec![],|c|{CentralPanel::default().show(c,|u|{a.header(u);a.grid(u,None);});});
        assert!(titles.iter().any(|t|t=="共 12 项"),"{titles:?}");
        assert_eq!(a.layout.rows.iter().filter(|r|r.3.is_empty()).map(|r|r.1-r.0).sum::<usize>(),12);
        a.open(11,true);
        // The floating toolbar measures itself on its first pass.
        frame(&c,vec![],|c|a.viewer(c));
        let shown=frame(&c,vec![],|c|a.viewer(c));
        assert!(shown.iter().any(|s|s.contains("12 / 12")),"{shown:?}");
        frame(&c,vec![key(Key::ArrowRight)],|c|a.viewer(c));
        assert_eq!(a.view,Some(11));
    }
    #[test]
    fn album_escape_exits_selection_without_leaving_albums() {
        let c=Context::default();let mut a=fixture(&c,2);
        a.mode=Albums;a.selecting=true;a.selection.insert("fixture-0".into());
        frame(&c,vec![key(Key::Escape)],|c|a.desktop_keys(c));
        assert!(!a.selecting && a.selection.is_empty() && a.mode==Albums);
    }
    #[test]
    fn settings_only_returns_to_the_actual_parent(){
        let c=Context::default();let mut a=fixture(&c,0);
        for name in ["最近操作","页面显示","连接手机"] {
            a.dialog("相册管理");a.dialog.phone_help=true;
            a.dialog(name);a.dismiss_dialog();
            assert_eq!(a.dialog.kind,"相册管理");
            assert!(a.dialog.phone_help);
            a.dismiss_dialog();
            a.dialog(name);a.dismiss_dialog();
            assert!(a.dialog.kind.is_empty());
        }
    }
    #[test]
    fn loading_is_not_an_empty_gallery_or_zero_devices(){
        let c=Context::default();let mut a=fixture(&c,0);
        a.mode=Trash;
        let draw=|a:&mut App|frame(&c,vec![],|c|{CentralPanel::default().show(c,|u|{a.header(u);a.trash_ui(u);});});
        let pending=draw(&mut a);
        assert!(pending.iter().any(|s|s.contains("正在读取回收站")));
        assert!(!pending.iter().any(|s|s.contains("回收站是空的")||s=="0 项"));
        a.trash=json!([]);
        assert!(draw(&mut a).iter().any(|s|s.contains("回收站是空的")));
        a.dialog("连接手机");
        let mut shown=vec![];
        for _ in 0..4 {shown=frame(&c,vec![],|c|a.draw_navigable(c));}
        assert!(shown.iter().any(|s|s.contains("正在读取设备状态")),"{shown:?}");
        assert!(!shown.iter().any(|s|s.contains("首次使用请先配对")||s.contains("已配对 0")));
    }
    #[test]
    fn focused_button_allows_viewer_keys_but_search_keeps_its_arrows(){
        let c=Context::default();let mut a=fixture(&c,3);
        let mut query=String::from("ab");
        frame(&c,vec![],|c|{CentralPanel::default().show(c,|u|{
            u.text_edit_singleline(&mut query).request_focus();
            assert!(keyboard_owned(c));
        });});
        a.open(0,true);
        frame(&c,vec![],|c|{CentralPanel::default().show(c,|u|{
            u.button("test").request_focus();
            assert!(!keyboard_owned(c));
        });});
        frame(&c,vec![key(Key::ArrowRight)],|c|a.viewer(c));
        assert_eq!(a.view,Some(1));
        frame(&c,vec![key(Key::Escape)],|c|a.viewer(c));
        assert!(a.view.is_none());
    }
    #[test]
    fn tab_outline_matches_current_widget_and_pointer_clears_it(){
        let c=Context::default();
        let run=|events| {
            let mut drew=false;
            frame(&c,events,|c|{CentralPanel::default().show(c,|u|{
                let b=u.button("test");b.request_focus();
                let before=c.graphics_mut(|g|g.entry(b.layer_id).next_idx());
                keyboard_outline(c);
                drew=before!=c.graphics_mut(|g|g.entry(b.layer_id).next_idx());
            });});drew
        };
        assert!(!run(vec![]));
        assert!(run(vec![key(Key::Tab)]));
        assert!(!run(vec![Event::PointerButton{pos:pos2(16.,16.),button:PointerButton::Primary,pressed:true,modifiers:Modifiers::NONE}]));
    }
    #[test]
    fn page_keys_scroll_by_viewport_and_respect_menus(){
        let c=Context::default();
        let mut y=0.;
        for i in 0..5 {
            let events=match i {1|2=>vec![key(Key::PageDown)],3=>vec![key(Key::PageUp)],_=>vec![]};
            frame(&c,events,|c|{
                if i==1 {c.memory_mut(|m|m.open_popup(Id::new("test")));}
                if i==2 {c.memory_mut(|m|m.close_popup());}
                CentralPanel::default().show(c,|u|{
                    y=ScrollArea::vertical().animated(false).max_height(320.).show(u,|u|{
                        App::scroll_keys(u,true);u.set_min_height(3000.);
                    }).state.offset.y;
                });
            });
            if i==1 {assert_eq!(y,0.);}
            if i==2 {assert!(y>200. && y<=320.,"{y}");}
        }
        assert!(y<1.);
    }
    #[test]
    fn rail_commits_final_release_even_without_a_last_move_frame(){
        let c=Context::default();let mut a=fixture(&c,50);
        let mut area=Rect::NOTHING;
        for _ in 0..3 {frame(&c,vec![],|c|{CentralPanel::default().show(c,|u|{
            area=u.available_rect_before_wrap();a.grid(u,None);
        });});}
        let point=|t:f32|pos2(area.right()-6.,area.top()+30.+t*(area.height()-60.));
        let p=point(0.02);let q=point(0.4);
        let press=|pos,pressed|Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE};
        for events in [vec![Event::PointerMoved(p)],vec![press(p,true)],vec![Event::PointerMoved(point(0.91))],vec![Event::PointerMoved(q),press(q,false)],vec![]] {
            frame(&c,events,|c|{CentralPanel::default().show(c,|u|a.grid(u,None));});
        }
        assert!((a.layout.top-a.layout.marks[20].1).abs()<2.,"{} versus {}",a.layout.top,a.layout.marks[20].1);
    }

    fn press(pos:Pos2,pressed:bool)->Event {
        Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE}
    }
    fn click(p:Pos2,mut step:impl FnMut(Vec<Event>)) {
        step(vec![Event::PointerMoved(p)]);
        step(vec![press(p,true)]);
        step(vec![press(p,false)]);
    }
    #[test]
    fn selection_menu_repeated_clicks_and_tour_never_invoke_actions() {
        let c=Context::default(); let mut a=fixture(&c,6);
        let settle=|a:&mut App|for _ in 0..20 {frame(&c,vec![],|c|a.draw_navigable(c));};
        for count in [1,2,1] {
            a.selecting=true;
            a.selection=(0..count).map(|i|format!("fixture-{i}")).collect();
            settle(&mut a);
            let anchor=c.data(|d|d.get_temp::<Rect>(Id::new("test selection anchor"))).unwrap();
            assert!(!c.memory(|m|m.any_popup_open()));
            for open in [true,false,true] {
                click(anchor.center(),|e|{frame(&c,e,|c|a.draw_navigable(c));});
                assert!(a.dialog.kind.is_empty(),"{}",a.dialog.kind);
                assert_eq!(a.selection.len(),count);
                assert_eq!(c.memory(|m|m.is_popup_open(selection_menu_id())),open);
                if open {
                    let menu=c.memory(|m|m.area_rect(selection_menu_id())).unwrap();
                    assert!(menu.bottom()<anchor.top(),"{menu:?} {anchor:?}");
                }
            }
            a.finish_selection();
            settle(&mut a);
            assert!(!c.memory(|m|m.any_popup_open()));
        }
        a.begin_guide();a.visit(49);
        settle(&mut a);
        assert!(!c.memory(|m|m.any_popup_open()));
        assert!(a.focus_rect.is_some());
    }
    #[test]
    fn selection_second_click_at_44ms_is_not_a_command() {
        for size in [vec2(890.,550.), vec2(1536.,864.)] {
            let c=Context::default();let mut a=fixture(&c,8);
            a.selecting=true;
            a.selection.insert("fixture-0".into());
            let step=|a:&mut App,time:f64,events| {
                let raw=RawInput{time:Some(time),screen_rect:Some(Rect::from_min_size(Pos2::ZERO,size)),events,..Default::default()};
                let _=c.run(raw,|c|a.draw_navigable(c));
            };
            for i in 0..16 {step(&mut a,i as f64/50.,vec![]);}
            let p=c.data(|d|d.get_temp::<Rect>(Id::new("test selection anchor"))).unwrap().center();
            step(&mut a,0.4,vec![Event::PointerMoved(p)]);
            for i in 0..12 {
                let t=0.5+i as f64*0.12;
                for (delay,open) in [(0.,true),(0.044,false)] {
                    step(&mut a,t+delay,vec![press(p,true)]);
                    step(&mut a,t+delay+0.012,vec![press(p,false)]);
                    assert_eq!(c.memory(|m|m.is_popup_open(selection_menu_id())),open);
                    assert!(a.dialog.kind.is_empty() && a.selecting && a.selection.len()==1);
                }
            }
        }
    }
    #[test]
    fn header_popup_consumes_outside_click_and_releases_the_next_one(){
        let c=Context::default();let mut hit=0;let mut inside=0;
        let mut step=|events|{frame(&c,events,|c|{CentralPanel::default().show(c,|u|{
            let button=u.put(Rect::from_min_size(pos2(100.,30.),vec2(80.,40.)),Button::new("view"));
            header_menu(&button,false,false,|u|{
                if u.button("Option").clicked(){inside+=1;}
            });
            if u.put(Rect::from_min_size(pos2(150.,220.),vec2(180.,100.)),Button::new("video")).clicked(){hit+=1;}
        });});};
        step(vec![]);
        click(pos2(135.,50.),&mut step);
        step(vec![]);
        assert!(c.memory(|m|m.any_popup_open()));
        click(pos2(120.,97.),&mut step);
        assert!(c.memory(|m|m.any_popup_open()));
        click(pos2(210.,250.),&mut step);
        assert!(!c.memory(|m|m.any_popup_open()));
        click(pos2(210.,250.),&mut step);
        assert_eq!(inside,1);
        assert_eq!(hit,1);
    }
    #[test]
    fn similar_source_survives_result_preview_and_escape_restores_original(){
        let c=Context::default();let mut a=fixture(&c,4);
        a.selecting=true;
        a.selection=HashSet::from(["fixture-0".into(),"fixture-2".into(),"fixture-3".into()]);
        a.anchor_pick=Some("fixture-2".into());
        a.open(2,true);
        let source=a.photos[a.filtered[2]].id.clone();
        a.images.versions.insert("fixture-1".into(),"v".into());
        a.show_similar(&json!({"source":source,"version":a.photos[a.filtered[2]].version,"matches":[{"id":"fixture-1","version":"v"}]}));
        assert_eq!(a.similar_source.as_ref(),Some(&source));
        assert!(!a.selecting && a.selection.is_empty());
        for order in &mut a.orders {order.retain(|i|*i!=3);}
        let titles=frame(&c,vec![],|c|a.draw_navigable(c));
        assert!(titles.iter().any(|t|t.contains("原图") && t.contains("test.jpg")),"{titles:?}");
        a.open(0,true);
        frame(&c,vec![key(Key::Escape)],|c|a.draw_navigable(c));
        assert!(a.view.is_none() && a.mode==Visual);
        frame(&c,vec![Event::Key{key:Key::Escape,physical_key:None,pressed:false,repeat:false,modifiers:Modifiers::NONE}],|c|a.draw_navigable(c));
        frame(&c,vec![key(Key::Escape)],|c|a.draw_navigable(c));
        assert_eq!(a.view,Some(2));
        assert!(a.similar_source.is_none() && a.mode==All);
        assert!(a.selecting);
        assert_eq!(a.anchor_pick.as_deref(),Some("fixture-2"));
        assert_eq!(a.selection,HashSet::from(["fixture-0".into(),"fixture-2".into()]));
        a.leave_viewer();
        assert!(a.selecting && a.selection.len()==2);
    }
    #[test]
    fn photo_click_cycles_keep_inspector_and_strip_and_zoom_drag_works(){
        let c=Context::default();let mut a=fixture(&c,3);
        a.open(0,true);a.details=true;
        let film=Id::new("viewer filmstrip");
        c.data_mut(|d|d.insert_temp(film,true));
        for hidden in [true,false] {
            for _ in 0..32 {frame(&c,vec![],|c|a.viewer(c));}
            click(pos2(412.,312.),|e|{frame(&c,e,|c|a.viewer(c));});
            assert_eq!(a.clean_view,hidden);
            assert!(a.details && c.data(|d|d.get_temp::<bool>(film).unwrap()));
        }
        for _ in 0..32 {frame(&c,vec![],|c|a.viewer(c));}
        let r=c.read_response(Id::new("photo zoom track")).unwrap().rect;
        let p=r.center();
        let right=r.right_center()+vec2(40.,0.);
        for events in [vec![Event::PointerMoved(p)],vec![press(p,true)],vec![Event::PointerMoved(right)],vec![press(right,false)]]{
            frame(&c,events,|c|a.viewer(c));
        }
        assert_eq!(a.zoom,8.);
        click(r.left_center()+vec2(2.,0.),|e|{frame(&c,e,|c|a.viewer(c));});
        assert_eq!(a.zoom,0.25);
    }
    #[test]
    fn inactive_video_offers_actual_play_controls() {
        let c=Context::default();let mut a=fixture(&c,1);
        a.photos[0].video=true;
        a.view=Some(0);
        let titles=frame(&c,vec![],|c|a.viewer(c));
        for name in ["原始播放","兼容播放"] {
            assert!(titles.iter().any(|t|t==name),"{titles:?}");
        }
    }
    #[test]
    fn date_shortcut_releases_settings_modal() {
        let c=Context::default();let mut a=fixture(&c,6);
        a.dialog("相册管理");
        let mut target=None;
        for _ in 0..24 {
            let raw=RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(1360.,804.))),..Default::default()};
            let output=c.run(raw,|c|a.draw_navigable(c));
            target=output.shapes.into_iter().filter_map(|s|match s.shape {
                Shape::Text(t) if t.galley.text()=="日期修复" && t.pos.x>300.=>Some(t.pos+t.galley.size()*0.5),
                _=>None,
            }).next();
        }
        click(target.expect("management shortcut"),|e|{frame(&c,e,|c|a.draw_navigable(c));});
        assert_eq!(a.work.scope,"日期修复");
        assert!(a.dialog.kind.is_empty());
    }
    #[test]
    fn focused_sidebar_row_scrolls_fully_into_small_window(){
        let c=Context::default();let mut row=Rect::NOTHING;let mut clip=Rect::NOTHING;
        for _ in 0..40 {
            frame(&c,vec![],|c|{CentralPanel::default().show(c,|u|{
                ScrollArea::vertical().max_height(116.).show(u,|u|{
                    clip=u.clip_rect();
                    for i in 0..12 {
                        let r=nav_row(false,u,&format!("row {i}"),false,None);
                        if i==3 {row=r.rect;r.request_focus();}
                    }
                });
            });});
        }
        assert!(clip.contains_rect(row),"{clip:?} {row:?}");
    }
}
