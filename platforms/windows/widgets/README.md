# Ultra Widgets

Widgets on the desktop: digital clock, clock, weather, calendar, events, reminders, screen time, batteries of devices, load of
the computer, processor, graphics card, network and disks, each small, medium and large. They lie on the wallpaper, below all windows.

- Drag moves one; it lines up with edges and with the others and never stays on top of another.
- With `Sort By > Snap to Grid` of the desktop they lie in a grid instead: cells of 160 with gaps of 16 from the upper right
  corner. A frame shows the cell while one is dragged. Choosing it moves all to the nearest cells; `None` leaves them there.
- Right-click: size, switches of that widget, the gallery, remove.
- The gallery (`Upraviť widgety` in the menu of the desktop, or in the settings) adds one with a click or by dragging it out. The dock
  turns into it: its glass grows from the edge it lies at, stays there, and shrinks back into the dock. While a widget is
  dragged out the gallery is away, so the whole desktop is free, and comes back after the drop. Without a dock it rises from below.
- A click opens what belongs to it: the panel of the clock or weather in the bar, Task Manager, our file manager, the
  list of reminders (type and Enter adds one, a click on the circle ticks it off).

## Program

The crate is a library: `ultra_widgets::main(prefix, args)`, where `prefix` holds the arguments with which the program
that contains it gets here again.

| Argument | Meaning |
| --- | --- |
| none | runs, takes over from a running copy; ends at once where `widgets=0` |
| `--gallery` | opens the gallery, in the running copy if there is one |

The window `UltraWidgets` stands for the program. `WM_CLOSE` on it quits: the widgets, the entry in the menu of the desktop
and `widgets.areas.txt` are gone then. The desktop part removes the entry too, should this one have been killed.

## Settings

In `%APPDATA%\Ultra Accessories\island.cfg`. After a change, broadcast `UltraAccessories.SettingsChanged`.

| Key | Values, default first |
| --- | --- |
| `widgets` | `1`, `0`: ends the program. After setting `1` start it |

It also follows `style`, `accent`, `lang`, `weather_place`, `dock`, `dock_pos`, `dock_size`, `files`, `lyrics`, `desktop` and `desktop_sort`.

| File | |
| --- | --- |
| `widgets.json` | which widgets there are, their size, place and switches. Missing: a first set is put in the upper right corner |
| `widgets.areas.txt` | where they lie in pixels of the screen, for the desktop icons (`../desktop`), which give way |
| `reminders.json` | open reminders, a list of texts |
| `screen.json` | time in front of the screen today, by hours and programs. Written only while there is a widget of screen time, deleted with the last one, never sent anywhere |
| `games.json` | time in games by days, two weeks. Written only while there is a widget of play time, deleted with the last one, never sent anywhere |
| `unread.txt` | only read: badges of the dock, written by the bar |
| `devices.txt` | only read: batteries of devices, written by the island |
| `widgets.log` | |

## Consumption

- A widget behind windows is neither fed nor drawn; while the display is off nothing happens at all.
- Sources run on their own threads only while a visible widget reads them: load every 2 s, disks every 2 min, weather every
  30 min, calendars once a minute from the file of the bar and once an hour from the network, `devices.txt` every 15 s.
- Screen time looks every 5 s which program is in front, also while the widget is covered. After 5 minutes without a key or the
  mouse nothing is counted, unless a film keeps the display on.
- A picture is made only when it would look different. The glass of each widget is kept, the wallpaper is loaded only while
  something moves and dropped after some seconds. All widgets of one scale share one renderer.
- Only a visible second hand or the strokes of the digital clock wake the program every second. It can be switched off for each clock.

## How it lies on the desktop

Each widget is a layered child of Explorer's window for the icons (`SHELLDLL_DefView`, `desk.rs`), right above them. A child can never
come before a program, and `Show desktop` shows it with the desktop. Naming that window as the parent is all it takes: nothing is loaded into Explorer or
any other program. Explorer and we share the input there, so our thread must never wait for long.

- That window changes when a program for moving wallpapers starts, and ends with Explorer. `check()` finds both, makes the windows of
  the widgets anew.
- A widget pulled out of the gallery is an ordinary window on top until it is dropped.
- Without such a window (no Explorer, Wine) they are ordinary windows at the bottom of all others.
- To others the root window under the pointer is the desktop. `../bar/src/deskclick.rs` leaves the class `UltraWidget` out.

The glass is computed from the wallpaper file. Moving wallpapers of other programs are not seen through it.

## Widgets of other programs

- Discord: the island is the one program Discord lets in, and passes the call on (`../island/src/guests.rs`). The unread number is the
  badge of the dock.
- Steam: what it notes on the disk, as in the bar. Started with `steam://rungameid/`.
- Music: the media service of Windows, the same code as in the island.
- League of Legends: the same as Valorant, from `lol.secure.dyn.riotcdn.net`.
- News of a game: of the Steam game that runs or was played last. Steam's public `ISteamNews` and `GetNumberOfCurrentPlayers`, every
  10 minutes while the widget is seen, without an account or a key. Steam learns the number of the game, nothing else.
- Lyrics: as in the island (`../island/src/lyrics.rs`): title, artist and length of the song go to `lrclib.net`, only while the widget is
  seen and `lyrics` is not `0`.
- Play time: counts like screen time which program is in front; a game is what lies in a folder of Steam, Epic, GOG, Xbox, Ubisoft or EA
  (`usage::game`), and the two of Riot by the list of processes alone. `games.json` keeps two weeks, and goes with the last widget of the kind.
- Valorant: Riot's public status page (`valorant.secure.dyn.riotcdn.net`, every 10 minutes while the widget is seen; only the region
  is in the address) and the time it was in front today. Ranks and matches would need a key approved by Riot and a server of ours.
  Nothing opens a process of a game with an anti-cheat: its name comes from the list of running programs.

## Files

| | |
| --- | --- |
| `format.rs`, `data.rs` | reads and checks the format, see [FORMAT.md](FORMAT.md) |
| `layout.rs`, `paint.rs` | from the format to drawing operations, and those to pixels |
| `defs/` | the built-in widgets, in the same format |
| `sources.rs`, `events.rs`, `forecast.rs` | the data |
| `screen.rs`, `usage.rs`, `devices.rs`, `reminders.rs` | screen time, batteries, reminders |
| `apps.rs`, `live.rs` | Discord, Valorant, Steam, music, unread messages: in words, and where they come from |
| `home.rs` | borrows the place of the dock, see `../bar/src/lend.rs` |
| `places.rs`, `places.bin` | name of the nearest town, without the network |
| `digits.rs`, `art.rs` | outlines of the tall digits, filled weather icons |
| `place.rs` | places, snapping, what is covered |
| `app.rs`, `layer.rs`, `wall.rs`, `panel.rs` | windows, mouse, wallpaper, gallery and menu |

`cargo test --lib` runs anywhere. `--features shots` and `--shots <folder>` draw every widget over `dark.png` and `light.png`
(3700 x 1560) from that folder; that works in Wine.

Icons: Lucide (ISC). Weather: MET Norway (CC BY 4.0). Tall digits: League Gothic (OFL 1.1). Towns: GeoNames (CC BY 4.0), by
the npm package all-the-cities (MIT).
