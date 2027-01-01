//! Independent window, using the exact session and controls from the album.
use super::*;
use std::{
    io::{Read, Write},
    process::{Command, Stdio},
};

pub fn open(root: &str, photo: &Photo, volume: f32, style:(bool,bool,usize)) -> std::io::Result<()> {
    let mut child = Command::new(std::env::current_exe()?)
        .arg("--player")
        .stdin(Stdio::piped())
        .spawn()?;
    let input = json!({"root":root,"path":photo.path,"name":photo.name,"video":true,
        "id":photo.id,"size":photo.size,"version":photo.version,"volume":volume,"style":style});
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
    glass: bool,
    aurora: bool,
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
fn movie_double_click(u:&mut Ui,r:Rect,ready:bool)->bool {
    ready && u.interact(r,Id::new("movie surface"),Sense::click())
        .double_clicked_by(PointerButton::Primary)
}

#[test]
fn fullscreen_gesture_requires_two_primary_clicks_on_ready_video() {
    for (ready,button,inside,expected) in [
        (true,PointerButton::Primary,true,1),
        (false,PointerButton::Primary,true,0),
        (true,PointerButton::Secondary,true,0),
        (true,PointerButton::Primary,false,0),
    ] {
        let c=Context::default();
        let pos=pos2(160.,if inside{150.}else{30.});
        let mut count=0;
        for press in [None,Some(true),Some(false),Some(true),Some(false)] {
            let mut events=vec![Event::PointerMoved(pos)];
            if let Some(pressed)=press {
                events.push(Event::PointerButton{pos,button,pressed,modifiers:Modifiers::NONE});
            }
            let _=c.run(RawInput{events,..Default::default()},|c|{
                CentralPanel::default().show(c,|u|{
                    let r=Rect::from_min_size(pos2(0.,64.),vec2(640.,360.));
                    if movie_double_click(u,r,ready){count+=1;}
                });
            });
        }
        assert_eq!(count,expected);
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
        let dark=c.style().visuals.dark_mode;
        let bar=if self.fullscreen{Color32::BLACK}else if self.glass{
            frost::backdrop(c,dark);
            Color32::TRANSPARENT
        }else if self.aurora{aurora::colors(dark).0}else{c.style().visuals.extreme_bg_color};
        let active=self.session.as_ref().is_some_and(|s|s.compatible());
        if !self.fullscreen {
        TopBottomPanel::top("player").exact_height(62.).show_separator_line(false)
            .frame(Frame::new().inner_margin(10).fill(bar))
            .show(c, |u| {
                viewer::cinema_style(u);
                u.horizontal_centered(|u| {
                    u.add_space(6.);
                    let width=(u.available_width()-238.).max(40.);
                    u.add_sized([width,38.],Label::new(&self.item.name).truncate().halign(Align::Min));
                    let r=Rect::from_min_size(u.cursor().min,vec2(218.,42.));
                    viewer::surface(u,r,21);
                    u.add_space(1.);
                    for (label,convert) in [("原始播放",false),("兼容播放",true)]{
                        if u.add_sized([96.,34.],viewer::tool(u,label,15.,self.session.is_some() && active==convert)).clicked(){
                            self.start(convert);
                        }
                    }
                });
            });
        }
        if let Some(s) = &self.session {
            if c.input(|i| i.key_pressed(Key::Space)) {
                s.send(native_video::Command::Toggle)
            }
            expand |= viewer::controls(c, bar, s, &mut self.volume, self.fullscreen,1.,false).1;
        }
        CentralPanel::default().frame(Frame::new().fill(bar)).show(c, |u| {
            let r = u.max_rect();
            let Some(s) = &mut self.session else {
                u.centered_and_justified(|u| u.label(self.message));
                return;
            };
            let ready = s.state.length > 0.;
            // Keep controls and the title bar outside the movie's double-click target.
            expand |= movie_double_click(u,r,ready);
            let rect = r * c.pixels_per_point();
            let area=[
                rect.min.x as i32,
                rect.min.y as i32,
                rect.width() as i32,
                rect.height() as i32,
            ];
            s.layout(ready.then_some(crate::video_host::Surface{bounds:s.state.fit(area),menu:None,radius:if self.fullscreen{0}else{(14.*c.pixels_per_point()).round() as i32}}));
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
        if expand {
            self.fullscreen = !self.fullscreen;
            viewer::set_movie_fullscreen(c,self.fullscreen);
        }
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
            let style=&value["style"];
            let glass=style[1].as_bool().unwrap_or(false);
            let aurora=style[0].as_bool().unwrap_or(false);
            App::palette(&cc.egui_ctx,aurora,n(&style[2]).min(2));
            frost::style(&cc.egui_ctx,glass);
            let mut app = Window {
                glass,aurora,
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
