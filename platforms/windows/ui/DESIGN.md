# The look of our windows

The user's decision (2026-12-30): every window and app of Ultra Accessories looks like our file manager. The original is
`../files/ui` (`style.css`, `glass.js`, `icons.js`); `../settings/ui/style.css` is the same look with form controls.
Copy the tokens from there, names included, instead of choosing new ones. What is drawn without a web page
(`controls.rs`) uses the same values.

## Colours

| Token | Light | Dark | For |
| --- | --- | --- | --- |
| `--window` | `#f6f6f7` | `#1e1e1f` | behind the content |
| `--side` | `#ececee` | `#262628` | sidebar |
| `--card` | `#fff` | `#29292b` | boxes |
| `--field` | black 5.5 % | white 8 % | search, pills, tracks of rings |
| `--hover` | black 4.5 % | white 6 % | under the pointer |
| `--edge` | black 7 % | white 8 % | hairline of a box |
| `--text`, `--dim` | `#1d1d1f`, `#6e6e73` | `#f0f0f2`, `#98989d` | |
| `--red` | `#e5352b` | `#ff5a50` | delete, full |

- `--accent` is the colour of Windows. A grey one becomes `#3478f6` (`vivid`), light ones get dark text (`--on`).
- Orange `#ff9f0a` is a warning, green `#30d158` is connected or fine. No other colours; icons have none of their own.
- The theme follows `settings_theme`: light, dark or that of Windows.

## Glass

The user's decision (2026-12-30): the colours are always the same dark blue and violet, whatever the wallpaper is and whether
transparency is on in Windows. Only the sidebar is see-through.

- The light in the glass is our own (`#wall`, `data-glass`): copy it from `../files/ui/style.css`. No wallpaper any more.
- Transparency is on (Windows 11 22H2): Windows also blurs what is behind the window (`data-clear`), which shows through the
  sidebar; `--side` is then a tint of 62 %. Always through `ultra_files::backdrop(window, dark, on)` with the real theme of the
  page, never through Tauri's `set_effects`: the window itself is white and hides the blur, and a dark page becomes grey.
- Light falls on the whole pane (part of `#wall`) and along its rim (`#rim`), not on a maximized window.
- Transparency off and `win_glass` 0: the plain colours above.
- Menus, tooltips and questions are glass: gradient of three stops, blur 22 px, saturation 1.7, light along the rim, soft
  shadow. Boxes on the page are only a tint, without a blur of their own.

## Type

Inter, 13 px / 1.38, letter spacing -0.006em. Title of the window 15 px / 640, headings on a page 15 px / 660, name in a hero
21 to 22 px / 700 with -0.02em, small text 11 to 12 px in `--dim`, titles in the sidebar 11.5 px / 620. Numbers that change are
`tabular-nums`. San Francisco may not be shipped.

## Parts

- **Sidebar**, about 204 px: Mac buttons at the top left, rows 30 px high with radius 9, one-colour line icons 16 px. One mark in
  the accent colour glides between rows; it has light at the top and a glow below. No hover effect in the sidebar.
- **Toolbar**, 54 px: back and forward in one pill, round buttons, search pill, all 32 px high.
- **Boxes**: radius 16, a hero 22; hairline and a little light at the top; 10 px between them. Rows in a box 46 px.
- **Signs**: an icon on a tile, 30 to 34 px with radius 10 to 11, 56 px with radius 18 in a hero; accent at 17 % below, accent
  mixed with the text colour above.
- **Icons**: outlines only, round ends, about 1.2 px thick at 16 px.
- **Shares of a whole**: a ring with the percentage inside, orange above 88 %, red above 95 %.
- **Buttons**: grey glass with white text, 28 px high, radius 14, never in the accent colour. Only the main answer of a
  question may be coloured, red when it deletes.
- **Switches and sliders**: the knob is a bubble of clear glass while held, plain otherwise.
- **Lists to choose from**: glass, radius 16, rows 28 px with radius 10, the row under the pointer in the accent colour.
- **Rows that depend on the one above** (the user's wish, 2027-01-02): 26 px further in, joined to it by a thin line like the
  branches of a tree, two deep at most. `under(...)` in `../settings/ui/kit.js`; `leaf` is a row without a branch of its own.
- **Notes**: no long descriptions; an info icon with a tooltip.

## Movement

The user's wish (2026-12-30): solid and our own, neither cheap nor a copy of the Mac. Quick, one movement at a time, and nothing
that stops half way.

- Whatever opens, closes or changes its height is animated both ways, slow at first and then quick: `--move`, 320 to 360 ms.
  Its contents move 10 px along and fade.
- A mark that goes from place to place (sidebar, switches) starts slowly, runs off quickly, goes a hair too far (1 to 3 px, never
  more) and back: 270 to 380 ms by the distance, `--glide` in CSS, `markSide` in `../files/ui/app.js` for the sidebar, where the mark
  is also a little longer on its way.
- Pages: the old one picks up speed (100 ms), the new one goes on from there and comes to rest (340 ms, 32 px). Never both at once.
  Sideways is deeper or back, up and down follows the order in the sidebar (`stage`).
- Move only `transform`, `translate` and `opacity` where a page is made at the same time; the rest stutters.
- What appears springs a little: `cubic-bezier(.3, 1.35, .5, 1)`.
- Do not draw a part anew while it moves. Preferences saved by a window come back to it as an event if it listens through
  `getCurrentWindow().listen` (its kind is `Window`, not `WebviewWindow`); this had ended the movement of the sections.
- A press shrinks to .94 to .97 and springs back.
- Icon buttons, the search field and glass buttons also answer with light: it runs out from the pointer inside their shape and
  fades (440 to 620 ms), and the glass swells by 3 px and settles. White in the dark look, the accent in the light one. Shared:
  `glow` in `../files/ui/glass.js` with `.press` in `../files/ui/style.css`. It starts on `pointerdown`, never waits for the click.
- What opens beside something starts at once and takes the scrolling with it: one clock for the width and the row (`grow` in
  `../files/ui/columns.js`). Never first open, then wait, then scroll. Slow data come into the place that is already open.
- The whole field of a heading, row or button is pressed, not its text, and it shows that under the pointer.
- The hand cursor is over everything that can be clicked.
- Pages that take a while are read ahead; waiting is shown only where it cannot be avoided.
- `prefers-reduced-motion` turns all of it off.

## Before it is finished

Look at it dark, light, with the wallpaper below and plain, in Slovak and English, at the smallest size of the window.
