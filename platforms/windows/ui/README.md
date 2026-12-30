# Shared controls

How windows of ours look, whatever they are made with: [DESIGN.md](DESIGN.md).

Liquid glass buttons, tiles, switches, sliders and list rows for every Windows part of Ultra
Accessories. New controls belong here, not in the part that needs them first.

`controls.rs` is included by a crate that already shares the bar's `draw.rs`, `surface.rs` and
`icons.rs`:

```rust
#[path = "../../ui/controls.rs"]
mod controls;
```

## How it works

- `Feels<K>` holds the state of all buttons of a panel by any `Copy` key: `press`, `on` and
  `hover`, each a spring from 0 to 1. Call `down(key)` when the button goes down, `up()` when it is
  let go, and `step(dt, reduced, (key, is_on) of every button, key under the pointer)` once per
  frame. It returns true while something moves.
- `Kit { i, view, c, a }` draws with an `Ink`, the panel's view, the text colour and the opacity.
  Rectangles are `[x, y, width, height]` in dips of the panel.
- Glass comes in two kinds. Loose tiles over a blur: `glass(..)` gives a `Tile`, a list of them (32
  at most) goes to `Surface::frame_tiles` with `boxed` 0. Inside one box of glass: use
  `Surface::frame`; buttons in it are glass of their own (see below).
- Between the two it is liquid: with `boxed` on its way from 0 to 1 the tiles swell, run together
  and become the box, and the other way round. Keep passing the tiles, stretched to the present
  size of the panel, and let the old contents go before the new ones come (`Pop::draw`).

| Function | What |
| --- | --- |
| `wide` | Icon in a disc that switches, the rest of the tile opens more; arrow on hover |
| `plain` | Looks like `wide`, but all of it is one switch and there is no arrow; for what has no menu of its own |
| `small` | Icon over a name, `SMALL` high, the whole tile takes the accent colour. The name wraps to two rows, the icon stays at the same height; a longer one ends in dots and shows in full under the pointer |
| `cell` | A tile like in the control centre of Windows: icon, or icon and arrow as two buttons, name below; what is on is light with the icon in the accent colour |
| `thick` | A slider with a thick track, plain at rest, a wide bubble of glass while held; `slid` for the pointer |
| `bare` | An icon alone that lights up under the pointer |
| `slider` | Name and what is chosen in the first row, icon, track and icon in the second; `slides`, `slid`, `track` for the pointer |
| `level` | The volume of one thing among many, `LEVEL` high: name, note, track, and an arrow if there is more; the caller draws a picture at `portrait` |
| `round` | Round icon button inside a box, also switched on or not usable yet |
| `switch` | 44 x 26 |
| `contact` | A device or a person to choose: large round glass, name and note below, progress as a ring; `CONTACT` high |
| `digit` | Field for one digit of a code, 44 x 56; the digit pops in and out with `on`. The ring around the next one is drawn by the caller, as it glides |
| `button`, `main_button` | Plain and in the accent colour |
| `back` | Round arrow back, 28 x 28 |
| `row` | Line of a list with icon, name and note or tick |

## Glass in the glass

While the contents are drawn, `i.g.piece(rect, radius, colour, fill, glow, opacity)` notes a piece
of glass that lies under everything written, and `i.g.bubble(rect, radius, opacity)` a clear bubble
over it that bends what it covers. The renderer adds them to the frame, 32 at most. All buttons of
`Kit` use them; `POUR` is how much colour goes into tinted glass.

A switch or slider shows its white knob at rest and a bubble while it is held (`press`). A switch of
the size `SWITCH` can be dragged too: `Feels::pull` while it is held, and on release it is on if the
pointer is past the middle (`Pop::press`, `step` and `release`).

## Rules

- Colour: `draw::accent()`, which follows Windows, and `draw::on_accent()` on top of it. What is switched on takes `draw::active()` and `draw::on_active()`: the same, but blue where Windows is set to a grey, as grey looks switched off.
- Tiles have a radius of `ROUND` (18) and `GAP` (8) between them; panels have 24 to 28 and 12 of padding.
- A click presses in and springs back past its size (stiffness 620, damping 17), as on the island.
- Switching on: the accent colour is poured into the glass, which stays clear enough to see through. Arrows only on hover, fading slowly.
- An icon that switches and a tile that opens are two buttons; the smaller one comes first in the
  list of places.
- With animations off in Windows pass `reduced`, everything then jumps to its end.
- Switches that Windows carries out slowly go through `bar/src/wants.rs`: the last click shows at once, Windows is asked after a pause of 300 ms, for one change at a time.
- Pointer: `ui/pointer.rs` (`shape` and `answer` for `WM_SETCURSOR`), a hand over everything that can be clicked, a text cursor over text fields.
- Our own programs: names and icons in `own.rs` and `apps/` (drawn by `apps/make.mjs`). Use these for a new window, never the name of the exe.
