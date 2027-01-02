# Ultra Switch

Alt+Tab as on the Mac: one icon for each program in a glass box in the middle of the screen, the one used last first.

## Build

On Windows: `cargo build --release`

From Linux: install `gcc-mingw-w64-x86-64`, then
`rustup target add x86_64-pc-windows-gnu && cargo build --release --target x86_64-pc-windows-gnu`.

The renderer, desktop capture and full screen rule are the island's files, the list of programs, their icons and the pictures of windows the bar's, all included with `#[path]`.

## Program

The crate is a library: `ultra_switch::main(args)`. The feature `standalone` (default) embeds the icon and manifest. `--shots <folder>` with the feature `shots` writes review pictures; it needs `dark.png` and `light.png`, best 1980 x 780.

The window has the class `UltraSwitch`; `WM_CLOSE` on it quits the program and gives Alt+Tab back to Windows, which also happens when it crashes. The log is `%APPDATA%\Ultra Accessories\switch.log`; it says how Alt+Tab was taken.

## Settings

In `island.cfg`, shared with the other parts, default first. After a change, broadcast `UltraAccessories.SettingsChanged`.

| Key | Values |
| --- | --- |
| `switch` | `1`, `0` (Alt+Tab of Windows) |
| `switch_look` | `icons`, `previews` (a picture of the window used last, with the icon in its corner), `wheel` (the same pictures around a cylinder that turns, as large as the screen) |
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

The cylinder is turned by the same keys and the wheel, or dragged with the mouse; thrown, it runs on and stops with a picture in front. Only the one in front has the frame and is chosen. A click on another picture goes to that program.

Letting go of Alt, Enter or a click goes to what is chosen. An Alt+Tab shorter than 110 ms changes the program without showing the box.

## How it works

- `keys.rs`: asks for Alt+Tab with `RegisterHotKey`. Windows 11 refuses it, as Explorer has it already (seen on a real PC, version 42).
- `tap.rs`: then a low level keyboard hook, as in PowerToys, takes the Tab while Alt is held and presses a key without a meaning, which is our hotkey. The user allowed this on 2026-12-30 on one condition: **never with Valorant**. It looks at nothing but Tab, keeps nothing and is loaded into no other program. Ctrl+Alt+Tab and Win+Tab stay with Windows.
- Hook and hotkeys are gone as long as a program fills its monitor (`fullscreen.rs`), while a program of Riot is in front, and as long as Valorant or League of Legends runs at all, also in the background (`judge.rs`, looked at every two seconds). There Alt+Tab is that of Windows. This also means videos in full screen, remote desktops and virtual machines.
- Windows does not tell a program without administrator rights about keys while a program with them is in front; there the switcher of Windows comes.
- The box takes the keyboard while it is open. That is how it learns that Alt was let go, and why the program behind it does not open its menu.
- `order.rs`: which program was used last. It is learned from the changes of the window in front; after a start the order on the screen counts.
- `view.rs`: places and drawing. The window always has the same size on a monitor, as the renderer is made anew for another one.
- `wheel.rs`: the cylinder. Every picture is finished once on the graphics card (`face`: round corners, icon) and then drawn as narrow upright strips, each moved and sized by the perspective. There is no shader for it. Fewer than six programs go around more than once. Its size follows the screen; many programs reach over the sides.
- `stage.rs`: what is behind the cylinder, the wallpaper file blurred once on a thread of its own, with light in the colour of the chosen program. It fades in over the open windows; the screen is not read for it. Moving wallpapers are not known, the file is. While hidden, the window is 16 pixels large so that it keeps no memory of the graphics card.
- Windows on other virtual desktops are left out, as in the switcher of Windows by default.

## Not yet tried on real Windows

Tried under Wine, with `ULTRA_TEST_TAP` set also by the hook: Alt+Tab long and short, Alt with the key above Tab, the arrows, Q, Esc, the mouse, and that nothing of it happens over a program in full screen. A real Windows has to show: the hook beside the switcher of Windows, icons, glass, pictures of windows, programs with administrator rights, several monitors, and games, Valorant above all.
