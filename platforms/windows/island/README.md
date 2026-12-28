# Ultra Island

Dynamic Island for Windows 11: now playing, volume, battery, clock and timer, in a Liquid Glass or a Solid style.

## Build

On Windows: `cargo build --release`

From Linux: install `gcc-mingw-w64-x86-64`, then
`rustup target add x86_64-pc-windows-gnu && cargo build --release --target x86_64-pc-windows-gnu`

## Source

- `main.rs` windows, input, states and animation
- `view.rs` layout and drawing of every state
- `gfx.rs`, `glass.hlsl` Direct3D/Direct2D renderer and the glass shader
- `capture.rs` desktop behind the glass (Desktop Duplication)
- `media.rs`, `audio.rs` media session, volume and output level
- `shots.rs` renders all states to files: `cargo run --features shots -- <folder>` (needs `dark.png`, `light.png`, `photo.png`)

Settings and the log are in `%APPDATA%\Ultra Accessories`.
In the glass style the island is excluded from screenshots, because it has to read the desktop behind itself.
