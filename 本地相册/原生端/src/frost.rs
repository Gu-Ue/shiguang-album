//! Cached frosted light field. Never reads a photo or takes a desktop screenshot.
use super::*;

pub fn tint(dark: bool, alpha:u8)->Color32 {
    if dark { Color32::from_rgb(34,35,42).gamma_multiply(alpha as f32/255.) }
    else { Color32::from_rgb(251,250,248).gamma_multiply(alpha as f32/255.) }
}
pub fn rim(dark:bool)->Color32{
    Color32::WHITE.gamma_multiply(if dark {0.14} else {0.60})
}
pub fn active(ui:&Ui)->bool {
    ui.ctx().data(|d|d.get_temp::<bool>(Id::new("glass-mode")).unwrap_or(false))
}
pub fn style(c:&Context, enabled:bool) {
    c.data_mut(|d|d.insert_temp(Id::new("glass-mode"),enabled));
    if !enabled {return;}
    c.all_styles_mut(|s|{
        let v=&mut s.visuals;
        let dark=v.dark_mode;
        let rgb=Color32::from_rgb;
        let ink=if dark {rgb(248,247,245)} else {rgb(39,39,41)};
        let accent=if dark {rgb(255,255,255)} else {rgb(21,22,25)};
        let control=if dark {rgb(73,72,76)} else {rgb(231,230,229)};
        let hover=if dark {rgb(83,82,85)} else {rgb(220,219,218)};
        v.hyperlink_color=accent;
        v.window_fill=if dark {rgb(51,51,57)} else {rgb(243,242,241)};
        v.popup_shadow=Shadow::NONE;
        v.window_shadow=Shadow::NONE;
        v.panel_fill=if dark{rgb(48,47,51)}else{rgb(236,235,234)};
        v.extreme_bg_color=if dark {rgb(37,38,44)}else{rgb(225,224,222)};
        v.window_corner_radius=22.into();
        v.window_stroke=Stroke::new(1_f32,rim(dark));
        v.window_shadow.color=Color32::from_rgba_unmultiplied(3,19,44,if dark{108}else{42});
        v.popup_shadow.color=v.window_shadow.color;
        v.selection.bg_fill=if dark{rgb(81,79,83)}else{rgb(214,212,210)};
        v.selection.stroke.color=accent;
        v.widgets.noninteractive.bg_fill=control;
        v.widgets.noninteractive.weak_bg_fill=control;
        v.widgets.noninteractive.fg_stroke.color=ink;
        v.widgets.noninteractive.bg_stroke.color=accent.gamma_multiply(0.22);
        for (w,hot) in [
            (&mut v.widgets.inactive,false),(&mut v.widgets.hovered,true),
            (&mut v.widgets.active,true),(&mut v.widgets.open,true)
        ]{
            w.fg_stroke.color=ink;
            w.bg_fill=if hot{hover}else{control};
            w.weak_bg_fill=if hot{
                // Desaturate light leaking through the glass without tinting the highlight.
                if dark{Color32::WHITE.gamma_multiply(0.075)}else{rgb(190,188,186).gamma_multiply(0.45)}
            }else if dark{
                rgb(83,84,92).gamma_multiply(0.48)
            }else{Color32::WHITE.gamma_multiply(0.60)};
            w.bg_stroke=Stroke::new(1_f32,if hot {accent.gamma_multiply(0.27)}else{rim(dark).gamma_multiply(0.55)});
            w.expansion=0.;
            w.corner_radius=14.into();
        }
    });
}

fn light_field(dark:bool)->ColorImage{
    // Muted dusk / alpine light. Generate once per palette, never read the desktop.
    let (w,h)=(960,620);
    let colors=if dark {
        [[37.,38.,42.],[101.,84.,81.],[124.,94.,69.],[88.,72.,83.],[21.,43.,53.],[24.,26.,31.]]
    }else{
        [[196.,207.,214.],[176.,210.,240.],[175.,204.,239.],[177.,178.,165.],[170.,205.,215.],[222.,220.,210.]]
    };
    let spots=[(0.06,0.06,0.55,0.39),(0.45,0.06,0.30,0.19),(0.28,0.51,0.42,0.23),(0.61,1.05,0.32,0.27),(0.89,0.45,0.24,0.32)];
    let mut seed=17871_u32;
    let field=image::RgbImage::from_fn(w,h,|i,j|{
        let (x,y)=(i as f32/w as f32,j as f32/h as f32);
        let mut rgb=colors[0];
        for (k,(cx,cy,rx,ry)) in spots.iter().enumerate(){
            let v=y+0.06*(5.4*x+0.6).sin()-cy;
            let f=(-(((x-cx)/rx).powi(2)+(v/ry).powi(2))).exp();
            for ch in 0..3 {rgb[ch]+=(colors[k+1][ch]-rgb[ch])*f;}
        }
        seed=seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let grain=((seed>>24) as f32-127.)/49.;
        image::Rgb(rgb.map(|v|(v+grain) as u8))
    });
    ColorImage::from_rgb([w as usize,h as usize],field.as_raw())
}
pub fn backdrop(c:&Context,dark:bool){
    let k=Id::new(("frost-light",dark));
    let texture=c.data(|d|d.get_temp::<TextureHandle>(k)).unwrap_or_else(||{
        let t=c.load_texture("frost",light_field(dark),TextureOptions::LINEAR);
        c.data_mut(|d|d.insert_temp(k,t.clone()));t
    });
    let p=c.layer_painter(LayerId::background());
    let rect=c.screen_rect();
    let uv=Rect::from_min_max(Pos2::ZERO,pos2(1.,1.));
    p.image(texture.id(),rect,uv,Color32::WHITE);
    let t=motion::value(c,Id::new("theme light"),dark as u8 as f32,0.25);
    let fraction=(t-dark as u8 as f32).abs();
    if fraction>0. {
        if let Some(old)=c.data(|d|d.get_temp::<TextureHandle>(Id::new(("frost-light",!dark)))){
            p.image(old.id(),rect,uv,Color32::WHITE.gamma_multiply(fraction));
        }
    }

}
pub fn panel(u:&Ui,r:Rect,radius:u8,alpha:u8){
    let p=u.painter().with_clip_rect(r.intersect(u.ctx().screen_rect()));
    let dark=u.visuals().dark_mode;
    p.rect_filled(r,radius,tint(dark,alpha));
    p.rect_stroke(r,radius,Stroke::new(1_f32,rim(dark)),StrokeKind::Inside);
}
// Reuse the cached, softly defocused theme field. This never samples a private image.
// The material has a warm top edge and a cool foot even over a solid video surface.
pub fn sheet(u:&Ui,r:Rect,radius:u8) {
    let dark=u.visuals().dark_mode;
    if active(u){
        let handle=u.ctx().data(|d|d.get_temp::<TextureHandle>(Id::new(("frost-light",dark))));
        if let Some(t)=handle {
            let uv=Rect::from_min_max(pos2(0.04,0.02),pos2(0.89,0.99));
            let base=egui::epaint::RectShape::filled(r,radius,Color32::from_white_alpha(238)).with_texture(t.id(),uv);
            u.painter().add(base);
            u.painter().rect_filled(r,radius,tint(dark,if dark{108}else{144}));
            u.painter().rect_stroke(r,radius,Stroke::new(1_f32,rim(dark)),StrokeKind::Inside);
            return;
        }
    }
    u.painter().rect(r,radius,u.visuals().window_fill.to_opaque(),u.visuals().window_stroke,StrokeKind::Inside);
}

// Paint behind a dynamically sized modal after its contents have established its size.
pub fn lined<R>(u:&mut Ui,pad:f32,radius:u8,contents:impl FnOnce(&mut Ui)->R)->R {
    if !active(u) {return contents(u);}
    let field=u.ctx().data(|d|d.get_temp::<TextureHandle>(Id::new(("frost-light",u.visuals().dark_mode))));
    let Some(field)=field else{return contents(u)};
    let painter=u.painter().with_clip_rect(u.clip_rect().expand(pad));
    let base=painter.add(Shape::Noop);
    let finish=painter.add(Shape::Noop);
    let result=contents(u);
    let rect=u.min_rect().expand(pad);
    painter.set(base,egui::epaint::RectShape::filled(rect,radius,Color32::WHITE)
        .with_texture(field.id(),Rect::from_min_max(pos2(0.04,0.02),pos2(0.89,0.99))));
    painter.set(finish,egui::epaint::RectShape::filled(rect,radius,tint(u.visuals().dark_mode,if u.visuals().dark_mode{114}else{144})));
    result
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn both_modes_reuse_frost_and_can_return_to_classic(){
        let c=Context::default();
        for dark in [true,false] {
            App::palette(&c,false,if dark{2}else{1});
            style(&c,true);
            let v=c.style().visuals.clone();
            let fg=v.widgets.hovered.weak_bg_fill;
            assert_eq!(v.hyperlink_color, if dark{Color32::WHITE}else{Color32::from_rgb(21,22,25)});
            assert!(fg.r().abs_diff(fg.b())<=3 && fg.g().abs_diff(fg.r())<=3);
            assert_ne!(fg,v.widgets.inactive.weak_bg_fill);
            if dark { assert!(fg.r() < 26 && fg.a() < 26); }
            assert!(v.widgets.hovered.bg_fill.b().abs_diff(v.widgets.hovered.bg_fill.r())<=3);
            let k=Id::new(("frost-light",dark));
            let draw=||{
                let _=c.run(RawInput::default(),|c|backdrop(c,dark));
                c.data(|d|d.get_temp::<TextureHandle>(k).unwrap().id())
            };
            assert_eq!(draw(),draw());
            App::palette(&c,false,1);
            style(&c,false);
            assert!(!c.data(|d|d.get_temp::<bool>(Id::new("glass-mode")).unwrap()));
        }
    }
}
