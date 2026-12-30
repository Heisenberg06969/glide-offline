//! What the badges report, and the click sounds.

use crate::fx::Part;
use crate::shape::{GRAB, OPEN, ZOOM_IN, ZOOM_OUT};
use crate::{mic, settings};
use std::ptr::null_mut;
use std::sync::OnceLock;
use windows_sys::Win32::Globalization::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Media::Audio::*;
use windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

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

    pub fn parts(&mut self, now: f64) -> Vec<Part> {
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
        // 0 off, 1 only when muted, 2 always while something uses it
        let mic = match mic::state() {
            mic::MUTED if settings::is(settings::MIC) => Some(true),
            mic::LIVE if settings::get(settings::MIC) == 2 => Some(false),
            _ => None,
        };
        let all = [
            (now < self.done_until, None, "Focus done"),
            (now < self.copied_until && settings::is(settings::COPIED), None, "Copied"),
            (mic.is_some(), mic, if mic == Some(true) { "Muted" } else { "Live" }),
            (caps && settings::is(settings::CAPS), None, "Caps"),
            (now < self.language_until && settings::is(settings::LANG), None, &self.language),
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

/// Cursors that Chrome, Edge and apps made with them bring along. Windows has no such cursors and each
/// browser numbers them differently, so they are known by their look: # dark, o light, . empty, + in between.
const FOREIGN: [(usize, &[&[u8]]); 4] = [(ZOOM_IN, &MAGNIFIER_IN), (ZOOM_OUT, &MAGNIFIER_OUT), (OPEN, &OPEN_HAND), (GRAB, &GRABBING_HAND)];
const MAGNIFIER_IN: [&[u8]; 16] = [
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
const MAGNIFIER_OUT: [&[u8]; 16] = [
    b"....####........",
    b"..##oooo##......",
    b".#oooooooo#.....",
    b".#oooooooo#.....",
    b"#oooooooooo#....",
    b"#oo######oo#....",
    b"#oo######oo#....",
    b"#oooooooooo#....",
    b".#oooooooo#.....",
    b".#oooooooo#.....",
    b"..##oooo####....",
    b"....####..###...",
    b"...........###..",
    b"............###.",
    b".............###",
    b"..............#.",
];
const OPEN_HAND: [&[u8]; 21] = [
    b".....................",
    b".....................",
    b".....................",
    b"............##.......",
    b"........##.#oo###....",
    b".......#oo##oo#+o#...",
    b".......#oo++oo#oo#...",
    b".......#+o++oo#oo###.",
    b"........#oo+oo#oo#+o#",
    b"........#oo+oo+oo#oo#",
    b"........#oo+oo+oo#o+#",
    b"....###.#oooooooo+o.#",
    b"...#oo.#+oooooooooo#.",
    b"...#oooo.oooooooooo#.",
    b"....#oooo#oooooooo+#.",
    b".....#oooooooooooo#..",
    b"......#ooooooooooo#..",
    b".......#ooooooooo#...",
    b"........#oooooooo#...",
    b"........#ooooooo#....",
    b".........#######.....",
];
const GRABBING_HAND: [&[u8]; 21] = [
    b"....................",
    b"....................",
    b"....................",
    b"....................",
    b"....................",
    b"....................",
    b"....................",
    b"............##......",
    b".........##+oo###...",
    b"........#oo+oo+oo#..",
    b"........#oo+oo+oo##.",
    b"........#oooooooo+o#",
    b".......#+oooooooooo#",
    b"......#o.oooooooooo#",
    b"......#oo#oooooooo+#",
    b"......#ooooooooooo#.",
    b"......#ooooooooooo#.",
    b".......#ooooooooo#..",
    b"........#oooooooo#..",
    b"........#ooooooo#...",
    b".........#######....",
];

/// How many of 32 by 32 pixels, drawn over mid grey, differ from one of the pictures above.
fn differs(px: &[u32; 1024], picture: &[&[u8]]) -> usize {
    let wrong = |(i, p): (usize, &u32)| {
        let want = picture.get(i / 32).and_then(|row| row.get(i % 32)).unwrap_or(&b'.');
        let is = match p >> 8 & 255 {
            0..64 => b'#',
            193.. => b'o',
            _ => b'.',
        };
        is != *want && *want != b'+'
    };
    px.iter().enumerate().filter(|&p| wrong(p)).count()
}

/// Which of our shapes a browser's cursor stands for.
fn foreign(px: &[u32; 1024]) -> Option<usize> {
    let best = FOREIGN.iter().map(|f| (differs(px, f.1), f.0)).min()?;
    // ponytail: strict, so that nothing else is taken for one of these. At 300% scaling Windows blurs them too
    // much and the normal cursor stays; compare at the full size if someone misses them there.
    (best.0 <= if best.1 >= OPEN { 44 } else { 24 }).then_some(best.1)
}

/// Looks at a cursor that is not one of Windows' own.
pub fn stranger(cursor: HCURSOR) -> Option<usize> {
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
        let found = if drawn { foreign(px) } else { None };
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
    /// GLIDE_BROWSER="path to chrome.dll" cargo test foreign -- --ignored --nocapture
    #[test]
    #[ignore = "needs a browser"]
    fn foreign_cursors_are_told_apart() {
        use windows_sys::Win32::System::LibraryLoader::*;
        let path: Vec<u16> = std::env::var("GLIDE_BROWSER").unwrap().encode_utf16().chain([0]).collect();
        unsafe {
            let dll = LoadLibraryExW(path.as_ptr(), null_mut(), LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE);
            assert!(!dll.is_null());
            for size in [32, 40, 48, 64] {
                let all = (1..=u16::MAX as usize).map(|id| LoadImageW(dll, id as _, IMAGE_CURSOR, size, size, 0)).filter(|c| !c.is_null());
                let found: Vec<_> = all.map(stranger).collect();
                let count = FOREIGN.map(|f| found.iter().filter(|s| **s == Some(f.0)).count());
                println!("{size}: {} cursors, {count:?}", found.len());
                assert_eq!(count, [1; 4], "at {size}");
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
