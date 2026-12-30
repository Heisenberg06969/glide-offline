//! What the badges report, and the click sounds.

use crate::settings;
use std::ptr::null_mut;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;
use windows::Win32::Media::Audio::{Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eCommunications};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows_sys::Win32::Globalization::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Media::Audio::*;
use windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// The microphone was muted while Glide was running.
static MUTED: AtomicBool = AtomicBool::new(false);
static FLIP_MIC: AtomicBool = AtomicBool::new(false);

pub fn flip_mic() {
    FLIP_MIC.store(true, Relaxed);
}

/// Mutes, unmutes and watches the microphone. It is never listened to.
pub fn watch_mic() {
    std::thread::spawn(|| {
        unsafe { _ = CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut before = None;
        let mut n = 0u32;
        loop {
            std::thread::sleep(Duration::from_millis(80));
            let flip = FLIP_MIC.swap(false, Relaxed);
            n += 1;
            if !flip && (n % 10 != 0 || !settings::is(settings::MIC)) {
                continue;
            }
            // asked for afresh each time, because people plug in headsets
            let now = microphone().and_then(|mic| unsafe {
                if flip {
                    mic.SetMute(!mic.GetMute()?.as_bool(), std::ptr::null())?;
                }
                mic.GetMute()
            });
            let now = now.ok().map(|m| m.as_bool());
            // a microphone that has been muted all along is not news
            if now != before {
                MUTED.store(now == Some(true) && before == Some(false), Relaxed);
                before = now;
            }
        }
    });
}

fn microphone() -> windows::core::Result<IAudioEndpointVolume> {
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        all.GetDefaultAudioEndpoint(eCapture, eCommunications)?.Activate(CLSCTX_ALL, None)
    }
}

/// Things worth a badge, collected ten times a second.
#[derive(Default)]
pub struct News {
    clipboard: u32,
    language: String,
    copied_until: f64,
    language_until: f64,
    pub done_until: f64,
}

impl News {
    pub fn new() -> Self {
        News { clipboard: unsafe { GetClipboardSequenceNumber() }, ..News::default() }
    }

    pub fn parts(&mut self, now: f64) -> Vec<(bool, String)> {
        // only the counter that goes up on every copy; what was copied is never read
        let clipboard = unsafe { GetClipboardSequenceNumber() };
        if clipboard != self.clipboard {
            (self.clipboard, self.copied_until) = (clipboard, now + 1.5);
        }
        let language = language();
        if language != self.language && !language.is_empty() {
            if !self.language.is_empty() {
                self.language_until = now + 1.6;
            }
            self.language = language;
        }
        let caps = unsafe { GetKeyState(VK_CAPITAL as i32) } & 1 != 0;
        let all = [
            (now < self.done_until, false, "Focus done"),
            (now < self.copied_until && settings::is(settings::COPIED), false, "Copied"),
            (MUTED.load(Relaxed) && settings::is(settings::MIC), true, "Muted"),
            (caps && settings::is(settings::CAPS), false, "Caps"),
            (now < self.language_until && settings::is(settings::LANG), false, &self.language),
        ];
        all.into_iter().filter(|p| p.0).map(|p| (p.1, p.2.to_string())).collect()
    }
}

/// Keyboard language of the window being typed in, such as "EN".
fn language() -> String {
    unsafe {
        let layout = GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), null_mut()));
        let mut name = [0u16; 9];
        let n = GetLocaleInfoW(layout as usize as u32 & 0xFFFF, LOCALE_SISO639LANGNAME, name.as_mut_ptr(), 9);
        String::from_utf16_lossy(&name[..(n - 1).max(0) as usize]).to_uppercase()
    }
}

/// A short tick with the character of the material, as a WAV file in memory.
fn tick(material: usize) -> Vec<u8> {
    const RATE: u32 = 44100;
    let (pitch, len) = [(900.0, 0.06), (1700.0, 0.12), (520.0, 0.06), (260.0, 0.06f32)][material];
    let mut turn = 0.0f32;
    let samples: Vec<u8> = (0..(len * 1.2 * RATE as f32) as u32)
        .flat_map(|i| {
            let t = i as f32 / RATE as f32;
            turn += pitch * 0.55f32.powf((t / 0.05).min(1.0)) / RATE as f32;
            let wave = (turn * std::f32::consts::TAU).sin();
            let start = (t / 0.001).min(1.0); // no pop at the beginning
            ((wave * start * (-t * 7.0 / len).exp() * 0.12 * 32767.0) as i16).to_le_bytes()
        })
        .collect();
    let mut wav = Vec::with_capacity(44 + samples.len());
    wav.extend(b"RIFF");
    wav.extend((36 + samples.len() as u32).to_le_bytes());
    wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    wav.extend(RATE.to_le_bytes());
    wav.extend((RATE * 2).to_le_bytes());
    wav.extend(b"\x02\0\x10\0data");
    wav.extend((samples.len() as u32).to_le_bytes());
    wav.extend(samples);
    wav
}

pub fn click(material: usize) {
    static SOUNDS: OnceLock<[Vec<u8>; 4]> = OnceLock::new();
    let wav = &SOUNDS.get_or_init(|| [0, 1, 2, 3].map(tick))[material];
    unsafe { PlaySoundW(wav.as_ptr() as _, null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
}

/// The magnifier that Chrome, Edge and apps made with them show over a picture you can zoom.
/// Windows has no such cursor and each browser numbers it differently, so it is known by its look.
const MAGNIFIER: [&[u8; 16]; 16] = [
    b"....####........",
    b"..##oooo##......",
    b".#oooooooo#.....",
    b".#ooo##ooo#.....",
    b"#oooo##oooo#....",
    b"#oo######oo#....",
    b"#oo######oo#....",
    b"#oooo##oooo#....",
    b".#ooo##ooo#.....",
    b".#oooooooo#.....",
    b"..##oooo####....",
    b"....####..###...",
    b"...........###..",
    b"............###.",
    b".............###",
    b"..............#.",
];

/// Some(true) for zoom in, Some(false) for zoom out. Takes 32 by 32 pixels drawn over mid grey.
fn magnifier(px: &[u32; 1024]) -> Option<bool> {
    let (mut plus, mut minus) = (0, 0);
    for (i, p) in px.iter().enumerate() {
        let (x, y) = (i % 32, i / 32);
        let want = if x < 16 && y < 16 { MAGNIFIER[y][x] } else { b'.' };
        let is = match p >> 8 & 255 {
            0..64 => b'#',
            193.. => b'o',
            _ => b'.',
        };
        plus += (is != want) as u32;
        let upright = (5..7).contains(&x) && matches!(y, 3 | 4 | 7 | 8);
        minus += (is != if upright { b'o' } else { want }) as u32;
    }
    // ponytail: strict, so a round cursor is never taken for a lens. At 300% scaling Windows blurs it too
    // much and the normal cursor stays; compare at the full size if someone misses it there.
    (plus.min(minus) <= 24).then_some(plus < minus)
}

/// Looks at a cursor that is not one of Windows' own.
pub fn zoom(cursor: HCURSOR) -> Option<bool> {
    unsafe {
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: 32, biHeight: -32, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bitmap.is_null() {
            return None;
        }
        let dc = CreateCompatibleDC(null_mut());
        let old = SelectObject(dc, bitmap);
        let px = &mut *(bits as *mut [u32; 1024]);
        px.fill(0x808080);
        let drawn = DrawIconEx(dc, 0, 0, cursor, 32, 32, 0, null_mut(), DI_NORMAL) != 0;
        GdiFlush();
        let found = if drawn { magnifier(px) } else { None };
        SelectObject(dc, old);
        DeleteObject(bitmap);
        DeleteDC(dc);
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks against a real browser, at the sizes Windows scales cursors to. Run by hand:
    /// GLIDE_BROWSER="path to chrome.dll" cargo test magnifier -- --ignored --nocapture
    #[test]
    #[ignore = "needs a browser"]
    fn only_the_magnifier_is_taken_for_one() {
        use windows_sys::Win32::System::LibraryLoader::*;
        let path: Vec<u16> = std::env::var("GLIDE_BROWSER").unwrap().encode_utf16().chain([0]).collect();
        unsafe {
            let dll = LoadLibraryExW(path.as_ptr(), null_mut(), LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE);
            assert!(!dll.is_null());
            for size in [32, 40, 48, 64] {
                let all = (1..=u16::MAX as usize).map(|id| LoadImageW(dll, id as _, IMAGE_CURSOR, size, size, 0)).filter(|c| !c.is_null());
                let found: Vec<_> = all.map(zoom).collect();
                let count = |k| found.iter().filter(|f| **f == Some(k)).count();
                println!("{size}: {} cursors, {} in, {} out", found.len(), count(true), count(false));
                assert_eq!((count(true), count(false)), (1, 1), "at {size}");
            }
        }
    }

    #[test]
    fn the_sounds_are_valid_and_quiet() {
        for m in 0..4 {
            let wav = tick(m);
            assert_eq!(wav.len(), 44 + u32::from_le_bytes(wav[40..44].try_into().unwrap()) as usize);
            let loudest = wav[44..].as_chunks::<2>().0.iter().map(|s| i16::from_le_bytes(*s).unsigned_abs()).max().unwrap();
            assert!((500..5000).contains(&loudest), "{loudest}");
        }
    }
}
