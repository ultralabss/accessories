# Ultra Bar

A dock and a top bar for Windows 11 in place of the taskbar, in the same Liquid Glass or Solid style as the island.

## Build

On Windows: `cargo build --release`

From Linux: install `gcc-mingw-w64-x86-64`, then
`rustup target add x86_64-pc-windows-gnu && cargo build --release --target x86_64-pc-windows-gnu`

The renderer, desktop capture, sound and screenshot watcher are the island's files, included with `#[path]`, so a change there changes the bar too.

## Program

The crate is a library: `ultra_bar::main(prefix, args)`. `prefix` holds the arguments with which the program that contains it gets here again, because it starts itself a second time as a guard. The feature `standalone` (default) embeds the icon and manifest.

| Argument | Meaning |
| --- | --- |
| none | runs the dock and the bar; takes over from a running copy |
| `--guard <pid>` | waits for that process and brings the taskbar back if it crashes or hangs |
| `--restore` | brings the taskbar back by hand |
| `--shots <folder>` | review pictures, only with the feature `shots`; needs `dark.png` and `light.png` |

The input window has the class `UltraBarInput`; the registered window message `UltraAccessories.DockIcon` with a window as WPARAM returns the middle of its program's icon in the dock (x in bits 0-15, y in 16-31, signed, bit 32 set; 0 without one). `WM_CLOSE` on that window quits the program and restores the taskbar. The log is `%APPDATA%\Ultra Accessories\bar.log`, pinned programs are in `dock.txt`.

## Settings

In `%APPDATA%\Ultra Accessories\island.cfg`, shared with the island, default first. After a change, broadcast the registered window message `UltraAccessories.SettingsChanged`.

| Key | Values |
| --- | --- |
| `dock` | `1`, `0`; without the dock the taskbar stays visible |
| `dock_pos` | `bottom`, `left`, `right` |
| `dock_size` | `48`, from 28 to 80 |
| `dock_zoom` | `1`, `0` (the icon under the pointer grows) |
| `dock_preview` | `1`, `0` (windows of the program after a longer hover, with the name below) |
| `dock_desktop` | `1`, `0` (a click in the dock's strip beside it shows the desktop, another click there or on the dock, Esc, or going to any program brings all windows back, that program on top) |
| `bar` | `1`, `0` |
| `bar_place` | `corner`, `island` (bubble beside it), `dock` (directly beside the dock; needs the dock) |
| `control_center` | `own`, `windows` (what opens in place of Windows' quick settings, also with Win+A) |
| `bar_date` | `ddd dd MM` |
| `bar_tray` | `open`, `closed` |
| `tray_menus` | `1`, `0` (menus of tray icons in our look, where they can be read) |
| `weather` | `1`, `0` |
| `weather_place` | empty for the location from Windows, or `lat,lon` |
| `taskbar` | `hide`, `keep` |
| `block` | `1`, `0` (windows cannot be dragged over the bar; under the dock they can). Holding a dragged window at the top maximizes it, and the bar of layouts Windows shows there is switched off while we run (`snapbar.rs`). Left and right halves come from Windows, or from us if its snapping is off |

`style`, `placement`, `lang` and `fullscreen_hide` are the island's.

## How it works

- `taskbar.rs` hides the taskbar and notes its original state in `taskbar.restore` first. Quitting, the guard or the next start restore it from there.
- `tray.rs` puts a hidden window with the taskbar's class above the real one, reads the icons programs send, and passes every message on. Method from the MIT crate `systray-util`.
- `block.rs` reserves the strips with `SHAppBarMessage` and limits the pointer while a window is dragged. Nothing is injected into other programs. The pointer cannot reach the top edge then, so `edges.rs` does the maximizing. The top strip is 44 dips high floating and 36 attached, so that the bar is centred on the island.
- `../island/src/fullscreen.rs` hides everything while a program fills the screen (`fullscreen_hide`). The Windows key minimizes that program; Alt and a free pointer at the place of the dock or the bar show it over the program until the pointer leaves. While a program is in full screen the desktop is not captured and the glass is plain, so nothing is read back from a busy graphics card; `bar.log` then notes the frame times. Alt is not seen while a program running as administrator is in front, and it does nothing in exclusive full screen, where no other window is visible: Windows says so, and the bar also checks that its picture reaches the screen before it takes the mouse.
- `../island/src/slide.rs` moves the finished picture in and out over a full screen program with DirectComposition, so nothing is drawn meanwhile. The window comes out unseen as soon as Alt is held with a free pointer, because Windows needs a moment to compose a game with other windows. `bar.log` notes how evenly Windows composed the screen (`slide:`) and how many of our pictures reached it (`over full screen:`).
- `traymenu.rs` stands in for the menus of tray icons: it reads the program's own menu from outside, closes it and shows ours; a choice opens the original once more, out of sight, and makes the same choice there. Menus that cannot be read completely stay as they are, and so do those of the Valorant anticheat.
- The search button and the dock's Start button send the message `UltraAccessories.Search` to a window of the class `UltraSearch`; without one, or if it answers 0, Windows gets Win+S or the Windows key.
- `output.rs` lists the sound devices and switches between them with `IPolicyConfig`, which is not documented.
- `weather.rs` asks MET Norway (CC BY 4.0, credited in the panel) with the position rounded to two decimals.
- `icons.rs` are Lucide icons (ISC, `assets/LUCIDE.txt`).

## Not yet tried on real Windows

Developed under Wine with an imitation taskbar. Glass, previews, reserved strips, blocked dragging, app and tray icon pictures from other programs, radios, location, the weather download, and screenshots need a real Windows 11. So do games with an anti-cheat.

## VPN

`src/vpn.rs` is the VPN page of the control center on top of `../vpn`; its text boxes are `../ui/field.rs`. The popover takes the keyboard only while the form is open. With the feature `fakevpn` the tunnel only pretends; `ULTRA_VPN_SHOTS=1` limits `--shots` to this page.
