# Ultra Text for Windows

Our own editor of text files: notes, data, settings, logs and code. In the single exe it is
`UltraAccessories.exe --text [paths]`, one process with one window. Every further start adds its files as tabs.

## Parts

- `src/types.rs`: which files are ours, whether the editor is on (key `text`), and `edit(path)`, which opens one. It needs
  nothing but std, so the file manager, dock, search and island include it with `#[path]`
- `src/encode.rs`: bytes to text and back. A file keeps its encoding and line ends
- `src/shape.rs`: what is in a text: trees, tables, errors with their place, and formatting; `json.rs`, `yaml.rs`, `xml.rs`
- `src/markdown.rs`: Markdown as a page
- `src/session.rs`: open tabs (`text.json`) and unsaved texts (folder `text`), both beside `island.cfg`
- `src/defaults.rs`: our entries among the programs of Windows, through `../files/src/defaults.rs`
- `src/window.rs`: the window (Tauri 2) and the commands the page may call
- `ui/`: the page. `app.js` tabs, saving, menus; `views.js` tree, table, page; `bridge.js` the calls to the program and
  sample files for a plain browser; `editor.js` is built, see below
- `editor/`: CodeMirror 6 (MIT) with our colours. `npm ci && npm run build` writes `ui/editor.js` and `THIRD-PARTY.md`

Colours, menus and questions are those of the file manager (`../files/ui`). The window is made in `../settings/src/main.rs`,
its rights are in `../settings/capabilities/text.json`.

## How each type is shown

- JSON, JSONC, JSON Lines, YAML, TOML: text or tree
- CSV, TSV: table that can be sorted, or text. The table does not change the file
- Markdown: page, text, or both side by side
- Logs: coloured by level, follow the file while it grows
- The rest: text in the colours of its language

Formatting: JSON, JSONC (comments stay), XML, YAML, TOML. The YAML and TOML formatter compares the content before and after
and changes nothing if it would differ. There is none for programming languages.

HTML, CSV, SVG and scripts open with their own program by a double click and with us through "Open with".

## Safety of texts

- Saving writes a new file beside the old one and swaps them. A file changed by another program since is not written over
  without a question
- Closing the window keeps unsaved texts and brings them back; closing a tab asks
- Files over 48 MB are shown in part and cannot be changed
- HTML inside Markdown is shown as text, pictures only from the disk beside the file, links never start a program

## Checks

- `cargo test` anywhere; `window.rs` and `defaults.rs` need Windows or Wine (`--target x86_64-pc-windows-gnu`)
- `cargo build --example shape && node tests/page.js` runs the page in Chromium with the real answers of the program
- `tests/window.mjs` drives the real window on Windows; the workflow of the settings runs it
- Not tried on a real Windows yet: Windows' windows for choosing files, dragging files in, the page of the default apps
