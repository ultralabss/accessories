# Ultra Search

One glass box in the middle of the screen, in place of Start and Windows search: programs, files, settings, sums, power and the web, and what Microsoft's Command Palette does. Round buttons beside the field turn the content into the Store, folders or the clipboard's history (Actions is only shown so far).

## Build

On Windows: `cargo build --release`

From Linux: install `gcc-mingw-w64-x86-64`, then
`rustup target add x86_64-pc-windows-gnu && cargo build --release --target x86_64-pc-windows-gnu`

The renderer, desktop capture, full screen rule and screenshot watcher are the island's files, the drawing helpers and the icon loader the bar's, the round buttons `../ui/controls.rs`, all included with `#[path]`.

## Program

The crate is a library: `ultra_search::main(args)`. The feature `standalone` (default) embeds the icon and manifest. `--shots <folder>` with the feature `shots` writes review pictures; it needs `dark.png` and `light.png`. A build with `shots` never turns the computer off, it only logs it.

The window has the class `UltraSearch`; `WM_CLOSE` on it quits the program. To open or close the box, send (not post) the registered message `UltraAccessories.Search` to it, after `AllowSetForegroundWindow` for its process. The answer is 1, or 0 while the search is switched off.

In `%APPDATA%\Ultra Accessories`: `search.log`, and `search.txt` with how often things were opened from here. What was typed is not kept. The clipboard's history is in `%LOCALAPPDATA%\Ultra Accessories\clipboard`, the text shortcuts in `shortcuts` beside it.

## Settings

In `island.cfg`, shared with the other parts, default first. After a change, broadcast `UltraAccessories.SettingsChanged`.

| Key | Values |
| --- | --- |
| `search` | `1`, `0` |
| `search_key` | `1`, `0` (the Windows key opens the search instead of Start) |
| `search_files` | `1`, `0` (keeps the names of the user's files in memory) |
| `search_web` | `1`, `0` (a last row that opens the web search in the browser) |
| `search_clip` | `1`, `0` (remembers what was copied, on the disk) |
| `files` | `1`, `0` (folders open in our own file manager, `--files <folder>`, or `--files --select <path>` to show one thing in its folder). Only in the common program |
| `search_look` | `mac`, `windows` (see below) |

`style` and `lang` are the island's.

## The Windows look

With `search_look=windows` the box stands above the dock like Start of Windows 11 and comes from below. Its height does not change. `start.rs` has its contents, `view.rs` draws both looks.

- First page: the 14 most used programs, then all of them in groups or by name. The choice is kept in `search-view.txt`. `groups.rs` sorts by words in names and ids; what it does not know goes to Other.
- Results: filters on top, the list on the left, details of the selected one with all that can be done on the right. A click on a row opens it; the arrow at its end or the right button only shows its details.
- Keys: Ctrl+Tab goes to the next filter, the right arrow at the end of the text goes to the details and the left one back.
- There are no web suggestions, because they would send every letter typed to a search engine.
- The place of the dock is that of its window `Ultra Dock Row`; if it is not there, the work area counts.

## What can be typed

| Text | Result |
| --- | --- |
| anything | programs, open windows, settings, tools, Terminal profiles, known remote computers, files, web |
| `> command` | runs it, also as administrator or in a console |
| `? words` | web only |
| `$ words` | settings only |
| `= sum` | sum only; also works without `=` |
| `< words` | open windows only |
| `HKCU\...`, `HKLM\...` | the registry, read only |
| `rdp name` | Remote Desktop |
| `čas`, `dátum`, `týždeň` | time, date, week, to copy |
| `restart 45`, `reštart o 2 h` | plans a restart, a day ahead at most |
| name of a text shortcut | pastes its text into the window that was in front |
| `skratky` | text shortcuts: new, change, delete |
| `služby`, `výkon`, `schránka`, `obchod`, `súbory` | the pages inside |

Left out from Command Palette: extensions of others, its dock, switches of PowerToys modules, own bookmarks.

## Keys

The Windows key opens and closes it, Esc clears, goes to the first page and then closes. Ctrl+1, 2 and 4 are the buttons beside the field. Backspace in an empty field goes back. Delete takes a copied thing out of the history, Ctrl+S makes a text shortcut of it. Shift+Enter begins a new line in a shortcut's text. Arrows, Tab, Page Up and Page Down select, Enter opens. Ctrl+Enter, the right mouse button or the small button in the row run a program as administrator or show a file in its folder. Ctrl+Esc still opens Start, Win+S the search of Windows.

## How it works

- `key.rs` has no hook. Raw input tells that the Windows key went down, and a key without a meaning pressed meanwhile keeps Start closed. Shortcuts with the Windows key work as before, and when this program is not running, Start opens. It stays out of the way while a program fills the screen (then `fullscreen.rs` decides), and is not told about the key while a program running as administrator is in front, so there Start opens.
- `programs.rs` reads `shell:AppsFolder`, Start's own list. The first page orders it by the counts Windows keeps (`UserAssist`) and by use from here.
- `files.rs` reads the names on built-in disks into memory, at most 400 000, at background priority. At an opening more than 20 seconds later it asks each folder for its time of change and reads only those that differ. Windows' own index is not used, so the service `WSearch` may be off. Hidden folders, those of Windows and programs, `AppData`, `node_modules` and cloud folders not on the disk are left out. Contents are not searched.
- `clips.rs` remembers everything that is copied, without a limit, also after a restart. What a program marks as not for history (`ExcludeClipboardContentFromMonitorProcessing`, `CanIncludeInClipboardHistory` = 0, `Clipboard Viewer Ignore`), as password managers do, is not taken. A password copied from elsewhere without such a mark is remembered; Delete or the bin in its row removes it. Enter puts a thing back and presses Ctrl+V in the window that was in front.
- `vault.rs` keeps that history in `%LOCALAPPDATA%\Ultra Accessories\clipboard`, encrypted with AES-256-GCM under a key that Windows locks for the account (DPAPI). Programs of the same account could still read it, as with every such store. Things up to 4 kB lie in `history`, larger ones in compressed files of their own that are read only when needed, pictures with a small preview. A removed thing is overwritten or its file deleted; Clear all deletes the key too. If Windows no longer unlocks the key, the old folder is set aside as `clipboard.unreadable` and a new history begins. One thing may have 256 MB, and large ones stay only in memory while the disk has less than 1 GB left. With `search_clip=0` nothing is remembered or shown, but what is stored stays.
- `power.rs` is the menu of the power button: sleep, restart, shut down. Restart held for a second, its arrow, the right button or the left arrow key opens the times. Nothing here asks twice, because it takes two clicks already. Signing out, hibernation and the firmware are found by typing.
- `plan.rs` keeps a planned restart. This program holds the time and then runs `shutdown /r /t 0`, without force, so a program with unsaved work can still stop it. The plan is in `power-plan.txt`, so that a new version of us takes it over. It is dropped when Windows is shut down before, or when the time was slept through by more than a minute.
- The registered message `UltraAccessories.Leave` connects it with the island. To the window `UltraIslandInput`: WPARAM is the seconds left, 0 for no plan, LPARAM 1 for a restart. To the window `UltraSearch`: WPARAM 0 asks for the state, 1 cancels, 2 adds five minutes; each is answered.
- `snips.rs` has the text shortcuts. They work only from the box: no keyboard is watched elsewhere, because of anti-cheats. The text is put on the clipboard with the mark that keeps it out of histories, then Ctrl+V is pressed; it replaces what was on the clipboard. `{dátum}`/`{date}` and `{čas}`/`{time}` become the present ones. A text has at most 5000 characters. The file is `%LOCALAPPDATA%\Ultra Accessories\shortcuts\list`, encrypted like the history but under a key of its own, so Clear all leaves it. If Windows no longer unlocks it, the folder is set aside as `shortcuts.unreadable-<time>`. An uninstaller has to delete these folders.
- `tools.rs` has the rest: windows, services (changing one asks for an administrator), `winget`, Terminal profiles, registry, load. `pages.rs` turns them into contents.
- `view.rs`: `Morph` leads from one content to the next. What is in both glides to its new place, the rest fades.
- Nothing is sent anywhere, except when the web row is opened, and what is typed on the Store page, which `winget` looks up in Microsoft's catalogue.

## Not yet tried on real Windows

Tried under Wine: both looks, the Windows key, the search button of the bar, typing, selection, opening and closing, the pages, copying and pasting back. Start's list, icons, glass, starting programs, settings pages, `winget`, services, power and taking the keyboard from other programs need a real Windows 11, and so do games with an anti-cheat, the user's picture, previews of photos and the place above the dock.
