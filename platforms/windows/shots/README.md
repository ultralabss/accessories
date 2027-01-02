# Ultra Shots

Pictures of the screen: an area, a window or the whole screen, marking up, and the text in them. Part `--shot` of the
one program; nothing of it runs in the background. Pictures and their text stay on the computer.

| Argument | What it does |
| --- | --- |
| `--shot area`, `window`, `screen`, `text` | freezes the screen and lets the user choose; the kinds can be switched while choosing |
| `… --wait 350` | waits first (ms), until a panel of ours is gone |
| `--shot screen --now` | the screen with the pointer, without choosing |
| `--shot --edit <path>` | the editor for any picture |
| `--shot --pin <path>` | the picture over other windows |
| `--shot --read <path>` | the text of a picture into the clipboard |

Started by the shortcut and Print Screen (`helpers/src/shot.rs`), the tile in the control center (`bar/src/apps.rs`) and
the settings page (`settings/ui/shots.js`). Win + Shift + S is taken from Windows by a
keyboard hook in the helpers (`shot_win`) and given back when it is off, over a full-screen program and while a Riot game runs. Keys (`shot…`) are in `../settings/README.md`.

A finished picture goes to the clipboard and a file, then to the island with `WM_COPYDATA` (`island/src/news.rs`): `0x5501`
a path, `0x5502` copied text, `0x5503` no text found. The island answers 1, or 2 when it is hidden by a full-screen game.
Without an island the editor opens. While choosing, our other parts keep out of the picture: they get
`UltraAccessories.Shot` just before (`island/src/snap.rs`).

- `pick.rs`, `paint.rs`, `card.rs`, `words.rs` compute and draw without Windows, so `cargo test` runs them anywhere.
- `overlay.rs` the choosing, `screen.rs` what is on the screen, `pin.rs` pinned pictures, `ocr.rs` Windows' own text recognition.
- `window.rs` and `ui/` the editor. `node tests/page.js [folder]` tests it in Chromium (`playwright`), `--only=<text>` one test.

Saving replaces only screenshots of ours; any other picture gets a new file beside it. Blur is part of the saved picture
and cannot be taken back, but the picture from before stays in the clipboard history.

## Limits

- No long scrolling screenshots yet.
- HDR colours come out as Windows gives them to GDI; protected video and games in exclusive full screen are black.
- A window with an anticheat, or one closed by the app lock, is taken only as it lies on the screen.
- Slovak letters need a component of Windows, which the editor and the settings page offer to add.
- Tried only under Wine and in Chromium: not on real Windows, with several monitors, the text recognition or the glass.
