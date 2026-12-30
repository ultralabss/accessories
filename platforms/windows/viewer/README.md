# Ultra View for Windows

Our own viewer of pictures and player of videos. In the single exe it is `UltraAccessories.exe --view <path>`, a process
that runs only while a window of it is open. A start while it runs shows the file in the window that is open.

## Parts

- `src/types.rs`: which files are ours, whether the viewer is on (key `viewer`), and `view(path)`, which opens one. It needs
  nothing but std, so the file manager, dock, search and island include it with `#[path]`
- `src/defaults.rs`: our entries among the programs of Windows, and the way back to the former program
- `src/media.rs`: `media://` hands files to the page in parts; what WebView2 cannot read goes through Windows' own codecs (WIC)
- `src/window.rs`: the window (Tauri 2) and the commands the page may call
- `src/model.rs`: everything that needs no Windows, with tests
- `ui/`: the page. `picture.js` zoom, dragging and turning, `video.js` the player and subtitles, `viewer.js` the rest,
  `bridge.js` the calls to the program and sample files for a plain browser

Colours, menus, questions and icons are those of the file manager (`../files/ui/style.css`, `glass.js`, `icons.js`), light or
dark as set. Videos and the full screen are always dark. The window is made in `../settings/src/main.rs`, its rights are
in `../settings/capabilities/viewer.json`.

## The default app of Windows

Since Windows 10 only the user can choose what opens a type of file, and Windows 11 guards that choice with a driver. We do not
go around it. `defaults::enter` registers "Ultra View" for this user only; `defaults::ask` opens our own page among the
default apps, where the user confirms each type (Windows 11 from 21H2 with updates, else the general page). Our own parts
do not need that: they open the viewer directly.

Switched off, our parts open files as before. A type the user has given to us in Windows stays ours there, because only the
user can change that, so `--view` then hands the file on to the program that opened it before, or lets the user choose.
An uninstaller must call `defaults::leave(true)`.

## What it opens

- By WebView2: JPEG, PNG, GIF, WebP, AVIF, BMP, ICO, SVG; MP4, M4V, MOV, WebM, MKV as far as it has the codec
- By the codecs of Windows, turned into JPEG for the page: HEIC, TIFF, JPEG XL, raw photos. HEIC and HEVC may need free or paid
  extensions from the Microsoft Store; the page then says so and offers them. We ship no codecs
- AVI, WMV and MPG are not ours, they stay with the program that has them

"Edit" and "Copy text" in the menu start `../shots` (`--shot --edit`, `--shot --read`), which writes a new file beside any
picture that is not one of our screenshots. SVG and GIF have neither.

Turning a JPEG is saved without loss, by its orientation tag. Files go to the bin only; where a drive has none the page asks
first. The place in a video is kept in `viewer.json` beside `island.cfg`. The order of files is that of the file manager.

## Checks

- `cargo test` runs `model.rs` anywhere; the rest needs Windows or Wine (`--target x86_64-pc-windows-gnu`)
- `node tests/page.js` runs the page in Chromium with sample files (needs Playwright and ffmpeg)
- `ULTRA_VIEW_QUIET=1` keeps the window off the screen
- Not tried on a real Windows yet: playback in WebView2, HEIC and HEVC, the page of the default apps, the clipboard

Icons are from Lucide (ISC), as in the file manager.
