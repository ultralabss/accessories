# accessories.ultralabs.app

The showcase of Ultra Accessories: fifteen scenes on a 3D desk, one per turn of the wheel, then every feature with an honest label. Plain files, no analytics, nothing loaded from other servers (except Turnstile, and only when somebody comes to the wishlist form). The one cookie, `ua-lang`, is set by a click on a language (see Languages).

```sh
cd web
npm ci
npm run dev     # http://127.0.0.1:3518, builds again after a change
npm run build   # dist/
```

| Where | What |
| --- | --- |
| `content/` | the long texts, always `[English, Slovak]`: `deck` (scenes), `features` (the list, from `docs/FEATURES.md`), `page`, `contact`, `legal` (privacy and terms) |
| `content/i18n/<code>.mjs` | the words of every language (home page hero, menu, download page, wishlist), same keys as `en.mjs`; a missing file or key is English |
| `src/langs.mjs` | the 33 languages: code, own name, Open Graph locale, countries that get it first |
| `src/wishlist.js` | the wishlist form of the download page (loaded only there) |
| `contact/` | the small service behind the contact page; `choices.mjs` is what both of them know |
| `src/shots.mjs` | where the camera stands in each scene, what the monitor plays, the colour of the light |
| `src/stage.js` | the desk: light baked into three pictures (monitor, strip, room), mixed live with the colour of the playing video |
| `src/main.js` | the island of the page, paging, the list |
| `src/demos.*` | the small looping pictures of the ideas |
| `public/media/` | loops from the real drawing code of the app, with made-up data; `-s` is the small size for phones |

When a feature changes, change `content/features.mjs` too. Only what `docs/FEATURES.md` marks as confirmed may have the state `ok`.

Without a graphics card, or with one that is only software, the page shows the same videos flat. With reduced motion nothing plays and the wheel scrolls as usual. `?soft` forces the desk, for tests.

## Languages

33 languages, English at `/`, the others at `/<code>/` (`sk`, `cs`, `de`, ..., see `src/langs.mjs`). English and Slovak have every page; the others have the home page and the download page, and the long texts on them (feature list, ideas) stay English, marked `lang="en"`. Privacy, terms and contact exist only in English and Slovak; the other languages link to the English ones. Each page has `hreflang` for the languages it exists in, and the sitemap lists them all.

To add a language: a line in `src/langs.mjs` and `content/i18n/<code>.mjs` with the keys of `en.mjs`.

**Which language a first visitor gets.** The container's nginx sends `/` and `/download/` (and only those) with a `302` to the language of the visitor's country, read from the `CF-IPCountry` header that Cloudflare adds (`dist/geo.conf`, made by the build from `src/langs.mjs`; not served). The cookie `ua-lang` wins over the country: a click on a language in the list sets it (`Path=/`, one year, `SameSite=Lax`, `Secure`), and nginx reads it from the `Cookie` header. Robots (by user agent) are never redirected, so search engines see every version. The redirect carries `Cache-Control: private, no-store` and `Vary: Cookie, CF-IPCountry`, so no cache keeps it. The proxy in front must pass `CF-IPCountry` through (Cloudflare sends it when "IP geolocation" is on; a proxy that rewrites headers must not drop it). Without the header nobody is redirected.

## Wishlist

The download page has a form (e-mail, first name, last name, country, where they heard of us). It is in the page only if the service is known at build time:

| Variable (build) | |
| --- | --- |
| `WISHLIST_API` | the full URL of the service, `https://api.ultralabs.app/accessories/wishlist` |
| `TURNSTILE_SITEKEY` | the public site key of the Turnstile widget |

Without both the form is not in the page (a `docker build` passes them with `--build-arg`). `POST` JSON, `credentials: 'omit'`: `email`, `firstName`, `lastName`, `country` (ISO alpha-2), `source` (`instagram|facebook|google|friend|other`), `platform` (`windows|mac|linux`, the selected tab), `locale` (the language of the page), `cfTurnstileToken`, `website` (hidden, must be empty). `202` is success, also for a duplicate; any other answer shows a general "try again". The Turnstile script is loaded only when somebody comes to the form. In `npm run dev` the form is always there: it posts to `/api/wishlist-mock` (202; an e-mail starting `fail` gives 503, `many` 429) with a fake token, and Turnstile is not loaded.

## Deploying

```sh
docker build -t ultra-accessories-web web
docker run --rm -p 127.0.0.1:3518:3518 ultra-accessories-web
```

Port 3518, health check `GET /healthz` (200, `ok`), no environment variables at run time (the wishlist ones are for the build), no volumes, runs without root. The container compresses text, answers range requests for the videos and sets `Cache-Control` and `X-Content-Type-Options`. The proxy in front adds TLS, HSTS and:

```
Content-Security-Policy "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self' data: blob:; media-src 'self' blob:; font-src 'self'; connect-src 'self' blob:; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
Referrer-Policy strict-origin-when-cross-origin
Permissions-Policy "camera=(), microphone=(), geolocation=()"
```

With the wishlist on, the policy also lets Turnstile and the service through (the build prints it; `npm run build` with the two variables set):

```
Content-Security-Policy "default-src 'self'; script-src 'self' 'wasm-unsafe-eval' https://challenges.cloudflare.com; style-src 'self'; img-src 'self' data: blob:; media-src 'self' blob:; font-src 'self'; connect-src 'self' blob: https://api.ultralabs.app; frame-src https://challenges.cloudflare.com; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
```

(The dev service is `https://local.api.ultralabs.dev`.) `'wasm-unsafe-eval'` is for the decoder of the 3D model. `/img/og.jpg` has to be reachable by link preview bots (Discord, Slack), so do not put a bot challenge in front of it.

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
