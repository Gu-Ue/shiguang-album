//! A comparison lives only for the lifetime of the single-photo viewer.
use super::*;
use std::{
    io::Read,
    net::{Shutdown, TcpStream},
    sync::{mpsc, Arc, Mutex},
    thread,
};

pub(super) fn supported(p: &Photo) -> bool {
    !p.video
        && p.path.rsplit_once('.').is_some_and(|(_, ext)| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "jpeg" | "jpg" | "png" | "webp"
            )
        })
}
type Render = Result<(ColorImage, String), String>;
#[derive(Default)]
struct Link {
    closed: bool,
    socket: Option<TcpStream>,
}
struct Pending {
    link: Arc<Mutex<Link>>,
    rx: mpsc::Receiver<Render>,
}
impl Drop for Pending {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.link.lock() {
            guard.closed = true;
            if let Some(s) = guard.socket.take() {
                let _ = s.shutdown(Shutdown::Both);
            }
        }
    }
}

fn fetch(link: Arc<Mutex<Link>>, body: Value, token: String) -> Render {
    let error = "预览连接中断，请重新打开相册后重试";
    let socket =
        super::io::connect("/api/scenery-preview", Some(&body), &token).map_err(|_| error)?;
    {
        let mut guard = link.lock().map_err(|_| error)?;
        if guard.closed {
            return Err("已取消".into());
        }
        guard.socket = Some(socket.try_clone().map_err(|_| error)?);
    }
    socket
        .set_read_timeout(Some(Duration::from_secs(375)))
        .map_err(|_| error)?;
    let mut raw = Vec::new();
    socket
        .take(32 * 1024 * 1024)
        .read_to_end(&mut raw)
        .map_err(|_| error)?;
    let i = raw.windows(4).position(|w| w == b"\r\n\r\n").ok_or(error)? + 4;
    let data = &raw[i..];
    if !(raw.starts_with(b"HTTP/1.0 200 ") || raw.starts_with(b"HTTP/1.1 200 ")) {
        let msg = serde_json::from_slice::<Value>(data)
            .ok()
            .and_then(|v| v["error"].as_str().map(str::to_owned));
        return Err(msg.unwrap_or("请重启相册后台后再试".into()));
    }
    unpack(data)
}
fn unpack(data: &[u8]) -> Render {
    let err = "未收到完整的对比图";
    let n = data.iter().position(|x| *x == b'\n').ok_or(err)?;
    let meta: Value = serde_json::from_slice(&data[..n]).map_err(|_| err)?;
    let label = match meta["method"].as_str() {
        Some("strong") => "C 细节加强".to_owned(),
        Some("balanced") => "B 自然增强".to_owned(),
        Some("basic") => format!("基础轻锐化  ·  {}", st(&meta["message"])),
        _ => return Err(err.into()),
    };
    let png = &data[n + 1..];
    let (w, h) =
        image::ImageReader::with_format(std::io::Cursor::new(png), image::ImageFormat::Png)
            .into_dimensions()
            .map_err(|_| err)?;
    if w < 2 || w % 2 != 0 || w > 4096 || h == 0 || h > 2048 {
        return Err(err.into());
    }
    let im = image::load_from_memory_with_format(png, image::ImageFormat::Png).map_err(|_| err)?;
    Ok((
        ColorImage::from_rgb([w as usize, h as usize], &im.into_rgb8()),
        label,
    ))
}

pub(super) struct Preview {
    id: String,
    version: String,
    model: bool,
    strong: bool,
    local: bool,
    center: [f32; 2],
    split: f32,
    pending: Option<Pending>,
    result: Option<TextureHandle>,
    note: String,
}
impl Preview {
    pub(super) fn new(id: String, version: String, model: bool) -> Self {
        Self {
            id,
            version,
            model,
            strong: true,
            local: true,
            center: [0.5, 0.5],
            split: 0.5,
            pending: None,
            result: None,
            note: String::new(),
        }
    }
    pub(super) fn matches(&self, p: &Photo) -> bool {
        self.id == p.id && self.version == p.version
    }
    fn request(&self) -> Value {
        json!({"id":self.id,"version":self.version,"strength":if self.strong{"strong"}else{"balanced"},"center":self.local.then_some(self.center)})
    }
    fn reset(&mut self) {
        self.pending = None;
        self.result = None;
        self.note.clear();
        self.split = 0.5;
    }
    fn begin(&mut self, c: &Context, token: &str) {
        self.reset();
        let (tx, rx) = mpsc::channel();
        let link = Arc::new(Mutex::new(Link::default()));
        self.pending = Some(Pending {
            link: link.clone(),
            rx,
        });
        let (body, token, ctx) = (self.request(), token.to_owned(), c.clone());
        thread::spawn(move || {
            let _ = tx.send(fetch(link, body, token));
            ctx.request_repaint();
        });
    }
    fn poll(&mut self, c: &Context) {
        if let Some(job) = self.pending.as_ref() {
            let response = match job.rx.try_recv() {
                Ok(r) => r,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(_) => Err("本次预览中断".to_owned()),
            };
            self.pending = None;
            match response {
                Ok((img, text)) => {
                    self.result = Some(c.load_texture("scenery-pair", img, TextureOptions::LINEAR));
                    self.note = text;
                }
                Err(e) => self.note = e,
            }
        }
    }
    pub(super) fn show(&mut self, c: &Context, images: &mut Images, token: &str) -> bool {
        self.poll(c);
        let mut close = c.input(|i| i.key_pressed(Key::Escape));
        CentralPanel::default().show(c, |u| {
            u.horizontal_wrapped(|u| {
                close |= u.button("‹ 返回照片").clicked();
                u.heading("画质增强");
                u.label("风景截图  ·  本机预览  ·  不保存");
            });
            u.add_space(6.);
            let busy = self.pending.is_some();
            let old = (self.local, self.strong);
            u.horizontal_wrapped(|u| {
                u.add_enabled_ui(!busy, |u| {
                    u.selectable_value(&mut self.local, true, "局部");
                    u.selectable_value(&mut self.local, false, "整图");
                    u.separator();
                    if self.model {
                        u.selectable_value(&mut self.strong, true, "C 细节加强");
                        u.selectable_value(&mut self.strong, false, "B 自然增强");
                    } else {
                        u.label("未安装 AI 模型 · 仅基础轻锐化");
                    }
                });
                if old != (self.local, self.strong) {
                    self.reset();
                }
                if busy {
                    u.spinner();
                    u.label("正在处理…");
                    if u.button("取消").clicked() {
                        self.reset();
                        self.note = "已取消".into();
                    }
                } else if self.result.is_some() {
                    if u.button(if self.local {
                        "重新选区"
                    } else {
                        "返回原图"
                    })
                    .clicked()
                    {
                        self.reset();
                    }
                } else if u.button("开始预览").clicked() {
                    self.begin(c, token);
                }
            });
            if self.result.is_some() {
                u.label(format!(
                    "拖动分界线比较    左侧 普通放大    右侧 {}",
                    self.note
                ));
            } else if !self.note.is_empty() {
                u.label(&self.note);
            } else {
                u.label(if self.local {
                    "点选照片中的位置，预览附近 160 × 160 像素。"
                } else {
                    "按 2 倍处理，整图预览最长边 2048 像素。大图需要更多时间。"
                });
            }
            u.add_space(6.);
            let (area, _) = u.allocate_exact_size(u.available_size(), Sense::hover());
            let painter = u.painter_at(area);
            painter.rect_filled(area, 6, Color32::from_gray(24));
            let fit = |size: Vec2| {
                Rect::from_center_size(area.center(), size * (area.size() / size).min_elem())
            };
            if let Some(tex) = &self.result {
                let r = fit(tex.size_vec2() * vec2(0.5, 1.));
                let response = u
                    .interact(r, Id::new("scenery-wipe"), Sense::click_and_drag())
                    .on_hover_cursor(CursorIcon::ResizeHorizontal);
                if let Some(p) = response.interact_pointer_pos() {
                    self.split = ((p.x - r.left()) / r.width()).clamp(0., 1.);
                }
                let x = r.left() + r.width() * self.split;
                for (lo, hi, offset) in [(r.left(), x, 0.), (x, r.right(), 0.5)] {
                    let clip = Rect::from_min_max(pos2(lo, r.top()), pos2(hi, r.bottom()));
                    painter.with_clip_rect(clip).image(
                        tex.id(),
                        r,
                        Rect::from_min_max(pos2(offset, 0.), pos2(offset + 0.5, 1.)),
                        Color32::WHITE,
                    );
                }
                painter.vline(x, r.y_range(), Stroke::new(2.0_f32, Color32::WHITE));
                painter.circle_filled(pos2(x, r.center().y), 6., Color32::WHITE);
            } else {
                let path = format!("/thumb/{}", images.versioned(&self.id));
                if let Some((tex, size)) = images.image(path) {
                    let r = fit(size);
                    painter.image(
                        tex,
                        r,
                        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                        Color32::WHITE,
                    );
                    if self.local {
                        if !busy {
                            let response = u
                                .interact(r, Id::new("scenery-point"), Sense::click_and_drag())
                                .on_hover_cursor(CursorIcon::Crosshair);
                            if let Some(p) = response.interact_pointer_pos() {
                                let pos = (r.clamp(p) - r.min) / r.size();
                                self.center = [pos.x, pos.y];
                            }
                        }
                        let at = r.min + r.size() * vec2(self.center[0], self.center[1]);
                        for (w, col) in [(4., Color32::BLACK), (2.0_f32, Color32::WHITE)] {
                            painter.circle_stroke(at, 12., Stroke::new(w, col));
                        }
                    }
                }
            }
        });
        close
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn starts_idle_with_local_c_and_switches_to_full_b() {
        let mut p = Preview::new("id".into(), "rev".into(), true);
        assert!(p.pending.is_none() && p.result.is_none());
        assert_eq!(
            p.request(),
            json!({"id":"id","version":"rev","strength":"strong","center":[0.5,0.5]})
        );
        p.local = false;
        p.strong = false;
        assert_eq!(p.request()["strength"], "balanced");
        assert_eq!(p.request()["center"], Value::Null);
    }
    #[test]
    fn wipe_drag_and_escape_without_network() {
        for (width, height) in [(900., 600.), (1280., 800.)] {
            for scale in [1.0, 1.25] {
                for dark in [false, true] {
                    let ctx = Context::default();
                    ctx.set_visuals(if dark {
                        Visuals::dark()
                    } else {
                        Visuals::light()
                    });
                    ctx.set_pixels_per_point(scale);
                    let mut images = Images::new(ctx.clone());
                    let mut p = Preview::new("test".into(), "rev".into(), dark);
                    let mut packet = b"{\"method\":\"basic\",\"message\":\"no model\"}\n".to_vec();
                    let mut bytes = std::io::Cursor::new(Vec::new());
                    image::RgbImage::new(128, 64)
                        .write_to(&mut bytes, image::ImageFormat::Png)
                        .unwrap();
                    packet.extend(bytes.into_inner());
                    let (image, label) = unpack(&packet).unwrap();
                    assert!(label.contains("基础"));
                    p.result = Some(ctx.load_texture("test", image, TextureOptions::LINEAR));
                    p.note = label;
                    let size = vec2(width, height) / scale;
                    let mut close = false;
                    let pos = pos2(size.x * 0.58, size.y * 0.6);
                    for events in [
                        vec![],
                        vec![Event::PointerMoved(pos)],
                        vec![Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed: true,
                            modifiers: Modifiers::NONE,
                        }],
                        vec![Event::PointerMoved(pos + vec2(38., 0.))],
                        vec![Event::Key {
                            key: Key::Escape,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers: Modifiers::NONE,
                        }],
                    ] {
                        let raw = RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                            events,
                            ..Default::default()
                        };
                        let _ = ctx.run(raw, |c| close = p.show(c, &mut images, ""));
                    }
                    assert!(
                        p.split > 0.60 && p.pending.is_none() && close,
                        "split {}, close {}",
                        p.split,
                        close
                    );
                    p.reset();
                    assert!(p.result.is_none() && p.note.is_empty());
                }
            }
        }
    }
    #[test]
    fn rejects_truncated_or_unidentified_result() {
        assert!(unpack(b"{}\n").is_err());
        assert!(unpack(b"{\"method\":\"strong\"}\ninvalid").is_err());
    }
}
