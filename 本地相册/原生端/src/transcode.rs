//! Local, seekable H.264/AAC conversion. The Media Foundation session owns the output.
use super::native_video::Failure;
use std::{
    fs, io,
    os::windows::{
        ffi::OsStrExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{Storage::FileSystem::GetDiskFreeSpaceExW, System::JobObjects::*};

static SLOT: Mutex<()> = Mutex::new(());
const RESERVE: u64 = 256 * 1024 * 1024;
const LIMIT: Duration = Duration::from_secs(900);

fn binary(base: &Path) -> Option<PathBuf> {
    let bundled = base.join("原生端/ffmpeg.exe");
    if bundled.is_file() {
        return Some(bundled);
    }
    let mut environments = vec![base.join(".env")];
    if let Some(py) = std::env::var_os("ALBUM_PYTHON") {
        if let Some(parent) = Path::new(&py).parent().filter(|p| p.is_absolute()) {
            environments.push(parent.to_owned());
            if parent.file_name()?.eq_ignore_ascii_case("Scripts") {
                environments.push(parent.parent()?.to_owned());
            }
        }
    }
    // Never execute an arbitrary ffmpeg on PATH, in the current directory or next to a photo.
    for env in environments {
        let dir = env.join("Lib/site-packages/imageio_ffmpeg/binaries");
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let s = name.to_string_lossy();
                if s.starts_with("ffmpeg-win-x86_64-")
                    && s.ends_with(".exe")
                    && entry.file_type().is_ok_and(|x| x.is_file())
                {
                    return Some(entry.path());
                }
            }
        }
    }
    None
}

pub struct Clip(PathBuf);
impl Clip {
    pub fn path(&self) -> &Path {
        &self.0
    }
    fn create(base: &Path) -> io::Result<Self> {
        let parent = base.join("原生端");
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let folder = parent.join(format!(".play-{}-{stamp}", std::process::id()));
        fs::create_dir(&folder)?;
        Ok(Self(folder.join("preview.mp4")))
    }
}
impl Drop for Clip {
    fn drop(&mut self) {
        // The system renderer can briefly retain the handle after Shutdown.
        for _ in 0..30 {
            match fs::remove_file(&self.0) {
                Ok(()) => break,
                Err(e) if e.kind() == io::ErrorKind::NotFound => break,
                Err(_) => thread::sleep(Duration::from_millis(30)),
            }
        }
        if let Some(folder) = self.0.parent() {
            let _ = fs::remove_dir(folder);
        }
    }
}
fn free(folder: &Path) -> u64 {
    let path: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
    let mut bytes = 0;
    unsafe {
        GetDiskFreeSpaceExW(
            path.as_ptr(),
            &mut bytes,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        );
    }
    bytes
}

// If the GUI exits unexpectedly, Windows closes the last job handle and kills FFmpeg.
fn job(child: &Child) -> io::Result<OwnedHandle> {
    unsafe {
        let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if h.is_null() {
            return Err(io::Error::last_os_error());
        }
        let handle = OwnedHandle::from_raw_handle(h);
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            h,
            JobObjectExtendedLimitInformation,
            (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            std::mem::size_of_val(&info) as u32,
        ) == 0
            || AssignProcessToJobObject(h, child.as_raw_handle()) == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(handle)
    }
}

struct Encoder(Child);
impl Drop for Encoder {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub fn convert(base: &Path, input: &Path, cancel: &AtomicBool) -> Result<Clip, Failure> {
    use Failure::*;
    let executable = binary(base).ok_or(Missing)?;
    let _slot = loop {
        if cancel.load(Ordering::Acquire) {
            return Err(Cancelled);
        }
        match SLOT.try_lock() {
            Ok(s) => break s,
            Err(std::sync::TryLockError::Poisoned(e)) => break e.into_inner(),
            Err(_) => thread::sleep(Duration::from_millis(25)),
        }
    };
    let clip = Clip::create(base).map_err(|_| Space)?;
    let folder = clip.path().parent().ok_or(Space)?;
    let budget = free(folder).saturating_sub(RESERVE);
    if budget < 8 * 1024 * 1024 {
        return Err(Space);
    }
    let mut proc = Command::new(executable);
    proc.current_dir(folder).creation_flags(0x08000000 | 0x00004000) // Hidden, below normal priority
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .args(["-nostdin","-n","-v","error","-protocol_whitelist","file",
            "-format_whitelist","mov,avi,matroska,webm,mpeg,mpegts","-threads","2","-i"])
        .arg(input)
        .args(["-map","0:V:0","-map","0:a:0?","-map_metadata","-1","-map_chapters","-1",
        "-vf",r"scale=min(1280\,iw):min(1280\,ih):force_original_aspect_ratio=decrease:force_divisible_by=2",
        "-c:v","libx264","-threads","2","-pix_fmt","yuv420p","-crf","21","-preset","veryfast",
        "-force_key_frames","expr:gte(t,n_forced*0.5)","-c:a","aac","-ar","44100","-ac","2",
        "-b:a","128k","-fs",&budget.to_string(),"-f","mp4"])
        .arg(clip.path());
    let mut encoder = Encoder(proc.spawn().map_err(|_| Missing)?);
    let _job = job(&encoder.0).map_err(|_| Conversion)?;
    let start = Instant::now();
    let mut checked = start;
    loop {
        if cancel.load(Ordering::Acquire) {
            return Err(Cancelled);
        }
        if start.elapsed() > LIMIT {
            return Err(Timeout);
        }
        if checked.elapsed() > Duration::from_millis(400) {
            if free(folder) < RESERVE {
                return Err(Space);
            }
            checked = Instant::now();
        }
        if let Some(status) = encoder.0.try_wait().map_err(|_| Conversion)? {
            let size = clip.path().metadata().map_err(|_| Conversion)?.len();
            if size >= budget {
                return Err(Space);
            }
            if !status.success() || size == 0 {
                return Err(Conversion);
            }
            return Ok(clip);
        }
        thread::sleep(Duration::from_millis(35));
    }
}
