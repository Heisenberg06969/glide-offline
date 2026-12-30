//! Click-through windows to draw in, and a look at the screen behind them for the glass to bend.

use crate::shape::Behind;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;
use tiny_skia::{Color, PixmapMut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub fn to_bgra(data: &mut [u8]) {
    data.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p.swap(0, 2));
}

pub unsafe fn dib(w: i32, h: i32) -> (HBITMAP, *mut u8) {
    unsafe {
        let mut info: BITMAPINFO = std::mem::zeroed();
        let size = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader = BITMAPINFOHEADER { biSize: size, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        (bitmap, bits as *mut u8)
    }
}

/// A picture in memory that Windows can also draw into. Only ever grows, in steps.
struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    bits: *mut u8,
    w: i32,
    h: i32,
}

impl Canvas {
    unsafe fn new() -> Self {
        Canvas { dc: unsafe { CreateCompatibleDC(null_mut()) }, bitmap: null_mut(), bits: null_mut(), w: 0, h: 0 }
    }

    unsafe fn fit(&mut self, w: i32, h: i32) -> bool {
        if w <= self.w && h <= self.h && w * h * 6 > self.w * self.h {
            return true;
        }
        let up = |n: i32| (n + 63) / 64 * 64;
        let (w, h) = (up(w), up(h));
        unsafe {
            let (bitmap, bits) = dib(w, h);
            if bitmap.is_null() {
                return false;
            }
            SelectObject(self.dc, bitmap);
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap);
            }
            (self.bitmap, self.bits, self.w, self.h) = (bitmap, bits, w, h);
        }
        true
    }
}

/// A click-through window that Windows blends over everything else.
pub struct Overlay {
    pub hwnd: HWND,
    canvas: Canvas,
    pub visible: bool,
}

impl Overlay {
    pub unsafe fn new(class: *const u16, title: *const u16, instance: HINSTANCE) -> Self {
        let style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        unsafe {
            let hwnd = CreateWindowExW(style, class, title, WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), instance, null());
            Overlay { hwnd, canvas: Canvas::new(), visible: false }
        }
    }

    /// Lets `draw` fill a clear picture `w` by `h`, then shows it with its corner at `x`, `y`.
    pub unsafe fn paint(&mut self, x: i32, y: i32, w: i32, h: i32, draw: impl FnOnce(&mut PixmapMut)) {
        unsafe {
            if w < 1 || h < 1 || !self.canvas.fit(w, h) {
                return;
            }
            GdiFlush();
            let wide = self.canvas.w;
            let data = std::slice::from_raw_parts_mut(self.canvas.bits, (wide * h * 4) as usize);
            let Some(mut pic) = PixmapMut::from_bytes(data, wide as u32, h as u32) else { return };
            pic.fill(Color::TRANSPARENT);
            draw(&mut pic);
            to_bgra(data);
            let blend =
                BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            let (at, size, zero) = (POINT { x, y }, SIZE { cx: w, cy: h }, POINT { x: 0, y: 0 });
            UpdateLayeredWindow(self.hwnd, null_mut(), &at, &size, self.canvas.dc, &zero, 0, &blend, ULW_ALPHA);
            if !self.visible {
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.visible = true;
            }
        }
    }

    pub unsafe fn hide(&mut self) {
        if self.visible {
            unsafe { ShowWindow(self.hwnd, SW_HIDE) };
            self.visible = false;
        }
    }

    /// Other apps keep raising themselves, so this has to be repeated.
    pub unsafe fn stay_on_top(&self) {
        if self.visible {
            unsafe { SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
        }
    }

    /// Keeps our own picture out of what we read from the screen. Also keeps it out of screenshots.
    pub unsafe fn leave_out_of_captures(&self, out: bool) -> bool {
        unsafe { SetWindowDisplayAffinity(self.hwnd, if out { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE }) != 0 }
    }
}

#[derive(Clone, Copy, Default)]
struct Want {
    on: bool,
    moving: bool,
    area: (i32, i32, i32, i32),
}

struct Shared {
    want: Mutex<Want>,
    asked: Condvar,
    shot: Mutex<Arc<Behind>>,
    /// Goes up whenever the picture is a different one.
    serial: AtomicU32,
}

/// Reads the screen around the cursor. A read takes about 10 ms, so it runs beside the animation.
/// Nothing is stored or sent anywhere: each picture replaces the last one in memory.
pub struct Eye(Arc<Shared>);

struct Window(HWND);
// SAFETY: only used to post a message, which any thread may do.
unsafe impl Send for Window {}

impl Eye {
    pub fn new(hwnd: HWND) -> Self {
        let shared =
            Arc::new(Shared { want: Default::default(), asked: Condvar::new(), shot: Default::default(), serial: AtomicU32::new(0) });
        let (theirs, window) = (shared.clone(), Window(hwnd));
        std::thread::spawn(move || {
            let window = window;
            unsafe { watch(&theirs, window.0) }
        });
        Eye(shared)
    }

    pub fn look(&self, x: i32, y: i32, w: i32, h: i32, moving: bool) {
        *self.0.want.lock().unwrap() = Want { on: true, moving, area: (x, y, w, h) };
        if moving {
            self.0.asked.notify_one();
        }
    }

    pub fn close(&self) {
        self.0.want.lock().unwrap().on = false;
    }

    pub fn latest(&self) -> Arc<Behind> {
        self.0.shot.lock().unwrap().clone()
    }

    pub fn serial(&self) -> u32 {
        self.0.serial.load(Relaxed)
    }
}

unsafe fn watch(s: &Shared, hwnd: HWND) {
    unsafe {
        let mut canvas = Canvas::new();
        let mut last = Arc::new(Behind::default());
        loop {
            let want = *s.asked.wait_while(s.want.lock().unwrap(), |w| !w.on).unwrap();
            let shot = grab(&mut canvas, want.area);
            let same = (shot.x, shot.y, shot.w, shot.h) == (last.x, last.y, last.w, last.h) && shot.px == last.px;
            if !same {
                last = Arc::new(shot);
                *s.shot.lock().unwrap() = last.clone();
                s.serial.fetch_add(1, Relaxed);
                if !want.moving {
                    PostMessageW(hwnd, WM_NULL, 0, 0); // something changed under a still cursor
                }
            }
            // at rest, look now and then, and more often while something moves behind the glass
            let pause = if want.moving {
                4
            } else if same {
                120
            } else {
                33
            };
            let lock = s.want.lock().unwrap();
            _ = s.asked.wait_timeout_while(lock, Duration::from_millis(pause), |w| want.moving || !w.moving);
        }
    }
}

unsafe fn grab(canvas: &mut Canvas, (x, y, w, h): (i32, i32, i32, i32)) -> Behind {
    unsafe {
        // stay on the desktop: outside it there is only black
        let m = |i| GetSystemMetrics(i);
        let (left, top) = (m(SM_XVIRTUALSCREEN), m(SM_YVIRTUALSCREEN));
        let (right, bottom) = (left + m(SM_CXVIRTUALSCREEN), top + m(SM_CYVIRTUALSCREEN));
        let (x1, y1) = ((x + w).min(right), (y + h).min(bottom));
        let (x, y) = (x.max(left), y.max(top));
        let (w, h) = (x1 - x, y1 - y);
        if w < 2 || h < 2 || !canvas.fit(w, h) {
            return Behind::default();
        }
        let screen = GetDC(null_mut());
        let ok = BitBlt(canvas.dc, 0, 0, w, h, screen, x, y, SRCCOPY) != 0;
        ReleaseDC(null_mut(), screen);
        GdiFlush();
        if !ok {
            return Behind::default();
        }
        let all = std::slice::from_raw_parts(canvas.bits as *const u32, (canvas.w * h) as usize);
        let px = all.chunks(canvas.w as usize).flat_map(|row| &row[..w as usize]).map(|p| p & 0xFFFFFF).collect();
        Behind { x, y, w, h, px }
    }
}
