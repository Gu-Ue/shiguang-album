//! Restore in monitor work areas, after winit has enabled per-monitor DPI awareness.
use super::{geometry, ViewportBuilder};
use windows_sys::Win32::{
    Foundation::RECT,
    Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO},
    UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
};

#[derive(Clone, Copy)]
struct WorkArea {
    // Physical pixels, including negative coordinates on a left-hand display.
    rect: [f32; 4],
    scale: f32,
    primary: bool,
}

unsafe extern "system" fn collect(m: HMONITOR, _: HDC, _: *mut RECT, data: isize) -> i32 {
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..unsafe { std::mem::zeroed() }
    };
    if unsafe { GetMonitorInfoW(m, &mut info) } != 0 {
        let r = info.rcWork;
        let (mut dpi, mut y) = (0, 0);
        let ok = unsafe { GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dpi, &mut y) } >= 0;
        if r.right > r.left && r.bottom > r.top {
            let areas = unsafe { &mut *(data as *mut Vec<WorkArea>) };
            areas.push(WorkArea {
                rect: [r.left, r.top, r.right, r.bottom].map(|v| v as f32),
                scale: if ok && dpi > 0 {
                    dpi as f32 / 96.0
                } else {
                    1.0
                },
                primary: info.dwFlags & 1 != 0,
            });
        }
    }
    1
}

// Saved egui values are logical points on the old window's monitor.
// egui-winit initially guesses the primary scale, then reapplies the builder
// with the created window's own scale. Return points on the target monitor.
fn fit(areas: &[WorkArea], [x, y, w, h]: [f32; 4]) -> Option<[f32; 4]> {
    let main = areas.iter().find(|a| a.primary).or(areas.first())?;
    let target = areas.iter().find(|area| {
        let [l, t, r, b] = area.rect;
        (l..r).contains(&(x * area.scale)) && (t..b).contains(&(y * area.scale))
    });
    let area = target.unwrap_or(main);
    let [l, t, r, b] = area.rect;
    let width = (w * area.scale).min(r - l);
    let height = (h * area.scale).min(b - t);
    let (left, top) = if target.is_some() {
        (
            (x * area.scale).clamp(l, (r - width).max(l)),
            (y * area.scale).clamp(t, (b - height).max(t)),
        )
    } else {
        (l + (r - l - width) * 0.5, t + (b - t - height) * 0.5)
    };
    Some([left, top, width, height].map(|v| v / area.scale))
}

pub(super) fn restore(mut viewport: ViewportBuilder) -> ViewportBuilder {
    let g = geometry();
    let mut areas = Vec::<WorkArea>::new();
    // EnumDisplayMonitors calls collect synchronously, within the lifetime of areas.
    unsafe {
        EnumDisplayMonitors(
            std::ptr::null_mut(),
            std::ptr::null(),
            Some(collect),
            &mut areas as *mut _ as isize,
        );
    }
    let val = |key: &str| g[key].as_f64().unwrap_or(0.) as f32;
    let (w, h) = (val("width"), val("height"));
    let saved = (890.0..8192.).contains(&w) && (550.0..8192.).contains(&h);
    let rect = if saved {
        [val("x"), val("y"), w, h]
    } else {
        [f32::NAN, f32::NAN, 1150., 740.]
    };
    if let Some([x, y, w, h]) = fit(&areas, rect) {
        viewport = viewport
            .with_min_inner_size([w.min(890.), h.min(550.)])
            .with_inner_size([w, h])
            .with_position([x, y]);
    }
    // SW_MAXIMIZE also shows a hidden HWND. Keep it hidden until the GL
    // context and application are ready, otherwise eframe hides it again.
    viewport.with_maximized(false)
}

// DWM can continue scaling a borderless window after the first GL frame.
// Suppress only that initial transform. Leave all system preferences alone.
pub(super) struct StartupTransition(isize);

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(hwnd: isize, attribute: u32, value: *const i32, size: u32) -> i32;
}
impl StartupTransition {
    const FORCED_DISABLED: u32 = 3; // DWMWA_TRANSITIONS_FORCEDISABLED
    const SIZE: u32 = std::mem::size_of::<i32>() as u32;
    pub(super) fn begin(hwnd: isize) -> Option<Self> {
        // This attribute is set-only. A brand new HWND defaults to false.
        if hwnd != 0 && unsafe {
            DwmSetWindowAttribute(hwnd, Self::FORCED_DISABLED, &1, Self::SIZE) >= 0
        } {
            Some(Self(hwnd))
        } else {
            None
        }
    }
}
impl Drop for StartupTransition {
    fn drop(&mut self) {
        unsafe { DwmSetWindowAttribute(self.0, Self::FORCED_DISABLED, &0, Self::SIZE); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const PC: WorkArea = WorkArea {
        rect: [0., 0., 1920., 1040.],
        scale: 1.25,
        primary: true,
    };
    #[test]
    fn detached_monitor_and_large_saved_window() {
        assert_eq!(
            fit(&[PC], [1590., 898., 1930., 1050.]),
            Some([0., 0., 1536., 832.])
        );
        assert_eq!(
            fit(&[PC], [-980., 30., 900., 600.]),
            Some([318., 116., 900., 600.])
        );
    }
    #[test]
    fn drift_and_taskbar() {
        assert_eq!(
            fit(&[PC], [31., 64., 1066., 680.]),
            Some([31., 64., 1066., 680.])
        );
        assert_eq!(
            fit(&[PC], [1250., 770., 900., 600.]),
            Some([636., 232., 900., 600.])
        );
        assert_eq!(fit(&[], [0.; 4]), None);
    }
    #[test]
    fn second_display_with_its_own_scale() {
        let side = WorkArea {
            rect: [-1600., 0., 0., 900.],
            scale: 1.,
            primary: false,
        };
        assert_eq!(
            fit(&[PC, side], [-1550., 10., 1100., 700.]),
            Some([-1550., 10., 1100., 700.])
        );
    }

    #[test]
    fn mixed_dpi_reopen_does_not_shrink_or_drift() {
        let side = WorkArea {
            rect: [-1920., 0., 0., 1040.],
            scale: 1.,
            primary: false,
        };
        let saved = [-1250., 96., 970., 625.];
        let first = fit(&[PC, side], saved).unwrap();
        assert_eq!(first, saved);
        assert_eq!(fit(&[side, PC], first), Some(saved));
        let high = WorkArea { scale: 1.5, ..side };
        assert_eq!(
            fit(&[PC, high], [-1200., 240., 1000., 640.]),
            Some([-1200., 80. / 1.5, 1000., 640.])
        );
    }
}
