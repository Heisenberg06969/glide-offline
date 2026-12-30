//! The glass panel near the clock. The cursor runs in its own small program; this one starts when the
//! panel is opened, stays ready for a few minutes so it opens at once the next time, and then leaves.
#![windows_subsystem = "windows"]

#[allow(dead_code)] // the cursor uses the rest
mod settings;
mod update;

use settings::{KEYS, get, is};
use std::borrow::Cow;
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tao::dpi::{PhysicalPosition, PhysicalSize};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::windows::{WindowBuilderExtWindows, WindowExtWindows};
use tao::window::{Window, WindowBuilder};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;
use wry::http::Response;
use wry::{NewWindowResponse, WebContext, WebViewBuilder};

const RELOAD: u32 = WM_APP + 2;
const FOCUS: u32 = WM_APP + 3;
const NEWER: u32 = WM_APP + 4;
const RUN: *const u16 = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
/// Window size at 100% scaling: the panel plus room for its shadow and its bounce.
const ROOM: (f32, f32) = (402.0, 580.0);
/// How long it waits, hidden, before leaving.
const STAY: Duration = Duration::from_secs(180);

/// The running cursor's window, or null.
fn engine() -> HWND {
    unsafe { FindWindowW(w!("GlideCursor"), null()) }
}

fn tell(message: u32, value: usize) {
    let hwnd = engine();
    // a null window would send it to ourselves
    if !hwnd.is_null() {
        unsafe { PostMessageW(hwnd, message, value, 0) };
    }
}

fn start_engine() {
    if let Ok(exe) = std::env::current_exe() {
        _ = std::process::Command::new(exe.with_file_name("Glide.exe")).arg("--quiet").spawn();
    }
}

fn starts_with_windows() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, w!("Glide"), RRF_RT_REG_SZ, null_mut(), null_mut(), null_mut()) == 0 }
}

fn start_with_windows(on: bool) {
    unsafe {
        if !on {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, w!("Glide"));
        } else if let Ok(exe) = std::env::current_exe() {
            let line = format!("\"{}\" --quiet\0", exe.with_file_name("Glide.exe").display());
            let line: Vec<u16> = line.encode_utf16().collect();
            RegSetKeyValueW(HKEY_CURRENT_USER, RUN, w!("Glide"), REG_SZ, line.as_ptr() as _, line.len() as u32 * 2);
        }
    }
}

/// What the page shows, as JSON. Every value is a number, except the version.
fn state() -> String {
    settings::load();
    let hwnd = engine();
    let end = if hwnd.is_null() { 0 } else { unsafe { GetPropW(hwnd, w!("GlideFocusEnd")) as u64 } };
    let left = end.saturating_sub(unsafe { GetTickCount64() });
    let mut out = format!("{{\"running\":{},\"startup\":{},\"left\":{left}", !hwnd.is_null() as u8, starts_with_windows() as u8);
    for (i, key) in KEYS.iter().enumerate() {
        out += &format!(",\"{}\":{}", key.0, get(i));
    }
    out + &format!(",\"version\":\"{}\"}}", update::VERSION)
}

/// Commands from the page: "set name value", "focus seconds", "startup 0 or 1".
fn obey(command: &str) {
    let words: Vec<&str> = command.split(' ').collect();
    let number = |n: usize| words.get(n).and_then(|v| v.parse::<u32>().ok());
    match (words[0], number(1), number(2)) {
        ("set", _, Some(value)) => {
            let Some(key) = KEYS.iter().position(|k| Some(&k.0) == words.get(1)) else { return };
            settings::set(key, value);
            if key == settings::ON && is(settings::ON) && engine().is_null() {
                start_engine();
            }
            tell(RELOAD, 0);
        }
        ("focus", Some(seconds), _) => tell(FOCUS, seconds as usize),
        ("startup", Some(on), _) => start_with_windows(on != 0),
        _ => {}
    }
}

/// Puts the window in the corner by the clock, on the screen the mouse is on.
/// Returns a picture of the desktop that it is about to cover, for the glass to bend.
/// ponytail: one picture per opening. Clicking elsewhere closes the panel, so it rarely gets old.
fn place(window: &Window) -> Vec<u8> {
    unsafe {
        let mut at = POINT { x: 0, y: 0 };
        GetCursorPos(&mut at);
        let screen = MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..std::mem::zeroed() };
        GetMonitorInfoW(screen, &mut info);
        let (mut dpi, mut same) = (96, 96);
        GetDpiForMonitor(screen, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
        let area = info.rcWork;
        let fit = |v: f32, most: i32| ((v * dpi as f32 / 96.0) as i32).min(most).max(1);
        let (w, h) = (fit(ROOM.0, area.right - area.left), fit(ROOM.1, area.bottom - area.top));
        let (x, y) = (area.right - w, area.bottom - h);
        // twice, because moving to a screen with another scaling changes the size
        for _ in 0..2 {
            window.set_outer_position(PhysicalPosition::new(x, y));
            window.set_inner_size(PhysicalSize::new(w as u32, h as u32));
        }
        photograph(x, y, w, h)
    }
}

/// A piece of the screen as a BMP file in memory.
unsafe fn photograph(x: i32, y: i32, w: i32, h: i32) -> Vec<u8> {
    unsafe {
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bitmap.is_null() {
            return vec![];
        }
        let (screen, dc) = (GetDC(null_mut()), CreateCompatibleDC(null_mut()));
        let old = SelectObject(dc, bitmap);
        BitBlt(dc, 0, 0, w, h, screen, x, y, SRCCOPY);
        GdiFlush();
        let size = (w * h * 4) as usize;
        let mut file = Vec::with_capacity(54 + size);
        file.extend(b"BM");
        for v in [54 + size as u32, 0, 54, 40, w as u32, h as u32, 1 | 32 << 16, 0, size as u32, 0, 0, 0, 0] {
            file.extend(v.to_le_bytes());
        }
        file.extend(std::slice::from_raw_parts(bits as *const u8, size));
        file[54..].as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 255);
        SelectObject(dc, old);
        DeleteObject(bitmap);
        DeleteDC(dc);
        ReleaseDC(null_mut(), screen);
        file
    }
}

/// The page asks for its files under these names; nothing else exists.
fn file(path: &str) -> Option<(&'static str, &'static [u8])> {
    Some(match path {
        "/" => ("text/html; charset=utf-8", include_bytes!("../ui/panel.html")),
        "/Onest.ttf" => ("font/ttf", include_bytes!("../assets/Onest.ttf")),
        "/glass.png" => ("image/png", include_bytes!("../ui/glass.png")),
        "/metal.png" => ("image/png", include_bytes!("../ui/metal.png")),
        "/ink.png" => ("image/png", include_bytes!("../ui/ink.png")),
        "/clay.png" => ("image/png", include_bytes!("../ui/clay.png")),
        _ => return None,
    })
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--check") {
        if update::check().is_some() {
            tell(NEWER, 0);
        }
        return;
    }
    let again = unsafe { CreateEventW(null(), 0, 0, w!("Local\\GlidePanelOpen")) } as usize;
    unsafe {
        let _only_one = CreateMutexW(null(), 0, w!("Local\\GlidePanel"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            AllowSetForegroundWindow(ASFW_ANY);
            SetEvent(again as HANDLE);
            return;
        }
    }
    if engine().is_null() {
        start_engine();
    }

    let events = EventLoopBuilder::<String>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_title("Glide panel")
        .with_decorations(false)
        .with_transparent(true)
        .with_undecorated_shadow(false)
        .with_resizable(false)
        .with_always_on_top(true)
        .with_skip_taskbar(true)
        .with_visible(false)
        .build(&events);
    let Ok(window) = window else { return };
    let hwnd = window.hwnd() as HWND;

    let behind = Arc::new(Mutex::new(vec![]));
    let data = std::env::var_os("LOCALAPPDATA").map(|d| std::path::Path::new(&d).join("Glide").join("webview"));
    let mut context = WebContext::new(data);
    let (page, opener, picture) = (events.create_proxy(), events.create_proxy(), behind.clone());
    let updater = events.create_proxy();
    let view = WebViewBuilder::new_with_web_context(&mut context)
        .with_custom_protocol("glide".into(), move |_, request| {
            let path = request.uri().path();
            let (kind, body) = match file(path) {
                Some((kind, bytes)) => (kind, Cow::Borrowed(bytes)),
                None if path == "/behind" => ("image/bmp", Cow::Owned(picture.lock().unwrap().clone())),
                None => return Response::builder().status(404).body(Cow::Borrowed(&[][..])).unwrap_or_default(),
            };
            Response::builder().header("Content-Type", kind).header("Cache-Control", "no-store").body(body).unwrap_or_default()
        })
        .with_ipc_handler(move |request| _ = page.send_event(request.into_body()))
        // the page never leaves home and opens nothing
        .with_navigation_handler(|url| url.starts_with("http://glide.") || url.starts_with("glide:"))
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_transparent(true)
        .with_hotkeys_zoom(false)
        .with_url("glide://localhost/")
        .build(&window);
    let Ok(view) = view else {
        let sorry = w!(
            "The Glide panel needs Microsoft Edge WebView2, which is missing on this PC. Glide itself still works: right-click its icon near the clock."
        );
        unsafe { MessageBoxW(null_mut(), sorry, w!("Glide"), MB_ICONWARNING) };
        return;
    };
    // the tray icon was clicked while we were waiting, hidden
    std::thread::spawn(move || {
        while unsafe { WaitForSingleObject(again as HANDLE, INFINITE) } == WAIT_OBJECT_0 {
            _ = opener.send_event("open".into());
        }
    });

    let (mut open, mut focused, mut changed, mut looked, mut count) = (false, false, Instant::now(), Instant::now(), 0);
    events.run(move |event, _, flow| {
        if matches!(event, Event::WindowEvent { event: WindowEvent::CloseRequested, .. }) {
            *flow = ControlFlow::Exit; // the installer asks this way
            return;
        }
        let mut close = false;
        let mut fresh = false;
        if let Event::UserEvent(command) = event {
            match command.as_str() {
                // clicking the icon while the panel is open has just closed it, so leave it closed
                "ready" | "open" if !open && (count == 0 || changed.elapsed() > Duration::from_millis(450)) => {
                    count += 1;
                    *behind.lock().unwrap() = place(&window);
                    _ = view.evaluate_script(&format!("update({})", state()));
                    window.set_visible(true);
                    window.set_focus();
                    _ = view.focus();
                    _ = view.evaluate_script(&format!("show({count})"));
                    (open, focused, changed) = (true, false, Instant::now());
                }
                "close" => close = true,
                "ready" | "open" => {}
                "check" | "update" => {
                    let (updater, install) = (updater.clone(), command == "update");
                    std::thread::spawn(move || {
                        // when an update starts, its installer closes this window
                        let news = if install {
                            update::install().is_none().then(|| "failed".to_string())
                        } else {
                            update::check().map(|n| n.version)
                        };
                        if let Some(news) = news {
                            _ = updater.send_event(format!("news {news}"));
                        }
                    });
                }
                command if command.starts_with("news ") => {
                    // a version number or "failed", nothing that could end the string
                    let news: String = command[5..].chars().filter(|c| c.is_ascii_alphanumeric() || *c == '.').collect();
                    _ = view.evaluate_script(&format!("news('{news}')"));
                }
                "quit" => {
                    tell(WM_CLOSE, 0);
                    *flow = ControlFlow::Exit;
                    return;
                }
                command => {
                    obey(command);
                    fresh = true;
                }
            }
        }
        if open {
            let front = unsafe { GetForegroundWindow() } == hwnd;
            focused |= front;
            // clicked somewhere else
            if close || focused && !front {
                (open, changed) = (false, Instant::now());
                _ = view.evaluate_script("shut()");
            } else if fresh || looked.elapsed() > Duration::from_millis(400) {
                // shortcuts and the tray menu change things too
                looked = Instant::now();
                _ = view.evaluate_script(&format!("update({})", state()));
            }
        } else if window.is_visible() && changed.elapsed() > Duration::from_millis(270) && count > 0 {
            window.set_visible(false);
        } else if changed.elapsed() > STAY {
            *flow = ControlFlow::Exit;
            return;
        }
        let nap = if open || window.is_visible() { 60 } else { 5000 };
        *flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(nap));
    });
}
