//! Minimal Windows SDK mfplay.h binding. COM objects live only on their playback thread.
//! Load the system component on demand so gallery startup never requires a decoder.
use std::{ffi::c_void, os::windows::ffi::OsStrExt, path::Path, ptr::null, sync::OnceLock};

type Hr = i32;
type Obj = *mut *const Vtable;
type Method = unsafe extern "system" fn(Obj) -> Hr;
type Clock = unsafe extern "system" fn(Obj, *const [u32; 4], *mut Time) -> Hr;
type Create = unsafe extern "system" fn(*const u16, i32, u32, *const c_void, isize, *mut Obj) -> Hr;
// MFP_POSITIONTYPE_100NS is GUID_NULL. PROPVARIANT carries a signed or unsigned 64-bit value.
#[repr(C)]
#[derive(Default)]
struct Time {
    vt: u16,
    reserved: [u16; 3],
    value: i64,
    extra: usize,
}
#[repr(C)]
struct Vtable {
    unknown: [usize; 2],
    release: unsafe extern "system" fn(Obj) -> u32,
    play: Method,
    pause: Method,
    stop_step: [usize; 2],
    seek: unsafe extern "system" fn(Obj, *const [u32; 4], *const Time) -> Hr,
    position: Clock,
    duration: Clock,
    rate: unsafe extern "system" fn(Obj, f32) -> Hr,
    current_rate: unsafe extern "system" fn(Obj, *mut f32) -> Hr,
    supported: usize,
    state: unsafe extern "system" fn(Obj, *mut i32) -> Hr,
    items_and_get_volume: [usize; 6],
    volume: unsafe extern "system" fn(Obj, f32) -> Hr,
    balance: [usize; 2],
    muted: unsafe extern "system" fn(Obj, *mut i32) -> Hr,
    mute: unsafe extern "system" fn(Obj, i32) -> Hr,
    size: unsafe extern "system" fn(Obj, *mut [i32; 2], *mut [i32; 2]) -> Hr,
    video_properties: [usize; 6],
    update: Method,
    border_effects: [usize; 5],
    shutdown: Method,
}
#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryExW(name: *const u16, file: isize, flags: u32) -> isize;
    fn GetProcAddress(module: isize, name: *const u8) -> *const c_void;
}
#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(reserved: *const c_void, model: u32) -> Hr;
    fn CoUninitialize();
}
#[link(name = "user32")]
extern "system" {
    fn PeekMessageW(msg: *mut usize, window: isize, min: u32, max: u32, remove: u32) -> i32;
    fn DispatchMessageW(msg: *const usize) -> isize;
}

pub struct Apartment;
impl Apartment {
    pub fn init() -> Option<Self> {
        if unsafe { CoInitializeEx(null(), 0) } < 0 {
            return None;
        }
        Some(Self)
    }
    pub fn pump(&self) {
        // MFPlay posts to a message-only window even when no callback is registered.
        let mut msg = [0usize; 16];
        unsafe {
            while PeekMessageW(msg.as_mut_ptr(), 0, 0, 0, 1) != 0 {
                DispatchMessageW(msg.as_ptr());
            }
        }
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

fn factory() -> Option<Create> {
    static PROC: OnceLock<Option<Create>> = OnceLock::new();
    *PROC.get_or_init(|| unsafe {
        let name: Vec<_> = "mfplay.dll".encode_utf16().chain([0]).collect();
        let module = LoadLibraryExW(name.as_ptr(), 0, 0x800); // LOAD_LIBRARY_SEARCH_SYSTEM32
        if module == 0 {
            return None;
        }
        let proc = GetProcAddress(module, b"MFPCreateMediaPlayer\0".as_ptr());
        if proc.is_null() {
            return None;
        }
        Some(std::mem::transmute::<*const c_void, Create>(proc))
    })
}
pub struct Player<'a> {
    p: Obj,
    _com: &'a Apartment,
}
impl<'a> Player<'a> {
    fn methods(&self) -> &Vtable {
        unsafe { &**self.p }
    }
    pub fn open(com: &'a Apartment, file: &Path, slot: isize) -> Option<Self> {
        let path: Vec<_> = file.as_os_str().encode_wide().chain([0]).collect();
        let mut p = std::ptr::null_mut();
        // No automatic playback. Confirm mute after the item is ready, before Play.
        if unsafe { factory()?(path.as_ptr(), 0, 0, null(), slot, &mut p) } < 0 || p.is_null() {
            return None;
        }
        Some(Self { p, _com: com })
    }
    pub fn state(&self) -> Option<i32> {
        let mut value = 0;
        (unsafe { (self.methods().state)(self.p, &mut value) } >= 0).then_some(value)
    }
    pub fn aspect(&self) -> Option<f32> {
        let mut size = [0; 2];
        let mut display = [0; 2];
        if unsafe {(self.methods().size)(self.p, &mut size, &mut display)} < 0 {return None;}
        let [w,h]=if display.iter().all(|&v|v>0){display}else{size};
        (w>0 && h>0).then(||w as f32 / h as f32)
    }
    pub fn play(&self) -> bool {
        unsafe { (self.methods().play)(self.p) >= 0 }
    }
    pub fn pause(&self) {
        unsafe {
            (self.methods().pause)(self.p);
        }
    }
    pub fn refresh(&self) {
        unsafe {
            (self.methods().update)(self.p);
        }
    }
    pub fn mute(&self, on: bool) -> bool {
        let mut value = 0;
        unsafe {
            (self.methods().mute)(self.p, on as i32) >= 0
                && (self.methods().muted)(self.p, &mut value) >= 0
                && (value != 0) == on
        }
    }
    pub fn volume(&self, v: f32) {
        unsafe {
            (self.methods().volume)(self.p, v.clamp(0., 1.));
        }
    }
    pub fn speed(&self, v: f32) -> bool {
        unsafe { (self.methods().rate)(self.p, v) >= 0 }
    }
    pub fn rate(&self) -> f32 {
        let mut rate = 1.;
        unsafe {
            (self.methods().current_rate)(self.p, &mut rate);
        }
        rate
    }
    fn time(&self, method: Clock) -> Option<f64> {
        let mut v = Time::default();
        (unsafe { method(self.p, &[0; 4], &mut v) } >= 0 && matches!(v.vt, 20 | 21))
            .then_some(v.value as f64 / 1e7)
    }
    pub fn position(&self) -> Option<f64> {
        self.time(self.methods().position)
    }
    pub fn duration(&self) -> Option<f64> {
        self.time(self.methods().duration)
    }
    pub fn seek(&self, t: f64) {
        let v = Time {
            vt: 20,
            value: (t * 1e7) as i64,
            ..Default::default()
        };
        unsafe {
            (self.methods().seek)(self.p, &[0; 4], &v);
        }
    }
}
impl Drop for Player<'_> {
    fn drop(&mut self) {
        unsafe {
            (self.methods().shutdown)(self.p);
            (self.methods().release)(self.p);
        }
    }
}
