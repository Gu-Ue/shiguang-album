//! Paired LAN wake listener. This binary never opens a gallery or accepts commands.
#![windows_subsystem = "windows"]
use serde_json::{json, Value};
use std::{
    env, fs, io,
    net::{Ipv4Addr, SocketAddr, TcpStream, UdpSocket},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::Security::Cryptography::{BCryptHash, BCRYPT_HMAC_SHA256_ALG_HANDLE};

const PORT: u16 = 18770;
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn read(p: &Path) -> Value {
    fs::read(p)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}
fn save(p: &Path, v: Value) -> io::Result<()> {
    let tmp = p.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, v.to_string())?;
    fs::rename(tmp, p)
}
fn unhex<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != N * 2 || !s.is_ascii() {
        return None;
    }
    let mut out = [0; N];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}
fn valid_mac(key: &[u8; 32], msg: &[u8], tag: &[u8; 32]) -> bool {
    let mut buf = [0u8; 32];
    // Windows CNG pseudo-handle. All buffers live for the duration of this call.
    let result = unsafe {
        BCryptHash(
            BCRYPT_HMAC_SHA256_ALG_HANDLE,
            key.as_ptr(),
            32,
            msg.as_ptr(),
            msg.len() as u32,
            buf.as_mut_ptr(),
            32,
        )
    };
    if result != 0 {
        return false;
    }
    let mut diff = 0;
    for i in 0..32 {
        diff |= std::hint::black_box(buf[i] ^ tag[i]);
    }
    diff == 0
}
fn overlay(ip: Ipv4Addr) -> bool {
    let [a, b, _, _] = ip.octets();
    a == 100 && (64..128).contains(&b)
}
fn verify<'a>(
    raw: &'a [u8],
    source: Ipv4Addr,
    local: Ipv4Addr,
    auth: &Path,
    t: u64,
) -> Option<&'a str> {
    if !(source.is_private() && local.is_private() || overlay(source) && overlay(local))
        || raw.len() > 192
    {
        return None;
    }
    let (msg, tag) = std::str::from_utf8(raw).ok()?.rsplit_once('|')?;
    let tag = unhex::<32>(tag)?;
    let mut fields = msg.split('|');
    if fields.next()? != "SGW1"
        || fields.next()?.parse::<Ipv4Addr>().ok()? != source
        || fields.next()?.parse::<Ipv4Addr>().ok()? != local
        || fields.next()?.parse::<u64>().ok()?.abs_diff(t) > 30
    {
        return None;
    }
    let nonce = fields.next()?;
    unhex::<16>(nonce)?;
    if fields.next().is_some() {
        return None;
    }
    let keys = read(auth);
    if keys
        .as_array()?
        .iter()
        .take(8)
        .filter_map(|k| unhex::<32>(k.as_str()?))
        .any(|k| valid_mac(&k, msg.as_bytes(), &tag))
    {
        Some(nonce)
    } else {
        None
    }
}
fn profile(root: &Path) -> Option<PathBuf> {
    let mut dir = PathBuf::from(env::var_os("LOCALAPPDATA")?);
    let config = root.join("部署配置.json");
    if config.exists() {
        let config = read(&config);
        let id = config["profile"].as_str()?;
        unhex::<16>(id)?;
        if dir.file_name()?.to_str()? != id {
            dir = dir.join("ShiguangProfiles").join(id);
        }
    }
    Some(dir)
}
fn run() -> Option<()> {
    let exe = env::current_exe().ok()?;
    let root = exe.parent()?.parent()?;
    let profile = profile(root)?;
    let dir = profile.join("ShiguangAlbum");
    let cfg = dir.join("standby.json");
    let initial = read(&cfg);
    let generation = initial["generation"].as_str()?;
    unhex::<16>(generation)?;
    let mut hosts = Vec::new();
    if let Some(ip) = initial["host"]
        .as_str()
        .and_then(|v| v.parse::<Ipv4Addr>().ok())
        .filter(Ipv4Addr::is_private)
    {
        hosts.push(ip);
    }
    if let Some(ip) = initial["remote"]
        .as_str()
        .and_then(|v| v.parse::<Ipv4Addr>().ok())
        .filter(|v| overlay(*v))
    {
        hosts.push(ip);
    }
    if hosts.is_empty() || initial["paused"] != false || !root.join("app.py").is_file() {
        return None;
    }
    let python = PathBuf::from(initial["python"].as_str()?);
    if !python.is_absolute()
        || python.file_name()?.to_str()?.to_lowercase() != "pythonw.exe"
        || !python.is_file()
    {
        return None;
    }
    let status = dir.join("standby-status.json");
    let pid = std::process::id();
    let mut sockets: Vec<(Ipv4Addr, UdpSocket)> = vec![];
    let mut current = 0usize;
    let mut retry = None::<Instant>;
    let auth = dir.join("devices.json");
    let replay = dir.join("standby-seen.json");
    let mut seen = if replay.exists() {
        read(&replay).as_object()?.clone()
    } else {
        Default::default()
    };
    let mut last_start = None::<Instant>;
    let mut tick = Instant::now();
    let mut budget = 32;
    let mut buf = [0u8; 256];
    loop {
        if tick.elapsed() >= Duration::from_secs(1) {
            if read(&cfg) != initial {
                break;
            }
            tick = Instant::now();
            budget = 32;
        }
        if sockets.len() != hosts.len()
            && retry.is_none_or(|at| at.elapsed() >= Duration::from_secs(2))
        {
            retry = Some(Instant::now());
            for host in &hosts {
                if sockets.iter().any(|x| &x.0 == host) {
                    continue;
                }
                match UdpSocket::bind((*host, PORT)) {
                    Ok(s) => {
                        s.set_read_timeout(Some(Duration::from_millis(400))).ok()?;
                        sockets.push((*host, s));
                    }
                    Err(e) if e.kind() == io::ErrorKind::AddrNotAvailable => (),
                    Err(_) => return None,
                }
            }
            let bound: Vec<String> = sockets.iter().map(|x| x.0.to_string()).collect();
            let info =
                json!({"generation":generation,"pid":pid,"waiting":bound.is_empty(),"bound":bound});
            if read(&status) != info {
                save(&status, info).ok()?;
            }
        }
        if sockets.is_empty() {
            std::thread::sleep(Duration::from_secs(1));
            continue;
        }
        current = (current + 1) % sockets.len();
        let host = sockets[current].0;
        let socket = &sockets[current].1;
        let (n, SocketAddr::V4(peer)) = (match socket.recv_from(&mut buf) {
            Ok(x) => x,
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) || e.raw_os_error() == Some(10040) =>
            {
                continue
            }
            Err(e) if e.raw_os_error() == Some(10054) => continue,
            Err(_) => {
                sockets.remove(current);
                retry = None;
                continue;
            }
        }) else {
            continue;
        };
        if budget == 0 {
            continue;
        }
        budget -= 1;
        let t = now();
        let Some(nonce) = verify(&buf[..n], *peer.ip(), host, &auth, t) else {
            continue;
        };
        seen.retain(|_, v| v.as_u64().is_some_and(|stamp| stamp.abs_diff(t) <= 65));
        if seen.contains_key(nonce) || seen.len() >= 256 || read(&cfg) != initial {
            continue;
        }
        seen.insert(nonce.into(), t.into());
        save(&replay, json!(&seen)).ok()?;
        let signal = dir.join("standby-request.json");
        if read(&signal)["generation"] == generation
            && read(&signal)["at"]
                .as_u64()
                .is_some_and(|at| t.abs_diff(at) < 2)
        {
            continue;
        }
        save(
            &signal,
            json!({"generation":generation,"at":t,"packet":std::str::from_utf8(&buf[..n]).ok()?}),
        )
        .ok()?;
        let port = env::var("ALBUM_PORT")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(18764);
        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        if last_start.is_some_and(|last| last.elapsed() < Duration::from_secs(4))
            || TcpStream::connect_timeout(&addr, Duration::from_millis(250)).is_ok()
        {
            continue;
        }
        if read(&cfg) != initial || verify(&buf[..n], *peer.ip(), host, &auth, now()).is_none() {
            continue;
        }
        last_start = Some(Instant::now());
        let _ = Command::new(&python)
            .arg(root.join("app.py"))
            .args(["--no-browser", "--mobile"])
            .current_dir(root)
            .env("LOCALAPPDATA", &profile)
            .env("PYTHONUTF8", "1")
            .creation_flags(0x08000000)
            .spawn();
    }
    if read(&status)["pid"] == pid {
        let _ = fs::remove_file(status);
    }
    Some(())
}
fn main() {
    let _ = run();
}
