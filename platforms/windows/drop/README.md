# Ultra Drop for Windows

Sends files to devices on the same network and receives theirs, like AirDrop, under our own name. In the single exe it
is `UltraAccessories.exe --drop [files or folders…]`; `--drop --background` waits hidden for others and ends at once
where it is switched off. A second start hands its files to the running one and brings it to the front.

Who can be reached:

| Device | How |
| --- | --- |
| Windows with our app | shows up by itself |
| anything with the free app LocalSend (Mac, iPhone, Android, Linux, Windows) | shows up by itself while LocalSend is open |
| a phone or computer without any app | "QR pre telefón": the camera opens a page in the browser, both directions |

Real AirDrop is not offered. It runs over Apple's own radio link (AWDL), which Windows cannot speak. The way around it
over the ordinary network (`BrowseAllInterfaces` on the Mac) is closed: the project Veer (MIT,
github.com/TheLastOxygen/veer, `docs/PROTOCOL.md`) tried it with macOS 26.2, where the Mac finds the computer and then
drops everything that did not come over that link, and offers nothing on the network itself. An iPhone never did.

## Rules

- Nothing is received without a yes on this computer. There is no setting for "always".
- Everything is encrypted. Between apps it is TLS with a certificate made on first use (`drop.pem`); the browser page
  is plain HTTP, as nobody can vouch for a local address, so its contents are ChaCha20-Poly1305 with a key that is only
  in the QR code, behind `#`, which browsers do not send.
- Files go to Downloads, never over another file, and carry the mark of a download, so Windows warns before a program.
- It never takes the keys away from another program, and a question waits while a game or film has the whole screen.
- Off until it is opened for the first time (key `drop` of `island.cfg`).

## How it works

- `src/wire.rs`, `src/engine.rs`: the open protocol of LocalSend, version 2 (multicast 224.0.0.167:53317, HTTPS on 53317),
  written from its description. No code of LocalSend is used. Addresses of the network are asked one by one if nobody
  answers for 3 seconds, and only while the window is open.
- `src/web.rs`, `web/page.html`: the page for phones. It exists only while the QR page is open or something is moving.
- `src/tls.rs`: certificates are not signed by anybody; a device is its fingerprint, checked on each connection.
- `src/names.rs`: names from others become safe file names.
- `src/panel.rs`, `src/view.rs`: the window. The renderer is let go while it is hidden.

LocalSend that runs on the same computer holds the port; ours then takes another one, which others learn from our hello.

## Build and checks

As the other parts: `cargo build --release`, from Linux with `--target x86_64-pc-windows-gnu`.

- `cargo test`: two engines send to each other over the loopback, strangers, names, HTTP, the page's side of the server.
- `node tests/page.mjs` (with `LANG=C.UTF-8`): the page in Chromium, both directions.
- `cargo run --example try -- <folder> [files…]`: the engine without a window, to try against the window or a phone.
- Feature `shots`, `--shots <folder>`: draws all pages over `dark.png` and `light.png` of the folder.
- Wine 9 runs the window with a stand-in `magnification.dll` and `LANG=C.UTF-8`.

Not tried: real Windows, real LocalSend, Safari. `drop.log` in `%APPDATA%\Ultra Accessories` never has names of files or
devices.

Windows asks once whether to let the program through its firewall. Without that others cannot reach this computer, but
sending to devices that were found still works.
