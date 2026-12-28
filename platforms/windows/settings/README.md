# Ultra Settings

The settings window of Ultra Accessories for Windows 11 (Rust, Tauri 2). It runs only while it is open.

## Build

Windows: `cargo build --release`

Linux: install `gcc-mingw-w64-x86-64`, then
`rustup target add x86_64-pc-windows-gnu && cargo build --release --target x86_64-pc-windows-gnu`.
This build also needs the `WebView2Loader.dll` that appears next to the exe.

Put `UltraSettings.exe` in the same folder as `UltraIsland.exe`.
To work on the page, open `ui/index.html` in a browser; it then runs on sample data.

The font is Inter (`ui/font`, SIL Open Font License). Apple's San Francisco may not be shipped in Windows apps.

## Settings shared with the island

File: `%APPDATA%\Ultra Accessories\island.cfg`, UTF-8, one `key=value` per line. Each program changes only its own keys,
keeps lines it does not know, and replaces the file with a rename. After a write it broadcasts the registered window
message `UltraAccessories.SettingsChanged`; the other one then rereads the file.

| Key | Values, default first |
| --- | --- |
| `style` | `glass`, `solid` |
| `placement` | `floating`, `attached` (to the top edge of the monitor) |
| `visibility` | `always`, `edge` (hidden until the mouse reaches the top edge) |
| `lang` | `auto`, `sk`, `en` |
| `music`, `volume`, `power`, `headset` | `1`, `0`: what the island shows |
| `sounds` | `glass`, `soft`, `off`; the island plays a sample when it changes |
| `hover` | `1`, `0` (opens only with a click); no effect with `visibility=edge` |
| `fullscreen_hide` | `1`, `0` |
| `shelf_hotkey` | `Win+Shift+Z`; `Win`, `Ctrl`, `Alt`, `Shift` plus a letter, digit or F1 to F24; empty is off |
| `shelf_side` | `right`, `left` |
| `alarms` | empty; up to four times such as `07:00,08:30` |
| `settings_theme` | `auto`, `light`, `dark`: this window only |
| `accent` | `blue`, `purple`, `pink`, `red`, `orange`, `yellow`, `green`, `gray`, `windows` (the Windows accent color): this window only |

The island is found by its window class `UltraIslandInput`; `WM_CLOSE` quits it.
