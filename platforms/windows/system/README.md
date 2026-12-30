# System settings

Reads and changes settings of Windows for the pages "Windows" in the settings window (`../settings/ui/system.js`).
A library without its own window: `read(page)`, `set("<page>.<setting>", value)` and `open(link)`.

| Page | Changes | Opens in Windows |
| --- | --- | --- |
| network | Wi-Fi on or off, joining a known network | new networks, manual IP, proxy |
| bluetooth | on or off, removing a device | pairing |
| display | resolution, refresh rate, scale, rotation, HDR | night light, arrangement |
| sound | device, volume and mute of speakers and microphone | volume of each app |
| look | light or dark, transparency, wallpaper and its fit | accent color, lock screen |
| notify | all, sound, lock screen, each app | |
| input | pointer speed, acceleration, main button, wheel, double click, key repeat | touchpad, language |
| power | power mode, screen off, sleep; apart for battery | |
| storage | nothing; shows drives and the bin | cleaning up |
| privacy | camera and microphone: all, classic programs together, each Store app | other permissions |
| about | nothing | renaming |

Rules: no administrator rights, nothing is stored by us, only listed names and checked values are accepted, and what
needs more than that opens Windows' own page (`LINKS`). Turning Accessories off changes none of it back, because these
are the user's own settings of Windows.

A new resolution, refresh rate or rotation is temporary. It goes back after 15 seconds unless it is kept, and Windows takes it
back by itself when the settings window ends.

Not documented by Microsoft, with what happens without them:

- the scale of one screen (`DisplayConfigGetDeviceInfo` with -3 and -4): the row is missing;
- the default sound device (`IPolicyConfig`, shared with the bar): an error is shown;
- registry values of notifications and of the camera and microphone.

## Tests

`cargo test` covers what needs no Windows. `cargo run --example read` prints everything the pages read, and
`cargo run --example read set input.speed 12` changes one thing. The page: `node ../settings/tests/system.js`.

Wine reads all pages and changes the mouse, theme and registry values. It has no radios, sound devices, power plans, scale,
HDR or second resolution, and **nothing has run on a real Windows yet**. To confirm there first: going back after a new
resolution, the scale, HDR, and whether switches of notifications work without signing in again.
