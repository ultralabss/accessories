# Ultra Search

One glass box in the middle of the screen, in place of Start and Windows search: programs, files, settings, sums, power and the web.

## Build

On Windows: `cargo build --release`

From Linux: install `gcc-mingw-w64-x86-64`, then
`rustup target add x86_64-pc-windows-gnu && cargo build --release --target x86_64-pc-windows-gnu`

The renderer, desktop capture, full screen rule and screenshot watcher are the island's files, the drawing helpers and the icon loader the bar's, all included with `#[path]`.

## Program

The crate is a library: `ultra_search::main(args)`. The feature `standalone` (default) embeds the icon and manifest. `--shots <folder>` with the feature `shots` writes review pictures; it needs `dark.png` and `light.png`. A build with `shots` never turns the computer off, it only logs it.

The window has the class `UltraSearch`; `WM_CLOSE` on it quits the program. To open or close the box, send (not post) the registered message `UltraAccessories.Search` to it, after `AllowSetForegroundWindow` for its process. The answer is 1, or 0 while the search is switched off.

In `%APPDATA%\Ultra Accessories`: `search.log`, and `search.txt` with how often things were opened from here. What was typed is not kept.

## Settings

In `island.cfg`, shared with the other parts, default first. After a change, broadcast `UltraAccessories.SettingsChanged`.

| Key | Values |
| --- | --- |
| `search` | `1`, `0` |
| `search_key` | `1`, `0` (the Windows key opens the search instead of Start) |
| `search_files` | `1`, `0` (keeps the names of the user's files in memory) |
| `search_web` | `1`, `0` (a last row that opens the web search in the browser) |

`style` and `lang` are the island's.

## Keys

The Windows key opens and closes it, Esc clears and then closes. Arrows, Tab, Page Up and Page Down select, Enter opens. Ctrl+Enter, the right mouse button or the small button in the row run a program as administrator or show a file in its folder. Ctrl+Esc still opens Start, Win+S the search of Windows.

## How it works

- `key.rs` has no hook. Raw input tells that the Windows key went down, and a key without a meaning pressed meanwhile keeps Start closed. Shortcuts with the Windows key work as before, and when this program is not running, Start opens. It stays out of the way while a program fills the screen (then `fullscreen.rs` decides), and is not told about the key while a program running as administrator is in front, so there Start opens.
- `programs.rs` reads `shell:AppsFolder`, Start's own list. The first page orders it by the counts Windows keeps (`UserAssist`) and by use from here.
- `files.rs` reads the names on built-in disks into memory, at most 400 000, at background priority: at start, and when the box opens and the list is older than five minutes. Desktop, Downloads and similar folders are read at every opening. Hidden folders, those of Windows and programs, `AppData`, `node_modules` and cloud folders not on the disk are left out. Contents are not searched.
- Nothing is sent anywhere, except when the web row is opened.

## Not yet tried on real Windows

Tried under Wine: the Windows key, the search button of the bar, typing, selection, opening and closing. Start's list, icons, glass, starting programs, settings pages, power and taking the keyboard from other programs need a real Windows 11, and so do games with an anti-cheat.
