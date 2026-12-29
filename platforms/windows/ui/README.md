# Shared controls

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
  `Surface::frame`, the controls are then drawn on it without glass of their own.
- Between the two it is liquid: with `boxed` on its way from 0 to 1 the tiles swell, run together
  and become the box, and the other way round. Keep passing the tiles, stretched to the present
  size of the panel, and let the old contents go before the new ones come (`Pop::draw`).

| Function | What |
| --- | --- |
| `wide` | Icon in a disc that switches, the rest of the tile opens more; arrow on hover |
| `small` | Icon over a name, the whole tile takes the accent colour |
| `slider` | Name and what is chosen in the first row, icon, track and icon in the second; `slides`, `slid`, `track` for the pointer |
| `round` | Round icon button inside a box, also switched on or not usable yet |
| `switch` | 44 x 26 |
| `button`, `main_button` | Plain and in the accent colour |
| `back` | Round arrow back, 28 x 28 |
| `row` | Line of a list with icon, name and note or tick |

## Rules

- Colour: `draw::accent()`, which follows Windows, and `draw::on_accent()` on top of it. No fixed blue.
- Tiles have a radius of `ROUND` (18) and `GAP` (8) between them; panels have 24 to 28 and 12 of padding.
- A click presses in and springs back past its size (stiffness 620, damping 17), as on the island.
- Switching on: the accent colour grows out of the middle. Arrows only on hover, fading slowly.
- An icon that switches and a tile that opens are two buttons; the smaller one comes first in the
  list of places.
- With animations off in Windows pass `reduced`, everything then jumps to its end.
