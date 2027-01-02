# Ultra Accessories

Small, fast tools that change the desktop of Windows: a Dynamic Island, a dock and a top bar, search, a file manager, widgets, Alt+Tab, screenshots, a VPN and more, in one program without ads. Free and open source, by Ultra Labs.

**State: prototype.** Most parts were written and tested away from a real Windows PC. [docs/FEATURES.md](docs/FEATURES.md) (in Slovak) says for each feature whether somebody has confirmed it on one. The program is not signed, so Windows warns before the first start. Windows 11, and Windows 10 from build 19041. The texts are in Slovak and English.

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
| `web` | the website accessories.ultralabs.app (static, three.js, nginx in Docker) |
| `platforms/windows/island` | Ultra Island, a Dynamic Island for Windows 11 (Rust, prototype) |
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
| `platforms/windows/text` | Ultra Text, a text editor (Rust, Tauri 2) |
| `platforms/windows/shots` | Ultra Shots, screenshots (Rust, Tauri 2) |
| `platforms/windows/search` | Ultra Search, a search box in place of Start (Rust) |
| `platforms/windows/tasks` | Ultra Tasks, a task manager (Rust) |
| `platforms/windows/widgets` | widgets on the desktop (Rust) |
| `platforms/windows/drop` | uDrop, sends files to devices on the same network (Rust) |
| `platforms/windows/vpn` | a WireGuard client for the menus of the bar (Rust library) |
| `platforms/windows/dictate` | Slovak dictation without the internet (Rust) |
| `platforms/windows/saver` | words of the song that plays over the whole screen (Rust) |
| `platforms/windows/trash` | empties the Recycle Bin with several threads (Rust) |
| `platforms/windows/ui` | shared controls and the rules of the look |
| `docs/FEATURES.md` | what the app can do, in words for people; the source for marketing |
| `platforms/linux` | not started |
| `platforms/mac` | not started |

## Licence

[GPL-3.0-or-later](LICENSE), copyright 2026 Ultra Labs, with one additional permission under section 7: you may combine this program with the unchanged `wireguard.dll` of WireGuard LLC and pass on the result.

Not under this licence:

- `platforms/windows/vpn/wireguard/wireguard.dll`, under the [Prebuilt Binaries License](platforms/windows/vpn/wireguard/LICENSE.txt)
- the fonts in `settings/ui/font`, `optimize/font` and `saver/assets`, under the SIL Open Font License
- what came from others: [optimize](platforms/windows/optimize/THIRD-PARTY.md), [dictate](platforms/windows/dictate/THIRD-PARTY.md), [text](platforms/windows/text/THIRD-PARTY.md), [icons](platforms/windows/bar/assets/LUCIDE.txt), [digits and towns](platforms/windows/widgets/README.md), [Rust crates](platforms/windows/settings/CRATES.md)

The licence gives no right to the names Ultra Labs and Ultra Accessories or to Nova, the mascot, as marks. Give a changed version its own name.

WireGuard is a registered trademark of Jason A. Donenfeld. Windows is a trademark of Microsoft. This project belongs to neither.
