# Ultra Frames

Rounded corners and Mac-like buttons for the windows of other programs on Windows 11, and liquid glass for those of Windows itself.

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
`UltraAccessories.SettingsChanged`. With everything off, the process only waits.

| Key | Values |
| --- | --- |
| `win_mac` | `1`, `0`; `0` turns off the next five without changing them |
| `win_round` | `1`, `0` |
| `win_buttons` | `left`, `right`, `off`; for menus and tabs on the left side of a program's own title bar see `win_strip` |
| `win_shift` | `1`, `0`; with `win_buttons` = `left`: a few icons on the left side of a program's own title bar move aside for the buttons |
| `win_strip` | `1`, `0`; with `win_buttons` = `left`: a title bar of ours above windows that have menus or tabs on the left |
| `win_grow` | `1`, `0` (own movement for the green and the yellow button) |
| `win_glass` | `1`, `0` (liquid glass for File Explorer, Settings, Notepad, Calculator and Clock) |
| `tree_scroll` | `1`, `0` (the folder tree of File Explorer scrolls sideways) |
| `win_open` | `normal`, `any`; with `normal` programs that start maximized get an ordinary window |

## How it works

Nothing is injected or hooked inside other programs. Everything is drawn in windows of the class `UltraFrame`, placed
directly above the window they belong to, so whatever covers the window covers them too.

- **Corners** (`wall.rs`): Windows never rounds maximized and snapped windows. Four small pictures of the desktop cover
  their corners. Beside a strip reserved for the bar or the dock they continue the real desktop, elsewhere they use the
  wallpaper file. For other windows Windows is asked to round them (`DWMWA_WINDOW_CORNER_PREFERENCE`).
- **Buttons** (`probe.rs`): `WM_NCHITTEST` tells where a window's own buttons are. Over a title bar drawn by Windows we draw
  a new one with the title in the middle; clicks beside the buttons go through to the real one. Programs with their own title
  bar get them on the left if nothing would be lost there (`probe::room`): the place is empty, or only drags the
  window, such as an icon and a title. The old buttons are then painted over. Otherwise they go into a
  title bar above the window, or without `win_strip` in place of the old ones, with close still in the corner. The colour is read from the screen, on each side for itself.
- **Icons aside** (`shift.rs`): on a Mac programs leave room for the buttons themselves. Here a live picture of the program's
  icons (DWM thumbnail) lies further right and the place they are at is painted over. A click on the picture is posted
  to the real place once the button is up. Only for a few small icons with enough empty space behind them (`probe::icons`);
  text, tabs and tight rows get the title bar above. Menus the program opens from an icon appear at the icon's real
  place, its own hover effects and right clicks do not work there. The left side is looked at again when the title, the size or what answers
  there changes, and every 15 seconds in the front window (`PrintWindow`, which sees below our layers).
- **Title bar above** (`strip.rs`): 28 dips, in the colour of the program's own. Dragging and double clicking it works as on
  a real one. Windows are moved down when there is no room for it; maximized ones get lower by as much and are noted in
  `frames.restore` (`low <window>`). A program that keeps moving back is left alone after five times, or three when maximized, which is
  remembered for the program (`does not stay down` in the log; Opera),
  and has its buttons on the right.
- **Glass while a window changes its size**: old and new picture are shown without glass and one glass lies over both.
  Windows' own animations are off for windows with glass (undone like the rest), so it is there at once in every other case.
- **Drawn buttons**: Discord, Razer Synapse, Medal and others draw their buttons as part of a web page and answer nothing.
  In every window that stays silent a flat line, a square and a cross with even distances (or a line and a cross) are
  looked for in the picture at the upper right. Found once, they are remembered for the window. `frames.log` notes for every window what was found.
- **Yellow button**: the window shrinks into its icon. The dock is asked for the place: registered message
  `UltraAccessories.DockIcon` to the window `UltraBarInput`, `wParam` the window, the answer the middle of the icon as
  `x | y << 16`, or 0. Without an answer Windows minimizes as usual.
- **Green button** (`grow.rs`): DWM thumbnails of the old and the new state are scaled and mixed for 0.3 s above the
  window (class `UltraFrameStage`). If anything fails, Windows' own transition runs.
- **Glass** (`glass.rs`): the background of another program cannot be replaced from outside. One picture lies over the
  whole window and lets the mouse through: a tint from the strongly blurred wallpaper (`wall.rs`), a sheen and light on
  the edge. It covers at most about a quarter, so text stays readable, and the window itself is not changed. What lies
  behind the window is not shown. The window's own blur (acrylic) is not used, because it is plain grey when Windows'
  transparency effects are off. The content of Settings and Calculator joins its frame a moment after the window
  appears, so frames are asked again. For the colour behind our buttons the glass is subtracted from what the screen shows.
- **Folder tree** (`tree.rs`): it is an ordinary tree view with `TVS_NOHSCROLL`. That style and Explorer's own sideways
  movement (`TVS_EX_AUTOHSCROLL`) are taken away. The wheel with Shift, which a tree view ignores, scrolls it sideways:
  raw input on a thread of its own, only while File Explorer is in front, answered with `WM_HSCROLL`.
- **Opening** (`open.rs`): a resizable window that is maximized within 0.7 s after it first appears goes to its normal
  place, or to the middle of the work area if that place is as large as the screen or outside it. Windows that were
  there before us, and maximizing later, are not touched.
- **Our settings window** draws the same buttons itself; windows of our own exe are left alone.
- **Games**: nothing is asked or drawn while a program fills the screen. Windows of game engines and everything in the
  folders of Riot Games and Steam games are skipped always.
- **Undoing** (`keep.rs`): the pictures vanish with the process. What is changed on other windows is noted in
  `frames.restore` first (`<window>`, `tree <tree>`, `tree-auto <tree>`) and reset at exit, by the guard, or at the next start. Windows cannot be asked for an earlier corner
  preference, so all are reset to its default.

## Limits

- Programs that neither answer `WM_NCHITTEST` for their buttons nor draw the usual symbols, and programs running as administrator, keep their buttons.
- The snap menu does not open over the green button; Win+Z does. Our movement runs for the green button only, not for a
  double click, Win+Up or F11, which can be noticed only once they have happened.
- A program that starts maximized can be seen large for a moment before it gets its ordinary window.
- During a fast drag the buttons can trail the window by a frame.

## Trying it

`cargo run --example window` is a program with its own title bar, with `page` one that only draws its buttons, with `silent` one without a hint.
Wine delivers no window events between programs, so build with the feature `poll` there.

Measured on Windows 11 (2026-12-29): Discord, Razer Synapse and Medal answer nothing; Opera, Spotify, Terminal, Claude and
Notepad answer themselves, File Explorer through a child window. Another process may set the corner preference and the
transitions. Not yet tried there: the movements, snapped windows, drawn buttons, glass, the folder tree, opening.
