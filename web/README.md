# accessories.ultralabs.app

The showcase of Ultra Accessories: fifteen scenes on a 3D desk, one per turn of the wheel, then every feature with an honest label. English at `/`, Slovak at `/sk/`. Plain files, no cookies, no analytics, nothing loaded from other servers.

```sh
cd web
npm ci
npm run dev     # http://127.0.0.1:3518, builds again after a change
npm run build   # dist/
```

| Where | What |
| --- | --- |
| `content/` | every text, always `[English, Slovak]`: `deck` (scenes), `features` (the list, from `docs/FEATURES.md`), `page`, `contact`, `legal` (privacy and terms) |
| `contact/` | the small service behind the contact page; `choices.mjs` is what both of them know |
| `src/shots.mjs` | where the camera stands in each scene, what the monitor plays, the colour of the light |
| `src/stage.js` | the desk: light baked into three pictures (monitor, strip, room), mixed live with the colour of the playing video |
| `src/main.js` | the island of the page, paging, the list |
| `src/demos.*` | the small looping pictures of the ideas |
| `public/media/` | loops from the real drawing code of the app, with made-up data; `-s` is the small size for phones |

`public/riot.txt` proves to Riot that the site is ours (for the Valorant statistics). Leave it there.

When a feature changes, change `content/features.mjs` too. Only what `docs/FEATURES.md` marks as confirmed may have the state `ok`.

Without a graphics card, or with one that is only software, the page shows the same videos flat. With reduced motion nothing plays and the wheel scrolls as usual. `?soft` forces the desk, for tests.

## Deploying

```sh
docker build -t ultra-accessories-web web
docker run --rm -p 127.0.0.1:3518:3518 ultra-accessories-web
```

Port 3518, health check `GET /healthz` (200, `ok`), no environment variables, no volumes, runs without root. The container compresses text, answers range requests for the videos and sets `Cache-Control` and `X-Content-Type-Options`. The proxy in front adds TLS, HSTS and:

```
Content-Security-Policy "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self' data: blob:; media-src 'self' blob:; font-src 'self'; connect-src 'self' blob:; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
Referrer-Policy strict-origin-when-cross-origin
Permissions-Policy "camera=(), microphone=(), geolocation=()"
```

`'wasm-unsafe-eval'` is for the decoder of the 3D model. `/img/og.jpg` has to be reachable by link preview bots (Discord, Slack), so do not put a bot challenge in front of it.

### Contact

`/contact/` asks what it is and where it is, takes a description and up to four pictures, and posts them to `/api/contact`. A second container turns that into one formatted e-mail. It stores nothing and logs only the number and kind of a message.

```sh
docker build -t ultra-accessories-contact web/contact
docker run --rm -p 127.0.0.1:3519:3519 --env-file .env ultra-accessories-contact
```

Port 3519, health check `GET /healthz`. The proxy sends `/api/contact` of the same host there, allows a body of 15 MB and **sets `X-Real-IP` to the address of the visitor, overwriting what came in**: the limit of five messages an hour per person depends on it.

| Variable | |
| --- | --- |
| `SMTP_HOST`, `SMTP_USER`, `SMTP_PASS` | the mail account that sends, needed |
| `SMTP_PORT` | 587 (STARTTLS, default) or 465 |
| `MAIL_FROM` | the sender, an address this account may use, needed |
| `MAIL_TO` | where messages arrive, default `hello@ultra-labs.eu` |
| `ORIGIN` | the only site that may post, default `https://accessories.ultralabs.app` |

`npm test` in `contact/` tests it. Until it runs, the page says that sending failed and shows the mail address. While developing, `npm run dev` passes `/api/contact` on to port 3519.
