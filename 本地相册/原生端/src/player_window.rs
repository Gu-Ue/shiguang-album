//! Independent window, using the exact session and controls from the album.
use super::*;
use std::{
    io::{Read, Write},
    process::{Command, Stdio},
};

pub fn open(root: &str, photo: &Photo, volume: f32) -> std::io::Result<()> {
    let mut child = Command::new(std::env::current_exe()?)
        .arg("--player")
        .stdin(Stdio::piped())
        .spawn()?;
    let input = json!({"root":root,"path":photo.path,"name":photo.name,"video":true,
        "id":photo.id,"size":photo.size,"version":photo.version,"volume":volume});
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.to_string().as_bytes())
}

struct Window {
    root: String,
    item: Photo,
    hwnd: isize,
    session: Option<native_video::Session>,
    volume: f32,
    fullscreen: bool,
    message: &'static str,
}
impl Window {
    fn start(&mut self, convert: bool) {
        self.session = None;
        self.session = native_video::Session::start(
            self.hwnd,
            self.root.clone(),
            &self.item,
            self.volume,
            convert,
        );
        self.message = "无法创建原生播放窗口";
    }
}
impl eframe::App for Window {
    fn update(&mut self, c: &Context, _: &mut eframe::Frame) {
        let mut expand = c.input(|i| i.key_pressed(Key::F));
        if c.input(|i| i.key_pressed(Key::Escape)) {
            if self.fullscreen {
                expand = true
            } else {
                c.send_viewport_cmd(ViewportCommand::Close)
            }
        }
        if let Some(s) = &mut self.session {
            if let Err(e) = s.update() {
                self.message = e.message();
                self.session = None;
            }
        }
        let bar = c.style().visuals.panel_fill;
        TopBottomPanel::top("player")
            .frame(Frame::new().inner_margin(10).fill(bar))
            .show(c, |u| {
                u.horizontal(|u| {
                    if u.button("原始播放").clicked() {
                        self.start(false)
                    }
                    if u.button("兼容播放").clicked() {
                        self.start(true)
                    }
                    u.add(Label::new(&self.item.name).truncate());
                });
            });
        if let Some(s) = &self.session {
            if c.input(|i| i.key_pressed(Key::Space)) {
                s.send(native_video::Command::Toggle)
            }
            expand |= viewer::controls(c, bar, s, &mut self.volume, self.fullscreen).1;
        }
        if expand {
            self.fullscreen = !self.fullscreen;
            c.send_viewport_cmd(ViewportCommand::Fullscreen(self.fullscreen));
        }
        CentralPanel::default().show(c, |u| {
            let r = u.max_rect();
            let Some(s) = &mut self.session else {
                u.centered_and_justified(|u| u.label(self.message));
                return;
            };
            let ready = s.state.length > 0.;
            let rect = r * c.pixels_per_point();
            s.layout(ready.then_some([
                rect.min.x as i32,
                rect.min.y as i32,
                rect.width() as i32,
                rect.height() as i32,
            ]));
            c.request_repaint_after(Duration::from_millis(if ready && s.state.playing {
                42
            } else {
                100
            }));
            if !ready {
                if s.compatible() {
                    if viewer::cancel_button(u, r) {
                        self.session = None;
                        self.message = "已取消兼容播放";
                    }
                } else {
                    u.centered_and_justified(|u| u.label("正在打开视频…"));
                }
            }
        });
    }
}

pub fn run() {
    let mut buf = Vec::new();
    if std::io::stdin()
        .take(1024 * 1024)
        .read_to_end(&mut buf)
        .is_err()
    {
        return;
    }
    let Ok(value) = serde_json::from_slice::<Value>(&buf) else {
        return;
    };
    let item = Photo::new(&value);
    if !item.video {
        return;
    }
    let root = st(&value["root"]);
    let volume = value["volume"].as_f64().unwrap_or(0.7).clamp(0., 1.) as f32;
    let viewport = ViewportBuilder::default()
        .with_inner_size([960., 630.])
        .with_min_inner_size([650., 360.]);
    let opt = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let _ = eframe::run_native(
        "时光相册 · 视频",
        opt,
        Box::new(move |cc| {
            let mut app = Window {
                item,
                root,
                hwnd: App::configure_window(cc),
                volume,
                session: None,
                fullscreen: false,
                message: "",
            };
            app.start(false);
            Ok(Box::new(app))
        }),
    );
}
