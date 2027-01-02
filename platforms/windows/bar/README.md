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
| `--guard <pid>` | waits for that process, brings the taskbar back if it crashes or hangs, and starts it again, at most three times in ten minutes |
| `--menu <pid>` | the app menu at the top left; the bar with that process ID starts it, and it ends with the bar |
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
| `dock_curve` | `0`, `1` (with `dock_zoom`: the edge of the dock curves around that icon, a second piece of glass that melts into it, `dock::bulge`) |
| `dock_preview` | `1`, `0` (windows of the program after a longer hover, with the name below; the last pictures are kept, so a second look needs no loading; resting on one shows that window in its place with the rest out of focus; after a click neither name nor preview comes until the pointer has been on another icon or away from the dock) |
| `dock_desktop` | `1`, `0` (a click on the empty desktop or in the dock's strip beside it sends all windows away, another click there or on the dock, Esc, or going to any program brings all windows back, that program on top) |
| `dock_look` | `floating`, `full` (as wide as the screen and without a gap, like the taskbar; the bar with `bar_place=dock` lies in its glass at the end, the last pixels in the corner show the desktop) |
| `dock_bin` | `1`, `0` (the bin; its icon says whether something is in it; also "Show Bin" in the right-click menu) |
| `dock_downloads` | `1`, `0` (the newest download beside the bin; a click spreads the last ones out along a curve, with a dock on the left or right in a menu; also "Show Downloads" in the right-click menu) |
| `dock_badges` | `1`, `0` (what is new in a program, on its icon: number, the program's own picture, or a dot; see `badge.rs` below) |
| `bar` | `1`, `0` |
| `bar_place` | `corner`, `island` (bubble beside it), `dock` (directly beside the dock; needs the dock) |
| `control_center` | `own`, `windows` (what opens in place of Windows' quick settings, also with Win+A) |
| `control_look` | `mac`, `windows` (how our own control centre is laid out; `windows` also shows what plays) |
| `app_menu` | `1`, `0` (the logo of Windows, the program in front and its menus at the top left; needs the bar) |
| `files` | `1`, `0` (folders open in our own file manager, `../files`, which takes the place of the Explorer in the dock; the bin and Windows' own windows stay with the Explorer, which then has an icon of its own while they are open) |
| `tasks` | `1`, `0` ("Task Manager" in the dock's right-click menu and in the control center opens our own, `--tasks` of the single exe; with `0` or without the key it is Windows' own) |
| `bar_date` | `ddd dd MM` |
| `bar_tray` | `open`, `closed` |
| `tray_icons` | `row`, `menu` (behind the arrow, like in Windows; `bar_tray` then means nothing) |
| `tray_menus` | `1`, `0` (menus of tray icons in our look, where they can be read) |
| `desktop_menu` | `1`, `0` (the desktop's right-click menu in our look; needs `Sort By` in it, see `../desktop`, and `classicmenu` of `../optimize`) |
| `weather` | `1`, `0` |
| `weather_place` | empty for the location from Windows, or `lat,lon` |
| `taskbar` | `hide`, `keep` |
| `block` | `1`, `0` (a strip as deep as the island stays free at the top wherever the bar is; windows cannot be dragged into it. New and maximized ones end above the dock, by hand they can be moved under it. When the dock comes to another edge, windows it would cover become smaller beside it). Holding a dragged window at the top maximizes it, and the bar of layouts Windows shows there is switched off while we run. Explorer reads that only at its start, so it stays off over a restart of the PC where we start with Windows, and until then the bar is moved off the screen as it comes up. During a drag Windows' own arranging is off as well (`snapbar.rs`), so left and right halves come from us; Win+arrows keep working |
| `block_top` | `1`, `0` (whether the strip at the top stays free; with `0` windows go up to the edge, behind the island and everything else in that row. Without the key: `0` with `dock_look=full`, else `1`. With the bar at the top right, `bar_place=corner`, it is always free, whatever the key says) |

`style`, `placement`, `lang` and `fullscreen_hide` are the island's.

## How it works

- `taskbar.rs` hides the taskbar and notes its original state in `taskbar.restore` first. When Explorer shows it again by itself (Start over a program in full screen), a thread of its own hides it at once (`guard_hidden`). Its style is not changed; versions 53 and 54 made it see-through, which was taken back as a possible cause of trouble in a game (not proven). Quitting, the guard or the next start restore it from there.
- The main thread is not to wait for another program: calls to Explorer go through `aside.rs`, the volume through `sound.rs`, programs start on threads of their own. `watch.rs` writes to `bar.log` when that thread stands still for 3 seconds and at which step, when the program is busy, and when its threads pile up. After a crash or a hang the log stays as `bar.crash.log`. The glass is drawn anew at once only for changes right behind it; what changes further away waits up to 400 ms (`Surface::take_near`). Every graphics device is made without the driver's own helper threads (`create_device`), which are meant for games.
- `tray.rs` puts a hidden window with the taskbar's class above the real one, reads the icons programs send, and passes every message on. Method from the MIT crate `systray-util`.
- `badge.rs` finds out what is new, in this order: the picture a program puts on its taskbar button (`ITaskbarList3::SetOverlayIcon`; sent to the window named by the property `TaskbandHWND` of the taskbar, which our look-alike has as well while the taskbar is hidden, and passed on to the real one), with the number from its description; a number in the title of known messengers; notifications in Windows' notification centre that came since the program was last in front (read every 4 s, not during full screen); a flashing window. A program that looked up the taskbar before we started keeps talking to Explorer until it starts again. Message numbers from ManagedShell (Apache-2.0).
- `block.rs` reserves the strips with `SHAppBarMessage` and limits the pointer while a window is dragged. Nothing is injected into other programs. The pointer cannot reach the top edge then, so `edges.rs` does the maximizing. The top strip is 44 dips high floating and 36 attached, so that the bar is centred on the island.
- Windows of programs with administrator rights (Task Manager) refuse `ShowWindowAsync` from us, but take the commands of their own window menu: `apps::show` tries both. A window that is still there 400 ms after a click beside the dock is asked once more and named in `bar.log`.
- `unread.txt` in the data folder notes the badges for the widget of unread messages: number (0 without one), name and what opens the program, divided by tabs; a single `-` while badges are off. Written only when something changes, and not on the thread that draws.
- `src/lend.rs` lends the place of the dock to the gallery of widgets. Registered message `UltraAccessories.DockGallery` to `UltraBarInput`: 0 asks for the rectangle of the glass (four times 16 bits; 0 while the dock moves, hides or is not there), 1 for its corner, edge and brightness, 2 for its window; then with the gallery's window in LPARAM 3 takes the place, 4 tells that it is on its way back, 5 that it has arrived. When the windows are called back from the desktop we send the gallery 6, and they fly once it has arrived, after 300 ms at the latest. The dock takes its place back by itself when that window is gone.
- `src/steam.rs` is the menu of Steam's icon. Steam draws its own with a browser in another process, so ours is made of what Steam notes on the disk (`appmanifest_*.acf`, `libraryfolders.vdf`, `librarycache`) and does everything with `steam://` links. Either button brings it, Steam does not hear of the click; a double click opens Steam. Games are the last five played of those installed.
- Icons of one program with the same picture become one (`tray::merge`): the first one takes the clicks, the others are the last entries of its menu, each standing for a left click on that icon. Programs that only run others (Java, Python) are left out, and so is all of this without `tray_menus`.
- `stack.rs` watches the downloads and the bin of the system drive through change notifications,
  the bins of other drives every 20 seconds. It only lists names (`$I…` in the user's own folder of
  `$Recycle.Bin`), nothing is opened. The pictures come from the shell on the thread of the icons.
- The downloads (`fan.rs`) have a window of their own, whose graphics are made when the pointer
  first comes near. Newest means last arrived (creation time); unfinished downloads are left out.
- Icons of the bin come from the registry, where a user's own icons for it are noted.
- What plays is asked for only with `control_look=windows` (`../island/src/media.rs`).
- The overflow icons left of the island stop at the property `UltraAccessories.AppMenu` of the
  window `UltraAppMenu` (right end in pixels).
- The bin's own menu starts `--empty-bin` of the single exe (`../trash`), which asks before it deletes.
- When the dock changes its edge, every window moves out of its way (`block::make_room`), also those behind others; the bar stays where it is unless its own place changes.
- New windows end above (beside) the dock, moved once after they appear; pulled under it later they stay. Maximized ones do so through the work area; one in front that covers the dock all the same is looked for once a second and made smaller. When Explorer forgets our strips they are registered again, `bar.log` says so (`block::keep_off`, `check_strips`).
- `SHAppBarMessage` goes to the first window of the class `Shell_TrayWnd`, which is our look-alike, and strips asked for through it did not take (seen in a user's `bar.log`: "asked again" over and over). `tray::directly` puts the look-alike below Windows' taskbar for the length of such a call. `bar.log` says "our strips are free again" once they hold.
- `src/keys.rs` lists the keyboard layouts for the menu of the language and switches: the window in front is asked directly, then `ITfInputProcessorProfileMgr` for the whole session. Windows' own switcher (Win+Space) is not used.
- `src/shade.rs`: the upper 70 % of the brightness slider are the monitor's own range, below that a black click-through window takes over, left out of screen captures and never remembered. Esc (raw input, no hook) leads back to 60 %. Off for exclusive full screen and Riot games.
- `../island/src/fullscreen.rs` hides everything while a program fills the screen (`fullscreen_hide`). The Windows key minimizes that program; Alt and a free pointer at the place of the dock or the bar show it over the program until the pointer leaves. While a program is in full screen the desktop is not captured and the glass is plain, so nothing is read back from a busy graphics card; `bar.log` then notes the frame times. Alt is not seen while a program running as administrator is in front, and it does nothing in exclusive full screen, where no other window is visible: Windows says so, and the bar also checks that its picture reaches the screen before it takes the mouse.
- The way into full screen and back: `Follow` in `fullscreen.rs` listens (out of context) to changes of the front window and to its moves and sizes, so the bar and the island react at once and not at the next check. Programs with an anti-cheat, and those whose path cannot be read, are not listened to but looked at once a second. When full screen ends, the glass begins to capture the desktop only after 250 ms of calm (`CALM`), so that nothing is set up on the graphics card while the program still changes its size.
- While Start or search is in front (also after the Windows key has ended a full screen), or a minimized window still is, the dock's input window drops `WS_EX_NOACTIVATE` for the click on an icon (`take_front`): Windows does not let a program come to the front over an open Start just because it is asked to, only after a real click on a window. If Windows refuses all the same, `bar.log` says "Windows keeps ... in front of ..." and `SwitchToThisWindow` is tried.
- `../island/src/slide.rs` moves the finished picture in and out over a full screen program with DirectComposition, so nothing is drawn meanwhile. The window comes out unseen as soon as Alt is held with a free pointer, because Windows needs a moment to compose a game with other windows. `bar.log` notes how evenly Windows composed the screen (`slide:`) and how many of our pictures reached it (`over full screen:`).
- `traymenu.rs` stands in for the menus of tray icons: it reads the program's own menu from outside, closes it and shows ours. Home-made menus, also those that are only lists or buttons, are read through UI Automation, out of sight. Only the latest click counts: one that is overtaken is given up and its late menu closed. A choice opens the original once more, out of sight, and makes the same choice there; a submenu of a home-made menu (marked with dots) comes in the program's own look. Where a menu cannot be read, the bar shows a short one with "Open" and "The program's own menu". That is always so for programs with administrator rights, such as WireGuard, because Windows keeps a program without them out. Games are never asked through UI Automation, and the Valorant anticheat is left alone completely. A choice in a menu that has changed since it was shown goes to the entry of the same name, or the menu is shown again. Menus may also come from a process the program has started from its own folder (`family`). `bar.log` says for each menu why it was not read.
- `deskmenu.rs` reads the menu of the desktop from outside when Windows reports it and keeps it open out of sight; `deskpop.rs` shows it. Submenus are opened and read there only when the pointer comes to their row. An open menu of Windows takes the mouse of the whole screen, so `deskpop.rs` looks for the pointer itself while ours is open. A click closes the hidden menu; for the choice the desktop is asked for it again (`WM_CONTEXTMENU`) and the row is compared by its text. The arrow keys work, as ours follows the mark. The second monitor gets plain glass, because only one is captured. A menu too long for our window, or one that cannot be read, stays with Windows. In Wine with the feature `shots`, `ULTRA_TEST_SHELL=FakeShell` brings a stand-in for the desktop.
- A left click is passed on at once. If it brings an ordinary menu, or a home-made one that calls itself a menu, ours takes its place as well; everything else the click opens stays untouched. A home-made menu that was read but will not close waits beyond the edge of the screen for the choice.
- A submenu with at most 8 short entries (`Item::small`) opens beside the menu while the pointer is on its row, in a second bubble (`Win::Side`, `Pop::open_beside`); a larger one takes the place of the menu after a click.
- The island stands in for the microphone's icon and for Discord's during a call. It sets the property `UltraAccessories.Microphone` on its window `UltraIslandInput` (1 the microphone is shown there, 2 a call in Discord as well, added up) and sends the bar's `UltraBarInput` window the registered message of the same name; the bar also looks by itself now and then, so the icons come back if the island ends. The message `UltraAccessories.TrayMenu` with a process ID opens the menu of that program's tray icon at the pointer.
- The message `UltraAccessories.BarPanel` opens the panel of the clock (WPARAM 0) or of the weather (1); the widgets send it.
- Tray icons go in and come out one after another as the glass reaches them (`bar::folding`).
- At the top the glass ends beside the island. Icons without room go on in a second bubble on its other side (`bar::split`), and both follow the island's size.
- The search button and the dock's Start button send the message `UltraAccessories.Search` to a window of the class `UltraSearch`; without one, or if it answers 0, Windows gets Win+S or the Windows key.
- `pop.rs` draws all bubbles and panels with the shared controls in `../ui` (see its README). The control center is loose pieces of glass over a blur and flows into the one box of a submenu. An icon switches, the rest of its tile opens the submenu; the sound tile and the volume icon in the bar open the sound devices.
- `brightness.rs` sets the primary monitor over DDC/CI, or a laptop's own screen through `\\.\LCD`; the slider is missing where neither works. `wlan.rs` lists networks and connects to those Windows knows; it is asked only while the list is open, because Windows 11 ties it to the location permission.
- `peek.rs` has windows paint themselves (`PrintWindow`) when the pointer reaches their icon, on its own thread. 24 pictures at most, dropped with their window. Full screen windows and Riot games are left out. Until the live preview is there, the picture sharpens out of a blur.
- The accent colour comes from Windows (`status.rs`), a lighter shade of it if it is very dark.
- `output.rs` lists the sound devices and switches between them with `IPolicyConfig`, which is not documented. Just before, it posts `UltraAccessories.SoundChosen` to the window `UltraHelpers`, so that our guard of the sound device takes it as the person's choice.
- `mixer.rs` is the list of programs on the sound page: volume and silence through the sessions of Windows' own volume mixer (all sessions of a program on all devices as one), and the device a program plays on through `AudioPolicyConfig`, which is not documented (method known from EarTrumpet, MIT). Where that interface is missing, the arrow opens the page of Windows' settings. It works on a thread of its own and reads only while the page is open, twice a second. Windows remembers both choices, also after we quit. Wine cannot list sessions: `ULTRA_TEST_MIX` (feature `shots`) stands in with two programs, and the ignored test `turns_a_program_down` needs real Windows.
- The tile "Keep awake" asks Windows with `SetThreadExecutionState` to leave the PC and the screen on, for the time chosen behind its arrow (`pop::AWAKE`). It ends with the program and is not remembered.
- `modes.rs` reads which mode is on from the helpers (`mode.txt`, see `../helpers/README.md`) and asks them to turn one on or off. The tile in the control center turns on the one used last, its arrow opens the list; while one is on its sign is in the bar.
- `weather.rs` asks MET Norway (CC BY 4.0, credited in the panel) with the position rounded to two decimals.
- All our programs run from one exe. `apps.rs` asks a process of ours (by the name of the exe, in any folder: windows of the version before stay open after an update) for its command line and gives each part its own place, name and icon (`own:tasks`, from `../ui/own.rs`), also in `../switch` and the app menu. `own:<key>` works wherever a program's path does: `apps::open`, the icon loader, `dock.txt`. A new part with a window needs a line in `own.rs` and an icon from `../ui/apps/make.mjs`. Wine does not tell the command line; with `shots` a window titled `own:tasks` stands for it.
- `reveal.rs` shows a window in its place while the pointer rests on its preview (650 ms, 110 ms for the next one), everything else out of focus. `still.rs` makes the soft picture out of what the screen shows, without the dock, the bar and the island in it; the window itself is a DWM thumbnail above. Nothing is raised or restored before the click.
- `away.rs` shows the desktop. `fly.rs` draws the way out and back: DWM thumbnails of the windows on one clear window right below the dock, the bar and the island, moved by a thread of its own, while the windows are minimized and restored behind them. Each window is photographed before it leaves (copied from the screen if nothing lies over it, else by `PrintWindow`, 90 ms at most for all) and comes back as that picture, because many programs drop theirs while minimized. The pictures are held by layered windows beside the monitors, whose thumbnails lie over the live ones, up to 170 MB in full size and the rest in half. They leave to the sides or down, never up. One thread does all of it: a call in between turns the pictures around where they are, at the speed they have, and the windows are only minimized or restored when they have to be. Sent off and back within 1.2 s, they stay away 350 ms longer behind their pictures, so quick repeats cost no program anything; the photographs are used again as long as the pictures live. `away::tests::the_desktop_again_and_again` measures that on a real Windows (`.github/workflows/windows-desktop.yml`). After landing a still of the screen covers the windows until they show something again and have not moved for 130 ms, 1.2 s at most or until a click, and fades (`no still over`, `were not ready in time` and `no kept picture` in `bar.log`). Maximized windows are put back to the exact place they had, as Windows restores them over the room for the title bar of `../frames`. Without thumbnails (Wine) or with animations off they go at once. Windows of Riot and locked ones have no picture. `deskclick.rs` finds clicks on the empty desktop: only while the desktop is in front it looks at the mouse button every 20 ms, and asks the list of icons whether one is chosen. No hook.
- `icons.rs` are Lucide icons (ISC, `assets/LUCIDE.txt`).

## App menu

`src/appmenu/` is the menu at the top left. It is a process of its own (`--menu`), because reading other programs can take long or go wrong, and because a process can read the desktop behind its glass in one place only. The bar looks after it once a second and gives up after three crashes. Its input window has the class `UltraAppMenu`; the property `UltraAccessories.AppMenu` on it is the right end of the line in pixels of the screen, 0 while there is none.

Which menus stand beside the name:

| Program | Menus |
| --- | --- |
| has an ordinary Windows menu | its own, read from outside; a choice goes back as the program's own command |
| draws a menu bar that screen readers can see | its own, through UI Automation (`read.rs`) |
| Explorer, browsers, Visual Studio Code, terminals, programs made of web pages | ours, made of their known keyboard shortcuts and of what can be done with the window (`built.rs`) |
| games, programs with administrator rights | only Window |

Programs made of web pages, Riot games and programs with administrator rights are never asked through UI Automation. `bar.log` has a line `menu of <program>: ...` for each one read.

Force Quit (`quit.rs`) lists the open apps or all processes, frozen ones and those with a lot of memory first. Processes Windows needs are not offered. Force Quit, Restart, Shut Down and Log out ask before they do it.

Wine has no UI Automation and no menus across processes, so reading is tested only within one process there.

## Clock panel

A click on the date and time opens `src/day.rs`: notifications, a watch with seconds, the calendar. While it is closed nothing is asked or drawn.

- `agenda.rs` reads the notifications of Windows with `UserNotificationListener`. That works without a package identity (checked from a plain program on Windows 11 26H2, build 26300), but its event for new ones does not, so they are read every 1.2 seconds while the panel is open. A click brings the program to the front or starts it; the exact place a notification leads to is known to Windows only. `bar.log` has `notifications: read`, or why not.
- Calendars are added by their private iCal link (`https://` or `webcal://`), on the page behind the calendar button. Links and the last download are in `calendars.dat`, locked with DPAPI for the account; a link never goes to the log. They are downloaded again when the panel opens, at most every five minutes.
- `ics.rs` is a reader of iCalendar without dependencies: repeated events, exceptions, moved ones, and time zones as the file explains them.
- The panel shows fewer notifications, then fewer events, where the screen is low (`Panel::plan`).
- `ULTRA_DAY_SHOTS=1` limits `--shots` to this panel.

## Not yet tried on real Windows

Developed under Wine with an imitation taskbar. Glass, previews, reserved strips, blocked dragging, app and tray icon pictures from other programs, radios, brightness, Wi-Fi list, the menu of the desktop, Windows' layouts staying away, location, the weather download, and screenshots need a real Windows 11. So do games with an anti-cheat.

## VPN

The shield in the bar lights up in the accent colour while any VPN is connected (`Model::vpn_lit`); the island does not show VPNs. In the list the connected ones glide to the top into a faintly tinted box, but only once they are connected, so that nothing moves away under a click.

`src/vpn.rs` is the VPN page of the control center on top of `../vpn`; its text boxes are `../ui/field.rs`. The popover takes the keyboard only while the form is open. With the feature `fakevpn` the tunnel only pretends; `ULTRA_VPN_SHOTS=1` limits `--shots` to this page.
