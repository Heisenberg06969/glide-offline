#![windows_subsystem = "windows"]

mod fx;
mod glide;
mod overlay;
mod sense;
#[allow(dead_code)] // the settings window uses the rest
mod settings;
mod shape;
mod text;

use fx::{Effects, Scene, Tag, TagInput};
use glide::{Glide, Input, Shake, feel};
use overlay::{Eye, Overlay, dib, to_bgra};
use settings::{get, is, set};
use shape::*;
use std::os::windows::process::CommandExt;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::time::Instant;
use tiny_skia::Pixmap;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Diagnostics::Debug::MessageBeep;
use windows_sys::Win32::System::LibraryLoader::*;
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Input::*;
use windows_sys::Win32::UI::Magnification::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::w;

const TRAY: u32 = WM_APP + 1;
/// Sent by the settings window: something was saved, and start focus time for so many seconds (0 stops it).
const RELOAD: u32 = WM_APP + 2;
const FOCUS: u32 = WM_APP + 3;
/// Sent by "GlidePanel --check" when there is a newer version.
const NEWER: u32 = WM_APP + 4;

/// What Windows sends when a notification is clicked (NIN_BALLOONUSERCLICK).
const NOTE_CLICKED: u32 = WM_USER + 5;

const TOGGLE: usize = 1;
const QUIT: usize = 2;
const SETTINGS: usize = 3;
const FOCUS_ITEM: usize = 4;
const FEEL: usize = 10;
const MATERIAL: usize = 20;
/// Menu ids for sizes are this plus the percentage.
const PERCENT: usize = 1000;
const SIZES: [u32; 5] = [75, 100, 150, 200, 300];

static MENU_ASKED: AtomicBool = AtomicBool::new(false);
/// Wheel movement since the last frame, 120 to a notch.
static WHEEL: AtomicI32 = AtomicI32::new(0);
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
static ICON: AtomicIsize = AtomicIsize::new(0);
/// When focus time ends, in milliseconds since Windows started (0 when off), and how long it is in total.
static FOCUS_END: AtomicU64 = AtomicU64::new(0);
static FOCUS_LEN: AtomicU64 = AtomicU64::new(1);

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let [_, flag, pid] = &args[..]
        && flag == "--guard"
    {
        return guard(pid.parse().unwrap_or(0));
    }
    let quiet = args.iter().any(|a| a == "--quiet");
    unsafe {
        let _only_one = CreateMutexW(null(), 0, w!("Local\\GlideCursor"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return open_settings(); // opened a second time: they are looking for the window
        }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // Without the guard a crash could leave no cursor at all, so no guard means no Glide.
        let guard = std::env::current_exe().and_then(|exe| {
            let id = std::process::id().to_string();
            std::process::Command::new(exe).args(["--guard", &id]).creation_flags(CREATE_NO_WINDOW).spawn()
        });
        if guard.is_err() || MagInitialize() == 0 {
            let sorry = w!("Glide could not start safely, so your normal cursor was left alone.");
            MessageBoxW(null_mut(), sorry, w!("Glide"), MB_ICONWARNING);
            return;
        }
        started();
        let first_time = !settings::load();
        set(settings::ON, 1);
        if first_time && !quiet {
            open_settings();
        }
        run();
        MagShowSystemCursor(1);
        MagUninitialize();
    }
}

fn open_settings() {
    panel(&[]);
}

fn panel(args: &[&str]) {
    if let Ok(exe) = std::env::current_exe() {
        _ = std::process::Command::new(exe.with_file_name("GlidePanel.exe")).args(args).spawn();
    }
}

/// Windows shows its "app starting" cursor until a new program first waits for a message, so do that once.
unsafe fn started() {
    unsafe {
        PostThreadMessageW(GetCurrentThreadId(), WM_NULL, 0, 0);
        GetMessageW(&mut std::mem::zeroed(), null_mut(), 0, 0);
    }
}

/// Runs as a second process. Waits for Glide to end, however it ends, then brings the normal cursor back.
fn guard(pid: u32) {
    unsafe {
        started();
        let glide = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !glide.is_null() {
            WaitForSingleObject(glide, INFINITE);
        }
        MagInitialize();
        MagShowSystemCursor(1);
        SystemParametersInfoW(SPI_SETCURSORS, 0, null_mut(), 0);
        MagUninitialize();
    }
}

unsafe fn focus(hwnd: HWND, seconds: u64) {
    let end = if seconds == 0 { 0 } else { (unsafe { GetTickCount64() }) + seconds * 1000 };
    FOCUS_LEN.store(seconds.max(1) * 1000, Relaxed);
    FOCUS_END.store(end, Relaxed);
    // the settings window reads this to show the same countdown
    unsafe { SetPropW(hwnd, w!("GlideFocusEnd"), end as usize as HANDLE) };
}

unsafe fn flip_focus(hwnd: HWND) {
    let minutes = if FOCUS_END.load(Relaxed) == 0 { get(settings::FOCUS) } else { 0 };
    unsafe { focus(hwnd, minutes as u64 * 60) };
}

unsafe fn run() {
    unsafe {
        let instance = GetModuleHandleW(null());
        let class = w!("GlideCursor");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), lpszClassName: class, hInstance: instance, ..std::mem::zeroed() });
        let extra = w!("GlideExtra");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), lpszClassName: extra, hInstance: instance, ..std::mem::zeroed() });
        // later windows sit above earlier ones
        let mut fx_window = Overlay::new(extra, null(), instance);
        let mut tag_window = Overlay::new(extra, null(), instance);
        let mut cursor = Overlay::new(class, w!("Glide"), instance);
        let hwnd = cursor.hwnd;
        if hwnd.is_null() {
            return;
        }
        // raw mouse input wakes us from sleep; the position itself is read each frame
        let mouse = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 2, dwFlags: RIDEV_INPUTSINK, hwndTarget: hwnd };
        RegisterRawInputDevices(&mouse, 1, size_of::<RAWINPUTDEVICE>() as u32);
        let keys = MOD_CONTROL | MOD_ALT;
        RegisterHotKey(hwnd, 1, keys | MOD_NOREPEAT, 'G' as u32);
        RegisterHotKey(hwnd, 2, keys, VK_OEM_PLUS as u32);
        RegisterHotKey(hwnd, 3, keys, VK_OEM_MINUS as u32);
        RegisterHotKey(hwnd, 4, keys | MOD_NOREPEAT, 'F' as u32);
        RegisterHotKey(hwnd, 5, keys | MOD_NOREPEAT, 'M' as u32);
        TASKBAR_CREATED.store(RegisterWindowMessageW(w!("TaskbarCreated")), Relaxed);
        let mut artist = Artist::new();
        ICON.store(tray_icon(&mut artist) as isize, Relaxed);
        tray(hwnd, NIM_ADD);
        sense::watch_mic();
        let eye = Eye::new(hwnd);

        let known = [
            (IDC_ARROW, ARROW),
            (IDC_APPSTARTING, ARROW),
            (IDC_HAND, HAND),
            (IDC_IBEAM, TEXT),
            (IDC_WAIT, LOADER),
            (IDC_SIZEWE, RESIZE_WE),
            (IDC_SIZENS, RESIZE_NS),
            (IDC_SIZENWSE, RESIZE_NWSE),
            (IDC_SIZENESW, RESIZE_NESW),
        ]
        .map(|(id, shape)| (LoadCursorW(null_mut(), id), shape));

        let mut g = Glide::new(0.0, 0.0);
        let mut tag = Tag::new(0.0, 0.0);
        let (mut effects, mut shake, mut news) = (Effects::default(), Shake::default(), sense::News::new());
        let (mut parts, mut screen) = (vec![], RECT { left: 0, top: 0, right: 0, bottom: 0 });
        let start = Instant::now();
        let (mut last, mut checked) = (0.0, -1.0);
        let (mut covered, mut calm, mut hidden, mut dark) = (false, false, false, false);
        let (mut bending, mut waiting, mut tick_until) = (None, None::<f64>, 0.0);
        let (mut dragged, mut scrolled) = ((0.0, 0.0), -1.0);
        let mut seen = None;
        let mut stranger = (null_mut(), None);
        let mut ask_at = 60.0;

        loop {
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    tray(hwnd, NIM_DELETE);
                    return;
                }
                DispatchMessageW(&msg);
            }
            let asked = MENU_ASKED.swap(false, Relaxed);
            let now = start.elapsed().as_secs_f64();

            let mut info = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..std::mem::zeroed() };
            let readable = GetCursorInfo(&mut info) != 0;
            let at = info.ptScreenPos;
            let scale = scale_at(at);
            let end = FOCUS_END.load(Relaxed);
            let left = end.saturating_sub(GetTickCount64());
            if end != 0 && left == 0 {
                focus(hwnd, 0);
                MessageBeep(MB_OK);
                news.done_until = now + 5.0;
                parts = news.parts(now);
                if cursor.visible && !calm {
                    effects.burst(tag.orb_at(scale, scale * g.size.x as f32), now);
                }
            }
            if now - checked > 0.1 {
                checked = now;
                covered = out_of_reach(at);
                calm = animations_off();
                parts = news.parts(now);
                screen = screen_at(at);
                for w in [&fx_window, &tag_window, &cursor] {
                    w.stay_on_top();
                }
            }
            if now > ask_at {
                ask_at = now + 24.0 * 3600.0;
                if is(settings::UPDATES) {
                    panel(&["--check"]);
                }
            }
            let material = get(settings::MATERIAL) as usize;
            let bend = material == GLASS && is(settings::BEND);
            if bending.map(|b: (bool, bool)| b.0) != Some(bend) {
                // if Windows cannot leave us out of the picture, the glass would bend itself: stay clear instead
                let ok = [&fx_window, &tag_window, &cursor].map(|w| w.leave_out_of_captures(bend));
                bending = Some((bend, bend && ok == [true; 3]));
            }
            let bend = bending.is_some_and(|b| b.1);

            // Anything we cannot draw faithfully keeps the normal cursor: app-made cursors, hidden
            // cursors in games and videos, the Start menu, and when Glide is off.
            let shape = known.iter().find(|k| k.0 == info.hCursor).map(|k| k.1).or_else(|| {
                if stranger.0 != info.hCursor {
                    let zoom = sense::zoom(info.hCursor);
                    stranger = (info.hCursor, zoom.map(|plus| if plus { ZOOM_IN } else { ZOOM_OUT }));
                }
                stranger.1
            });
            let shape = shape.filter(|_| is(settings::ON) && readable && info.flags == CURSOR_SHOWING && !covered && !asked);
            let Some(shape) = shape else {
                if hidden {
                    MagShowSystemCursor(1);
                    hidden = false;
                }
                for w in [&mut fx_window, &mut tag_window, &mut cursor] {
                    w.hide();
                }
                effects.clear();
                eye.close();
                waiting = None;
                if asked {
                    menu(hwnd); // blocks this loop, which is why the mouse was handed back first
                } else {
                    MsgWaitForMultipleObjects(0, null(), 0, 30, QS_ALLINPUT);
                }
                continue;
            };
            // a finished wait earns a tick
            if shape == LOADER {
                waiting.get_or_insert(now);
            } else if waiting.take().is_some_and(|t| now - t > 0.4) {
                tick_until = now + 0.7;
            }
            let shape = if shape != LOADER && now < tick_until { TICK } else { shape };

            let chosen = get(settings::SIZE) as f64 / 100.0;
            if !cursor.visible {
                g = Glide::new(at.x as f64, at.y as f64);
                g.size.x = chosen;
                g.tone.x = dark as u8 as f64;
                tag.jump(g.x.x, g.y.x);
                last = now;
            }
            let clicks = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].map(|k| GetAsyncKeyState(k as i32) as u16);
            let held = clicks.iter().any(|c| c & 0x8000 != 0);
            let clicked = clicks.iter().any(|c| c & 1 != 0);
            let shaking = shake.step(at.x as f64, g.speed, now) && is(settings::SHAKE) && !calm;
            let size = if shaking { (chosen * 3.1).min(4.0) } else { chosen };

            // the screen behind: for the glass to bend, and to know whether we are over something dark
            let serial = eye.serial();
            let behind = eye.latest();
            let c = scale * g.size.x as f32; // pixels per design pixel, for the cursor
            // when our own cursor is in the picture, look just beside its tip instead of under it
            let (from, side) = if bend { (0.0, 24.0) } else { (-22.0, 14.0) };
            let spot = |v: f64| (v + (from * c) as f64) as i32;
            if let Some(b) = behind.brightness(spot(g.x.x), spot(g.y.x), (side * c) as i32 + 1) {
                dark = b < if dark { 140 } else { 115 };
            }

            let wheel = WHEEL.swap(0, Relaxed);
            if wheel != 0 {
                scrolled = now;
            }
            let secs = left.div_ceil(1000) as u32;
            let state = Some((
                at.x,
                at.y,
                shape,
                held,
                size.to_bits(),
                scale.to_bits(),
                material,
                dark,
                secs,
                parts.clone(),
                if bend { serial } else { 0 },
            ));
            // a page keeps sliding after the last notch, and the glass has to keep up with it
            let scrolling = now - scrolled < 0.6;
            let moving = scrolling || !(state == seen && !clicked && g.at_rest() && tag.at_rest(g.x.x, g.y.x) && !effects.active());

            // read a little further than the cursor reaches, more so when it is on its way somewhere
            let ahead = (g.speed.min(7000.0) * 0.03) as f32 * scale + 24.0 * scale;
            let (x, y) = ((g.x.x as f32).min(at.x as f32), (g.y.x as f32).min(at.y as f32));
            let (x1, y1) = ((g.x.x as f32).max(at.x as f32), (g.y.x as f32).max(at.y as f32));
            let mut area = [x - 20.0 * c - ahead, y - 20.0 * c - ahead, x1 + 40.0 * c + ahead, y1 + 45.0 * c + ahead];
            if bend && let Some(r) = tag.bounds(scale, c) {
                area = [area[0].min(r.x), area[1].min(r.y), area[2].max(r.x + r.w), area[3].max(r.y + r.h)];
            }
            let area = area.map(|v| (v / 16.0).floor() as i32 * 16);
            eye.look(area[0], area[1], area[2] - area[0] + 16, area[3] - area[1] + 16, moving);

            // at rest and nothing new: no redraw, just sleep until the mouse moves. The timeout
            // notices the shape changing under a still mouse.
            if cursor.visible && !moving {
                MsgWaitForMultipleObjects(0, null(), 0, 60, QS_ALLINPUT);
                last = start.elapsed().as_secs_f64();
                continue;
            }
            seen = state;

            let feel = feel(get(settings::FEEL) as usize, material, is(settings::STRETCH));
            let input = Input { x: at.x as f64, y: at.y as f64, clicked, held, shape, scale: scale as f64, calm, size, dark };
            let dt = now - last;
            last = now;
            g.step(&input, &feel, dt);
            let c = scale * g.size.x as f32;
            if clicked {
                if is(settings::CLICKS) && !calm {
                    effects.click(at.x as f64, at.y as f64, now);
                }
                if is(settings::SOUND) {
                    sense::click(material);
                }
            }
            let here = (g.x.x + 4.0 * c as f64, g.y.x + 6.0 * c as f64);
            if held && is(settings::TAIL) && !calm && (here.0 - dragged.0).hypot(here.1 - dragged.1) > 0.5 {
                effects.drag(here.0, here.1, now);
            }
            dragged = here;
            if wheel != 0 && is(settings::SCROLL) && !calm {
                effects.scroll(wheel);
                g.scrolled(&feel);
            }
            effects.step(now, dt, (g.x.x + (20.0 * c + 13.0 * scale) as f64, g.y.x + (9.0 * c) as f64));
            let reach = tag.reach() * scale + 18.0 * c;
            let input = TagInput {
                x: g.x.x,
                y: g.y.x,
                vx: g.x.v / scale as f64,
                parts: &parts,
                focus: (secs > 0).then(|| (left as f32 / FOCUS_LEN.load(Relaxed) as f32, secs)),
                side: g.x.x as f32 + reach > screen.right as f32,
                up: g.y.x as f32 + 20.0 * c + 50.0 * scale > screen.bottom as f32,
                calm,
            };
            tag.step(&input, dt);

            let behind = bend.then_some(&*behind);
            let scene = |r: &fx::Rect| Scene { material, tone: g.tone.x as f32, u: scale, c, behind, corner: (r.x, r.y) };
            match effects.bounds(scale) {
                Some(r) => fx_window.paint(r.x as i32, r.y as i32, r.w as i32, r.h as i32, |p| effects.draw(p, &scene(&r), now)),
                None => fx_window.hide(),
            }
            match tag.bounds(scale, c) {
                Some(r) => tag_window.paint(r.x as i32, r.y as i32, r.w as i32, r.h as i32, |p| tag.draw(p, &scene(&r))),
                None => tag_window.hide(),
            }
            // the window sits on whole pixels; the leftover fraction goes into the drawing
            let room = (g.size.x as f32 * 4.0).ceil() / 4.0 * scale;
            let px = (SIZE * room).ceil() as i32;
            let corner = ((g.x.x as f32 - ORIGIN * room).floor(), (g.y.x as f32 - ORIGIN * room).floor());
            let look = Look { material, scale: c, time: now as f32, behind, corner };
            cursor.paint(corner.0 as i32, corner.1 as i32, px, px, |p| {
                artist.draw(p, &g, (g.x.x as f32 - corner.0, g.y.x as f32 - corner.1), &look)
            });
            if !hidden {
                hidden = MagShowSystemCursor(0) != 0;
            }

            if DwmFlush() != 0 {
                Sleep(8);
            }
        }
    }
}

unsafe fn scale_at(at: POINT) -> f32 {
    unsafe {
        let (mut x, mut y) = (96, 96);
        GetDpiForMonitor(MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST), MDT_EFFECTIVE_DPI, &mut x, &mut y);
        x as f32 / 96.0
    }
}

unsafe fn screen_at(at: POINT) -> RECT {
    unsafe {
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..std::mem::zeroed() };
        GetMonitorInfoW(MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST), &mut info);
        info.rcMonitor
    }
}

unsafe fn animations_off() -> bool {
    unsafe {
        let mut on = 1i32;
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut on as *mut i32 as _, 0);
        on == 0
    }
}

/// Fullscreen games, and system layers such as the Start menu that Windows always keeps above us.
unsafe fn out_of_reach(at: POINT) -> bool {
    unsafe {
        let mut state = 0;
        if SHQueryUserNotificationState(&mut state) == 0 && state == QUNS_RUNNING_D3D_FULL_SCREEN {
            return true;
        }
        // GetWindowBand is undocumented; if it ever goes away we just skip this check
        let user32 = GetModuleHandleW(w!("user32.dll"));
        let Some(f) = GetProcAddress(user32, c"GetWindowBand".as_ptr() as _) else {
            return false;
        };
        let get_band: unsafe extern "system" fn(HWND, *mut u32) -> i32 = std::mem::transmute(f);
        let mut band = 0;
        const DESKTOP: u32 = 1;
        get_band(GetAncestor(WindowFromPoint(at), GA_ROOT), &mut band) != 0 && band > DESKTOP
    }
}

unsafe fn tray_icon(artist: &mut Artist) -> HICON {
    unsafe {
        let px = 32;
        let mut pic = Pixmap::new(px, px).unwrap();
        let look = Look { material: GLASS, scale: 0.9, time: 0.0, behind: None, corner: (0.0, 0.0) };
        artist.draw(&mut pic.as_mut(), &Glide::new(0.0, 0.0), (3.0, 1.0), &look);
        to_bgra(pic.data_mut());
        let (color, bits) = dib(px as i32, px as i32);
        if color.is_null() {
            return LoadIconW(null_mut(), IDI_APPLICATION);
        }
        std::ptr::copy_nonoverlapping(pic.data().as_ptr(), bits, pic.data().len());
        let mask = CreateBitmap(px as i32, px as i32, 1, 1, [0u8; 128].as_ptr() as _);
        let icon = CreateIconIndirect(&ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color });
        DeleteObject(color);
        DeleteObject(mask);
        icon
    }
}

/// Adds or removes the icon near the clock. NIM_MODIFY is only used to announce an update.
unsafe fn tray(hwnd: HWND, what: NOTIFY_ICON_MESSAGE) {
    unsafe {
        let mut n: NOTIFYICONDATAW = std::mem::zeroed();
        n.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        n.hWnd = hwnd;
        n.uID = 1;
        n.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        n.uCallbackMessage = TRAY;
        n.hIcon = ICON.load(Relaxed) as HICON;
        for (to, from) in n.szTip.iter_mut().zip("Glide (click for settings)".encode_utf16()) {
            *to = from;
        }
        if what == NIM_MODIFY {
            n.uFlags |= NIF_INFO;
            for (to, from) in n.szInfoTitle.iter_mut().zip("A new Glide is ready".encode_utf16()) {
                *to = from;
            }
            for (to, from) in n.szInfo.iter_mut().zip("Click here, then press Update. Your settings stay.".encode_utf16()) {
                *to = from;
            }
        }
        Shell_NotifyIconW(what, &n);
    }
}

unsafe fn menu(hwnd: HWND) {
    unsafe {
        let m = CreatePopupMenu();
        let tick = |on: bool| if on { MF_CHECKED } else { 0 };
        let line = |m| AppendMenuW(m, MF_SEPARATOR, 0, null());
        AppendMenuW(m, 0, SETTINGS, w!("Settings"));
        SetMenuDefaultItem(m, SETTINGS as u32, 0);
        AppendMenuW(m, tick(is(settings::ON)), TOGGLE, w!("Glide cursor\tCtrl+Alt+G"));
        let label = if FOCUS_END.load(Relaxed) == 0 { w!("Start focus time\tCtrl+Alt+F") } else { w!("Stop focus time\tCtrl+Alt+F") };
        AppendMenuW(m, 0, FOCUS_ITEM, label);
        line(m);
        for (i, name) in [w!("Glass"), w!("Metal"), w!("Ink"), w!("Clay")].into_iter().enumerate() {
            AppendMenuW(m, tick(get(settings::MATERIAL) as usize == i), MATERIAL + i, name);
        }
        line(m);
        for (i, name) in [w!("Crisp"), w!("Smooth"), w!("Liquid")].into_iter().enumerate() {
            AppendMenuW(m, tick(get(settings::FEEL) as usize == i), FEEL + i, name);
        }
        line(m);
        let sizes = CreatePopupMenu();
        for percent in SIZES {
            let name: Vec<u16> = format!("{percent}%\0").encode_utf16().collect();
            AppendMenuW(sizes, tick(get(settings::SIZE) == percent), PERCENT + percent as usize, name.as_ptr());
        }
        // the parent menu owns this one and destroys it too
        AppendMenuW(m, MF_POPUP, sizes as usize, w!("Size\tCtrl+Alt+Plus / Minus"));
        line(m);
        AppendMenuW(m, 0, QUIT, w!("Quit"));
        let mut at = POINT { x: 0, y: 0 };
        GetCursorPos(&mut at);
        SetForegroundWindow(hwnd); // or the menu would not close when clicking elsewhere
        let picked = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY | TPM_BOTTOMALIGN, at.x, at.y, 0, hwnd, null()) as usize;
        DestroyMenu(m);
        match picked {
            SETTINGS => open_settings(),
            TOGGLE => set(settings::ON, !is(settings::ON) as u32),
            FOCUS_ITEM => flip_focus(hwnd),
            QUIT => PostQuitMessage(0),
            p if p >= PERCENT => set(settings::SIZE, (p - PERCENT) as u32),
            p if p >= MATERIAL => set(settings::MATERIAL, (p - MATERIAL) as u32),
            p if p >= FEEL => set(settings::FEEL, (p - FEEL) as u32),
            _ => {}
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_HOTKEY => match wp {
                2 => set(settings::SIZE, get(settings::SIZE) + 25),
                3 => set(settings::SIZE, get(settings::SIZE) - 25),
                4 => flip_focus(hwnd),
                5 => sense::flip_mic(),
                _ => set(settings::ON, !is(settings::ON) as u32),
            },
            WM_INPUT => {
                let mut raw: RAWINPUT = std::mem::zeroed();
                let mut size = size_of::<RAWINPUT>() as u32;
                let n = GetRawInputData(lp as _, RID_INPUT, &mut raw as *mut _ as _, &mut size, size_of::<RAWINPUTHEADER>() as u32);
                let button = raw.data.mouse.Anonymous.Anonymous;
                if n != u32::MAX && button.usButtonFlags as u32 & RI_MOUSE_WHEEL != 0 {
                    WHEEL.fetch_add(button.usButtonData as i16 as i32, Relaxed);
                }
                return DefWindowProcW(hwnd, msg, wp, lp); // it frees the input
            }
            RELOAD => _ = settings::load(),
            FOCUS => focus(hwnd, (wp as u64).min(180 * 60)),
            NEWER => {
                // once per run is enough; the panel keeps showing it
                static TOLD: AtomicBool = AtomicBool::new(false);
                if !TOLD.swap(true, Relaxed) {
                    tray(hwnd, NIM_MODIFY);
                }
            }
            TRAY if matches!(lp as u32, WM_LBUTTONUP | NOTE_CLICKED) => open_settings(),
            TRAY if lp as u32 == WM_RBUTTONUP => MENU_ASKED.store(true, Relaxed),
            WM_CLOSE | WM_ENDSESSION => PostQuitMessage(0),
            _ if msg == TASKBAR_CREATED.load(Relaxed) && msg != 0 => tray(hwnd, NIM_ADD),
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
        0
    }
}
