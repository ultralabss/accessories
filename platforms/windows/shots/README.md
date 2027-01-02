# Ultra Shots

Pictures of the screen: an area, a window or the whole screen, marking up, and the text in them; and videos of the same.
Part `--shot` of the one program; nothing of it runs in the background. All of it stays on the computer.

| Argument | What it does |
| --- | --- |
| `--shot area`, `window`, `screen`, `text` | freezes the screen and lets the user choose; the kinds can be switched while choosing |
| `… --wait 350` | waits first (ms), until a panel of ours is gone |
| `--shot screen --now` | the screen with the pointer, without choosing |
| `… --video` | begins with a video instead of a picture |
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

## Videos

The bubble under the island chooses a picture or a video (`V`), then of what. The process that chose also records: its
window `UltraRecord` is there from the choice until the file is given away, and a second `--shot` only stops it.

- `record.rs` the window, the thread and Windows.Graphics.Capture; `encode.rs` Media Foundation (`.mp4`, H.264 and AAC);
  `sound.rs` what the computer plays and the microphone; `stand.rs` a small bar where no island runs.
- `track.rs` computes time, pauses, sizes, sound and colours without Windows.
- An area is the part on the monitor with most of it, with a red line just outside. A window is recorded by itself, also
  behind others, in the size it had first; its closing ends the video. What the app lock holds is not recorded.
- Ways are tried in turn: the encoder of the graphics card, the one of Windows, and all by the processor (then 30 a second at most).
- Files go to Videos, `Nahrávky obrazovky`, and to the clipboard as a file. Nothing limits their length but the disk.

Registered message `UltraAccessories.Record`. To `UltraIslandInput` on each change: `WPARAM` 0 none, 1 recording, 2 paused,
3 being saved, `LPARAM` the recorded milliseconds. To `UltraRecord`: 0 tells the state again, 1 pauses or goes on, 2 stops.
The finished video is `WM_COPYDATA` `0x5505`, `path\nseconds`.

`tests/record.ps1` records a real screen; `.github/workflows/windows-record.yml` runs it.

## Limits

- A monitor in HDR gives colours as Windows changes them for it. Windows 10 draws its yellow line around what is recorded.
- Over a full-screen program Win + Shift + S stays with Windows and the island hides, so a recording is stopped after leaving it.

- No long scrolling screenshots yet.
- HDR colours come out as Windows gives them to GDI; protected video and games in exclusive full screen are black.
- A window with an anticheat, or one closed by the app lock, is taken only as it lies on the screen.
- Slovak letters need a component of Windows, which the editor and the settings page offer to add.
- Tried only under Wine and in Chromium: not on real Windows, with several monitors, the text recognition or the glass.
