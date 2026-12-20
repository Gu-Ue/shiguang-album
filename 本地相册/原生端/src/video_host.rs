// Qt owns a native child, which egui cannot paint over. Give each playback
// its own Rust-owned clipping parent, hidden before any decoder teardown.
use std::ptr::null;

#[link(name = "user32")]
extern "system" {
    fn CreateWindowExW(
        ex: u32,
        class: *const u16,
        name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: isize,
        menu: isize,
        instance: isize,
        param: *const (),
    ) -> isize;
    fn SetWindowPos(hwnd: isize, after: isize, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
    fn ShowWindow(hwnd: isize, command: i32) -> i32;
    fn GetWindow(hwnd: isize, which: u32) -> isize;
    fn GetWindowLongW(hwnd: isize, index: i32) -> i32;
    fn GetWindowThreadProcessId(hwnd: isize, process: *mut u32) -> u32;
    fn PostMessageW(hwnd: isize, message: u32, wparam: usize, lparam: isize) -> i32;
}

pub struct VideoHost(isize);

impl VideoHost {
    pub fn new(parent: isize) -> std::io::Result<Self> {
        let class: Vec<_> = "STATIC".encode_utf16().chain([0]).collect();
        const WS_CHILD: u32 = 0x40000000;
        const WS_CLIPCHILDREN: u32 = 0x02000000;
        const WS_CLIPSIBLINGS: u32 = 0x04000000;
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                null(),
                WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS | 4, // SS_BLACKRECT
                0,
                0,
                640,
                360,
                parent,
                0,
                0,
                null(),
            )
        };
        if hwnd == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(Self(hwnd))
    }
    pub fn handle(&self) -> isize {
        self.0
    }
    pub fn show(&self, [x, y, w, h]: [i32; 4]) {
        const SWP_NOACTIVATE: u32 = 0x10;
        const SWP_SHOWWINDOW: u32 = 0x40;
        if unsafe { SetWindowPos(self.0, 0, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW) } == 0 {
            self.hide();
        }
    }
    pub fn visible(&self) -> bool {
        unsafe { GetWindowLongW(self.0, -16) & 0x10000000 != 0 }
    }
    pub fn child_ready(&self) -> bool {
        // IsWindowVisible also checks ancestors. This parent is still hidden.
        unsafe {
            let child = GetWindow(self.0, 5); // GW_CHILD
            child != 0 && GetWindowLongW(child, -16) & 0x10000000 != 0
        }
    }
    pub fn hide(&self) {
        unsafe {
            ShowWindow(self.0, 0);
        }
    }
}

impl Drop for VideoHost {
    fn drop(&mut self) {
        // The reaper can run off the UI thread. Only the creator may destroy
        // the host, so post WM_CLOSE to our own control once Qt has exited.
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(self.0, &mut pid);
            if pid == std::process::id() {
                PostMessageW(self.0, 0x0010, 0, 0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[link(name = "user32")]
    extern "system" {
        fn DestroyWindow(hwnd: isize) -> i32;
    }

    #[test]
    fn closing_hides_only_the_current_slot_before_player_exit() {
        // This parent is never shown. Check the actual children's WS_VISIBLE
        // bits rather than the effective visibility of their whole ancestry.
        let class: Vec<_> = "STATIC".encode_utf16().chain([0]).collect();
        let parent = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                null(),
                0x80000000,
                0,
                0,
                800,
                500,
                0,
                0,
                0,
                null(),
            )
        };
        assert_ne!(parent, 0);
        let old = VideoHost::new(parent).unwrap();
        let next = VideoHost::new(parent).unwrap();
        let shown = |h: &VideoHost| unsafe { GetWindowLongW(h.handle(), -16) & 0x10000000 != 0 };
        assert!(!shown(&old));
        old.show([20, 20, 700, 450]);
        assert!(shown(&old));
        old.hide();
        next.show([20, 20, 500, 450]);
        assert!(!shown(&old));
        assert!(shown(&next));
        drop(old);
        drop(next);
        unsafe {
            DestroyWindow(parent);
        }
    }
}
