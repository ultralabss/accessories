# Ultra Accessories for Windows

`UltraAccessories.exe`: the whole app in one file, and the settings window (Rust, Tauri 2). The island and the bar are
libraries from the neighbouring folders. Each part runs as its own process of the same exe:

| Argument | Runs |
| --- | --- |
| none | everything: the bar and the island |
| `--island` | Dynamic Island |
| `--bar` | dock and top bar; `--bar --restore` brings the Windows taskbar back by hand |
| `--search` | the search box that opens with the Windows key |
| `--switch` | Alt+Tab with one icon for each program, see `../switch` |
| `--desktop` | positions and order of the desktop icons; `--desktop --restore` puts back the layout of Windows by hand |
| `--frames` | corners and buttons of other programs' windows; `--frames --restore` resets them by hand |
| `--files [where]` | the file manager, only while a window of it is open, see `../files` |
| `--view <path>` | a picture or video, only while a window of it is open, see `../viewer` |
| `--text [paths]` | the text editor, one process and window for all files, see `../text` |
| `--helpers` | small fixes of how Windows behaves; `--helpers --restore` gives back by hand what they changed, see `../helpers` |
| `--archive` | opens or makes one archive for the file manager or the helpers; the job comes on its input, see `../archive` |
| `--shot [area, window, screen or text]` | takes a picture of the screen; `--shot --edit <path>` marks one up, `--pin <path>` keeps it over other windows, see `../shots` |
| `--empty-bin` | asks, then empties the Recycle Bin of the user and shows the progress, see `../trash` |
| `--saver` | words of the song over the whole screen; ends where it is off, `--saver --now` shows it at once, see `../saver` |
| `--dictate` | typing by voice; ends where it is off, see `../dictate` |
| `--drop [files]` | sends files to devices nearby; `--drop --background` waits hidden for others and ends where it is off, see `../drop` |
| `--lock` | keeps chosen programs locked, ends at once where none is; `--lock --ask confirm`, `pin` or `hello` asks one question for the settings, see `../lock` |
| `--update --background`, `--now` or `--install` | looks for new versions once a day, once, or installs the one that is here, see "Updates" |
| `--uninstall` | asks in the settings; `--uninstall --now` with `--undo`, `--all`, `--quiet` does it, see "Uninstalling" |
| `--updated`, `--resume` | everything, started by an installation; opens About |
| `--settings [page]` | the settings window, only while it is open; `page` is a page of `ui/app.js` or `ui/system.js` such as `sys_sound`, or an address of Windows such as `ms-settings:sound` |
| `--setup` | the first setup, see below |
| `--autostart` | everything, as Windows starts it at sign-in |
| `--optimize …` | started by the settings window with administrator rights for one change, see `../optimize` |

The major version is the number of the folder a build is given out in (`v2`).

## Build

Windows: `cargo build --release`

Linux: install `gcc-mingw-w64-x86-64`, then
`rustup target add x86_64-pc-windows-gnu && cargo build --release --target x86_64-pc-windows-gnu`.
This build carries `WebView2Loader.dll` inside and unpacks it to `%LOCALAPPDATA%\Ultra Accessories` when settings open
(`src/webview2.rs`), so no file is needed beside the exe.

The look is that of the file manager, written down in `../ui/DESIGN.md`. The light in the
glass is our own (off with `win_glass=0` where Windows does not blur); `?glass` shows the page as where Windows blurs.

To work on the page, open `ui/index.html` in a browser; it then runs on sample data.

The font is Inter (`ui/font`, SIL Open Font License). Apple's San Francisco may not be shipped in Windows apps.

## First setup

Until it is finished no part runs: started without an argument, the program opens the setup (`ui/setup.html`) instead.
A new user is one whose folder `%APPDATA%\Ultra Accessories` is missing or empty and who has no key `setup`, so nothing
may write there before. Whoever has anything there used the program before and never sees it, unless opened from the
page General. Closed halfway, it goes on at the same step the next time.

The page changes the same keys as the settings window, at once. `finish_setup` then writes `setup=done`, sets the start
with Windows and starts everything. A new part that is on by default belongs into its steps (`ui/setup.js`), and what both
windows need into `ui/kit.js`.

The account needs a server that does not exist yet: until `account_ready` in the state is true the setup shows no
signing in. Of updates it only stores `updates`.

## Updates

`src/update.rs` asks and downloads, `src/install.rs` changes the program, `ui/update.js` shows both on the page About. How
a version gets out is in `../../../docs/RELEASE.md`.

- The newest release on GitHub has a file `update.txt`: a signature (Ed25519) and below it the version, address, size,
  SHA-256 and what is new. A build trusts only the keys in `update.keys`; without any it does not ask at all. Older
  versions are refused, also signed ones.
- With `updates=1` a process waits in the background, asks two minutes after the start and then once a day, downloads, and
  says it in the island. It installs nothing by itself. No account and nothing about the user or the computer is sent.
- Installing checks the file again, then asks all parts to close, as Quit does. Nothing is ended by force: while Files or
  uDrop still copy, or a window does not close, it gives up and everything comes back.
- The new exe takes the place of the old one, so shortcuts and the start with Windows still fit. In a folder named after
  the version (`v52`) it goes to the next one beside it (`v53`) and the old one stays.
- If the new version crashes in its first twelve seconds, the old one returns and that version is not offered again.
- Settings are in `%APPDATA%` and are not touched; with `setup=done` the first setup does not open.
- What is downloaded and `state.json` lie in `%LOCALAPPDATA%\Ultra Accessories\update`.

A debug build takes a public key from `ULTRA_UPDATE_KEY` and the files from the folder `ULTRA_UPDATE_FROM` instead of
GitHub. With it `tests/install.mjs` installs an update, lets a version crash and uninstalls on the real Windows of GitHub
Actions. The download from GitHub was not tried yet.

## Uninstalling

The program is one file without an installer, so it takes itself out of Windows (`src/uninstall.rs`). Every start enters it
among the installed apps of Windows; from there, and from the end of the page About (`ui/uninstall.js`), it is asked first.

- All parts close as for an update and put Windows back; nothing is ended by force. If one does not close, or the user
  refuses the administrator rights the VPN service needs to go, everything comes back and nothing is removed.
- It then runs `--restore` of the bar, desktop, frames and helpers once more, for what a crash may have left, and gives
  back microphones muted from the island, the types of files, the start with Windows and our keys in the registry.
- Changes of the optimization are undone unless switched off; what cannot be undone keeps its notes, so a later
  installation can still do it. Apps that were removed and folders moved out of OneDrive stay as they are.
- Settings and data stay unless the user chooses to delete them. Downloads, caches and `lock.dat` always go.
- A part that changes something in Windows or keeps something outside `Ultra Accessories` in `%APPDATA%` and
  `%LOCALAPPDATA%` has to be added there.

The step Discord only chooses what is shown. During the first setup the island does not run, so Discord cannot be asked
yet; the page says so and keeps the Application ID for later. Opened again with the island running, it connects at once.

## Nova, the mascot

`nova(mood, head)` in `ui/nova.js` returns her as an inline SVG: moods `hello`, `wait`, `cheer`, `shy`, `lost`; `head` for the
head and paws alone. The drawing is the object `NOVA`, one entry per part; a new drawing keeps those names and the size
1536 x 1536, and `ui/nova.css` moves the parts around the pivots set there. She is in the setup, at the end of About, under
an empty search and, through `visits`, at free places on the edges of the window.

## Windows 10

The same program runs on Windows 10 from build 19041 (version 2004); older ones lack `SetInterfaceDnsSettings`, which the
VPN imports, and do not start it. What asks for the version of Windows:

- the blurred backdrop of our windows needs Windows 11 22H2; without it they are plain;
- ordinary windows stay square, because only Windows 11 rounds them on request (`probe::rounds`). Maximized and snapped
  ones get our corners in both;
- the layouts bar (`snapbar::exists`) and the tabs of File Explorer (`built::tabs`) are left alone where there are none;
- optimization switches have a `min_build`;
- settings and files need the WebView2 runtime, which a few computers with Windows 10 lack. `os::webview` then offers
  Microsoft's page. The other parts do not need it.

Not yet tried on a real Windows 10.

## Settings of Windows

The switch at the top of the sidebar chooses between the pages of Windows and ours. Those of Windows are in `ui/system.js`
with `group: "windows"`; what they read and change is in `../system`. They never write to `island.cfg`.

## Shared settings

File: `%APPDATA%\Ultra Accessories\island.cfg`, UTF-8, one `key=value` per line. Each part changes only its own keys,
keeps lines it does not know, and replaces the file with a rename. After a write it broadcasts the registered window
message `UltraAccessories.SettingsChanged`; the others then reread the file.

| Key | Values, default first |
| --- | --- |
| `style` | `glass`, `solid` |
| `placement` | `floating`, `attached` (to the top edge of the monitor) |
| `visibility` | `always`, `edge` (hidden until the mouse reaches the top edge) |
| `lang` | `auto`, `sk`, `en` |
| `music`, `volume`, `power`, `headset`, `mic`, `sharing` | `1`, `0`: what the island shows |
| `opens` | `active` (what is going on: call, then music), `overview`: the page the island opens with |
| `steps` | `icons`, `bubbles`: how the island's other pages are reached |
| `lyrics`, `call` | `1`, `0`: lyrics on the music page (from lrclib.net), the call from Discord |
| `island_notify`, `discord_notify` | `1`, `0`: notifications of Windows in the island; those from Discord, only with the first |
| `discord_app` | empty, or the number of the app the user made at Discord (17 to 20 digits). How the connection goes is in `discord.txt`, line `state`; the registered message `UltraAccessories.Discord` to `UltraIslandInput` connects (WPARAM 1) or ends it (2) |
| `sounds` | `glass`, `soft`, `off`; the island plays a sample when it changes |
| `hover` | `1`, `0` (opens only with a click); no effect with `visibility=edge` |
| `fullscreen_hide` | `1`, `0`: the island, dock and bar hide while a program fills the screen |
| `shelf_hotkey` | `Win+Shift+Z`; `Win`, `Ctrl`, `Alt`, `Shift` plus a letter, digit or F1 to F24; empty is off |
| `alarms` | empty; up to four times such as `07:00,08:30` |
| `dock`, `bar` | `1`, `0`: the dock and the top bar |
| `dock_pos` | `bottom`, `left`, `right` |
| `dock_size` | `48`; icon size, 28 to 80 |
| `dock_zoom` | `1`, `0`: icons grow under the mouse |
| `dock_curve` | `0`, `1`: with `dock_zoom` the edge of the dock curves around the magnified icon |
| `dock_preview` | `1`, `0`: window preview on a longer hover with the name below it; otherwise the name is a plain label |
| `dock_desktop` | `1`, `0`: a click on the empty desktop or beside the dock shows the desktop |
| `bar_place` | `corner` (top right), `island` (bubble next to the island), `dock` (bubble beside the dock) |
| `bar_date` | `ddd dd MM`; Windows date format |
| `bar_tray` | `open`, `closed`; set by the bar itself |
| `weather` | `1`, `0` |
| `weather_place` | empty (Windows location) or `latitude,longitude`; not in the window |
| `taskbar` | `hide`, `keep`: the Windows taskbar while the app runs |
| `block` | `1`, `0`: keep dragged windows off the top bar; one held at the top is maximized, without the layout bar of Windows |
| `block_top` | `1`, `0`: the strip at the top stays free, or windows reach the edge behind the island; without the key `0` with `dock_look=full`, else `1` |
| `control_center` | `own`, `windows`: what opens for quick settings, also on Win+A |
| `tray_menus` | `1`, `0`: menus of tray icons in our glass |
| `win_mac` | `1`, `0`: switches the next three on or off together, they keep their values; only buttons that were `off` become `left` when the settings turn it on |
| `win_round` | `1`, `0`: rounded corners, also when maximized |
| `win_buttons` | `left`, `right`, `off`: Mac-style buttons |
| `win_shift` | `1`, `0`: a few icons at the left of a program's own title bar move aside for the buttons, only with `win_buttons=left` |
| `win_strip` | `1`, `0`: a title bar of ours above windows with tabs or a menu on the left, only with `win_buttons=left` |
| `win_grow` | `1`, `0`: own animation of the yellow and green buttons |
| `search` | `1`, `0`: the search box |
| `files` | `1`, `0`: the dock, bar and search open folders in our file manager (`--files <folder>`), or in Explorer |
| `tasks` | `1`, `0`: the dock opens our Task Manager (`--tasks`), or the one of Windows |
| `viewer` | `1`, `0`: pictures and videos open in our viewer (`--view <path>`) from the file manager, dock, search and island. Whoever changes it calls `ultra_viewer::defaults::enter` or `leave(false)`, as `set` does |
| `text` | `1`, `0`: texts open in our editor (`--text <path>`) from the file manager, dock, search and island. Whoever changes it calls `ultra_text::defaults::enter` or `leave(false)`, as `set` does |
| `shot` | `1`, `0`: our screenshots by the shortcut and the tile, or the tool of Windows |
| `shot_win` | `1`, `0`: Win+Shift+S opens ours; the helpers take it from Windows, see `../helpers` |
| `shot_hotkey` | `Win+Shift+A`, empty (none) or a shortcut as in `shelf_hotkey` |
| `shot_print` | `0`, `1`: Print Screen starts it too; the helpers take it from Windows and give it back |
| `shot_save` | `1`, `0`: into the folder Screenshots, or only the clipboard and a day in our own folder |
| `shot_after` | `island`, `editor`, `none`: where the finished picture shows up |
| `video_sound`, `video_mic` | `1`, `0`: a video hears the computer (on at first), the microphone (off at first); the bubble under the island writes them too |
| `video_fps` | `60`, `30`: pictures of a video in a second |
| `search_look` | `mac`, `windows` |
| `dock_look` | `floating`, `full`: full width at the edge |
| `dock_badges` | `1`, `0`: what is new in a program, on its icon in the dock |
| `dock_bin`, `dock_downloads` | `1`, `0`: the bin and the newest download in the dock |
| `tray_icons` | `row`, `menu`: icons of other programs in the bar, or in a menu behind the up arrow |
| `control_look` | `mac`, `windows`; for the own control center |
| `app_menu` | `1`, `0`: Windows logo and the program's menu at the top left |
| `win_glass` | `1`, `0`: glass for File Explorer, Settings and the like; works without `win_mac` |
| `tree_scroll` | `1`, `0`: the folder tree scrolls sideways |
| `win_open` | `normal`, `any`: programs do not open maximized |
| `search_key` | `1`, `0`: the Windows key opens it instead of Start |
| `search_files` | `1`, `0` |
| `search_clip` | `1`, `0`: clipboard history in the search |
| `search_web` | `1`, `0`: a last row that opens the web search |
| `switch` | `1`, `0`: our Alt+Tab, or that of Windows |
| `switch_look` | `icons`, `previews`, `wheel` (a cylinder that turns, as large as the screen): what our Alt+Tab shows for each program |
| `switch_windows` | `1`, `0`: Alt with the key above Tab goes through the windows of one program |
| `desktop_menu` | `1`, `0`: the menu of the desktop in our glass |
| `desktop` | `1`, `0`: our desktop icons and `Sort By` in the menu of the desktop |
| `desktop_sort` | empty (as Windows has them), `none`, `grid`, `name`, `kind`, `opened`, `added`, `modified`, `created`, `size`, `tags`, `az`, `za` |
| `drop` | absent (never used, off), `1`, `0`: devices nearby see this computer and can ask to send files. After setting `1` start `--drop --background`; `0` ends it |
| `reopen` | `1`, `0`: what was open is noted and offered after the next sign-in |
| `win_return` | `1`, `0`: windows go back to their places when the same monitors are there again |
| `focus_keep` | `0`, `1`: no other window takes the keyboard while the user types |
| `unzip` | `0`, `1`: archives are taken out as soon as they are downloaded |
| `unzip_bin` | `0`, `1`: and then go to the bin; only with `unzip` |
| `sound_keep`, `mic_keep` | `0`, `1`: sound and the microphone stay on their device when another one is connected |
| `mic_hotkey` | empty (none) or a shortcut as in `shelf_hotkey`: mutes the microphone everywhere |
| `keys_app` | `0`, `1`: every program remembers its keyboard layout |
| `keys_fixed` | `0`, `1`: Alt + Shift and Ctrl + Shift do not change the layout |
| `keys_clean` | `0`, `1`: layouts missing in Windows' list are removed |
| `mode_hotkey` | empty (none) or a shortcut as in `shelf_hotkey`: turns the last mode on or the present one off. The modes are in `modes.json`, see `../helpers` |
| `corner_tl`, `corner_tr`, `corner_bl`, `corner_br` | `none`, `desktop`, `windows`, `search`, `lock`, `off` (the screen) |
| `saver` | `0`, `1`: words of the song over the whole screen while nobody is here. After setting `1` start `--saver`; `0` ends it |
| `saver_after` | `3`, minutes without the user, 1 to 60 |
| `saver_awake` | `0`, `1`: while it is shown and the computer is plugged in, Windows leaves the screen on |
| `dictate` | `0`, `1`: typing by voice. After setting `1` start `--dictate`, which downloads the model; `0` ends it |
| `dictate_key` | `Win+Shift+D`, empty (none) or a shortcut as in `shelf_hotkey` |
| `widgets` | `1`, `0`: widgets on the desktop. After setting `1` start `--widgets`; `0` ends it. Which there are is in `widgets.json` |
| `settings_theme` | `auto`, `light`, `dark`: this window only |
| `accent` | `windows` (the Windows accent color), `blue`, `purple`, `pink`, `red`, `orange`, `yellow`, `green`, `gray`: what is switched on in all parts |
| `island` | `1`, `0`: Dynamic Island starts with the others |
| `updates` | `1`, `0`: new versions are looked for and downloaded, see "Updates" |
| `mascot` | `1`, `0`: Nova peeks into the settings window now and then |
| `setup` | the step the first setup has reached, `done` when it is finished; see below |

The island is found by its window class `UltraIslandInput`; `WM_CLOSE` quits it.

## Live examples

A page whose settings change something visible shows it at once in a box above its rows, on a made-up desktop. The parts of that desktop are in `ui/setup-stage.js` and `ui/stage.css` (shared with the first setup), the boxes in `ui/live.js`: one line in `LIVE` per page, with the drawing and whether it moves by itself. A new page of that kind gets its line there. Selectors in `stage.css` live in `@scope (.scene)` and see only the scene; it is written `:scope` there.

Without an account the user is a blob (`ui/blob.js`); the seed is kept in the window's own storage under `blob`, and the pencil on the account page picks another one.
