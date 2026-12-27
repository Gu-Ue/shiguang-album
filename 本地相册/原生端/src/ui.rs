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
    frost::lined(u,14.,14,add)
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
    let (gap,lo,hi)=if albums{(23.,125.,450.)}else{(10.,115.,320.)};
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
        let cols=|v:f32| ((w+10.)/(v+10.)).floor();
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
    ui.label(RichText::new(title).font(heading(23.)).strong());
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
    p.rect_filled(r, round, ui.visuals().faint_bg_color);
    let path=images.resource("/thumb/",key);
    let pending=images.previews.active();
    let preview_key=pending.then(||Id::new(&path));
    if let Some((id, size)) = images.image(path) {
        let r = if fit>0. {
            Rect::from_center_size(r.center(),r.size()*(1.-fit)+size * (r.size()/size).min_elem()*fit)
        } else { r };
        let mut crop = r.size() * (size / r.size()).min_elem();
        let mut center = size * 0.5;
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
    u.painter().galley(r.center() - text.size() * 0.5, text, muted(u));
}
pub(super) fn pick_rect(u:&Ui,id:Id,r:Rect,selected:bool)->Rect {
    let amount=motion::value(u.ctx(),id.with("pick inset"),selected as u8 as f32,0.155);
    r.shrink((r.size().min_elem()*0.046).min(10.)*amount)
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
    // Keep the label at 16 points. Short windows scroll rather than compressing 15 rows.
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
    let (icon, label) = s.split_once("     ").unwrap_or(("", s));
    nav_row(aurora, ui, icon, label, active, None)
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
fn begin_navigation(ui:&Ui,target:Option<&str>,drag:NavDrag){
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
                        let r=nav_row(false,ui,"",label,false,None);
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
fn nav_row(aurora: bool, ui: &mut Ui, icon: &str, label: &str, active: bool, count: Option<usize>) -> Response {
    let height = nav_height(ui.ctx().screen_rect().height());
    let sense=if count.is_some(){Sense::click()}else{Sense::click_and_drag()};
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), sense);
    let p = ui.painter();
    let id=ui.id().with("nav track");
    let top=r.top()-ui.max_rect().top();
    let scrub=ui.ctx().data(|d|d.get_temp::<Pos2>(Id::new("sidebar lens")));
    let pos=if count.is_none() {ui.ctx().data_mut(|d|{
        d.insert_temp(id.with(label),top);
        d.get_temp::<f32>(id.with("current"))
    })}else{None};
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
    let depth=scrub.map_or(0.,|p|(1.-(p.y-r.center().y).abs()/(height+NAV_GAP)).clamp(0.,1.));
    let depth=if scrub.is_some()&&motion::enabled(){depth*depth*(3.-2.*depth)}else{0.};
    let shift=if scrub.is_some(){depth*1.38}else if pos.is_some(){k}else{0.};
    let reveal=((r.width()+22.-120.)/32.).clamp(0.,1.);
    let r=r.translate(vec2(6.*shift*reveal,0.));
    text.text(
        r.left_center() + vec2(23., 0.),
        Align2::CENTER_CENTER,
        icon,
        FontId::proportional(18.-1.8*depth),
        color,
    );
    if reveal<=0. {
        return resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(label);
    }
    text.text(
        r.left_center() + vec2(46., 0.),
        Align2::LEFT_CENTER,
        label,
        if active { heading(16.-depth) } else { FontId::proportional(16.-depth) },
        color.gamma_multiply(reveal),
    );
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

    fn desktop_keys(&mut self,c:&Context) {
        if !self.ready || self.enhance.is_some() || self.tour!=0 || !self.dialog.kind.is_empty() || !self.busy.is_empty()
            || self.movie_full || self.sample || self.slides.is_some() || self.compare.is_some()
            || self.mode==Assistant || c.wants_keyboard_input() || c.memory(|m|m.any_popup_open()) { return; }
        let key=|k| shortcut(c,k,Modifiers::NONE);
        if self.mode==People && self.people_log && self.view.is_none() && key(Key::Escape) {
            c.input_mut(|i|i.consume_key(Modifiers::NONE,Key::Escape));
            self.people_log=false;c.request_repaint();return;
        }
        let ctrl=|k| shortcut(c,k,Modifiers::CTRL);
        let viewing=self.view.is_some();
        let list=self.photo_list();
        if !viewing {
            if key(Key::F1) { self.begin_guide(); return; }
            if ctrl(Key::F) && self.mode!=Trash && !self.work.grouped() {
                motion::key_hint(c,"Ctrl + F");self.searching=true;
                c.data_mut(|d|d.insert_temp(Id::new("focus search"),true));
                return;
            }
            if ctrl(Key::N) && self.page_visible("我的相册") { self.work_open("新建相册"); return; }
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
                    if res.double_clicked() {
                        c.send_viewport_cmd(ViewportCommand::Maximized(!maxim))
                    } else if res.drag_started() {
                        c.send_viewport_cmd(ViewportCommand::StartDrag)
                    }
                    window_buttons(u,maxim);
                });
            });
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
            let active_width=motion::value(c,rail.with("size"),if shown{wide}else{NAV_RAIL},0.22);
            let drag=c.data(|d|d.get_temp::<f32>(rail));
            let width=drag.unwrap_or(active_width).clamp(NAV_RAIL,wide);
            let labels=((width-98.)/65.).clamp(0.,1.);
            let footprint=inset as f32+width+3.;
            self.flow.resizing(drag.is_some() || (width-if shown{wide}else{NAV_RAIL}).abs()>0.01);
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
                        u.painter().text(gear.center(),Align2::CENTER_CENTER,"\u{e71c}",FontId::proportional(16.),muted(u));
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
                                else{NAV.iter().find(|(m,_,_)|*m==self.mode).map(|(_,s,_)|*s)};
                                begin_navigation(ui,target.filter(|name|self.page_visible(name)),gesture);
                                let mut first_explore=true;
                                let mut explore_header=|ui:&mut Ui|{
                                    if !first_explore {return;}
                                    first_explore=false;
                                    // The title occupies only the space it uses while the rail folds.
                                    let height=explore_height(labels);
                                    let top=ui.next_widget_position();
                                    if labels>0. {
                                        let box_=Rect::from_min_size(top,vec2(ui.available_width(),height-NAV_GAP*labels));
                                        ui.painter().with_clip_rect(box_).text(box_.left_center()+vec2(12.,0.),
                                            Align2::LEFT_CENTER,"探索",FontId::proportional(13.),muted(ui).gamma_multiply(labels));
                                    }
                                    ui.add_space(height);
                                };
                                for (m, t, i) in NAV {
                                    if m==Trash{continue;}
                                    if !self.page_visible(t) {
                                        continue;
                                    }
                                    if matches!(m,People|Visual|Assistant) { explore_header(ui); }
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
                                    if gesture.activate(ui,&nav) {
                                        if m==Assistant{self.enter_assistant()}else{self.go(m)}
                                    }
                                }
                                if self.page_visible("回收站"){
                                    explore_header(ui);
                                    let r=nav_row(self.aurora,ui,"\u{e74d}","回收站",self.mode==Trash,None);
                                    self.mark("回收站",r.rect);
                                    if gesture.activate(ui,&r){self.go(Trash);}
                                }
                                if self.page_visible("重复与连拍"){
                                    explore_header(ui);
                                    let label="重复与连拍";
                                    let r=nav_row(self.aurora,ui,"\u{e8c8}",label,self.work.scope==label,None);
                                    self.mark(label,r.rect);
                                    if gesture.activate(ui,&r){self.work_open(label);}
                                    if self.work.reveal && self.work.scope==label || self.focus_rect==Some(r.rect) {
                                        self.work.reveal=false;r.scroll_to_me(Some(Align::Center));
                                    }
                                }
                                if self.page_visible("精选回忆"){
                                    explore_header(ui);
                                    let r=nav_row(self.aurora,ui,"\u{e823}","精选回忆",self.work.scope=="精选回忆",None);
                                    self.mark("精选回忆",r.rect);
                                    if gesture.activate(ui,&r){self.work_open("精选回忆");}
                                    if self.work.reveal && self.work.scope=="精选回忆" || self.focus_rect==Some(r.rect){
                                        self.work.reveal=false;r.scroll_to_me(Some(Align::Center));
                                    }
                                }
                                let mut first_tool=true;
                                for (label,icon) in [("资料库","\u{e8a5}"),("日期修复","\u{e787}")] {
                                    if !self.page_visible(label){continue;}
                                    if first_tool{first_tool=false;ui.add_space(if c.screen_rect().height()<600. {3.} else {10.});}
                                    let r=nav_row(self.aurora,ui,icon,label,self.work.scope==label,None);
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
                                    chip(self.aurora,ui, "\u{e838}     文件夹", !expanded && !self.folder.is_empty());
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
                                if width>=150. {ui.painter().text(
                                    fbutton.rect.right_center() - vec2(15., 0.),
                                    Align2::CENTER_CENTER,
                                    if expanded { "\u{e70e}" } else { "\u{e70d}" },
                                    FontId::proportional(12.),
                                    muted(ui),
                                );
                                }
                                self.mark("文件夹", fbutton.rect);
                                if self.bench.is_some(){
                                    ui.ctx().data_mut(|d|d.insert_temp(Id::new("folder-visible"),ui.clip_rect().contains_rect(fbutton.rect)));
                                }
                                if self.tour == guide::NEWS + 3 {
                                    fbutton.scroll_to_me(Some(Align::Center));
                                }
                                if expanded && width>=150. {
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
                            if gesture.activate(u,&btn) {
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
            if self.bench.is_some(){
                c.data_mut(|d|d.insert_temp(Id::new("rail geometry"),(width,panel_out.response.rect.width(),footprint)));
            }
            if self.tour==0 && self.dialog.kind.is_empty(){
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
                                let w=(at.x-inset as f32-10.).clamp(NAV_RAIL,wide);
                                c.data_mut(|d|d.insert_temp(rail,w));
                            }
                        }
                        if response.drag_stopped() || (drag.is_some() && !c.input(|i|i.pointer.primary_down())) {
                            self.collapsed=width<(wide+NAV_RAIL)/2.;
                            c.data_mut(|d|d.remove::<f32>(rail));
                            motion::seed(c,rail.with("size"),width);
                            self.save_settings();c.request_repaint();
                        }
                    });
            }
            if self.mode==People && self.tour==0 {
                self.people_sidebar(c);
            }
            let people_shelf=self.mode==People && self.person.is_empty() && self.picking_people;
            if (people_shelf || self.selecting) && self.ready && self.mode!=Assistant && !self.work.grouped() {
                let view=c.available_rect().shrink2(vec2(22.,24.));
                Area::new(Id::new("selection shelf")).order(Order::Middle).movable(false)
                    .pivot(Align2::CENTER_BOTTOM).fixed_pos(view.center_bottom()).constrain_to(view)
                    .default_width(view.width()).show(c,|u|{
            u.set_max_width(view.width());
            let t=motion::appear(u.ctx(),Id::new("selection rise"),0.18);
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
                .shadow(egui::epaint::Shadow{offset:[0,4],blur:16,spread:1,color:Color32::from_black_alpha(46)})
                .stroke(Stroke::new(1_f32,Color32::WHITE.gamma_multiply(0.32)))
                .corner_radius(23).inner_margin(Margin::symmetric(14,10)).show(u,|u|{
                u.horizontal_wrapped(|ui| {
                ui.visuals_mut().widgets.inactive.weak_bg_fill=ui.visuals().text_color().gamma_multiply(0.09);
                if t<0.95 {ui.disable();}

                ui.spacing_mut().item_spacing.x = if compact { 5. } else { 8. };
                ui.spacing_mut().button_padding = vec2(if compact { 10. } else { 12. }, 8.);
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
                    let response=ui.add_sized([40.,36.],Button::new(RichText::new(glyph).size(18.)).corner_radius(12));
                    response.widget_info(||WidgetInfo::labeled(WidgetType::Button,ui.is_enabled(),tip));
                    response.on_hover_text(tip)
                };
                if icon(ui,"\u{eb9f}","加入相册").clicked(){self.work_open("加入相册");}
                let saved=self.selection.iter().all(|k|self.favorites.contains(k));
                let heart=ui.add_enabled_ui(self.busy.is_empty(),|u|{
                    if saved {icon(u,"\u{eb52}","取消收藏  F")}else{icon(u,"\u{eb51}","收藏  F")}
                }).inner;
                if heart.clicked() || (free && ui.input(|i|i.key_pressed(Key::F)&&i.modifiers.is_none())){
                    self.toggle_favorites(self.selection.iter().cloned().collect(),true);
                }
                let photos=self.selection.iter().filter_map(|id|self.index.get(id).map(|&i|&self.photos[i]))
                    .filter(|p|!p.video);
                let has_photo=photos.clone().next().is_some();
                if photos.filter(|p|!p.version.is_empty()).take(2).count()==2{
                    let compare=icon(ui,"\u{e8c8}","并排比较照片  C");
                    self.mark("并排比较",compare.rect);
                    if compare.clicked() || (free && ui.input(|i|i.key_pressed(Key::C)&&i.modifiers.is_none())){
                        self.start_compare();
                    }
                }
                if icon(ui,"\u{e898}","导出").clicked(){self.work_open("导出");}
                ui.menu_button(RichText::new("\u{e712}").size(18.),|u|menu_body(u,|u|{
                    if u.button("全选").clicked(){u.close_menu();self.select_filtered();}
                    if u.button("清空选择").clicked(){u.close_menu();self.anchor_pick=None;self.selection.clear();}
                    for label in ["标签与备注","改日期"]{
                        if u.button(label).clicked(){u.close_menu();self.work_open(label);}
                    }
                    if has_photo && self.page_visible("AI 助手") && u.button("用助手挑选照片")
                        .on_hover_text("仅带入选中的照片，跳过视频").clicked(){
                        u.close_menu();self.assistant_scope(true);
                    }
                    self.tools(u,true);
                })).response.on_hover_text("更多操作");
            });
            });
            c.data_mut(|d|d.insert_temp(Id::new("glass shelf"),row.response.rect));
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
                        (self.mode==Albums || self.photo_list()) && self.can_deselect(ui)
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
                        let clip=ui.available_rect_before_wrap();
                        self.grid(ui);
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
                 .anchor(Align2::CENTER_BOTTOM,vec2(0.,-30.+(1.-t)*18.)).show(c,|u|{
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
                        if u.button("×").clicked(){self.undo_person=None;}
                    });});
                });
            }
        }
        // The heart reflects the acknowledged state. Do not mount a generic
        // progress popup for a single favourite toggle in the viewer.
        let inline_heart=self.view.is_some() && self.busy=="favorites";
        if self.tour == 0 && !inline_heart && (self.until > Instant::now() || !self.busy.is_empty()) {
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
                            notice_body(u,&self.msg,width,limit);
                        }
                    }));
                });
        }
    }
    fn close_search(&mut self,c:&Context){
        self.searching=false;
        c.memory_mut(|m|m.surrender_focus(Id::new("library search field")));
        if !self.search.is_empty(){self.search.clear();self.rebuild();}
        c.request_repaint();
    }
    fn header(&mut self, u: &mut Ui) {
        let list = self.photo_list();
        let mut inline_search=None;
        let mut search_text=if list && self.searching {search_words(&self.search)}else{self.search.clone()};
        let reveal=motion::value(u.ctx(),Id::new(("search slide",self.mode as usize)),self.searching as u8 as f32,0.20);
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
        toolbar(u, |u| {
            if !self.album.is_empty() && u.button("‹ 返回我的相册").clicked() {
                self.go(Albums);
                self.layout.jump = None;
                return;
            }
            if !self.person.is_empty() && u.button("‹").clicked() {
                self.go(People)
            }
            let count = if self.mode==Trash {Some(format!("{} 项",arr(&self.trash).len()))} else if list {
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
            let people_home=self.mode==People && self.person.is_empty();
            let actions = if list || self.mode == Albums || people_home { 244. } else { 172. };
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
                if list || self.mode == Albums || people_home {
                    let choosing=if people_home {self.picking_people}else{self.selecting};
                    let sel = if self.aurora {
                        let (r,b)=u.allocate_exact_size(vec2(70.,38.),Sense::click());
                        let colors=if b.is_pointer_button_down_on(){
                            [Color32::from_rgb(14,83,150),Color32::from_rgb(49,52,170),Color32::from_rgb(117,44,163)]
                        }else{
                            [Color32::from_rgb(5,114,184),Color32::from_rgb(70,75,214),Color32::from_rgb(147,55,204)]
                        };
                        aurora::capsule(u.painter(),r,colors);
                        u.painter().rect_stroke(r,19,Stroke::new(1_f32,Color32::from_rgb(171,170,249)),StrokeKind::Inside);
                        u.painter().text(r.center(),Align2::CENTER_CENTER,if choosing{"完成"}else{"选择"},heading(16.),Color32::WHITE);
                        b.on_hover_cursor(CursorIcon::PointingHand)
                    }else{u.add(
                        Button::new(
                            RichText::new(if choosing { "完成" } else { "选择" }).color(
                                if u.visuals().dark_mode {
                                    if self.frost {Color32::from_rgb(33,32,35)}else{Color32::from_rgb(10, 43, 32)}
                                } else {
                                    Color32::WHITE
                                },
                            ),
                        )
                        .fill(accent(u))
                        .min_size(vec2(70., 41.)).corner_radius(21),
                    )};
                    self.mark("选择", sel.rect);
                    if sel.hovered() {
                        glow(u, sel.rect, 1., if self.aurora {19}else{21})
                    }
                    if sel.clicked() && people_home {
                        self.picking_people=!self.picking_people;
                        self.picked_people.clear();
                    } else if sel.clicked() {
                        self.selecting = !self.selecting;
                        self.anchor_pick = None;
                        self.selection.clear()
                    }
                }
                let chip_fill=if self.frost {if u.visuals().dark_mode {Color32::WHITE.gamma_multiply(0.075)}else{Color32::WHITE.gamma_multiply(0.31)}}else{u.visuals().widgets.inactive.weak_bg_fill};
                if u.available_width()>410. {u.spacing_mut().button_padding=vec2(12.,9.);}
                let chip_shape=u.painter().add(Shape::Noop);
                let chip_active=u.painter().add(Shape::Noop);
                let menu = egui::menu::menu_custom_button(u,Button::new("\u{e9e9}  视图")
                    .min_size(vec2(74.,38.)).frame(false).corner_radius(19), |ui| menu_body(ui,|ui| {
                    ui.multiply_opacity(motion::enter(ui.ctx(),Id::new("display motion")));
                    ui.set_width(if list && self.layout_scope().is_some() {368.} else {312.});
                    let height=ui.ctx().screen_rect().height();
                    let mut options=|ui: &mut Ui| {
                        ui.spacing_mut().item_spacing.y = if height<785. { 6. } else { 9. };
                        if ui.add(option_switch(&mut self.images.mask_docs,"遮挡疑似证件缩略图",false)).changed(){
                            self.save_settings();ui.ctx().request_repaint();
                        }
                        ui.add_space(if height<785. {1.} else {4.});
                        if list {
                            if !matches!(self.mode, Videos | Docs) {
                                if slide_action(ui).clicked() {
                                    ui.close_menu();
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
                            if ui.rect_contains_pointer(resp.rect) {
                                self.wheel(ui, false)
                            }
                        }
                    };
                    if height<710. {
                        let room=(height-145.).max(120.);
                        ScrollArea::vertical().min_scrolled_height(room).max_height(room)
                            .auto_shrink([false,true]).show(ui, options);
                    } else {
                        options(ui);
                    }
                }));
                self.mark("视图", menu.response.rect);
                if self.mode != Trash {
                    let wide=u.available_width()>205.;
                    let search=if (self.searching||reveal>0.) && u.available_width()>=222. {
                        let t=reveal;
                        let max=(u.available_width()-10.).min(367.);
                        let (box_rect,_)=u.allocate_exact_size(vec2(lerp(83.0..=max,t),38.),Sense::hover());
                        let mut input=u.new_child(UiBuilder::new().max_rect(box_rect).layout(Layout::left_to_right(Align::Center)));
                        input.set_clip_rect(u.clip_rect().intersect(box_rect));
                        if !self.searching {input.disable();}
                        input.multiply_opacity(t);
                        input.spacing_mut().item_spacing.x=0.;
                        input.spacing_mut().button_padding=vec2(3.,4.);
                        input.add_space(12.);
                        input.label(RichText::new("\u{e721}").size(16.).color(accent(u)));
                        input.add_space(5.);
                        let field=input.add(TextEdit::singleline(&mut search_text)
                            .id(Id::new("library search field")).frame(false).hint_text(RichText::new(if self.mode==People{"搜索人物名字"}else{"文件名、地点或日期"}).color(muted(u)))
                            .desired_width((box_rect.width()-76.).max(5.)));
                        let close=u.interact(Rect::from_center_size(box_rect.right_center()-vec2(17.,0.),Vec2::splat(30.)),u.id().with("end search"),Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text("关闭搜索");
                        u.painter().text(close.rect.center(),Align2::CENTER_CENTER,"×",FontId::proportional(20.),muted(u).gamma_multiply(t));
                        if t<1. {
                            u.painter().text(box_rect.center(),Align2::CENTER_CENTER,"\u{e721}  搜索",TextStyle::Button.resolve(u.style()),u.visuals().text_color().gamma_multiply((1.-t).powi(3)));
                        }
                        inline_search=Some(field);
                        let mut hit=close;hit.rect=box_rect;hit
                    }else{
                        u.add_sized([if wide{83.}else{64.},38.],Button::new("\u{e721}  搜索").frame(false).corner_radius(19))
                    };
                    self.mark("搜索",search.rect);
                    if let Some(target)=toolbar_active(menu.inner.is_some(),self.searching||reveal>0.,menu.response.rect,search.rect){
                        let tint=if self.searching||reveal>0. {
                                u.visuals().window_fill.to_opaque().lerp_to_gamma(accent(u),0.09).gamma_multiply(reveal)
                            }else{accent(u).gamma_multiply(if u.visuals().dark_mode{0.29}else{0.19})};
                        u.painter().set(chip_active,Shape::rect_filled(target.shrink(1.),18,tint));
                    }
                    let both=menu.response.rect.union(search.rect).expand2(vec2(1.,1.));
                    u.painter().set(chip_shape,Shape::rect_filled(both,19,chip_fill));
                    if wide{u.add_space(9.);}
                    if search.clicked() {
                        if self.searching {self.close_search(u.ctx());}
                        else {self.searching=true;u.ctx().data_mut(|d|d.insert_temp(Id::new("focus search"),true));u.ctx().request_repaint();}
                    }
                }
                if matches!(self.work.rule["mode"].as_str(),Some("资料库"|"日期修复")) {
                    self.section_help(u);
                } else if list && !matches!(self.mode, Videos | Docs) && u.available_width() > 106. {
                    let play = u.add(Button::new("\u{e768}  幻灯片").frame(false)).on_hover_text("播放所选照片或当前结果，跳过视频和疑似证件  ·  F5");
                    self.mark("幻灯片", play.rect);
                    if play.clicked() { self.start_slides(); }
                }
            });
        });
        // Interpolate the spacing too, so the last frame cannot push the grid down.
        let gap=if self.mode==Albums && !self.selecting {18.}else{12.};
        u.add_space(lerp(gap..=if inline_search.is_some(){3.}else{12.},reveal));
        self.work_header(u);
        if self.searching||reveal>0. {
            let key=Id::new(("filters height",list));
            let start=u.cursor().top();
            let height=u.ctx().data(|d|d.get_temp::<f32>(key)).unwrap_or(78.);
            let mut tray=u.new_child(UiBuilder::new().id_salt("search tray").max_rect(u.available_rect_before_wrap()));
            tray.set_clip_rect(u.clip_rect().intersect(Rect::from_min_max(pos2(u.clip_rect().left(),start),pos2(u.clip_rect().right(),start+height*reveal))));
            tray.multiply_opacity(reveal);
            if !self.searching{tray.disable();}
            {
            let u=&mut tray;
            // A field already in the title bar must not reserve another row.
            let resp=inline_search.take().unwrap_or_else(||{
                let hint=if self.mode==People && self.person.is_empty(){"搜索人物名字"}else{"文件名、地点或日期"};
                u.add(line_field(u,&mut search_text,hint,(62.+306.*reveal).min(u.available_width().max(85.))).id(Id::new("library search field")))
            });
            if u.ctx().data_mut(|d|d.remove_temp::<bool>(Id::new("focus search"))).unwrap_or(false) {
                resp.request_focus();
            }
            self.mark("筛选", resp.rect + Margin::from(u.spacing().button_padding));
            if self.searching && resp.changed() {
                let filters=if list{filter_terms(&self.search)}else{vec![]};
                self.search=search_text.clone();
                if !filters.is_empty(){
                    if !self.search.is_empty(){self.search.push(' ');}
                    self.search.push_str(&filters.join(" "));
                }
                self.rebuild()
            }
            if self.searching && u.input(|i| i.key_pressed(Key::Escape)) {self.close_search(u.ctx());}
                if !list && !self.search.is_empty() && u.button("清除").clicked(){self.search.clear();self.rebuild();resp.request_focus();}
            if list {
                let active=filter_terms(&self.search);
                let count=active.len();
                let mut change=None;
                let row=u.horizontal_wrapped(|u|{
                    u.spacing_mut().item_spacing.x=9.;
                    u.spacing_mut().button_padding=vec2(12.,8.);
                    let title=if count==0{"\u{e71c}  筛选".to_owned()}else{format!("\u{e71c}  筛选  {count}")};
                    let menu=u.menu_button(RichText::new(title).color(accent(u)),|u|menu_body(u,|u|{
                        u.set_width((u.ctx().screen_rect().width()-56.).clamp(224.,388.));
                        u.spacing_mut().item_spacing=vec2(8.,9.);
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
                                    if button.on_hover_text(match word{
                                        "大文件"=>"文件大小至少 10 MB",
                                        "仅截屏"=>"按截屏文件名和相册名识别",
                                        "近7天"|"近30天"=>"含今天，也可直接输入 2025-07-01..2025-07-15",
                                        _=>"再次点击可取消",
                                    }).clicked(){change=Some(word.to_string());}
                                }
                            });
                        }
                    }));
                    self.mark("组合筛选",menu.response.rect);
                    self.mark("往年今日",menu.response.rect);
                    for word in &active{
                        if filter_chip(u,&format!("{word}   ×"),true).on_hover_text("移除此条件").clicked(){change=Some(word.clone());}
                    }

                    if u.add(Button::new(RichText::new("\u{e74e}  保存智能相册").color(muted(u))).corner_radius(12)).clicked(){self.dialog("保存智能相册");}
                    if u.add_enabled(!self.search.is_empty(),Button::new(RichText::new("清除条件").color(muted(u))).corner_radius(12)).clicked(){
                        self.search.clear();self.rebuild();
                    }
                });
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
                self.mark("筛选",row.response.rect);
            }
            }
            let actual=tray.min_rect().height()+u.spacing().item_spacing.y;
            u.ctx().data_mut(|d|d.insert_temp(key,actual));
            u.add_space(actual*reveal);
        }
        if self.mode == Visual {
            u.horizontal_wrapped(|ui| {
                if self.page_visible("资料库") && ui.button("图片文字").on_hover_text("识别和搜索截图、票据和文档").clicked(){self.work_open("资料库");}
                let w=(ui.max_rect().width()-if self.page_visible("资料库"){258.}else{166.}).clamp(200.,426.);
                let r = search_field(ui, &mut self.visual, "输入画面描述，如海边合照", w);
                self.mark("描述", r.rect + Margin::from(ui.spacing().button_padding));
                if (ui.button("画面搜索").clicked()
                    || entered(&r))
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
        if self.mode != Visual && !self.album.is_empty() {
            u.horizontal(|ui| {
                if ui.button("相册改名").on_hover_text("F2").clicked(){self.rename_scope();}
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
                    let progress=format!("已分析 {} / {}",n(&self.groups["done"]),n(&self.groups["total"]));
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
            lay.height += 7.;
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
        let width=u.available_width()-if names && self.rank.is_none(){63.}else{1.};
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
                Self::scroll_keys(u, self.tour == 0 && self.dialog.kind.is_empty());
                let shelf=if self.selecting {u.ctx().data(|d|d.get_temp::<Rect>(Id::new("glass shelf")))}else{None};
                u.set_min_size(vec2(width, self.layout.height+shelf.map_or(0.,|r|r.height()+30.)));
                let origin = u.min_rect().min;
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
                            if !self.images.masked(&p.id) && lay.style!=mosaic::Style::Grid && r.intersects(clip.expand2(vec2(0.,80.))) {
                                self.images.image(self.images.resource("/thumb/",&p.id));
                            }
                            continue;
                        }
                        let response = u
                            .interact(r.intersect(clip), u.id().with(&p.id), Sense::click())
                            .on_hover_cursor(CursorIcon::PointingHand);
                        if self.dialog.kind.is_empty() && self.tour == 0 && !self.selecting {
                            response.clone().on_hover_text(&p.name);
                        }
                        let r=self.flow.tile(j,r);
                        let selected=self.selection.contains(&p.id);
                        let r=pick_rect(u,response.id,r,selected);
                        let corner=thumb_radius(r,false);
                        tile_thumb(u, &mut self.images, &p.id, r, None, fit);
                        if let Some(glass)=shelf.filter(|s|s.intersects(r)) {
                            if !self.images.masked(&p.id) {
                                let key=self.images.resource("/thumb/",&p.id);
                                if let Some((sample,texture))=self.images.mist.get_mut(&key){
                                    let tex=texture.get_or_insert_with(||u.ctx().load_texture("shelf tint",sample.clone(),TextureOptions::LINEAR));
                                    let clip=glass.shrink2(vec2(8.,2.)).intersect(u.clip_rect());
                                    u.painter().with_clip_rect(clip).add(egui::epaint::RectShape::filled(r,corner,Color32::WHITE).with_texture(tex.id(),Rect::from_min_max(Pos2::ZERO,pos2(1.,1.))));
                                }
                            }
                        }
                        if self.favorites.contains(&p.id) && !self.images.masked(&p.id) {
                            let center = if p.video || names {r.right_top()+vec2(-19.,19.)} else {r.right_bottom()-vec2(19.,19.)};
                            u.painter().circle_filled(center, 12., Color32::from_black_alpha(125));
                            u.painter().text(center, Align2::CENTER_CENTER, "\u{eb52}",
                                FontId::proportional(14.), Color32::WHITE);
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
                            u.painter().rect_stroke(r.shrink(1.), thumb_radius(r,false).saturating_sub(1), Stroke::new(5_f32, Color32::BLACK), StrokeKind::Inside);
                            u.painter().rect_stroke(r.shrink(2.), thumb_radius(r,false).saturating_sub(2), Stroke::new(3_f32, accent(u)), StrokeKind::Inside);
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
                                    }else if self.selection.is_empty(){
                                        self.selecting=false;self.anchor_pick=None;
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
            if !names {
                if self.layout.marks.len()<2 || h<90. {return;}
                let view=out.inner_rect;
                let gutter=Rect::from_min_max(pos2(view.right()-18.,view.top()+18.),pos2(view.right()+18.,view.bottom()-18.));
                self.mark("索引",gutter);
                let id=u.id().with("month float");
                let c=u.ctx().clone();
                let pointer=c.input(|i|i.pointer.hover_pos());
                let near=pointer.is_some_and(|pt|pt.x>=view.right()-58.&&pt.x<=view.right()+40.&&pt.y>=view.top()&&pt.y<=view.bottom());
                let enabled=self.dialog.kind.is_empty()&&!c.memory(|m|m.any_popup_open())&&self.view.is_none();
                let tracking=c.is_being_dragged(id);
                let shown=enabled&&(near||tracking||self.tour>0);
                let t=motion::value(&c,id.with("visible"),if shown{1.}else{0.},0.17);
                if t<=0. && !shown{return;}
                u.set_clip_rect(u.clip_rect().union(gutter));
                let b=u.interact(gutter,id,if shown{Sense::click_and_drag()}else{Sense::hover()}).on_hover_cursor(CursorIcon::PointingHand);
                let line=gutter.shrink2(vec2(0.,12.));
                let count=self.layout.marks.len()-1;
                let mut which=active;
                if shown&&(b.hovered()||tracking||b.is_pointer_button_down_on()||b.clicked()){
                    if let Some(pt)=b.interact_pointer_pos().or(pointer){
                        which=month_at(pt.y,line,count);
                        if b.is_pointer_button_down_on()||tracking||b.clicked(){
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

fn toolbar_active(menu:bool,search:bool,view_rect:Rect,search_rect:Rect)->Option<Rect>{
    if menu {Some(view_rect)} else if search {Some(search_rect)} else {None}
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
fn search_and_view_follow_real_state(){
    let (a,b)=(Rect::ZERO,Rect::EVERYTHING);
    assert_eq!(toolbar_active(false,false,a,b),None);
    assert_eq!(toolbar_active(false,true,a,b),Some(b));
    assert_eq!(toolbar_active(true,false,a,b),Some(a));
    assert_eq!(toolbar_active(true,true,a,b),Some(a));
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
