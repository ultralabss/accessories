# Handoff: web Ultra Accessories v3 (hero, Download, wishlist, jazyky)

Worktree: /Users/fiuipko/projects/ultralabs/apps/accessories-site-wt-v3 (web/), vetva `claude/accessories-site-v3` z 86fba68 (claude/accessories-site-v2). NEkommitované, nič nepushnuté, `npm ci` v web/ beží/hotový. Hlavný checkout apps/accessories-site ani 127.0.0.1:3531 sa nedotýkať (commit 86fba68 publikuje iné vlákno).

## Zadanie majiteľa (2. 1. 2027)
1. Hero nadpis za monitorom na dva riadky: `Ultra` / `Accessories`.
2. Download stránka: krajšia hlavička, bez textu "Ultra Accessories" (len logo), v strede prepínač Windows/Mac/Linux, stránka sa otvorí navrchu (nie odscrollovaná; príčina: `#win` hash skáče na panel s id="win" → paneli premenovať `p-win`, hash ostáva len pre výber).
3. Wishlist na Download: e-mail, meno, priezvisko, krajina, odkiaľ sa dozvedeli (instagram, facebook, google, od kamaráta, iné). Upraviť zásady súkromia (content/legal.mjs, EN+SK): wishlist údaje, Turnstile (Cloudflare), jazykový cookie.
4. Geo jazyk podľa CF-IPCountry, vlastná voľba má prednosť a pamätá sa (cookie `ua-lang`, nastaví JS pri kliku na jazyk; nginx číta `$cookie_ua_lang`), botov nepresmerovávať (map na User-Agent), vyhľadávače vidia všetky verzie (hreflang + sitemap, 302 len na `/` a `/download/`, `Cache-Control: private, no-store`). Všetky jazyky Európy. Právne stránky a kontakt ostávajú len EN+SK.
5. Tlačidlo Download pre Windows ostáva vypnuté. Lokálny náhľad otvoriť majiteľovi v jeho Chrome. Pripraviť jeden riadok `AUTORIZOVANÉ:` pre nasadenie (Proxmox príkazy spúšťa on). Po slovensky.

## Kontrakt wishlistu (od vlákna Studio, odsúhlasené)
POST https://api.ultralabs.app/accessories/wishlist (dev https://local.api.ultralabs.dev alebo port 2001, rovnaká cesta). JSON, `credentials: 'omit'`. Polia (všetky povinné, neznámy kľúč = 400): email (ASCII, max 254), firstName, lastName (1 až 60), country (ISO alpha-2 veľké), source (instagram|facebook|google|friend|other), platform (windows|mac|linux = aktívna záložka), locale (jeden z 33 kódov nižšie), cfTurnstileToken, website (skryté pole, musí byť prázdne).
Odpovede: 202 `{d:{ok:true},s:"ok",t}` (rovnaká aj pri duplicite); 400 validácia; 401 Turnstile; 429 limit; 503 Turnstile nedostupný. Pri chybe len všeobecné "skús znova", nič o duplicite. Pri e-maile poznámka: údaje slúžia len na oznámenie o spustení.
Turnstile site key (verejný): `0x4AAAAAAE9uyN0ChMtrFhNr`. V dev (TURNSTILE_MODE=fake) token `DEV.FAKE.TURNSTILE.TOKEN`.
Formulár nesmie byť naživo pred nasadeným endpointom: v produkčnom builde sa vykreslí len ak je nastavené env `WISHLIST_API` (a `TURNSTILE_SITEKEY`); v `node build.mjs dev` vždy, s lokálnym mockom `/api/wishlist-mock` a fake tokenom (bez načítania Turnstile).
Caddy CSP treba rozšíriť (pripraviť do nasadenia): script-src + frame-src https://challenges.cloudflare.com, connect-src https://api.ultralabs.app (dev https://local.api.ultralabs.dev). Turnstile skript načítať lazy len na Download stránke (pri fokuse na formulár). README.md a CSP v build.mjs aktualizovať.

## Jazyky (33 kódov, rovnaké pošli do Studia — už potvrdené)
en sk cs de fr es it pt nl pl hu ro bg hr sl sr el sv da fi nb et lv lt uk ru ga mt is ca sq mk bs
- src/langs.mjs (HOTOVÉ): zoznam, názvy, og locale, krajiny → jazyk.
- content/i18n/en.mjs (HOTOVÉ, zdroj ~65 kľúčov), sk.mjs (HOTOVÉ). Ostatných 31 prekladajú 4 sonnet agenti paralelne do content/i18n/<kod>.mjs (cs de fr es it pt nl pl | hu ro bg hr sl sr el sv | da fi nb et lv lt uk ru | ga mt is ca sq mk bs). Po dobehnutí overiť, že každý súbor má rovnakú sadu kľúčov ako en.mjs (`node` porovnanie), inak doplniť/nechať fallback na en.
- contact/countries.mjs (HOTOVÉ): ISO kódy + SOURCES + SYSTEMS. Názvy krajín cez `Intl.DisplayNames(lang,{type:'region'})` pri builde, zoradené `localeCompare`.
- ZOSTÁVA v src/html.mjs: `LANGS=["en","sk"]` → import z langs.mjs; preklad `T(k)` = dict[l][k] ?? dict.en[k]; legacy polia `[en,sk]` (features, ideas, deck okrem hero, contact, legal) pre ostatné jazyky index 0 (angličtina) a prvky s tým textom označiť `lang="en"`; `url(l,p)`: en `/`, ostatné `/<kod>/`; stránky pre nie-EN/SK len home + download (legal/contact linky vedú na EN `/privacy/` atď.); hreflang len tam, kde stránka existuje; sitemap; og:locale; prepínač jazykov `<details class="lang">` na home (v menu ostrova) a download (v hlavičke), na legal/contact len EN/SK odkaz. Hero sign `data-sign="Ultra\nAccessories"` (deck.hero.sign).
- src/stage.js `sign(text)`: podporiť viac riadkov (split "\n", centrované riadky, výška = riadky × px), a pri `s.behind` upraviť `wide`/`high` (dnes wide=4.6 podľa jedného riadku; pri dvoch riadkoch je plocha ~3× vyššia, treba zmenšiť wide ≈ 0.6–0.7 alebo počítať podľa výšky) a skontrolovať vizuálne (WebGL: `?soft`, desktop aj úzke okno; pri `tall && behind` sa nápis nekreslí).
- src/main.js: cookie pri kliku na `a[hreflang]`/`.lang a` (`ua-lang`, Path=/, Max-Age=31536000, SameSite=Lax, Secure); hash/OS logika (riadok ~181) — panely `p-<os>`, `scrollTo(0,0)` pri načítaní Download stránky, prepínač OS teraz v hlavičke (`.os` v strede, grid auto 1fr auto, sticky s blurom; mobil: logo len ikona).
- nginx.conf: `map $http_cf_ipcountry $geo_lang` (generovať z langs.mjs do dist/geo.conf pri builde a `include /srv/web/geo.conf;`, `location = /geo.conf {return 404;}`), `map $http_user_agent $bot`, `map "$bot$cookie_ua_lang" $geo_pick {"" $geo_lang; default "";}`, v `location = /` a `= /download/`: `if ($geo_pick) { add_header Cache-Control "private, no-store" always; return 302 /$geo_pick$uri; }`. Test cez docker (nginx nie je lokálne) alebo aspoň syntax.
- Wishlist: nový src/wishlist.js (dynamic import len keď existuje `form.wishlist`), HTML formulár na Download pod panelmi (sekcia `#wishlist`), polia + honeypot `website`, select krajín (predvolene podľa jazyka stránky nič nevyberať), select zdroja, Turnstile (lazy), validácia a chybové hlásenia z i18n (wlNeeded/wlBad/wlFail/wlMany), úspech: wlDoneTitle/Text + wlAgain. Štýly do src/style.css (podľa .panel/.field z contact.css). Žiadne inline štýly (CSP).
- legal.mjs: pridať sekciu Wishlist + cookie `ua-lang` (funkčné, nastaví sa len po tvojej voľbe jazyka) + Turnstile (Cloudflare) + "no cookies" tvrdenie upraviť v oboch jazykoch; `updated` dátum.
- README.md web/: jazyky, wishlist env, CSP, geo.

## Overenie a odovzdanie
`npm run build` (web/), dev `node build.mjs dev` (port 3518, mock pre wishlist pridať do dev servera). sim-qa agent (alebo Playwright s `?soft`) na home/download v en, sk, de, uk: hero dvojriadkový, download hore nescrollnutý, prepínač OS, formulár odošle na mock, geo (curl s hlavičkou CF-IPCountry proti nginx v dockeri). Commit(y) `git commit --only`, push vetvy `claude/accessories-site-v3`, bez PR pokiaľ nepovie koordinátor. Potom: majiteľovi otvoriť lokálny náhľad v jeho Chrome (port 3518 z tohto worktree), a jeden riadok `AUTORIZOVANÉ:` pre nasadenie (s poznámkou o nutnom Caddy CSP a nasadenom endpointe Studia).

## Stav prekladov (aktualizované)
- Hotové a overené (68 kľúčov): cs de fr es it pt nl pl. pt je európska portugalčina (formálne "você"), fr "vous". Ostatné 3 dávky ešte bežali pri odovzdaní; skontrolovať, ktoré súbory v web/content/i18n/ existujú.
- Hotové a overené aj: hu ro bg hr sl sr(cyrilika) el sv.
- Hotové a overené aj: da fi nb et lv lt uk ru (uk/ru/lt wlSend v zdvorilom imperatíve; rodovo neutrálne tvary).
- Hotové a overené aj: ga mt is ca sq mk bs. VŠETKÝCH 33 slovníkov je hotových (68 kľúčov každý); ostáva len kód (html.mjs, stage.js, main.js, nginx, wishlist, legal).
