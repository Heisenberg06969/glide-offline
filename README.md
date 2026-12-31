<img src="docs/icon.png" width="96" alt="">

# Glide

A mouse cursor for Windows that glides. It moves with a soft, springy motion and is made of liquid glass, metal, ink or clay.

![The cursor gliding around, changing shape and material, with a focus timer and badges](docs/glide.webp)

**[Download Glide for Windows](https://github.com/fr4gout/glide/releases/latest)**

## Install

1. Download `Glide_..._setup.exe` from the [latest release](https://github.com/fr4gout/glide/releases/latest) and run it. It installs just for you and needs no administrator.
2. Glide lives near the clock. Click its icon for the small panel. Start Glide again from the Start menu, or right-click the icon and choose Settings, for the app window.

Windows may say "Windows protected your PC", because the installer is not signed. Choose **More info**, then **Run anyway**.

Needs 64-bit Windows 10 or 11. The panel uses Microsoft Edge WebView2, which Windows 11 already has.

![The app window with every option, and the small panel near the clock](docs/panel.png)

## What it does

- **Three feels:** Crisp, Smooth and Liquid. Clicks always land exactly where you point. A strength slider sets how much it glides, from not at all to a lot. A small dot can show the exact mouse position while the cursor catches up.
- **Four materials.** Glass bends what is behind it.

  ![Glass, metal, ink and clay cursors](docs/materials.png)
- **Every cursor glides**, not only the arrow:

  ![Arrow, hand, text, loading, zoom, open and grabbing hand, move, resize, not allowed, crosshair, help and up arrow in glass](docs/cursors.png)
- **Any size** from 50% to 300%.
- **High contrast:** a black and white cursor with a thick edge that is easy to see on anything.

  ![High contrast on something light and something dark](docs/contrast.png)
- **Scrolling shows:** the cursor stretches and a small bead rolls beside it.
- **Focus timer:** a drop of water next to the cursor that slowly empties.
- **Badges** next to the cursor for typing, Caps Lock, copied, keyboard language and your mic. The mic badge also knows when you are muted in Discord and other call apps, and can show when you can be heard.
- **Calm:** the cursor breathes when it rests, and fades away while a video plays.
- **Light and dark**, like Windows or as you choose.
- **Shake the mouse** to find the cursor.
- **Zoom:** over a picture you can zoom in Chrome or Edge, the cursor turns into a magnifier. Over a map you can drag, it becomes an open or a grabbing hand.

| Shortcut | |
|---|---|
| `Ctrl+Alt+G` | Glide on or off |
| `Ctrl+Alt+Plus` / `Minus` | Bigger or smaller |
| `Ctrl+Alt+F` | Start or stop the focus timer |
| `Ctrl+Alt+M` | Mute or unmute the microphone |

## Good to know

- Glide shows up in recordings and screen sharing, but stays out of screenshots. If you share just one window, choose "One window" in the app window under App: people then see a still Glide cursor, because an app window is recorded without anything on top of it.
- Your normal cursor is used over cursors made by other apps, the Start menu and fullscreen games.
- Glide runs as two processes. The second one brings your normal cursor back if Glide ever crashes.
- **Updates:** once a day, and when you open the panel, Glide asks GitHub if there is a newer version. Press Update in the panel and it installs over the old one and keeps your settings. Only signed updates are accepted. You can turn this off in the app window under App.
- Nothing about you leaves your PC. Glide never listens to the microphone and never reads what you copy. The typing badge only knows that keys are being pressed, not which ones. While an app uses your microphone, Glide looks for that app's mute button, the way screen readers do, and reads only whether it is on. This works in English and many other languages. You can turn it off under Badges. The glass looks at the screen around the cursor only to draw itself, and nothing is saved.

## Build it yourself

You need Rust (`x86_64-pc-windows-gnu`), MinGW and NSIS. In Git Bash, run `sh installer/build.sh`. The installer appears in `release/`.

| File | What it holds |
|---|---|
| `src/glide.rs` | The motion |
| `src/shape.rs` | Cursor outlines and the four materials |
| `src/fx.rs` | Tail, clicks, scroll bead, badges and focus drop |
| `src/overlay.rs` | The see-through windows and the screen reader for the glass |
| `src/mic.rs` | Whether you are muted, in Windows or in a call |
| `src/sense.rs` | Browser cursors, Caps Lock, language and copy signals, click sounds |
| `src/settings.rs` | Every setting |
| `src/main.rs` | The cursor program |
| `src/panel.rs`, `ui/panel.html` | The panel near the clock and the app window |
| `src/update.rs` | Looking for, checking and installing updates |
| `examples/art.rs` | Draws the pictures (`cargo run --release --example art`) |
| `examples/icon.rs` | Draws the app icon |

MIT licence. The font is Onest, under the SIL Open Font License.
