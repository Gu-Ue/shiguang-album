//! Shared timing in seconds. Colours, radii and gaps come from the active skin.
pub const FAST: f32 = 0.120;
pub const BASE: f32 = 0.200;
pub const SLOW: f32 = 0.320;
pub fn out(t: f32) -> f32 { 1.0 - (1.0 - t).powi(2) }
pub fn pop(t: f32) -> f32 { 1.0 + (t - 1.0).powi(2) * (2.1 * t - 1.0) }

use eframe::egui::*;
use std::time::Duration;

#[link(name="user32")]
extern "system" {
    fn SystemParametersInfoW(action: u32, param: u32, value: *mut i32, flags: u32) -> i32;
}
pub fn enabled() -> bool {
    let mut on = 0;
    // SPI_GETCLIENTAREAANIMATION. Sample at the start of each transition.
    std::env::var_os("ALBUM_NO_MOTION").is_none()
        && unsafe {SystemParametersInfoW(0x1042, 0, &mut on, 0)} != 0 && on != 0
}

#[derive(Clone, Copy)]
struct Tween { last: u64, start: f64, from: f32, to: f32 }
impl Tween {
    fn sample(self, now:f64, duration:f32) -> f32 {
        let t = ((now-self.start) as f32/duration).clamp(0.,1.);
        if t>=1. {self.to} else {lerp(self.from..=self.to,out(t))}
    }
}
// Only an interruption or a newly mounted surface starts a clock. The last
// pass is deliberately quiet, including if the window slept during the tween.
fn animate_value(c:&Context,id:Id,to:f32,duration:f32,enter:bool)->f32 {
    let now=c.input(|i|i.time);
    let pass=c.cumulative_pass_nr();
    let v=c.data_mut(|d|{
        let saved=d.get_temp::<Tween>(id).filter(|s|s.last+1>=pass);
        let mut s=saved.unwrap_or_else(||Tween{last:pass,start:now,from:if enter && enabled(){0.}else{to},to});
        if s.to!=to {
            s.from=if enabled(){s.sample(now,duration)}else{to};
            s.start=now;s.to=to;
        }
        s.last=pass;
        d.insert_temp(id,s);
        s.sample(now,duration)
    });
    if v!=to {c.request_repaint();}
    v
}
pub fn seed(c:&Context,id:Id,at:f32){
    let start=c.input(|i|i.time);
    let last=c.cumulative_pass_nr();
    c.data_mut(|d|d.insert_temp(id,Tween{last,start,from:at,to:at}));
}
pub fn enter(c:&Context,id:Id)->f32 {animate_value(c,id,1.,BASE,true)}
pub fn slide(c:&Context,id:Id,to:f32)->f32 {animate_value(c,id,to,BASE,false)}

#[derive(Default)]
pub struct Previews(Vec<Preview>);
struct Preview { key:Id, last:u64, start:f64, ready:Option<f64> }
impl Previews {
    pub fn active(&self)->bool { !self.0.is_empty() }
    pub fn tick(&mut self,pass:u64) { self.0.retain(|s|s.last+1>=pass); }
    pub fn draw(&mut self,ui:&Ui,r:Rect,id:Id,ready:bool)->f32 {
        if ready && self.0.is_empty(){return 1.}
        if !ui.is_rect_visible(r){return 1.}
        let c=ui.ctx();
        let pass=c.cumulative_pass_nr();
        let now=c.input(|i|i.time);
        let idx=match self.0.iter().position(|p|p.key==id) {
            Some(i)=>i,
            None=>{
                if ready || self.0.len()>=12 || c.input(|i|i.smooth_scroll_delta.y.abs()>0.5) || !enabled(){return 1.}
                self.0.push(Preview{key:id,last:pass,start:now,ready:None});self.0.len()-1
            }
        };
        let p=&mut self.0[idx];p.last=pass;
        let elapsed=(now-p.start) as f32-FAST;
        if ready {
            let t=(now-*p.ready.get_or_insert(now)) as f32/SLOW;
            if elapsed<0. || t>=1. {self.0.swap_remove(idx);return 1.}
            c.request_repaint();return out(t)
        }
        if elapsed<0. {c.request_repaint_after(Duration::from_secs_f32(-elapsed));}
        else if elapsed<SLOW {
            let area=r.shrink(5.);
            let width=area.width()*0.28;
            let x=lerp((area.left()-width)..=(area.right()+width),elapsed/SLOW);
            let stripe=Rect::from_center_size(pos2(x,r.center().y),vec2(width,area.height()));
            let mut m=Mesh::default();
            for (px,a) in [(stripe.left(),0.),(x,0.15),(stripe.right(),0.)]{
                for y in [stripe.top(),stripe.bottom()]{
                    m.colored_vertex(pos2(px,y),ui.visuals().hyperlink_color.gamma_multiply(a));
                }
            }
            for i in 0..2 {let j=i*2;m.add_triangle(j,j+1,j+2);m.add_triangle(j+2,j+1,j+3);}
            ui.painter().with_clip_rect(area).add(m);c.request_repaint();
        }
        1.
    }
}


// Animate paint only. Never delay data mutations, input or a layout rebuild.
pub fn value(c:&Context,id:Id,target:f32,seconds:f32)->f32 {
    animate_value(c,id,target,seconds,false)
}
pub fn appear(c:&Context,id:Id,seconds:f32)->f32 {
    animate_value(c,id,1.,seconds,true)
}
pub fn reveal(u:&mut Ui,id:Id,dx:f32,dy:f32,draw:impl FnOnce(&mut Ui)){
    let t=appear(u.ctx(),id,BASE);
    if t==1. {draw(u);return}
    let layer=u.layer_id();
    let start=u.ctx().graphics_mut(|g|g.entry(layer).next_idx());
    u.multiply_opacity(0.55+0.45*t);
    draw(u);
    let shift=emath::TSTransform::from_translation(vec2(dx,dy)*(1.-t));
    u.ctx().graphics_mut(|g|{let p=g.entry(layer);p.transform_range(start,p.next_idx(),shift);});
}
pub fn ring(p:&Painter,at:Pos2,r:f32,t:f32,color:Color32){
    p.circle_stroke(at,r,Stroke::new(2_f32,color.gamma_multiply(0.16)));
    if t>0. {
        let a=t.min(1.)*std::f32::consts::TAU;
        let n=(a*6.).ceil().max(2.) as usize;
        p.add(Shape::line((0..=n).map(|i|at+Vec2::angled(a*i as f32/n as f32-std::f32::consts::FRAC_PI_2)*r).collect(),Stroke::new(2_f32,color)));
    }
}
pub fn play_icon(u:&mut Ui,playing:bool,progress:f32)->bool{
    let (r,hit)=u.allocate_exact_size(Vec2::splat(36.),Sense::click());
    let tint=u.visuals().hyperlink_color;
    u.painter().circle_filled(r.center(),17.,tint.gamma_multiply(if hit.hovered(){0.23}else{0.09}));
    ring(u.painter(),r.center(),16.,progress,tint);
    let k=value(u.ctx(),u.id().with("play-pause"),playing as u8 as f32,0.14);
    playback_shape(u.painter(),r.center(),k,1.,u.visuals().text_color());
    hit.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(if playing{"暂停"}else{"播放"}).clicked()
}

pub fn playback_shape(p:&Painter,mid:Pos2,k:f32,scale:f32,ink:Color32){
    let pos=|x,y|mid+vec2(x,y)*scale;
    let mix=|a,b|lerp(a..=b,k);
    for pts in [
        [pos(-6.,-7.),pos(mix(0.,-2.),mix(-4.,-7.)),pos(mix(0.,-2.),mix(4.,7.)),pos(-6.,7.)],
        [pos(mix(0.,2.),mix(-4.,-7.)),pos(7.,-7.*k),pos(7.,7.*k),pos(mix(0.,2.),mix(4.,7.))],
    ] {p.add(Shape::convex_polygon(pts.to_vec(),ink,Stroke::NONE));}
}
// At most 128 visible tiles. No texture copies, id map or per-item timers.
// Coordinates are viewport-relative; scroll cancels interpolation.
#[derive(Default)]
pub struct Reflow {
    previous:Vec<(usize,Rect)>, current:Vec<(usize,Rect)>, start:f64, last:u64,
    key:Option<(usize,usize,bool)>, offset:f32, fraction:f32, resizing:bool,
}
impl Reflow {
    pub fn begin(&mut self,c:&Context,key:(usize,usize,bool),y:f32){
        let pass=c.cumulative_pass_nr();
        let (now,moving)=c.input(|i|(i.time,i.smooth_scroll_delta.y.abs()>0.5 || i.pointer.is_decidedly_dragging()));
        // Sidebar resizing already drives the cell rects. A second transition
        // would drag the old grid across the moving panel and overlap rows.
        let changed=self.key.is_some_and(|old|old.1!=key.1 || (old.0!=key.0 && old.2==key.2 && !self.resizing));
        let rail_changed=self.key.is_some_and(|old|old.2!=key.2);
        if rail_changed || self.resizing || changed || self.last+1<pass || moving || (self.offset-y).abs()>1. {
            self.previous.clear();
            if !rail_changed && !self.resizing && changed && self.last+1>=pass && !moving && !self.current.is_empty() && enabled(){
                std::mem::swap(&mut self.previous,&mut self.current);
                self.start=now;
            }
        }
        self.last=pass;self.key=Some(key);self.offset=y;self.current.clear();
        self.fraction=if self.previous.is_empty(){1.}else{out(((now-self.start) as f32/0.24).clamp(0.,1.))};
        if self.fraction<1.{c.request_repaint()}else{self.previous.clear()}
    }
    pub fn resizing(&mut self,active:bool){self.resizing=active;}
    pub fn visible(&self)->&[(usize,Rect)]{ &self.current }
    pub fn tile(&mut self,index:usize,r:Rect)->Rect{
        if self.current.len()>=128{return r}
        let mut result=r;
        if !self.previous.is_empty(){
            if let Ok(i)=self.previous.binary_search_by_key(&index,|v|v.0){
                let old=self.previous[i].1;
                result=Rect::from_min_max(old.min.lerp(r.min,self.fraction),old.max.lerp(r.max,self.fraction));
            }
        }
        self.current.push((index,result));result
    }
}
pub fn key_hint(c:&Context,key:&'static str){
    if enabled(){let now=c.input(|i|i.time);c.data_mut(|d|d.insert_temp(Id::new("shortcut hint"),(key,now)))}
}
pub fn show_hint(c:&Context){
    let id=Id::new("shortcut hint");
    let Some((key,start))=c.data(|d|d.get_temp::<(&'static str,f64)>(id))else{return};
    let age=c.input(|i|i.time-start) as f32;
    if age>=0.95 {c.data_mut(|d|d.remove::<(&'static str,f64)>(id));return;}
    let pos=c.screen_rect().center_bottom()-vec2(0.,83.+(1.-out((age/0.12).min(1.)))*5.);
    let p=c.layer_painter(LayerId::new(Order::Tooltip,id));
    let fade=((0.95-age)/0.17).clamp(0.,1.)*out((age/0.09).clamp(0.,1.));
    let style=c.style();
    let action=match key {"Ctrl + F"=>"搜索","Ctrl + A"=>"全选","Esc"=>"退出选择","F2"=>"重命名",_=>""};
    let fg=style.visuals.text_color();
    let font=FontId::proportional(14.);
    let keys=p.layout_no_wrap(key.to_owned(),font.clone(),fg);
    let label=p.layout_no_wrap(action.to_owned(),font,fg);
    let w=keys.size().x+18.;
    let rect=Rect::from_center_size(pos,vec2(w+label.size().x+39.,40.));
    let stroke=Stroke::new(1_f32,fg.gamma_multiply(0.13*fade));
    p.rect(rect,20,style.visuals.window_fill.to_opaque().gamma_multiply(0.96*fade),stroke,StrokeKind::Inside);
    let cap=Rect::from_center_size(rect.left_center()+vec2(12.+w/2.,0.),vec2(w,24.));
    p.rect(cap,6,fg.gamma_multiply(0.075*fade),stroke,StrokeKind::Inside);
    p.galley_with_override_text_color(cap.center()-keys.size()/2.,keys,fg.gamma_multiply(fade));
    p.galley_with_override_text_color(cap.right_center()+vec2(10.,-label.size().y/2.),label,fg.gamma_multiply(fade));
    if age<0.12||age>=0.78{c.request_repaint()}else{c.request_repaint_after(Duration::from_secs_f32(0.78-age));}
}

#[test]
fn visible_reflow_is_bounded_and_interruptible(){
    let rect=Rect::from_min_size(pos2(20.,20.),vec2(80.,80.));
    let mut motion=Reflow::default();
    for i in 0..5295 {motion.tile(i,rect);}
    assert_eq!(motion.current.len(),128);
    std::mem::swap(&mut motion.previous,&mut motion.current);
    motion.fraction=0.5;
    let to=rect.translate(vec2(16.,14.));
    assert_eq!(motion.tile(0,to),rect.translate(vec2(8.,7.)));
    assert_eq!(motion.tile(140,to),to);
    let mut v=Tween{last:0,from:0.,to:1.,start:0.};
    let mid=v.sample(0.1,BASE);
    v.from=mid;v.start=0.1;v.to=0.;
    assert_eq!(v.sample(0.1,BASE),mid);
    assert_eq!(v.sample(1.,BASE),0.);
}

#[test]
fn rail_resize_uses_current_layout_even_when_column_count_changes(){
    let ctx=Context::default();
    let mut flow=Reflow::default();
    let old=Rect::from_min_size(pos2(267.,52.),vec2(165.,165.));
    let mut pass=0;
    for (col,compact,x) in [(5,false,267.),(5,true,209.),(6,true,147.),(6,true,119.),(5,false,267.)] {
        let _=ctx.run(RawInput::default(),|c|{
            flow.resizing(pass==1||pass==2);
            flow.begin(c,(col,0,compact),0.);
            let target=old.translate(vec2(x-old.left(),0.));
            assert_eq!(flow.tile(0,target),target);
            assert!(flow.previous.is_empty());
        });
        pass+=1;
    }
}

// Keep a short-lived overlay still between entrance and exit. No idle polling.
pub fn linger(c:&Context, id:Id, active:bool, hold:f32)->f32 {
    let now=c.input(|i|i.time);
    let age=c.data_mut(|d|{
        if active {d.insert_temp(id,now);}
        d.get_temp::<f64>(id).map(|at|(now-at) as f32)
    });
    let Some(age)=age else{return 0.};
    if age>=hold+0.16 {c.data_mut(|d|d.remove::<f64>(id));return 0.;}
    if active {return 1.;}
    if age<hold {c.request_repaint_after(Duration::from_secs_f32(hold-age));return 1.;}
    c.request_repaint();
    1.-out((age-hold)/0.16)
}
pub fn plate(p:&Painter,r:Rect,fill:Color32,edge:Color32,radius:u8,alpha:f32) {
    for (dy,size,a) in [(5.,5.,15),(3.,2.,21),(1.,1.,24)] {
        p.rect_filled(r.expand(size).translate(vec2(0.,dy)),radius+size as u8,Color32::from_black_alpha(a).gamma_multiply(alpha));
    }
    p.rect(r,radius,fill.to_opaque().gamma_multiply(alpha),Stroke::new(1_f32,edge.gamma_multiply(alpha)),StrokeKind::Inside);
}
pub fn sky(c:&Context,dark:bool,mode:f32) {
    let id=Id::new("daylight transition");
    let a=linger(c,id,(mode-dark as u8 as f32).abs()>0.001,0.52);
    if a<=0. {return;}
    let style=c.style();
    let p=c.layer_painter(LayerId::new(Order::Tooltip,id));
    let mid=c.screen_rect().center_bottom()+vec2(0.,-99.+8.*(1.-a));
    let face=style.visuals.window_fill.to_opaque();
    let fg=style.visuals.text_color();
    let r=Rect::from_center_size(mid,vec2(180.,66.));
    plate(&p,r,face,fg.gamma_multiply(0.16),21,a);
    let at=mid-vec2(53.,0.);
    let ink=Color32::from_rgb(241,157,34).lerp_to_gamma(Color32::from_rgb(147,201,255),mode);
    for i in 0..8 {
        let dir=Vec2::angled(i as f32*std::f32::consts::FRAC_PI_4+mode*0.55);
        p.line_segment([at+dir*15.,at+dir*(20.-mode*5.)],Stroke::new(2_f32,ink.gamma_multiply(a*(1.-mode))));
    }
    p.circle_filled(at,12.5,ink.gamma_multiply(a));
    p.circle_filled(at+vec2(25.-mode*18.,-5.),11.,face.gamma_multiply(a));
    p.text(mid+vec2(25.,-9.),Align2::CENTER_CENTER,if dark{"深色模式"}else{"浅色模式"},FontId::proportional(16.),fg.gamma_multiply(a));
    p.text(mid+vec2(25.,11.),Align2::CENTER_CENTER,"照片保持原色",FontId::proportional(12.),fg.gamma_multiply(0.7*a));
}
