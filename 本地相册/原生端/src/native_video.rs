//! Direct and converted clips share one Rust-controlled Media Foundation session.
use super::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

static ACTIVE: AtomicUsize = AtomicUsize::new(0);
struct Worker;
impl Drop for Worker {
    fn drop(&mut self) {
        ACTIVE.fetch_sub(1, Ordering::Release);
    }
}
pub fn drain() {
    let start = Instant::now();
    if ACTIVE.load(Ordering::Acquire) == 0 {
        return;
    }
    let com = Apartment::init();
    while ACTIVE.load(Ordering::Acquire) > 0 && start.elapsed() < Duration::from_secs(3) {
        if let Some(c) = &com {
            c.pump()
        }
        thread::sleep(Duration::from_millis(10));
    }
}
use crate::{
    media_foundation::{Apartment, Player},
    video_host::VideoHost,
};
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, TcpStream},
    os::windows::fs::OpenOptionsExt,
    path::{Component, Path},
    sync::{
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
        Arc,
    },
    thread,
};

#[derive(Clone, Copy)]
pub enum Command {
    Toggle,
    Seek(f64),
    Rate(f32),
    Mute(bool),
    Volume(f32),
    Resize,
}
#[derive(Default, Clone, Copy)]
pub struct Status {
    pub position: f64,
    pub length: f64,
    pub playing: bool,
    pub muted: bool,
    pub rate: f32,
    pub aspect: f32,
}
impl Status {
    // Match the visible frame instead of rounding only the black letterbox.
    // Keep the native surface at video aspect in both modes. The parent paints
    // letterboxing so a paused frame never scales baked-in bars across a resize.
    pub fn fit(&self, [x,y,w,h]: [i32;4]) -> [i32;4] {
        if !self.aspect.is_finite() || self.aspect<=0. {return [x,y,w,h];}
        let width=((h as f32*self.aspect).round() as i32).clamp(1,w.max(1));
        let height=((w as f32/self.aspect).round() as i32).clamp(1,h.max(1));
        [x+(w-width)/2,y+(h-height)/2,width,height]
    }
}
#[test]
fn video_frame_fits_without_stretching_or_covering_controls() {
    let area=[85,75,1750,780];
    let mut status=Status{aspect:4./3.,..Default::default()};
    assert_eq!(status.fit(area),[440,75,1040,780]);
    status.aspect=0.5;
    assert_eq!(status.fit(area),[765,75,390,780]);
    status.aspect=2.5;
    assert_eq!(status.fit(area),[85,115,1750,700]);
    status.aspect=16./9.;
    let window=[0,62,962,495];
    let before=status.fit(window);
    assert_eq!(before,[41,62,880,495]);
    assert_eq!(status.fit([0,0,1536,792]),[64,0,1408,792]);
    assert_eq!(status.fit(window),before);
}
#[derive(Debug, PartialEq)]
pub enum Failure {
    Source,
    Decoder,
    Conversion,
    Missing,
    Space,
    Timeout,
    Cancelled,
    Platform,
}
impl Failure {
    pub fn message(&self) -> &'static str {
        match self {
            Self::Source => "视频版本或路径无法确认，请重新扫描后再打开",
            Self::Missing => "未找到本机 FFmpeg 组件，请修复相册安装",
            Self::Space => "无法创建播放缓存，请检查剩余空间和写入权限",
            Self::Timeout => "视频转换超时，已停止并清理缓存",
            Self::Cancelled => "已取消兼容播放",
            Self::Platform => "Windows 媒体组件不可用，请检查媒体功能包",
            Self::Conversion => "无法转换这段视频，请确认文件完整并包含画面",
            Self::Decoder => "系统无法解码该视频，原文件未改动",
        }
    }
}
type Outcome = Result<Status, Failure>;
pub struct Session {
    host: Arc<VideoHost>,
    tx: Sender<Command>,
    rx: Receiver<Outcome>,
    pub state: Status,
    bounds: Option<crate::video_host::Surface>,
    cancel: Arc<AtomicBool>,
    compatible: Arc<AtomicBool>,
}
const VIDEO_PORT: u16 = 18764;

fn local(root: &Path, relative: &str) -> Option<PathBuf> {
    if root.to_str()?.starts_with(r"\\")
        || relative.contains([':', '\0'])
        || !root.is_absolute()
        || !Path::new(relative)
            .components()
            .all(|p| matches!(p, Component::Normal(_)))
    {
        return None;
    }
    let root = root.canonicalize().ok()?;
    let plain = root.to_str()?.strip_prefix(r"\\?\")?;
    if plain.as_bytes().get(1) != Some(&b':') {
        return None;
    }
    let path = root.join(relative.replace('/', r"\"));
    if !path.is_file()
        || path.canonicalize().ok()? != path
        || path.starts_with(base().canonicalize().ok()?)
    {
        return None;
    }
    Some(PathBuf::from(path.to_str()?.strip_prefix(r"\\?\")?))
}
fn validated(id: &str, version: &str, port: u16) -> bool {
    if id.len() != 24
        || version.len() != 32
        || !id
            .bytes()
            .chain(version.bytes())
            .all(|b| b.is_ascii_hexdigit())
    {
        return false;
    }
    // Make the same version-bound /media request as the photo viewer, for one byte only.
    let check = || -> std::io::Result<bool> {
        let mut s = TcpStream::connect_timeout(
            &(Ipv4Addr::LOCALHOST, port).into(),
            Duration::from_millis(400),
        )?;
        s.set_read_timeout(Some(Duration::from_secs(2)))?;
        write!(s,"GET /media/{id}?v={version} HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\nRange: bytes=0-0\r\nConnection: close\r\n\r\n")?;
        let mut h = Vec::new();
        s.take(4096).read_to_end(&mut h)?;
        Ok(
            (h.starts_with(b"HTTP/1.0 206 ") || h.starts_with(b"HTTP/1.1 206 "))
                && h.windows(b"Content-Range: bytes 0-0/".len())
                    .any(|w| w == b"Content-Range: bytes 0-0/")
                && h.windows(4)
                    .position(|w| w == b"\r\n\r\n")
                    .is_some_and(|n| h.len() == n + 5),
        )
    };
    check().unwrap_or(false)
}
struct Source {
    root: String,
    path: String,
    id: String,
    version: String,
    size: usize,
}
struct Control {
    cancel: Arc<AtomicBool>,
    compatible: Arc<AtomicBool>,
    port: u16,
}

fn run(
    control: Control,
    source: Source,
    host: Arc<VideoHost>,
    rx: Receiver<Command>,
    tx: &mpsc::SyncSender<Outcome>,
    volume: f32,
) -> Result<(), Failure> {
    use Failure::{Decoder, Source};
    // Pin the version during validation, direct decoding and any fallback conversion.
    let path = local(Path::new(&source.root), &source.path).ok_or(Source)?;
    let guard = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&path)
        .map_err(|_| Source)?;
    if guard.metadata().map_err(|_| Source)?.len() != source.size as u64
        || !validated(&source.id, &source.version, control.port)
    {
        return Err(Source);
    }
    let com = Apartment::init().ok_or(Failure::Platform)?;
    if control.cancel.load(Ordering::Acquire) {
        return Ok(());
    }
    if !control.compatible.load(Ordering::Acquire) {
        match play_file(&path, &com, &host, &rx, tx, volume, &control.cancel) {
            Err(Decoder) => {}
            result => return result,
        }
        // No second fallback for a failed conversion, or for a changed source.
        if control.cancel.load(Ordering::Acquire) {
            return Ok(());
        }
        control.compatible.store(true, Ordering::Release);
        let _ = tx.send(Ok(Status {
            muted: true,
            ..Default::default()
        }));
    }
    let clip = crate::transcode::convert(&base(), &path, &control.cancel)?;
    if control.cancel.load(Ordering::Acquire) {
        return Ok(());
    }
    if !validated(&source.id, &source.version, control.port) {
        return Err(Source);
    }
    drop(guard);
    if control.cancel.load(Ordering::Acquire) {
        return Ok(());
    }
    play_file(clip.path(), &com, &host, &rx, tx, volume, &control.cancel)
}

fn play_file(
    path: &Path,
    com: &Apartment,
    host: &VideoHost,
    rx: &Receiver<Command>,
    tx: &mpsc::SyncSender<Outcome>,
    volume: f32,
    cancel: &AtomicBool,
) -> Result<(), Failure> {
    use Failure::Decoder;
    let p = Player::open(com, path, host.handle()).ok_or(Decoder)?;
    let start = Instant::now();
    while p.state() == Some(0) {
        com.pump();
        // Leave commands queued until the first frame, including across decoder fallback.
        if cancel.load(Ordering::Acquire) {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(3));
        if start.elapsed() > Duration::from_millis(1800) {
            return Err(Decoder);
        }
    }
    let length = p.duration().filter(|v| *v > 0.).ok_or(Decoder)?;
    let aspect=p.aspect().ok_or(Decoder)?;
    if !p.mute(true) {
        return Err(Decoder);
    }
    p.volume(volume);
    if !p.play() {
        return Err(Decoder);
    }
    let mut muted = true;
    let mut first = true;
    let mut last_paint = Instant::now();
    let mut previous = 0.;
    let mut ended = false;
    let mut armed = false;
    loop {
        com.pump();
        let state = p.state().ok_or(Decoder)?;
        if state == 4 {
            return Err(Decoder);
        }
        let position = p.position().unwrap_or(previous).clamp(0., length);
        if first && state == 2 && position > 0. {
            first = false;
        }
        if first && start.elapsed() > Duration::from_millis(2300) {
            return Err(Decoder);
        }
        if !first {
            // Stop on the last displayed frame, before MFPlay clears its surface.
            // Do not arm again until an asynchronous replay/seek has completed.
            let rate=p.rate();
            let tail = (0.036_f64 * f64::from(rate.max(1.))).min(length * 0.25);
            if !ended && state == 2 && position < length-tail {armed=true;}
            if armed && (state == 1 || state == 2 && position >= length-tail) {
                ended=true;
                armed=false;
                if state == 2 {p.pause();}
                p.seek((length-0.045).max(0.));
            }
            if state != 2 && last_paint.elapsed() > Duration::from_millis(350) {
                p.refresh();
                last_paint = Instant::now();
            }
            let status = Status {
                position: if ended { length } else { position },
                length,
                playing: !ended && state == 2,
                muted,
                rate, aspect,
            };
            if matches!(
                tx.try_send(Ok(status)),
                Err(mpsc::TrySendError::Disconnected(_))
            ) {
                break;
            }
        }
        previous = position;
        if cancel.load(Ordering::Acquire) {
            return Ok(());
        }
        if first {
            thread::sleep(Duration::from_millis(3));
            continue;
        }
        match rx.recv_timeout(Duration::from_millis(if state == 2 && length-position<0.20 {
            3
        } else if state == 2 {
            24
        } else {
            65
        })) {
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => continue,
            Ok(Command::Toggle) => {
                if state == 2 && !ended {
                    p.pause()
                } else {
                    if ended || position >= length - 0.02 {
                        ended=false;
                        p.seek(0.);
                    }
                    p.play();
                }
            }
            Ok(Command::Seek(t)) => {
                ended=t>=length;
                armed=false;
                if ended && state==2 {p.pause();}
                p.seek(t.clamp(0., (length-0.045).max(0.)));
            }
            Ok(Command::Volume(v)) => p.volume(v),
            Ok(Command::Mute(on)) => {
                if p.mute(on) {
                    muted = on
                } else if on {
                    return Err(Decoder);
                }
            }
            Ok(Command::Rate(rate)) => {
                p.speed(rate);
            }
            Ok(Command::Resize) => p.refresh(),
        }
    }
    Ok(())
}
impl Session {
    pub fn start(
        parent: isize,
        root: String,
        item: &Photo,
        volume: f32,
        compatible: bool,
    ) -> Option<Self> {
        if !item.video {
            return None;
        }
        let source = Source {
            root,
            path: item.path.clone(),
            id: item.id.clone(),
            version: item.version.clone(),
            size: item.size,
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let compatible = Arc::new(AtomicBool::new(compatible));
        let control = Control {
            cancel: cancel.clone(),
            compatible: compatible.clone(),
            port: VIDEO_PORT,
        };
        let host = Arc::new(VideoHost::new(parent).ok()?);
        let worker = host.clone();
        let (tx, commands) = mpsc::channel();
        let (events, rx) = mpsc::sync_channel(2);
        ACTIVE.fetch_add(1, Ordering::Release);
        let ticket = Worker;
        thread::Builder::new()
            .name("album-video".into())
            .spawn(move || {
                let _ticket = ticket;
                if let Err(e) = run(control, source, worker, commands, &events, volume) {
                    let _ = events.send(Err(e));
                }
            })
            .ok()?;
        Some(Self {
            host,
            tx,
            rx,
            state: Status {
                muted: true,
                ..Default::default()
            },
            bounds: None,
            cancel,
            compatible,
        })
    }
    pub fn compatible(&self) -> bool {
        self.compatible.load(Ordering::Acquire)
    }
    pub fn send(&self, cmd: Command) {
        let _ = self.tx.send(cmd);
    }
    pub fn update(&mut self) -> Result<(), Failure> {
        loop {
            match self.rx.try_recv() {
                Ok(result) => self.state = result?,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => return Err(Failure::Decoder),
            }
        }
        Ok(())
    }
    pub fn layout(&mut self, rect: Option<crate::video_host::Surface>) {
        if self.bounds != rect {
            if let Some(bounds) = rect {
                self.host.show(bounds);
                self.send(Command::Resize);
            } else {
                self.host.hide();
            }
            self.bounds = rect;
        }
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
        self.host.hide();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_must_stay_local() {
        let root = std::env::temp_dir();
        for rel in [
            "../movie.mp4",
            r"\other.mp4",
            "http://localhost/file.mp4",
            "clip:stream.mp4",
        ] {
            assert!(local(&root, rel).is_none());
        }
    }
    #[test]
    fn check_binds_version_and_only_requests_one_byte() {
        use std::net::TcpListener;
        for (status, body, accept) in [
            ("206 Partial Content", b"\xff".as_slice(), true),
            ("409 Conflict", b"x", false),
            ("200 OK", b"x", false),
            ("206 Partial Content", b"", false),
        ] {
            let socket = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            let port = socket.local_addr().unwrap().port();
            let server = thread::spawn(move || {
                let (mut stream, _) = socket.accept().unwrap();
                let mut data = Vec::new();
                let mut byte = [0u8];
                while !data.ends_with(b"\r\n\r\n") {
                    stream.read_exact(&mut byte).unwrap();
                    data.push(byte[0]);
                }
                let request = String::from_utf8(data).unwrap();
                assert!(request.starts_with(&format!(
                    "GET /media/{}?v={} HTTP/1.0",
                    "a".repeat(24),
                    "b".repeat(32)
                )));
                assert!(request.contains("\r\nRange: bytes=0-0\r\n"));
                write!(
                    stream,
                    "HTTP/1.0 {status}\r\nContent-Range: bytes 0-0/90\r\n\r\n"
                )
                .unwrap();
                stream.write_all(body).unwrap();
            });
            assert_eq!(validated(&"a".repeat(24), &"b".repeat(32), port), accept);
            server.join().unwrap();
        }
    }

    // Optional Windows integration. Point to a synthetic movie outside the app,
    // never to a real library. The test host is a hidden STATIC control.
    #[test]
    #[ignore = "requires an isolated media fixture and synthetic loopback server"]
    fn generated_media_playback() {
        let Some(sample) = std::env::var_os("ALBUM_TEST_MOVIE") else {
            return;
        };
        let sample = PathBuf::from(sample);
        let mode = std::env::var("ALBUM_TEST_MODE").unwrap_or_default();
        let port = std::env::var("ALBUM_TEST_PORT").unwrap().parse().unwrap();
        let source = Source {
            root: sample.parent().unwrap().to_str().unwrap().into(),
            path: sample.file_name().unwrap().to_str().unwrap().into(),
            id: "a".repeat(24),
            version: "b".repeat(32),
            size: sample.metadata().unwrap().len() as usize,
        };
        #[link(name = "user32")]
        extern "system" {
            fn CreateWindowExW(
                e: u32,
                c: *const u16,
                t: *const u16,
                s: u32,
                x: i32,
                y: i32,
                w: i32,
                h: i32,
                p: isize,
                m: isize,
                i: isize,
                v: *const (),
            ) -> isize;
            fn DestroyWindow(w: isize) -> i32;
        }
        let cls: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let parent = unsafe {
            CreateWindowExW(
                0,
                cls.as_ptr(),
                std::ptr::null(),
                0x80000000,
                0,
                0,
                640,
                360,
                0,
                0,
                0,
                std::ptr::null(),
            )
        };
        assert_ne!(parent, 0);
        let com = Apartment::init().unwrap();
        let host = Arc::new(VideoHost::new(parent).unwrap());
        let cancel = Arc::new(AtomicBool::new(false));
        let compatible = Arc::new(AtomicBool::new(!matches!(mode.as_str(), "direct" | "auto")));
        let control = Control {
            cancel: cancel.clone(),
            compatible: compatible.clone(),
            port,
        };
        let (cmd, rx) = mpsc::channel();
        let (tx, status) = mpsc::sync_channel(2);
        let start = Instant::now();
        let worker = thread::spawn(move || run(control, source, host, rx, &tx, 0.20));
        let mut sent = false;
        let mut located = false;
        while !worker.is_finished() && start.elapsed() < Duration::from_secs(15) {
            com.pump();
            if mode == "cancel" && start.elapsed() > Duration::from_millis(300) {
                cancel.store(true, Ordering::Release);
            }
            if let Ok(Ok(s)) = status.try_recv() {
                assert!(s.muted);
                if s.playing && s.length > 3. && s.position > 0. && !sent {
                    assert_eq!(compatible.load(Ordering::Acquire), mode != "direct");
                    println!(
                        "duration {:.2}, first frame after {:?}",
                        s.length,
                        start.elapsed()
                    );
                    cmd.send(Command::Seek(2.4)).unwrap();
                    sent = true;
                }
                if sent && s.position > 2.25 {
                    println!("seek {:.3}", s.position);
                    located = true;
                    break;
                }
            }
            thread::sleep(Duration::from_millis(8));
        }
        cancel.store(true, Ordering::Release);
        drop(cmd);
        drop(status);
        while !worker.is_finished() {
            com.pump();
            thread::sleep(Duration::from_millis(8));
        }
        let result = worker.join().unwrap();
        unsafe {
            DestroyWindow(parent);
        }
        match mode.as_str() {
            "cancel" => assert_eq!(result, Err(Failure::Cancelled)),
            "stale" | "changed" => assert_eq!(result, Err(Failure::Source)),
            "bad" => assert_eq!(result, Err(Failure::Conversion)),
            "missing" => assert_eq!(result, Err(Failure::Missing)),
            _ => {
                assert!(located, "{result:?}");
                assert!(result.is_ok());
            }
        }
    }
}
