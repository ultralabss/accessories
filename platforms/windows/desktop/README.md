# Ultra Desktop

The icons on the Windows desktop: anywhere, on the grid, or in an order that is kept. Adds `Sort By` to the menu of the
desktop.

## Program

The crate is a library: `ultra_desktop::main(prefix, args)`, where `prefix` holds the arguments with which the program that
contains it gets here again. Call `ultra_desktop::remember()` before the bar starts: the bar takes a strip of the screen
and Windows moves icons out of it.

| Argument | Meaning |
| --- | --- |
| none | runs; takes over from a running copy |
| `--sort <value>` | what the menu calls; tells the running copy |
| `--guard <pid>` | waits for that process and cleans up after a crash |
| `--restore` | the same by hand |

Icons give way to our widgets (`../widgets`): those note their places in `widgets.areas.txt` (left, top, right and bottom in
pixels of the screen) and send `UltraAccessories.WidgetAreas` to our window.

The window `UltraDesktopInput` stands for the program; `WM_CLOSE` on it quits.

## Settings

In `%APPDATA%\Ultra Accessories\island.cfg`. After a change, broadcast `UltraAccessories.SettingsChanged`.

| Key | Values, default first |
| --- | --- |
| `desktop` | `1`, `0` |
| `desktop_sort` | empty (as Windows has them), `none`, `grid`, `name`, `kind`, `opened`, `added`, `modified`, `created`, `size`, `tags`, `az`, `za` |

- `none` turns off Windows' own `Align icons to grid` and `Auto arrange icons`.
- An order is kept: new files are sorted in, an icon dragged away goes back. Newest and largest come first, things without the
  value last, This PC and the Recycle Bin always first. `name` and `kind` put folders first, `az` and `za` do not.
- `opened` comes from Windows' record of started shortcuts and from Recent.
- `added`: Windows does not keep it. We note when an icon first appears; older ones count from their creation.
- `tags` are the tags Windows itself knows, in photos and Office documents. It has no colored tags like a Mac.

## Files in `%APPDATA%\Ultra Accessories`

| File | |
| --- | --- |
| `desktop.windows.txt` | the layout of Windows, from our start to our end; it is put back from here |
| `desktop.ours.<width>x<height>.txt` | our layout for the next start, one for each resolution |
| `desktop-added.txt` | when each icon appeared |
| `desktop.log`, `desktop.old.log` | this run and the one before |

When Windows shuts down, the layout may stay ours until our next start and end.

## How it works

Explorer hands its icons to other programs through `IFolderView2`; nothing is injected or hooked. The menu consists of
entries below `HKCU\Software\Classes\DesktopBackground\Shell` that start this program, and is removed when it ends.
Windows 11 shows such entries under "Show more options" (Shift + F10). Its first menu takes entries only from
a signed package, which needs our certificate. The switch `classicmenu` in `../optimize` opens the full menu at once.

While another program is in front, a timer asks every five seconds which window that is, and nothing else.

## Tests

`cargo test` checks the order, the grid and the files. In Wine, `ULTRA_DESKTOP_REAL=1` adds a test for the menu and the facts about files.
Wine cannot move icons, so the feature `fake` keeps them in `desktop.fake.txt`; with it the whole program can be
tried, from the first start to the way back after a crash.
