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
- `headset.rs` battery of wireless headphones (Razer Barracuda receiver, Bluetooth)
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
| `shelf_side` | `right`, `left` |
| `alarms` | up to 4 times such as `07:00,08:30`; each rings once |

The input window has the class `UltraIslandInput`; `WM_CLOSE` on it quits the program.

## Notes

Settings, the drawer list and the log are in `%APPDATA%\Ultra Accessories`.
In the glass style the island is excluded from screenshots, because it has to read the desktop behind itself.
