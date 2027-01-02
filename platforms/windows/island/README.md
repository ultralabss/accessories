# Ultra Island

Dynamic Island for Windows 11: now playing, volume, battery, clock, timer, stopwatch, alarms, system load and temperatures, batteries of connected devices and a place for files, in a Liquid Glass or a Solid style.

## Build

On Windows: `cargo build --release`

From Linux: install `gcc-mingw-w64-x86-64`, then
`rustup target add x86_64-pc-windows-gnu && cargo build --release --target x86_64-pc-windows-gnu`

## Source

- `lib.rs` windows, input, states and animation
- `view.rs` layout and drawing of every state
- `gfx.rs`, `glass.hlsl` Direct3D/Direct2D renderer and the glass shader
- `capture.rs` desktop behind the glass (the Windows magnifier, which leaves out our own windows and what other programs only lay over everything, such as frame rates, woken by Desktop Duplication)
- `media.rs`, `audio.rs` media session, volume and output level
- `shelf.rs`, `files.rs` files kept in the island, drag and drop, Explorer selection, clipboard
- `headset/` battery of wireless headphones: `models.rs` table of receivers and Logitech, `razer.rs` Barracuda family, `hid.rs` device access, `airpods.rs` broadcasts of AirPods and Beats, `mod.rs` Bluetooth and status files
- `system.rs` load of processor, graphics, memory, disk and network, temperatures
- `fullscreen.rs` hides the island while something fills the screen, brings it back for Alt with the pointer at its place, and leaves the full screen on the Windows key; shared with the bar. It hears of the change at once (`Follow`), except for programs with an anti-cheat, which are looked at once a second. Nothing comes out over exclusive full screen. Over a full screen program the desktop is not captured and the glass is plain
- `slide.rs` lets Windows move the finished picture in and out over a full screen program; shared with the bar
- `snap.rs` notices a coming screenshot, so that the glass island is in it; stands alone and can be included elsewhere
- `config.rs` settings shared with the settings window
- `privacy.rs` who uses the microphone (recording sessions of Windows and their level, nothing is recorded) and who shares the screen
- `micmute.rs` mutes the microphone for the whole system: every active recording device is muted in Windows, which also holds the state, so nothing has to be told to the other parts. A click on the microphone in the island toggles it. Devices the user had muted before stay muted, and nothing is unmuted when the app ends. The file depends on nothing else here, so other parts include it by path
- Reopening work after a restart: the helpers post the registered message `UltraAccessories.Reopen` to `UltraIslandInput` with the number of things in WPARAM; the island offers it for 20 s (longer while the pointer is on it) and posts the same message with WPARAM 1 to the window class `UltraHelpers` when it is accepted. Dismissing sends nothing
- Planned restart: the search keeps the time and restarts, the island counts down. Registered message `UltraAccessories.Leave`: to `UltraIslandInput` with the seconds left in WPARAM (0: nothing planned) and 1 restart, 2 shut down, 3 sleep in LPARAM; back to `UltraSearch` 0 to ask, 1 to cancel, 2 for 5 minutes more. Amber glass, purple when the screen is shared as well. The buttons come out on a click and for the last minute; without the window of the search the countdown goes away
- Recording of the screen: the recorder (`../shots`) posts the registered message `UltraAccessories.Record` to `UltraIslandInput` on every change: 0 nothing, 1 recording, 2 paused, 3 being saved in WPARAM, the milliseconds so far in LPARAM. The island counts in between and posts the same message to the window class `UltraRecord`: 1 pause or go on, 2 stop. Without that window the state ends. The finished video comes as `WM_COPYDATA` `0x5505` with `path\nseconds`, see `news.rs`. Red glass; the buttons are in the resting island, which does not open under a pointer on them. Meanwhile no notifications are shown, as they would be in the video
- `under.rs` whether a framed window lies under the island or its bubbles (asked every 300 ms; it has to stay there for 600 ms, and not while the `UltraBarStill` of the dock covers windows that come back from the desktop), and the call from the edge: the pointer has to stay at the very top for half a second without a click. While the island is tucked away its input window is hidden, so every click goes to the program. News such as charging or a timer still slides out for a few seconds
- `vpn.rs` connected VPNs, used by the bar only since the island no longer shows them, from the network adapters that are up. Ours counts once `HKCU\Software\Ultra Accessories\VPN` holds its name in `Connected`; one of the WireGuard program counts when it is switched on. The time is the age of the adapter's address (within 2 s of the tunnel's start on a real PC); if the address is set anew, it starts again
- `discord.rs` the call in Discord over its local RPC (named pipe `discord-ipc-N`, only if `Discord.exe` or its PTB or Canary build serves it): people, who speaks, mute, deafen, leave. See "Call in Discord"
- `lyrics.rs` words with times from lrclib.net. It is asked with title, artist and length, once per song (first for the very song, then a search for the same name up to 10 s longer or shorter) and only when the page of the music is opened; `lyrics=0` turns it off. Nothing is stored on the disk
- `notify.rs` new notifications of Windows (`UserNotificationListener`, which works without a package; asked once a second, as the event is refused to such programs). Nothing during full screen, Do Not Disturb or a mode of silence, nor afterwards about what came meanwhile. While the screen is shared only the name of the program is shown. A click opens the program and takes the notification away from Windows, the pointer over it shows the whole text. `island.log` has `notifications: read`, or why not
- `icons.rs` outline icons from Lucide (ISC, `../bar/assets/LUCIDE.txt`)
- The call for our widgets (`guests.rs`): a window of the same program posts the registered message `UltraAccessories.DiscordWidget` to `UltraIslandInput` with itself in LPARAM: 0 to be told, 1 mute, 2 deafen, 3 leave, 4 ask Discord, 5 enough. It gets `WM_COPYDATA` 1 (state and call as JSON, at every change) and 2 (picture of a person: a line of JSON and the pixels). Windows of other programs get nothing. After a restart of the island it has to be asked again
- Modes of silence: the helpers write `%APPDATA%\Ultra Accessories\mode.txt` and post the registered message `UltraAccessories.Mode` to `UltraIslandInput`. The island says it for 2.5 s, shows the mode on the overview (a click posts the same message with 1 to `UltraHelpers`, which turns it off) and with `silent=1` plays nothing but alarms and timers. The file counts only while the window `UltraHelpers` exists
- The property `UltraAccessories.Sharing` of `UltraIslandInput` is 1 while the screen is shared, whatever the setting `sharing` says
- `shots.rs` renders all states to files: `cargo run --features shots -- <folder> [dark|light|photo]` (needs `dark.png`, `light.png`, `photo.png`)

## Settings

`%APPDATA%\Ultra Accessories\island.cfg`, one `key=value` per line, default first. Unknown lines are kept.
After a change, broadcast the registered window message `UltraAccessories.SettingsChanged`.

| Key | Values |
| --- | --- |
| `style` | `glass`, `solid` |
| `placement` | `floating`, `attached` to the top edge of the monitor |
| `visibility` | `always` (over a window that reaches under it only its lower edge stays in sight, 5 px high, see `under.rs`), `edge` (only when the pointer reaches the top edge) |
| `lang` | `auto`, `sk`, `en` |
| `music`, `volume`, `power` | `1`, `0` |
| `headset` | `1`, `0` (battery of wireless headphones, in a small island beside the main one) |
| `mic` | `1`, `0` (microphone in the small island while a program uses it) |
| `sharing` | `1`, `0` (purple glass and a note while the screen is shared) |
| `opens` | `active` (during a call the part of the island that is pointed at: the phone or the music; otherwise a call, then playing music, then the overview), `overview` |
| `steps` | `icons` (of all pages, above the open one), `bubbles` (the other pages float beside it) |
| `lyrics` | `1`, `0` |
| `call` | `1`, `0` |
| `island_notify` | `1`, `0` (new notifications of Windows) |
| `discord_notify` | `1`, `0` (those of Discord among them) |
| `discord_app` | Application ID of the user's own app at Discord, digits; empty: no connection, and the stored permission is dropped |
| `hover` | `1`, `0` (opens only on click); with `visibility=edge` it always opens only on click |
| `fullscreen_hide` | `1`, `0` |
| `shelf_hotkey` | `Win+Shift+Z`; empty turns it off |
| `sounds` | `glass`, `soft`, `off`; alarms and timers ring even when `off` |
| `alarms` | up to 4 times such as `07:00,08:30`; each rings once |

The input window has the class `UltraIslandInput`; `WM_CLOSE` on it quits the program.

The crate is a library (`ultra_island::main()` returns true when the user quit in the menu) with a thin program around it. The feature `standalone` (default) embeds the icon and manifest.

## Pages

1. Overview: a clock with hands, the date on its left, music in one line, and a small line for everything else that goes on (call, timer, shared screen, microphone, mode of silence, batteries). The clock button opens timer, stopwatch and alarms.
2. Call, while there is one.
3. Music, while something plays or is paused: the player and two lines of the words. The arrows start the lyrics over the whole screen (`--saver --now`, see `../saver`), also when the screen saver is off.
4. Load and temperatures.
5. Files. It opens by itself when files are dragged to the middle of the top edge.

The graphics card reports its temperature the way Task Manager shows it. Windows has no sensor for the processor: the island uses the thermal zones of the board, and only those whose value moves, so on many desktops it shows none. A real reading needs a kernel driver.

AirPods and Beats: the level comes from their Bluetooth broadcast while the same model is connected to the computer. Not tested on real ones yet.

Attached to the top edge, the resting island and its small ones are one piece with faint dividers; a click on the microphone in it still mutes.

The wheel, a click on an icon, or holding the mouse on the icons changes the page. Alt pressed after the island has opened divides it into equally wide zones, one per page, and the pointer chooses while it is held; an unassigned key (0xE8) is sent once so that the program in front does not open its menu. Held with the mouse, the icons move apart and the island splits into one part per page (`Mode::Pick`); the page under the pointer opens when the mouse is let go. Letting go far below keeps the page.

## Call in Discord

Discord lets a program read and control a call only when its app is approved by Discord, or when the user owns that app or is one of its up to 50 testers ([RPC](https://docs.discord.com/developers/topics/rpc)). Until ours is approved, each user makes an app of their own: Public Client on, redirect `http://127.0.0.1/callback`, its Application ID into the settings. There is no secret (PKCE). Discord then asks once; the permission is kept in `discord.dat`, encrypted for the account of Windows.

`discord.txt` holds `state=`: `off`, `noapp`, `closed` (Discord does not run), `ask`, `waiting`, `ok`, `denied`, `error`. The registered message `UltraAccessories.Discord` to `UltraIslandInput` with 1 asks, with 2 forgets the permission.

Without it the page only says that Discord uses the microphone, which it can mute for the whole system. Discord lets one program at a time hold its voice settings. Checked with a stand-in for Discord only, never with the real one.

## Headphones

Supported over a USB receiver: Razer Barracuda, Barracuda Pro, Barracuda X (2022), Barracuda X Chroma; SteelSeries Arctis 1, 7, 7+, Pro, Nova 3P, 5, 7 and Nova Pro Wireless; HyperX Cloud II and III S Wireless; Corsair Void and HS70; Logitech headsets with HID++. Over Bluetooth: any headset whose level Windows shows.
Levels are read every ten seconds. The Barracuda X Chroma receiver is also listened to and asked for its link once a second, so a headset that is turned off disappears at once.
Only the Barracuda X Chroma was checked on a real headset. Logitech levels read from voltage are estimates.

The program sends only read commands and only to receivers it knows. It writes two files to `%APPDATA%\Ultra Accessories` when something changes:

- `headset.txt`: `state` (`ok`, `off`, `error`, `unsupported`, `none`, `disabled`), `name`, `level`, `charging`, one `key=value` per line
- `devices.txt`: batteries for the widgets, one device per line: kind, percent, charging (`1`/`0`) and name, separated by tabs; emptied at the start
- `headset-report.txt`: USB sound devices and their HID interfaces, for a request to support another headset; no serial numbers or Bluetooth addresses

A new headset with a simple question-and-answer protocol needs one entry in `MODELS`.

## Sounds

`sound.rs` plays files from `sounds/glass` and `sounds/soft`, which are built into the program. `sounds/make.py` makes them from the two notes in `sounds/source`, generated with Mirelo SFX 2.0 through Higgsfield on 2026-12-28, so all of them share one key and loudness. `notify.wav` waits for Windows notifications and is not in the program yet.

Played when headphones or the computer start or stop charging, a battery falls to 20 %, headphones connect, files land in the drawer, and a timer or alarm ends. Volume, track changes and hover are silent on purpose, and nothing but alarms plays while a full screen app hides the island.

## Notes

Settings, the drawer list and the log are in `%APPDATA%\Ultra Accessories`.
The island is visible to others in shared screens and recordings. Only where the magnifier does not work, which `island.log` says, the glass style hides it from every capture and shows it for a moment for a screenshot. `capture.rs` finds that out by comparing pictures with and without our windows; a list Windows refuses is logged once.

## Microphone and shared screen

Sharing is read from two places. Older builds of Windows note every capture in the ConsentStore part of the registry. Newer ones (seen on 26H2, build 26300) stopped, so there a known sharing program is recognised by its threads: one that began in `GraphicsCapture.dll` and is there for two looks in a row (2 to 4 s), or one named `Soundshare…`, which Discord has while it shares sound. Measured on a real PC: both were there through a whole Discord share without anything being encoded, and never in a call alone. Browsers also capture while a screen is being chosen, so they must encode video on the graphics card as well; a browser that encodes on the processor is not seen. Not tried: sharing a single window or a game in Discord. Recorders such as Medal or OBS never count; `island.log` names who was seen.

For the top bar, the window of class `UltraIslandInput` has the property `UltraAccessories.Microphone`: 1 the island shows the microphone, plus 2 when Discord is one of the programs; 0 or missing otherwise. A registered message of the same name follows every change. A right click on the microphone posts `UltraAccessories.TrayMenu` with a process ID, and the bar opens the tray menu of that program.
