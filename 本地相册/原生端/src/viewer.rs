use super::*;
use crate::ui::{accent, muted};
/// Preview coordinates only. Never change the bytes or the face box coordinate system.
#[derive(Default, Clone, Copy)]
pub struct Orientation { turns: usize, mirrored: bool }
impl Orientation {
    pub(super) fn clockwise(&mut self) {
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
    pub(super) fn say_playback(&mut self, text: impl Into<String>) {
        self.say_for(NoticeScope::Playback,text);
    }
    pub fn stop_player(&mut self) {
        // A retry or navigation ends this attempt, but unrelated notifications survive.
        self.clear_notice(NoticeScope::Playback);
        self.movie = None;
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
        self.enhance = None;
        self.show_original = false;
        self.stop_player();
        self.images.clear_large();
        self.view = None;
        self.clean_view=false;
        self.zoom_motion=None;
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
            if crate::player_window::open(&self.root,p,self.movie_volume,(self.aurora,self.frost,self.theme)).is_err(){self.say("独立播放器启动失败");}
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
        let item=&self.photos[self.filtered[self.view.unwrap()]];
        self.movie=native_video::Session::start(self.hwnd,self.root.clone(),item,self.movie_volume,compatible);
        if self.movie.is_none(){self.say_playback("无法创建原生播放窗口");}
    }
    pub fn viewer(&mut self, c: &Context) {
        let j = self.view.unwrap();
        let idx = self.filtered[j];
        let p = &self.photos[idx];
        let managing=self.enhance.is_some() && self.images.enhanced.contains_key(&p.id);
        if let Some(panel)=self.enhance.as_mut() {
            if !panel.matches(p) {
                self.enhance=None;
                c.request_repaint();
                return;
            }
            if !managing {
                if panel.show(c,&mut self.images,&self.preview_token,!self.busy.is_empty()) {
                    self.enhance=None;
                    c.request_repaint();
                } else if let Some(cmd)=panel.command.take() {
                    self.post("scenery-change",cmd);
                }
                return;
            }
        }
        let can_enhance = enhance::supported(p);
        let has_saved = self.images.enhanced.contains_key(&p.id);
        let preview_version = p.version.clone();
        let dimensions = p.dimensions;
        let id = p.id.clone();
        let video = p.video;
        let name = p.name.clone();
        let date=p.date.clone();
        let source=p.source.clone();
        let seconds=p.secs;
        let photo_id=p.id.clone();
        let correction=document_action(self.docs.contains(&id),&p.notes);
        let rating=if n(&p.notes["rating"])>0{format!("{} 星",n(&p.notes["rating"]))}else{String::new()};
        let album_names=arr(&p.notes["albums"]).iter().map(st).collect::<Vec<_>>().join("\n");
        let tags=arr(&p.notes["tags"]).iter().map(st).collect::<Vec<_>>().join("、");
        let note=st(&p.notes["note"]);
        let place = p.place.clone();
        let size = fmt_size(p.size);
        let path = PathBuf::from(&self.root)
            .join(p.path.replace('/', r"\"))
            .display()
            .to_string();
        if let Some(session) = self.movie.as_mut() {
            if let Err(error) = session.update() {
                self.stop_player();
                self.say_playback(error.message());
                c.request_repaint();
            }
        }
        let mut next = None;
        let mut quit = false;
        let mut present = false;
        let mut scale = 1.;
        let mut shown_zoom=self.zoom;
        if !managing && self.tour == 0
            && self.dialog.kind.is_empty()
            && !c.memory(|m| m.any_popup_open())
            && !crate::ui::keyboard_owned(c)
        {
            if c.input(|i| i.key_pressed(Key::Escape)) {
                if self.movie_full {
                    self.toggle_movie_fullscreen(c);
                } else if self.clean_view {
                    self.clean_view=false;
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
                if !video && crate::ui::shortcut(c, Key::F5, Modifiers::NONE) {
                    present = true;
                }
                if !video && c.input(|i| i.key_pressed(Key::F) && i.modifiers.is_none()) {
                    self.toggle_favorites(vec![id.clone()],false);
                }
                if !video && c.input(|i| i.modifiers.is_none()) {
                    if c.input(|i| i.key_pressed(Key::ArrowUp) && i.modifiers.is_none()) { scale = 1.2; }
                    if c.input(|i| i.key_pressed(Key::ArrowDown) && i.modifiers.is_none()) { scale = 1. / 1.2; }
                }
                if c.input(|i| i.key_pressed(Key::ArrowLeft) && i.modifiers.is_none()) {
                    next = j.checked_sub(1)
                }
                if c.input(|i| i.key_pressed(Key::ArrowRight) && i.modifiers.is_none()) {
                    next = Some(j + 1)
                }
                if c.input(|i| i.key_pressed(Key::Space) && i.modifiers.is_none()) && video {
                    if let Some(movie) = &self.movie {
                        movie.send(native_video::Command::Toggle);
                    }
                }
                if self.movie.is_some() && c.input(|i| i.key_pressed(Key::F) && i.modifiers.is_none()) {
                    self.toggle_movie_fullscreen(c);
                }
            }
        }

        let visuals = &c.style().visuals;
        let quiet=self.clean_view && !video && !self.sample && self.tour==0 && !managing;
        let detail_goal=self.details && !quiet && !self.movie_full;
        let detail_t=motion::value(c,Id::new("viewer inspector slide"),detail_goal as u8 as f32,0.40);
        let details=detail_t>0. && !self.movie_full;
        let canvas=if quiet || self.movie_full {Color32::BLACK}else{Color32::TRANSPARENT};
        let ink=visuals.text_color();
        let mut menu_rect=None;
        let busy_popup=c.memory(|m|m.any_popup_open());
        let style=|u:&mut Ui| {
            u.spacing_mut().button_padding=vec2(8.,7.);
            u.spacing_mut().item_spacing=vec2(7.,0.);
            u.style_mut().override_font_id=Some(FontId::proportional(15.));
        };
        let focus_id=Id::new(("immersive", &id));
        let born=motion::enter(c,focus_id);
        let active=self.sample || self.details || self.tour>0 || managing || born<1. || scale!=1.
            || !self.dialog.kind.is_empty() || c.memory(|m|m.any_popup_open())
            || !self.movie_full && c.data(|d|d.get_temp::<bool>(Id::new("viewer filmstrip")).unwrap_or(false))
            || c.input(|i|i.pointer.delta()!=Vec2::ZERO || i.pointer.any_down() || i.raw_scroll_delta!=Vec2::ZERO ||
                i.events.iter().any(|e|matches!(e,Event::Key{..})));
        let alpha=motion::linger(c,focus_id.with("tools"),active,2.65);
        let alpha=if quiet {0.}else if self.sample || self.tour>0 || !motion::enabled() || video && self.movie.as_ref().is_none_or(|m|!m.state.playing) {1.}else{alpha};
        let click_id=focus_id.with("photo clicks");
        let mut clicks=c.data(|d|d.get_temp::<PhotoClicks>(click_id).unwrap_or_default());
        if c.input(|i|i.pointer.button_pressed(PointerButton::Primary)) {
            clicks.wake_only=clicks.faded;
        }
        clicks.faded=alpha<=0. && !quiet;
        if !self.movie_full {
            if !quiet {
                TopBottomPanel::top("cinema space").show_separator_line(false).exact_height(60.)
                    .frame(Frame::new().fill(canvas)).show(c,|_|{});
            }
            if alpha>0. {
                let screen=c.available_rect();
                let top=screen.top()-60.;
                let head=Rect::from_min_size(pos2(screen.left()+14.,top+9.),vec2(screen.width()-28.,42.));
                Area::new(Id::new("viewer toolbar")).constrain(false).order(Order::Middle).movable(false).fixed_pos(head.min)
                    .default_size(head.size()).fade_in(false).show(c,|u|{
                    u.set_min_size(head.size());u.set_max_size(head.size());
                    u.multiply_opacity(alpha);
                    cinema_style(u);
                    style(u);
                    let picking=self.selecting && !self.sample && self.tour==0;
                    let reserve=if self.sample {132.}else if picking{324.}else{280.};
                    let tools=Rect::from_min_size(pos2(head.right()-reserve,head.top()),vec2(reserve,42.));
                    let maxim=c.input(|i|i.viewport().maximized.unwrap_or(false));
                    let back_name=if !self.album.is_empty(){"返回相册"}
                        else if self.mode==People{"返回人物"}else if !self.folder.is_empty(){"返回文件夹"}else{"返回图库"};
                    let left=Rect::from_min_size(head.min,vec2(40.,40.));
                    let mut nav=u.new_child(UiBuilder::new().max_rect(left).layout(Layout::left_to_right(Align::Center)));
                    let back=crate::ui::back_button(&mut nav,&format!("{back_name}  Esc"));
                    if back.clicked(){quit=true;}
                    let text=Rect::from_min_max(left.right_top()+vec2(10.,0.),tools.left_bottom()-vec2(8.,0.));
                    if text.width()>0.{
                        let hit=u.interact(text,Id::new("viewer drag"),Sense::click_and_drag());
                        if hit.double_clicked(){c.send_viewport_cmd(ViewportCommand::Maximized(!maxim));}
                        else if hit.drag_started(){c.send_viewport_cmd(ViewportCommand::StartDrag);}
                        let count=if picking{format!("已选 {} 项    {} / {}",self.selection.len(),j+1,self.filtered.len())}else{format!("{} / {}",j+1,self.filtered.len())};
                        let p=u.painter_at(text);
                        p.text(text.right_center(),Align2::RIGHT_CENTER,&count,FontId::proportional(13.),muted(u));
                        let w=text.width()-if picking{310.}else{146.};
                        if w>55.{
                            let mut job=egui::text::LayoutJob::simple_singleline(name.clone(),FontId::proportional(14.),ink);
                            job.wrap.max_width=w;job.wrap.max_rows=1;job.wrap.break_anywhere=true;
                            let g=p.layout_job(job);
                            p.galley(text.center()-g.size()*0.5,g,ink);
                        }
                        hit.on_hover_text(&name);
                    }
                    let mut right=u.new_child(UiBuilder::new().max_rect(tools.shrink2(vec2(7.,2.))).layout(Layout::left_to_right(Align::Center)));
                    let u=&mut right;
                    u.spacing_mut().item_spacing.x=6.;
                    if !self.sample {
                            if picking {
                                let chosen=self.selection.contains(&id);
                                let tip=if chosen{"取消选中这张"}else{"选中这张"};
                                let (r,hit)=u.allocate_exact_size(Vec2::splat(38.),Sense::click());
                                let ink=if chosen{accent(u)}else{u.visuals().text_color()};
                                u.painter().circle(r.center(),11.,if chosen{ink}else{Color32::from_black_alpha(if hit.hovered(){94}else{36})},Stroke::new(1.6_f32,ink));
                                if chosen{crate::icons::draw(u.painter(),r.center(),16.,u.visuals().window_fill,"完成");}
                                hit.widget_info(||WidgetInfo::selected(WidgetType::Checkbox,true,chosen,tip));
                                if hit.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip).clicked(){
                                    if !self.selection.remove(&id){self.selection.insert(id.clone());}
                                    self.anchor_pick=Some(id.clone());
                                }
                            }
                            let saved=self.favorites.contains(&id);
                            let flare=motion::value(c,Id::new(("heart",&id)),saved as u8 as f32,0.17);
                            let (icon,tip,tint)=if saved{("已收藏","取消收藏",Color32::from_rgb(252,107,125))}
                                else{("个人收藏","加入收藏",u.visuals().text_color())};
                            let favorite=crate::icons::button(u,icon,tip,Vec2::splat(38.),21.-2.*(std::f32::consts::TAU*flare).sin(),tint);
                            self.mark("个人收藏",favorite.rect);
                            if favorite.clicked(){self.toggle_favorites(vec![id.clone()],false);}
                            let info=crate::ui::header_action(u,"文件详情","详情  Ctrl + I",self.details);
                            if info.clicked(){self.details=!self.details;}
                            let popup=Id::new("cinema choices");
                            let teaching=matches!(self.tour,27..=29) && !self.guide_menu;
                            let open=teaching || c.memory(|m|m.is_popup_open(popup));
                            let menu=crate::ui::header_action(u,"更多","更多操作",open);
                            self.mark("框选人脸",menu.rect);
                            self.mark("打开并选中文件",menu.rect);
                            self.mark("添加到人物",menu.rect);
                            if menu.clicked(){c.memory_mut(|m|m.toggle_popup(popup));}
                            let mut action=None;
                            let expanded=c.memory(|m|m.is_popup_open(popup));
                            let progress=if teaching {1.}else{motion::value(c,popup.with("open"),expanded as u8 as f32,0.32)};
                            if progress>0. || expanded {
                                let mut entries=vec![("文件夹","打开并选中文件")];
                                if video { entries.extend([("独立播放","独立播放"),("幻灯片","兼容播放")]); }
                                else {
                                    entries.push(("幻灯片","播放幻灯片"));
                                    entries.push(("人脸","框选人脸"));
                                    if self.person.is_empty(){entries.push(("添加人物","添加到人物"));}
                                }
                                if !self.person.is_empty(){ entries.extend([("人物","归到其他人物"),("移出人物","移出此人物")]); }
                                let at=menu.rect.right_bottom()+vec2(4.+(1.-progress)*16.,12.-(1.-progress)*20.);
                                let drop=Area::new(popup).fade_in(!teaching).movable(false).order(if teaching{Order::Middle}else{Order::Foreground}).pivot(Align2::RIGHT_TOP)
                                    .fixed_pos(at).default_size(vec2(216.,16.+entries.len() as f32*43.)).show(c,|u|{
                                    cinema_style(u);
                                    if teaching && u.is_sizing_pass(){c.request_discard("measure viewer menu");}
                                    if !expanded || teaching {u.disable();}
                                    u.multiply_opacity(progress);
                                    Frame::new().fill(u.visuals().window_fill).corner_radius(17).inner_margin(9)
                                        .stroke(rim(u)).show(u,|u|frost::lined(u,9.,16,|u|{
                                        u.set_width(200.);u.spacing_mut().item_spacing.y=3.;
                                        for (i,(icon,label)) in entries.into_iter().enumerate(){
                                            u.scope(|u|{
                                                u.multiply_opacity(((progress-i as f32*0.09)/0.64).clamp(0.,1.));
                                                let row=row_action(u,icon,label,200.,false);
                                                if teaching {self.mark(label,row.rect);}
                                                else if row.clicked(){action=Some(label);}
                                            });
                                        }
                                    }));
                                });
                                menu_rect=Some(drop.response.rect);
                                if expanded && (action.is_some() || !menu.clicked() && drop.response.clicked_elsewhere() || c.input(|i|i.key_pressed(Key::Escape))){
                                    c.memory_mut(|m|m.close_popup());
                                }
                            }
                            if let Some(action)=action{
                                self.details=false;
                                match action{
                                    "播放幻灯片"=>present=true,
                                    "打开并选中文件"=>self.post("reveal",json!({"id":id})),
                                    "独立播放"=>{
                                        // Hand off only after the new process has accepted the request.
                                        match crate::player_window::open(&self.root,&self.photos[idx],self.movie_volume,(self.aurora,self.frost,self.theme)) {
                                            Ok(())=>quit=true,
                                            Err(_)=>self.say("独立播放器启动失败"),
                                        }
                                    }
                                    "兼容播放"=>self.play(true),
                                    "框选人脸"=>{self.orientation=Default::default();self.sample=true;self.face=None;self.zoom=1.;self.pan=Vec2::ZERO;}
                                    "移出此人物"=>self.dialog("移出人物"),
                                    x=>self.dialog(x),
                                }
                            }
                        }
                        u.with_layout(Layout::right_to_left(Align::Center),|u|{
                            let window=Rect::from_center_size(u.max_rect().right_center()-vec2(60.,0.),vec2(122.,36.));
                            u.painter().rect_filled(window,12,Color32::from_black_alpha(if visuals.dark_mode{58}else{19}));
                            crate::ui::window_buttons(u,maxim);
                        });
                });
            }
        }
        if quit {
            if let Some((key,r))=self.flights.last.take().filter(|(key,_)|key==&self.photos[idx].id && !video){
                self.flights.still=Some((key,r,Instant::now()));
            }
            self.leave_viewer();
            c.request_repaint();
            return;
        }
        if present && !managing {
            self.start_slides_at(Some(idx));
            c.request_repaint();
            return;
        }
        if details {
            // Reserve the inspector outside the video child window.
            let mut action=None;
            let full=(c.screen_rect().width()*0.285).clamp(316.,370.);
            SidePanel::right("viewer_details")
                .show_separator_line(false).resizable(false)
                .exact_width((full*detail_t).max(1.))
                .frame(Frame::new())
                .show(c,|u|{
                    cinema_style(u);
                    let tab=Id::new("viewer info tab");
                    let mut page=if self.tour==4 {2} else {c.data(|d|d.get_temp::<usize>(tab).unwrap_or(0))};
                    let available=Rect::from_min_size(u.max_rect().min+vec2(4.,6.),vec2(full-18.,u.max_rect().height()-20.));
                    if !detail_goal{u.disable();}
                    let size_y=if page==2 {if correction.is_some(){492.}else{445.}}else if page==1 {418.}else{
                        let notes=[&album_names,&tags,&rating,&note].into_iter().filter(|t|!t.is_empty()).count();
                        340.+if video {34.}else{0.}+notes as f32*34.
                    };
                    let rect=Rect::from_min_size(available.min,vec2(available.width(),available.height().min(size_y)));
                    frost::sheet(u,rect,22);
                    let mut body=u.new_child(UiBuilder::new().max_rect(rect.shrink2(vec2(19.,16.))));
                    let u=&mut body;
                    u.horizontal(|u|{
                        u.label(RichText::new("文件详情").font(crate::ui::heading(19.)));
                        u.with_layout(Layout::right_to_left(Align::Center),|u|{
                            if crate::icons::button(u,"关闭","收起详情",Vec2::splat(33.),18.,u.visuals().text_color()).clicked(){self.details=false;}
                        });
                    });
                    let (tabs,_)=u.allocate_exact_size(vec2(u.available_width(),41.),Sense::hover());
                    let bg=if u.visuals().dark_mode {Color32::from_black_alpha(66)}else{Color32::from_black_alpha(14)};
                    u.painter().rect_filled(tabs,14,bg);
                    for (index,text) in ["信息","文件","操作"].into_iter().enumerate(){
                        let at=Rect::from_min_size(tabs.min+vec2(index as f32*tabs.width()/3.+4.,4.),vec2(tabs.width()/3.-8.,33.));
                        let mut row=u.new_child(UiBuilder::new().id_salt(("details tab",index)).max_rect(at));
                        if row.put(at,tool(&row,text,15.,index==page)).clicked(){
                            page=index;
                            c.data_mut(|d|d.insert_temp(tab,page));
                        }
                    }
                    u.add_space(5.);
                    ScrollArea::vertical().id_salt(("info",&id,page)).max_height(u.available_height()).auto_shrink([false,false]).show(u,|u|{
                        u.spacing_mut().item_spacing.y=6.;
                        if page==1 {
                            u.spacing_mut().item_spacing.y=9.;
                            for (title,v,copy) in [("文件名",&name,false),("文件路径",&path,true),("永久 ID",&photo_id,true),("时间来源",&source,false)] {
                                if v.is_empty(){continue;}
                                u.horizontal(|u|{
                                    u.label(RichText::new(title).size(13.).color(muted(u)));
                                    if copy {
                                        u.with_layout(Layout::right_to_left(Align::Center),|u|{
                                            if u.add_sized([58.,28.],Button::new(RichText::new("复制").size(13.))).on_hover_text(format!("复制{title}")).clicked(){
                                                c.copy_text(v.clone());
                                                self.say(format!("已复制{title}"));
                                            }
                                        });
                                    }
                                });
                                let mut job=egui::text::LayoutJob::simple(v.clone(),FontId::proportional(14.),ink,u.available_width());
                                job.wrap.break_anywhere=true;
                                u.add(Label::new(job).selectable(true));
                                u.add_space(6.);
                            }
                            return;
                        }
                        if page==0 {
                            u.spacing_mut().item_spacing.y=12.;
                            let ext=name.rsplit_once('.').map(|v|v.1.to_uppercase()).unwrap_or_default();
                            let dim=if dimensions[0]>0 && dimensions[1]>0{format!("{} × {}",dimensions[0],dimensions[1])}else{String::new()};
                            let duration=if video && seconds>0{clock(seconds as f64)}else{String::new()};
                            let (day,time)=date.split_once(' ').unwrap_or((&date,""));
                            let (headline,secondary)=if place.is_empty(){(day,time.to_owned())}else{(place.as_str(),date.clone())};
                            u.add(Label::new(RichText::new(headline).font(crate::ui::heading(20.))).truncate()).on_hover_text(headline);
                            if !secondary.is_empty(){u.label(RichText::new(secondary).size(14.).color(muted(u)));}
                            u.add_space(5.);
                            for (label,value) in [
                                ("格式",&ext),("尺寸",&dim),("大小",&size),("时长",&duration),
                                ("相册",&album_names),("标签",&tags),("评分",&rating),("备注",&note)
                            ]{
                                if value.trim().is_empty(){continue;}
                                let width=u.available_width();
                                let mut job=egui::text::LayoutJob::simple(value.clone(),FontId::proportional(15.),ink,(width-75.).max(1.));
                                job.wrap.break_anywhere=true;
                                let text=u.painter().layout_job(job);
                                let (row,_)=u.allocate_exact_size(vec2(width,text.size().y.max(20.)),Sense::hover());
                                u.painter().text(row.min,Align2::LEFT_TOP,label,FontId::proportional(14.),muted(u));
                                u.painter().galley(row.right_top()-vec2(text.size().x,0.),text,ink);
                            }
                            return;
                        }
                        if let Some(label)=correction {
                            let width=u.available_width();
                            if row_action(u,"疑似证件",label,width,false).clicked(){action=Some(label);}
                        }
                        let direct=self.movie.as_ref().is_some_and(|m|!m.compatible());
                        let special=if video {if direct{"兼容播放"}else{"原始播放"}}else{"查找相似照片"};
                        for (title,rows) in [
                            ("整理",[
                                ("新建相册","加入相册"),("标签","标签与备注"),
                                ("日期修复","改日期"),(if video{"幻灯片"}else{"搜索"},special)
                            ].as_slice()),
                            ("文件",[
                                ("复制","复制路径"),("整本导出","导出"),
                                ("新对话","重命名"),("移动","移动"),
                                ("文件详情","校验信息"),("回收站","删除")
                            ].as_slice())
                        ]{
                            u.add_space(12.);
                            u.label(RichText::new(title).size(13.).strong().color(muted(u)));
                            u.scope(|u|{
                                u.spacing_mut().item_spacing=vec2(6.,3.);
                                let cell=(u.available_width()-6.)*0.5;
                                for pair in rows.chunks(2){
                                    u.horizontal(|u|{
                                        for &(icon,label) in pair {
                                            let similar=label=="查找相似照片";
                                            let enabled=!similar || (self.busy.is_empty()&&!self.sample&&self.tour==0);
                                            let resp=u.add_enabled_ui(enabled,|u|row_action(u,icon,label,cell,label=="删除")).inner;
                                            if similar{self.mark(label,resp.rect);}
                                            if resp.clicked(){action=Some(label);}
                                        }
                                    });
                                }
                            });
                        }
                    });
                });
            if let Some(key)=action {
                match key {
                    "校验信息"=>{self.dialog(key);self.work_call(json!({"action":"fileInfo","ids":[photo_id]}));}
                    "查找相似照片"=>self.post("similar",json!({"id":id,"version":self.photos[idx].version})),
                    "原始播放"|"兼容播放"=>{self.details=false;self.play(key=="兼容播放");}
                    "复制路径"=>{c.copy_text(path);self.say("已复制路径");}
                    "重命名"|"移动"|"删除"=>{self.details=false;self.dialog(match key{"删除"=>"移入回收站","移动"=>"移动到文件夹",_=>key});}
                    _=>self.work_open(key),
                }
            }
        }
        if self.sample {
            TopBottomPanel::bottom("sample_controls")
                .show_separator_line(false)
                .exact_height(66.)
                .frame(Frame::new().fill(visuals.window_fill).inner_margin(12))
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
        self.movie_controls(c,canvas,alpha);
        if video && !self.movie_full && self.filtered.len()>1 && self.movie.is_some(){
            let key=Id::new("viewer filmstrip");
            let shown=c.data(|d|d.get_temp::<bool>(key).unwrap_or(false));
            if shown{
                TopBottomPanel::bottom("movie filmstrip").exact_height(74.).frame(Frame::new()).show_separator_line(false).show(c,|u|{
                    self.film_row(u,u.max_rect(),j,37.,true,&mut next);
                });
            }
        }
        CentralPanel::default()
            .frame(Frame::new().fill(canvas))
            .show(c, |u| {
                style(u);
                let (r, res) = u.allocate_exact_size(u.available_size(), Sense::click_and_drag());
                let total = self.filtered.len();
                let strip=film_available(total,r.size(),can_enhance) && c.data(|d|d.get_temp::<bool>(Id::new("viewer filmstrip")).unwrap_or(false));
                let stage=photo_stage(r,strip,has_saved,quiet || self.sample);
                if let Some((origin,_,start))=self.flights.still.as_ref().filter(|(key,..)|key==&id && !video && !quiet) {
                    let t=flights::step(c,*start,0.42);
                    if t<1. {
                        let mut gallery=u.new_child(UiBuilder::new().max_rect(r));
                        gallery.set_clip_rect(r.intersect(self.flights.bounds.unwrap_or(r)));
                        gallery.set_opacity((1.-t)*0.88);
                        for (key,rect) in &self.flights.tiles{
                            if key!=origin {crate::ui::thumb(&gallery,&mut self.images,key,*rect,None);}
                        }
                    }
                }
                let controls = |u: &mut Ui, next: &mut Option<usize>| {
                    if alpha<=0. {return;}
                    let edge = if r.width() < 710. { 24. } else { 34. };
                    for (x, forward, target) in [
                        (r.left() + edge, false, j.checked_sub(1)),
                        (r.right() - edge, true, Some(j + 1).filter(|i| *i < total)),
                    ] {
                        let rect =
                            Rect::from_center_size(pos2(x, if video{r.center().y}else{stage.center().y}), vec2(40., 40.));
                        if target.is_none(){continue;}
                            if crate::icons::page_button(u,rect,forward)
                            .clicked()
                        {
                            *next = target;
                        }
                    }
                };
                if video {
                    cinema_style(u);
                    if let Some(movie) = self.movie.as_mut() {
                        let ready = movie.state.length > 0.;
                        let pixels=c.pixels_per_point();
                        let bounds=movie.state.fit(video_bounds(r,pixels));
                        let menu=menu_rect.map(|rect|{
                            let px=rect*pixels;
                            [px.left().floor() as i32,px.top().floor() as i32,px.right().ceil() as i32,
                             px.bottom().ceil() as i32,(17.*pixels).round() as i32]
                        });
                        let surface=crate::video_host::Surface{bounds,menu,
                            radius:if self.movie_full{0}else{(14.*pixels).round() as i32}};
                        movie.layout((ready && self.dialog.kind.is_empty()).then_some(surface));
                        if !ready {
                            if movie.compatible(){
                                if cancel_button(u,r){self.stop_player(); self.say_playback("已取消兼容播放");}
                                controls(u,&mut next);
                                c.request_repaint_after(Duration::from_millis(120));
                                return;
                            }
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
                    for (x,label,compat) in [(-60.,"原始播放",false),(60.,"兼容播放",true)] {
                        let at=Rect::from_center_size(r.center()+vec2(x,0.),vec2(108.,40.));
                        if u.put(at,tool(u,label,15.,false)).clicked() {
                            self.play(compat);
                        }
                    }
                    controls(u, &mut next);
                    return;
                }
                if !managing && self.tour == 0 && !self.sample && self.dialog.kind.is_empty() && (res.hovered() || res.clicked()) {
                    let scroll = u.input(|i| i.raw_scroll_delta.y);
                    if scroll != 0. {
                        scale = if scroll > 0. { 1.2 } else { 1. / 1.2 }
                    }
                    if res.clicked_by(PointerButton::Primary) && !busy_popup && !c.memory(|m|m.any_popup_open()) {
                        self.clean_view=clicks.release(quiet,res.double_clicked());
                        c.request_repaint();
                    }
                    if res.double_clicked_by(PointerButton::Primary) {
                        self.zoom = if self.zoom == 1. { 2. } else { 1. };
                        self.pan = Vec2::ZERO
                    }
                    if res.dragged() {
                        if let Some(motion)=self.zoom_motion.take(){(self.zoom,self.pan)=motion.visible;}
                        self.pan += res.drag_motion()
                    }
                }
                if scale!=1. {
                    let pivot=if u.input(|i|i.raw_scroll_delta.y!=0.) {
                        res.hover_pos().unwrap_or(stage.center())-stage.center()
                    }else{Vec2::ZERO};
                    (self.zoom,self.pan)=zoom_step((self.zoom,self.pan),self.zoom_motion.as_ref(),scale,pivot);
                }
                let dims = r.size() * c.pixels_per_point();
                let use_saved = has_saved && !self.show_original && !self.sample;
                let id = if use_saved { self.images.versioned(&id) } else { self.images.original("", &id) };
                let fit = format!(
                    "/fit/{}x{}/{}",
                    (dims.x as usize).clamp(640, 9999),
                    (dims.y as usize).clamp(480, 9999),
                    id
                );
                let full = format!("/media/{id}");
                let jpg =
                    name.to_lowercase().ends_with(".jpg") || name.to_lowercase().ends_with(".jpeg");
                let path = if use_saved || !jpg
                    || self.zoom > 1.
                    || self.sample
                    || self.images.failed(&fit)
                    || self.images.full == full
                {
                    full
                } else {
                    fit
                };
                let ready=if jpg && path.starts_with("/media/") {
                    if self.images.full!=path {self.images.requested_at=Instant::now();}
                    self.images.full_with_fit(&id)
                }else{
                    if self.images.full != path {
                        self.images.clear_large();
                        self.images.full = path.clone();
                        self.images.requested_at = Instant::now();
                    }
                    if name.to_lowercase().ends_with(".gif") {
                        self.images.animate(c, &id)
                    } else {
                        self.images.image(path.clone())
                    }
                };
                let preview = ready.or_else(|| self.images.image(format!("/thumb/{id}")));
                if let Some((texture, size)) = preview {
                    let size=self.orientation.size(size);
                    let wh = size * (stage.size() / size).min_elem() * self.zoom;
                    let extent = ((wh - stage.size()) * 0.5).max(Vec2::ZERO);
                    self.pan = self.pan.clamp(-extent, extent);
                    let goal=(self.zoom,self.pan);
                    let now=c.input(|i|i.time);
                    if self.sample || res.dragged() || !motion::enabled() {self.zoom_motion=None;}
                    let pose=self.zoom_motion.get_or_insert_with(||ZoomMotion::new(goal,now)).advance(goal,now);
                    if pose!=goal {c.request_repaint();}
                    shown_zoom=pose.0;
                    let drawn=wh*(pose.0/self.zoom);
                    let bounds=((drawn-stage.size())*0.5).max(Vec2::ZERO);
                    let photo=Rect::from_center_size(stage.center()+pose.1.clamp(-bounds,bounds),drawn);
                    let from=self.flights.still.as_ref().filter(|(key,_,_)|key==&photo_id);
                    let t=from.map_or(1.,|(_,_,at)|flights::step(c,*at,0.42));
                    let photo=if let Some((_,r,_))=from {flights::blend(*r,photo,t)}else{photo};
                    if t>=1.{self.flights.still=None;}
                    self.flights.last=Some((photo_id.clone(),photo));
                    let painter = if t<1.{u.painter().clone()}else{u.painter_at(stage)};
                    if !quiet && !self.sample && self.orientation.turns==0 && !self.orientation.mirrored {
                        let uv=photo.size()*(size/photo.size()).min_elem()/size;
                        let crop=Rect::from_center_size(pos2(0.5,0.5),uv);
                        painter.add(egui::epaint::RectShape::filled(photo,14,Color32::WHITE)
                            .with_texture(texture,crop));
                    }else{self.orientation.draw(&painter,texture,photo);}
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
                                Stroke::new(2.5_f32, if self.frost{Color32::WHITE}else if self.aurora{Color32::from_rgb(176,174,255)}else{Color32::LIGHT_GREEN}),
                                StrokeKind::Inside,
                            );
                        }
                    }
                }
                if ready.is_none() {
                    if use_saved && self.images.failed(&path) {
                        self.show_original = true;
                        self.say("增强版暂时无法读取，已切回原图");
                        c.request_repaint();
                    } else if self.images.failed(&path) {
                        // A replaced original cannot be fetched with its old version token.
                        // Refresh only by explicit request and never discard a selection.
                        let can_refresh = !self.selecting && !self.sample && self.tour == 0
                            && self.mode != Assistant && self.busy.is_empty();
                        let card = Rect::from_center_size(r.center(), vec2(268., 96.));
                        let mut panel = u.new_child(UiBuilder::new().max_rect(card)
                            .layout(Layout::top_down(Align::Center)));
                        Frame::popup(panel.style()).corner_radius(14).inner_margin(12).show(&mut panel, |u| {
                            u.set_width(244.);
                            u.label("无法读取原图，请检查文件是否已更改或损坏");
                            u.add_space(5.);
                            u.horizontal(|u| {
                                if u.button("重试").clicked() { self.images.retry(); }
                                if can_refresh && u.button("返回并刷新图库").clicked() {
                                    self.leave_viewer();
                                    self.post("rescan", json!({}));
                                    c.request_repaint();
                                }
                            });
                        });
                    } else {
                        // Avoid flashing a message over the preview on every quick page turn.
                        let wait = Duration::from_millis(180)
                            .saturating_sub(self.images.requested_at.elapsed());
                        if quiet { /* no loading badge in photo-only mode */ } else if preview.is_some() && !wait.is_zero() {
                            c.request_repaint_after(wait);
                        } else {
                            let badge = Rect::from_center_size(
                                r.center_top() + vec2(0., if has_saved {76.} else {27.}),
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
                if !self.sample && alpha>0. {
                    u.multiply_opacity(alpha);
                    cinema_style(u);
                    controls(u, &mut next);

                    let readout=(shown_zoom-self.zoom).abs()>0.001 || c.data(|d|d.get_temp::<f64>(Id::new(("zoom readout",&photo_id))).is_some());
                    if has_saved && !strip && !readout {
                        let center=r.center_bottom()-vec2(0.,104.);
                        let versions=Rect::from_center_size(center,vec2(202.,46.));

                        u.interact(versions,Id::new("versions backdrop"),Sense::click());
                        for (dx,label,original) in [(-47., "增强版", false),(47., "原图", true)] {
                            let at=Rect::from_center_size(center+vec2(dx,0.),vec2(90.,36.));
                            let b=u.put(at, tool(u,label,15.,original==self.show_original))
                                .on_hover_text("仅本次查看 · 重新打开默认显示增强版");
                            self.mark(label,b.rect);
                            if b.clicked() && original!=self.show_original {
                                self.show_original=original;
                                self.images.clear_large();
                                self.images.retry();
                                c.request_repaint();
                            }
                        }
                    }
                    let film=film_available(self.filtered.len(),r.size(),can_enhance);
                    let film_width=if film {76.}else{0.};
                    let shift = if can_enhance { 51. } else { 0. };
                    let z = Rect::from_center_size(r.center_bottom() - vec2(shift-film_width*0.5, 43.), vec2(181., 44.));
                    let dock=Rect::from_center_size(z.center()+vec2(shift-film_width*0.5,0.),vec2(366.+shift*2.+film_width,54.));

                    u.interact(dock,Id::new("tools backdrop"),Sense::click());
                    crate::ui::reserve_notice_space(c,z.top());
                    if can_enhance {
                        let at = Rect::from_center_size(z.center() + vec2(224., 0.), vec2(96.,34.));
                        let button = u.put(at, Button::new(if has_saved {"增强管理"} else {"画质增强"})).on_hover_text("本机处理，原图保留");
                        self.mark("画质增强",button.rect);
                        if button.clicked() {
                            self.enhance = Some(enhance::Preview::new(
                                photo_id.clone(), preview_version.clone(), self.scenery_model,
                            ).with_dimensions(dimensions));
                            c.request_repaint();
                        }
                    }
                    self.mark("预览", z);
                    if film {
                        let key=Id::new("viewer filmstrip");
                        let shown=c.data(|d|d.get_temp::<bool>(key).unwrap_or(false));
                        let at=Rect::from_center_size(dock.left_center()+vec2(45.,0.),vec2(68.,36.));
                        if u.put(at,tool(u,"底片",15.,shown)).on_hover_text("拖动预览，松开切换").clicked(){
                            c.data_mut(|d|d.insert_temp(key,!shown));
                        }
                        if shown{
                                self.film_row(u,r,j,119.,false,&mut next);
                        }
                    }
                    // Discrete buttons leave the photograph visible in each gap.
                for (dx,label,help,active) in [
                    (-136., "旋转","顺时针旋转 90°，仅当前查看",self.orientation.turns!=0),
                    (136., "镜像","左右翻转，再点一次还原",self.orientation.mirrored),
                ] {
                    let at=Rect::from_center_size(z.center()+vec2(dx,0.),vec2(65.,34.));
                    let key=u.put(at,tool(u,label,15.,active)).on_hover_text(help);
                    self.mark(label,key.rect);
                    if key.clicked(){
                        if dx<0. {self.orientation.clockwise();}
                        else {self.orientation.mirrored=!self.orientation.mirrored;}
                        self.zoom=1.;self.pan=Vec2::ZERO;self.zoom_motion=None;
                        c.request_repaint();
                    }
                }
                    u.spacing_mut().button_padding = vec2(5., 4.);
                    let gauge=Rect::from_center_size(z.center()+vec2(0.,21.),vec2(73.,3.));
                    let track=u.interact(gauge.expand2(vec2(5.,5.)),Id::new("photo zoom track"),Sense::click_and_drag())
                        .on_hover_cursor(CursorIcon::ResizeHorizontal);
                    if track.is_pointer_button_down_on() || track.clicked() || track.dragged() || track.drag_stopped() {
                        if let Some(pos)=track.interact_pointer_pos() {
                            let (z,pan)=self.zoom_motion.take().map_or((self.zoom,self.pan),|m|m.visible);
                            self.zoom=track_zoom(gauge,pos.x);
                            self.pan=pan*(self.zoom/z);
                            shown_zoom=self.zoom;
                            c.request_repaint();
                        }
                    }
                    let zoom=shown_zoom.log2();
                    u.painter().rect_filled(gauge,1,u.visuals().text_color().gamma_multiply(0.23));
                    u.painter().circle_filled(gauge.left_center()+vec2((zoom+2.)*gauge.width()/5.,0.),3.5,accent(u));
                    let zoom_active=(zoom-self.zoom.log2()).abs()>0.005;
                    let fade=motion::linger(c,Id::new(("zoom readout",&photo_id)),zoom_active,0.64);
                    if fade>0. && !strip {
                        let at=dock.center()-vec2(0.,59.+5.*fade);
                        crate::ui::reserve_notice_space(c,at.y-17.);
                        let p=u.painter();
                        let ink=accent(u);
                        motion::plate(p,Rect::from_center_size(at,vec2(246.,42.)),u.visuals().window_fill,ink.gamma_multiply(0.24),20,fade);
                        let shown=zoom.exp2();
                        let x=if shown<2.{(shown-1.)*2.}else{shown};
                        let active=at+vec2((x.clamp(0.,3.)-1.5)*59.,0.);
                        p.rect_filled(Rect::from_center_size(active,vec2(57.,32.)),15,ink.gamma_multiply(0.22*fade));
                        for (i,v) in [100,150,200,300].into_iter().enumerate(){
                            let loc=at+vec2((i as f32-1.5)*59.,0.);
                            p.text(loc,Align2::CENTER_CENTER,format!("{v}%"),FontId::proportional(14.),u.visuals().text_color().gamma_multiply(fade));
                        }
                    }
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
                                (self.zoom,self.pan)=zoom_step((self.zoom,self.pan),self.zoom_motion.as_ref(),factor,Vec2::ZERO);
                            }
                            c.request_repaint();
                        }
                    }
                }
            });
        c.data_mut(|d|d.insert_temp(click_id,clicks));
        if let (Some(panel),Some(ticket))=(self.enhance.as_mut(),self.images.enhanced.get(&photo_id)) {
            let before=self.show_original;
            if panel.manage(c,ticket,&mut self.show_original,!self.busy.is_empty()) {
                self.enhance=None;
                if before!=self.show_original {
                    self.images.clear_large();
                    self.images.retry();
                }
                c.request_repaint();
            } else if let Some(cmd)=panel.command.take() {
                self.post("scenery-change",cmd);
            }
            return;
        }
        if let Some(i) = next {
            let restore_details=self.details;
            self.open(i, true);
            self.details=restore_details;
            if quiet && self.view.is_some_and(|j|!self.photos[self.filtered[j]].video){self.clean_view=true;}
        }
    }
}

#[derive(Default, Clone, Copy)]
struct PhotoClicks {
    faded: bool,
    wake_only: bool,
    before_first: bool,
}
impl PhotoClicks {
    fn release(&mut self, hidden:bool, double:bool)->bool {
        // Restore the mode from before the first release when the gesture becomes a zoom.
        if double { return self.before_first; }
        self.before_first=hidden;
        !hidden && !self.wake_only
    }
}
fn photo_stage(area:Rect,film:bool,saved:bool,clean:bool)->Rect{
    if clean{return area;}
    let side=if area.width()<710.{52.}else{68.};
    let bottom:f32=if film{165.}else if saved{135.}else{78.};
    Rect::from_min_max(area.min+vec2(side,5.),area.max-vec2(side,bottom.min(area.height()*0.44)))
}
fn film_available(total:usize,size:Vec2,enhance:bool)->bool{
    total>1 && size.y>270. && size.x>=if enhance {562.}else{466.}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn primary_click_toggles_and_zoom_keeps_the_starting_mode() {
        for start in [false,true] {
            let mut state=PhotoClicks::default();
            let single=state.release(start,false);
            assert_ne!(single,start);
            assert_eq!(state.release(single,true),start);
            assert_eq!(state.release(single,false),start);
        }
        let mut idle=PhotoClicks{wake_only:true,..Default::default()};
        assert!(!idle.release(false,false));
        assert!(!idle.release(false,true));
    }
    #[test]
    fn strip_fits_with_details_at_minimum_window_size() {
        assert!(film_available(10,vec2(890.-316.,490.),true));
        assert!(!film_available(1,vec2(890.,490.),false));
        assert!(!film_available(10,vec2(460.,490.),false));
        assert!(!film_available(10,vec2(890.,240.),true));
    }
    #[test]
    fn photo_and_next_button_stay_left_of_info_window() {
        for width in [890_f32,1150.,1536.,1920.] {
            let available=width-(width*0.285).clamp(316.,370.);
            let area=Rect::from_min_size(pos2(0.,60.),vec2(available,490.));
            for film in [false,true]{
                let stage=photo_stage(area,film,true,false);
                let arrow=area.right()-if available<710.{24.}else{34.};
                assert!(stage.right()<=arrow-20. && arrow+20.<available);
                assert_eq!(stage.center().x,available*0.5);
                assert!(stage.is_positive());
            }
        }
    }
    #[test]
    fn native_video_stays_inside_the_viewport_with_details_open() {
        for (width, rail) in [(890., 316.), (1150., 328.), (1536., 370.)] {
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

// Without restoring first, a maximized Windows client keeps the work-area
// height after its borderless window expands to the entire monitor.
pub(super) fn set_movie_fullscreen(c:&Context, enter:bool) {
    let key=Id::new("movie restore maximized");
    if enter {
        let maximized=c.input(|i|i.viewport().maximized.unwrap_or(false));
        c.data_mut(|d|d.insert_temp(key,maximized));
        if maximized { c.send_viewport_cmd(ViewportCommand::Maximized(false)); }
        c.send_viewport_cmd(ViewportCommand::Fullscreen(true));
    } else {
        c.send_viewport_cmd(ViewportCommand::Fullscreen(false));
        if c.data_mut(|d|d.remove_temp::<bool>(key)).unwrap_or(false) {
            c.send_viewport_cmd(ViewportCommand::Maximized(true));
        }
    }
}

pub(super) fn clock(t: f64) -> String {
    let seconds = t.max(0.) as u64;
    if seconds>=3600 {
        format!("{}:{:02}:{:02}",seconds/3600,seconds/60%60,seconds%60)
    } else {
        format!("{:02}:{:02}", seconds / 60, seconds % 60)
    }
}

// Match app.py movie_length (round to even, minimum one second). Show elapsed
// whole seconds while playing, and the same stamp as the duration at EOF.
fn playback_seconds(position:f64,length:f64)->(f64,f64) {
    if length<=0. {return (0.,0.);}
    let total=length.round_ties_even().max(1.);
    (if position>=length {total} else {position.floor().clamp(0.,total)},total)
}
#[test]
fn playback_clock_matches_index_and_reaches_the_endpoint() {
    for (length,label) in [(0.,"00:00"),(0.28,"00:01"),(5.5,"00:06"),(5.99,"00:06"),(6.5,"00:06"),(3599.95,"1:00:00")]{
        let (end,total)=playback_seconds(length,length);
        assert_eq!(clock(end),label);
        assert_eq!(clock(total),label);
    }
    assert_eq!(playback_seconds(2.8,5.97),(2.,6.));
}

impl App {
    fn toggle_movie_fullscreen(&mut self, c: &Context) {
        self.movie_full = !self.movie_full;
        self.details = false;
        set_movie_fullscreen(c,self.movie_full);
        c.request_repaint();
    }
    fn film_row(&mut self,u:&mut Ui,r:Rect,j:usize,offset:f32,video:bool,next:&mut Option<usize>){
        let c=u.ctx().clone();
        let key=Id::new("viewer filmstrip");
                        let count=self.filtered.len().min(9).min(((r.width()-36.)/64.) as usize);
                            let begin=j.saturating_sub(count/2).min(self.filtered.len()-count);
                            let stripe=Rect::from_center_size(r.center_bottom()-vec2(0.,offset),vec2(count as f32*64.,54.));
                            crate::ui::reserve_notice_space(&c,stripe.top()-5.);
                            let handle=u.interact(stripe.expand2(vec2(5.,9.)),key,Sense::click_and_drag());
                            let pos=handle.interact_pointer_pos().or_else(||handle.hover_pos());
                            let pointer=pos.map(|p|((p.x-stripe.left())/64.-0.5).clamp(0.,(count-1) as f32));
                            let hot=pointer.map(|x|x.round() as usize);
                            let t=motion::value(&c,key.with("lift"),hot.is_some() as u8 as f32,0.155);

                            for k in 0..count{
                                let id=&self.photos[self.filtered[begin+k]].id;
                                let center=stripe.left_center()+vec2(32.+k as f32*64.,0.);
                                let tile=Rect::from_center_size(center,Vec2::splat(51.));
                                crate::ui::thumb(u,&mut self.images,id,tile,None);
                            video_badge(u,&self.photos[self.filtered[begin+k]],tile);
                            }
                        if let Some(k)=hot.filter(|_|!video) {
                            let id=&self.photos[self.filtered[begin+k]].id;
                            let center=stripe.left_center()+vec2(32.+pointer.unwrap_or(k as f32)*64.,-107.*t);
                            let big=Rect::from_center_size(center,Vec2::splat(51.+61.*t));
                            crate::ui::reserve_notice_space(&c,big.top()-5.);
                            surface(u,big.expand(3.),15);
                            crate::ui::thumb(u,&mut self.images,id,big,None);
                            video_badge(u,&self.photos[self.filtered[begin+k]],big);
                        }
                        let slot=pointer.unwrap_or((j-begin) as f32);
                            if let Some(k)=hot.filter(|_|!video) {
                                let loc=stripe.left_center()+vec2(32.+slot*64.,if video{0.}else{-(177.*t).min(stripe.center().y-r.top()-14.)});
                                u.painter().rect_filled(Rect::from_center_size(loc,vec2(75.,21.)),10,Color32::from_black_alpha(170));
                                u.painter().text(loc,Align2::CENTER_CENTER,format!("{} / {}",begin+k+1,self.filtered.len()),FontId::proportional(12.),Color32::WHITE);
                            }
                            let frame=Rect::from_center_size(stripe.left_center()+vec2(32.+slot*64.,0.),Vec2::splat(56.));
                            u.painter().rect_stroke(frame,13,Stroke::new(1.8_f32,accent(u)),StrokeKind::Outside);
                            if handle.clicked()||handle.drag_stopped(){if let Some(k)=hot {*next=Some(begin+k);}}

    }
    fn movie_controls(&mut self, c: &Context, bar: Color32, alpha:f32) {
        let Some(session) = &self.movie else { return };
        let (save,expand)=controls(c,bar,session,&mut self.movie_volume,self.movie_full,alpha,self.filtered.len()>1);
        if save {self.save_settings();}
        if expand {self.toggle_movie_fullscreen(c);}
    }
}
pub(super) fn cancel_button(u: &mut Ui, r: Rect) -> bool {
    let at = r.center();
    u.painter().text(
        at - vec2(0., 26.),
        Align2::CENTER_CENTER,
        "正在准备兼容播放…",
        FontId::proportional(16.),
        u.visuals().text_color(),
    );
    u.put(
        Rect::from_center_size(at + vec2(0., 24.), vec2(112., 36.)),
        Button::new("取消转换"),
    )
    .clicked()
}
pub(super) fn controls(
    c: &Context,
    bar: Color32,
    session: &native_video::Session,
    volume: &mut f32,
    full: bool,
    alpha:f32,
    allow_film:bool,
) -> (bool, bool) {
    use crate::native_video::Command::*;
    let st=session.state;
    let mut expand=false;
    let mut save=false;
    let controls=TopBottomPanel::bottom("movie_controls").exact_height(74.)
        .frame(Frame::new().fill(bar)).show_separator_line(false).show(c,|u|{
            if alpha<=0.{return;}
            u.multiply_opacity(alpha);
            cinema_style(u);
            let outer=u.max_rect();
            let rect=Rect::from_center_size(outer.center(),vec2((outer.width()-30.).min(800.),50.));
            if full {surface(u,rect,25);}
            let mut row=u.new_child(UiBuilder::new().max_rect(rect.shrink2(vec2(13.,4.))).layout(Layout::left_to_right(Align::Center)));
            let u=&mut row;
            u.spacing_mut().item_spacing=vec2(7.,0.);
            u.spacing_mut().button_padding=vec2(7.,6.);
            if allow_film && !full {
                let key=Id::new("viewer filmstrip");
                let shown=c.data(|d|d.get_temp::<bool>(key).unwrap_or(false));
                if u.add_sized([55.,34.],tool(u,"底片",14.,shown)).clicked(){
                    c.data_mut(|d|d.insert_temp(key,!shown));
                }
            }
            let width=u.available_width();
            let large=width>=590.;
            let wide=width>=430.;
            let color=accent(u);
            u.visuals_mut().selection.bg_fill=color;
            if st.length==0.{u.disable();}
            let mut t=st.position;
            if motion::play_icon(u,st.playing,(t/st.length.max(0.001)) as f32){session.send(Toggle);}
            let (elapsed,total)=playback_seconds(t,st.length);
            if wide {u.label(clock(elapsed));}
            u.spacing_mut().slider_width=(width-if large{412.}else if wide{302.}else{205.}).max(40.);
            let seek=u.add(Slider::new(&mut t,0.0..=st.length.max(0.001)).show_value(false).trailing_fill(true)).on_hover_text("调整播放进度");
            if seek.changed(){session.send(Seek(t));}
            u.label(clock(total));
            u.with_layout(Layout::right_to_left(Align::Center),|u|{
                let expand_label=if full{"退出全屏"}else{"全屏"};
                expand=crate::icons::button(u,expand_label,expand_label,vec2(36.,34.),20.,u.visuals().text_color()).clicked();
                if large{
                    u.spacing_mut().slider_width=80.;
                    let resp=u.add(Slider::new(volume,0.0..=1.0).show_value(false).trailing_fill(true)).on_hover_text("音量");
                    save=resp.drag_stopped() || resp.changed()&&!resp.dragged();
                    if resp.changed(){session.send(Volume(*volume));}
                }
                if crate::icons::button(u,if st.muted{"静音"}else{"音量"},if st.muted{"开启声音"}else{"静音"},vec2(36.,34.),20.,u.visuals().text_color()).clicked(){session.send(Mute(!st.muted));}
                if u.button(format!("{}×",if st.length==0.{1.}else{st.rate})).on_hover_text("切换倍速").clicked(){
                    let rates=[1.,1.25,1.5,2.,0.5,0.75];
                    let i=rates.iter().position(|v|(*v-st.rate).abs()<0.01).unwrap_or(0);
                    session.send(Rate(rates[(i+1)%rates.len()]));
                }
            });
        });
    crate::ui::reserve_notice_space(c,controls.response.rect.top());
    (save,expand)
}
pub(super) fn cinema_style(u:&mut Ui) {
    let glass=frost::active(u);
    let tint=accent(u);
    let v=u.visuals_mut();
    let dark=v.dark_mode;
    v.popup_shadow=Shadow::NONE;
    v.window_shadow=Shadow::NONE;
    v.window_fill=v.window_fill.to_opaque().gamma_multiply(if glass{0.90}else{0.97});
    v.selection.bg_fill=tint.gamma_multiply(if dark {0.17}else{0.12});
    for (widget,alpha) in [(&mut v.widgets.inactive,0.),(&mut v.widgets.hovered,0.12),
            (&mut v.widgets.open,0.16),(&mut v.widgets.active,0.19)]{
        widget.weak_bg_fill=tint.gamma_multiply(alpha);
        widget.bg_stroke=Stroke::NONE;
        widget.expansion=0.;
        widget.corner_radius=13.into();
    }
    u.spacing_mut().button_padding=vec2(7.,5.);
}
fn rim(u:&Ui)->Stroke {
    Stroke::new(1_f32,u.visuals().text_color().gamma_multiply(0.12))
}
pub(super) fn surface(u:&Ui,r:Rect,radius:u8){
    u.painter().rect(r,radius,u.visuals().window_fill,rim(u),StrokeKind::Inside);
}
pub(super) fn tool(u:&Ui,label:&str,size:f32,active:bool)->Button<'static>{
    let ink=if active{accent(u)}else{u.visuals().text_color()};
    let button=Button::new(RichText::new(label.to_owned()).size(size).color(ink)).corner_radius(14);
    if active{button.fill(u.visuals().selection.bg_fill).stroke(Stroke::NONE)}else{button}
}
fn row_action(u:&mut Ui,icon:&str,label:&str,width:f32,danger:bool)->Response{
    let (r,resp)=u.allocate_exact_size(vec2(width,40.),Sense::click());
    let ink=if danger{crate::panels::warning_color(u)}else{u.visuals().text_color()};
    let fg=if danger{ink}else{accent(u)};
    let bg=if resp.is_pointer_button_down_on(){0.17}else if resp.hovered()||resp.has_focus(){0.105}else{0.};
    if bg>0.{u.painter().rect_filled(r,11,fg.gamma_multiply(bg));}
    crate::icons::draw(u.painter(),r.left_center()+vec2(17.,0.),18.,fg,icon);
    u.painter().text(r.left_center()+vec2(34.,0.),Align2::LEFT_CENTER,label,FontId::proportional(14.),ink);
    resp.widget_info(||WidgetInfo::labeled(WidgetType::Button,u.is_enabled(),label));
    resp
}
fn video_badge(u:&Ui,photo:&Photo,tile:Rect){
    if !photo.video{return;}
    let stamp=if tile.width()>90. && photo.secs>0{clock(photo.secs as f64)}else{String::new()};
    let w=if stamp.is_empty(){19.}else{64.};
    let rect=Rect::from_min_size(tile.right_bottom()-vec2(w+3.,20.),vec2(w,17.));
    let p=u.painter();
    p.rect_filled(rect,8,Color32::from_black_alpha(202));
    let a=rect.left_center()+vec2(9.,0.);
    p.add(Shape::convex_polygon(vec![a+vec2(-2.5,-4.),a+vec2(4.,0.),a+vec2(-2.5,4.)],Color32::WHITE,Stroke::NONE));
    if !stamp.is_empty(){p.text(rect.right_center()-vec2(6.,0.),Align2::RIGHT_CENTER,stamp,FontId::proportional(11.),Color32::WHITE);}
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

fn track_zoom(gauge:Rect,x:f32)->f32 {
    let power=emath::remap_clamp(x,gauge.x_range(),-2.0..=3.0);
    if power.abs()<0.06 {1.} else {power.exp2()}
}
type Pose=(f32,Vec2);
fn zoom_step(goal:Pose,motion:Option<&ZoomMotion>,factor:f32,pivot:Vec2)->Pose {
    let visible=motion.map(|m|m.visible).unwrap_or(goal);
    // Discard pending steps only if the new target would still travel in the old direction.
    let (z,pan)=if (goal.0*factor-visible.0)*(factor-1.)<0. {visible}else{goal};
    let to=(z*factor).clamp(0.25,8.);
    (to,pivot-(pivot-pan)*(to/z))
}
#[test]
fn queued_zoom_does_not_run_backwards() {
    let m=ZoomMotion::new((1.1,vec2(10.,-5.)),0.);
    assert!(zoom_step((2.,Vec2::ZERO),Some(&m),0.8,Vec2::ZERO).0<1.1);
    assert!(zoom_step((0.5,Vec2::ZERO),Some(&m),1.25,Vec2::ZERO).0>1.1);
    let limit=(8.,vec2(460.,54.));
    assert_eq!(zoom_step(limit,None,1.25,Vec2::ZERO),limit);
}
pub(super) struct ZoomMotion {
    start:Pose, visible:Pose, target:Pose, since:f64,
}
impl ZoomMotion {
    fn new(p:Pose,now:f64)->Self { Self{start:p,visible:p,target:p,since:now} }
    fn advance(&mut self,p:Pose,now:f64)->Pose {
        // Rebase scale and translation on the same frame, even on rapid reversals.
        if self.target!=p {
            self.start=self.visible;
            self.target=p;
            self.since=now;
        }
        let t=((now-self.since)/0.155).clamp(0.,1.) as f32;
        let k=1.-(1.-t).powi(3);
        self.visible=if t>=1. || self.start==p {p} else {
            (self.start.0+(p.0-self.start.0)*k,self.start.1+(p.1-self.start.1)*k)
        };
        self.visible
    }
}
#[test]
fn zoom_reverses_without_jump_or_overshoot(){
    let pivot=vec2(140.,-72.);
    let origin=(1.,Vec2::ZERO);
    let mut motion=ZoomMotion::new(origin,0.);
    let target=(2.,-pivot);
    motion.advance(target,0.);
    let last=motion.advance(target,0.06);
    assert_eq!(motion.advance(origin,0.08),last);
    let mut z=last.0;
    for i in 1..=18 {
        let (scale,pan)=motion.advance(origin,0.08+i as f64*0.01);
        assert!(scale<=z && scale>=1. && (pan+pivot*scale-pivot).length()<0.001);
        z=scale;
    }
    assert_eq!(motion.visible,origin);
}
