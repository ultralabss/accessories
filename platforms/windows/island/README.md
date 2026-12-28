# Ultra Island

Dynamic Island for Windows 11: now playing, volume, battery, clock, timer, stopwatch, alarms, system load and a side drawer for files, in a Liquid Glass or a Solid style.

## Build

On Windows: `cargo build --release`

From Linux: install `gcc-mingw-w64-x86-64`, then
`rustup target add x86_64-pc-windows-gnu && cargo build --release --target x86_64-pc-windows-gnu`

## Source

- `main.rs` windows, input, states and animation
- `view.rs` layout and drawing of every state
- `gfx.rs`, `glass.hlsl` Direct3D/Direct2D renderer and the glass shader
- `capture.rs` desktop behind the glass (Desktop Duplication)
- `media.rs`, `audio.rs` media session, volume and output level
- `shelf.rs`, `files.rs` side drawer, drag and drop, Explorer selection, clipboard
- `headset/` battery of wireless headphones: `models.rs` table of receivers and Logitech, `razer.rs` Barracuda family, `hid.rs` device access, `mod.rs` Bluetooth and status files
- `system.rs` processor, memory and network load
- `config.rs` settings shared with the settings window
- `shots.rs` renders all states to files: `cargo run --features shots -- <folder>` (needs `dark.png`, `light.png`, `photo.png`)

## Settings

`%APPDATA%\Ultra Accessories\island.cfg`, one `key=value` per line, default first. Unknown lines are kept.
After a change, broadcast the registered window message `UltraAccessories.SettingsChanged`.

| Key | Values |
| --- | --- |
| `style` | `glass`, `solid` |
| `placement` | `floating`, `attached` to the top edge of the monitor |
| `visibility` | `always`, `edge` (only when the pointer reaches the top edge) |
| `lang` | `auto`, `sk`, `en` |
| `music`, `volume`, `power` | `1`, `0` |
| `headset` | `1`, `0` (battery of wireless headphones, in a small island beside the main one) |
| `hover` | `1`, `0` (opens only on click); with `visibility=edge` it always opens only on click |
| `fullscreen_hide` | `1`, `0` |
| `shelf_hotkey` | `Win+Shift+Z`; empty turns it off |
| `sounds` | `glass`, `soft`, `off`; alarms and timers ring even when `off` |
| `shelf_side` | `right`, `left` |
| `alarms` | up to 4 times such as `07:00,08:30`; each rings once |

The input window has the class `UltraIslandInput`; `WM_CLOSE` on it quits the program.

## Headphones

Supported over a USB receiver: Razer Barracuda, Barracuda Pro, Barracuda X (2022), Barracuda X Chroma; SteelSeries Arctis 1, 7, 7+, Pro, Nova 3P, 5, 7 and Nova Pro Wireless; HyperX Cloud II and III S Wireless; Corsair Void and HS70; Logitech headsets with HID++. Over Bluetooth: any headset whose level Windows shows.
Only the Barracuda X Chroma was checked on a real headset. Logitech levels read from voltage are estimates.

The program sends only read commands and only to receivers it knows. It writes two files to `%APPDATA%\Ultra Accessories` when something changes:

- `headset.txt`: `state` (`ok`, `off`, `error`, `unsupported`, `none`, `disabled`), `name`, `level`, `charging`, one `key=value` per line
- `headset-report.txt`: USB sound devices and their HID interfaces, for a request to support another headset; no serial numbers or Bluetooth addresses

A new headset with a simple question-and-answer protocol needs one entry in `MODELS`.

## Sounds

`sound.rs` plays files from `sounds/glass` and `sounds/soft`, which are built into the program. `sounds/make.py` makes them from the two notes in `sounds/source`, generated with Mirelo SFX 2.0 through Higgsfield on 2026-12-28, so all of them share one key and loudness. `notify.wav` waits for Windows notifications and is not in the program yet.

Played when headphones or the computer start or stop charging, a battery falls to 20 %, headphones connect, files land in the drawer, and a timer or alarm ends. Volume, track changes and hover are silent on purpose, and nothing but alarms plays while a full screen app hides the island.

## Notes

Settings, the drawer list and the log are in `%APPDATA%\Ultra Accessories`.
In the glass style the island is excluded from screenshots, because it has to read the desktop behind itself.
