<div align="center">

<img src="docs/icon.png" width="76" alt="Glide icon">

# Glide Offline

**A standalone, zero-network, performance-tuned derivative of [fr4gout/glide](https://github.com/fr4gout/glide).**

[![Release](https://img.shields.io/github/v/release/Heisenberg06969/glide-offline?style=flat-square&label=release&labelColor=1b1f28&color=56617a)](https://github.com/Heisenberg06969/glide-offline/releases/latest)
![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%7C%2011-56617a?style=flat-square&labelColor=1b1f28)
![Made with Rust](https://img.shields.io/badge/made%20with-Rust-56617a?style=flat-square&labelColor=1b1f28)
![Offline Only](https://img.shields.io/badge/network-none-2ea043?style=flat-square&labelColor=1b1f28)
[![MIT licence](https://img.shields.io/badge/licence-MIT-56617a?style=flat-square&labelColor=1b1f28)](LICENSE)

[Install](#install-from-release) · [Changes](#what-changed-from-upstream-fr4goutglide-commit-ca98e0f) · [Metrics](#verified-metrics-stable-x86_64-pc-windows-gnu) · [Transparency](#transparency-remaining-local-only-os-interactions) · [Build](#build-it-yourself)

<br>

<img src="docs/glide.webp" width="100%" alt="Glide cursor gliding around, changing shape and material, with a focus timer and badges">

</div>

> [!IMPORTANT]
> **Attribution:** This is **not** an original project. The cursor design, physics, materials, UI, artwork, and codebase were created by **[fr4gout](https://github.com/fr4gout)** in **[fr4gout/glide](https://github.com/fr4gout/glide)** (v1.2.2, commit `ca98e0f`), licensed under the [MIT License](LICENSE). All credit for Glide itself belongs to upstream.

<details>
<summary><b>More screenshots (from upstream design)</b></summary>
<br>
<img src="docs/cards.png" width="100%" alt="Glass, Metal, Ink, and Clay materials">
<br><br>
<img src="docs/cursors.png" width="100%" alt="Redrawn cursor shapes in glass">
<br><br>
<img src="docs/panel.png" width="100%" alt="Settings window and tray popup">
</details>

---

## Install from release

1. Download **`Glide-Offline-v1.2.2-offline.2-win-x64.zip`** from the [latest release](https://github.com/Heisenberg06969/glide-offline/releases/latest).
2. *(Optional)* Verify its SHA-256 against `SHA256SUMS.txt`:
   ```powershell
   Get-FileHash .\Glide-Offline-v1.2.2-offline.2-win-x64.zip -Algorithm SHA256
   ```
3. Extract the zip to a folder (keep `Glide.exe`, `GlidePanel.exe`, and `WebView2Loader.dll` together).
4. Run **`Glide.exe`**.

---

## Why this exists (and why it's a standalone repo, not a PR)

I liked Glide's design and feel, and wanted to run a personal build audited strictly for **offline privacy** and **lower background overhead**, plus the missing everyday cursor shapes (`progress`, `cell`, `copy`, `alias`, `col-resize`, `row-resize`).

**Why not a GitHub fork / pull request (PR) back to upstream?**
Upstream Glide includes genuinely useful features for most users: automatic signed updates from GitHub and cross-process UI Automation to detect in-app mute buttons inside Discord, Zoom, Meet, and Teams. This build intentionally **removes** both, along with automatic screen-brightness tinting when Glass Bend is off. Because those are deliberate opinionated tradeoffs that conflict with upstream's product goals, sending a pull request asking upstream to remove its own features wouldn't make sense. Publishing this as a clearly attributed standalone repository under the same MIT License keeps both projects clean and transparent.

---

## What changed from upstream (`fr4gout/glide`, commit `ca98e0f`)

Overall diff vs `ca98e0f`: **16 files changed, `+880 / -886` lines** (15 code/config/UI files + `README.md`), including 6 new custom cursor shapes.

### 1. Privacy & offline hardening
- **Auto-updater removed completely (100% offline):**
  - Deleted `curl.exe` download/check code, GitHub release URLs, embedded signing key usage, signature-verification/silent-installer execution (`/S /UPDATE`), and the `minisign-verify` dependency (`src/update.rs`, `Cargo.toml`, `Cargo.lock`).
  - Removed leftover dead updater code and strings too: `NEWER` constant/handler and `NIM_MODIFY` update balloon strings (`"A new Glide is ready"`, `"Click here, then press Update. Your settings stay."`) in `src/main.rs`, the dead `"news "` IPC handler in `src/panel.rs`, and the hidden `.new` update banner DOM/CSS/JS (`tell()`, `news()`, `send('update')`, `asked`) in `ui/panel.html`.
  - Clamped the `updates` setting permanently to `0` (`src/settings.rs`) for `settings.txt` compatibility, disabled `--check` and `"check" | "update"` IPC commands (`src/panel.rs`), and replaced the update toggle with a static **Offline local build** row (`ui/panel.html`).
- **No cross-process UI Automation (`src/mic.rs`, `Cargo.toml`):**
  - Removed `CUIAutomation`, `EnumWindows`, localized mute-button text scraping (~135 lines), and the `Win32_UI_Accessibility` feature.
  - The mic badge now reads **only** Windows' own endpoint mute state (`IAudioEndpointVolume::GetMute`/`SetMute`) and active capture session presence (`AudioSessionStateActive`) — zero audio recording, zero PID lookups for mic state, and zero inspection of other apps' UI.
- **Conditional screen capture & zero retention (`src/main.rs`, `src/overlay.rs`):**
  - Cursor-area capture (`eye.look`) now runs **only** when **Glass** material and **Bend what is behind** are both enabled. Otherwise `eye.close()` puts the capture thread to sleep on `INFINITE`, drops the cached `Arc<Behind>` screenshot from RAM, and resets `clean` to `false`.
  - When Glass Bend is off, dark/light cursor palette falls back to Windows' `AppsUseLightTheme` registry DWORD (`settings::system_dark()`) — zero screen pixels read.
- **Tightened WebView2 navigation allowlist (`src/panel.rs`):** Narrowed from `http://glide.` / `glide:` to `http://glide.localhost/` and `glide://localhost/`.

### 2. Bug fixes & safety hardening
- **Zero-stride panic guard (`src/overlay.rs`):** Added `checked_add`/`checked_mul` bounds checks plus `wide > 0 && pw > 0 && ph > 0` in `seen()` so malformed `MAGIMAGEHEADER` data can't panic/abort inside `bytes.chunks(wide)`.
- **PID-safe settings writes (`src/settings.rs`):** Changed `save()`'s temp file to `settings.<pid>.new` to prevent concurrent rename collisions between `Glide.exe` and `GlidePanel.exe`.
- **Null-PID guard (`src/mic.rs`):** Early-return `String::new()` in `program(0)` to skip unnecessary `OpenProcess(.., 0)` calls.
- **Low-power paused state (`src/main.rs`):** When Glide is toggled off (`ON == 0`, cursor restored, no active focus timer), skips `GetCursorInfo`, `out_of_reach`, `video_playing`, `news.parts`, and waits up to `250 ms` on `QS_ALLINPUT` (still wakes immediately on hotkey/tray/reload).

### 3. Performance & footprint optimizations
- **Reused masks & stack arrays (`src/shape.rs`, `src/fx.rs`):**
  - Reused `inside`/`outside` `Mask` buffers on `Artist`, `thread_local!` grid scratch vectors in `surface()`, and nested `gy`/`gx` loops (removing per-cell `%`/`/`).
  - Reused `Mask` buffers in `fx.rs` (`body()` inside/outside and `Tag::orb()` `wet`), replaced `pill()`, orb wave `pts`, `Tag::bounds()`, and `Artist::sign()` `Vec`s with fixed-size stack arrays, and built drag trails in a single pre-sized buffer.
- **Zero-churn screen capture (`src/overlay.rs`):**
  - Single pre-allocated/reusable `SEEN_BUF` buffer in `seen()` and `grab()` instead of per-row / per-frame `Vec` allocations.
  - Scoped `to_bgra_rect()` to swap R/B only on active `w × h` pixels instead of padded stride columns.
  - Capped moving-cursor capture pause from `4 ms` (~250 Hz) to `8 ms` (~125 Hz cap).
- **Cheaper polling & COM reuse (`src/mic.rs`, `src/sense.rs`, `src/main.rs`):**
  - Cached `IMMDeviceEnumerator` on the mic thread (recreates only on error), replaced `Vec<bool>` with stack booleans + early `break` (only activating `IAudioEndpointVolume` when an active session exists), and switched `mic::watch()` from an unconditional `80 ms` loop to a `Condvar` (instant wake on `Ctrl+Alt+M` / `mic::wake()`, `480 ms` when enabled, **indefinite sleep / 0 Hz** when disabled).
  - Gated `News::parts()` polling behind individual badge settings and switched `Part` to `Cow<'static, str>` reusing `&mut Vec<Part>` (zero-alloc 10 Hz polling for static badges).
  - Cached `user32!GetWindowBand` once via `OnceLock`, avoided per-frame `Vec<Part>` cloning, and increased hidden-cursor idle wait from `30 ms` to `50 ms`.
- **Leaner release build (`Cargo.toml`):** Removed unused `windows` crate features (`Win32_System_Com_StructuredStorage`, `Win32_System_Variant`, `Win32_UI_WindowsAndMessaging`) and added `codegen-units = 1` alongside `lto = true`, `panic = "abort"`, and `strip = true`.

### 4. New custom cursors (19 → 25 shapes)
Tested against [Cursor-Test](https://vibhorjaiswal.github.io/Cursor-Test/) and verified against real Chromium browser DLLs (**Chrome `159.0.8154.113`**, **Edge `159.0.4402.78`**, and **Brave `159.1.101.68`**) at 32, 40, 48, and 64 px:
- **`PROGRESS` (`IDC_APPSTARTING`)** (`src/main.rs`, `src/shape.rs`, `src/glide.rs`): Replaced plain arrow fallback with an animated mini-spinner badge in every material; keeps animating via `Glide::at_rest()`.
- **`CELL`** (`src/shape.rs`, `src/sense.rs`): Chunky rounded spreadsheet `+` outline (`four(CELL_ARM, "-3.2 -3.2")`).
- **`COPY` & `ALIAS`** (`src/shape.rs`, `src/sense.rs`): Reuse `ARROW` outline with crisp `+` and diagonal shortcut-arrow disc badges in `Artist::sign()`.
- **`COL_RESIZE` & `ROW_RESIZE`** (`src/shape.rs`, `src/sense.rs`): Single-contour vertical/horizontal divider bar + arrows. Added **monochrome XOR mask detection** (`0x7F7F7F` → `'x'` over the `0x808080` scratch canvas) in `differs()` so Chromium's 1-bit XOR resize cursors are recognized cleanly.

*Remaining unmapped CSS states from Cursor-Test: `context-menu` and `all-scroll` (lower-priority).*

---

## Transparency: remaining local-only OS interactions

None of the following transmit anything off your machine:
- **Tray panel background snapshot (`src/panel.rs`):** One-shot `BitBlt` into RAM behind the corner popup for its blurred glass effect when opened.
- **Cursor-area capture (`src/overlay.rs`):** Magnification API (with `BitBlt` fallback) **only** when Glass + Bend is enabled.
- **Mouse raw input (`src/main.rs`):** `RIDEV_INPUTSINK` for mouse wake-up and scroll wheel only (no keyboard raw input).
- **Targeted key checks (`src/sense.rs`):** `GetAsyncKeyState` / `GetKeyState` only for mouse buttons, Ctrl/Alt/Win/Shift, PrtScn, and Caps Lock — never keylogging or `SetWindowsHookEx`.
- **Clipboard sequence counter (`src/sense.rs`):** Reads `GetClipboardSequenceNumber()` integer only — never reads clipboard contents.
- **Optional startup entry (`src/panel.rs`):** `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\Glide` only when toggled on by the user.
- **WebView2 runtime (`src/panel.rs`):** Glide itself makes zero network requests, and blocks navigation outside `glide://localhost/` / `http://glide.localhost/`, but the settings UI runs inside Microsoft Edge WebView2's standard runtime when opened (profile stored under `%LOCALAPPDATA%\Glide\webview`).

*(Note: stale upstream packaging files inside `installer/` such as `glide.pub`, `test-latest.txt`, `sign.mjs`, `build.sh`, and `glide.nsi` are unused by direct Cargo builds and remain only from upstream history. `installer/WebView2Loader.dll` is the original Microsoft-signed runtime library needed alongside the executables.)*

---

## Verified metrics (`stable-x86_64-pc-windows-gnu`)

| Metric | First offline build | Final optimized build |
|---|---:|---:|
| `target/release/Glide.exe` | 1,254,400 B (1.20 MB) | **1,250,816 B (1.19 MB)** *(with 6 new cursors)* |
| `target/release/GlidePanel.exe` | 1,526,272 B (1.46 MB) | **1,510,400 B (1.44 MB)** |
| Compiler warnings | 4 | **0** |
| Unit tests | 23 passed, 0 failed | **23 passed, 0 failed** *(3 ignored hardware tests)* |
| Binary string scan (ASCII + UTF-16LE)* | leftover dead updater strings | **0 matches in both binaries** |

*\*Checked for `github.com`, `fr4gout`, `curl.exe`, `minisign`, `UIAutomation`, `SetWindowsHookEx`, `OpenClipboard`, `GetClipboardData`, `IAudioCaptureClient`, `A new Glide is ready`, `press Update`, `Your settings stay`, `news(`, `send('update')`, `Updating. Glide`, and `is ready`.*

### Live memory snapshot (`Glide.exe` guard + cursor)

| Metric | Old offline build *(~55 min)* | New build *(~1m 41s)* | New build *(~3h 43m)* |
|---|---:|---:|---:|
| Working Set | 80.41 MB | 84.80 MB | 82.91 MB |
| Private memory | 92.86 MB | 67.72 MB | 93.49 MB |
| Peak Working Set | 112.81 MB | 89.24 MB | **97.14 MB (−13.9%)** |

*(Even after ~4× longer uptime, Peak Working Set stayed **~15.7 MB lower**. Steady-state Private memory converges around ~91–93 MB when Glass Bend is active because Windows' `Magnifier` lazily caches one lens HWND per 256 px block size — OS/driver memory rather than Rust allocations.)*

---

## Features & shortcuts

All core cursor features stay intact (Glass, Metal, Ink, Clay, High Contrast, all cursor shapes, Crisp/Smooth/Liquid feels, sizing 50%–300%, focus droplet timer, scroll bead, click effects/sounds, shake to find, breathing, fade during videos, and WebView2 tray panel/window).

| Shortcut | Action |
|---|---|
| `Ctrl` + `Alt` + `G` | Toggle Glide on/off |
| `Ctrl` + `Alt` + `+` / `-` | Increase / decrease size |
| `Ctrl` + `Alt` + `F` | Start / stop focus timer |
| `Ctrl` + `Alt` + `M` | Mute / unmute Windows microphone |

**Intentional tradeoffs vs upstream:**
- No automatic updates (rebuild locally when you want changes).
- Mic badge reflects Windows' mute switch only, not in-app mute buttons inside Discord/Zoom/Meet/Teams.
- When Glass Bend is off, dark/light cursor tint follows Windows' app theme (`AppsUseLightTheme`) instead of sampling screen pixels.

---

## Build it yourself

Requires **64-bit Windows 10/11**, Rust (`stable-x86_64-pc-windows-gnu`), and MinGW (`gcc`, `dlltool`, `ar`, `windres`).

```powershell
# Run unit tests
cargo +stable-x86_64-pc-windows-gnu test

# Build release executables
cargo +stable-x86_64-pc-windows-gnu build --release --bins
```

Keep these three files together in the same folder and launch `Glide.exe`:
- `target\release\Glide.exe`
- `target\release\GlidePanel.exe`
- `target\release\WebView2Loader.dll` *(placed alongside the build by `webview2-com-sys`; original Microsoft-signed copy also lives in `installer\WebView2Loader.dll`)*

---

## Credits & licences

- Original project: **[fr4gout/glide](https://github.com/fr4gout/glide)** by **[fr4gout](https://github.com/fr4gout)** — [MIT License](LICENSE)
- Font: **Onest** — [SIL Open Font License](assets/Onest-OFL.txt)
- Modifications in this repository are released under the same [MIT License](LICENSE).
