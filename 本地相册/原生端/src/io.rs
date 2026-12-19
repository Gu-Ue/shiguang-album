use super::*;
use std::{
    io::{Read, Write},
    net::TcpStream,
    os::windows::process::CommandExt,
    sync::{mpsc, Arc, Mutex},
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
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_owned()
}
pub fn prefs() -> PathBuf {
    base().join("原生端/preferences.json")
}
fn connect(path: &str, post: Option<&Value>, token: &str) -> std::io::Result<TcpStream> {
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
    serde_json::from_slice(&data(&format!("/api/{path}"), post, token)?).map_err(|e| e.to_string())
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
                let _ = std::process::Command::new(
                    std::env::var_os("ALBUM_PYTHON").unwrap_or_else(|| "pythonw.exe".into()),
                )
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
    pub fn new(ctx: Context) -> Self {
        let (tx, commands) = mpsc::channel::<(String, Option<Value>)>();
        let (out, rx) = mpsc::channel();
        thread::spawn(move || {
            let mut token = String::new();
            for (op, arg) in commands {
                let result = api(&op, arg.as_ref(), &token);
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
    Some(ColorImage::from_rgba_unmultiplied(
        [im.width() as _, im.height() as _],
        &im.into_rgba8(),
    ))
}
type Job = (String, u64);
struct Animation {
    rx: mpsc::Receiver<(ColorImage, Duration)>,
    due: Instant,
    texture: Option<TextureHandle>,
}
pub struct Images {
    pub versions: HashMap<String, String>,
    gif: Option<Animation>,
    cache: HashMap<String, (TextureHandle, u64)>,
    fail: HashSet<String>,
    pending: HashSet<String>,
    queue: Arc<Mutex<Vec<Job>>>,
    workers: Vec<thread::Thread>,
    rx: mpsc::Receiver<(String, Option<ColorImage>)>,
    frame: u64,
    pub full: String,
}
impl Images {
    pub fn versioned(&self, key: &str) -> String {
        if key.starts_with("review-") {
            return key.into();
        }
        let stamp = self.versions.get(key).map(String::as_str).filter(|s| !s.is_empty()).unwrap_or("unknown");
        format!("{key}?v={stamp}")
    }
    pub fn new(ctx: Context) -> Self {
        let queue = Arc::new(Mutex::new(Vec::<Job>::new()));
        let (tx, rx) = mpsc::sync_channel(5);
        let mut workers = vec![];
        for _ in 0..3 {
            let (q, tx, c) = (queue.clone(), tx.clone(), ctx.clone());
            let handle = thread::spawn(move || loop {
                let job = q.lock().unwrap().pop();
                if let Some((path, _)) = job {
                    let im = decode(&path);
                    if tx.send((path, im)).is_err() {
                        break;
                    }
                    c.request_repaint();
                } else {
                    thread::park_timeout(Duration::from_secs(2));
                }
            });
            workers.push(handle.thread().clone());
        }
        Self {
            gif: None,
            versions: HashMap::new(),
            cache: HashMap::new(),
            queue,
            workers,
            rx,
            pending: Default::default(),
            fail: Default::default(),
            frame: 0,
            full: String::new(),
        }
    }
    pub fn update(&mut self, c: &Context) {
        self.frame += 1;
        for (p, im) in self.rx.try_iter() {
            self.pending.remove(&p);
            if !p.starts_with("/thumb/") && p != self.full {
                continue;
            }
            if let Some(im) = im {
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
        if self.cache.len() > 110 {
            self.cache
                .retain(|p, (_, f)| *f + 2 >= self.frame || p == &self.full);
        }
    }
    pub fn clear_large(&mut self) {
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
        if !self.fail.contains(&p) && self.pending.insert(p.clone()) {
            let mut q = self.queue.lock().unwrap();
            if q.len() > 150 {
                let (old, _) = q.remove(0);
                self.pending.remove(&old);
            }
            q.push((p, self.frame));
            for w in &self.workers {
                w.unpark()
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
    pub fn flush_grid(&mut self) {
        self.cache.clear();
        self.retry();
    }
    pub fn retry(&mut self) {
        self.fail.clear();
        self.gif = None;
    }
}
