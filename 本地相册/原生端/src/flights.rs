//! Transient geometry is keyed by media ID, never by a stale grid index.
use super::*;
#[derive(Default)]
pub(super) struct Flights {
    pub collages:HashMap<String,[String;4]>,
    pub covers:HashMap<String,String>,
    pub bounds: Option<Rect>,
    pub tiles:HashMap<String,Rect>,
    pub previous:HashMap<String,Rect>,
    pub move_at:Option<Instant>,
    pub book:Option<(String,Rect,f32,Instant,bool)>,
    pub still:Option<(String,Rect,Instant)>,
    pub last:Option<(String,Rect)>,
    pub lift:Option<(String,Pos2,bool)>,
    pub cancelled_hold:bool,
    // A long drag can scroll every selected tile out of the virtual grid.
    // Keep at most four source rectangles, never textures or extra copies of the images.
    pub(super) stack:Vec<(String,Rect)>,
    pub swap:Option<(Instant,Vec<CoverMove>)>,
}
pub fn step(c:&Context,at:Instant,duration:f32)->f32{
    if !motion::enabled(){return 1.;}
    let t=(at.elapsed().as_secs_f32()/duration).min(1.);
    if t<1.{c.request_repaint();}
    t*t*(3.-2.*t)
}
pub fn blend(a:Rect,b:Rect,t:f32)->Rect{
    Rect::from_min_max(a.min.lerp(b.min,t),a.max.lerp(b.max,t))
}
// Fold the visible viewport into a single card with a uniform scale.
pub fn folded(cover:Rect,viewport:Rect,tile:Rect)->Rect{
    let k=(cover.size()/viewport.size().max(Vec2::splat(1.))).min_elem().min(1.);
    Rect::from_center_size(cover.center()+(tile.center()-viewport.center())*k,tile.size()*k)
}
pub fn cell(r:Rect,i:usize)->Rect{
    let size=(r.size()-Vec2::splat(3.))*0.5;
    Rect::from_min_size(r.min+(size+Vec2::splat(3.))*vec2((i%2) as f32,(i/2) as f32),size)
}
// Measure speed from displayed grid travel, independent of wheel direction.
// A single notch or a layout jump must not collapse the header.
#[derive(Default)]
pub(super) struct ScrollPace {
    last: Option<f64>,
    travel: f32,
    until: f64,
}
impl ScrollPace {
    pub fn sample(&mut self, now:f64, dy:f32) {
        if dy.abs()<0.1 {return;}
        let dt=now-self.last.replace(now).unwrap_or(now-1.);
        if dt<0. || dt>0.17 {self.travel=0.;}
        self.travel=self.travel*(-10.*dt as f32).exp()+dy.abs().min(62.);
        let limit=if now<self.until {42.}else{78.};
        if self.travel>=limit {self.until=now+0.42;}
    }
    pub fn compact(&self,now:f64)->bool {now<self.until}
    pub fn remaining(&self,now:f64)->Duration {Duration::from_secs_f64((self.until-now).max(0.))}
}
// The outer two points are painted outside the image. Allow for them, the
// anti-aliased edge and breathing room on each side of the actual viewport.
fn peek_target(src:Rect, viewport:Rect)->Rect {
    let short=viewport.size().min_elem();
    let inset=(short*0.08).clamp(3.,14.);
    let side=(src.width()*1.95).clamp(206.,410.).min(short-2.*inset);
    let center=viewport.shrink(inset+side*0.5).clamp(src.center());
    Rect::from_center_size(center,Vec2::splat(side))
}
// Ramp the speed near an edge. A stationary hold, a move over the
// sidebar, and a stalled frame must never start a jump through the grid.
fn edge_delta(view:Rect, start:Pos2, pos:Pos2, dt:f32)->f32 {
    if view.height()<80. || pos.x<view.left() || pos.x>view.right() || start.distance(pos)<8. {return 0.;}
    let band=(view.height()*0.15).min(88.);
    let pressure=((pos.y-view.bottom()+band)/band).clamp(0.,1.)
        - ((view.top()+band-pos.y)/band).clamp(0.,1.);
    880.*pressure*pressure.abs()*dt.clamp(0.,0.04)
}

#[test]
fn stack_scroll_is_bounded_reversible_and_requires_motion(){
    let view=Rect::from_min_max(pos2(200.,90.),pos2(900.,690.));
    let mid=view.center();
    let low=view.center_bottom();
    let high=view.center_top();
    assert_eq!(edge_delta(view,low,low,0.02),0.);
    assert_eq!(edge_delta(view,low,mid,0.02),0.);
    assert_eq!(edge_delta(view,mid,pos2(150.,690.),0.02),0.);
    let dy=edge_delta(view,mid,low,0.02);
    assert!(dy>0. && edge_delta(view,mid,low-vec2(0.,40.),0.02)<dy);
    assert_eq!(edge_delta(view,mid,high,0.02),-dy);
    assert_eq!(edge_delta(view,mid,low,1.),2.*dy);
}
impl Flights {
    pub fn edge_scroll(&self,u:&Ui,view:Rect,top:f32,max:f32)->Option<f32>{
        if !matches!(self.lift,Some((_,_,true))) {return None;}
        let delta=u.input(|i|{
            if !i.pointer.primary_down() || !i.focused {return None;}
            Some(edge_delta(view,i.pointer.press_origin()?,i.pointer.interact_pos()?,i.stable_dt))
        })?;
        let next=(top+delta).clamp(0.,max.max(0.));
        if (top-next).abs()<0.01 {return None;}
        u.ctx().request_repaint();
        Some(next)
    }
    pub fn grid(&mut self,c:&Context){
        self.tiles.clear();
        if self.lift.is_none() {self.stack.clear();}
        if self.move_at.is_some_and(|t|step(c,t,0.42)>=1.){self.previous.clear();self.move_at=None;}
        if self.still.as_ref().is_some_and(|(_,_,t)|step(c,*t,0.42)>=1.){self.still=None;}
    }
    pub fn tile(&mut self,c:&Context,id:&str,r:Rect)->Rect{
        self.tiles.insert(id.into(),r);
        if let Some((key,start,t))=&self.still{
            if key==id{return blend(*start,r,step(c,*t,0.42));}
        }
        if let Some(t)=self.move_at{
            let start=self.previous.get(id).copied().unwrap_or_else(||Rect::from_center_size(r.center(),r.size()*0.55));
            return blend(start,r,step(c,t,0.42));
        }
        r
    }
    pub fn lifted(&mut self,u:&mut Ui,images:&mut Images,selected:&HashSet<String>,enabled:bool,viewport:Rect,scroll:f32){
        if !enabled {self.lift=None;return;}
        let Some((key,pos,group))=&mut self.lift else{return};
        let (down,pointer)=u.input(|i|(i.pointer.primary_down(),i.pointer.interact_pos()));
        if *group && down {
            if let Some(at)=pointer {*pos=at;}
        }
        let (key,pos,group)=(key.clone(),*pos,*group);
        let id=Id::new(("held pictures",&key));
        let k=motion::value(u.ctx(),id,down as u8 as f32,if group{0.35}else{0.27});
        if !down && k==0.{self.lift=None;return;}
        if self.stack.first().is_none_or(|(id,_)|*id!=key){
            let Some(&src)=self.tiles.get(&key) else{self.lift=None;return};
            self.stack.clear();
            let offset=vec2(0.,scroll);
            self.stack.push((key.clone(),src.translate(offset)));
            if group {
                let mut others:Vec<_>=self.tiles.iter().filter(|(id,_)|**id!=key && selected.contains(*id)).collect();
                others.sort_by_key(|(_,rect)|rect.center().distance_sq(src.center()) as i64);
                self.stack.extend(others.into_iter().take(3).map(|(id,rect)|(id.clone(),rect.translate(offset))));
            }
        }
        let src=self.stack[0].1.translate(vec2(0.,-scroll));
        let clip=u.clip_rect().intersect(self.bounds.unwrap_or(u.clip_rect()));
        let clip=if group{clip}else{clip.intersect(viewport)};
        if clip.width()<8. || clip.height()<8.{self.lift=None;return;}
        let destination=if group {
            let side=106_f32.min(clip.size().min_elem()*0.52);
            // Leave room for the angled cards, count badge and fingertip.
            let bounds=clip.shrink(side*0.5);
            let room=Rect::from_min_max(bounds.min+vec2(8.,12.),bounds.max-vec2(35.,26.));
            let center=if room.is_positive(){room.clamp(pos-vec2(0.,36.))}else{clip.center()};
            Rect::from_center_size(center,Vec2::splat(side))
        }else{peek_target(src,clip)};
        let mut pane=u.new_child(UiBuilder::new().layer_id(LayerId::new(Order::Foreground,id)).max_rect(clip));
        pane.set_clip_rect(clip);
        // Only the lifted card is bounded by the grid. A local scrim would
        // leave a hard seam at the date row, sidebar and bottom controls.
        let window = u.ctx().screen_rect();
        let dim = if group { 30. } else { 67. };
        u.ctx().layer_painter(pane.layer_id()).rect_filled(window, 0, Color32::from_black_alpha((k*dim) as u8));
        for (i,(key,origin)) in self.stack.iter().enumerate().rev(){
            let target=destination.translate(vec2(i as f32*8.,i as f32*5.));
            let mut from=origin.translate(vec2(0.,-scroll));
            // Return off-screen cards just past the edge instead of flying through many pages.
            if !down {
                let y=from.center().y.clamp(clip.top()-from.height(),clip.bottom()+from.height());
                from=from.translate(vec2(0.,y-from.center().y));
            }
            let tile=blend(from,target,k);
            if !group {pane.painter().rect_filled(tile.expand(k*2.),14,ui::accent(u));}
            if group && !images.masked(key) {
                if let Some((tex,dim))=images.image(images.resource("/thumb/",key)){
                    let uv=Rect::from_center_size(pos2(0.5,0.5),tile.size()/dim/(tile.size()/dim).max_elem());
                    let rot=emath::Rot2::from_angle(k*[-0.055,0.08,-0.12,0.14][i]);
                    work::print_shape(pane.painter(),tile.expand(k*2.),13.,rot,Color32::WHITE,None);
                    work::print_shape(pane.painter(),tile,12.,rot,Color32::WHITE,Some((tex,uv)));
                }else{ui::thumb(&pane,images,key,tile,None);}
            }else{ui::thumb(&pane,images,key,tile,None);}
            if group && i==0 && k>0.45{
                let badge=tile.right_top()+vec2(-8.,9.);
                pane.painter().circle_filled(badge,18.,Color32::from_gray(35));
                pane.painter().text(badge,Align2::CENTER_CENTER,selected.len(),FontId::proportional(14.),Color32::WHITE);
            }
        }
    }
}
#[derive(Clone,Copy)]
enum CoverPoint { Slot(usize), Thumb(usize), Floating(Rect) }
pub(super) struct CoverMove { key:String, from:CoverPoint, to:CoverPoint }
impl Dialog {
    fn clear_slot(&mut self,i:usize)->Option<String>{
        if self.option!=2{return None;}
        let slot=self.cover_picks.get_mut(i)?;
        self.cover_slot=Some(i);
        if slot.is_empty(){None}else{Some(std::mem::take(slot))}
    }
    fn exchange_slots(&mut self,from:usize,to:usize)->bool{
        if self.option!=2 || from==to || from>=4 || to>=4 || self.cover_picks.len()!=4 ||
            self.cover_picks[from].is_empty(){return false;}
        self.cover_picks.swap(from,to);
        self.cover_slot=if self.cover_picks[from].is_empty(){Some(from)}
            else{self.cover_picks.iter().position(String::is_empty)};
        true
    }
    fn cover_ready(&self)->bool{
        match self.option{
            0=>true,
            1=>self.cover_picks.len()==1 && self.ids.contains(&self.cover_picks[0]),
            2=>self.cover_picks.len()==4 && self.cover_picks.iter().enumerate().all(|(i,k)|
                !k.is_empty() && self.ids.contains(k) && !self.cover_picks[..i].contains(k)),
            _=>false
        }
    }
    fn choose_cover(&mut self,id:String)->Option<(String,usize)>{
        if self.option==0 {self.option=1;self.cover_picks.clear();}
        let slots=&mut self.cover_picks;
        if self.option==1{slots.resize(1,String::new());}
        if self.option==2{
            slots.resize(4,String::new());
            if let Some(i)=slots.iter().position(|k|*k==id){
                slots[i].clear();
                self.cover_slot=Some(i);
                return None;
            }
        }
        let i=self.cover_slot.take().or_else(||slots.iter().position(String::is_empty)).unwrap_or(0);
        let old=std::mem::replace(&mut slots[i],id);
        if self.option==2{self.cover_slot=slots.iter().position(String::is_empty).or(Some((i+1)%4));}
        Some((old,i))
    }
}
impl App {
    pub fn collage(&self,name:&str)->Option<&[String;4]>{
        self.flights.collages.get(name).filter(|ids|ids.iter().all(|id|
            self.index.get(id).is_some_and(|&i|self.photos[i].in_album(name))))
    }
    pub fn cover_sheet(&mut self,u:&mut Ui)->bool{
        let album=self.dialog.text.clone();
        let width=u.available_width();
        let screen=u.ctx().screen_rect().height();
        let mut close=false;
        let mut apply=false;
        u.horizontal(|u|{
            u.heading("更换封面");
            u.with_layout(Layout::right_to_left(Align::Center),|u|{
                apply=u.add_enabled(self.dialog.cover_ready(),Button::new("完成")).clicked();
                close=u.button("取消").clicked();
            });
        });
        if close{return true;}
        if apply{
            self.flights.covers.remove(&album);
            self.flights.collages.remove(&album);
            match self.dialog.option{
                1=>{self.flights.covers.insert(album,self.dialog.cover_picks[0].clone());}
                2=>{self.flights.collages.insert(album,self.dialog.cover_picks.clone().try_into().unwrap());}
                _=>{}
            }
            self.save_settings();
            return true;
        }
        let modes=&["自动","单张","四张拼图"][..if self.dialog.ids.len()>=4{3}else{2}];
        if let Some(i)=ui::segments(u,modes,self.dialog.option).filter(|i|*i!=self.dialog.option){
            self.flights.swap=None;
            self.dialog.option=i;
            self.dialog.cover_slot=None;
            self.dialog.cover_picks=match i{
                1=>vec![self.flights.covers.get(&album).or(self.dialog.ids.first()).cloned().unwrap_or_default()],
                2=>self.collage(&album).map(|x|x.to_vec()).unwrap_or_else(||vec![String::new();4]),
                _=>vec![]
            };
        }
        let auto=self.dialog.option==0;
        let four=self.dialog.option==2 || auto&&self.dialog.ids.len()>=4;
        let side=(screen*0.34).min(width*0.65).clamp(78.,250.);
        let (area,_)=u.allocate_exact_size(vec2(width,side),Sense::hover());
        let hero=Rect::from_center_size(area.center(),Vec2::splat(side));
        let cell=|i|if four{cell(hero,i)}else{hero};
        use CoverPoint::*;
        let mut moves=Vec::new();
        let mut drag=None;
        let mut over=None;
        let mut toggle=None;
        if !auto && four {
            for i in 0..4 {
                let r=cell(i);
                let full=!self.dialog.cover_picks[i].is_empty();
                let id=u.id().with(("cover slot",i));
                let b=u.interact(r,id,if full{Sense::click_and_drag()}else{Sense::click()});
                if b.hovered(){over=Some(i);}
                if b.clicked(){toggle=Some(i);}
                if full && (b.dragged()||b.drag_stopped()){
                    let (pos,origin,released)=u.input(|s|(s.pointer.interact_pos(),s.pointer.press_origin(),s.focused&&s.pointer.primary_released()));
                    if let Some(pos)=pos {
                        if b.drag_started() {
                            u.data_mut(|d|d.insert_temp(id.with("offset"),r.center()-origin.unwrap_or(r.center())));
                            self.flights.swap=None;
                        }
                        let offset=u.data(|d|d.get_temp::<Vec2>(id.with("offset"))).unwrap_or_default();
                        let floating=Rect::from_center_size(pos+offset,r.size()*0.94);
                        let target=(0..4).find(|&j|cell(j).contains(pos));
                        if b.drag_stopped(){
                            let dest=target.filter(|_|released).unwrap_or(i);
                            if self.dialog.exchange_slots(i,dest) && !self.dialog.cover_picks[i].is_empty(){
                                moves.push(CoverMove{key:self.dialog.cover_picks[i].clone(),from:Slot(dest),to:Slot(i)});
                            }
                            moves.push(CoverMove{key:self.dialog.cover_picks[dest].clone(),from:Floating(floating),to:Slot(dest)});
                        }else{
                            drag=Some((i,floating,target));
                            u.ctx().set_cursor_icon(CursorIcon::Grabbing);
                        }
                    }
                }else if b.hovered() && drag.is_none(){
                    b.on_hover_cursor(if full{CursorIcon::Grab}else{CursorIcon::PointingHand});
                }
            }
            if let Some(i)=toggle{
                if let Some(key)=self.dialog.clear_slot(i){
                    if let Some(j)=self.dialog.ids.iter().position(|x|x==&key){
                        moves.push(CoverMove{key,from:Slot(i),to:Thumb(j)});
                    }
                }
            }
        }
        if !moves.is_empty(){self.flights.swap=Some((Instant::now(),moves));}
        for i in 0..if four{4}else{1}{
            let r=cell(i);
            let id=if auto&&four{
                self.albums.get(&album).and_then(|v|v.get(i)).map(|&n|&self.photos[n].id)
            }else if auto{self.dialog.ids.first()}else{self.dialog.cover_picks.get(i)};
            let moving=self.flights.swap.as_ref().is_some_and(|(_,list)|list.iter().any(|m|matches!(m.to,Slot(j) if j==i)));
            if let Some(key)=id.filter(|s|!s.is_empty() && !moving && !drag.is_some_and(|(j,..)|j==i)){
                ui::thumb(u,&mut self.images,key,r,None);
            }else{
                u.painter().rect_filled(r,12,u.visuals().faint_bg_color);
                if !moving {u.painter().text(r.center(),Align2::CENTER_CENTER,i+1,FontId::proportional(17.),ui::muted(u));}
            }
            let active=drag.map_or(over==Some(i)||self.dialog.cover_slot==Some(i),|(_,_,to)|to==Some(i));
            if !auto&&four && active {
                u.painter().rect_stroke(r,ui::thumb_radius(r,false),Stroke::new(2_f32,ui::accent(u)),StrokeKind::Inside);
            }
        }
        u.label(if !auto&&four{"单击取消，拖动调整位置"}else if auto{"自动选取封面，点下方照片可改用单张"}else{"选择一张照片"});
        let edge=((width-5.*u.spacing().item_spacing.x-14.)/6.).max(24.);
        let mut picked=None;
        let mut first=None;
        let grid=ScrollArea::vertical().max_height((screen-side-242.).clamp(76.,300.)).show_rows(u,edge,self.dialog.ids.len().div_ceil(6),|u,rows|{
            for row in rows{
                u.horizontal(|u|{
                    for (j,id) in self.dialog.ids.iter().enumerate().skip(row*6).take(6){
                        let (r,b)=u.allocate_exact_size(Vec2::splat(edge),Sense::click());
                        first.get_or_insert((row,r));
                        ui::thumb(u,&mut self.images,id,r,None);
                        if let Some(i)=self.dialog.cover_picks.iter().position(|s|s==id){
                            u.painter().rect_stroke(r,ui::thumb_radius(r,false),Stroke::new(2.5_f32,ui::accent(u)),StrokeKind::Inside);
                            if four{
                                let pos=r.left_top()+vec2(14.,14.);
                                u.painter().circle_filled(pos,10.,Color32::from_black_alpha(195));
                                u.painter().text(pos,Align2::CENTER_CENTER,i+1,FontId::proportional(13.),Color32::WHITE);
                            }
                        }
                        if b.on_hover_cursor(CursorIcon::PointingHand).clicked(){picked=Some((id.clone(),j));}
                    }
                });
            }
        });
        if let Some((key,j))=picked {
            let mut moves=Vec::new();
            if let Some(i)=self.dialog.cover_picks.iter().position(|k|*k==key).filter(|_|four&&!auto){
                self.dialog.clear_slot(i);
                moves.push(CoverMove{key,from:Slot(i),to:Thumb(j)});
            }else if let Some((prev,i))=self.dialog.choose_cover(key.clone()){
                if !prev.is_empty() && prev!=key {
                    if let Some(n)=self.dialog.ids.iter().position(|x|x==&prev){
                        moves.push(CoverMove{key:prev,from:Slot(i),to:Thumb(n)});
                    }
                }
                moves.push(CoverMove{key,from:Thumb(j),to:Slot(i)});
            }
            self.flights.swap=Some((Instant::now(),moves));
        }
        if let (Some((at,moves)),Some((row,first)))=(&self.flights.swap,first){
            let t=step(u.ctx(),*at,0.38);
            // Recompute the landing point as the virtual grid scrolls. Offscreen
            // thumbnails recede into the nearest edge instead of forcing a jump.
            let pitch=first.size()+u.spacing().item_spacing;
            let point=|at|match at {
                Slot(i)=>(cell(i),1.),Floating(r)=>(r,1.),
                Thumb(j)=>{
                    let delta=vec2((j%6) as f32,(j/6) as f32-row as f32);
                    let r=first.translate(delta*pitch);
                    if grid.inner_rect.contains(r.center()){(r,1.)}
                    else{(Rect::from_center_size(grid.inner_rect.clamp(r.center()),r.size()*0.45),0.)}
                }
            };
            for m in moves {
                let (from,a)=point(m.from);let (to,b)=point(m.to);
                let mut overlay=u.new_child(UiBuilder::new().max_rect(area));
                overlay.set_opacity(lerp(a..=b,t));
                ui::thumb(&overlay,&mut self.images,&m.key,blend(from,to,t),None);
            }
            if t>=1.{self.flights.swap=None;u.ctx().request_repaint();}
        }
        if let Some((i,r,_))=drag{
            ui::thumb(u,&mut self.images,&self.dialog.cover_picks[i],r,None);
        }
        false
    }
}
#[test]
fn manual_cover_slots_are_distinct_and_replaceable(){
    let mut d=Dialog{option:2,ids:(0..6).map(|i|i.to_string()).collect(),..Default::default()};
    for i in [3,0,2,5]{assert!(!d.cover_ready());d.choose_cover(i.to_string());}
    assert!(d.cover_ready());assert_eq!(d.cover_picks,["3","0","2","5"]);
    d.cover_slot=Some(2);d.choose_cover("1".into());assert_eq!(d.cover_picks,["3","0","1","5"]);
    d.cover_slot=None;d.choose_cover("0".into());assert!(!d.cover_ready());
    d.choose_cover("4".into());assert!(d.cover_ready());
    d.ids.remove(4);assert!(!d.cover_ready());
}
#[test]
fn flight_endpoints_and_cover_quadrants(){
    let r=Rect::from_min_size(pos2(48.,57.),vec2(217.,185.));
    let a=cell(r,0);let b=cell(r,3);
    assert_eq!(a.min,r.min);assert_eq!(b.max,r.max);assert!(!a.intersects(b));
    assert_eq!(blend(a,r,0.),a);assert_eq!(blend(a,r,1.),r);
    assert_eq!(blend(a,r,0.25),blend(r,a,0.75));
}

#[test]
fn entire_viewport_folds_without_overlaps(){
    let card=Rect::from_min_size(pos2(900.,500.),vec2(200.,160.));
    let area=Rect::from_min_size(pos2(250.,100.),vec2(1200.,600.));
    let mut seen=Vec::new();
    for i in 0..50 {
        let r=Rect::from_min_size(area.min+vec2((i%10) as f32*120.,(i/10) as f32*120.),vec2(108.,108.));
        let small=folded(card,area,r);
        assert!(card.contains_rect(small));
        assert_ne!(small,r);
        for last in &seen { assert!(!small.intersects(*last)); }
        seen.push(small);
    }
}

#[test]
fn peek_has_room_for_outline_at_all_edges() {
    for size in [vec2(1100.,615.),vec2(460.,175.),vec2(287.5,321.),vec2(180.,420.),vec2(13.,17.)] {
        let viewport=Rect::from_min_size(pos2(217.5,85.25),size);
        for x in [viewport.left(),viewport.center().x,viewport.right()] {
            for y in [viewport.top()-20.,viewport.center().y,viewport.bottom()+25.] {
                let r=peek_target(Rect::from_center_size(pos2(x,y),vec2(174.,150.)),viewport);
                assert!(r.is_positive() && viewport.contains_rect(r.expand(2.5)));
            }
        }
    }
}
#[test]
fn peek_preserves_center_and_scale_away_from_edges() {
    let view=Rect::from_min_size(pos2(250.,50.),vec2(900.,750.));
    let src=Rect::from_center_size(pos2(620.,380.),Vec2::splat(160.));
    assert_eq!(peek_target(src,view),Rect::from_center_size(src.center(),Vec2::splat(312.)));
}
#[test]
fn scroll_requires_speed_in_either_direction() {
    for sign in [-1_f32,1.] {
        let mut s=ScrollPace::default();
        s.sample(0.,sign*160.);
        assert!(!s.compact(0.));
        for i in 1..=30 {s.sample(i as f64*0.06,sign*12.);assert!(!s.compact(i as f64*0.06));}
        for i in 1..=10 {s.sample(2.+i as f64*0.016,sign*22.);}
        assert!(s.compact(2.16));
        for i in 1..=30 {s.sample(2.16+i as f64*0.016,-sign*20.);}
        assert!(s.compact(2.65));
        for i in 1..=60 {s.sample(2.65+i as f64*0.016,-sign*2.);}
        assert!(!s.compact(3.61));
    }
}

#[test]
fn cover_reorder_and_remove_at_any_stage(){
    let mut d=Dialog{option:2,ids:(0..5).map(|i|i.to_string()).collect(),..Default::default()};
    d.choose_cover("0".into());d.choose_cover("1".into());
    assert!(d.exchange_slots(0,1));assert!(d.exchange_slots(1,3));
    assert_eq!(d.cover_picks,["1","","","0"]);assert!(!d.cover_ready());
    assert!(!d.exchange_slots(1,3));assert!(!d.exchange_slots(3,3));
    d.choose_cover("2".into());d.choose_cover("3".into());assert!(d.exchange_slots(3,0));
    assert_eq!(d.cover_picks,["0","2","3","1"]);assert!(d.cover_ready());
    assert_eq!(d.clear_slot(2).as_deref(),Some("3"));assert!(!d.cover_ready());
    d.choose_cover("4".into());assert_eq!(d.cover_picks,["0","2","4","1"]);assert!(d.cover_ready());
}
