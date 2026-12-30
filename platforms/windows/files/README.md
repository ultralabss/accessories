# Ultra Files for Windows

Our own file manager, between Finder and File Explorer. In the single exe it is `UltraAccessories.exe --files [where]`,
a process that runs only while a window of it is open.

`where`: `home` (default), `recents`, `apps`, `pc`, `desktop`, `downloads`, `documents`, `pictures`, `music`, `videos`
or the path of a folder. `--files --select <path>` opens the folder of a file or folder with it selected. A start while it runs opens one more window there.

## Parts

- `src/window.rs`: windows (Tauri 2), the commands the page may call, `icon://` for pictures
- `src/shell.rs`: what the shell of Windows does: icons, opening, its own menu, dragging, clipboard
- `src/ops.rs`: copy, move, rename, bin, with progress, stop and undo, through `IFileOperation` without its windows
- `src/apps.rs`: Start's list joined with the registry's uninstall entries and Store packages
- `src/places.rs`: folders, drives, clouds, Linux, recent files, search below a folder, watching a folder
- `src/model.rs`: everything that needs no Windows, with tests
- `ui/`: the page. `columns.js` has folders side by side, `drag.js` has the pointer on the files, `glass.js` has the liquid glass, menus and questions, `pages.js` what stands in the window, `app.js` the rest

The window is made in `../settings/src/main.rs`, which embeds `tauri.conf.json` and the page. Its rights are in
`../settings/capabilities/files.json`. The font comes from `../settings/ui/font`.

## How it works

- Only what is in view exists as elements, so a folder with 20 000 files opens like a small one.
- Liquid glass: Windows blurs the desktop behind the window (acrylic, off with transparency off in Windows). Then the page lays the blurred wallpaper under itself,
  in the place it has on the desktop (`wall`), unless `win_glass` is 0. Menus and
  questions bend what is under their rim with a displacement map made for their size (`lens`).
- Recents reads Downloads, Desktop, Documents, Pictures, Videos and Music itself and adds what Windows remembers as opened.
  It needs no index and skips folders of projects (`.git`, `node_modules`).
- Uninstalling: a program is matched with its registry entry by name, icon or folder, and only if exactly one fits;
  otherwise the button is off. Ours is the only question where the uninstaller has a quiet way, else its own window
  follows. It is gone when its entry is gone.
- Icons of a folder lie as `lay` says: `snap` (default, each in a cell of the grid), `none` (anywhere) or `sort`. As long as
  nothing was moved they lie in rows; the first move writes down the place of every icon (`places.json`, column and row by
  name), and the canvas reaches as far as they lie. What is new takes the first free cell. "Clean up" forgets the places.
- Columns (`ui/columns.js`, Ctrl+3, offered beside the list) are saved on the place of the sidebar a folder lies in and hold
  for all below it. One column has the focus and is what `view.files`, `view.items` and `tab().at` mean; `tab().open` is the
  deepest open folder, `here()` the one the path shows. While the mouse button is down no column opens or closes.
- A click on a folder in the path waits 230 ms, because a double click there types the path instead.
- Dragging inside the window is the page's own (`ui/drag.js`): pictures under the pointer, folders that open under resting
  files, scrolling at the edges, Escape. Past the edge of the window Windows drags, so files can go to any program. Dropping: within one drive it moves, else copies;
  Ctrl copies, Shift moves. A folder dropped between the pins is pinned.
- Undo takes back copying, moving, renaming, new folders and the bin, up to 50 steps, until the last window closes.
  Replaced files and those deleted for good do not come back.

## Settings

`%APPDATA%\Ultra Accessories\files.json`: pins (an id or a path), closed parts, look per folder, sizes, hidden files.
`places.json` beside it: where icons were put.
From `island.cfg` it reads `lang`, `accent`, `settings_theme`, `win_mac` and `win_buttons`.

## Checks

- `cargo test` on any system; with `--target x86_64-pc-windows-gnu` also file operations on made-up files in the temporary
  folder. Wine has no file operations, there they are skipped.
- `node tests/page.js`: the page on sample data in Chromium (Playwright). `ui/index.html` also opens in a plain browser
  with `?at=apps` and the like.
- `node tests/window.mjs <exe>` on Windows: the real window, without showing it.
