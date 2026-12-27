// Isolate the Media Foundation video surface from the egui overlay.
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
    fn SetWindowRgn(hwnd: isize, region: isize, redraw: i32) -> i32;
    fn SetWindowPos(hwnd: isize, after: isize, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
    fn ShowWindow(hwnd: isize, command: i32) -> i32;
    fn GetWindowThreadProcessId(hwnd: isize, process: *mut u32) -> u32;
    fn PostMessageW(hwnd: isize, message: u32, wparam: usize, lparam: isize) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateRoundRectRgn(x: i32, y: i32, right: i32, bottom: i32, dx: i32, dy: i32) -> isize;
    fn CombineRgn(dest: isize, first: isize, second: isize, mode: i32) -> i32;
    fn DeleteObject(handle: isize) -> i32;
}

#[derive(Clone, Copy, PartialEq)]
pub struct Surface {
    pub bounds: [i32; 4],
    pub radius: i32,
    // Popup bounds in client pixels, including the corner radius.
    pub menu: Option<[i32; 5]>,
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
    pub fn show(&self, surface: Surface) {
        let [x,y,w,h] = surface.bounds;
        // Native video sits above the GUI. Exclude the popup, leaving playback visible.
        unsafe {
            let d = (surface.radius * 2).clamp(1,w.min(h).max(1));
            let shape = CreateRoundRectRgn(0,0,w+1,h+1,d,d);
            if shape != 0 {
                if let Some([left,top,right,bottom,r])=surface.menu {
                    let cut = CreateRoundRectRgn(left-x,top-y,right-x+1,bottom-y+1,2*r,2*r);
                    if cut != 0 {
                        CombineRgn(shape,shape,cut,4); // RGN_DIFF
                        DeleteObject(cut);
                    }
                }
                // On success Windows owns the region.
                if SetWindowRgn(self.0,shape,1)==0 {DeleteObject(shape);}
            }
        }
        const SWP_NOACTIVATE: u32 = 0x10;
        const SWP_SHOWWINDOW: u32 = 0x40;
        if unsafe { SetWindowPos(self.0, 0, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW) } == 0 {
            self.hide();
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
        // the host, so post WM_CLOSE to our own control after Media Foundation shuts down.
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
        fn GetWindowLongW(hwnd:isize,index:i32)->i32;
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
        old.show(Surface{bounds:[20,20,700,450],radius:18,menu:Some([540,20,750,140,20])});
        #[link(name="user32")]
        extern "system" {fn GetWindowRgn(hwnd:isize,rgn:isize)->i32;}
        #[link(name="gdi32")]
        extern "system" {fn PtInRegion(rgn:isize,x:i32,y:i32)->i32;}
        unsafe {
            let r=CreateRoundRectRgn(0,0,1,1,1,1);
            assert!(GetWindowRgn(old.handle(),r)>0);
            assert_eq!(PtInRegion(r,0,0),0);
            assert_ne!(PtInRegion(r,300,100),0);
            assert_eq!(PtInRegion(r,620,60),0);
            old.show(Surface{bounds:[20,20,700,450],radius:18,menu:None});
            assert!(GetWindowRgn(old.handle(),r)>0);
            assert_ne!(PtInRegion(r,620,60),0);
            DeleteObject(r);
        }
        assert!(shown(&old));
        old.hide();
        next.show(Surface{bounds:[20,20,500,450],radius:0,menu:None});
        assert!(!shown(&old));
        assert!(shown(&next));
        drop(old);
        drop(next);
        unsafe {
            DestroyWindow(parent);
        }
    }
}
