//! Whether you can be heard, using only Windows' own microphone mute state and active audio session state.
//! The microphone is never recorded or listened to, and other apps' windows/UI elements are never scanned.

use crate::settings;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
use std::sync::{Condvar, Mutex};
use std::time::Duration;
use windows::Win32::Media::Audio::{Endpoints::IAudioEndpointVolume, *};
use windows::Win32::System::Com::*;
use windows::core::{Interface, Result};
use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::Threading::*;

pub const MUTED: u8 = 1;
/// An app is using the microphone and Windows does not have it muted.
pub const LIVE: u8 = 2;

static STATE: AtomicU8 = AtomicU8::new(0);
static FLIP: AtomicBool = AtomicBool::new(false);
static WAKE: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());

pub fn state() -> u8 {
    STATE.load(Relaxed)
}

pub fn wake() {
    *WAKE.0.lock().unwrap() = true;
    WAKE.1.notify_one();
}

pub fn flip() {
    FLIP.store(true, Relaxed);
    wake();
}

/// Computes the badge state from Windows endpoint mute state only (no audio capture, no UI scanning).
fn compute_state(endpoint_muted_change: bool, any_active: bool, all_active_muted: bool) -> u8 {
    let muted = endpoint_muted_change || (any_active && all_active_muted);
    if muted {
        MUTED
    } else if any_active {
        LIVE
    } else {
        0
    }
}

/// Mutes, unmutes and watches Windows' microphone mute state.
pub fn watch() {
    std::thread::spawn(|| {
        unsafe { _ = CoInitializeEx(None, COINIT_MULTITHREADED) };
        let (mut before, mut news) = (None, false);
        let mut enumerator: Option<IMMDeviceEnumerator> = None;
        loop {
            let enabled = settings::is(settings::MIC);
            let mut flag = WAKE.0.lock().unwrap();
            if !*flag {
                flag = if enabled {
                    WAKE.1.wait_timeout(flag, Duration::from_millis(480)).unwrap().0
                } else {
                    WAKE.1.wait(flag).unwrap()
                };
            }
            *flag = false;
            drop(flag);
            let flip = FLIP.swap(false, Relaxed);
            let enabled = settings::is(settings::MIC);
            if !flip && !enabled {
                STATE.store(0, Relaxed);
                continue;
            }
            if enumerator.is_none() {
                enumerator = devices().ok();
            }
            let Some(dev) = enumerator.as_ref() else {
                STATE.store(0, Relaxed);
                continue;
            };
            // asked for afresh each time, because people plug in headsets
            let now = match switch(dev, flip) {
                Ok(m) => Some(m),
                Err(_) => {
                    enumerator = None;
                    None
                }
            };
            // a microphone that has been muted all along is not news
            if now != before {
                news = now == Some(true) && before == Some(false);
                before = now;
            }
            if !enabled {
                STATE.store(0, Relaxed);
                continue;
            }
            let (any_active, all_muted) = match enumerator.as_ref() {
                Some(dev) => match active_capture_mute_summary(dev) {
                    Ok(summary) => summary,
                    Err(_) => {
                        enumerator = None;
                        (false, false)
                    }
                },
                None => (false, false),
            };
            STATE.store(compute_state(news, any_active, all_muted), Relaxed);
        }
    });
}

fn devices() -> Result<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}

/// Windows' own switch on the microphone that calls use.
fn switch(dev: &IMMDeviceEnumerator, flip: bool) -> Result<bool> {
    unsafe {
        let mic: IAudioEndpointVolume = dev.GetDefaultAudioEndpoint(eCapture, eCommunications)?.Activate(CLSCTX_ALL, None)?;
        if flip {
            mic.SetMute(!mic.GetMute()?.as_bool(), std::ptr::null())?;
        }
        Ok(mic.GetMute()?.as_bool())
    }
}

/// Returns `(any_active, all_active_muted)` from active capture endpoints without allocating or reading PIDs/audio.
fn active_capture_mute_summary(dev: &IMMDeviceEnumerator) -> Result<(bool, bool)> {
    let mut any_active = false;
    let mut all_muted = true;
    unsafe {
        let mics = dev.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
        for i in 0..mics.GetCount()? {
            let mic = mics.Item(i)?;
            let sessions = mic.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)?.GetSessionEnumerator()?;
            let mut has_active = false;
            for s in 0..sessions.GetCount()? {
                let s: IAudioSessionControl2 = sessions.GetSession(s)?.cast()?;
                if s.GetState()? == AudioSessionStateActive {
                    has_active = true;
                    break;
                }
            }
            if has_active {
                any_active = true;
                let muted = mic.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)?.GetMute()?.as_bool();
                if !muted {
                    all_muted = false;
                    break;
                }
            }
        }
    }
    Ok((any_active, any_active && all_muted))
}

/// File name of a running program, such as "snippingtool.exe". Empty when Windows will not say.
/// Used only by screenshot-tool detection in `sense.rs`.
pub fn program(pid: u32) -> String {
    if pid == 0 {
        return String::new();
    }
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return String::new();
        }
        let (mut name, mut n) = ([0u16; 1024], 1024);
        let ok = QueryFullProcessImageNameW(p, 0, name.as_mut_ptr(), &mut n) != 0;
        CloseHandle(p);
        let path = String::from_utf16_lossy(&name[..if ok { n as usize } else { 0 }]);
        path.rsplit('\\').next().unwrap_or_default().to_lowercase()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mic_state_uses_windows_mute_state_only() {
        assert_eq!(compute_state(false, false, false), 0);
        assert_eq!(compute_state(true, false, false), MUTED);
        assert_eq!(compute_state(false, true, true), MUTED);
        assert_eq!(compute_state(false, true, false), LIVE);
        assert_eq!(compute_state(true, true, false), MUTED);
    }
}
