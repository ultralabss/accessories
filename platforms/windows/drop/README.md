# Ultra Drop for Windows

Sends files to devices on the same network and receives theirs, like AirDrop, under our own name. In the single exe it
is `UltraAccessories.exe --drop [files or folders…]`; `--drop --background` waits hidden for others and ends at once
where it is switched off. A second start hands its files to the running one and brings it to the front.

Who can be reached:

| Device | How |
| --- | --- |
| any device with our app (today Windows) | shows up by itself |
| a phone or Mac, until our app exists there | "QR pre telefón": the camera opens a page in the browser, both directions |

Real AirDrop is not offered. It runs over Apple's own radio link (AWDL), which Windows cannot speak. The way around it
over the ordinary network (`BrowseAllInterfaces` on the Mac) is closed: the project Veer (MIT,
github.com/TheLastOxygen/veer, `docs/PROTOCOL.md`) tried it with macOS 26.2, where the Mac finds the computer and then
drops everything that did not come over that link, and offers nothing on the network itself. An iPhone never did.

## Rules

- Nothing is received without a yes on this computer. There is no setting for "always".
- Everything is encrypted. Between apps it is TLS 1.3 with the keys of both devices; the browser page
  is plain HTTP, as nobody can vouch for a local address, so its contents are ChaCha20-Poly1305 with a key that is only
  in the QR code, behind `#`, which browsers do not send.
- Files go to Downloads, never over another file, and carry the mark of a download, so Windows warns before a program.
- It never takes the keys away from another program, and a question waits while a game or film has the whole screen.
- Off until it is opened for the first time (key `drop` of `island.cfg`).

## How it works

- `src/device.rs`, `src/account.rs`: this computer as a device, and the account it may belong to (below).
- `src/wire.rs`, `src/engine.rs`: our own protocol (below). Addresses of the network are asked one by one if nobody
  answers for 3 seconds, and only while the window is open.
- `src/web.rs`, `web/page.html`: the page for phones. It exists only while the QR page is open or something is moving.
- `src/tls.rs`: certificates are not signed by anybody; a device is its fingerprint, checked on each connection.
- `src/names.rs`: names from others become safe file names.
- `src/panel.rs`, `src/view.rs`: the window. The renderer is let go while it is hidden.

### Between two devices

Everything is JSON. A device says hello over multicast (239.255.76.85, UDP 45177) with
`{"ultra":1,"id","name","kind","port"}`; `kind` is `desktop`, `laptop`, `mac` or `phone`. Whoever hears it calls back at
that port. From there on it is HTTPS where both sides must show a certificate, and a device is the SHA-256 of its own:

| `POST /ultra/1/…` | Body | Answer |
| --- | --- | --- |
| `hello` | the same as over multicast | the same about the other one |
| `offer` | `{"from": hello, "files": {key: {"name","size"}}}` | after the user's yes `{"session","files": {key: token}}`; 403 no, 409 busy |
| `file?session=&file=&token=` | the bytes | 200 |
| `stop?session=` | | 200 |
| `pair` | `{"from": hello, "msg"}` | `{"msg","proof"}`; 404 when no code is shown |
| `paired` | `{"proof"}` | 200, both trust each other now |
| `forget` | | 200, the other one is no longer trusted here |

If port 45177 is taken, another one is used, which others learn from the hello. A change that older versions would not
understand gets a new number in `ultra` and in the path.

### Trust by a code

"+" in the window: one device shows six digits ("Zobraziť môj kód"), the user writes them on the other ("Pridať podľa
kódu"). `src/engine/pair.rs`. Whoever shows a code says so in its hello (`"code": true`), so the other one finds it by
itself. The digits are never sent: both sides run SPAKE2 (crate `spake2`, Ed25519 group) with them and with the
fingerprints of both certificates, and each proves the result with HMAC-SHA256 over `shows` or `writes`. So somebody on
the network has one guess for each attempt and cannot stand in between. A code is good once, for 2 minutes and 5
attempts, and only while the window shows it. The crate says of itself that nobody has audited it.

Trusted devices are kept in `trusted.json`, come first and are marked "Dôveryhodné" whenever they are on the same
network; no account or server is needed. They still ask before they receive.

## The device and the account

After the install this computer becomes a device: `device::me()` makes it once, everybody else only reads it.

| Function | |
| --- | --- |
| `device::look()` | name and kind, also before the device exists; writes nothing |
| `device::me()` | the device, made if missing |
| `device::rename(name)` | other name (up to 40 characters); tells the parts that run |
| `device::prove(challenge)` | certificate and signature for a server |
| `account::state()` | the account with its devices, `None` while nobody is signed in |
| `account::save(account)` | what the server answered |

In `%APPDATA%\Ultra Accessories`: `device.json` (`id`, `name`, `kind`, `created`), `device.key` (certificate and key,
tied to the Windows account by DPAPI, so a copied folder is not the same device), `account.json`.

Sending works without an account. With one, devices of the account are trusted too, without a code; what counts is
the proven `id`, not the name.

Signing in is not here yet, as there is no server for it. It has to offer, for a signed-in user:

1. a challenge: random, for one use, valid for some minutes
2. adding a device: `{"certificate","signature","name","kind"}`. It checks the signature (ECDSA P-256 with SHA-256, ASN.1,
   hexadecimal) over `Ultra Accessories device`, a line feed and the challenge, with the key in the certificate; `id` is
   the SHA-256 of the certificate (DER), hexadecimal in capitals
3. the list of devices with name and picture of the account, in the form of `account.json`:
   `{"name","picture","devices":[{"id","name","kind"}]}`
4. renaming and removing a device

Adding a device that is there already (the same `id`, after signing in again) updates it and does not count twice.
Removing one also ends its sign-in. `name` has up to 40 characters; an unknown `kind` is stored as it came.

The private key never leaves the computer. It only signs: to encrypt what the user owns, each device later gets a second
key for that, signed by this one, so the server cannot put in a key of its own.

## Build and checks

As the other parts: `cargo build --release`, from Linux with `--target x86_64-pc-windows-gnu`.

- `cargo test`: two engines send to each other over the loopback, strangers, names, HTTP, the page's side of the server.
- `node tests/page.mjs` (with `LANG=C.UTF-8`): the page in Chromium, both directions.
- `cargo run --example try -- <folder> [files…]`: the engine without a window, to try against the window or a phone.
  `CODE=show` shows a code, `CODE=123456` writes one.
- Feature `shots`, `--shots <folder>`: draws all pages over `dark.png` and `light.png` of the folder.
- Wine 9 runs the window with a stand-in `magnification.dll` and `LANG=C.UTF-8`.

Not tried: real Windows, two real computers, Safari. `drop.log` in `%APPDATA%\Ultra Accessories` never has names of files or
devices.

Windows asks once whether to let the program through its firewall. Without that others cannot reach this computer, but
sending to devices that were found still works.
