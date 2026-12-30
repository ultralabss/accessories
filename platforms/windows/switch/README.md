# Ultra Switch

Alt+Tab as on the Mac: one icon for each program in a glass box in the middle of the screen, the one used last first.

## Build

On Windows: `cargo build --release`

From Linux: install `gcc-mingw-w64-x86-64`, then
`rustup target add x86_64-pc-windows-gnu && cargo build --release --target x86_64-pc-windows-gnu`.

The renderer, desktop capture and full screen rule are the island's files, the list of programs, their icons and the pictures of windows the bar's, all included with `#[path]`.

## Program

The crate is a library: `ultra_switch::main(args)`. The feature `standalone` (default) embeds the icon and manifest. `--shots <folder>` with the feature `shots` writes review pictures; it needs `dark.png` and `light.png`, best 1980 x 780.

The window has the class `UltraSwitch`; `WM_CLOSE` on it quits the program and gives Alt+Tab back to Windows, which also happens when it crashes. The log is `%APPDATA%\Ultra Accessories\switch.log`.

## Settings

In `island.cfg`, shared with the other parts, default first. After a change, broadcast `UltraAccessories.SettingsChanged`.

| Key | Values |
| --- | --- |
| `switch` | `1`, `0` (Alt+Tab of Windows) |
| `switch_look` | `icons`, `previews` (a picture of the window used last, with the icon in its corner) |
| `switch_windows` | `1`, `0` (Alt with the key above Tab goes through the windows of one program) |

`style` and `lang` are the island's, `accent` is that of the settings.

## Keys, while Alt is held

| Key | What |
| --- | --- |
| Tab, Shift+Tab, left, right, wheel | next or previous program |
| down, a click on the name | windows of the program; up goes back |
| the key above Tab | next window of the program, also without Tab before |
| Q | closes all windows of the program |
| H | minimizes them |
| W, Delete | closes one window |
| Esc | nothing changes |

Letting go of Alt, Enter or a click goes to what is chosen. An Alt+Tab shorter than 110 ms changes the program without showing the box.

## How it works

- `keys.rs`: `RegisterHotKey` for Alt+Tab, which Windows gives preference over its own switcher. No keyboard hook, nothing is loaded into other programs and no key presses are made, because of anticheats. Ctrl+Alt+Tab and Win+Tab stay with Windows.
- As long as a program fills its monitor (`fullscreen.rs`), and always while a program of Riot is in front, the keys are given back, so there Alt+Tab is that of Windows. This also means videos in full screen, remote desktops and virtual machines.
- The box takes the keyboard while it is open. That is how it learns that Alt was let go, and why the program behind it does not open its menu.
- `order.rs`: which program was used last. It is learned from the changes of the window in front; after a start the order on the screen counts.
- `view.rs`: places and drawing. The window always has the same size on a monitor, as the renderer is made anew for another one.
- Windows on other virtual desktops are left out, as in the switcher of Windows by default.

## Not yet tried on real Windows

Tried under Wine: Alt+Tab long and short, Alt with the key above Tab, the arrows, Q, Esc, the mouse, and that nothing of it happens over a program in full screen. A real Windows has to show: icons, glass, pictures of windows, programs with administrator rights, several monitors, and games, Valorant above all.
