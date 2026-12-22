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
fn enabled() -> bool {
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
pub fn enter(c:&Context,id:Id)->f32 {animate_value(c,id,1.,BASE,true)}
pub fn slide(c:&Context,id:Id,to:f32)->f32 {animate_value(c,id,to,BASE,false)}

pub fn focus(ui:&Ui,r:&Response){
    if !r.has_focus(){return}
    let t=animate_value(ui.ctx(),r.id.with("focus"),1.,SLOW,true);
    let col=ui.visuals().hyperlink_color;
    let edge=r.rect.expand(1.);
    ui.painter().rect_stroke(edge,ui.visuals().widgets.active.corner_radius,
        Stroke::new(1.6_f32,col),StrokeKind::Inside);
    if t<1. {
        let path=[edge.left_top(),edge.right_top(),edge.right_bottom(),edge.left_bottom(),edge.left_top()];
        for i in 0..10 {
            let phase=(t*4.+4.-i as f32*0.038)%4.;
            let j=phase.floor() as usize;
            let point=path[j].lerp(path[j+1],phase.fract());
            ui.painter().circle_filled(point,2.25,col.gamma_multiply(1.-i as f32/10.));
        }
    }
}
pub fn gradient(p:&Painter,r:Rect,top:Color32,bottom:Color32){
    let mut m=Mesh::default();
    for (point,col) in [(r.left_top(),top),(r.right_top(),top),(r.right_bottom(),bottom),(r.left_bottom(),bottom)] {
        m.colored_vertex(point,col);
    }
    m.add_triangle(0,1,2);m.add_triangle(0,2,3);p.add(m);
}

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
