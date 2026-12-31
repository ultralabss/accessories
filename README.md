<div align="center">

<img src="platforms/windows/ui/apps/setup.png" width="88" alt="">

# Ultra Accessories

**A new desktop for Windows, made of liquid glass.**

An island, a dock, search, a file manager, widgets and more. One program, no ads, free and open source.

[Glass](#liquid-glass) · [Mac or Windows](#mac-or-windows-your-choice) · [Island](#island) · [Search](#search) · [Alt + Tab](#alt--tab) · [Files](#files) · [Widgets](#widgets) · [Everything else](#everything-else) · [Build](#build)

</div>

<p align="center"><img src="docs/media/desk.webp" alt="The desktop: the island opens over the music, the dock shows a preview of a window, the control center opens" width="100%"></p>

> [!NOTE]
> **This is a prototype.** Most parts were written and tested away from a real Windows PC. [The list of features](docs/FEATURES.md) (in Slovak) says for each one whether somebody has confirmed it. The program is not signed, so Windows warns before the first start. It is for Windows 11, and Windows 10 from build 19041, in English and Slovak.

## Liquid glass

Buttons, sliders and panels bend and blur what is behind them. Everything is drawn by our own renderer in Rust and Direct3D, and moves on springs.

<p align="center"><img src="docs/media/glass.webp" alt="The control center: a tile is switched on, the sound is dragged on a slider of glass, the Bluetooth page opens" width="100%"></p>

## Mac or Windows, your choice

One click changes the whole desktop: a floating dock and a top bar, or one bar along the bottom with the control center and Start you know. Every part can also be set on its own.

<p align="center"><img src="docs/media/looks.webp" alt="The dock and the top bar change into a bar along the bottom with its own control center, and back" width="100%"></p>

## Island

Music, volume, headphones, the load of the computer, files put aside, alarms and timers, all in one bubble at the top of the screen. It also shows who is listening to the microphone and mutes it with one click.

<p align="center"><img src="docs/media/island.webp" alt="The island grows from a small bubble to the music, the load of the computer, the files and the volume" width="100%"></p>

## Search

The Windows key opens apps, files, settings and sums in one field, without ads and the web. The clipboard history is there too, encrypted on your computer.

<p align="center"><img src="docs/media/search.webp" alt="A few letters find a file, then the clipboard history opens" width="100%"></p>

In the Windows style it looks like Start:

<p align="center"><img src="docs/media/start.webp" alt="A panel with pinned apps and all apps, and results with a preview on the right" width="100%"></p>

## Alt + Tab

One icon for an app, the last used first. Arrow down shows its windows.

<p align="center"><img src="docs/media/switch.webp" alt="The light moves over the icons of apps, then the windows of one app unfold" width="100%"></p>

## Files

Our own file manager: list, grid and columns, a quick look with the space bar, archives, a map of the disk, and who is holding a file that cannot be deleted.

<p align="center"><img src="docs/media/files.webp" alt="Downloads, a quick look at a picture, photos in a grid and the drives of the computer" width="100%"></p>

## Widgets

Weather, clocks, calendar, reminders, screen time, batteries and the load of the computer, on the desktop.

<p align="center"><img src="docs/media/widgets.webp" alt="Weather, two clocks, the load of the computer, screen time and batteries on the desktop" width="100%"></p>

## Screenshots

`Win` + `Shift` + `A` takes a part, a window or the whole screen. Then draw, blur, copy the text out of it, or pin it above other windows.

<p align="center"><img src="docs/media/shots.webp" alt="An arrow, an oval and a blur are drawn into a screenshot" width="100%"></p>

## Pictures and videos

Ultra View opens both in one quiet window and walks through the folder with the arrows.

<p align="center"><img src="docs/media/viewer.webp" alt="Pictures of a folder follow one another" width="100%"></p>

## Everything else

<!-- One line for a feature: name, what it does for people. The full list with what is confirmed is docs/FEATURES.md. -->

| | |
| --- | --- |
| **uDrop** | sends files to another computer or phone on the same Wi-Fi, encrypted and without a cloud |
| **Tasks** | a task manager that shows what slows the computer down |
| **Clock panel** | notifications, a clock and your calendar behind the date |
| **Sound per app** | its own volume and output for everything that plays |
| **Keep awake** | one tile, for a chosen time or until you switch it off |
| **VPN** | WireGuard in the top bar, you bring the server |
| **App lock** | chosen apps open only after Windows Hello or a PIN; it is not encryption |
| **Dictation** | Slovak speech to text without the internet |

<details>
<summary><b>Small fixes for Windows</b></summary>
<br>

| | |
| --- | --- |
| **Windows return** | after the monitor sleeps, windows go back where they were |
| **Uninterrupted typing** | another app opens in the middle of a sentence and the keyboard comes back to you |
| **Sound stays put** | new headphones or a monitor do not take over the sound or the microphone |
| **A keyboard for each app** | one layout in the chat, another in the editor |
| **Pick up where you left off** | apps, folders and documents open again after a restart |
| **Hot corners** | the mouse in a corner shows the desktop, opens search or locks the computer |
| **Text shortcuts** | a short name in search types a whole saved text |
| **Fast bin** | thousands of files are emptied by several threads at once |

</details>

<details>
<summary><b>Look and order</b></summary>
<br>

| | |
| --- | --- |
| **Window buttons** | rounded windows with red, yellow and green buttons |
| **App menu** | the menus of an app at the top left |
| **Desktop in one click** | windows fly aside and come back |
| **Desktop icons** | anywhere you like, or sorted |
| **Optimization** | Copilot, ads, telemetry and background work off, and all of it can be put back |
| **Settings of Windows** | network, displays, sound and power in our settings, with one search |

</details>

<sub>The animations are drawn by the code of the app itself with sample data, not recorded on a computer. [How they are made](scripts/media/README.md).</sub>

## Build

Rust and, on Windows, the MSVC build tools:

```
cd platforms/windows/settings
cargo build --release
```

The result is one file, `target/release/UltraAccessories.exe`. How to build it on Linux and what its parts are is in [platforms/windows/settings](platforms/windows/settings/README.md).

## Folders

| Folder | Content |
| --- | --- |
| `platforms/windows/island` | Ultra Island, a live bubble at the top of the screen (Rust, prototype) |
| `platforms/windows/settings` | the settings window and the single exe with all parts (Rust, Tauri 2) |
| `platforms/windows/optimize` | reversible switches for Copilot, telemetry, ads and background work (Rust library) |
| `platforms/windows/system` | reads and changes the settings of Windows for the settings window (Rust library) |
| `platforms/windows/bar` | Ultra Bar, a dock and a top bar in place of the taskbar (Rust, prototype) |
| `platforms/windows/frames` | Ultra Frames, rounded corners and Mac-like buttons for all windows (Rust, prototype) |
| `platforms/windows/desktop` | Ultra Desktop, free positions and sorting of the desktop icons (Rust, prototype) |
| `platforms/windows/lock` | Ultra Lock, chosen apps open only after Windows Hello or a PIN (Rust, prototype) |
| `platforms/windows/switch` | Ultra Switch, Alt+Tab as on the Mac (Rust, prototype) |
| `platforms/windows/helpers` | Ultra Helpers, small fixes of how Windows behaves: windows, sound, focus, keyboards, corners (Rust, prototype) |
| `platforms/windows/archive` | Ultra Archive, reads ZIP, 7Z, RAR and TAR with their parts, makes ZIP and 7Z (Rust) |
| `platforms/windows/files` | Ultra Files, our own file manager (Rust, Tauri 2) |
| `platforms/windows/viewer` | Ultra View, pictures and videos (Rust, Tauri 2) |
| `platforms/windows/shots` | Ultra Shots, screenshots (Rust, Tauri 2) |
| `platforms/windows/search` | Ultra Search, a search box in place of Start (Rust) |
| `platforms/windows/tasks` | Ultra Tasks, a task manager (Rust) |
| `platforms/windows/widgets` | widgets on the desktop (Rust) |
| `platforms/windows/drop` | uDrop, sends files to devices on the same network (Rust) |
| `platforms/windows/vpn` | a WireGuard client for the menus of the bar (Rust library) |
| `platforms/windows/dictate` | Slovak dictation without the internet (Rust) |
| `platforms/windows/trash` | empties the Recycle Bin with several threads (Rust) |
| `platforms/windows/ui` | shared controls and the rules of the look |
| `docs/FEATURES.md` | what the app can do, in words for people; the source for marketing |
| `docs/media`, `scripts/media` | the animations of this page and [how to make them](scripts/media/README.md) |
| `platforms/linux` | not started |
| `platforms/mac` | not started |

## Licence

[GPL-3.0-or-later](LICENSE), copyright 2026 Ultra Labs, with one additional permission under section 7: you may combine this program with the unchanged `wireguard.dll` of WireGuard LLC and pass on the result.

Not under this licence:

- `platforms/windows/vpn/wireguard/wireguard.dll`, under the [Prebuilt Binaries License](platforms/windows/vpn/wireguard/LICENSE.txt)
- the fonts in `settings/ui/font` and `optimize/font`, under the SIL Open Font License
- what came from others: [optimize](platforms/windows/optimize/THIRD-PARTY.md), [dictate](platforms/windows/dictate/THIRD-PARTY.md), [icons](platforms/windows/bar/assets/LUCIDE.txt), [digits and towns](platforms/windows/widgets/README.md), [Rust crates](platforms/windows/settings/CRATES.md)

The licence gives no right to the names Ultra Labs and Ultra Accessories or to Nova, the mascot, as marks. Give a changed version its own name.

WireGuard is a registered trademark of Jason A. Donenfeld. Windows is a trademark of Microsoft. This project belongs to neither.
