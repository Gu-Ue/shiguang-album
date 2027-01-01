//! A self-contained practice surface. The only mutable state is a demonstration checkmark.
use super::*;

pub const FIRST: usize = 47;
pub const PICK: usize = FIRST + 1;
pub const LAST: usize = FIRST + 5;
fn scene(p: &Painter, r: Rect, i: usize) {
    let hues = [
        (0x89ceeb, 0x457698),
        (0xf7b48a, 0x9b5164),
        (0xb8c9f0, 0x5166a6),
        (0x97c9bc, 0x3d7770),
        (0xedc398, 0xb37850),
        (0x879ace, 0x314675),
    ];
    let color = |x: u32| Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8);
    let (sky, ridge) = hues[i % hues.len()];
    let at = |x: f32, y: f32| r.min + vec2(r.width() * x, r.height() * y);
    p.rect_filled(r, 10, color(sky));
    p.circle_filled(
        at(if i % 2 == 0 { 0.26 } else { 0.72 }, 0.27),
        r.width() * 0.118,
        color(0xffedbe),
    );
    for (a, b, x, y) in [
        (0., 0.88, 0.35, 0.24 + (i % 6) as f32 * 0.034),
        (0.28, 1., 0.8, 0.38),
    ] {
        p.add(Shape::convex_polygon(
            vec![at(a, 0.69), at(x, y), at(b, 0.69)],
            color(ridge),
            Stroke::NONE,
        ));
    }
    let water = Rect::from_min_max(at(0., 0.685), r.max);
    let mut corners = CornerRadius::same(10);
    corners.nw = 0;
    corners.ne = 0;
    p.rect_filled(
        water,
        corners,
        color(ridge).lerp_to_gamma(Color32::WHITE, 0.32),
    );
    for j in 0..4 {
        let s = j as f32;
        p.line_segment(
            [
                at(0.64 + s * 0.023, 0.73 + s * 0.05),
                at(0.81 - s * 0.014, 0.73 + s * 0.05),
            ],
            Stroke::new(1.3_f32, color(0xfff5cd)),
        );
    }
}
pub fn draw(p: &Painter, screen: Rect, step: usize, picked: bool) -> Rect {
    let style = p.ctx().style();
    let bg = style.visuals.panel_fill.to_opaque();
    let ink = style.visuals.text_color();
    let accent = style.visuals.hyperlink_color;
    let label = |pt: Pos2, align: Align2, text: &str, size: f32| {
        p.text(pt, align, text, FontId::proportional(size), ink);
    };
    let page = step - FIRST;
    p.rect_filled(screen, 0, bg);
    let body = screen.shrink(32.);
    let top = body.min + vec2(0., 17.);
    label(
        top,
        Align2::LEFT_CENTER,
        if step == LAST {
            "我的相册"
        } else {
            "示例图库"
        },
        24.,
    );
    let head = pos2(body.right() - 20., top.y);
    for (n, icon) in ["选择", "视图", "搜索", "幻灯片"].iter().enumerate() {
        crate::icons::draw(
            p,
            head - vec2(46. * n as f32, 0.),
            21.,
            if n == 0 { accent } else { ink },
            icon,
        );
    }
    if step == LAST {
        let r = Rect::from_min_size(top + vec2(0., 42.), vec2(152., 152.));
        scene(p, r, 1);
        label(
            r.left_bottom() + vec2(0., 19.),
            Align2::LEFT_CENTER,
            "周末旅行    1 项",
            16.,
        );
        return Rect::from_min_max(r.min, r.max + vec2(0., 36.));
    }
    label(top + vec2(0., 51.), Align2::LEFT_CENTER, "12 月 15 日", 18.);
    let gap = 9.;
    let cols = ((body.width() + gap) / 145.).round().max(3.) as usize;
    let side = (body.width() + gap) / cols as f32 - gap;
    let mut focus = Rect::from_center_size(head, Vec2::splat(38.));
    for row in 0..3 {
        for col in 0..cols {
            let r = Rect::from_min_size(
                top + vec2((side + gap) * col as f32, 77. + row as f32 * (side + gap)),
                Vec2::splat(side),
            );
            if r.top() > screen.bottom() {
                break;
            }
            let active = row == 0 && col == 1;
            scene(p, r, row * (cols + 1) + col);
            if page == 1 && active {
                focus = r;
            }
            if page > 0 {
                let dot = r.min + vec2(18., 18.);
                let on = picked && active;
                p.circle(
                    dot,
                    11.,
                    if on {
                        Color32::from_gray(38)
                    } else {
                        Color32::from_black_alpha(90)
                    },
                    Stroke::new(1_f32, Color32::WHITE),
                );
                if on {
                    p.add(Shape::line(
                        vec![
                            dot + vec2(-5., 0.),
                            dot + vec2(-1., 4.),
                            dot + vec2(6., -4.),
                        ],
                        Stroke::new(2_f32, Color32::WHITE),
                    ));
                    p.rect_stroke(
                        r,
                        10,
                        Stroke::new(3_f32, Color32::WHITE),
                        StrokeKind::Inside,
                    );
                }
            }
        }
    }
    if page == 0 {
        return focus;
    }
    let dock = Rect::from_center_size(screen.center_bottom() - vec2(0., 53.), vec2(294., 54.));
    p.rect_filled(dock, 22, style.visuals.window_fill.to_opaque());
    label(
        dock.left_center() + vec2(19., 0.),
        Align2::LEFT_CENTER,
        if picked {
            "已选 1 项"
        } else {
            "已选 0 项"
        },
        15.,
    );
    let add = dock.center() - vec2(29., 0.);
    if picked {
        for (n, icon) in ["新建相册", "个人收藏", "整本导出", "更多"]
            .iter()
            .enumerate()
        {
            crate::icons::draw(p, add + vec2(45. * n as f32, 0.), 19., ink, icon);
        }
    }
    if page == 1 {
        return focus;
    }
    if page == 2 {
        return Rect::from_center_size(add, Vec2::splat(38.));
    }
    let box_rect = Rect::from_center_size(screen.center(), vec2(402., 255.));
    p.rect_filled(screen, 0, Color32::from_black_alpha(86));
    p.rect_filled(box_rect, 22, style.visuals.window_fill.to_opaque());
    let origin = box_rect.min + vec2(24., 32.);
    label(origin, Align2::LEFT_CENTER, "加入相册", 21.);
    label(
        origin + vec2(0., 41.),
        Align2::LEFT_CENTER,
        "已选 1 项",
        14.,
    );
    let book = Rect::from_center_size(origin + vec2(54., 83.), vec2(108., 36.));
    let ok = Rect::from_center_size(origin + vec2(54., 181.), vec2(108., 36.));
    for (r, title, active) in [
        (book, "周末旅行", page == 4),
        (book.translate(vec2(118., 0.)), "夏日海边", false),
        (ok, "加入相册", page == 4),
    ] {
        p.rect_filled(
            r,
            14,
            if active {
                accent.gamma_multiply(0.23)
            } else {
                ink.gamma_multiply(0.085)
            },
        );
        label(r.center(), Align2::CENTER_CENTER, title, 15.);
    }
    label(
        origin + vec2(3., 130.),
        Align2::LEFT_CENTER,
        if page == 4 {
            "周末旅行"
        } else {
            "相册名称"
        },
        15.,
    );
    if page == 3 {
        book
    } else {
        ok
    }
}
