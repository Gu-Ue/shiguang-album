use super::*;
use std::{
    io::{Read, Write},
    net::TcpStream,
    os::windows::process::CommandExt,
    sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc, Mutex},
    thread,
};
pub fn base() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        for p in exe.ancestors().skip(1).take(5) {
            if p.join("app.py").is_file() && p.join("原生端").is_dir() {
                return p.to_owned();
            }
        }
    }
    // A detached release must never start a service in the builder's gallery.
    #[cfg(debug_assertions)]
    return PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_owned();
    #[cfg(not(debug_assertions))]
    panic!("请从本地相册目录内启动原生版");
}
pub fn prefs() -> PathBuf {
    base().join("原生端/preferences.json")
}
pub(super) fn connect(path: &str, post: Option<&Value>, token: &str) -> std::io::Result<TcpStream> {
    let mut s = TcpStream::connect_timeout(
        &std::net::SocketAddr::from(([127, 0, 0, 1], 18764)),
        Duration::from_millis(180),
    )?;
    s.set_read_timeout(Some(Duration::from_secs(100)))?;
    let body = post.map(Value::to_string).unwrap_or_default();
    let method = if post.is_some() { "POST" } else { "GET" };
    write!(s,"{method} {path} HTTP/1.0\r\nHost: 127.0.0.1:18764\r\nOrigin: http://127.0.0.1:18764\r\nX-Album-Token: {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len())?;
    Ok(s)
}
fn data(path: &str, post: Option<&Value>, token: &str) -> Result<Vec<u8>, String> {
    let mut s = connect(path, post, token).map_err(|e| e.to_string())?;
    let mut b = Vec::new();
    s.read_to_end(&mut b).map_err(|e| e.to_string())?;
    let i = b
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or("连接中断")?
        + 4;
    let ok = b.starts_with(b"HTTP/1.0 200") || b.starts_with(b"HTTP/1.1 200");
    b.drain(..i);
    if !ok {
        return Err(serde_json::from_slice::<Value>(&b)
            .ok()
            .and_then(|v| v["error"].as_str().map(String::from))
            .unwrap_or("请求未完成".into()));
    }
    Ok(b)
}
pub fn api(path: &str, post: Option<&Value>, token: &str) -> Result<Value, String> {
    if path=="library" && post.is_none() {
        let mut result=api("library?limit=1500",None,token)?;
        let total=result["total"].as_u64().unwrap_or(0) as usize;
        let rev=result["revision"].as_u64().unwrap_or(0);
        let items=result["items"].as_array_mut().ok_or("目录不完整")?;
        while items.len()<total {
            let mut page=api(&format!("library?limit=1500&offset={}&revision={rev}",items.len()),None,token)?;
            let next=page.get_mut("items").and_then(Value::as_array_mut).filter(|p|!p.is_empty()).ok_or("请刷新目录")?;
            items.append(next);
        }
        return Ok(result)
    }
    serde_json::from_slice(&data(&format!("/api/{path}"), post, token)?).map_err(|e| e.to_string())
}
fn backend_python(root: &std::path::Path) -> PathBuf {
    // An installed gallery must never pick up a different machine's runtime.
    if root.join("部署配置.json").is_file() || root.join("setup_album.py").is_file() {
        return root.join(".env/Scripts/pythonw.exe");
    }
    std::env::var_os("ALBUM_PYTHON").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("pythonw.exe"))
}

#[test]
fn deployed_backend_stays_in_its_own_environment() {
    let dir = std::env::temp_dir().join(format!("album-runtime-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let config = dir.join("部署配置.json");
    std::fs::write(&config, b"{}").unwrap();
    let python = backend_python(&dir);
    std::fs::remove_file(config).unwrap();
    std::fs::remove_dir(&dir).unwrap();
    assert_eq!(python, dir.join(".env/Scripts/pythonw.exe"));
}

pub fn session() {
    thread::spawn(|| {
        let mut tries = 0;
        loop {
            if let Ok(mut s) = connect("/api/session", None, "") {
                let mut b = [0; 1024];
                while s.read(&mut b).unwrap_or(0) > 0 {}
                tries = 0;
                thread::sleep(Duration::from_millis(250));
                continue;
            } else if tries == 0 {
                let _ = std::process::Command::new(backend_python(&base()))
                    .arg(base().join("app.py"))
                    .arg("--no-browser")
                    .current_dir(base())
                    .creation_flags(0x08000000)
                    .spawn();
            }
            tries = (tries + 1) % 40;
            thread::sleep(Duration::from_millis(500))
        }
    });
}
pub struct Client {
    tx: mpsc::Sender<(String, Option<Value>)>,
    pub rx: mpsc::Receiver<(String, Result<Value, String>)>,
}
impl Client {
    #[cfg(test)]
    pub(super) fn disconnected()->Self {
        Self {tx:mpsc::channel().0,rx:mpsc::channel().1}
    }
    pub fn new(ctx: Context) -> Self {
        let (tx, commands) = mpsc::channel::<(String, Option<Value>)>();
        let (out, rx) = mpsc::channel();
        thread::spawn(move || {
            let mut token = String::new();
            for (op, arg) in commands {
                let result = if op=="annotation" {
                    api("studio",arg.as_ref(),&token).and_then(|mut v|{
                        if !flag(&v["ok"]) || v["operation"]!="edit" {
                            return Err("未收到保存确认，请刷新后核对".into());
                        }
                        v["applied"]=arg.unwrap_or_default();
                        Ok(v)
                    })
                } else {api(&op, arg.as_ref(), &token)};
                if op == "library" {
                    if let Ok(v) = &result {
                        token = st(&v["token"]);
                    }
                }
                let _ = out.send((op, result));
                ctx.request_repaint();
            }
        });
        Self { tx, rx }
    }
    pub fn get(&self, path: &str) {
        let _ = self.tx.send((path.into(), None));
    }
    pub fn post(&self, path: &str, arg: Value) {
        let _ = self.tx.send((path.into(), Some(arg)));
    }
}
fn decode(path: &str) -> Option<ColorImage> {
    use image::ImageDecoder;
    let b = data(path, None, "").ok()?;
    let mut d = image::ImageReader::new(std::io::Cursor::new(b))
        .with_guessed_format()
        .ok()?
        .into_decoder()
        .ok()?;
    let orientation = d.orientation().ok();
    let mut im = image::DynamicImage::from_decoder(d).ok()?;
    if let Some(o) = orientation {
        im.apply_orientation(o)
    }
    if im.width().max(im.height()) > 8192 {
        im = im.thumbnail(8192, 8192)
    }
    Some(photo_pixels(im))
}

fn photo_pixels(im: image::DynamicImage) -> ColorImage {
    let size = [im.width() as usize, im.height() as usize];
    // Opaque JPEGs already have the exact RGB bytes needed by the texture.
    if let Some(rgb) = im.as_rgb8() {
        ColorImage::from_rgb(size, rgb.as_raw())
    } else {
        ColorImage::from_rgba_unmultiplied(size, &im.into_rgba8())
    }
}
type Job = (String, u64);
struct Animation {
    rx: mpsc::Receiver<(ColorImage, Duration)>,
    due: Instant,
    texture: Option<TextureHandle>,
}
pub struct ThumbMeta {
    pub tint: ColorImage,
    pub texture: Option<TextureHandle>,
    pub trim: [u8;4],
}

// A screenshot can carry a narrow, uniform dark rim. Only the fill-mode
// thumbnail changes its sampling rectangle. Keep source/fit/face UVs intact.
fn thumbnail_rim(image: &ColorImage) -> [u8;4] {
    let [w,h] = image.size;
    if w.min(h) < 144 { return [0;4]; }
    std::array::from_fn(|edge| {
        let (span, depth) = if edge%2 == 0 {(h,w)} else {(w,h)};
        let limit = (depth/100).min(5);
        for d in 0..=limit {
            let mut lo=255;
            let mut hi=0;
            let mut bright=0;
            for j in 1..=16 {
                let p=span*j/17;
                let (x,y)=match edge {0=>(d,p),1=>(p,d),2=>(w-1-d,p),_=>(p,h-1-d)};
                let c=image[(x,y)];
                let l=(c.r() as u16 + 2*c.g() as u16 + c.b() as u16)/4;
                lo=lo.min(l);
                hi=hi.max(l);
                bright+=usize::from(l>=100);
                if d==0 && (hi>55 || hi-lo>22) {return 0;}
            }
            if hi>55 || hi-lo>22 {
                return if d>=2 && bright>=14 && hi-lo>=24 {d as u8} else {0};
            }
        }
        0
    })
}

#[test]
fn trim_only_narrow_dark_bands_with_a_clear_change_on_all_edges() {
    let mut im=ColorImage::new([480,436],Color32::from_gray(26));
    assert_eq!(thumbnail_rim(&im),[0;4]);
    for y in 3..432 { for x in 2..477 {
        im[(x,y)]=Color32::from_gray(153+((x+y)%96) as u8);
    }}
    assert_eq!(thumbnail_rim(&im),[2,3,3,4]);
    for x in 0..480 { im[(x,0)]=Color32::WHITE; }
    assert_eq!(thumbnail_rim(&im),[2,0,3,4]);
}
pub struct Images {
    pub mask_docs: bool,
    pub documents: HashSet<String>,
    pub previews: motion::Previews,
    pub versions: HashMap<String, String>,
    pub enhanced: HashMap<String, String>,
    gif: Option<Animation>,
    cache: HashMap<String, (TextureHandle, u64)>,
    pub mist: HashMap<String, ThumbMeta>,
    check_budget: bool,
    fail: HashSet<String>,
    pending: HashMap<String, u64>,
    stopped: Arc<AtomicBool>,
    queue: Arc<Mutex<Vec<Job>>>,
    workers: Vec<thread::Thread>,
    rx: mpsc::Receiver<(String, Option<ColorImage>)>,
    frame: u64,
    pub full: String,
    other: String,
    pub requested_at: Instant,
}
impl Images {
    pub fn masked(&self,id:&str)->bool {
        self.mask_docs && !self.documents.is_empty() && self.documents.contains(id.split_once('?').map_or(id,|x|x.0))
    }
    pub fn versioned(&self, key: &str) -> String {
        self.resource("", key)
    }
    // Keep the hot thumbnail path to one allocation, even with a version suffix.
    pub fn resource(&self, prefix: &str, key: &str) -> String {
        let mut path = self.original(prefix, key);
        if let Some(ticket) = self.enhanced.get(key) {
            path.push_str("&enhanced=");
            path.push_str(ticket);
        }
        path
    }
    pub fn original(&self, prefix: &str, key: &str) -> String {
        let stamp = if key.starts_with("review-") { None } else {
            Some(self.versions.get(key).map(String::as_str).filter(|s| !s.is_empty()).unwrap_or("unknown"))
        };
        let mut path=String::with_capacity(prefix.len()+key.len()+stamp.map_or(0, |s|s.len()+3));
        path.push_str(prefix);
        path.push_str(key);
        if let Some(s)=stamp {path.push_str("?v=");path.push_str(s);}
        path
    }
    pub fn new(ctx: Context) -> Self {
        Self::with_workers(ctx, 3)
    }
    pub(super) fn with_workers(ctx: Context, count: usize) -> Self {
        let queue = Arc::new(Mutex::new(Vec::<Job>::new()));
        let (tx, rx) = mpsc::sync_channel(5);
        let mut workers = vec![];
        let stopped = Arc::new(AtomicBool::new(false));
        for _ in 0..count {
            let (q, tx, c) = (queue.clone(), tx.clone(), ctx.clone());
            let shutdown = stopped.clone();
            let handle = thread::spawn(move || loop {
                if shutdown.load(Ordering::Acquire) {
                    break;
                }
                let job = q.lock().unwrap().pop();
                if let Some((path, _)) = job {
                    let im = decode(&path);
                    if tx.send((path, im)).is_err() {
                        break;
                    }
                    c.request_repaint();
                } else {
                    thread::park();
                }
            });
            workers.push(handle.thread().clone());
        }
        Self {
            mask_docs:true,
            documents:HashSet::new(),
            gif: None,
            versions: HashMap::new(),
            enhanced: HashMap::new(),
            cache: HashMap::new(),
            mist:HashMap::new(),
            check_budget: false,
            queue,
            workers,
            stopped,
            rx,
            pending: Default::default(),
            fail: Default::default(),
            previews: Default::default(),
            frame: 0,
            full: String::new(),
            other: String::new(),
            requested_at: Instant::now(),
        }
    }
    pub fn update(&mut self, c: &Context) {
        self.frame += 1;
        for (p, im) in self.rx.try_iter() {
            let recent = self.pending.remove(&p).is_some_and(|last| last + 1 >= self.frame);
            if !recent || (!p.starts_with("/thumb/") && p != self.full && p != self.other) {
                continue;
            }
            if let Some(im) = im {
                if p.starts_with("/thumb/") {
                    self.check_budget=true;
                    // Only retain 36 coarse colour samples. Upload on demand under the floating toolbar.
                    let mut tiny=ColorImage::new([6,6],Color32::TRANSPARENT);
                    for y in 0..6 {for x in 0..6 {
                        let mut rgb=[0u32;3];
                        for j in 0..4 {for i in 0..4 {
                            let v=im[((x*8+i*2+1)*im.width()/48,(y*8+j*2+1)*im.height()/48)];
                            rgb[0]+=v.r() as u32;rgb[1]+=v.g() as u32;rgb[2]+=v.b() as u32;
                        }}
                        tiny[(x,y)]=Color32::from_rgb((rgb[0]/16) as u8,(rgb[1]/16) as u8,(rgb[2]/16) as u8);
                    }}
                    self.mist.insert(p.clone(),ThumbMeta{tint:tiny,texture:None,trim:thumbnail_rim(&im)});
                }
                self.cache.insert(
                    p,
                    (
                        c.load_texture("photo", im, TextureOptions::LINEAR),
                        self.frame,
                    ),
                );
            } else {
                self.fail.insert(p);
            }
        }
    }
    // Every visible cell refreshes its stamp. Drop obsolete queued reads before
    // waking workers. A decode already running is allowed to finish safely.
    pub fn finish_frame(&mut self) {
        if !self.pending.is_empty() {
            let mut q = self.queue.lock().unwrap();
            q.retain(|(path, _)| {
                let keep = self.pending.get(path) == Some(&self.frame);
                if !keep {
                    self.pending.remove(path);
                }
                keep
            });
            let wake = q.len();
            drop(q);
            for w in self.workers.iter().take(wake) {
                w.unpark();
            }
        }
        if self.check_budget {
            self.trim_thumbnails();
        }
    }
    // Keep nearby rows for a quick scroll back. Only inspect GPU sizes on
    // arrivals, or while the visible set alone exceeds the soft budget.
    fn trim_thumbnails(&mut self) {
        const BYTES: usize = 40 * 1024 * 1024;
        const COUNT: usize = 110;
        let mut count = 0;
        let mut bytes = 0;
        let mut older = Vec::new();
        for (path, (texture, stamp)) in &self.cache {
            if !path.starts_with("/thumb/") { continue; }
            count += 1;
            let size = texture.byte_size();
            bytes += size;
            if *stamp != self.frame {
                older.push((*stamp, path, size));
            }
        }
        self.check_budget = count > COUNT || bytes > BYTES;
        if !self.check_budget { return; }
        older.sort_unstable();
        let mut evict = Vec::new();
        for (_, path, size) in older {
            evict.push(path.clone());
            count -= 1;
            bytes -= size;
            if count <= COUNT && bytes <= BYTES { break; }
        }
        for path in evict {
            self.cache.remove(&path);self.mist.remove(&path);
        }
        self.check_budget = count > COUNT || bytes > BYTES;
    }
    pub fn set_pair(&mut self, left: &str, right: &str) {
        if self.full == left && self.other == right { return; }
        self.full = left.into();
        self.other = right.into();
        self.cache.retain(|p, _| p.starts_with("/thumb/") || p == left || p == right);
    }
    // Keep the viewer's fitted image only until this exact original is ready.
    pub(super) fn enhancement_source(&mut self, key: &str) -> Option<(TextureId, Vec2)> {
        let id = self.original("", key);
        self.full_with_fit(&id)
    }
    pub(super) fn full_with_fit(&mut self, id:&str) -> Option<(TextureId, Vec2)> {
        let full = format!("/media/{id}");
        let source = self.image(full.clone());
        let previous = if self.full == full { &self.other } else { &self.full };
        let keep_fit = source.is_none() && !self.failed(&full)
            && previous.strip_prefix("/fit/").and_then(|s| s.split_once('/'))
                .is_some_and(|(_, photo)| photo == id)
            && self.cache.contains_key(previous);
        if keep_fit {
            let fit = previous.clone();
            self.set_pair(&full, &fit);
            self.image(fit)
        } else {
            self.set_pair(&full, "");
            source
        }
    }
    pub fn clear_large(&mut self) {
        self.other.clear();
        self.gif = None;
        self.full.clear();
        self.cache.retain(|p, _| p.starts_with("/thumb/"));
        let mut q = self.queue.lock().unwrap();
        q.retain(|(p, _)| {
            if !p.starts_with("/thumb/") {
                self.pending.remove(p);
                false
            } else {
                true
            }
        });
    }
    pub fn image(&mut self, p: String) -> Option<(TextureId, Vec2)> {
        if let Some((t, f)) = self.cache.get_mut(&p) {
            *f = self.frame;
            return Some((t.id(), t.size_vec2()));
        }
        if !self.fail.contains(&p) {
            if let Some(last) = self.pending.get_mut(&p) {
                *last = self.frame;
            } else {
                self.pending.insert(p.clone(), self.frame);
                let mut q = self.queue.lock().unwrap();
                // LIFO, with the large image ahead of its fallback thumbnail.
                let mut pos = q.len();
                if p.starts_with("/thumb/") && q.last().is_some_and(|(k, _)| *k == self.full) {
                    pos -= 1;
                }
                q.insert(pos, (p, self.frame));
            }
        }
        None
    }
    pub fn animate(&mut self, c: &Context, key: &str) -> Option<(TextureId, Vec2)> {
        if self.gif.is_none() {
            let (tx, rx) = mpsc::sync_channel(1);
            let path = format!("/media/{key}");
            let ctx = c.clone();
            thread::spawn(move || {
                use image::AnimationDecoder;
                let Ok(bytes) = data(&path, None, "") else {
                    return;
                };
                loop {
                    let Ok(dec) = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(&bytes))
                    else {
                        return;
                    };
                    let mut count = 0;
                    for frame in dec.into_frames() {
                        let Ok(f) = frame else { return };
                        let (a, b) = f.delay().numer_denom_ms();
                        let buf = f.into_buffer();
                        let im = ColorImage::from_rgba_unmultiplied(
                            [buf.width() as _, buf.height() as _],
                            &buf,
                        );
                        if tx
                            .send((im, Duration::from_millis((a / b.max(1)).max(20) as u64)))
                            .is_err()
                        {
                            return;
                        }
                        ctx.request_repaint();
                        count += 1;
                    }
                    if count <= 1 {
                        return;
                    }
                }
            });
            self.gif = Some(Animation {
                rx,
                due: Instant::now(),
                texture: None,
            })
        }
        let g = self.gif.as_mut().unwrap();
        if g.due <= Instant::now() {
            match g.rx.try_recv() {
                Ok((img, d)) => {
                    if let Some(tex) = g.texture.as_mut() {
                        tex.set(img, TextureOptions::LINEAR)
                    } else {
                        g.texture = Some(c.load_texture("animation", img, TextureOptions::LINEAR))
                    }
                    g.due = Instant::now() + d;
                }
                Err(mpsc::TryRecvError::Disconnected) if g.texture.is_none() => {
                    self.fail.insert(format!("/media/{key}"));
                }
                _ => {}
            }
        }
        if g.due > Instant::now() {
            c.request_repaint_after(g.due.saturating_duration_since(Instant::now()))
        }
        g.texture.as_ref().map(|t| (t.id(), t.size_vec2()))
    }
    pub fn loaded(&self) -> bool {
        self.cache.contains_key(&self.full)
    }
    pub fn count(&self) -> usize {
        self.cache.len()
    }
    pub fn failed(&self, p: &str) -> bool {
        self.fail.contains(p)
    }
    pub fn refresh_grid(&mut self, same_album: bool) {
        let versions = &self.versions;
        let saved = &self.enhanced;
        self.cache.retain(|path, _| {
            if !same_album { return false; }
            let Some((key, stamp)) = path.strip_prefix("/thumb/").and_then(|s| s.split_once("?v=")) else {
                return false;
            };
            let (stamp, ticket) = stamp.split_once("&enhanced=").map_or((stamp,None), |(v,t)| (v,Some(t)));
            ticket == saved.get(key).map(String::as_str) && !stamp.is_empty() && stamp != "unknown" && !key.starts_with("review-")
                && versions.get(key).is_some_and(|current| current == stamp)
        });
        self.mist.retain(|p,_|self.cache.contains_key(p));
        self.pending.clear();
        self.queue.lock().unwrap().clear();
        self.retry();
    }
    pub fn retry(&mut self) {
        self.fail.clear();
        self.gif = None;
    }
}

impl Drop for Images {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Release);
        for worker in &self.workers {
            worker.unpark();
        }
    }
}

#[cfg(test)]
mod queue_tests {
    use super::*;

    #[test]
    fn texture_conversion_preserves_color_and_alpha() {
        use image::{DynamicImage, RgbImage, RgbaImage, GrayImage};
        for im in [
            DynamicImage::ImageRgb8(RgbImage::from_raw(2,1,vec![0,127,255,200,4,66]).unwrap()),
            DynamicImage::ImageRgba8(RgbaImage::from_raw(2,1,vec![255,0,1,0,2,50,74,127]).unwrap()),
            DynamicImage::ImageLuma8(GrayImage::from_raw(2,1,vec![0,200]).unwrap()),
        ] {
            let expected = ColorImage::from_rgba_unmultiplied([2,1], &im.to_rgba8());
            let actual = photo_pixels(im);
            assert_eq!(actual.size, expected.size);
            assert_eq!(actual.pixels, expected.pixels);
        }
    }

    #[test]
    fn enhancement_panel_draws_the_cached_original_and_tracks_the_selection() {
        for (w, h, scale, dark) in [(1440, 900, 1., false), (900, 1440, 1.25, true)] {
            let ctx = Context::default();
            ctx.set_visuals(if dark { Visuals::dark() } else { Visuals::light() });
            ctx.set_pixels_per_point(scale);
            let mut images = Images::with_workers(ctx.clone(), 0);
            images.versions.insert("photo".into(), "v1".into());
            let full = "/media/photo?v=v1";
            images.set_pair(full, "");
            let t = ctx.load_texture("original", ColorImage::new([w, h], Color32::WHITE), TextureOptions::LINEAR);
            let id = t.id();
            images.cache.insert(full.into(), (t, 0));
            let mut panel = crate::enhance::Preview::new("photo".into(), "v1".into(), true);
            let mut draw = |events| {
                ctx.run(RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900., 600.) / scale)),
                    events,
                    ..Default::default()
                }, |c| { panel.show(c, &mut images, "", false); })
            };
            draw(vec![]); // Apply the scale change before measuring the viewport.
            let out = draw(vec![]);
            let rect = out.shapes.iter().find_map(|piece| match &piece.shape {
                epaint::Shape::Mesh(m) if m.texture_id == id => Some(m.calc_bounds()),
                _ => None,
            }).expect("original texture");
            assert!((rect.aspect_ratio() - w as f32 / h as f32).abs() < 0.001);
            let pos = rect.min + rect.size() * vec2(0.25, 0.75);
            draw(vec![Event::PointerMoved(pos)]);
            let click = |pressed| Event::PointerButton {
                pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE,
            };
            draw(vec![click(true)]);
            let out = draw(vec![click(false)]);

            assert!(out.shapes.iter().any(|piece| matches!(&piece.shape,
                epaint::Shape::Circle(c) if c.radius == 12. && c.center.distance(pos) < 1.)));
            assert!(images.pending.is_empty());
        }
    }

    #[test]
    fn enhancement_reuses_only_the_matching_fit_until_the_original_arrives() {
        let ctx = Context::default();
        let mut images = Images::with_workers(ctx.clone(), 0);
        images.versions.insert("photo".into(), "v1".into());
        let fit = "/fit/1280x800/photo?v=v1";
        let full = "/media/photo?v=v1";
        let texture = |size| ctx.load_texture("source", ColorImage::new(size, Color32::WHITE), TextureOptions::LINEAR);
        images.set_pair(fit, "");
        images.cache.insert(fit.into(), (texture([1280, 720]), 0));
        for _ in 0..2 {
            assert_eq!(images.enhancement_source("photo").unwrap().1, vec2(1280., 720.));
            assert_eq!(images.full, full);
            assert_eq!(images.other, fit);
            images.finish_frame();
        }
        assert_eq!(images.queue.lock().unwrap().len(), 1);
        assert!(images.pending.contains_key(full));
        images.cache.insert(full.into(), (texture([1920, 1080]), 0));
        assert_eq!(images.enhancement_source("photo").unwrap().1, vec2(1920., 1080.));
        assert!(images.other.is_empty() && !images.cache.contains_key(fit));
    }

    #[test]
    fn enhancement_never_picks_a_thumbnail_saved_version_or_stale_photo() {
        let ctx = Context::default();
        let full = "/media/photo?v=v1";
        for path in ["/thumb/photo?v=v1", "/fit/800x600/photo?v=v0",
                     "/fit/800x600/other?v=v1", "/media/photo?v=v1&enhanced=saved",
                     "/fit/800x600/photo?v=v1&enhanced=saved"] {
            let mut images = Images::with_workers(ctx.clone(), 0);
            images.versions.insert("photo".into(), "v1".into());
            images.enhanced.insert("photo".into(), "saved".into());
            images.set_pair(path, "");
            let t = ctx.load_texture("old", ColorImage::new([480, 320], Color32::WHITE), TextureOptions::LINEAR);
            images.cache.insert(path.into(), (t, 0));
            images.fail.insert(full.into());
            assert!(images.enhancement_source("photo").is_none());
            assert!(images.pending.is_empty());
            images.retry();
            assert!(images.enhancement_source("photo").is_none());
            assert_eq!(images.pending.len(), 1);
            assert!(images.pending.contains_key(full) && images.full == full);
        }
    }

    #[test]
    fn cache_keeps_visible_and_recent_thumbnails_by_count() {
        let c = Context::default();
        let mut images = Images::with_workers(c.clone(), 0);
        let t = c.load_texture("test", ColorImage::new([1, 1], Color32::WHITE), TextureOptions::LINEAR);
        images.frame = 200;
        for i in 0..120 {
            images.cache.insert(format!("/thumb/{i}?v=1"), (t.clone(), i));
        }
        images.cache.insert("/photo/x".into(), (t, 0));
        images.image("/thumb/0?v=1".into());
        images.check_budget = true;
        images.finish_frame();
        assert_eq!(images.cache.len(), 111);
        for key in ["/thumb/0?v=1", "/thumb/11?v=1", "/thumb/119?v=1", "/photo/x"] {
            assert!(images.cache.contains_key(key));
        }
        assert!(!images.cache.contains_key("/thumb/10?v=1"));
        assert!(!images.check_budget);
    }

    #[test]
    fn cache_rechecks_visible_overflow_when_scrolling() {
        let c = Context::default();
        let mut images = Images::with_workers(c.clone(), 0);
        let t = c.load_texture("test", ColorImage::new([1024, 1024], Color32::WHITE), TextureOptions::LINEAR);
        for i in 0..11 {
            images.cache.insert(format!("/thumb/{i}?v=1"), (t.clone(), 0));
        }
        images.check_budget = true;
        images.finish_frame();
        assert_eq!(images.cache.len(), 11);
        assert!(images.check_budget);
        images.frame += 1;
        images.image("/thumb/0?v=1".into());
        images.finish_frame();
        assert_eq!(images.cache.len(), 10);
        assert!(images.cache.contains_key("/thumb/0?v=1"));
        assert!(!images.check_budget);
    }

    #[test]
    fn refresh_requires_same_album_and_exact_known_version() {
        let c = Context::default();
        let mut images = Images::with_workers(c.clone(), 0);
        let t = c.load_texture("test", ColorImage::new([1, 1], Color32::WHITE), TextureOptions::LINEAR);
        images.versions.insert("a".into(), "2".into());
        images.versions.insert("x".into(), "unknown".into());
        for p in ["/thumb/a?v=1", "/thumb/a?v=2", "/thumb/review-a", "/thumb/x?v=unknown",
                  "/thumb/removed?v=1", "/photo/a?v=2"] {
            images.cache.insert(p.into(), (t.clone(), 0));
        }
        images.refresh_grid(true);
        assert_eq!(images.cache.len(), 1);
        assert!(images.cache.contains_key("/thumb/a?v=2"));
        images.refresh_grid(false);
        assert!(images.cache.is_empty());
    }
    #[test]
    fn skip_stale_requests_and_keep_the_viewer_first() {
        let mut images = Images::with_workers(Context::default(), 0);
        images.image("/thumb/a?v=old".into());
        images.image("/thumb/b?v=1".into());
        images.frame += 1;
        images.image("/thumb/b?v=1".into());
        images.full = "/fit/500x500/b?v=1".into();
        images.image(images.full.clone());
        images.image("/thumb/c?v=2".into());
        images.finish_frame();
        let q = images.queue.lock().unwrap();
        assert_eq!(images.pending.len(), 3);
        assert!(!images.pending.contains_key("/thumb/a?v=old"));
        assert_eq!(q.len(), 3);
        assert_eq!(q.last().unwrap().0, images.full);
    }
}
