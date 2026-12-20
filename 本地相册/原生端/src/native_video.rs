//! Direct playback of local MP4-family video. Qt remains the decoder fallback.
use super::*;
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
}
#[derive(Debug, PartialEq)]
pub enum Failure {
    Source,
    Decoder,
}
type Outcome = Result<Status, Failure>;
pub struct Session {
    host: Arc<VideoHost>,
    tx: Sender<Command>,
    rx: Receiver<Outcome>,
    pub state: Status,
    bounds: Option<[i32; 4]>,
    started: Instant,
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
fn run(
    source: Source,
    host: Arc<VideoHost>,
    rx: Receiver<Command>,
    tx: &mpsc::SyncSender<Outcome>,
    volume: f32,
) -> Result<(), Failure> {
    use Failure::{Decoder, Source};
    // Hold a read-only share across the service check and the initial decoder open.
    let path = local(Path::new(&source.root), &source.path).ok_or(Source)?;
    let guard = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&path)
        .map_err(|_| Source)?;
    if guard.metadata().map_err(|_| Source)?.len() != source.size as u64
        || !validated(&source.id, &source.version, VIDEO_PORT)
    {
        return Err(Source);
    }
    let com = Apartment::init().ok_or(Decoder)?;
    let p = Player::open(&com, &path, host.handle()).ok_or(Decoder)?;
    let start = Instant::now();
    while p.state() == Some(0) {
        com.pump();
        if let Err(RecvTimeoutError::Disconnected) = rx.recv_timeout(Duration::from_millis(3)) {
            return Ok(());
        }
        if start.elapsed() > Duration::from_millis(1800) {
            return Err(Decoder);
        }
    }
    drop(guard);
    let length = p.duration().filter(|v| *v > 0.).ok_or(Decoder)?;
    if !p.video() || !p.mute(true) {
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
            if state != 2 && last_paint.elapsed() > Duration::from_millis(350) {
                p.refresh();
                last_paint = Instant::now();
            }
            let status = Status {
                position: if state == 1 { length } else { position },
                length,
                playing: state == 2,
                muted,
                rate: p.rate(),
            };
            if matches!(
                tx.try_send(Ok(status)),
                Err(mpsc::TrySendError::Disconnected(_))
            ) {
                break;
            }
        }
        previous = position;
        match rx.recv_timeout(Duration::from_millis(if first {
            3
        } else if state == 2 {
            24
        } else {
            65
        })) {
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => continue,
            Ok(Command::Toggle) => {
                if state == 2 {
                    p.pause()
                } else {
                    if position >= length - 0.02 {
                        p.seek(0.);
                    }
                    p.play();
                }
            }
            Ok(Command::Seek(t)) => p.seek(t.clamp(0., length)),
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
    pub fn start(parent: isize, root: String, item: &Photo, volume: f32) -> Option<Self> {
        let ext = Path::new(&item.path)
            .extension()?
            .to_str()?
            .to_ascii_lowercase();
        if !matches!(ext.as_str(), "mp4" | "m4v" | "mov") {
            return None;
        }
        let source = Source {
            root,
            path: item.path.clone(),
            id: item.id.clone(),
            version: item.version.clone(),
            size: item.size,
        };
        let host = Arc::new(VideoHost::new(parent).ok()?);
        let worker = host.clone();
        let (tx, commands) = mpsc::channel();
        let (events, rx) = mpsc::sync_channel(2);
        thread::Builder::new()
            .name("album-video".into())
            .spawn(move || {
                if let Err(e) = run(source, worker, commands, &events, volume) {
                    let _ = events.try_send(Err(e));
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
            started: Instant::now(),
        })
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
        if self.state.length == 0. && self.started.elapsed() > Duration::from_secs(4) {
            return Err(Failure::Source);
        }
        Ok(())
    }
    pub fn layout(&mut self, rect: Option<[i32; 4]>) {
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
}
