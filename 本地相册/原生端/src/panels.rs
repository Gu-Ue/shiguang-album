use super::*;
use crate::ui::{accent, line_field, muted, thumb, title, toolbar};
fn person_input(u:&mut Ui,text:&mut String,focused:&mut bool)->Response {
    edit_name(u,text,focused,"输入人物名字",40)
}
fn edit_name(u:&mut Ui,text:&mut String,focused:&mut bool,hint:&str,limit:usize)->Response {
    let mut edit=line_field(u,text,hint,u.available_width())
        .id_salt("person-name-field").font(FontId::proportional(16.)).char_limit(limit).show(u);
    // An already measured modal can open before its layer takes keyboard
    // focus. Do not mark the request complete until the field owns focus.
    if !*focused && u.is_enabled() {
        if edit.response.has_focus() || edit.response.changed() {
            *focused=true;
            return edit.response;
        }
        edit.response.request_focus();
        let range=egui::text::CCursorRange::two(egui::text::CCursor::new(0),egui::text::CCursor::new(text.chars().count()));
        edit.state.cursor.set_char_range(Some(range));
        edit.state.store(u.ctx(),edit.response.id);
    }
    edit.response
}
pub(super) fn label(g: &Value) -> String {
    let name = st(&g["name"]);
    if name.is_empty() {
        "未命名".into()
    } else {
        name
    }
}
pub(crate) fn warning_color(u: &Ui) -> Color32 {
    if u.visuals().dark_mode {
        Color32::from_rgb(255, 163, 152)
    } else {
        Color32::from_rgb(163, 51, 41)
    }
}
fn warning_text(u: &Ui, label: impl Into<String>) -> RichText {
    RichText::new(label).color(warning_color(u))
}

pub(crate) fn primary(u: &Ui, label: &str, danger: bool) -> Button<'static> {
    let fill = if danger { warning_color(u) } else { accent(u) };
    let ink = if !u.visuals().dark_mode { Color32::WHITE }
        else if danger { Color32::from_rgb(56, 16, 11) }
        else { u.visuals().window_fill };
    Button::new(RichText::new(label.to_owned()).strong().color(ink)).fill(fill)
}

fn trash_grid(width:f32,density:f32)->(usize,f32){
    let width=width.max(1.);
    let cols=(((width+mosaic::GAP)/(density.max(1.)+mosaic::GAP)).floor() as usize).max(1);
    (cols,((width+mosaic::GAP)/cols as f32-mosaic::GAP).floor().max(1.))
}
#[test]
fn recycle_grid_keeps_all_tiles_inside_the_viewport(){
    for width in [1.,200.,520.,900.,1320.,2300.] {
        for density in [115.,145.,320.] {
            let (cols,size)=trash_grid(width,density);
            assert!(cols>0 && size>=1.);
            assert!((size+mosaic::GAP)*cols as f32-mosaic::GAP<=width);
            if width>800. {assert!(cols>=2);}
        }
    }
}
fn expiry_label(item:&Value,now:f64)->String {
    match item["expiresAt"].as_f64().map(|end|end-now){
        None=>"期限未知".to_owned(),
        Some(s) if s<=0.=>"待清理".to_owned(),
        Some(s) if s<86400.=>"不足 1 天".to_owned(),
        Some(s)=>format!("剩 {} 天",(s/86400.).ceil() as u64),
    }
}
#[test]
fn remaining_time_is_individual_and_rounds_up(){
    for (left,text) in [(2592000,"剩 30 天"),(86401,"剩 2 天"),(86400,"剩 1 天"),(86399,"不足 1 天"),(0,"待清理"),(-1,"待清理")]{
        assert_eq!(expiry_label(&json!({"expiresAt":100+left}),100.),text);
    }
    assert_eq!(expiry_label(&Value::Null,100.),"期限未知");
}
fn trash_step(index:usize,len:usize,previous:bool,next:bool)->Option<usize>{
    if previous {index.checked_sub(1)} else if next && index+1<len {Some(index+1)} else {None}
}
fn trash_resource(item:&Value,large:bool,mask:bool)->Option<String>{
    if !large && mask && flag(&item["document"]) { return None; }
    let prefix=if large {"/trash-preview/"}else{"/thumb/trash-"};
    Some(format!("{prefix}{}?v={}",st(&item["trashId"]),st(&item["trashVersion"])))
}
fn trash_picture(u:&Ui,images:&mut Images,item:&Value,r:Rect,large:bool){
    let Some(path)=trash_resource(item,large,images.mask_docs) else {
        crate::ui::document_mask(u,r);
        return;
    };
    if large {images.set_pair(&path,"");}
    let p=u.painter_at(r);
    let radius=if large{12}else{crate::ui::thumb_radius(r,false)};
    if !large {p.rect_filled(r,radius,u.visuals().faint_bg_color);}
    if let Some((id,size))=images.image(path.clone()) {
        let scale=r.size()/size;
        let frame=if large{Rect::from_center_size(r.center(),size*scale.min_elem())}else{r};
        let uv=if large{Rect::from_min_max(Pos2::ZERO,pos2(1.,1.))}else{
            Rect::from_center_size(pos2(0.5,0.5),Vec2::splat(size.min_elem())/size)
        };
        egui::Image::new((id,frame.size())).uv(uv).corner_radius(radius).paint_at(u,frame);
        if flag(&item["video"]) {
            let badge=Rect::from_min_size(frame.left_bottom()+vec2(7.,-27.),vec2(if large {66.}else{36.},20.));
            p.rect_filled(badge,8,Color32::from_black_alpha(170));
            p.text(badge.center(),Align2::CENTER_CENTER,if large {"视频封面"}else{"视频"},FontId::proportional(12.),Color32::WHITE);
        }
    } else if images.failed(&path) {
        p.text(r.center(),Align2::CENTER_CENTER,if large {"暂时无法预览，请刷新回收站后再试"}else{"无预览"},
               FontId::proportional(if large {15.}else{12.}),muted(u));
    } else {
        crate::icons::draw(&p,r.center(),19.,muted(u),"更多");
    }
}

#[test]
fn trash_preview_respects_privacy_versions_and_list_edges(){
    let mut row=json!({"trashId":"abc","trashVersion":"one","document":true});
    assert_eq!(trash_resource(&row,false,true),None);
    assert_eq!(trash_resource(&row,false,false).unwrap(),"/thumb/trash-abc?v=one");
    assert_eq!(trash_resource(&row,true,true).unwrap(),"/trash-preview/abc?v=one");
    row["document"]=json!(false);
    row["trashVersion"]=json!("two");
    assert_eq!(trash_resource(&row,false,true).unwrap(),"/thumb/trash-abc?v=two");
    assert_eq!(trash_step(0,2,true,false),None);
    assert_eq!(trash_step(0,2,false,true),Some(1));
    assert_eq!(trash_step(1,2,false,true),None);
    assert_eq!(trash_step(1,2,true,false),Some(0));
}

fn panel_width(kind: &str, screen: f32) -> f32 {
    let preferred: f32 = match kind {
        "回收站预览" => (screen-84.).max(280.),
        "标签与备注" => 716.,
        "页面显示" => 516.,
        "相册管理" | "连接手机" => 706.,
        "备份与恢复" => 618.,
        "成册建议" | "索引与组件" | "导出" | "保存智能相册" | "照片信息" | "人物修正" => 562.,
        _ => 480.,
    };
    preferred.min((screen - 84.).max(280.))
}

fn symbol(name: &str) -> &'static str {
    match name {
        "标签与备注" | "标签" => "标签",
        "资料库"=>"资料库",
        "移动到文件夹"=>"移动",
        "文件位置" | "资料分类" => "文件夹",
        "备注" | "修改名字" => "新对话",
        "整理标记" => "标记",
        "精选回忆"=>"精选回忆",
        "评分" => "评分",
        "改日期" | "日期修复" => "日期修复",
        "导出" => "整本导出",
        "索引与组件" | "相册管理" | "图库管理" | "回忆设置" => "相册管理",
        "连接手机" | "跨设备删除同步" => "连接手机",
        "人物修正" | "人物" | "新建人物" | "添加到人物" | "归到其他人物" => "人物",
        "备份与恢复"=>"恢复",
        "U 盘原件和整理记录" | "U 盘备份"=>"U盘",
        "密钥与身份" => "疑似证件",
        "最近操作" | "恢复文件" => "恢复",
        "任务结果" => "完成",
        "照片信息" | "校验信息" => "文件详情",
        "画面搜索" => "搜索",
        "重复与连拍" => "重复与连拍",
        "保存智能相册"=>"保存",
        "新建相册" | "加入相册" => "新建相册",
        "相册回收站" | "待删" => "回收站",
        _ => "文件详情",
    }
}
pub(crate) fn badge(u: &mut Ui, name: &str, aurora: bool, danger: bool) {
    let color = if danger { warning_color(u) } else { accent(u) };
    let (r, _) = u.allocate_exact_size(vec2(36.,36.),Sense::hover());
    let p = u.painter();
    let base = u.visuals().window_fill;
    if aurora && !danger {
        let a=base.lerp_to_gamma(Color32::from_rgb(45,172,251),0.22);
        let b=base.lerp_to_gamma(Color32::from_rgb(175,88,252),0.21);
        aurora::capsule(p,r,[a,base.lerp_to_gamma(color,0.19),b]);
    } else {
        p.rect_filled(r,12,base.lerp_to_gamma(color,0.15));
    }
    crate::icons::draw(p,r.center(),21.,color,if danger {"警告"}else{symbol(name)});
}

pub(crate) fn section(u: &mut Ui, name: &str, body: impl FnOnce(&mut Ui)) {
    let tone = accent(u);
    let base = u.visuals().window_fill;
    let fill = if frost::active(u) {
        if u.visuals().dark_mode{Color32::from_black_alpha(48)}else{Color32::from_white_alpha(102)}
    }else{base.lerp_to_gamma(tone, if u.visuals().dark_mode {0.055} else {0.043})};
    Frame::new().fill(fill).stroke(Stroke::new(1_f32,base.lerp_to_gamma(tone,0.15)))
        .inner_margin(Margin::symmetric(13,9)).corner_radius(16).show(u, |u| {
        u.set_min_width(u.available_width());
        u.spacing_mut().item_spacing.y = 8.;
        u.horizontal(|u|{
            u.spacing_mut().interact_size.y=20.;
            u.spacing_mut().item_spacing.x=7.;
            crate::icons::inline(u,symbol(name),18.,tone);
            u.label(RichText::new(name).strong().size(16.));
        });
        body(u);
    });
}

pub(crate) fn prose(u: &mut Ui, text: impl Into<String>) {
    u.add(Label::new(RichText::new(text).line_height(Some(22.))).wrap());
}

#[test]
fn dense_panels_leave_a_window_gutter() {
    for width in [540.,720.,900.,1024.] {
        for kind in ["连接手机","标签与备注","相册管理","导出","保存智能相册"] {
            assert!(panel_width(kind,width)+84. <= width);
        }
    }
    assert!(panel_width("标签与备注",900.)>680.);
    assert_eq!(panel_width("移入回收站",900.),480.);
}

fn panel_style(u: &mut Ui) {
    let tone = accent(u);
    let v = u.visuals_mut();
    v.selection.stroke.color = tone;
    for state in [&mut v.widgets.inactive,&mut v.widgets.hovered,&mut v.widgets.active,&mut v.widgets.open] {
        state.corner_radius = 14.into();
    }
    u.spacing_mut().interact_size.y = 34.;
    u.spacing_mut().scroll.bar_width = 6.;
    u.spacing_mut().scroll.floating_width = 4.;
}

fn panel_title(u: &mut Ui, k: &str, aurora: bool, danger: bool) {
    if danger {
        badge(u,k,aurora,true);
        u.label(warning_text(u,k).font(crate::ui::heading(20.)).strong());
    } else {
        title(u,k);
    }
}

// Fade only the clipped edge, leaving the scrollbar and action row unobstructed.
pub(crate) fn scroll_edges(u: &Ui, r: Rect, offset: f32, height: f32) {
    let paint = u.painter().with_clip_rect(r);
    for (bottom, distance) in [(false,offset),(true,height-r.height()-offset)] {
        if distance <= 1. {continue;}
        for i in 0..10 {
            let y = if bottom {r.bottom()-i as f32-0.5} else {r.top()+i as f32+0.5};
            let alpha = (1.-i as f32/10.) * (distance / 10.).min(1.);
            paint.hline(r.x_range(), y, Stroke::new(1_f32,u.visuals().window_fill.gamma_multiply(alpha)));
        }
    }
}



pub(crate) fn action(u: &mut Ui, s: &str) -> bool {
    let response = u.add(primary(u,s,false));
    if response.hovered() {
        crate::ui::glow(u, response.rect, 1., u.visuals().widgets.hovered.corner_radius.nw)
    }
    response.clicked()
}
// Leave space for the header, search field and fixed action row. Size the
// viewport in whole rows so the last row is not cut off when first opened.
const PERSON_HEIGHT: f32 = 122.;
const PERSON_GAP: f32 = 6.;

fn people_grid(width: f32, height: f32, count: usize) -> (usize, usize) {
    let cols = ((width / 104.).floor() as usize).clamp(1, 5);
    // Reserve the dialog padding, controls and at least 24 pt of outer space.
    let rows = ((height - 252.) / (PERSON_HEIGHT + PERSON_GAP)).floor() as usize;
    (cols, rows.clamp(1, 4).min(count.div_ceil(cols).max(1)))
}

fn person_choice(
    u: &mut Ui,
    images: &mut Images,
    g: &Value,
    size: Vec2,
    multiple: bool,
    selected: bool,
) -> bool {
    let name = label(g);
    let count = format!("{} 张", arr(&g["ids"]).len());
    let (_, rect) = u.allocate_space(size);
    let id = u.id().with(("person-choice", g["id"].as_str()));
    let mut res = u
        .interact(rect, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    if res.clicked() {
        res.mark_changed();
    }
    let kind = if multiple {
        WidgetType::Checkbox
    } else {
        WidgetType::RadioButton
    };
    res.widget_info(|| {
        WidgetInfo::selected(kind, u.is_enabled(), selected, format!("{name}，{count}"))
    });
    if res.gained_focus() {
        res.scroll_to_me(None);
    }
    if !u.is_rect_visible(rect) {
        return false;
    }
    let p = u.painter_at(rect);
    let color = accent(u);
    let focused = res.has_focus();
    if selected || res.hovered() {
        p.rect_filled(
            rect,
            12,
            if selected {
                color.gamma_multiply(if u.visuals().dark_mode { 0.13 } else { 0.09 })
            } else {
                u.visuals().extreme_bg_color
            },
        );
    }
    if focused {
        p.rect_stroke(rect, 12, Stroke::new(1.5_f32, color), StrokeKind::Inside);
    }
    let lift=motion::value(u.ctx(),id.with("person-target"),selected as u8 as f32,0.2);
    let expand=motion::appear(u.ctx(),id.with("spread"),0.2);
    let center = rect.center_top() + vec2((1.-expand)*(u.clip_rect().center().x-rect.center().x)*0.76, 45.-5.*lift);
    let photo = Rect::from_center_size(center, Vec2::splat(60.+8.*lift));
    thumb(u, images, &st(&g["cover"]), photo, Some(&g["box"]));
    if selected {
        p.circle_stroke(center, 32.+4.*lift, Stroke::new(2.0_f32, color));
        let badge = center + vec2(24., 23.);
        p.circle_filled(badge, 11., u.visuals().window_fill);
        p.circle_filled(badge, 9., color);
        let ink = u.visuals().window_fill;
        if multiple {
            p.line_segment(
                [badge + vec2(-4., 0.), badge + vec2(-1., 3.)],
                Stroke::new(2.0_f32, ink),
            );
            p.line_segment(
                [badge + vec2(-1., 3.), badge + vec2(5., -3.)],
                Stroke::new(2.0_f32, ink),
            );
        } else {
            p.circle_filled(badge, 4., ink);
        }
    }
    let caption = WidgetText::from(name.as_str()).into_galley(
        u,
        Some(TextWrapMode::Truncate),
        rect.width() - 8.,
        TextStyle::Body,
    );
    let short = caption.elided;
    let pos = Align2::CENTER_CENTER.anchor_size(center + vec2(0., 45.), caption.size());
    p.galley(
        pos.min,
        caption,
        if selected {
            color
        } else {
            u.visuals().text_color()
        },
    );
    p.text(
        center + vec2(0., 64.),
        Align2::CENTER_CENTER,
        count,
        FontId::proportional(13.),
        crate::ui::muted(u),
    );
    let clicked = res.clicked();
    if short {
        res.on_hover_text(name);
    }
    clicked
}

impl Dialog {
    pub(super) fn apply_review(&mut self, result: Result<Value, String>) {
        self.targets.clear();
        self.confirm = false;
        self.cross = match result {
            Ok(data) => data,
            Err(error) if self.reviewing_phone => json!({"phoneError":error}),
            Err(error) => json!({"error":error}),
        };
        self.reviewing_phone = false;
    }

    fn toggle_person(&mut self, id: String, multiple: bool) {
        if !self.targets.remove(&id) {
            if !multiple {
                self.targets.clear();
            }
            self.targets.insert(id);
        }
    }
}

fn page_toggle(u:&mut Ui,id:&str,label:&str,width:f32,on:bool)->bool{
    let (r,b)=u.allocate_exact_size(vec2(width,38.),Sense::click());
    let b=b.on_hover_cursor(CursorIcon::PointingHand);
    b.widget_info(||WidgetInfo::selected(WidgetType::Checkbox,u.is_enabled(),on,label));
    let p=u.painter();
    if b.hovered()||b.has_focus(){p.rect_filled(r,11,u.visuals().widgets.hovered.weak_bg_fill);}
    let fg=u.visuals().text_color();
    crate::icons::draw(p,r.left_center()+vec2(18.,0.),19.,fg,label);
    p.text(r.left_center()+vec2(37.,0.),Align2::LEFT_CENTER,label,FontId::proportional(15.),fg);
    crate::ui::switch_rail(u,r.right_center()-vec2(26.,0.),u.id().with(("visible",id)),on);
    b.clicked()
}

#[test]
fn optional_pages_have_distinct_icons(){
    let icons=crate::navigation::OPTIONAL.map(|(_,name)|name);
    let ctx=Context::default();
    let _=ctx.run(RawInput::default(), |c|for name in icons{
        assert!(crate::icons::draw(&c.debug_painter(),Pos2::ZERO,20.,Color32::WHITE,name),"{name}");
    });
    assert_eq!(icons.into_iter().collect::<HashSet<_>>().len(),icons.len());
}

impl App{
    fn visibility_sheet(&mut self,u:&mut Ui)->bool{
        use crate::navigation::OPTIONAL;
        let w=u.available_width();
        u.spacing_mut().item_spacing.y=7.;
        toolbar(u,|u|{
            crate::icons::inline(u,"页面显示",21.,accent(u));
            u.label(RichText::new("页面显示").font(crate::ui::heading(22.)));
            u.with_layout(Layout::right_to_left(Align::Center),|u|{
                u.label(RichText::new(format!("已显示 {} / {}",OPTIONAL.len().saturating_sub(self.dialog.targets.len()),OPTIONAL.len())).color(muted(u)).size(14.));
            });
        });
        u.label(RichText::new("全部照片、我的相册、相册管理始终显示。").size(14.).color(muted(u)));
        let enabled=self.busy.is_empty()&&self.selection.is_empty()&&self.view.is_none();
        if !enabled {u.weak("请先完成多选或关闭预览。");}
        let limit=(u.ctx().screen_rect().height()-if enabled{202.}else{242.}).max(90.);
        ScrollArea::vertical().id_salt("visible pages").max_height(limit).auto_shrink([false,true]).show(u,|u|{
            u.spacing_mut().item_spacing=vec2(14.,3.);
            let cols=if w>=396.{2}else{1};
            let width=((w-10.-14.*(cols-1) as f32)/cols as f32).floor();
            for (group,range) in [("图库与探索",0..6),("整理与来源",6..12),("设备与帮助",12..14)]{
                u.add_space(9.);
                u.label(RichText::new(group).color(muted(u)).size(13.));
                u.add_space(1.);
                for row in OPTIONAL[range].chunks(cols){
                    u.horizontal(|u|{
                        for &(id,label) in row{
                            let on=!self.dialog.targets.contains(id);
                            if page_toggle(u,id,label,width,on){
                                if on{self.dialog.targets.insert(id.into());}else{self.dialog.targets.remove(id);}
                            }
                        }
                    });
                }
            }
        });
        u.add_space(6.);
        let mut close=false;
        u.spacing_mut().button_padding=vec2(if w<395.{7.}else{14.},9.);
        let small=w<395.;
        if small && self.previous_pages.is_some() && u.button("撤销上次设置").clicked(){
            self.dialog.targets=self.previous_pages.clone().unwrap_or_default();
        }
        toolbar(u,|u|{
            let reset=u.add(Button::new("恢复默认").min_size(vec2(86.,36.)));
            if reset.clicked(){self.dialog.targets=crate::navigation::read_hidden(&Value::Null);}
            if !small{
                if let Some(old)=&self.previous_pages{
                    if u.button("撤销上次设置").clicked(){self.dialog.targets=old.clone();}
                }
            }
            u.with_layout(Layout::right_to_left(Align::Center),|u|{
                if u.add_enabled(enabled,primary(u,"保存",false).min_size(vec2(67.,36.))).clicked(){
                    self.apply_pages(self.dialog.targets.clone());close=true;
                }
                if u.add(Button::new("取消").min_size(vec2(64.,36.))).clicked(){close=true;}
            });
        });
        close
    }
}

impl App {
    pub fn people_sidebar(&mut self,c:&Context) -> bool {
        let id=Id::new("people drawer motion");
        let width=(c.available_rect().width()*0.34).clamp(264.,366.);
        let pos=motion::value(c,id,if self.people_log{1.}else{0.},0.43);
        // Keep both grids at their normal width. Slide the history layer only.
        let amount=width*pos*pos*(3.-2.*pos);
        if amount<0.1{return false;}
        let vis=c.style().visuals.clone();
        let line=vis.text_color().gamma_multiply(0.12);
        let view=c.available_rect();
        let bounds=Rect::from_min_size(view.right_top()-vec2(amount,0.),vec2(width,view.height()));
        let drawer=Area::new(Id::new("people-log")).order(Order::Middle).movable(false)
            .fixed_pos(bounds.min).default_size(bounds.size()).constrain(false)
            .fade_in(false).sense(Sense::click()).show(c,|outer|{
                outer.set_min_size(bounds.size());
                let panel=Rect::from_min_size(bounds.min+vec2(4.,11.),vec2(width-19.,(bounds.height()-25.).max(50.)));
                let body=panel.shrink(15.);
                let mut content=outer.new_child(UiBuilder::new().id_salt("people-body").max_rect(body).layout(Layout::top_down(Align::Min)));
                content.set_clip_rect(view.intersect(panel.expand(1.)));
                let u=&mut content;
                u.painter().rect_filled(panel,19,vis.window_fill.to_opaque());
                frost::sheet(u,panel,19);
                u.painter().rect_stroke(panel,19,Stroke::new(1_f32,line),StrokeKind::Inside);
                let tint=accent(u);
                u.horizontal(|u|{
                    crate::icons::inline(u,"人物",21.,tint);
                    u.label(RichText::new("人物操作记录").font(crate::ui::heading(17.)));
                    u.with_layout(Layout::right_to_left(Align::Center),|u|{
                        if crate::icons::close(u,"收起记录",30.).clicked(){self.people_log=false;c.request_repaint();}
                    });
                });
                u.add_space(12.);
                let list=arr(&self.groups["recent"]);
                if list.is_empty(){u.label(RichText::new("还没有可撤销的人物修正").color(muted(u)));return;}
                let id=Id::new(("people record",self.groups["revision"].to_string()));
                let which=c.data(|d|d.get_temp::<usize>(id).unwrap_or_default()).min(list.len()-1);
                let surface=vis.text_color().gamma_multiply(0.055);
                let mut undo=false;
                let h=(u.available_height()-62.).max(70.);
                ScrollArea::vertical().id_salt(id).max_height(h).auto_shrink([false,false]).show(u,|u|{
                    let row=&list[which];
                    Frame::new().corner_radius(16).fill(surface).stroke(Stroke::new(1_f32,line)).inner_margin(12).show(u,|u|{
                        u.set_width(u.available_width());
                        u.horizontal_wrapped(|u|{
                            u.colored_label(tint,RichText::new(if which==0{"最新一次"}else{"较早记录"}).strong().size(13.));
                            u.with_layout(Layout::right_to_left(Align::Center),|u|{u.label(RichText::new(record_time(row)).size(12.).color(muted(u)));});
                        });
                        u.add_space(6.);
                        u.add(Label::new(RichText::new(st(&row["title"])).font(crate::ui::heading(17.))).wrap());
                        let ids=arr(&row["previewIds"]);
                        if !ids.is_empty(){
                            u.add_space(9.);
                            let side=((u.available_width()-15.)/4.).clamp(26.,76.);
                            u.horizontal(|u|{
                                u.spacing_mut().item_spacing.x=5.;
                                for key in ids.iter().take(4) {
                                    let (tile,_)=u.allocate_exact_size(Vec2::splat(side),Sense::hover());
                                    if u.is_rect_visible(tile){thumb(u,&mut self.images,&st(key),tile,None);}
                                }
                            });
                        }
                        u.add_space(6.);
                        let qty=n(&row["count"]);
                        let mut info=if qty>0{format!("{} 张 · ",qty)}else{String::new()};
                        info.push_str(if which!=0{"仅预览，需先撤销较新的操作"}else if st(&row["title"]).starts_with("删除分组"){"将恢复分组和照片归属，原图保留"}else{"撤销后恢复操作前的人物信息"});
                        u.add(Label::new(RichText::new(info).size(13.).color(muted(u))).wrap());
                    });
                    u.add_space(10.);
                    for (i,r) in list.iter().enumerate().filter(|(i,_)|*i!=which) {
                        let (slot,hit)=u.allocate_exact_size(vec2(u.available_width(),59.),Sense::click());
                        if !u.is_rect_visible(slot){continue;}
                        let hit=hit.on_hover_cursor(CursorIcon::PointingHand);
                        if hit.hovered()||hit.has_focus(){u.painter().rect_filled(slot,11,surface);}
                        let tile=Rect::from_min_size(slot.left_top()+vec2(5.,9.),Vec2::splat(41.));
                        if let Some(key)=arr(&r["previewIds"]).first(){thumb(u,&mut self.images,&st(key),tile,None);}
                        else {u.painter().rect_filled(tile,10,surface);u.painter().text(tile.center(),Align2::CENTER_CENTER,"↶",FontId::proportional(18.),tint);}
                        let mut sub=u.new_child(UiBuilder::new().max_rect(Rect::from_min_max(slot.min+vec2(55.,9.),slot.max-vec2(4.,3.))).layout(Layout::top_down(Align::Min)));
                        let title=st(&r["title"]);
                        sub.add(Label::new(RichText::new(&title).strong().size(14.)).truncate());
                        let mut meta=record_time(r);
                        if n(&r["count"])>0{meta.push_str(&format!("  ·  {} 张",n(&r["count"])));}
                        sub.add(Label::new(RichText::new(meta).size(12.).color(muted(u))).truncate());
                        if hit.clicked(){c.data_mut(|d|d.insert_temp(id,i));u.scroll_to_rect(Rect::from_min_size(u.min_rect().min,Vec2::splat(1.)),Some(Align::TOP));}
                        hit.on_hover_text(title);
                    }
                });
                u.add_space(9.);
                u.horizontal(|u|{
                    if which!=0 {
                        if u.button("返回最新一次").clicked(){c.data_mut(|d|d.insert_temp(id,0usize));}
                    } else {u.label(RichText::new("按时间倒序撤销").size(12.).color(muted(u)));}
                    u.with_layout(Layout::right_to_left(Align::Center),|u|{
                        undo=u.add_enabled(self.people_log&&pos>0.98&&which==0&&self.busy.is_empty()&&flag(&self.groups["canUndo"]),primary(u,"撤销本次",false)).clicked();
                    });
                });
                if undo {self.post("person-correct",json!({"revision":self.groups["revision"],"undo":true}));}
            });
        self.people_log && pos>0.98 && drawer.response.clicked_elsewhere()
            && self.dialog.kind.is_empty() && !c.memory(|m|m.any_popup_open())
    }
    pub fn cards(&mut self, u: &mut Ui) {
        let people = self.mode == People;
        let gap = if people { 18. } else { 23. };
        let width = u.available_width() - 14.;
        if !people {
            self.layout.width = width;
            self.layout.cols = ((width + gap) / (self.album_width + gap)).floor().max(1.) as usize;
            if self.dialog.kind.is_empty() && !u.ctx().memory(|m| m.any_popup_open()) {
                self.wheel(u, true);
            }
        }
        let cols=if people {
            ((width+gap)/178.).floor().max(1.) as usize
        }else{((width+gap)/(self.album_width+gap)).floor().max(1.) as usize};
        let w = ((width + gap) / cols as f32).floor() - gap;
        let h = if people { w } else { (w / 1.22).round() };
        let mut cards = vec![];
        let q = self.search.to_lowercase();
        if people {
            for g in arr(&self.groups["groups"]) {
                let count = arr(&g["ids"]).len();
                if self.visible_person(g,&q) {
                    cards.push((
                        label(g),
                        st(&g["cover"]),
                        count,
                        st(&g["id"]),
                        Some(g["box"].clone()),
                        0,
                    ));
                }
            }
        }
        let cards = if people { &cards } else { &self.album_cards };
        let mut cover_pick=None;
        let mut chosen = None;
        let mut rename=None;
        let mut picked = HashSet::new();
        if !people && self.selecting {
            for id in &self.selection {
                if let Some(&idx) = self.index.get(id) {
                    picked.insert(self.photos[idx].album.clone());
                }
            }
        }
        if cards.is_empty() {
            if people && self.groups.is_null() {
                u.horizontal(|u| {
                    u.spinner();
                    u.label("正在读取本机人物索引…");
                });
            } else {
                self.empty_state(u);
            }
            return;
        }
        let mut sc = ScrollArea::vertical().id_salt(("cards", people, self.tour > 0));
        if let Some(y) = self.layout.jump.take() {
            sc = sc.vertical_scroll_offset(y)
        }
        u.spacing_mut().item_spacing = vec2(gap, 16.);
        let can_clear = if people {self.picking_people && self.dialog.kind.is_empty() && self.tour==0
            && self.busy.is_empty() && !u.ctx().memory(|m|m.any_popup_open())}else{self.can_deselect(u)};
        let viewport = u.available_rect_before_wrap();
        let cards_area = sc.auto_shrink([false, false]).show_rows(u, h + 74., cards.len().div_ceil(cols), |u, range| {
            Self::scroll_keys(u, self.tour == 0 && self.dialog.kind.is_empty());
            let clear = can_clear && crate::ui::blank_clicked(u, viewport);
            let range_end=range.end;
            for row in range {
                u.horizontal(|u| {
                    for (name, key, count, gid, b, videos) in
                        cards.iter().skip(row * cols).take(cols)
                    {
                        let (r, res) = u.allocate_exact_size(vec2(w, h + 74.), Sense::click());
                        let cover = Rect::from_min_size(r.min, vec2(w, h));
                        let t = u.ctx().animate_bool_with_time(u.id().with(("card hover",people,name,gid)), res.hovered(), 0.16);
                        let cover=if self.aurora && !people {
                            for (inset,dy,rgb) in [(18.,0.,Color32::from_rgb(159,121,237)),(9.,5.,Color32::from_rgb(78,178,228))] {
                                let edge=Rect::from_min_max(cover.min+vec2(inset,dy),cover.right_top()+vec2(-inset,48.));
                                u.painter().rect_filled(edge,16,rgb.gamma_multiply(0.54+t*0.4));
                            }
                            Rect::from_min_max(cover.min+vec2(0.,10.),cover.max)
                        }else{cover};
                        let full_cover=cover;
                        let selected=people && self.picked_people.contains(gid);
                        let pick_id=u.id().with(("person selection",gid));
                        let cover=if people {crate::ui::pick_rect(u,pick_id,cover,selected)}else{cover};
                        let corner=crate::ui::thumb_radius(cover,b.is_some());
                        if self.images.mask_docs && !people && ["卡证","证件","卡包","钱包"].iter()
                            .any(|x|crate::ui::album_label(name).contains(x)){
                            crate::ui::document_mask(u,cover);
                        } else {
                            let custom=self.flights.covers.get(name).filter(|id|self.index.get(*id).is_some_and(|&i|self.photos[i].in_album(name)));
                            if !people && custom.is_none() && *count>=4 {
                                let pictures=&self.albums[name];
                                let collage=self.flights.collages.get(name).filter(|ids|ids.iter().all(|id|self.index.get(id).is_some_and(|&i|self.photos[i].in_album(name))));
                                for (j,&i) in pictures.iter().take(4).enumerate(){
                                    let id=collage.as_ref().map(|set|&set[j]).unwrap_or(&self.photos[i].id);
                                    let target=flights::cell(cover,j);
                                    thumb(u,&mut self.images,id,target,None);
                                }
                            }else{
                                thumb(u,&mut self.images,if people{key}else{custom.unwrap_or(key)},cover,b.as_ref());
                            }
                            if let Some((dest,id,born))=&self.returning_photo{
                                let t=born.elapsed().as_secs_f32()/0.32;
                                if t<1. && people && dest==gid && !self.people_log && u.is_rect_visible(cover){
                                    let k=motion::out(t);
                                    let source=viewport.center_bottom()-vec2(0.,34.);
                                    let point=source.lerp(cover.center(),k)-vec2(0.,46.*(t*std::f32::consts::PI).sin());
                                    let tile=Rect::from_center_size(point,Vec2::splat(62.-31.*k));
                                    let paint=u.painter().clone().with_layer_id(LayerId::new(Order::Foreground,Id::new("undo return")));
                                    paint.rect_filled(tile.expand(2.),14,accent(u));
                                    let mut icon=u.new_child(UiBuilder::new().max_rect(tile).layer_id(paint.layer_id()));
                                    icon.set_clip_rect(viewport);
                                    thumb(&icon,&mut self.images,id,tile,None);
                                    u.ctx().request_repaint();
                                }
                            }
                        }
                        if t > 0. {
                            if people && self.aurora && res.hovered(){aurora::beam(u.painter(),cover,t,corner);}
                            crate::ui::glow(u, cover, t, corner);
                        }
                        // Paint inside the existing card. Allocating a conditional
                        // widget here shifts the row cursor and subsequent auto IDs.
                        let change=Rect::from_min_size(cover.right_top()+vec2(-88.,8.),vec2(80.,32.));
                        let can_change=!people && !self.selecting && self.dialog.kind.is_empty() && self.tour==0;
                        if can_change && t>0. {
                            let over=res.hover_pos().is_some_and(|p|change.contains(p));
                            let ink=Color32::WHITE.gamma_multiply(t);
                            u.painter().rect_filled(change,16,Color32::from_black_alpha(if over{185}else{137}).gamma_multiply(t));
                            u.painter().text(change.center(),Align2::CENTER_CENTER,"更换封面",FontId::proportional(14.),ink);
                        }
                        let painter = u.painter_at(r);
                        let caption = if people {
                            name.as_str()
                        } else {
                            self.album_aliases.get(name).map(String::as_str).unwrap_or_else(||crate::ui::album_label(name))
                        };
                        let origin = full_cover.left_bottom() + vec2(4., 12.);
                        // Clip both lines within their own column, including large video counts.
                        let draw = |pos, text, font, color| {
                            let mut job = egui::text::LayoutJob::simple_singleline(text, font, color);
                            job.wrap.max_width = w - 8.;
                            job.wrap.max_rows = 1;
                            job.wrap.break_anywhere = true;
                            painter.galley(pos, painter.layout_job(job), color);
                        };
                        draw(
                            origin,
                            caption.to_owned(),
                            crate::ui::heading(17.),
                            if res.hovered() { accent(u) } else { u.visuals().text_color() },
                        );
                        let meta = if *videos > 0 {
                            format!("{count} 项  ·  {videos} 个视频")
                        } else {
                            format!("{count} 项")
                        };
                        draw(origin + vec2(0., 26.), meta, FontId::proportional(14.), muted(u));
                        if self.dialog.kind.is_empty() && self.tour == 0 {
                            if !self.picking_people {res.clone().on_hover_text(if people {format!("{name}  点名字或按 F2 改名，右键多选")}else{format!("{name}  F2 改显示名")});}
                            if res.hovered() && !u.ctx().wants_keyboard_input() && self.busy.is_empty()
                                && !u.ctx().memory(|m|m.any_popup_open()) && self.selection.is_empty() && self.picked_people.is_empty()
                                && crate::ui::shortcut(u.ctx(),Key::F2,Modifiers::NONE) {
                                rename=Some(if people {gid.clone()}else{name.clone()});
                            }
                        }
                        if !people && self.selecting {
                            let active = picked.contains(name);
                            let center = cover.min + vec2(21., 21.);
                            painter.circle_filled(
                                center,
                                12.,
                                if active {
                                    accent(u)
                                } else {
                                    Color32::from_black_alpha(110)
                                },
                            );
                            painter.circle_stroke(
                                center,
                                12.,
                                Stroke::new(1.5_f32, Color32::WHITE),
                            );
                            if active {
                                painter.rect_stroke(
                                    cover,
                                    corner,
                                    Stroke::new(3_f32, accent(u)),
                                    StrokeKind::Inside,
                                );
                                crate::icons::draw(&painter,center,16.,u.visuals().panel_fill,"完成");
                            }
                        }
                        let res = res.on_hover_cursor(CursorIcon::PointingHand);
                        if people && self.dialog.kind.is_empty() && self.tour==0 {
                            crate::ui::pick_mark(u,pick_id,cover,corner,selected,self.picking_people,self.frost,self.aurora);
                            if res.secondary_clicked() || res.clicked() && (self.picking_people || u.input(|i|i.modifiers.ctrl)) {
                                self.picking_people=true;
                                if let Some(i)=self.picked_people.iter().position(|g|g==gid){self.picked_people.remove(i);}
                                else {self.picked_people.push(gid.clone());}
                            }else if res.clicked() && res.interact_pointer_pos().is_some_and(|p|p.y>full_cover.bottom()){
                                rename=Some(gid.clone());
                            }else if res.clicked(){chosen=Some((name.clone(),gid.clone()));}
                        }else if !people
                            && (res.secondary_clicked()
                                || (res.clicked()
                                    && (self.selecting || u.input(|i| i.modifiers.ctrl))))
                        {
                            self.selecting = true;
                            let mods = u.input(|i| i.modifiers);
                            let start = self
                                .anchor_pick
                                .as_ref()
                                .filter(|_| mods.shift && res.clicked())
                                .and_then(|id| cards.iter().position(|c| c.0 == *id));
                            let mut range = HashSet::new();
                            if let Some(a) = start {
                                let end = cards.iter().position(|c| c.0 == *name).unwrap();
                                range.extend(
                                    cards[a.min(end)..=a.max(end)].iter().map(|c| c.0.as_str()),
                                );
                                if !mods.ctrl {
                                    self.selection.clear()
                                }
                            } else {
                                self.anchor_pick = Some(name.clone());
                                range.insert(name.as_str());
                            }
                            let remove = start.is_none() && picked.contains(name);
                            for &idx in &self.filtered {
                                let p = &self.photos[idx];
                                if range.contains(p.album.as_str()) {
                                    if remove {
                                        self.selection.remove(&p.id);
                                    } else {
                                        self.selection.insert(p.id.clone());
                                    }
                                }
                            }
                        } else if can_change && res.clicked() && res.interact_pointer_pos().is_some_and(|p|change.contains(p)){
                            cover_pick=Some((name.clone(),key.clone()));
                        } else if res.clicked() {
                            self.flights.book=Some((name.clone(),cover,self.layout.top,Instant::now(),false));
                            chosen = Some((name.clone(), gid.clone()))
                        }
                    }
                });
            }
            if people && self.picking_people && range_end==cards.len().div_ceil(cols) { u.add_space(76.); }
            clear
        });
        if let (Some((_,cover,_,at,true)),Some(bounds))=(&self.flights.book,self.flights.bounds) {
            let t=flights::step(u.ctx(),*at,0.48);
            if t<1. {
                let mut overlay=u.new_child(UiBuilder::new().max_rect(viewport));
                overlay.set_clip_rect(viewport.intersect(u.clip_rect()));
                overlay.set_opacity((1.-t).min(0.38)/0.38);
                for (key,r) in &self.flights.tiles {
                    thumb(&overlay,&mut self.images,key,flights::blend(*r,flights::folded(*cover,bounds,*r),t),None);
                }
            }else{self.flights.book=None;}
        }
        if cards_area.inner {
            if people {self.picking_people=false;self.picked_people.clear();}
            else {self.finish_selection();}
        }
        self.layout.top = cards_area.state.offset.y;
        if let Some((album,default))=cover_pick {
            self.flights.swap=None;
            self.dialog("更换封面");
            self.dialog.ids=std::iter::once(default.clone()).chain(self.albums[&album].iter().map(|&i|self.photos[i].id.clone()).filter(|id|id!=&default)).collect();
            if let Some(ids)=self.collage(&album).cloned(){
                self.dialog.option=2;self.dialog.cover_picks=ids.to_vec();
            }else if let Some(id)=self.flights.covers.get(&album).filter(|s|self.dialog.ids.contains(s)){
                self.dialog.option=1;self.dialog.cover_picks=vec![id.clone()];
            }
            self.dialog.text=album;
            return;
        }
        if let Some(key)=rename {
            motion::key_hint(u.ctx(),"F2");
            if people {self.rename_group(&key);}else{self.album_rename("folder",&key);}
        }else if let Some((name, gid)) = chosen {
            self.searching = false;
            self.search.clear();
            if people {
                self.person = gid
            } else {
                self.mode = All;
                self.album = name
            }
            self.rebuild()
        }
    }
    pub(super) fn trash_select_all(&mut self){
        self.selecting=true;
        self.selection=arr(&self.trash).iter().map(|v|st(&v["trashId"])).collect();
    }
    pub(super) fn trash_shelf(&mut self,u:&mut Ui){
        let n=self.selection.len();
        if n==0{u.weak("点选要恢复或删除的照片");return;}
        if u.button("清除选择").clicked(){self.selection.clear();return;}
        if u.add(primary(u,"恢复原位置",false)).clicked(){self.dialog("恢复文件");}
        if u.add(primary(u,"永久删除",true)).clicked(){self.dialog("永久删除");}
    }
    pub fn trash_ui(&mut self, u: &mut Ui) {
        let width=(u.available_width()-6.).max(1.);
        self.layout.width=width;
        if self.dialog.kind.is_empty() && !u.ctx().memory(|m|m.any_popup_open()) {
            self.wheel(u,true);
        }
        if !self.trash.is_array() {
            if self.trash_failed {
                u.label("回收站读取失败");
                if u.button("重试").clicked(){self.trash_failed=false;self.client.get("trash");}
            } else { u.horizontal(|u|{u.spinner();u.label("正在读取回收站…");}); }
            return;
        }
        let rows = arr(&self.trash);
        if rows.is_empty() {
            self.empty_state(u);
            return;
        }
        let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs_f64();
        u.ctx().request_repaint_after(std::time::Duration::from_secs(60));
        let hint=if self.trash_oldest{"最早移入的排在前面，满 30 天后自动清理"}else{"最近移入的排在前面，满 30 天后自动清理"};
        u.label(RichText::new(hint).size(13.).color(muted(u)));
        u.add_space(6.);
        let mut open=None;
        let (cols,size)=trash_grid(width,self.density);
        u.spacing_mut().item_spacing.y=mosaic::GAP;
        let available=(u.available_height()-if self.selecting{84.}else{0.}).max(64.);
        ScrollArea::vertical().max_height(available).id_salt("trash grid").auto_shrink([false,true])
            .show_rows(u,size,rows.len().div_ceil(cols),|u,visible|{
                Self::scroll_keys(u,self.tour==0 && self.dialog.kind.is_empty());
                for row in visible {
                    let (area,_)=u.allocate_exact_size(vec2(u.available_width(),size),Sense::hover());
                    for (col,item) in rows[row*cols..].iter().take(cols).enumerate(){
                        let tile=Rect::from_min_size(area.min+vec2(col as f32*(size+mosaic::GAP),0.),Vec2::splat(size));
                        if !u.is_rect_visible(tile){continue;}
                        let id=Id::new(("trash tile",item["trashId"].as_str()));
                        let hit=u.interact(tile,id,Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                        let rid=st(&item["trashId"]);
                        let safe=self.dialog.kind.is_empty() && self.tour==0 && self.busy.is_empty();
                        if safe && (hit.clicked()||hit.secondary_clicked()){
                            if self.selecting||hit.secondary_clicked()||u.input(|i|i.modifiers.ctrl){
                                self.selecting=true;
                                if !self.selection.remove(&rid){self.selection.insert(rid.clone());}
                            }else{open=Some(rid.clone());}
                        }
                        let picked=self.selecting && self.selection.contains(&rid);
                        let r=crate::ui::pick_rect(u,id,tile,picked);
                        let corner=crate::ui::thumb_radius(r,false);
                        trash_picture(u,&mut self.images,item,r,false);
                        let mut label=expiry_label(item,now);
                        if r.width()<117. && self.selecting {label=label.replace("不足 1 天","<1 天").replace("剩 ","");}
                        let font=FontId::proportional(if size<130.{11.}else{12.});
                        let g=u.painter().layout_no_wrap(label.clone(),font,Color32::WHITE);
                        let chip=Rect::from_min_size(r.right_top()+vec2(-g.size().x-21.,8.),g.size()+vec2(14.,7.));
                        let urgent=item["expiresAt"].as_f64().is_some_and(|end|end-now<86400.);
                        u.painter().rect_filled(chip,12,if urgent{Color32::from_rgba_unmultiplied(98,43,24,222)}else{Color32::from_black_alpha(162)});
                        u.painter().galley(chip.min+vec2(7.,3.5),g,Color32::WHITE);
                        crate::ui::pick_mark(u,id,r,corner,picked,self.selecting,self.frost,self.aurora);
                        if safe{
                            if !picked && (hit.hovered()||hit.has_focus()){
                                u.painter().rect_stroke(r,corner,Stroke::new(2_f32,accent(u)),StrokeKind::Inside);
                            }
                            if !self.images.mask_docs || !flag(&item["document"]) {
                                hit.on_hover_text(st(&item["name"]));
                            }
                        }
                    }
                }
            });
        if let Some(id)=open {
            self.dialog("回收站预览");
            self.dialog.ids=vec![id];
            self.dialog.confirm=true; // Show the file inspector by default.
        }
    }

    fn trash_preview_ui(&mut self,u:&mut Ui)->bool {
        crate::viewer::cinema_style(u);
        let rows=arr(&self.trash);
        let Some(index)=rows.iter().position(|r|r["trashId"].as_str()==self.dialog.ids.first().map(String::as_str)) else {
            u.label("此项目已不在回收站。");
            return crate::ui::back_button(u,"返回回收站").clicked();
        };
        let item=&rows[index];
        let name=st(&item["name"]);
        let path=st(&item["path"]);
        let mut close=false;
        let mut restore=false;
        let mut purge=false;
        toolbar(u,|u|{
            close=crate::ui::back_button(u,"返回回收站").clicked();
            u.add_sized([(u.available_width()-395.).max(60.),36.],Label::new(RichText::new(&name).size(16.)).truncate().halign(Align::Min)).on_hover_text(&name);
            u.with_layout(Layout::right_to_left(Align::Center),|u|{
                restore=u.add(primary(u,"恢复原位置",false)).clicked();
                purge=u.add(primary(u,"永久删除",true)).clicked();
                if crate::ui::header_action(u,"文件详情","文件详情  Ctrl + I",self.dialog.confirm).clicked()
                    || u.input(|i|i.modifiers.ctrl&&i.key_pressed(Key::I)) {
                    self.dialog.confirm=!self.dialog.confirm;
                }
                u.label(format!("{} / {}",index+1,rows.len()));
            });
        });
        u.add_space(10.);
        let (area,_)=u.allocate_exact_size(vec2(u.available_width(),(u.ctx().screen_rect().height()-160.).max(175.)),Sense::hover());
        let mut stage=area;
        if self.dialog.confirm {
            let width=(area.width()*0.31).clamp(257.,342.);
            let panel=Rect::from_min_max(pos2(area.right()-width,area.top()),area.max);
            stage.max.x=panel.left()-8.;
            u.painter().rect_filled(panel,17,u.visuals().text_color().gamma_multiply(0.065));
            let mut info=u.new_child(UiBuilder::new().max_rect(panel.shrink(17.)));
            info.spacing_mut().item_spacing.y=6.;
            ScrollArea::vertical().id_salt(("deleted info",index)).auto_shrink([false,false]).show(&mut info,|u|{
                u.label(RichText::new("文件详情").font(crate::ui::heading(19.)));
                let dimensions=if n(&item["width"])>0&&n(&item["height"])>0{
                    format!("{} × {}",n(&item["width"]),n(&item["height"]))
                }else{String::new()};
                for (label,value) in [("文件名",name),("移入时间",st(&item["deletedAt"])),("拍摄日期",st(&item["date"])),
                    ("尺寸",dimensions),("大小",fmt_size(n(&item["size"]))),("原位置",path)]{
                    if value.is_empty(){continue;}
                    u.add_space(6.);
                    u.label(RichText::new(label).size(13.).color(muted(u)));
                    let mut job=egui::text::LayoutJob::simple(value,FontId::proportional(15.),u.visuals().text_color(),u.available_width().max(1.));
                    job.wrap.break_anywhere=true;
                    u.add(Label::new(job).wrap().selectable(true));
                }
            });
        }
        trash_picture(u,&mut self.images,item,stage.shrink2(vec2(43.,2.)),true);
        let mut previous=u.input(|i|i.key_pressed(Key::ArrowLeft));
        let mut next=u.input(|i|i.key_pressed(Key::ArrowRight));
        for (x,forward,enabled,clicked) in [(stage.left()+18.,false,index>0,&mut previous),(stage.right()-18.,true,index+1<rows.len(),&mut next)] {
            if enabled && crate::icons::page_button(u,Rect::from_center_size(pos2(x,stage.center().y),vec2(36.,42.)),forward).clicked(){*clicked=true;}
        }
        if restore || purge {
            self.images.clear_large();
            self.dialog.kind=if purge{"永久删除"}else{"恢复文件"}.into();
            self.dialog.confirm=false;
        }else if let Some(to)=trash_step(index,rows.len(),previous,next) {
            self.dialog.ids=vec![st(&rows[to]["trashId"])];
        }
        close
    }
    pub fn tools(&mut self, u: &mut Ui) {
        let can_add = if let Some(j) = self.view {
            !self.photos[self.filtered[j]].video
        } else {
            self.selection
                .iter()
                .any(|id| self.index.get(id).is_some_and(|&i| !self.photos[i].video))
        };
        if (self.view.is_some() || self.selection.len()==1) && u.button("重命名    F2").clicked() {
            u.memory_mut(|m|m.close_popup());
            self.dialog("重命名");
        }
        let names = if self.person.is_empty() {
            vec!["添加到人物", "移动到文件夹", "移入回收站"]
        } else {
            vec!["移出人物", "归到其他人物"]
        };
        for name in names {
            if name == "添加到人物" && !can_add {
                continue;
            }
            let text = if name == "移入回收站" { warning_text(u, name) } else { RichText::new(name) };
            if u.button(text).clicked() {
                u.memory_mut(|m|m.close_popup());
                self.dialog(name);
            }
        }
    }
    pub(super) fn dismiss_dialog(&mut self) {
        if self.dialog.kind=="回收站预览" {self.images.clear_large();}
        let parent=self.dialog.parent_settings;
        self.dialog=Default::default();
        if let Some((tab,help))=parent {
            self.dialog("相册管理");
            self.dialog.option=tab;
            self.dialog.phone_help=help;
        }
    }
    pub fn dialog(&mut self, k: &str) {
        if k == "连接手机" {
            self.phone_at=Instant::now();
            self.client.post("phone",json!({"action":"status","host":self.host}));
        }
        if k == "相册管理" {
            self.client.get("backup-status");
        }
        let mut ids = if let Some(j) = self.view {
            vec![self.photos[self.filtered[j]].id.clone()]
        } else {
            self.selection.iter().cloned().collect::<Vec<_>>()
        };
        if k=="导出" && ids.len()>1 {
            let order:HashMap<_,_>=self.filtered.iter().enumerate().map(|(j,&i)|(&self.photos[i].id,j)).collect();
            ids.sort_by_key(|id|order.get(id).copied().unwrap_or(usize::MAX));
        }
        if k == "添加到人物" {
            ids.retain(|id| self.index.get(id).is_some_and(|&i| !self.photos[i].video));
            self.client.get("people")
        }
        let parent_settings=if self.tour==0 && self.dialog.kind=="相册管理"
                && matches!(k,"页面显示"|"最近操作"|"连接手机") {
            Some((self.dialog.option,self.dialog.phone_help))
        } else if self.dialog.kind==k { self.dialog.parent_settings } else { None };
        self.dialog = Dialog {
            parent_settings,
            kind: k.into(),
            ids,
            option: if k=="保存智能相册" {crate::work::ratings().iter().position(|s|self.work.rule["rating"]==*s).unwrap_or(0)}else{0},
            choice: if k=="保存智能相册" {st(&self.work.rule["tag"])}else{String::new()},
            extra: if k=="保存智能相册" {self.search.clone()} else {String::new()},
            ..Default::default()
        };
        if k=="重命名" {
            if let [id]=self.dialog.ids.as_slice() {
                if let Some(&i)=self.index.get(id) {
                    let path=std::path::Path::new(&self.photos[i].name);
                    self.dialog.text=path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                    self.dialog.extra=path.extension().unwrap_or_default().to_string_lossy().into_owned();
                }
            }
        }
        if k=="页面显示" {self.dialog.targets=self.hidden.clone();}
        if k=="标签与备注" {self.init_editor();}
    }
    fn choose_people(&mut self, u: &mut Ui, kind: &str) -> bool {
        let multiple = kind == "添加到人物";
        let screen = u.ctx().screen_rect();
        let people = arr(&self.groups["groups"]);
        let compact = (1..=3).contains(&people.len());
        let max_width = if compact { 396. } else { 552. };
        let width = (screen.width() - 80.).clamp(280., max_width);
        let muted = crate::ui::muted(u);
        let color = accent(u);
        let mut close = false;
        let mut submit = false;
        u.set_width(width);
        u.spacing_mut().item_spacing.y = 12.;
        u.horizontal(|u| {
            u.vertical(|u| {
                u.spacing_mut().item_spacing.y = 3.;
                u.horizontal(|u| panel_title(u,kind,self.aurora,false));
                let hint = if multiple {
                    "可多选人物，原文件不变"
                } else {
                    "单选人物，仅调整分组"
                };
                u.colored_label(
                    muted,
                    RichText::new(format!("{} 张照片  ·  {hint}", self.dialog.ids.len())).size(14.),
                );
            });
            u.with_layout(Layout::right_to_left(Align::Min), |u| {
                close = crate::icons::close(u,"关闭 (Esc)",32.)
                    .clicked();
            });
        });
        let source_h=if screen.height()>=640. && !self.dialog.ids.is_empty() {99.}else{0.};
        if source_h>0. {
            let (line,_)=u.allocate_exact_size(vec2(width,source_h-12.),Sense::hover());
            u.painter().rect_filled(line,15,color.gamma_multiply(0.075));
            let count=self.dialog.ids.len();
            let show=count.min(3);
            for (i,id) in self.dialog.ids.iter().take(show).enumerate(){
                let tile=Rect::from_center_size(line.left_center()+vec2(46.+i as f32*26.,0.),Vec2::splat(68.));
                u.painter().rect_filled(tile.expand(2.),13,u.visuals().window_fill);
                thumb(u,&mut self.images,id,tile,None);
            }
            let info=line.left_center()+vec2(70.+show as f32*26.,0.);
            u.painter().text(info-vec2(0.,12.),Align2::LEFT_CENTER,format!("待核对 · {count} 张"),crate::ui::heading(16.),color);
            let note=if self.dialog.targets.is_empty() {"请选择下方人物".to_string()}else{
                let first=people.iter().find(|v|self.dialog.targets.contains(&st(&v["id"]))).map(label).unwrap_or_default();
                let name=first.chars().take(8).collect::<String>();
                if multiple{format!("添加至 {name} 等 {} 人",self.dialog.targets.len())}else{format!("改归 {name}")}
            };
            let hint=u.painter().layout_no_wrap(note,FontId::proportional(14.),muted);
            u.painter().with_clip_rect(line.shrink(6.)).galley(info+vec2(0.,3.),hint,muted);
        }
        u.add_enabled_ui(self.busy.is_empty(), |u| {
            let search = u.add(
                TextEdit::singleline(&mut self.dialog.filter)
                    .hint_text(RichText::new("搜索人物名字").color(muted))
                    .desired_width(f32::INFINITY)
                    .margin(Margin {
                        left: 38,
                        right: 38,
                        top: 10,
                        bottom: 10,
                    }),
            );
            // TextEdit returns the text rectangle, excluding its margins.
            let icon = search.rect.left_center() - vec2(20., 1.);
            u.painter()
                .circle_stroke(icon, 6., Stroke::new(1.6_f32, muted));
            u.painter().line_segment(
                [icon + vec2(4., 4.), icon + vec2(9., 9.)],
                Stroke::new(1.6_f32, muted),
            );
            let mut reset = search.changed();
            if !self.dialog.filter.is_empty() {
                let clear = Rect::from_center_size(
                    search.rect.right_center() + vec2(18., 0.),
                    Vec2::splat(30.),
                );
                let mut overlay = u.new_child(UiBuilder::new().max_rect(clear));
                if crate::icons::close(&mut overlay,"清空搜索",clear.height().min(clear.width()))
                    .clicked()
                {
                    self.dialog.filter.clear();
                    search.request_focus();
                    reset = true;
                }
            }
            let q = self.dialog.filter.trim().to_lowercase();
            let groups: Vec<_> = people
                .iter()
                .filter(|g| {
                    g["id"] != self.person && (q.is_empty() || label(g).to_lowercase().contains(&q))
                })
                .collect();
            let (cols, rows) = people_grid(width, screen.height()-source_h, people.len());
            let height = rows as f32 * (PERSON_HEIGHT + PERSON_GAP) - PERSON_GAP;
            if groups.is_empty() {
                let msg = if self.groups.is_null() {
                    "正在读取人物…"
                } else if q.is_empty() {
                    "暂无可选人物"
                } else {
                    "没有找到匹配的人物"
                };
                let (r, _) = u.allocate_exact_size(vec2(width, height), Sense::hover());
                u.painter().text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    msg,
                    FontId::proportional(15.),
                    muted,
                );
            } else {
                u.scope(|u| {
                    u.spacing_mut().item_spacing = Vec2::splat(PERSON_GAP);
                    u.spacing_mut().scroll.dormant_handle_opacity = 0.38;
                    u.spacing_mut().scroll.floating_width = 3.;
                    let mut scroll = ScrollArea::vertical()
                        .id_salt("people-choices")
                        // A move and press can arrive together. Only scroll from motion after press.
                        .drag_to_scroll(!u.input(|i| i.pointer.any_pressed()))
                        .min_scrolled_height(height)
                        .max_height(height)
                        .auto_shrink([false, false]);
                    if reset {
                        scroll = scroll.vertical_scroll_offset(0.);
                    }
                    scroll.show_rows(u, PERSON_HEIGHT, groups.len().div_ceil(cols), |u, range| {
                        let gutter = if groups.len() > rows * cols { 10. } else { 0. };
                        let cell = (u.available_width() - gutter - PERSON_GAP * (cols - 1) as f32)
                            / cols as f32;
                        for row in range {
                            u.horizontal(|u| {
                                if groups.len() < cols {
                                    u.add_space(
                                        (cols - groups.len()) as f32 * (cell + PERSON_GAP) / 2.,
                                    );
                                }
                                for g in groups.iter().skip(row * cols).take(cols) {
                                    let id = st(&g["id"]);
                                    let selected = self.dialog.targets.contains(&id);
                                    if person_choice(
                                        u,
                                        &mut self.images,
                                        g,
                                        vec2(cell, PERSON_HEIGHT),
                                        multiple,
                                        selected,
                                    ) {
                                        self.dialog.toggle_person(id, multiple);
                                    }
                                }
                            });
                        }
                    });
                });
            }
            u.add_space(6.);
            u.spacing_mut().interact_size.y = 38.;
            u.horizontal(|u| {
                let n = self.dialog.targets.len();
                u.colored_label(if n == 0 { muted } else { color }, format!("已选 {n} 人"));
                if n > 0
                    && multiple
                    && u.add(Button::new(RichText::new("清空").size(14.).color(muted)).frame(false))
                        .on_hover_text("清空已选人物")
                        .clicked()
                {
                    self.dialog.targets.clear();
                }
                u.with_layout(Layout::right_to_left(Align::Center), |u| {
                    let text = if multiple {
                        "确认添加"
                    } else {
                        "确认归组"
                    };
                    let button = Button::new(RichText::new(text).color(u.visuals().window_fill))
                        .fill(color)
                        .min_size(vec2(108., 38.));
                    submit = u
                        .add_enabled(!self.dialog.targets.is_empty(), button)
                        .clicked();
                    close |= u
                        .add_sized([76., 38.], Button::new("取消").frame(false))
                        .clicked();
                });
            });
        });
        if submit {
            let mut body = json!({"revision":self.groups["revision"],"ids":self.dialog.ids});
            if multiple {
                body["addTo"] = json!(self.dialog.targets)
            } else {
                body["source"] = json!(self.person);
                body["target"] = json!(self.dialog.targets.iter().next());
            }
            self.post("person-correct", body)
        }
        close
    }
    fn guide_action(response:Response,u:&Ui, highlight:bool)->Response{
        if highlight {
            u.ctx().layer_painter(u.layer_id()).with_clip_rect(u.clip_rect())
                .rect_stroke(response.rect.expand(3.),13,Stroke::new(2_f32,accent(u)),StrokeKind::Outside);
        }
        response
    }
    fn check_usb(&mut self) {
        if !self.checking_usb && self.tour == 0 {
            self.usb_confirm = None;
            self.usb_status = Value::Null;
            self.checking_usb = true;
            self.client.post("usb-status", json!({}));
        }
    }
    fn hub(&mut self, u: &mut Ui) {
        let h = &self.phone;
        let active = flag(&h["active"]);
        let usb = flag(&h["usb"]);
        let paired = flag(&h["paired"]);
        let running = flag(&h["running"]);
        let mut command = "";
        let mut recheck = false;
        let mut usb_change = None;
        let remaining=n(&h["receive"]);
        let can_sync=flag(&h["albumSync"]);
        let scoped = arr(&h["wake"]["devices"]).iter().any(|d|n(&d["remaining"])>0);
        let wake_mode=st(&h["wake"]["mode"]);
        let status = if self.dialog.phone_tab==3 && paired {
            match wake_mode.as_str(){
                "ready"=>"电脑已待命","waiting"=>"等待网络连接","paused"=>"电脑待命已暂停",
                "stopped"=>"待命助手未运行",_=>"按需唤起电脑",
            }
        } else if scoped || remaining>0 {
            "Wi-Fi 接收已开启"
        } else if running {
            "正在同步"
        } else if usb {
            "数据线浏览已开启"
        } else if flag(&h["recent"]) {
            "手机已连接"
        } else if active {
            "等待手机连接"
        } else if paired {
            "已记住配对设备"
        } else {
            "首次使用请先配对"
        };
        let color = accent(u);
        let pause=matches!(wake_mode.as_str(),"ready"|"waiting");
        let stop=if pause{"停止并暂停待命"}else{"停止连接"};
        let heading=match self.dialog.phone_tab {
            1 if !paired=>"请先配对",
            1 if !scoped && remaining==0 && !usb && !running && !flag(&h["remote"]) =>"接收已关闭",
            2 if !running && !usb=>"数据线导入",
            _=>status,
        };
        if self.dialog.phone_tab!=0 {
            toolbar(u,|u|{
                u.label(RichText::new(heading).size(18.));
                if self.dialog.phone_tab==3 && paired && pause{
                    u.with_layout(Layout::right_to_left(Align::Center),|u|{if u.button("暂停待命").clicked(){command="pause-wake";}});
                }
            });
        }
        let lesson=self.tour;
        let primary = |u: &mut Ui, label: &str, enabled: bool| {
            let text = if u.visuals().dark_mode {
                u.visuals().extreme_bg_color
            } else {
                Color32::WHITE
            };
            let res = u
                .add_enabled_ui(enabled, |u| {
                    u.add_sized(
                        [u.available_width(), 42.],
                        Button::new(RichText::new(label).color(text).strong()).fill(color),
                    )
                })
                .inner;
            if res.hovered() {
                crate::ui::glow(u, res.rect, 1., u.visuals().widgets.hovered.corner_radius.nw)
            }
            Self::guide_action(res,u,matches!(lesson,36..=38)).clicked()
        };
        if self.dialog.phone_tab==3 {
            let wake=&h["wake"];
            let mode=st(&wake["mode"]);
            let ready=mode=="ready";
            let enabled=ready || mode=="waiting";
            let mut device=String::new();
            u.spacing_mut().item_spacing.y=9.;

            if !paired {
                if u.button("前往无线配对").clicked(){self.dialog.phone_tab=0;self.dialog.option=0;self.dialog.phone_help=false;self.dialog.phone_more=false;}
            } else {
                if !enabled {
                    let addresses=arr(&h["choices"]);
                    let current=addresses.iter().find(|x|x[0]==self.host)
                        .map(|x|format!("{}   {}",st(&x[1]),self.host)).unwrap_or_else(||"选择网络地址".into());
                    ComboBox::from_id_salt("wake-host").width(u.available_width()).truncate()
                        .selected_text(current).show_ui(u,|u|{
                            for x in addresses{
                                u.selectable_value(&mut self.host,st(&x[0]),format!("{}   {}",st(&x[1]),st(&x[0])));
                            }
                        });
                }
                let host=st(&wake["host"]);
                let remote=if enabled{st(&wake["remote"])}else{st(&h["tailscale"])};
                let addresses=[("局域网",if enabled{host.as_str()}else{""}),("Tailscale 只读",remote.as_str())];
                if enabled && !host.is_empty() && !remote.is_empty() && u.available_width()>405.{
                    u.columns(2,|cols|{for (col,(label,ip)) in cols.iter_mut().zip(addresses){stat_card(col,label,ip,true);}});
                }else{
                    for (label,ip) in addresses {if !ip.is_empty(){stat_card(u,label,ip,true);}}
                }
                if !enabled {
                    if primary(u,if mode=="paused"{"恢复待命"}else{"开启手机唤起"},!self.host.is_empty()){
                        command="enable";
                    }
                }
                if mode!="off" && !mode.is_empty(){
                    let mut login=flag(&wake["login"]);
                    if u.add(crate::ui::option_switch(&mut login,"登录 Windows 后自动待命",false)).changed(){
                        command=if login{"login"}else{"nologin"};
                    }
                    u.add_space(6.);
                    u.label("局域网备份授权（30 分钟）").on_hover_text("在手机「连接电脑」核对设备编号。");
                    for entry in arr(&wake["devices"]){
                        let id=st(&entry["id"]);
                        let allowed=flag(&entry["allowed"]);
                        u.horizontal_wrapped(|u|{
                            u.monospace(&id);
                            let left=n(&entry["remaining"]);
                            if left>0{u.colored_label(color,format!("接收中  {} 分钟",(left+59)/60));}
                            if u.add_enabled(allowed || ready && !st(&wake["host"]).is_empty(),
                                Button::new(if allowed{"撤销备份授权"}else{"允许发起备份"})).clicked(){
                                device=id;command=if allowed{"revoke"}else{"grant"};
                            }
                        });
                    }
                }
            }
            if paired {
                disclosure_row(u,"待命设置",&mut self.dialog.phone_more,|u|{
                    prose(u,"暂停后不随登录启动。");
                    if enabled || matches!(mode.as_str(),"paused"|"stopped"){
                        if u.button(warning_text(u,"关闭并清除备份授权")).clicked(){command="disable";}
                    }
                });
            }
            if !device.is_empty(){
                self.phone_at=Instant::now();
                self.post("phone",json!({"action":command,"device":device}));
                return;
            }
        } else if self.dialog.phone_tab==1 {
            u.spacing_mut().item_spacing.y=10.;
            let blocked=usb || running || flag(&h["remote"]);
            if blocked {
                u.label("请先停止数据线或异地连接，再用局域网备份。");
                if active && u.button(stop).clicked(){command="stop";}
            } else {
                if !active {
                    let mut addresses=arr(&h["choices"]).iter().filter(|it| it[0]!=h["tailscale"]);
                    if self.tour==0 && (self.host.is_empty() || self.host==st(&h["tailscale"])){self.host=addresses.next().map(|it|st(&it[0])).unwrap_or_default();}
                    let selected=arr(&h["choices"]).iter().find(|it|it[0]==self.host).map(|it|format!("{}   {}",st(&it[1]),self.host)).unwrap_or_else(||"请选择可互通的局域网".into());
                    ComboBox::from_id_salt("backup_addr").width(u.available_width()).truncate().selected_text(selected).show_ui(u,|ui|{
                        for it in arr(&h["choices"]).iter().filter(|it|it[0]!=h["tailscale"]){
                            ui.selectable_value(&mut self.host,st(&it[0]),format!("{}   {}",st(&it[1]),st(&it[0])));
                        }
                    });
                } else {
                    stat_card(u,"局域网",&self.host,true);
                }
                if !paired && u.button("前往无线配对").clicked(){self.dialog.phone_tab=0;self.dialog.option=0;self.dialog.phone_help=false;self.dialog.phone_more=false;}
                if scoped && remaining==0 {
                    u.strong("指定手机正在备份");
                    u.label(st(&h["receiving"]));
                    if primary(u,"暂停本次接收",true){command="pause";}
                } else if remaining>0 {
                    u.strong(format!("剩余 {:02}:{:02}   {}",remaining/60,remaining%60,st(&h["receiving"])));
                    if primary(u,"暂停接收",true){command="pause";}
                } else {
                    if primary(u,"开启 Wi-Fi 接收（30 分钟）",paired && !self.host.is_empty()){command="receive";}
                    if !st(&h["receiving"]).is_empty(){u.weak(st(&h["receiving"]));}
                }
                u.add_space(6.);
                let mut enabled=can_sync;
                if u.add_enabled(paired && !self.host.is_empty(),crate::ui::option_switch(&mut enabled,"同步虚拟相册",false)).changed(){command=if enabled{"albums"}else{"noalbums"};}
                let stamp=st(&h["bookTime"]);
                if !stamp.is_empty(){u.colored_label(muted(u),format!("上次同步  {stamp}"));}
                let mut device=String::new();
                if active && paired {
                    let auth=if st(&h["assistant"]["device"]).is_empty(){"手机 AI 助手"}else{"手机 AI 助手（已授权）"};
                    disclosure_row(u,auth,&mut self.dialog.phone_more,|u|{
                    u.label("仅限一台手机 30 分钟，含增强另存权限。");
                    let model=st(&h["assistantModel"]);
                    if !model.is_empty(){u.label(&model);u.label("授权期间可连续对话，文字发送至模型，可能计费。");}
                    for entry in arr(&h["wake"]["devices"]){
                        let id=st(&entry["id"]);
                        u.horizontal_wrapped(|u|{
                            u.monospace(&id);
                            if h["assistant"]["device"]==id{
                                u.label(format!("{} · 余 {} 分钟",if flag(&h["assistant"]["remote"]){"含外部模型"}else{"本机"},(n(&h["assistant"]["seconds"])+59)/60));
                                if u.button("撤销助手").clicked(){device=id.clone();command="assistant-off";}
                            }else{
                                if u.button("允许本机助手").clicked(){device=id.clone();command="assistant-on";}
                                if !model.is_empty() && u.button("授权此模型").clicked(){device=id.clone();command="assistant-remote";}
                            }
                        });
                    }
                    });
                }
                if !device.is_empty(){
                    self.phone_at=Instant::now();
                    self.post("phone",json!({"action":command,"device":device}));
                    return;
                }
                if active && u.button(stop).clicked(){command="stop";}
            }
        } else if self.dialog.phone_tab==0 {
            if u.ctx().screen_rect().height() < 690. { u.spacing_mut().item_spacing.y = 7.; }
            let tailscale = st(&h["tailscale"]);
            let local = arr(&h["choices"]).iter().map(|c| st(&c[0])).find(|ip| ip != &tailscale);
            let remote=if active { flag(&h["remote"]) } else { !tailscale.is_empty() && self.host == tailscale };
            let dual=st(&h["dual"]);
            let pin=st(&h["pin"]);
            let display_host=if active{st(&h["host"])}else{self.host.clone()};
            let wide=u.available_width()>590.;
            let narrow=u.available_width()<406.;
            let mut connect=|u:&mut Ui|{
                let label=if active{stop}else if remote{"开启异地只读"}else{"开启连接"};
                let btn=if active { Button::new(label) }else{crate::panels::primary(u,label,false)};
                if Self::guide_action(u.add_enabled(active || !display_host.is_empty(),btn.min_size(vec2(100.,38.))),u,self.tour==35 && !active && !usb)
                    .on_hover_text(if active{"停止所有连接，可在手机唤起中恢复待命"}else{"只读浏览，原件保存在电脑"}).clicked(){
                        command=if active{"stop"}else{"start"};
                    }
            };
            u.allocate_ui_with_layout(vec2(u.available_width(),110.),Layout::left_to_right(Align::Center),|u|{
                if wide {device_art(u);u.add_space(15.);}
                let width=u.available_width()-if narrow{0.}else{144.};
                u.allocate_ui_with_layout(vec2(width,if !pin.is_empty() && active || !dual.is_empty(){88.}else{59.}),Layout::top_down(Align::Min),|u|{
                    u.spacing_mut().item_spacing.y=6.;
                    u.label(RichText::new(heading).font(crate::ui::heading(19.)));
                    if !usb {
                        for (name,address) in [(if remote{"Tailscale"}else{"电脑地址"},&display_host),("异地只读",&dual)]{
                            if address.is_empty(){continue;}
                            u.horizontal_wrapped(|u|{
                                u.weak(name);
                                u.label(RichText::new(address).size(17.));
                                if crate::icons::button(u,"复制","复制地址",vec2(29.,28.),17.,muted(u)).clicked(){u.ctx().copy_text(address.clone());}
                            });
                        }
                        if active && !pin.is_empty(){
                            u.horizontal_wrapped(|u|{u.weak("配对码");u.strong(&pin);u.weak(format!("{} 秒",n(&h["seconds"])));});
                        }
                    }
                });
                if !narrow {u.with_layout(Layout::right_to_left(Align::Center),|u|connect(u));}
            });
            if narrow{connect(u);}
            if can_sync {u.weak("已开启相册同步");}
            if paired && !usb {
                let update=st(&h["appUpdate"]);
                u.horizontal_wrapped(|u|{
                    let sending=flag(&h["updateOffered"]);
                    let label=if sending{"再次发送"}else{"发送更新"};
                    if Self::guide_action(u.add_enabled(!running && (active || !display_host.is_empty()),Button::new(label)),u,self.tour==46)
                        .on_hover_text("向已配对手机提供新版安装包，在手机「管理」里确认下载").clicked(){
                        command="offer-update";
                    }
                    if sending && u.button("撤回提醒").on_hover_text("停止提醒，已开始的下载不受影响").clicked(){
                        command="cancel-update";
                    }
                    u.weak(if update.is_empty(){"手机应用"}else{&update});
                });
            }
            if active && (!dual.is_empty() && (dual!=tailscale || !arr(&h["choices"]).iter().any(|c| c[0]==self.host)) || remote && self.host!=tailscale){
                u.label("网络已变化，请重新连接。");
            }
            if active && !paired && !usb && pin.is_empty() && u.button("生成配对码").clicked(){command="pin";}
            if let Some(i)=shortcuts(u,&[("配对","管理配对","更新配对码或解除配对"),("相册管理","网络设置","选择网络地址"),("电源","待命设置","前往手机唤起")]){
                self.dialog.confirm=false;
                self.dialog.option=if self.dialog.option==i+1{0}else{i+1};
                if i==2 {self.dialog.phone_tab=3;self.dialog.option=0;self.dialog.phone_help=false;}
            }
            match self.dialog.option{
                2 if active=>{u.weak("先停止连接，再切换网络。");}
                2=>{
                    ComboBox::from_id_salt("ip").width(u.available_width()).selected_text(if self.host.is_empty(){"选择电脑网络"}else{&self.host})
                        .show_ui(u,|u|{
                            for choice in arr(&h["choices"]){
                                u.selectable_value(&mut self.host,st(&choice[0]),format!("{}   {}",st(&choice[1]),st(&choice[0])));
                            }
                        });
                    if !tailscale.is_empty() && local.is_some() && u.button("同时开启局域网和 Tailscale").clicked(){
                        self.host=local.unwrap();command="dual";
                    }
                }
                1 if !active || usb=>{u.weak("请先开启无线连接。");}
                1 if self.dialog.confirm=>{
                    u.label("将解除所有配对并停止待命，手机预览保留。");
                    u.horizontal_wrapped(|u|{
                        if u.button("取消").clicked(){self.dialog.confirm=false;}
                        if action(u,"确认解除配对"){command="forget";self.dialog.confirm=false;}
                    });
                }
                1=>{u.horizontal_wrapped(|u|{
                    if u.button("更新配对码").clicked(){command="pin";}
                    if paired && u.button("解除所有配对…").clicked(){self.dialog.confirm=true;}
                });}
                _=>{}
            }
        } else {
            let available = flag(&self.usb_status["available"]) && !self.checking_usb;
            if !running && self.tour == 0 {
                u.horizontal_wrapped(|u| {
                    if self.checking_usb {
                        u.spinner();
                        u.weak("正在核对手机…");
                    } else {
                        u.label(st(&self.usb_status["reason"]));
                        recheck = u.button("重新检测").clicked();
                    }
                });
            }
            if !running && !usb && !self.checking_usb && self.tour == 0 {
                let selected = st(&self.usb_status["active"]);
                for row in arr(&self.usb_status["items"]) {
                    let key = st(&row["key"]);
                    let name = st(&row["model"]);
                    let registered = flag(&row["registered"]);
                    let ready = flag(&row["ready"]);
                    let current = key == selected;
                    u.push_id(&key, |u| {
                        u.horizontal_wrapped(|u| {
                            let (glyph,_) = u.allocate_exact_size(vec2(18.,18.), Sense::hover());
                            crate::icons::draw(u.painter(),glyph.center(),17.,muted(u),"连接手机");
                            u.strong(&name);
                            let duplicate = arr(&self.usb_status["items"]).iter().filter(|x|x["model"]==name).count()>1;
                            if duplicate {u.weak(key.chars().take(6).collect::<String>());}
                            u.weak(st(&row["state"]));
                            if current {u.colored_label(accent(u),"当前");}
                            if !current && ready && registered && u.button("使用").clicked() {
                                usb_change=Some(json!({"action":"select","key":key,"active":selected}));
                            }
                            if registered || ready {
                                let (action,label)=if registered {("remove","移除")} else {("enrol","登记")};
                                if u.button(label).clicked() {
                                    self.usb_confirm=Some((key.clone(),action.into()));
                                }
                            }
                        });
                        if let Some((id,action))=self.usb_confirm.clone().filter(|(id,_)|id==&key) {
                            let remove=action=="remove";
                            u.label(if remove {"仅移除数据线登记。照片、视频和无线配对保留。"}
                                else {"登记后将这部手机设为当前来源。点「开始一键同步」才会导入。"});
                            u.horizontal(|u| {
                                if u.button("取消").clicked() { self.usb_confirm=None; }
                                if u.button(if remove {"确认移除"} else {"登记并使用"}).clicked() {
                                    usb_change=Some(json!({"action":action,"key":id,"model":name,"active":selected}));
                                }
                            });
                        }
                    });
                }
            }
            if primary(
                u,
                if running {
                    "正在同步…"
                } else {
                    "开始一键同步"
                },
                available && !running && !recheck && usb_change.is_none() && self.usb_confirm.is_none(),
            ) {
                command = "sync"
            }
            if u.add_enabled_ui(usb || (paired && available && !active && !recheck && usb_change.is_none() && self.usb_confirm.is_none()), |u| {
                u.add_sized(
                    [u.available_width(), 40.],
                    Button::new(if usb {
                        "停止数据线浏览"
                    } else {
                        "用数据线看原图"
                    }),
                )
            })
            .inner
            .clicked()
            {
                command = if usb { "stop" } else { "usb" }
            }
            if running {
                let progress=st(&h["progress"]);
                let k=motion::appear(u.ctx(),Id::new("transfer detail"),0.28);
                Frame::new().inner_margin(9).corner_radius(18).fill(accent(u).gamma_multiply(0.07+0.08*k)).show(u,|u|{
                    u.horizontal_wrapped(|u|{u.strong("传输中");u.label(progress);});
                });
            }
            let lines=arr(&h["result"]["lines"]);
            if !lines.is_empty(){
                if flag(&h["result"]["ok"]){
                    disclosure_row(u,"同步结果",&mut self.dialog.phone_more,|u|{for line in lines{u.label(st(line));}});
                }else{for line in lines{u.label(st(line));}}
            }
            let updated = st(&h["updated"]);
            u.colored_label(
                crate::ui::muted(u),
                format!(
                    "{}    {}",
                    if updated.is_empty() {
                        "暂无同步记录".into()
                    } else {
                        format!("上次同步  {updated}")
                    },
                    pending_text(h)
                ),
            );
        }
        if let Some(change) = usb_change {
            self.usb_confirm = None;
            self.checking_usb = true;
            self.client.post("usb-status", change);
        } else if recheck { self.check_usb(); }
        if !command.is_empty() {
            self.phone_cmd(command)
        }
    }
    pub fn panels(&mut self, c: &Context) {
        let teaching=self.tour!=0;
        if teaching { self.sync_tour_dialog(); }
        if self.dialog.kind=="标签与备注"{self.inspector(c);return;}
        let panel=if self.dialog.kind.is_empty(){None}else{Some(self.render_dialog(c))};
        if teaching {self.guide(c,panel);}
    }
    fn render_dialog(&mut self,c:&Context)->Rect{
        let teaching=self.tour!=0;
        let k = self.dialog.kind.clone();
        let mut close = false;
        let alpha=if teaching{1.}else{motion::enter(c,Id::new(("panel entrance",&k)))};
        let danger = matches!(k.as_str(),"永久删除" | "移入回收站" | "移出人物" | "删除人物分组" | "删除所选分组")
            || (self.dialog.confirm && matches!(k.as_str(),"跨设备删除同步" | "修改名字" | "新建人物"));
        let style = c.style();
        let dim = if style.visuals.dark_mode { 132 } else { 87 };
        let frame = Frame::window(&style).inner_margin(22).corner_radius(24)
            .stroke(Stroke::new(1_f32,style.visuals.window_fill.lerp_to_gamma(style.visuals.hyperlink_color,0.19)))
            .multiply_with_opacity(alpha);
        let screen=c.screen_rect();
        let preferred=panel_width(&k,screen.width());
        // The normal modal remains mounted. Leave space beside it for the help bubble.
        let width=if teaching {preferred.min((screen.width()-462.).max(350.))}else{preferred};
        let frame=if teaching {
            let ink=if self.frost{Color32::WHITE}else{style.visuals.hyperlink_color};
            frame.stroke(Stroke::new(2_f32,ink))
        }else{frame};
        let contents=|u:&mut Ui|crate::frost::lined(u,22.,23,|u|{
            if teaching {
                if u.is_sizing_pass(){c.request_discard("measure dialog before spotlight");}
                // The guide is the top modal and consumes pointer and keyboard input.
                // Also disable during the first frame before its layer has been registered.
                if u.ctx().memory(|m|m.allows_interaction(u.layer_id())) {u.disable();}
            }
            panel_style(u);
            u.multiply_opacity(alpha);
 if matches!(k.as_str(),"添加到人物"|"归到其他人物") {
     close=self.choose_people(u,&k);
     return;
 }

 u.set_width(width);u.spacing_mut().item_spacing.y=12.;
 if k=="更换封面" {close=self.cover_sheet(u);return;}
 if k=="页面显示" {close=self.visibility_sheet(u);return;}
 if k=="回收站预览" {close=self.trash_preview_ui(u);return;}
        let simple=matches!(k.as_str(),"相册管理"|"连接手机"|"保存智能相册"|"人物修正"|"成册建议"|"回忆设置");
        if self.aurora && !danger && !simple && width>=400. {
     let x=u.cursor().min;
     let band=Rect::from_min_size(x+vec2(width*0.34,-10.),vec2(width*0.62,61.));
     // Feather both ends so the artwork blends into the dialog in either theme.
     let mut mesh=Mesh::with_texture(self.light_field.id());
     for i in 0..=24 {
         let t=i as f32/24.;
         let x=band.left()+t*band.width();
         let opacity=(t*6.).min(1.).min((1.-t)*4.);
         let tint=Color32::from_white_alpha((opacity*if u.visuals().dark_mode {100.}else{78.}) as u8);
         for h in [0.,1.] {
             mesh.vertices.push(egui::epaint::Vertex{pos:pos2(x,band.top()+h*band.height()),uv:pos2(t,h),color:tint});
         }
         if i>0 {
             let j=i*2;
             mesh.add_triangle(j-2,j-1,j);
             mesh.add_triangle(j,j-1,j+1);
         }
     }
     u.painter().add(mesh);
 }
 if simple {
            toolbar(u,|u|{
                u.label(RichText::new(&k).font(crate::ui::heading(21.)));
                let phone=k=="连接手机";
                let settings=phone||k=="相册管理";
                if settings && u.available_width()>200.{
                    if !phone {u.weak("本机图库");}
                    else if let Some(devices)=self.phone["wake"]["devices"].as_array(){
                        u.weak(format!("已配对 {} 台",devices.len()));
                    }
                }
                u.with_layout(Layout::right_to_left(Align::Center),|u|{
                    if crate::icons::close(u,"关闭",34.).clicked(){close=true;}
                    if settings {
                        let help=settings_help(phone,if phone{self.dialog.phone_tab}else{self.dialog.option});
                        if crate::icons::button(u,"使用教程",help,Vec2::splat(34.),19.,muted(u)).clicked(){self.dialog.phone_help=!self.dialog.phone_help;}
                    }
                });
            });
        }else{toolbar(u,|u|{panel_title(u,&k,self.aurora,danger);u.with_layout(Layout::right_to_left(Align::Center),|u|{if u.button("关闭").clicked(){close=true}});});}
 u.add_space(6.);
 if matches!(k.as_str(),"相册管理"|"连接手机"){
     u.add_enabled_ui(self.busy.is_empty(),|u|self.settings_panel(u,k=="连接手机",&mut close));
     return;
 }
 let scroll = !matches!(k.as_str(),"人物修正"|"回忆设置") && (k!="保存智能相册" || c.screen_rect().height()<430.) && crate::work::panel(&k) || k=="照片信息";
 u.add_enabled_ui(self.busy.is_empty(),|u|{let usb_tab=self.dialog.phone_tab;let history_key=self.history.page_key.clone();let mut body=|u:&mut Ui|{
 u.set_width(if scroll {width-13.} else {width});
 let count=self.dialog.ids.len();
 match k.as_str(){
 "成册建议"=>self.idea_preview(u),
 name if crate::work::panel(name)=>{self.work_panel(u,name);},
 "照片信息"=>{if let Some(j)=self.view{
 let p=&self.photos[self.filtered[j]];
 let id=p.id.clone();
 let path=PathBuf::from(&self.root).join(&p.path).display().to_string();
 u.horizontal(|u|{
     let (r,_)=u.allocate_exact_size(vec2(82.,82.),Sense::hover());
     thumb(u,&mut self.images,&id,r,None);
     u.vertical(|u|{
         u.set_max_width(u.available_width());
         u.add(Label::new(RichText::new(&p.name).strong().size(17.)).truncate()).on_hover_text(&p.name);
         u.add(Label::new(format!("{}  ·  {}",p.date,p.source)).wrap());
         let size=if p.size<104858 {format!("{} KB",p.size.div_ceil(1024))}else{fmt_size(p.size)};
         u.colored_label(accent(u),if p.place.is_empty(){size}else{format!("{}   ·   {size}",p.place)});
     });
 });
 section(u,"文件位置",|u|{
     u.add(Label::new(&path).wrap());
     u.add(Label::new(RichText::new(format!("照片 ID   {id}")).color(muted(u)).size(14.)).wrap());
     u.horizontal_wrapped(|u|{
         if u.button("复制路径").clicked(){c.copy_text(path)}
         if u.button("校验信息").clicked(){self.dialog("校验信息");self.work_call(json!({"action":"fileInfo","ids":[id]}));}
     });
 });
 u.horizontal_wrapped(|u|{
     let width=((u.available_width()-3.*u.spacing().item_spacing.x)/4.).floor().max(100.);
     for label in ["加入相册","标签与备注","改日期","导出"]{
         let button=if label=="标签与备注" {primary(u,label,false)} else {Button::new(label)};
         if u.add_sized([width,38.],button).clicked(){self.work_open(label);}
     }
 });
 }},
 "移出证件"|"恢复证件"=>{
     let remove=k=="移出证件";
     self.selection_preview(u,&format!("已选 {count} 项"));
     prose(u,if remove {
         "解除电脑上的证件保护后，缩略图将可见，照片可能参与回忆和 AI 选片。原件和手机保留设置不变。"
     }else{
         "重新加入电脑的疑似证件列表。缩略图按「视图」中的遮挡设置显示。"
     });
     u.add_space(8.);
     if u.add_enabled(self.busy.is_empty(),primary(u,if remove{"移出证件"}else{"恢复证件"},false)).clicked(){
         self.work_call(json!({"action":"edit","ids":self.dialog.ids,"field":"notDocument","value":remove}));
     }
 },
 "移入回收站"=>{self.selection_preview(u,&format!("已选 {count} 项"));prose(u,format!("将把电脑上选中的 {count} 项移入本地回收站，保留 30 天后自动永久删除。手机和 U 盘保留原件。同步时跳过相同内容，恢复后取消对应记录。"));if u.add(primary(u,"确认移入回收站",true)).clicked(){self.post("delete",json!({"ids":self.dialog.ids}))}},
 "恢复文件"|"永久删除"=>{
    let deleting=k=="永久删除";
    let ids=&self.dialog.ids;
    let selected:HashSet<_>=ids.iter().map(String::as_str).collect();
    let batch:Vec<_>=arr(&self.trash).iter().filter(|r|r["trashId"].as_str().is_some_and(|id|selected.contains(id))).collect();
    u.label(RichText::new(format!("已选 {} 项",ids.len())).strong());
    u.horizontal(|u|{
        for item in batch.iter().take(5){
            let (r,_)=u.allocate_exact_size(Vec2::splat(54.),Sense::hover());
            trash_picture(u,&mut self.images,item,r,false);
        }
    });
    if batch.len()==1 && (!self.images.mask_docs || !flag(&batch[0]["document"])){
        u.add(Label::new(st(&batch[0]["name"])).wrap());
        u.add(Label::new(RichText::new(st(&batch[0]["path"])).color(muted(u))).wrap());
    }
    if ids.is_empty() || ids.len()!=batch.len(){u.label("回收站已变化，请重新选择。");}
    else if deleting{
        u.label("将从电脑永久删除所选原件，删除后无法从回收站恢复。");
        if u.add_enabled(self.busy.is_empty(),primary(u,&format!("确认永久删除 {} 项",ids.len()),true)).clicked(){
            self.post("purge",json!({"ids":self.dialog.ids,"confirm":"purge-selected"}));
        }
    }else{
        u.label("恢复到原始目录，已有同名文件时不覆盖。");
        if action(u,"确认恢复"){self.post("restore",json!({"ids":self.dialog.ids}))}
    }
 },
 "重命名"=>{
 u.horizontal(|u|{
    if let Some(id)=self.dialog.ids.first(){
        let (r,_)=u.allocate_exact_size(Vec2::splat(54.),Sense::hover());
        thumb(u,&mut self.images,id,r,None);
    }
    u.vertical(|u|{
        u.label("只修改名称部分，保留原扩展名");
        u.weak(format!(".{}   ·   不覆盖同名文件",self.dialog.extra));
    });
 });
 let suffix=format!(".{}",self.dialog.extra);
    let response=u.horizontal(|u|{
        let suffix_width=(u.painter().layout_no_wrap(suffix.clone(),FontId::proportional(15.),muted(u)).size().x+22.).clamp(58.,106.);
        let width=(u.available_width()-suffix_width-u.spacing().item_spacing.x).max(96.);
        let field=u.allocate_ui_with_layout(vec2(width,40.),Layout::top_down(Align::Min),|u|{
            u.set_width(width);
            edit_name(u,&mut self.dialog.text,&mut self.dialog.field_focused,"输入新文件名",255)
        }).inner;
        u.add_sized([suffix_width,36.],Button::new(RichText::new(&suffix).color(muted(u))).sense(Sense::hover()).corner_radius(10).truncate()).on_hover_text("保留原扩展名");
        field
    }).inner;
 let name=self.dialog.text.trim().to_owned();
 let changed=self.dialog.ids.first().and_then(|id|self.index.get(id)).is_some_and(|&i|
     !self.photos[i].name.eq_ignore_ascii_case(&format!("{name}.{}",self.dialog.extra)));
 let valid=!name.is_empty() && changed;
    let save=u.horizontal(|u|{
        if name.is_empty() {
            u.colored_label(warning_color(u), "请输入文件名");
        } else if !changed {
            u.weak("请使用不同的文件名");
        } else {
            u.weak("Enter 保存    Esc 取消");
        }
        u.with_layout(Layout::right_to_left(Align::Center),|u|{
            u.add_enabled(valid,primary(u,"保存名称",false)).clicked()
        }).inner
    }).inner;
    let enter=crate::ui::entered(&response);
    if enter && !valid { response.request_focus(); }
    if valid && (save || enter){
     self.post("rename",json!({"ids":self.dialog.ids,"stem":name}))
 }
 },
 "移动到文件夹"=>{u.label(format!("移动 {count} 个电脑原文件，同名文件不会覆盖。"));
 ComboBox::from_id_salt("dest").width(u.available_width()).height(210.).truncate().selected_text(if self.dialog.text.is_empty(){"选择已有目录"}else{&self.dialog.text}).show_ui(u,|u|{for a in self.albums.keys(){if u.add_sized([426.,34.],crate::ui::toggle_button(u, a, self.dialog.text == *a).truncate()).on_hover_text(a).clicked(){self.dialog.text=a.clone();u.close_menu();}}});
 u.add(line_field(u, &mut self.dialog.text, "或输入新目录，例如 杭州/旅行", u.available_width()));
 if u.add_enabled_ui(!self.dialog.text.trim().is_empty(),|u|action(u,"确认移动")).inner{self.post("move",json!({"ids":self.dialog.ids,"album":self.dialog.text.trim()}))}
 },
 "移出人物"=>{u.label(format!("仅从该人物移出 {count} 项，不移动或删除文件。"));if u.add(primary(u,"确认移出",true)).clicked(){self.post("person-correct",json!({"revision":self.groups["revision"],"source":self.person,"target":null,"ids":self.dialog.ids}))}},
 "删除人物分组"=>{
 let name=if self.dialog.text.is_empty(){"未命名"}else{&self.dialog.text};
 u.label(format!("删除「{name}」分组并移出全部 {count} 张照片？"));
 u.label("保留所有原图及其他人物的归属。可从「人物操作记录」撤销。");
 if self.dialog.extra!=st(&self.groups["revision"]) {
     u.colored_label(warning_color(u),"分组已变化，请关闭后重新核对。");
 } else if u.add(primary(u,"确认删除分组",true)).clicked(){
     self.post("person-correct",json!({"revision":self.dialog.extra,"source":self.person,"target":null,"ids":self.dialog.ids,"deleteGroup":true}));
 }
 },
 "相册改名"=>{
    let folder=self.dialog.choice=="folder";
    let old=self.dialog.extra.clone();
    if folder {u.label("只修改这台电脑上的显示名，文件夹和原件保持不变。");}
    let response=edit_name(u,&mut self.dialog.text,&mut self.dialog.field_focused,"相册名称",64);
    let name=self.dialog.text.trim().to_owned();
    let previous=if folder {self.album_alias(&old)}else{&old};
    let valid=!name.is_empty() && name!=previous && !name.chars().any(char::is_control);
    if u.add_enabled(valid,primary(u,"保存名称",false)).clicked() || valid && crate::ui::entered(&response) {
        if folder {
            if name==crate::ui::album_label(&old){self.album_aliases.remove(&old);}
            else{self.album_aliases.insert(old,name);}
            self.save_settings();
            self.dialog=Default::default();
            self.say("相册显示名已更新");
        } else {
            self.work_call(json!({"action":"renameAlbum","kind":self.dialog.choice,"old":old,"name":name}));
        }
    }
 },
 "合并人物分组"|"删除所选分组"=>{
    let merge=k=="合并人物分组";
    let rows:Vec<_>=arr(&self.groups["groups"]).iter().filter(|g|self.dialog.targets.contains(&st(&g["id"])))
        .enumerate().map(|(i,g)|(st(&g["id"]),format!("{} · {} 张",if st(&g["name"]).is_empty(){format!("未命名 {}",i+1)}else{label(g)},arr(&g["ids"]).len()),st(&g["cover"]),g["box"].clone())).collect();
    u.label(format!("{} 个人物分组  ·  共 {} 张照片",rows.len(),self.dialog.ids.len()));
    u.label(if merge{"选择要保留的人物，其余分组将并入其中。"}else{"只移除这些人物分组，原照片和其他人物的归属不变。"});
    ScrollArea::vertical().id_salt("picked groups").max_height(246.).show(u,|u|{
        for (gid,name,cover,face) in &rows {
            u.horizontal(|u|{
                let (r,_)=u.allocate_exact_size(vec2(42.,42.),Sense::hover());
                thumb(u,&mut self.images,cover,r,Some(face));
                if merge {u.selectable_value(&mut self.dialog.choice,gid.clone(),name);}
                else{u.label(name);}
            });
        }
    });
    if self.dialog.extra!=st(&self.groups["revision"]) || rows.len()!=self.dialog.targets.len(){
        u.colored_label(warning_color(u),"分组已变化，请关闭后重新选择。");
    }else{
        u.weak("可在人物操作记录中整批撤销。");
        if u.add(primary(u,if merge{"确认合并"}else{"确认删除分组"},!merge)).clicked(){
            self.post("person-correct",json!({"revision":self.dialog.extra,"sources":self.dialog.targets,
                "target":if merge {Some(&self.dialog.choice)}else{None},"deleteGroup":!merge,"ids":self.dialog.ids}));
        }
    }
 },
 "修改名字"|"新建人物"=>{
 let response=person_input(u,&mut self.dialog.text,&mut self.dialog.field_focused);
 if response.changed(){self.dialog.confirm=false}
 let name=self.dialog.text.trim().to_owned();
 if self.dialog.confirm{u.colored_label(warning_color(u),"已有同名人物。合并后可在人物操作记录中撤销。");}
 if (k=="修改名字"||!name.is_empty()) && (u.add(primary(u,if self.dialog.confirm{"确认合并"}else if name.is_empty(){"清除名字"}else{"保存"},self.dialog.confirm)).clicked() || (!self.dialog.confirm && !name.is_empty() && crate::ui::entered(&response))){
 if k=="修改名字"{
 if self.dialog.extra!=st(&self.groups["revision"]){self.say("人物分组已变化，请重新选择");}
 else if !name.is_empty()&&!self.dialog.confirm&&arr(&self.groups["groups"]).iter().any(|g|g["id"]!=self.dialog.choice&&g["name"]==name){self.dialog.confirm=true}
 else{self.post("person-name",json!({"id":self.dialog.choice,"name":name}))}
 }else if let Some(b)=self.face{
 self.post("person-sample",json!({"id":self.dialog.ids[0],"name":name,"box":[b.left(),b.top(),b.width(),b.height()],"join":self.dialog.confirm}))
 }}
 },_=>{}
 }
 };
 if k=="最近操作" {
     let available=(c.screen_rect().height()-265.).clamp(182.,495.);
     let out=ScrollArea::vertical().id_salt((&k,&history_key)).max_height(available)
         .min_scrolled_height(available).show(u,body);
     scroll_edges(u,out.inner_rect,out.state.offset.y,out.content_size.y);
     self.history_footer(u);
 } else if scroll {
     let margin=if k=="标签与备注" {150.} else {190.};
     let available=(c.screen_rect().height()-margin).clamp(100.,540.);
     let out=ScrollArea::vertical().id_salt((&k,usb_tab))
         .min_scrolled_height(available.min(470.)).max_height(available)
         .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded).show(u,body);
     scroll_edges(u,out.inner_rect,out.state.offset.y,out.content_size.y);
 }else{body(u);}
 });

 });
        let id=Id::new(("panel",&k));
        let mut area=Modal::default_area(id);
        if teaching {
            let offset=((screen.width()-width-66.)*0.5).clamp(0.,194.);
            area=area.order(Order::Middle).anchor(Align2::CENTER_CENTER,vec2(-offset,0.)).fade_in(false);
        }
        let result=Modal::new(id).area(area).frame(frame)
            .backdrop_color(if teaching{Color32::TRANSPARENT}else{Color32::from_black_alpha((dim as f32*alpha) as u8)}).show(c,contents);
        if self.bench.is_some(){
            c.data_mut(|d|d.insert_temp(Id::new("tool-rect"),result.response.rect));
        }
        if !teaching && self.busy.is_empty() && self.dialog.kind==k && (close || result.should_close()) {
            self.dismiss_dialog();
        }
        result.response.rect
    }
}

#[cfg(test)]
mod people_picker_tests {
    use super::*;

    #[test]
    fn person_input_latin_mixed_and_enter() {
        let c=Context::default();
        let mut focused=false;
        let mut value="旧名字".to_owned();
        let mut frame=|events:Vec<Event>|{
            let mut submit=false;
            let _=c.run(RawInput{events,..Default::default()},|c|{
                CentralPanel::default().show(c,|u|{
                    submit=crate::ui::entered(&person_input(u,&mut value,&mut focused));
                });
            });
            (value.clone(),submit)
        };
        frame(vec![]);
        assert_eq!(frame(vec![Event::Text("Alice 23".into())]),("Alice 23".into(),false));
        let enter=Event::Key{key:Key::Enter,physical_key:None,pressed:true,repeat:false,modifiers:Modifiers::NONE};
        assert_eq!(frame(vec![Event::Text("同学".into())]),("Alice 23同学".into(),false));
        assert!(frame(vec![enter]).1);
    }

    #[test]
    fn viewport_fits_whole_rows() {
        assert_eq!(people_grid(552., 908. / 1.25, 38), (5, 3));
        assert_eq!(people_grid(552., 550., 38), (5, 2));
        assert_eq!(people_grid(396., 550., 2), (3, 1));
        assert_eq!(people_grid(320., 550., 0), (3, 1));
        assert_eq!(people_grid(552., 1000., 5000), (5, 4));
    }

    #[test]
    fn adding_keeps_other_people_when_filtering() {
        let mut d = Dialog::default();
        d.toggle_person("a".into(), true);
        d.filter = "另一人".into();
        d.toggle_person("b".into(), true);
        assert_eq!(d.targets.len(), 2);
        d.toggle_person("a".into(), true);
        assert_eq!(d.targets, HashSet::from(["b".to_owned()]));
    }

    #[test]
    fn transfer_has_at_most_one_target_and_can_be_cleared() {
        let mut d = Dialog::default();
        d.toggle_person("a".into(), false);
        d.toggle_person("b".into(), false);
        assert_eq!(d.targets, HashSet::from(["b".to_owned()]));
        d.toggle_person("b".into(), false);
        assert!(d.targets.is_empty());
    }
}

// title, cover ID, item count, person ID, face rectangle and video count
pub(super) type Card = (String, String, usize, String, Option<Value>, usize);
impl App {
    // Reuse the filtered indices so album counts, covers and batch selection
    // always refer to exactly the same set, including calendar searches.
    pub(super) fn rebuild_album_cards(&mut self) {
        let mut bins = BTreeMap::new();
        for &i in &self.filtered {
            let p = &self.photos[i];
            for name in std::iter::once(p.album.as_str()).chain(p.linked_albums().filter(|k|self.albums.contains_key(*k))) {
            let (cover, count, videos) = bins.entry(name).or_insert((p, 0, 0));
            *count += 1;
            *videos += usize::from(p.video);
            if (!p.video, &p.date) > (!cover.video, &cover.date) {
                *cover = p;
            }
            }
        }
        self.album_cards = bins.into_iter().map(|(name, (p, count, videos))|
            (name.to_owned(), p.id.clone(), count, String::new(), None, videos)
        ).collect();
        let rank = |n: &str| {
            if n.ends_with("/DCIM/Camera") {
                0
            } else if n.contains("/DCIM/MyAlbums/") {
                1
            } else if n.ends_with("/Screenshots") {
                2
            } else if n.contains("/Pictures/") {
                3
            } else {
                4
            }
        };
        self.album_cards.sort_by(|a, b| {
            rank(&a.0).cmp(&rank(&b.0)).then_with(|| {
                let ka: Vec<u16> = a.0.encode_utf16().chain([0]).collect();
                let kb: Vec<u16> = b.0.encode_utf16().chain([0]).collect();
                unsafe { StrCmpLogicalW(ka.as_ptr(), kb.as_ptr()) }.cmp(&0)
            })
        });
    }
}

fn record_time(row:&Value)->String {
    let when=st(&row["when"]);
    if when.is_empty(){"早期记录".into()}else{when.chars().take(16).collect()}
}

// Shared controls for device and library settings. Keep a fixed rail while
// long operation details scroll independently.
pub(super) fn disclose(u:&mut Ui,label:&str,body:impl FnOnce(&mut Ui)) {
    let id=u.id().with(label);
    let mut open=u.data(|d|d.get_temp::<bool>(id).unwrap_or(false));
    disclosure_row(u,label,&mut open,body);
    u.data_mut(|d|d.insert_temp(id,open));
}
fn disclosure_row(u:&mut Ui,label:&str,expanded:&mut bool,body:impl FnOnce(&mut Ui)){
    let id=u.id().with(label);
    let mut open=*expanded;
    let (r,res)=u.allocate_exact_size(vec2(u.available_width(),36.),Sense::click());
    if res.clicked(){open=!open;*expanded=open;}
    res.widget_info(||WidgetInfo::selected(WidgetType::Button,u.is_enabled(),open,label));
    let p=u.painter();
    if res.hovered()||res.has_focus(){p.rect_filled(r,11,u.visuals().widgets.hovered.weak_bg_fill);}
    p.text(r.left_center()+vec2(10.,0.),Align2::LEFT_CENTER,label,FontId::proportional(15.),u.visuals().text_color());
    crate::icons::draw(p,r.right_center()-vec2(18.,0.),16.,muted(u),if open{"向下"}else{"向右"});
    if open {u.push_id(id,body);}
}
fn soft_block(u:&Ui)->Frame{
    Frame::new().corner_radius(16).inner_margin(13).fill(u.visuals().text_color().gamma_multiply(0.065))
}
pub(super) fn stat_card(u:&mut Ui,label:&str,value:&str,copy:bool){
    soft_block(u).show(u,|u|{
        u.set_min_width(u.available_width());
        u.colored_label(muted(u),RichText::new(label).size(13.));
        u.horizontal_wrapped(|u|{
            u.label(RichText::new(value).size(if copy{15.}else{21.}));
            if copy && crate::icons::button(u,"复制","复制地址",vec2(30.,30.),17.,muted(u)).clicked(){
                u.ctx().copy_text(value.to_owned());
            }
        });
    });
}
fn pending_text(info: &Value) -> String {
    info["pending"].as_u64().map_or_else(
        || "待备份数量未知".into(),
        |count| format!("{count} 项待备份"),
    )
}

pub(super) fn backup_blocked(info: &Value) -> Option<&'static str> {
    match info["drive"].as_str() {
        Some("ready") => None,
        Some("unregistered") => Some("此图库尚未登记备份 U 盘"),
        Some("absent") => Some("请接入已登记的 U 盘"),
        Some("mismatch") => Some("无法核对备份盘，请检查设备和备份编号"),
        _ if info.as_object().is_some_and(|v| !v.is_empty()) => Some("请重启电脑端后重新核对备份盘"),
        _ => Some("正在核对备份盘…"),
    }
}

pub(super) fn task_row(u:&mut Ui,icon:&str,label:&str,hint:&str)->bool{
    let (r,b)=u.allocate_exact_size(vec2(u.available_width(),46.),Sense::click());
    b.widget_info(||WidgetInfo::labeled(WidgetType::Button,u.is_enabled(),label));
    let p=u.painter_at(r);
    let fg=u.visuals().text_color();
    p.rect_filled(r,14,if b.hovered()||b.has_focus(){u.visuals().widgets.hovered.weak_bg_fill}else{fg.gamma_multiply(0.065)});
    crate::icons::draw(&p,r.left_center()+vec2(25.,0.),20.,accent(u),icon);
    crate::icons::draw(&p,r.right_center()-vec2(22.,0.),15.,muted(u),"向右");
    p.with_clip_rect(r.shrink2(vec2(40.,0.))).text(r.left_center()+vec2(49.,0.),Align2::LEFT_CENTER,label,FontId::proportional(15.),fg);
    b.on_hover_cursor(CursorIcon::PointingHand).on_hover_text_at_pointer(hint).clicked()
}


fn settings_help(phone:bool, tab:usize)->&'static str{
    match (phone,tab) {
        (true,0)=>"在手机「管理 → 连接电脑」填地址和配对码。已配对可自动重连。异地只读需两端连接 Tailscale。停止连接会暂停待命。",
        (true,1)=>"在手机「管理 → Wi-Fi 增量备份」上传，支持断点续传。只接收已配对手机，断开后同步权限关闭。",
        (true,2)=>"每台手机单独登记，核对当前设备后再同步。不同手机的照片汇入同一图库。移除登记不会删除已导入的照片。",
        (true,_)=>"登录后锁屏可用，睡眠或关机时不可用。查看原图时启动服务，空闲 5 分钟后断开。暂停后不随登录启动。",
        (false,0)=>"扫描可登记新增文件。「页面显示」只改变侧栏入口。需要撤销整理时，打开「最近操作」。",
        (false,1)=>"仅向已登记且核对通过的 U 盘备份。恢复密钥请另存到其他位置。",
        (false,2)=>"扫描会给文件登记永久 ID。组件用于画面、人脸和文字识别等功能。",
        (false,3)=>"恢复会使用新目录，当前图库保留。请将恢复密钥与备份盘分开保存。",
        _=>"通过 USB 连接并解锁手机后在手机上核对。U 盘只列出内容一致的备份，确认删除后无法恢复。",
    }
}

fn device_art(u:&mut Ui){
    let (r,_)=u.allocate_exact_size(vec2(178.,108.),Sense::hover());
    let p=u.painter();
    let pt=|x,y| r.min+vec2(x,y);
    let line=Stroke::new(1.9_f32,u.visuals().text_color());
    for (box_rect,radius) in [(Rect::from_min_max(pt(3.,16.),pt(103.,82.)),8),(Rect::from_min_max(pt(143.,22.),pt(175.,86.)),7)]{
        p.rect_stroke(box_rect,radius,line,StrokeKind::Inside);
    }
    for (a,b) in [(pt(4.,70.),pt(102.,70.)),(pt(53.,82.),pt(53.,93.)),(pt(34.,93.),pt(72.,93.)),(pt(155.,79.),pt(163.,79.))]{
        p.line_segment([a,b],line);
    }
    p.add(Shape::closed_line(vec![pt(18.,58.),pt(38.,38.),pt(51.,51.),pt(60.,42.),pt(76.,58.)],Stroke::new(1.7_f32,muted(u))));
    p.circle_stroke(pt(71.,32.),5.,Stroke::new(1.7_f32,muted(u)));
    for radius in [6.,13.,20.] {
        p.add(Shape::line((0..=16).map(|i|pt(123.,58.)+Vec2::angled(-2.35+i as f32*0.098)*radius).collect(),line));
    }
}

fn covers(u:&mut Ui,photos:&[Photo],docs:&HashSet<String>,images:&mut Images){
    let (r,_)=u.allocate_exact_size(vec2(178.,108.),Sense::hover());
    let mut safe=photos.iter().take(96).filter(|p|!p.video && !docs.contains(&p.id) && p.category!="证件" && !flag(&p.notes["hide"]));
    for (dx,dy,angle) in [(-37.,1.,-0.17),(37.,1.,0.17),(0.,-1.,-0.025)]{
        let card=Rect::from_center_size(r.center()+vec2(dx,dy),vec2(78.,88.));
        let rot=emath::Rot2::from_angle(angle);
        let photo=safe.next().and_then(|x|{
            let path=images.resource("/thumb/",&x.id);
            images.image(path).map(|(id,size)|{
                let uv=card.size()/size;
                (id,Rect::from_center_size(pos2(0.5,0.5),uv/uv.max_elem()))
            })
        });
        crate::work::print_shape(u.painter(),card.expand(1.),12.,rot,muted(u),None);
        crate::work::print_shape(u.painter(),card,11.,rot,if photo.is_some(){Color32::WHITE}else{u.visuals().panel_fill},photo);
        if photo.is_none() {crate::icons::draw(u.painter(),card.center(),25.,muted(u),"全部照片");}
    }
}

fn shortcuts(u:&mut Ui,items:&[(&str,&str,&str)])->Option<usize>{
    let mut picked=None;
    if u.available_width()<items.len() as f32*135.{
        for (i,&(icon,label,hint)) in items.iter().enumerate(){if task_row(u,icon,label,hint){picked=Some(i);}}
    }else{
        u.columns(items.len(),|cols|{
            for (i,&(icon,label,hint)) in items.iter().enumerate(){
                if task_row(&mut cols[i],icon,label,hint){picked=Some(i);}
            }
        });
    }
    picked
}

pub(super) fn settings_tabs(phone:bool)->&'static [(&'static str,&'static str)]{
    if phone {&[
            ("无线看原图","无线"),("Wi-Fi 备份","备份"),("数据线同步","数据线"),("手机唤起","电源")
        ]}else{&[
            ("图库管理","全部照片"),("U 盘备份","U盘"),("索引与组件","页面显示"),("备份与恢复","恢复"),("跨设备删除同步","回收站")
        ]}
}

impl App {
    fn sync_tour_dialog(&mut self){
        let step=if self.guide_menu {0}else{self.tour};
        let (kind,tab)=match step{
            35|46=>("连接手机",0),36=>("连接手机",3),37=>("连接手机",1),38=>("连接手机",2),
            39=>("相册管理",0),40=>("相册管理",2),41=>("相册管理",1),42=>("相册管理",3),43=>("相册管理",4),
            50|51 if !self.selection.is_empty()=>("加入相册",0),
            52 if self.guide_count==0=>("新建相册",0),
            _=>{if !self.dialog.kind.is_empty(){self.dialog=Default::default();}return;}
        };
        if self.dialog.kind!=kind {
            if matches!(kind,"加入相册"|"新建相册"){self.work_open(kind);}else{self.dialog(kind);}
        }
        if kind=="连接手机"||kind=="相册管理" {
            self.settings_tab(kind=="连接手机",tab);
        }else if step==51 && self.dialog.text.is_empty(){
            if let Some((key,folder))=self.guide_book.clone().or_else(||self.picker_targets().into_iter().next()){
                self.choose_book(key,folder);
            }
        }else if step==50 {
            self.dialog.text.clear();
            self.dialog.album_key=None;
        }
    }
    fn settings_tab(&mut self,phone:bool,selected:usize){
        if selected==if phone{self.dialog.phone_tab}else{self.dialog.option}{return;}
        self.dialog.confirm=false;
        self.dialog.phone_help=false;
        self.dialog.targets.clear();
        if phone {
            self.dialog.phone_tab=selected;self.dialog.option=0;self.dialog.phone_more=false;
            if selected == 2 { self.check_usb(); }
        }else{
            self.dialog.option=selected;
            self.dialog.cross=Value::Null;
            if selected==4 {self.post("cross-review",json!({"action":"scan"}));}
            if selected==1 {self.client.get("backup-status");}
        }
    }
    fn settings_panel(&mut self,u:&mut Ui,phone:bool,close:&mut bool){
        let tabs=settings_tabs(phone);
        let mut selected=if phone{self.dialog.phone_tab}else{self.dialog.option};
        let show=|i:usize|phone || !matches!(i,2|3) || self.page_visible(tabs[i].0);
        let width=u.available_width();
        let height=(u.ctx().screen_rect().height()-184.).clamp(150.,465.);
        let visible:Vec<_>=(0..tabs.len()).filter(|&i|show(i)).collect();
        let compact=width<visible.len() as f32*131.;
        let tiny=width<visible.len() as f32*105.;
        let (track,_)=u.allocate_exact_size(vec2(width,44.),Sense::hover());
        let ink=u.visuals().text_color();
        u.painter().rect_filled(track,14,Color32::from_black_alpha(if u.visuals().dark_mode{46}else{14}));
        let cell=(width-8.)/visible.len() as f32;
        for (slot,&i) in visible.iter().enumerate(){
            let (name,glyph)=tabs[i];
            let r=Rect::from_min_size(track.min+vec2(5.+slot as f32*cell,4.),vec2(cell-2.,36.));
            let b=u.interact(r,u.id().with(("settings-tab",phone,i)),Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            if b.clicked(){selected=i;}
            b.widget_info(||WidgetInfo::selected(WidgetType::SelectableLabel,u.is_enabled(),selected==i,name));
            let p=u.painter_at(r);
            let color=if selected==i {accent(u)}else{ink};
            if selected==i||b.hovered()||b.has_focus(){
                p.rect_filled(r,11,if selected==i {accent(u).gamma_multiply(0.16)}else{ink.gamma_multiply(0.075)});
            }
            let text=if compact && i==4{"删除同步"}else{name};
            let size=if compact{14.}else{15.};
            let mut x=r.center().x;
            if !compact || tiny {
                if !tiny {x-= (p.layout_no_wrap(text.to_string(),FontId::proportional(size),color).size().x+8.)*0.5;}
                crate::icons::draw(&p,pos2(x,r.center().y),18.,color,glyph);
            }
            if !tiny {p.text(r.center()+vec2(if compact{0.}else{12.},0.),Align2::CENTER_CENTER,text,FontId::proportional(size),color);}
            if compact {b.on_hover_text(name);}
        }
        self.settings_tab(phone,selected);
        u.add_space(6.);
        let limit=(height-38.).max(110.);
        ScrollArea::vertical().id_salt(("settings",phone,selected,self.tour!=0)).max_height(limit).min_scrolled_height(limit).auto_shrink([false,true]).show(u,|u|{
            u.set_width((u.available_width()-4.).max(160.));
            u.spacing_mut().item_spacing.y=11.;
            u.set_min_height(177_f32.min(limit));
            if tiny {u.label(RichText::new(tabs[selected].0).size(18.));}
            if self.dialog.phone_help {prose(u,settings_help(phone,selected));}
            if phone {
                if let Some(err)=&self.phone_status_error {
                    u.strong("暂时无法读取设备状态");
                    u.label(err);
                    u.weak("正在自动重试");
                } else if self.phone.is_null() {
                    u.horizontal(|u|{u.spinner();u.label("正在读取设备状态…");});
                } else {self.hub(u);}
                return;
            }
            match selected{
                0=>{
                    let wide=u.available_width()>554.;
                    let wrap=u.available_width()<387.;
                    u.allocate_ui_with_layout(vec2(u.available_width(),110.),Layout::left_to_right(Align::Center).with_main_wrap(wrap),|u|{
                        if wide{covers(u,&self.photos,&self.docs,&mut self.images);u.add_space(13.);}
                        u.allocate_ui_with_layout(vec2(110.,57.),Layout::top_down(Align::Min),|u|{
                            u.label(RichText::new(format!("{} 项",self.photos.len())).font(crate::ui::heading(19.)));
                            u.colored_label(muted(u),fmt_size(self.photos.iter().map(|p|p.size).sum()));
                        });
                        let mut actions=|u:&mut Ui|{
                            if Self::guide_action(u.add(primary(u,"扫描新增",false)),u,self.tour==39).on_hover_text("扫描新增文件").clicked(){self.post("rescan",json!({}));*close=true;}
                            if u.button("页面显示").clicked(){self.dialog("页面显示");}
                        };
                        if wrap {actions(u);}else{u.with_layout(Layout::right_to_left(Align::Center),actions);}
                    });
                    let mut tasks=vec![("恢复","最近操作","查看或撤销整理记录")];
                    if self.page_visible("日期修复"){tasks.push(("日期修复","日期修复","为缺少拍摄时间的照片补日期"));}
                    tasks.push(("回收站","回收站","浏览与恢复已删除的项目"));
                    if let Some(i)=shortcuts(u,&tasks){
                        match tasks[i].1{
                            "最近操作"=>self.history_open("",0),
                            "日期修复"=>{self.work_open("日期修复");*close=true;},
                            _=>{self.go(Trash);*close=true;}
                        }
                    }
                    if !self.page_visible("连接手机") && u.button("连接与停止接收").clicked(){self.dialog("连接手机");}
                }
                1=>{
                    let b=&self.backup;
                    if b.is_null(){u.spinner();u.label("正在读取备份记录…");return;}
                    if n(&b["total"])>0{
                        soft_block(u).show(u,|u|{
                            u.label(if flag(&b["interrupted"]){"备份尚未完成"}else{match st(&b["phase"]).as_str(){"complete"=>"上次备份已校验","verify"=>"正在校验",_=>"正在复制"}});
                            u.add(ProgressBar::new(n(&b["bytes"]) as f32/n(&b["total"]) as f32));
                            u.label(format!("{} / {} 项    {}",n(&b["count"]),n(&b["files"]),fmt_size(n(&b["bytes"]))));
                            u.colored_label(muted(u),st(&b["updated"]));
                        });
                    }else{u.label("暂无备份记录");}
                    u.label(pending_text(b));
                    let blocked = backup_blocked(b);
                    if let Some(reason) = blocked {
                        u.colored_label(muted(u),reason);
                    }
                    if self.page_visible("备份与恢复") {
                        let start = u.add_enabled(blocked.is_none(),primary(u,"备份到 U 盘",false));
                        if Self::guide_action(start,u,self.tour==41).clicked() {
                            self.work_call(json!({"action":"backup"}));
                        }
                    }
                    disclose(u,"备份内容",|u|prose(u,"原件保持原格式，整理记录加密保存。手机标记需先通过无线导入或数据线同步。"));
                }
                2|3=>self.work_panel(u,tabs[selected].0),
                _=>self.cross_check(u),
            }
        });
    }
    fn cross_check(&mut self,u:&mut Ui){
 toolbar(u, |ui| {
     ui.label("手机原件");
     ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
         if ui.button("在手机上核对").on_hover_text("用 USB 连接并解锁手机。已保留、已收藏和未核实的文件会跳过。").clicked() {
             self.dialog.confirm=false;
             self.dialog.targets.clear();
             self.post("cross-review",json!({"action":"phone"}));
         }
     });
 });

 if let Some(error) = self.dialog.cross["phoneError"].as_str() {
     u.label(warning_text(u, error));
 } else if let Some(status) = self.dialog.cross["phone"].as_str() {
     u.label(status);
 }
 u.add_space(6.);
 toolbar(u, |ui| {
     ui.label("U 盘备份");
     ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
         if ui.button("重新核对").on_hover_text("只列出登记备份中内容一致的文件").clicked() {
             self.dialog.confirm=false;
             self.dialog.targets.clear();
             self.post("cross-review",json!({"action":"scan"}));
         }
     });
 });

 let data=&self.dialog.cross;
 if let Some(error) = data["error"].as_str() {
     u.label(warning_text(u, error));
 }
 if !data["count"].is_null() {u.weak(format!("电脑删除记录  {} 项",n(&data["count"])));}
 let message = st(&data["message"]);
 if !message.is_empty() { u.label(message); }
 let chosen=self.dialog.targets.len();
 if !arr(&data["items"]).is_empty(){
 if self.dialog.confirm {
 u.label(warning_text(u,format!("永久删除勾选的 {chosen} 个 U 盘文件？")).strong());
 u.horizontal(|ui|{if ui.button("返回核对").clicked(){self.dialog.confirm=false;}
 if ui.add(primary(ui,"确认永久删除",true)).clicked(){self.post("cross-review",json!({"action":"remove","confirm":"USB_PERMANENT","keys":self.dialog.targets}));self.dialog.confirm=false;}});
 }else{
 if u.add_enabled(chosen>0,Button::new(warning_text(u, format!("永久删除所选（{chosen}）")))).clicked(){self.dialog.confirm=true;}
 }
 let review=&mut self.dialog;
 for row in arr(&review.cross["items"]){
 let key=st(&row["key"]);
 let mut checked=review.targets.contains(&key);
 if review.confirm&&!checked{continue}
 u.horizontal(|ui|{
 if flag(&row["thumb"]) && !st(&row["version"]).is_empty() {
     let (r,_) = ui.allocate_exact_size(vec2(54.,54.),Sense::hover());
     if ui.is_rect_visible(r) {
         if self.images.mask_docs && row["document"].as_bool().unwrap_or(true){
             crate::ui::document_mask(ui,r);
         }else{thumb(ui,&mut self.images,&format!("review-{key}?v={}",st(&row["version"])),r,None);}
     }
 } else {ui.weak("无预览");}
 // A horizontal Ui defaults to no wrapping. A long file name must
 // never widen the modal and push the confirmation controls offscreen.
 ui.style_mut().wrap_mode=Some(TextWrapMode::Wrap);
 if ui.add_enabled(!review.confirm,Checkbox::new(&mut checked,st(&row["path"]))).changed(){
 if checked{review.targets.insert(key);}else{review.targets.remove(&key);}
 }
 });
 }
 }
 if self.busy=="cross-review"{u.spinner();u.label("正在核对，请勿拔出设备…");}

    }
}

#[cfg(test)]
mod backup_status_tests {
    use super::*;
    #[test]
    fn failed_review_keeps_the_panel_and_discards_stale_entries() {
        let mut d = Dialog::default();
        d.kind = "相册管理".into();
        d.option = 4;
        d.cross = json!({"items":[{"key":"old"}]});
        d.targets.insert("old".into());
        d.confirm = true;
        d.apply_review(Err("请重新核对".into()));
        assert_eq!((&*d.kind, d.option), ("相册管理", 4));
        assert!(d.targets.is_empty() && !d.confirm && d.cross["items"].is_null());
        assert_eq!(d.cross["error"], "请重新核对");
        d.reviewing_phone = true;
        d.apply_review(Err("手机未连接".into()));
        assert_eq!(d.cross["phoneError"], "手机未连接");
        assert!(d.cross["error"].is_null() && !d.reviewing_phone);
        d.apply_review(Ok(json!({"items":[{"key":"new"}]})));
        assert!(d.cross["phoneError"].is_null());
        assert!(d.cross["error"].is_null());
        assert_eq!(d.cross["items"][0]["key"], "new");
    }

    #[test]
    fn actions_require_verified_media() {
        for drive in ["absent", "unregistered", "mismatch", ""] {
            assert!(backup_blocked(&serde_json::json!({"drive":drive})).is_some());
        }
        assert!(backup_blocked(&Value::Null).is_some());
        assert!(backup_blocked(&serde_json::json!({"drive":"ready"})).is_none());
        assert_eq!(pending_text(&Value::Null), "待备份数量未知");
        assert_eq!(pending_text(&serde_json::json!({"pending":0})), "0 项待备份");
    }
}
