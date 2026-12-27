use super::*;
use crate::ui::{accent, line_field, muted, thumb, title, toolbar};
fn person_input(u:&mut Ui,text:&mut String,focused:&mut bool)->Response {
    edit_name(u,text,focused,"输入人物名字",40)
}
fn edit_name(u:&mut Ui,text:&mut String,focused:&mut bool,hint:&str,limit:usize)->Response {
    let mut edit=line_field(u,text,hint,u.available_width())
        .id_salt("person-name-field").font(FontId::proportional(16.)).char_limit(limit).show(u);
    if !*focused && u.is_enabled() {
        *focused=true;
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
    let cols=(((width+10.)/(density.max(1.)+10.)).floor() as usize).max(1);
    (cols,((width+10.)/cols as f32-10.).floor().max(1.))
}
#[test]
fn recycle_grid_keeps_all_tiles_inside_the_viewport(){
    for width in [1.,200.,520.,900.,1320.,2300.] {
        for density in [115.,145.,320.] {
            let (cols,size)=trash_grid(width,density);
            assert!(cols>0 && size>=1.);
            assert!((size+10.)*cols as f32-10.<=width);
            if width>800. {assert!(cols>=2);}
        }
    }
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
        p.text(r.center(),Align2::CENTER_CENTER,"…",FontId::proportional(18.),muted(u));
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
        "标签与备注" | "标签" => "\u{e8ec}",
        "文件位置" | "资料分类" | "资料库" | "移动到文件夹" => "\u{e8b7}",
        "备注" | "修改名字" => "\u{e70f}",
        "整理标记" => "\u{e7c1}",
        "评分" | "精选回忆" => "\u{e734}",
        "改日期" | "日期修复" => "\u{e787}",
        "导出" => "\u{e72d}",
        "索引与组件" | "相册管理" | "图库管理" | "回忆设置" => "\u{e713}",
        "连接手机" | "跨设备删除同步" => "\u{e8ea}",
        "人物修正" | "人物" | "新建人物" | "添加到人物" | "归到其他人物" => "\u{e716}",
        "密钥与身份" | "备份与恢复" | "U 盘原件和整理记录" | "U 盘备份" => "\u{e72e}",
        "最近操作" | "恢复文件" => "\u{e81c}",
        "任务结果" => "\u{e73e}",
        "照片信息" | "校验信息" => "\u{e946}",
        "画面搜索" => "\u{e721}",
        "重复与连拍" => "\u{e8c8}",
        "新建相册" | "加入相册" | "保存智能相册" => "\u{e710}",
        "相册回收站" | "待删" => "\u{e74d}",
        _ => "\u{e91b}",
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
    p.text(r.center(),Align2::CENTER_CENTER,if danger {"\u{e7ba}"} else {symbol(name)},FontId::proportional(19.),color);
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
            u.label(RichText::new(symbol(name)).color(tone).size(15.));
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
    badge(u,k,aurora,danger);
    if danger {
        u.label(warning_text(u,k).font(crate::ui::heading(23.)).strong());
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
    fn toggle_person(&mut self, id: String, multiple: bool) {
        if !self.targets.remove(&id) {
            if !multiple {
                self.targets.clear();
            }
            self.targets.insert(id);
        }
    }
}

fn page_icon(label:&str)->&'static str {
    if let Some((_,_,icon))=NAV.iter().find(|(_,name,_)|*name==label){return icon;}
    match label{
        "资料库"=>"\u{e8a5}", "重复与连拍"=>"\u{e8c8}", "日期修复"=>"\u{e787}",
        "精选回忆"=>"\u{e823}", "文件夹"=>"\u{e838}", "连接手机"=>"\u{e8ea}",
        "使用教程"=>"\u{e82d}", _=>"\u{e713}",
    }
}

fn page_toggle(u:&mut Ui,id:&str,label:&str,width:f32,on:bool)->bool{
    let (r,b)=u.allocate_exact_size(vec2(width,38.),Sense::click());
    let b=b.on_hover_cursor(CursorIcon::PointingHand);
    b.widget_info(||WidgetInfo::selected(WidgetType::Checkbox,u.is_enabled(),on,label));
    let p=u.painter();
    if b.hovered()||b.has_focus(){p.rect_filled(r,11,u.visuals().widgets.hovered.weak_bg_fill);}
    let fg=u.visuals().text_color();
    p.text(r.left_center()+vec2(18.,0.),Align2::CENTER_CENTER,page_icon(label),FontId::proportional(16.),fg);
    p.text(r.left_center()+vec2(37.,0.),Align2::LEFT_CENTER,label,FontId::proportional(15.),fg);
    crate::ui::switch_rail(u,r.right_center()-vec2(26.,0.),u.id().with(("visible",id)),on);
    b.clicked()
}

#[test]
fn optional_pages_have_distinct_icons(){
    let icons=crate::navigation::OPTIONAL.map(|(_,name)|page_icon(name));
    assert_eq!(icons.into_iter().collect::<HashSet<_>>().len(),icons.len());
}

impl App{
    fn visibility_sheet(&mut self,u:&mut Ui)->bool{
        use crate::navigation::OPTIONAL;
        let w=u.available_width();
        u.spacing_mut().item_spacing.y=7.;
        toolbar(u,|u|{
            u.label(RichText::new("\u{e9e9}").size(20.).color(accent(u)));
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
    pub fn people_sidebar(&mut self,c:&Context) {
        let id=Id::new("people drawer motion");
        let width=(c.available_rect().width()*0.34).clamp(264.,366.);
        let pos=motion::value(c,id,if self.people_log{1.}else{0.},0.43);
        // Keep both grids at their normal width. Slide the history layer only.
        let amount=width*pos*pos*(3.-2.*pos);
        if amount<0.1{return;}
        let vis=c.style().visuals.clone();
        let line=vis.text_color().gamma_multiply(0.12);
        let view=c.available_rect();
        let bounds=Rect::from_min_size(view.right_top()-vec2(amount,0.),vec2(width,view.height()));
        Area::new(Id::new("people-log")).order(Order::Middle).movable(false)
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
                    u.colored_label(tint,RichText::new(symbol("人物")).size(19.));
                    u.label(RichText::new("人物操作记录").font(crate::ui::heading(17.)));
                    u.with_layout(Layout::right_to_left(Align::Center),|u|{
                        if u.add(Button::new(RichText::new("×").size(20.)).frame(false)).on_hover_text("收起记录").clicked(){self.people_log=false;c.request_repaint();}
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
                        let t = u.ctx().animate_bool_with_time(res.id, res.hovered(), 0.18);
                        let cover=if self.aurora && !people {
                            for (inset,dy,rgb) in [(18.,0.,Color32::from_rgb(159,121,237)),(9.,5.,Color32::from_rgb(78,178,228))] {
                                let edge=Rect::from_min_max(cover.min+vec2(inset,dy),cover.right_top()+vec2(-inset,48.));
                                u.painter().rect_filled(edge,16,rgb.gamma_multiply(0.54+t*0.4));
                            }
                            Rect::from_min_max(cover.min+vec2(0.,10.+t*4.),cover.max+vec2(0.,t*4.))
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
                            thumb(u, &mut self.images, key, cover, b.as_ref());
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
                            if self.aurora && res.hovered(){aurora::beam(u.painter(),cover,t,corner);}
                            crate::ui::glow(u, cover, t, corner);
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
                                painter.text(
                                    center,
                                    Align2::CENTER_CENTER,
                                    "\u{e73e}",
                                    FontId::proportional(15.),
                                    u.visuals().panel_fill,
                                );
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
                        } else if res.clicked() {
                            chosen = Some((name.clone(), gid.clone()))
                        }
                    }
                });
            }
            if people && self.picking_people && range_end==cards.len().div_ceil(cols) { u.add_space(76.); }
            clear
        });
        if cards_area.inner {
            if people {self.picking_people=false;self.picked_people.clear();}
            else {self.finish_selection();}
        }
        self.layout.top = cards_area.state.offset.y;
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
    pub fn trash_ui(&mut self, u: &mut Ui) {
        let width=(u.available_width()-6.).max(1.);
        self.layout.width=width;
        if self.dialog.kind.is_empty() && !u.ctx().memory(|m|m.any_popup_open()) {
            self.wheel(u,true);
        }
        let rows = arr(&self.trash);
        if rows.is_empty() {
            self.empty_state(u);
            return;
        }
        u.label(RichText::new("移入满 30 天后自动永久删除，请及时恢复。").size(14.).color(muted(u)));
        u.add_space(6.);
        let mut open=None;
        let (cols,size)=trash_grid(width,self.density);
        u.spacing_mut().item_spacing.y=10.;
        ScrollArea::vertical().id_salt("trash grid").auto_shrink([false,true])
            .show_rows(u,size,rows.len().div_ceil(cols),|u,visible|{
                Self::scroll_keys(u,self.tour==0 && self.dialog.kind.is_empty());
                for row in visible {
                    let (area,_)=u.allocate_exact_size(vec2(u.available_width(),size),Sense::hover());
                    for (col,item) in rows[row*cols..].iter().take(cols).enumerate(){
                        let tile=Rect::from_min_size(area.min+vec2(col as f32*(size+10.),0.),Vec2::splat(size));
                        if !u.is_rect_visible(tile){continue;}
                        let id=Id::new(("trash tile",item["trashId"].as_str()));
                        let hit=u.interact(tile,id,Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                        trash_picture(u,&mut self.images,item,tile,false);
                        if self.dialog.kind.is_empty(){
                            if hit.hovered()||hit.has_focus(){
                                u.painter().rect_stroke(tile,crate::ui::thumb_radius(tile,false),Stroke::new(2_f32,accent(u)),StrokeKind::Inside);
                            }
                            if hit.clicked(){open=Some(st(&item["trashId"]));}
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
            return u.button("返回回收站").clicked();
        };
        let item=&rows[index];
        let name=st(&item["name"]);
        let path=st(&item["path"]);
        let mut close=false;
        let mut restore=false;
        toolbar(u,|u|{
            close=u.add_sized([36.,36.],crate::viewer::tool(u,"\u{e72b}",18.,false)).on_hover_text("返回回收站").clicked();
            u.add_sized([(u.available_width()-285.).max(60.),36.],Label::new(RichText::new(&name).size(16.)).truncate().halign(Align::Min)).on_hover_text(&name);
            u.with_layout(Layout::right_to_left(Align::Center),|u|{
                restore=u.add(primary(u,"恢复原位置",false)).clicked();
                if u.add(crate::viewer::tool(u,"\u{e946}",17.,self.dialog.confirm)).on_hover_text("文件详情  Ctrl + I").clicked()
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
        for (x,label,enabled,clicked) in [(stage.left()+18.,"‹",index>0,&mut previous),(stage.right()-18.,"›",index+1<rows.len(),&mut next)] {
            if enabled && u.put(Rect::from_center_size(pos2(x,stage.center().y),vec2(36.,42.)),crate::viewer::tool(u,label,24.,false)).clicked(){*clicked=true;}
        }
        if restore {
            self.images.clear_large();
            self.dialog.kind="恢复文件".into();
            self.dialog.confirm=false;
        }else if let Some(to)=trash_step(index,rows.len(),previous,next) {
            self.dialog.ids=vec![st(&rows[to]["trashId"])];
        }
        close
    }
    pub fn tools(&mut self, u: &mut Ui, menu: bool) {
        let can_add = if let Some(j) = self.view {
            !self.photos[self.filtered[j]].video
        } else {
            self.selection
                .iter()
                .any(|id| self.index.get(id).is_some_and(|&i| !self.photos[i].video))
        };
        if (self.view.is_some() || self.selection.len()==1) && u.button("重命名    F2").clicked() {
            if menu { u.close_menu() }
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
                if menu {
                    u.close_menu()
                }
                self.dialog(name);
            }
        }
    }
    pub fn dialog(&mut self, k: &str) {
        if k == "相册管理" {
            self.client.get("backup-status");
        }
        let mut ids = if let Some(j) = self.view {
            vec![self.photos[self.filtered[j]].id.clone()]
        } else {
            self.selection.iter().cloned().collect::<Vec<_>>()
        };
        if k == "添加到人物" {
            ids.retain(|id| self.index.get(id).is_some_and(|&i| !self.photos[i].video));
            self.client.get("people")
        }
        self.dialog = Dialog {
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
                close = u
                    .add_sized(
                        [32., 32.],
                        Button::new(RichText::new("×").size(24.)).frame(false),
                    )
                    .on_hover_text("关闭 (Esc)")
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
                if overlay
                    .add_sized(
                        clear.size(),
                        Button::new(RichText::new("×").size(19.)).frame(false),
                    )
                    .on_hover_text("清空搜索")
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
    fn hub(&mut self, u: &mut Ui) {
        let h = &self.phone;
        let active = flag(&h["active"]);
        let usb = flag(&h["usb"]);
        let paired = flag(&h["paired"]);
        let running = flag(&h["running"]);
        let mut command = "";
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
        let hint = if self.dialog.phone_tab==3 && paired {
            "登录后锁屏可用，睡眠或关机时不可用"
        } else if scoped {
            "已授权的手机正在备份，可在「手机唤起」中撤权"
        } else if remaining>0 {
            "仅配对手机可上传，原图保留"
        } else if can_sync {
            "允许配对手机同步虚拟相册"
        } else if self.dialog.phone_tab==1 && paired && !active {
            "局域网不通时，可用电脑移动热点"
        } else if running {
            "同步期间请保持连接"
        } else if active {
            "只读浏览 · 原件保存在电脑上"
        } else if paired {
            "开启连接后，手机会尝试自动重连"
        } else {
            "开启无线连接后，用手机输入配对码"
        };
        let color = accent(u);
        toolbar(u,|u|{
            u.label(RichText::new(status).size(18.));
            if self.dialog.phone_tab==3 && paired && matches!(wake_mode.as_str(),"ready"|"waiting"){
                u.with_layout(Layout::right_to_left(Align::Center),|u|{if u.button("暂停待命").clicked(){command="pause-wake";}});
            }
        });
        u.colored_label(muted(u),RichText::new(hint).size(14.));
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
            res.clicked()
        };
        if self.dialog.phone_tab==3 {
            let wake=&h["wake"];
            let mode=st(&wake["mode"]);
            let ready=mode=="ready";
            let enabled=ready || mode=="waiting";
            let mut device=String::new();
            u.spacing_mut().item_spacing.y=9.;

            if !paired {
                u.colored_label(muted(u),"请先在「无线看原图」中完成配对。");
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
                    u.label("允许指定手机发起备份");
                    u.colored_label(muted(u),"仅限局域网，每次 30 分钟。在手机「连接电脑」核对编号。");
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
                disclose(u,"待命规则与权限",|u|{
                    prose(u,"已配对手机查看原图时才启动后台，空闲 5 分钟后断开。暂停时不会随登录启动。异地只读需手机先连接 Tailscale 并保存地址。");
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
                if active && u.button("停止连接").clicked(){command="stop";}
            } else {
                if !active {
                    let mut addresses=arr(&h["choices"]).iter().filter(|it| it[0]!=h["tailscale"]);
                    if self.host.is_empty() || self.host==st(&h["tailscale"]){self.host=addresses.next().map(|it|st(&it[0])).unwrap_or_default();}
                    let selected=arr(&h["choices"]).iter().find(|it|it[0]==self.host).map(|it|format!("{}   {}",st(&it[1]),self.host)).unwrap_or_else(||"请选择可互通的局域网".into());
                    ComboBox::from_id_salt("backup_addr").width(u.available_width()).truncate().selected_text(selected).show_ui(u,|ui|{
                        for it in arr(&h["choices"]).iter().filter(|it|it[0]!=h["tailscale"]){
                            ui.selectable_value(&mut self.host,st(&it[0]),format!("{}   {}",st(&it[1]),st(&it[0])));
                        }
                    });
                } else {
                    stat_card(u,"局域网",&self.host,true);
                }
                if !paired {u.label("请先到「无线看原图」开启连接，用手机输入配对码。");}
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
                prose(u,"手机「管理 → Wi-Fi 增量备份 → 立即上传」。中断后可续传。");
                u.add_space(6.);
                let mut enabled=can_sync;
                if u.add_enabled(paired && !self.host.is_empty(),crate::ui::option_switch(&mut enabled,"允许手机同步虚拟相册",false)).changed(){command=if enabled{"albums"}else{"noalbums"};}
                if active && paired {
                    u.add_space(6.);
                    u.strong("手机 AI 助手（单台设备 30 分钟）");
                    u.label("仅限局域网。授权同时允许手机发起本机画质增强并确认另存，原件不变。成册需另开同步。");
                    let model=st(&h["assistantModel"]);
                    if !model.is_empty(){u.label(format!("外部连接 · {model}。授权后手机点发送即可发文字，最多 3 次请求，可能计费。分享工具结果仍需确认。"));}
                    let mut device=String::new();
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
                    if !device.is_empty(){
                        self.phone_at=Instant::now();
                        self.post("phone",json!({"action":command,"device":device}));
                        return;
                    }
                }
                let stamp=st(&h["bookTime"]);
                u.colored_label(muted(u),if stamp.is_empty(){"重连或点「同步相册」时更新。断开后权限关闭。".to_string()}else{format!("上次收到手机相册  {stamp}")});
                if active && u.button("停止连接").clicked(){command="stop";}
            }
        } else if self.dialog.phone_tab==0 {
            if u.ctx().screen_rect().height() < 690. { u.spacing_mut().item_spacing.y = 7.; }
            let tailscale = st(&h["tailscale"]);
            let local = arr(&h["choices"]).iter().map(|c| st(&c[0])).find(|ip| ip != &tailscale);
            let mut remote = if active { flag(&h["remote"]) } else { !tailscale.is_empty() && self.host == tailscale };
            if !active && !tailscale.is_empty() && local.is_some() {
                u.horizontal(|u| {
                    if u.selectable_label(!remote, "局域网").clicked() && remote {
                        self.host = local.clone().unwrap_or_default();
                        remote = false;
                    }
                    if u.selectable_label(remote, "Tailscale 异地连接").clicked() {
                        self.host = tailscale.clone();
                        remote = true;
                    }
                });
            }
            let dual = st(&h["dual"]);
            if !dual.is_empty() {
                stat_card(u,"局域网",&self.host,true);stat_card(u,"Tailscale 只读",&dual,true);
            } else if !active && !remote && !tailscale.is_empty() && local.is_some() {
                if primary(u, "同时开启局域网和 Tailscale", true) {
                    command = "dual";
                }
            }
            let unavailable = remote && self.host != tailscale;
            if remote {
                u.horizontal(|u| {
                    u.strong("Tailscale");
                    u.monospace(&self.host);
                    if u.button("复制地址").clicked() {
                        u.ctx().copy_text(self.host.clone());
                    }
                });
            }
            u.label(if remaining>0 {"局域网正在接收手机原件。到「Wi-Fi 备份」查看进度。"}
                else if can_sync {"已允许同步虚拟相册。异地连接保持只读。"}
                else if usb {
                "正在使用数据线浏览。切换到无线前，请先停止当前连接。"
            } else if !dual.is_empty() {
                if dual != tailscale || !arr(&h["choices"]).iter().any(|c| c[0] == self.host) {
                    "网络地址已变化，请停止后重新开启双网。"
                } else if paired {
                    "双网只读已开启。手机优先连接局域网，无法连接时尝试 Tailscale。"
                } else {
                    "首次连接时，手机填写上方任一可达地址和配对码。"
                }
            } else if unavailable {
                "Tailscale 地址已变或已离线，请停止连接后重新选择。"
            } else if remote && paired {
                "手机接入同一 Tailscale 网络，在「更换电脑或网络」填写上方地址，配对码留空。"
            } else if remote {
                "手机接入同一 Tailscale 网络，在「管理 → 连接电脑」填写上方地址和配对码。"
            } else if paired {
                "手机与电脑网络互通时，可直接查看原图、播放视频。"
            } else {
                "在手机「管理 → 连接电脑」中输入电脑地址和配对码。"
            });
            if primary(
                u,
                if active {
                    "停止连接"
                } else if remote {
                    "开启异地只读连接"
                } else if !tailscale.is_empty() {
                    "仅开启局域网"
                } else {
                    "开启只读连接"
                },
                active || !self.host.is_empty(),
            ) {
                command = if active { "stop" } else { "start" }
            }
            if active && h["wake"]["mode"]=="ready" {
                u.colored_label(muted(u),"停止连接将同时暂停待命，可在「手机唤起」中恢复。");
            }
            if active && !usb && !st(&h["pin"]).is_empty() {
                u.horizontal_wrapped(|u| {
                    if !remote { u.strong(st(&h["host"])); }
                    u.heading(st(&h["pin"]));
                    u.label(format!("剩余 {} 秒", n(&h["seconds"])));
                });
            }
            disclose(u,"配对与网络设置", |u| {
                if !active {
                    ComboBox::from_id_salt("ip")
                        .width(u.available_width())
                        .selected_text(if self.host.is_empty() {
                            "选择电脑网络"
                        } else {
                            &self.host
                        })
                        .show_ui(u, |u| {
                            for choice in arr(&h["choices"]) {
                                u.selectable_value(
                                    &mut self.host,
                                    st(&choice[0]),
                                    format!("{}   {}", st(&choice[1]), st(&choice[0])),
                                );
                            }
                        });
                } else if !usb {
                    if !remote { u.label(format!("电脑地址    {}", st(&h["host"]))); }
                    if u.button("更新配对码").clicked() {
                        command = "pin"
                    }
                }
                u.label(if !dual.is_empty() {
                    "停止连接会同时关闭两个地址。"
                } else if remote {
                    "仅在此地址提供只读浏览。保持电脑唤醒，使用完点「停止连接」。"
                } else if tailscale.is_empty() {
                    "异地浏览时，先让两台设备接入同一 Tailscale 网络。"
                } else {
                    "切换网络前先停止连接。校园网隔离设备时也可以选择 Tailscale。"
                });
                if active && paired && u.button("解除所有配对…").clicked() {
                    self.dialog.confirm = true
                }
                if self.dialog.confirm && active {
                    u.label("将停止连接，保留手机上的离线预览。");
                    if action(u, "确认解除配对") {
                        command = "forget";
                        self.dialog.confirm = false
                    }
                }
            });
        } else {
            u.label("解锁已授权的手机并接上数据线。导入新原件、更新离线预览，保留手机原件。接入指定 U 盘时也会备份。");
            if primary(
                u,
                if running {
                    "正在同步…"
                } else {
                    "开始一键同步"
                },
                !running,
            ) {
                command = "sync"
            }
            if u.add_enabled_ui(usb || paired, |u| {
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
            for line in arr(&h["result"]["lines"]) {
                u.label(st(line));
            }
            let updated = st(&h["updated"]);
            u.colored_label(
                crate::ui::muted(u),
                format!(
                    "{}    {} 项待备份",
                    if updated.is_empty() {
                        "暂无同步记录".into()
                    } else {
                        format!("上次同步  {updated}")
                    },
                    n(&h["pending"])
                ),
            );
        }
        if !command.is_empty() {
            self.phone_cmd(command)
        }
    }
    pub fn panels(&mut self, c: &Context) {
        if self.tour > 0 {
            self.guide(c);
            return;
        }
        if self.dialog.kind.is_empty() {
            return;
        }
        if self.dialog.kind=="标签与备注"{self.inspector(c);return;}
        let k = self.dialog.kind.clone();
        let mut close = false;
        let alpha=motion::enter(c,Id::new(("panel entrance",&k)));
        let danger = matches!(k.as_str(),"移入回收站" | "移出人物" | "删除人物分组" | "删除所选分组")
            || (self.dialog.confirm && matches!(k.as_str(),"跨设备删除同步" | "修改名字" | "新建人物"));
        let style = c.style();
        let dim = if style.visuals.dark_mode { 132 } else { 87 };
        let frame = Frame::window(&style).inner_margin(22).corner_radius(24)
            .stroke(Stroke::new(1_f32,style.visuals.window_fill.lerp_to_gamma(style.visuals.hyperlink_color,0.19)))
            .multiply_with_opacity(alpha);
        let result=Modal::new(Id::new(("panel",&k))).frame(frame)
            .backdrop_color(Color32::from_black_alpha((dim as f32*alpha) as u8)).show(c,|u|crate::frost::lined(u,22.,23,|u|{
            panel_style(u);
            u.multiply_opacity(alpha);
 if matches!(k.as_str(),"添加到人物"|"归到其他人物") {
     close=self.choose_people(u,&k);
     return;
 }
 let width=panel_width(&k,c.screen_rect().width());
 u.set_width(width);u.spacing_mut().item_spacing.y=12.;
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
                u.with_layout(Layout::right_to_left(Align::Center),|u|{
                    if u.add_sized([34.,34.],Button::new(RichText::new("×").size(22.)).frame(false)).on_hover_text("关闭").clicked(){close=true;}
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
 "移入回收站"=>{self.selection_preview(u,&format!("已选 {count} 项"));prose(u,format!("将把电脑上选中的 {count} 项移入本地回收站，保留 30 天后自动永久删除。手机和 U 盘保留原件。同步时跳过相同内容，恢复后取消对应记录。"));if u.add(primary(u,"确认移入回收站",true)).clicked(){self.post("delete",json!({"ids":self.dialog.ids}))}},
 "恢复文件"=>{
 if let Some(item)=arr(&self.trash).iter().find(|r|r["trashId"].as_str()==self.dialog.ids.first().map(String::as_str)){
    u.add(Label::new(RichText::new(st(&item["name"])).strong()).wrap());
    u.add(Label::new(RichText::new(st(&item["path"])).color(muted(u))).wrap());
 }
 u.label("恢复到原始目录，已有同名文件时不覆盖。");if action(u,"确认恢复"){self.post("restore",json!({"ids":self.dialog.ids}))}},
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
        u.weak("Enter 保存    Esc 取消");
        u.with_layout(Layout::right_to_left(Align::Center),|u|{
            u.add_enabled(valid,primary(u,"保存名称",false)).clicked()
        }).inner
    }).inner;
    if valid && (save || crate::ui::entered(&response)){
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

 }));
        if self.bench.is_some(){
            c.data_mut(|d|d.insert_temp(Id::new("tool-rect"),result.response.rect));
        }
        if self.busy.is_empty() && (close || result.should_close()) {
            if k=="回收站预览" {self.images.clear_large();}
            self.dialog = Default::default()
        }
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
            let (cover, count, videos) = bins.entry(&p.album).or_insert((p, 0, 0));
            *count += 1;
            *videos += usize::from(p.video);
            if (!p.video, &p.date) > (!cover.video, &cover.date) {
                *cover = p;
            }
        }
        self.album_cards = bins.into_iter().map(|(name, (p, count, videos))|
            (name.clone(), p.id.clone(), count, String::new(), None, videos)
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
    let (r,res)=u.allocate_exact_size(vec2(u.available_width(),36.),Sense::click());
    if res.clicked(){open=!open;u.data_mut(|d|d.insert_temp(id,open));}
    res.widget_info(||WidgetInfo::selected(WidgetType::Button,u.is_enabled(),open,label));
    let p=u.painter();
    if res.hovered()||res.has_focus(){p.rect_filled(r,11,u.visuals().widgets.hovered.weak_bg_fill);}
    p.text(r.left_center()+vec2(10.,0.),Align2::LEFT_CENTER,label,FontId::proportional(15.),u.visuals().text_color());
    p.text(r.right_center()-vec2(18.,0.),Align2::CENTER_CENTER,if open{"\u{e70d}"}else{"\u{e76c}"},FontId::proportional(12.),muted(u));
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
            if copy && u.add_sized([30.,30.],Button::new("\u{e8c8}").frame(false)).on_hover_text("复制地址").clicked(){
                u.ctx().copy_text(value.to_owned());
            }
        });
    });
}
pub(super) fn task_row(u:&mut Ui,icon:&str,label:&str,hint:&str)->bool{
    let (r,b)=u.allocate_exact_size(vec2(u.available_width(),62.),Sense::click());
    b.widget_info(||WidgetInfo::labeled(WidgetType::Button,u.is_enabled(),label));
    let p=u.painter_at(r);
    let fg=u.visuals().text_color();
    p.rect_filled(r,14,if b.hovered()||b.has_focus(){u.visuals().widgets.hovered.weak_bg_fill}else{fg.gamma_multiply(0.065)});
    p.text(r.left_center()+vec2(25.,0.),Align2::CENTER_CENTER,icon,FontId::proportional(18.),accent(u));
    p.text(r.right_center()-vec2(22.,0.),Align2::CENTER_CENTER,"\u{e76c}",FontId::proportional(12.),muted(u));
    for (text,dy,size,color) in [(label,-11.,15.,fg),(hint,11.,13.,muted(u))]{
        p.with_clip_rect(r.shrink2(vec2(40.,0.))).text(r.left_center()+vec2(49.,dy),Align2::LEFT_CENTER,text,FontId::proportional(size),color);
    }
    b.on_hover_cursor(CursorIcon::PointingHand).on_hover_text_at_pointer(hint).clicked()
}

impl App {
    fn settings_panel(&mut self,u:&mut Ui,phone:bool,close:&mut bool){
        let tabs:&[(&str,&str)]=if phone {&[
            ("无线看原图","\u{e701}"),("Wi-Fi 备份","\u{e898}"),("数据线同步","\u{e88e}"),("手机唤起","\u{e7e8}")
        ]}else{&[
            ("图库管理","\u{eb9f}"),("U 盘备份","\u{e88e}"),("索引与组件","\u{e8fd}"),("备份与恢复","\u{e777}"),("跨设备删除同步","\u{e74d}")
        ]};
        let mut selected=if phone{self.dialog.phone_tab}else{self.dialog.option};
        let show=|i:usize|phone || !matches!(i,2|3) || self.page_visible(tabs[i].0);
        let width=u.available_width();
        let height=(u.ctx().screen_rect().height()-184.).clamp(150.,402.);
        let rail=if width>=580. {170.}else{56.};
        let compact=rail<100.;
        let (r,_)=u.allocate_exact_size(vec2(width,height),Sense::hover());
        let side=Rect::from_min_size(r.min,vec2(rail,height));
        let ink=u.visuals().text_color();
        u.painter().rect_filled(side,17,Color32::from_black_alpha(if u.visuals().dark_mode{48}else{11}));
        let mut nav=u.new_child(UiBuilder::new().max_rect(side.shrink(7.)).layout(Layout::top_down(Align::Min)));
        nav.spacing_mut().item_spacing.y=4.;
        ScrollArea::vertical().id_salt("settings rail").show(&mut nav,|u|{
            for (i,&(name,icon)) in tabs.iter().enumerate(){
                if !show(i){continue;}
                let (r,b)=u.allocate_exact_size(vec2(rail-14.,42.),Sense::click());
                let b=b.on_hover_cursor(CursorIcon::PointingHand);
                b.widget_info(||WidgetInfo::selected(WidgetType::SelectableLabel,u.is_enabled(),selected==i,name));
                if b.clicked(){selected=i;}
                let p=u.painter();
                let color=if selected==i {accent(u)}else{ink};
                if selected==i||b.hovered()||b.has_focus(){
                    p.rect_filled(r,12,if selected==i {accent(u).gamma_multiply(0.16)}else{ink.gamma_multiply(0.075)});
                }
                p.text(r.left_center()+vec2(21.,0.),Align2::CENTER_CENTER,icon,FontId::proportional(17.),color);
                if compact {b.on_hover_text(name);}else{
                    p.text(r.left_center()+vec2(40.,0.),Align2::LEFT_CENTER,name,FontId::proportional(15.),color);
                }
            }
        });
        if height>300. && !compact {
            let note=if phone {format!("已配对 {} 台",arr(&self.phone["wake"]["devices"]).len())}else{"本机图库".into()};
            u.painter().text(side.left_bottom()+vec2(21.,-25.),Align2::LEFT_CENTER,note,FontId::proportional(13.),muted(u));
        }
        if selected!=if phone{self.dialog.phone_tab}else{self.dialog.option}{
            self.dialog.confirm=false;
            self.dialog.targets.clear();
            if phone {self.dialog.phone_tab=selected;}else{
                self.dialog.option=selected;
                self.dialog.cross=Value::Null;
                if selected==4 {self.post("cross-review",json!({"action":"scan"}));}
                if selected==1 {self.client.get("backup-status");}
            }
        }
        let right=Rect::from_min_max(side.right_top()+vec2(if compact{12.}else{21.},0.),r.max);
        let mut body=u.new_child(UiBuilder::new().id_salt(("settings",phone,selected)).max_rect(right).layout(Layout::top_down(Align::Min)));
        body.set_clip_rect(right.intersect(u.clip_rect()));
        ScrollArea::vertical().auto_shrink([false,false]).show(&mut body,|u|{
            u.set_width((u.available_width()-10.).max(160.));
            u.spacing_mut().item_spacing.y=11.;
            if compact || (!phone && selected!=0) {u.label(RichText::new(tabs[selected].0).size(18.));}
            if phone {self.hub(u);return;}
            match selected{
                0=>{
                    toolbar(u,|u|{
                        u.label(RichText::new(format!("{} 项",self.photos.len())).size(18.));
                        u.colored_label(muted(u),fmt_size(self.photos.iter().map(|p|p.size).sum()));
                        u.with_layout(Layout::right_to_left(Align::Center),|u|{
                            if u.add(primary(u,"扫描新增文件",false)).clicked(){self.post("rescan",json!({}));*close=true;}
                        });
                    });
                    u.horizontal_wrapped(|u|{
                        if u.button("页面显示").clicked(){self.dialog("页面显示");}
                        if !self.page_visible("连接手机") && u.button("连接与停止接收").clicked(){self.dialog("连接手机");self.phone_cmd("status");}
                    });
                    if task_row(u,"\u{e81c}","最近操作","查看或撤销整理记录"){self.history_open("",0);}
                    if self.page_visible("日期修复")&&task_row(u,"\u{e787}","日期修复","为缺少拍摄时间的照片补日期"){self.work_open("日期修复");}
                    if task_row(u,"\u{e74d}","相册回收站","浏览与恢复已删除的项目"){self.go(Trash);*close=true;}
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
                    u.label(format!("{} 项待备份，请先插入登记的 U 盘。",n(&b["pending"])));
                    if self.page_visible("备份与恢复")&&u.add(primary(u,"备份到 U 盘",false)).clicked(){self.work_call(json!({"action":"backup"}));}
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
         if ui.button("在手机上核对").clicked() {
             self.dialog.confirm=false;
             self.dialog.targets.clear();
             self.post("cross-review",json!({"action":"phone"}));
         }
     });
 });
 u.label("连接 USB 并解锁手机，在手机上勾选。保留、收藏和未核实的文件会跳过。");
 if !self.dialog.cross["phone"].is_null(){u.label(st(&self.dialog.cross["phone"]));}
 u.add_space(6.);
 toolbar(u, |ui| {
     ui.label("U 盘备份");
     ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
         if ui.button("重新核对").clicked() {
             self.dialog.confirm=false;
             self.dialog.targets.clear();
             self.post("cross-review",json!({"action":"scan"}));
         }
     });
 });
 prose(u,"仅列出登记备份中内容一致的文件。删除后无法从 U 盘恢复。");
 let data=&self.dialog.cross;
 if !data["count"].is_null(){u.label(format!("电脑删除记录 {} 项",n(&data["count"])));}
 let message = st(&data["message"]);
 if !message.is_empty() { u.label(message); }
 let chosen=self.dialog.targets.len();
 if !arr(&data["items"]).is_empty(){
 if self.dialog.confirm {
 u.label(warning_text(u,format!("永久删除勾选的 {chosen} 个 U 盘文件？")).strong());
 u.horizontal(|ui|{if ui.button("返回核对").clicked(){self.dialog.confirm=false;}
 if ui.add(primary(ui,"确认永久删除",true)).clicked(){self.post("cross-review",json!({"action":"remove","confirm":"USB_PERMANENT","keys":self.dialog.targets}));self.dialog.confirm=false;}});
 }else{
 if u.add_enabled(chosen>0,Button::new(warning_text(u, format!("删除所选（{chosen}）")))).clicked(){self.dialog.confirm=true;}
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
