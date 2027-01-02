# Ultra Saver

Words of the song that plays, large over the whole screen, while nobody is at the computer. Part `--saver` of the one
program; off until the user turns it on (Settings › Screen saver). It is not the lock screen of Windows: a program cannot
replace that one, and this one asks for no password.

| Argument | What it does |
| --- | --- |
| `--saver` | waits; ends at once where `saver` is not `1`. A new one takes over from a running one |
| `--saver --now` | shows it at once, by the running one if there is one. Where nothing plays it shows a made-up song |

The keys `saver`, `saver_after`, `saver_awake` and `lyrics` are in `../settings/README.md`.

**It comes** when there was no key and no movement of the mouse for `saver_after` minutes and a player Windows knows
(Spotify, browsers, ...) plays. Not while a program asks Windows to leave the screen on (a film, a call with a picture,
a presentation), not while the program in front fills its screen, and not while Windows is locked.

**It goes** with any key but those for sound and players, with a click beside the buttons, when another window takes the
keyboard, when the music has been paused for 40 s, when Windows is locked and when the screen goes off. Moving the mouse
only brings out the buttons. The key that closes it does not reach the program behind, as long as Windows gives us the
keyboard; where it does not, any input closes it.

- **Words** have times only for whole lines (`../island/src/lyrics.rs`, lrclib.net), so when each word lights up is an
  estimate by its length. Without words, before the first line and in long pauses the title stands there.
- **Places** of the words: `src/words.rs` tries all ways to break a line into rows of the same width and takes the one that
  fills the screen best; some lines are a poster instead, with a large last word. It runs anywhere (`cargo test`).
- **Ways**: the lines lie on one large sheet (`route` in `words.rs`) and the view travels from one to the next, by turns to
  the right, left, down and up, never straight back and never over a line still seen. A word comes from the side of its line.
- **Colours** come from the cover: two of them, mixed into the words as far as these stay light enough to read (tested for
  all hues). A grey cover keeps its faint tone, without one it is violet. From song to song they blend.
- **The bars** in the player are made up from the name of the song, only those at the present moment move with the sound.
- **Screens**: the words are on the main one, the others get the soft colours, drawn only while these change.
- **Work**: waiting it looks at the clock once a minute, and every 2 s once it is nearly time. Shown it draws 60 pictures a
  second, the soft colours at a quarter of the size. Everything wanders by a few pixels for the sake of OLED screens.
- `saver.log` has only errors, never names of songs.

Files: `app.rs` when it comes and goes, windows, `scene.rs` the song, its lines and the player, `paint.rs` Direct2D. The
letters are outlines of Outfit (SIL OFL, `assets/OUTFIT.txt`, made by `assets/font.py`); for other scripts Windows picks a
font.

`UltraSaver --shots <folder> [width height from to pictures-a-second]` with the feature `shots` draws the made-up song into
files. Wine draws shapes without smooth edges; draw twice as large and make it smaller.

Not tried: real players, more screens, and how it looks on a real Windows with a graphics card.
