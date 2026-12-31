# Animations of the README

Nobody records a screen here. The parts draw their scenes with their own code and sample data, frame by frame, so after a change of the look one command makes all the animations new, and they never show anybody's computer.

```
npm install --no-save playwright && npx playwright install chromium
node scripts/media/media.mjs                 # all, into docs/media
node scripts/media/media.mjs island files    # only these
node scripts/media/media.mjs glass --stills  # one picture instead, quick, into docs/media/stills
```

It also needs Rust and ffmpeg; on Linux wine, xvfb, mingw-w64 and `rustup target add x86_64-pc-windows-gnu`. `--out folder` puts the results elsewhere. `docs/media/stills` is only for looking and is not committed.

| File | Content |
| --- | --- |
| `scenes.mjs` | **the list of animations**, one entry each |
| `media.mjs` | builds the parts, runs the scenes, packs them as WebP |
| `pages.mjs`, `stage.html` | a page of ours in a window over the wallpaper, and the pointer |
| `wall.svg`, `art.html` | wallpaper, cover and file icons, all our own |

## A new feature

1. A line in [docs/FEATURES.md](../../docs/FEATURES.md), and one in the table "Everything else" of the [README](../../README.md). For most features that is all.
2. If it deserves an animation, add a scene as below, run `node scripts/media/media.mjs <name>` and give it a section in the README:

   ```html
   <p align="center"><img src="docs/media/<name>.webp" alt="what happens in it" width="100%"></p>
   ```

### A window made of HTML (files, settings, viewer, screenshots)

Only an entry in `scenes.mjs`. The page runs on the sample data of its `backend.js` or `bridge.js`.

```js
tabs: {
  size: [1280, 800], url: "files/?glass", at: [47, 24, 820, 523], for: 2,
  async play(s) {
    await s.click(row(s, "Downloads"));  // or a selector, or [x, y] in the window
    await s.wait(1);
    await s.key("Space");
  },
},
```

`click`, `to`, `drag`, `key`, `type` and `wait` (seconds) move the pointer and the time. The sample data is Slovak: new words that are seen go into `WORDS` in `pages.mjs`.

### A part drawn in Rust (island, bar, search, switch, widgets)

Add a scene to its `src/film.rs` and name it in `scenes.mjs`: `native: [[folder, scene, film]]`. A scene is a loop that moves the real springs by `DT`, draws as the program does, and hands the picture to `Film` ([ui/film.rs](../../platforms/windows/ui/film.rs)):

```rust
let mut film = Film::new(dir, scene, scene, 1.4); // pixels of one dip
while film.t() < 6.0 {
    // set the targets of the springs by film.t(), step them by DT, draw
    film.put(&pixels, width, (left, top));
    film.arrow(hand(film.t(), &stops));
    film.next();
}
```

A part without `film.rs` takes it over from `switch`, the shortest one: the two `mod` lines in `lib.rs` and the argument `--film`.

## Rules

- No real names, computers or addresses, and no icons, pictures or names of other companies.
- It begins and ends at rest, so that the loop has no jump. 5 to 12 seconds, under 2 MB.
- Show what the program does. What it cannot do yet does not belong into a scene.
