//! The gallery opens in its own window. No splash HWND, sleep or synthetic progress.
use super::*;

pub(super) struct Opening {
    animated: bool,
    art: Option<TextureHandle>,
    start: Option<Instant>,
    exit: Option<Instant>,
}

impl Opening {
    pub fn new() -> Self {
        Self {
            animated: motion::enabled(),
            start: None,
            exit: None,
            art: None,
        }
    }

    // A warm library that is ready on the first paint bypasses the intro.
    // Never hold the first usable frame for an animation.
    fn sample(&mut self, now: Instant, show_app: bool) -> Option<(f32, f32)> {
        if show_app && (!self.animated || self.start.is_none()) {
            return None;
        }
        let seconds = now
            .duration_since(*self.start.get_or_insert(now))
            .as_secs_f32();
        let opacity = if show_app {
            let elapsed = now
                .duration_since(*self.exit.get_or_insert(now))
                .as_secs_f32();
            (1. - elapsed / motion::FAST).max(0.)
        } else {
            1.
        };
        (opacity > 0.).then_some((seconds, opacity))
    }
}

const W: f32 = 300.;
const H: f32 = 134.;
const R: f32 = 23.;
const SUN: Vec2 = vec2(174., 37.);

fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

// All artwork is in logical points. Both the ink pass and the colour pass
// use these same boundaries, so there is no second, slightly displaced edge.
fn ridges(x: f32) -> [f32; 3] {
    let far = 78. - 21. * ease(x / 102.) + 24. * ease((x - 102.) / 114.);
    let sea = 91. - 22. * ease(x / 192.) - 29. * ease((x - 176.) / 145.);
    let hill = 54. + 47. * ease((x + 32.) / 213.) + 8. * ease((x - 138.) / 120.)
        - 8. * ease((x - 244.) / 70.);
    [far, sea, hill]
}
fn stream(t: f32) -> [f32; 2] {
    let mid = 163. - 26. * (t * 7.4).sin() - 44. * t.powi(5);
    let width = 1. + 15. * t * t;
    [mid - width, mid + width]
}
fn waterline(t: f32) -> f32 {
    lerp(ridges(163.)[1]..=H, t)
}
fn row(y: f32) -> [Color32; 5] {
    let c = Color32::from_rgb;
    let gradient = |a: Color32, b, f: f32| a.lerp_to_gamma(b, f.clamp(0., 1.));
    let sky = if y < 26. {
        gradient(c(57, 79, 187), c(131, 142, 236), y / 26.)
    } else if y < 57. {
        gradient(c(131, 142, 236), c(255, 174, 142), (y - 26.) / 31.)
    } else {
        gradient(c(255, 174, 142), c(255, 226, 165), (y - 57.) / 21.)
    };
    [
        sky,
        gradient(c(255, 248, 214), c(253, 189, 135), (y - 55.) / 27.),
        gradient(c(65, 223, 223), c(25, 97, 194), (y - 49.) / 60.),
        gradient(c(34, 72, 185), c(20, 21, 80), (y - 58.) / 74.),
        gradient(c(254, 255, 228), c(110, 228, 240), (y - 73.) / 61.),
    ]
}

// Build the small texture only once. Sixteen coverage samples per texel
// smooth the silhouette, including its corners, at fractional Windows DPI.
fn landscape(c: &Context) -> TextureHandle {
    let scale = c.pixels_per_point().clamp(1., 3.);
    let w = (W * scale).round() as usize;
    let h = (H * scale).round() as usize;
    let xs: Vec<_> = (0..w * 4)
        .map(|i| {
            let x = (i as f32 + 0.5) * W / (w * 4) as f32;
            (x, ridges(x), (R - x.min(W - x)).max(0.).powi(2))
        })
        .collect();
    let mut im = ColorImage::new([w, h], Color32::TRANSPARENT);
    let mut sums = vec![[0u16; 4]; w];
    for y in 0..h {
        sums.fill([0; 4]);
        for j in 0..4 {
            let v = ((4 * y + j) as f32 + 0.5) * H / (4 * h) as f32;
            let edge = R * R - (R - v.min(H - v)).max(0.).powi(2);
            let palette = row(v);
            let t = (v - waterline(0.)) / (H - waterline(0.));
            let [l, r] = stream(t.max(0.));
            for (i, &(x, [far, sea, hill], corner)) in xs.iter().enumerate() {
                if corner > edge {
                    continue;
                }
                let color = if t >= 0. && x >= l && x <= r {
                    palette[4]
                } else if v >= hill {
                    palette[3]
                } else if v >= sea {
                    palette[2]
                } else if v >= far {
                    palette[1]
                } else {
                    let d = (vec2(x, v) - SUN).length_sq();
                    if d >= 3900. {
                        palette[0]
                    } else if d < 16. * 16. {
                        Color32::from_rgb(255, 251, 222)
                    } else {
                        palette[0].lerp_to_gamma(
                            Color32::from_rgb(255, 217, 150),
                            0.52 * (1. - d / 3900.).max(0.).powi(2),
                        )
                    }
                };
                for (sum, channel) in sums[i / 4].iter_mut().zip(color.to_array()) {
                    *sum += channel as u16;
                }
            }
        }
        for (pixel, sum) in im.pixels[y * w..][..w].iter_mut().zip(&sums) {
            let [r, g, b, a] = sum.map(|v| ((v + 8) / 16) as u8);
            *pixel = Color32::from_rgba_premultiplied(r, g, b, a);
        }
    }
    c.load_texture("opening-tide", im, TextureOptions::LINEAR)
}

// Reveal from the sun outwards with a feathered front, never a hard scissor.
fn expose(p: &Painter, r: Rect, id: TextureId, amount: f32) {
    let mut mesh = Mesh::with_texture(id);
    for i in 0..=40 {
        let u = i as f32 / 40.;
        let alpha = ease(3. * amount - 2. * (u - SUN.x / W).abs() / 0.58);
        let col = Color32::WHITE.gamma_multiply(alpha);
        for v in [0., 1.] {
            let uv = pos2(u, v);
            mesh.vertices.push(egui::epaint::Vertex {
                pos: r.lerp_inside(uv.to_vec2()),
                uv,
                color: col,
            });
        }
        if i > 0 {
            let n = i * 2;
            mesh.add_triangle(n - 2, n, n - 1);
            mesh.add_triangle(n - 1, n, n + 1);
        }
    }
    p.add(Shape::mesh(mesh));
}

fn frame(t: f32) -> Vec2 {
    // From the middle of the top edge to the middle of the lower edge.
    let straight = W / 2. - R;
    let arc = R * std::f32::consts::FRAC_PI_2;
    let edge = H - 2. * R;
    let d = t * (2. * (straight + arc) + edge);
    if d < straight {
        vec2(W / 2. + d, 0.)
    } else if d < straight + arc {
        vec2(W - R, R) + Vec2::angled((d - straight - arc) / R) * R
    } else if d < straight + arc + edge {
        vec2(W, R + d - straight - arc)
    } else if d < straight + 2. * arc + edge {
        vec2(W - R, H - R) + Vec2::angled((d - straight - arc - edge) / R) * R
    } else {
        vec2(W / 2. + (1. - t) * (2. * (straight + arc) + edge), H)
    }
}

fn draw_scene(
    p: &Painter,
    origin: Pos2,
    time: f32,
    dark: bool,
    texture: &mut Option<TextureHandle>,
) {
    let scale = p.ctx().pixels_per_point();
    let origin = (origin * scale).round() / scale;
    let r = Rect::from_min_size(origin, (vec2(W, H) * scale).round() / scale);
    let ink = if dark {
        Color32::from_rgb(188, 217, 255)
    } else {
        Color32::from_rgb(64, 80, 165)
    };
    let gold = if dark {
        Color32::from_rgb(255, 212, 148)
    } else {
        Color32::from_rgb(206, 108, 45)
    };
    let cyan = if dark {
        Color32::from_rgb(118, 235, 237)
    } else {
        Color32::from_rgb(10, 131, 158)
    };
    let reveal = ease((time - 0.55) / 0.56);
    if reveal > 0. {
        let image = texture.get_or_insert_with(|| landscape(p.ctx()));
        expose(p, r, image.id(), reveal);
    }
    let opacity = 1. - ease((time - 0.65) / 0.43);
    if opacity > 0. {
        let trace =
            |delay: f32, duration: f32, width: f32, color: Color32, path: &dyn Fn(f32) -> Vec2| {
                let end = ease((time - delay) / duration);
                if end <= 0. {
                    return;
                }
                let steps = if duration < 0.23 { 18. } else { 148. };
                let n = (end * steps).ceil() as usize;
                let points: Vec<_> = (0..=n)
                    .map(|i| origin + path(i as f32 * end / n as f32))
                    .collect();
                let tip = points[n];
                p.add(Shape::line(
                    points,
                    Stroke::new(width, color.gamma_multiply(opacity)),
                ));
                if end < 1. && duration > 0.23 {
                    p.circle_filled(tip, 4., color.gamma_multiply(opacity * 0.13));
                    p.circle_filled(tip, 1.65, color.gamma_multiply(opacity));
                }
            };
        for sign in [-1., 1.] {
            trace(-0.047, 0.5, 1.5, ink, &|t| {
                let q = frame(t);
                vec2(W / 2. + sign * (q.x - W / 2.), q.y)
            });
        }
        // Interrupt the near bank where the river flows through it.
        let near = |x| vec2(x, ridges(x)[2]);
        trace(0.02, 0.32, 1.7, ink, &|t| near(t * 170.52));
        trace(0.21, 0.29, 1.7, ink, &|t| near(lerp(183.56..=W, t)));
        trace(0.08, 0.48, 1.65, cyan, &|t| {
            let x = lerp(W..=87., t);
            vec2(x, ridges(x)[1])
        });
        trace(0.13, 0.44, 1.4, gold, &|t| {
            let x = lerp(47.2..=163.2, t);
            vec2(x, ridges(x)[0])
        });
        trace(0.19, 0.39, 1.65, gold, &|t| {
            SUN + Vec2::angled(std::f32::consts::TAU * (t + 0.25)) * 16.
        });
        for i in 0..2 {
            trace(0.26 + 0.06 * i as f32, 0.36, 1.5, cyan, &|t| {
                vec2(stream(t)[i], waterline(t))
            });
        }
        for j in 0..7 {
            let dir = Vec2::angled(std::f32::consts::PI * (1. + j as f32 / 6.));
            trace(0.39 + 0.018 * j as f32, 0.16, 1.3, gold, &|t| {
                SUN + dir * (21. + t * if j % 2 == 0 { 6. } else { 3. })
            });
        }
    }
    // Two swifts sketched into the sky. They lift on the wash of colour.
    let lift = ease((time - 0.54) / 0.84);
    for (i, (x, y, size)) in [(60., 36., 10.), (87., 26., 7.)].into_iter().enumerate() {
        let phase = ease((time - 0.31 - i as f32 * 0.08) / 0.24);
        if phase <= 0. {
            continue;
        }
        let wing = 0.48 + 0.18 * (lift * std::f32::consts::TAU).sin();
        let at = origin + vec2(x + 18. * lift, y - 5. * lift);
        let color = ink.lerp_to_gamma(Color32::from_rgb(39, 51, 114), reveal);
        let points = (0..=24)
            .map(|step| {
                let t = step as f32 / 12. * phase - 1.;
                at + vec2(t, -wing * t.abs() * (2. - t.abs()) - 0.08 * t) * size
            })
            .collect();
        p.add(Shape::line(
            points,
            Stroke::new(1.55_f32, color.gamma_multiply(phase)),
        ));
    }
    if (0.93..1.44).contains(&time) {
        aurora::beam(p, r, (time - 0.93) / 0.51, R as u8);
    }
}

impl App {
    pub(super) fn opening(&mut self, c: &Context, bg: Color32, dark: bool) -> bool {
        let Some(animation) = &mut self.opening else {
            return false;
        };
        // After a slow or failed launch, hand back the normal sidebar,
        // connection diagnostics and retry UI even when no items arrived.
        let show_app = self.ready || self.connecting_since.elapsed() >= Duration::from_secs(5);
        let Some((time, fade)) = animation.sample(Instant::now(), show_app) else {
            self.opening = None;
            return false;
        };
        let animate = animation.animated;
        let canvas = c.screen_rect();
        let mut painter =
            c.layer_painter(LayerId::new(Order::Foreground, Id::new("gallery-opening")));
        painter.set_opacity(fade);
        // Leave the native title bar and all pointer events alone during the dissolve.
        if show_app {
            let clipped = painter.with_clip_rect(c.available_rect());
            if self.frost {
                frost::paint_field(c, dark, &clipped);
            } else {
                clipped.rect_filled(canvas, 0, bg);
            }
        }
        let t = if animate { time } else { 2. };
        let center = canvas.center() - vec2(0., 30.);
        let ink = c.style().visuals.text_color();
        let origin = center - vec2(W, H) * 0.5;
        draw_scene(&painter, origin, t, dark, &mut animation.art);
        for (i, letter) in ["时", "光", "相", "册"].iter().enumerate() {
            let shown = ease((t - 0.22 - i as f32 * 0.057) / 0.30);
            painter.text(
                center + vec2((i as f32 - 1.5) * 30., H * 0.5 + 36. + 7. * (1. - shown)),
                Align2::CENTER_CENTER,
                *letter,
                ui::heading(24.),
                ink.gamma_multiply(shown),
            );
        }
        if animate && (time < 1.45 || show_app) {
            c.request_repaint();
        } else {
            c.request_repaint_after(Duration::from_millis(200));
        }
        !show_app
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shorelines_meet_without_crossing_the_water() {
        for (x, side) in [(170.52, 0), (183.56, 1)] {
            let t = (ridges(x)[2] - waterline(0.)) / (H - waterline(0.));
            assert!((stream(t)[side] - x).abs() < 0.05);
        }
        assert!((ridges(47.2)[0] - ridges(47.2)[2]).abs() < 0.1);
        assert!((ridges(163.2)[0] - ridges(163.2)[1]).abs() < 0.1);
        assert!((ridges(87.)[1] - ridges(87.)[2]).abs() < 0.1);
    }
    #[test]
    fn both_halves_trace_continuously_to_the_bottom() {
        assert_eq!(frame(0.), vec2(W / 2., 0.));
        assert_eq!(frame(1.), vec2(W / 2., H));
        for i in 1..=500 {
            assert!((frame(i as f32 / 500.) - frame((i - 1) as f32 / 500.)).length() < 1.);
        }
    }
    fn sample_intro(animated: bool) -> Opening {
        Opening {
            animated,
            start: None,
            exit: None,
            art: None,
        }
    }
    #[test]
    fn warm_and_reduced_motion_skip_unneeded_frames() {
        let now = Instant::now();
        assert!(sample_intro(true).sample(now, true).is_none());
        let mut intro = sample_intro(false);
        assert!(intro.sample(now, false).is_some());
        assert!(intro.sample(now, true).is_none());
    }
    #[test]
    fn ready_interrupts_entry_and_dissolves_once() {
        let now = Instant::now();
        let mut intro = sample_intro(true);
        intro.sample(now, false);
        let ready = now + Duration::from_millis(40);
        assert_eq!(intro.sample(ready, true).unwrap().1, 1.);
        assert!(
            intro
                .sample(ready + Duration::from_millis(60), true)
                .unwrap()
                .1
                < 1.
        );
        assert!(intro
            .sample(ready + Duration::from_millis(130), true)
            .is_none());
    }
}
