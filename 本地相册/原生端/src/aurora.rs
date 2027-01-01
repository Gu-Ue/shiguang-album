//! A single shared, pre-rendered light field. Motion only responds to input.
use super::*;

pub fn texture(c: &Context) -> TextureHandle {
    let bitmap =
        image::load_from_memory(include_bytes!("../../手机端/res/drawable-nodpi/aurora.png"))
            .expect("bundled aurora")
            .into_rgba8();
    c.load_texture(
        "aurora",
        ColorImage::from_rgba_unmultiplied(
            [bitmap.width() as _, bitmap.height() as _],
            bitmap.as_raw(),
        ),
        TextureOptions::LINEAR,
    )
}

pub fn colors(dark: bool) -> (Color32, Color32) {
    if dark {
        (Color32::from_rgb(12, 15, 31), Color32::from_rgb(19, 23, 48))
    } else {
        (
            Color32::from_rgb(249, 250, 255),
            Color32::from_rgb(235, 239, 255),
        )
    }
}

pub fn spark(p: &Painter, at: Pos2, r: f32, col: Color32) {
    for d in [vec2(1., 1.), vec2(1., -1.), vec2(-1., 1.), vec2(-1., -1.)] {
        p.add(Shape::convex_polygon(
            vec![
                at,
                at + vec2(r * d.x, 0.),
                at + d * r * 0.22,
                at + vec2(0., r * d.y),
            ],
            col,
            Stroke::NONE,
        ));
    }
}

// Make a rounded multi-stop gradient as one mesh, including the two curved ends.
pub fn capsule(p: &Painter, r: Rect, colors: [Color32; 3]) {
    let radius = (r.height() * 0.5).min(16.).min(r.width() * 0.46);
    let mut mesh = Mesh::default();
    let compact = r.width() < radius * 3.;
    let stops = if compact { [colors[1]; 3] } else { colors };
    mesh.vertices.reserve(42);
    mesh.indices.reserve(108);
    for (j, c) in stops.into_iter().enumerate() {
        let x = match j {
            0 => r.left() + radius,
            1 => r.center().x,
            _ => r.right() - radius,
        };
        mesh.colored_vertex(pos2(x, r.top()), c);
        mesh.colored_vertex(pos2(x, r.bottom()), c);
        if j > 0 {
            let a = j as u32 * 2;
            mesh.add_triangle(a - 2, a, a - 1);
            mesh.add_triangle(a - 1, a, a + 1);
        }
    }
    for (x, dir, col) in [
        (r.left() + radius, -1., colors[0]),
        (r.right() - radius, 1., colors[2]),
    ] {
        let base = mesh.vertices.len() as u32;
        for i in 0..=8 {
            let a = i as f32 * std::f32::consts::FRAC_PI_2 / 8.;
            let dx = dir * radius * a.sin();
            let y = radius * (1. - a.cos());
            let col = if compact {
                colors[1].lerp_to_gamma(col, dx.abs() / radius)
            } else {
                col
            };
            mesh.colored_vertex(pos2(x + dx, r.top() + y), col);
            mesh.colored_vertex(pos2(x + dx, r.bottom() - y), col);
            if i > 0 {
                let k = base + 2 * i;
                mesh.add_triangle(k - 2, k, k - 1);
                mesh.add_triangle(k - 1, k, k + 1);
            }
        }
    }
    p.add(Shape::mesh(mesh));
}

pub fn beam(p:&Painter,r:Rect,t:f32,corner:u8) {
    if !(0.0..1.0).contains(&t) || t==0. || r.width()<6. || r.height()<6. {return;}
    let w=r.width()*0.29;
    let x=lerp((r.left()-w-0.28*r.height())..=(r.right()+w),t);
    let inner=r.shrink(1.);
    let radius=(corner as f32-1.).max(0.).min(inner.size().min_elem()/2.);
    // Cross sections follow the same circular arcs as the tile. A rectangular scissor
    // would let the animated highlight flash outside the four rounded corners.
    let mut mesh=Mesh::default();
    for row in 0..=17 {
        let d=row.min(17-row) as f32/8.*radius;
        let inset=radius-(d*(2.*radius-d)).max(0.).sqrt();
        let y=if row<9 {inner.top()+d} else {inner.bottom()-d};
        let mid=x+0.28*(r.bottom()-y);
        for dx in [-w,0.,w] {
            let px=(mid+dx).clamp(inner.left()+inset,inner.right()-inset);
            let a=(1.-(px-mid).abs()/w).max(0.);
            mesh.colored_vertex(pos2(px,y),Color32::WHITE.gamma_multiply(a*0.24));
        }
        if row>0 {
            for i in [row*3,row*3+1] {
                mesh.add_triangle(i-3,i-2,i);
                mesh.add_triangle(i,i-2,i+1);
            }
        }
    }
    p.add(Shape::mesh(mesh));
}

pub fn sidebar(u: &Ui, base: Color32) {
    let r=u.max_rect().expand2(vec2(9.,10.));
    let ink=if u.visuals().dark_mode {Color32::from_rgb(41,43,82)}else{Color32::from_rgb(222,229,255)};
    u.painter().rect_filled(r,23,base.lerp_to_gamma(ink,0.64));
}

pub fn header(u: &Ui, tex: &TextureHandle, top: f32) {
    let r = u.max_rect();
    let y = r.top() - top;
    let h = if r.width() < 780. { 100. } else { 119. };
    let band = Rect::from_min_max(pos2(r.left() - 4., y), pos2(u.clip_rect().right(), y + h));
    let p = u.painter_at(band);
    let dark = u.visuals().dark_mode;
    let pos = u.ctx().pointer_hover_pos().filter(|p| band.contains(*p));
    let fx = pos.map_or(0.5, |q| (q.x - band.left()) / band.width());
    let shift = 0.014 * fx;
    p.image(
        tex.id(),
        band,
        Rect::from_min_max(pos2(shift, 0.), pos2(0.986 + shift, 1.)),
        // A bare line icon needs contrast over the bright end of the wave.
        Color32::from_white_alpha(if dark { 52 } else { 54 }),
    );
    if let Some(point) = pos {
        let k = (point.x - band.left()) / band.width();
        if k > 0.18 && point.y > r.top()+54. {
            let a = pos2(
                point.x,
                band.top() + band.height() * (0.49 + 0.24 * (k * 9.4 - 1.8).sin()),
            );
            p.circle_filled(a, 13., Color32::from_white_alpha(22));
            spark(&p, a, 8., Color32::from_white_alpha(195));
            spark(&p, a + vec2(10., -8.), 3., Color32::from_white_alpha(186));
        }
    }
}

pub fn plate(u: &mut Ui, dark: bool) {
    let color = if dark {
        Color32::from_rgba_unmultiplied(17, 22, 54, 226)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 230)
    };
    let v = u.visuals_mut();
    v.widgets.inactive.weak_bg_fill = color;
    v.widgets.inactive.bg_fill = color;
    v.widgets.inactive.bg_stroke = Stroke::new(
        1_f32,
        if dark {
            Color32::from_rgb(60, 67, 109)
        } else {
            Color32::from_rgb(222, 228, 251)
        },
    );
    v.widgets.hovered.weak_bg_fill = if dark {
        Color32::from_rgb(63, 66, 125)
    } else {
        Color32::from_rgb(221,225,255)
    };
}
