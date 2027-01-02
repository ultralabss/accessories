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
| `content/` | every text, always `[English, Slovak]`: `deck` (scenes), `features` (the list, from `docs/FEATURES.md`), `page`, `legal` (privacy and terms) |
| `src/shots.mjs` | where the camera stands in each scene, what the monitor plays, the colour of the light |
| `src/stage.js` | the desk: light baked into three pictures (monitor, strip, room), mixed live with the colour of the playing video |
| `src/main.js` | the island of the page, paging, the list |
| `src/demos.*` | the small looping pictures of the ideas |
| `public/media/` | loops from the real drawing code of the app, with made-up data; `-s` is the small size for phones |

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
