# Ultra Frames

Rounded corners and Mac-like buttons for the windows of other programs on Windows 11.

## Build

On Windows: `cargo build --release`

From Linux: install `gcc-mingw-w64-x86-64`, then
`rustup target add x86_64-pc-windows-gnu && cargo build --release --target x86_64-pc-windows-gnu`

## Program

The crate is a library: `ultra_frames::main(prefix, args)`, where `prefix` holds the arguments with which the program that
contains it gets here again. The feature `standalone` (default) embeds the icon and manifest.

| Argument | Meaning |
| --- | --- |
| none | runs; takes over from a running copy |
| `--guard <pid>` | waits for that process and resets other programs' windows after a crash or hang |
| `--restore` | the same by hand |

The window `UltraFrameInput` stands for the program; `WM_CLOSE` on it quits. The log is `%APPDATA%\Ultra Accessories\frames.log`.

## Settings

In `%APPDATA%\Ultra Accessories\island.cfg`, default first. After a change, broadcast the registered window message
`UltraAccessories.SettingsChanged`. With corners and buttons both off, the process only waits.

| Key | Values |
| --- | --- |
| `win_round` | `1`, `0` |
| `win_buttons` | `left`, `right`, `off`; `left` applies to title bars drawn by Windows, others get them on the right |
| `win_grow` | `1`, `0` (own movement when the green button is clicked) |

## How it works

Nothing is injected or hooked inside other programs. Everything is drawn in windows of the class `UltraFrame`, placed
directly above the window they belong to, so whatever covers the window covers them too.

- **Corners** (`wall.rs`): Windows never rounds maximized and snapped windows. Four small pictures of the desktop cover
  their corners. Beside a strip reserved for the bar or the dock they continue the real desktop, elsewhere they use the
  wallpaper file. For other windows Windows is asked to round them (`DWMWA_WINDOW_CORNER_PREFERENCE`).
- **Buttons** (`probe.rs`): `WM_NCHITTEST` tells where a window's own buttons are. Over a title bar drawn by Windows we draw
  a new one with the title in the middle; clicks beside the buttons go through to the real one. Programs with their own title
  bar get the buttons in place of the old ones, with close still in the corner. The colour is read from the screen.
- **Green button** (`grow.rs`): DWM thumbnails of the old and the new state are scaled and mixed for 0.3 s above the
  window (class `UltraFrameStage`). If anything fails, Windows' own transition runs.
- **Games**: nothing is asked or drawn while a program fills the screen. Windows of game engines and everything in the
  folders of Riot Games and Steam are skipped always.
- **Undoing** (`keep.rs`): the pictures vanish with the process. The attributes set on other windows are noted in
  `frames.restore` first and reset at exit, by the guard, or at the next start. Windows cannot be asked for an earlier corner
  preference, so all are reset to its default.

## Limits

- Programs that do not answer `WM_NCHITTEST` for their buttons, and programs running as administrator, keep their buttons.
- The snap menu does not open over the green button; Win+Z does. Our movement runs for the green button only, not for a
  double click, Win+Up or F11, which can be noticed only once they have happened.
- During a fast drag the buttons can trail the window by a frame.

## Trying it

`cargo run --example window` is a program with its own title bar, with `silent` one that does not tell where its buttons are.
Wine delivers no window events between programs, so build with the feature `poll` there.

Not yet tried on real Windows: the movement of the green button, snapped windows, the wallpaper file, the corner
preference, window events, and what common programs answer.
