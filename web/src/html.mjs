import { deck } from "../content/deck.mjs";
import { features, states } from "../content/features.mjs";
import { ideas, t } from "../content/page.mjs";
import { privacy, terms, updated } from "../content/legal.mjs";
import { c } from "../content/contact.mjs";
import { KINDS, LIMITS, PLACES } from "../contact/choices.mjs";
import { ICONS } from "./icons.mjs";
import { shots } from "./shots.mjs";
import { demo } from "./demos.mjs";

import { LANGS as LG, CODES, FULL } from "./langs.mjs";
import { COUNTRIES, SOURCES } from "../contact/countries.mjs";
import en from "../content/i18n/en.mjs";

const SITE = "https://accessories.ultralabs.app", GH = "https://github.com/ultralabss/accessories", LABS = "https://ultra-labs.eu";
const OS = ["win", "mac", "linux"], OSNAME = { win: "Windows", mac: "Mac", linux: "Linux" }, MAILTO = "mailto:hello@ultra-labs.eu";
// The words of every language; a file that is not there (yet) is English.
const dict = {};
for (const c of CODES) dict[c] = c === "en" ? en : (await import(`../content/i18n/${c}.mjs`).catch(() => ({ default: {} }))).default;
const ix = l => (l === "sk" ? 1 : 0), full = l => FULL.includes(l);
// own words, then the old [English, Slovak] pairs, then English
const tr = (l, k) => dict[l]?.[k] ?? t[k]?.[ix(l)] ?? en[k];
const Tf = l => k => tr(l, k);
// Which pages a language has: all for English and Slovak, the home page and the download page for the rest.
const has = (l, p) => full(l) || p === "" || p === "download/";
const langsOf = p => CODES.filter(l => has(l, p));
const esc = s => s.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll('"', "&quot;");
const words = s => esc(s).replace(/ (a|i|k|o|s|u|v|z|A|I|K|O|S|U|V|Z) /g, " $1&nbsp;"); // no single letter at the end of a line
const icon = (id, cls = "") => `<svg class="i ${cls}" aria-hidden="true"><use href="#${id}"/></svg>`;
const SYMBOLS = `<svg hidden width="0" height="0"><defs>
<symbol id="ok" viewBox="0 0 20 20"><circle cx="10" cy="10" r="9" fill="currentColor"/><path d="m5.8 10.4 2.9 2.9 5.6-6" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></symbol>
<symbol id="test" viewBox="0 0 20 20"><circle cx="10" cy="10" r="8" fill="none" stroke="currentColor" stroke-width="2"/><path d="M10 5a5 5 0 0 1 0 10z" fill="currentColor"/></symbol>
<symbol id="next" viewBox="0 0 20 20"><circle cx="10" cy="10" r="8" fill="none" stroke="currentColor" stroke-width="2"/><path d="m8.4 6.5 3.5 3.5-3.5 3.5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></symbol>
<symbol id="plan" viewBox="0 0 20 20"><circle cx="10" cy="10" r="8" fill="none" stroke="currentColor" stroke-width="2" stroke-dasharray="2.2 4.08" stroke-linecap="round"/></symbol>
<symbol id="down" viewBox="0 0 20 20"><path d="M10 4v12m-5-5 5 5 5-5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></symbol>
<symbol id="find" viewBox="0 0 20 20"><circle cx="9" cy="9" r="5.5" fill="none" stroke="currentColor" stroke-width="2"/><path d="m13.2 13.2 3.3 3.3" stroke="currentColor" stroke-width="2" stroke-linecap="round"/></symbol>
<symbol id="dl" viewBox="0 0 20 20"><path d="M10 3.5v9m-4-3.6 4 4 4-4M4 16.5h12" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></symbol>
<symbol id="globe" viewBox="0 0 20 20"><circle cx="10" cy="10" r="8" fill="none" stroke="currentColor" stroke-width="1.8"/><path d="M2 10h16M10 2c2.4 2.2 3.6 4.9 3.6 8S12.4 15.8 10 18c-2.4-2.2-3.6-4.9-3.6-8S7.6 4.2 10 2z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"/></symbol>
<symbol id="gh" viewBox="0 0 16 16"><path fill="currentColor" d="M8 .2a8 8 0 0 0-2.53 15.59c.4.07.55-.17.55-.38l-.01-1.49c-2.23.48-2.7-.94-2.7-.94-.36-.93-.89-1.17-.89-1.17-.73-.5.05-.49.05-.49.8.06 1.23.83 1.23.83.71 1.22 1.87.87 2.33.66.07-.52.28-.87.5-1.07-1.77-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.01.08-2.12 0 0 .67-.21 2.2.82a7.6 7.6 0 0 1 4 0c1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48l-.01 2.2c0 .21.15.46.55.38A8 8 0 0 0 8 .2"/></symbol>
</defs></svg>`;

const line = (id, cls = "") => `<svg class="line ${cls}" viewBox="0 0 24 24" aria-hidden="true">${ICONS[id]}</svg>`;
const MAIL = "hello@ultra-labs.eu";
const url = (l, p = "") => (l === "en" ? "/" : `/${l}/`) + p;
const link = (l, p = "") => url(has(l, p) ? l : "en", p); // a page that exists only in English and Slovak leads to English
const other = l => (l === "en" ? "sk" : "en");
const enl = l => (full(l) ? "" : ` lang="en"`); // the long texts stay English in the other languages
const langName = l => LG.find(x => x.code === l).name;
// The list of languages: on the home page and on the download page, each to the same page in its language.
const switcher = (l, p, T, cls = "") => `<details class="lang ${cls}"><summary aria-label="${esc(T("language"))}">${icon("globe")}<span>${esc(langName(l))}</span></summary><ul>${LG.map(x => `<li><a href="${url(x.code, p)}" hreflang="${x.code}" lang="${x.code}"${x.code === l ? ` aria-current="true"` : ""}>${esc(x.name)}</a></li>`).join("")}</ul></details>`;
function shell(l, files, { title, desc, path, cls, body, lost }) {
  const T = Tf(l);
  return `<!DOCTYPE html>
<html lang="${l}" class="${cls}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<title>${esc(title)}</title>
<meta name="description" content="${esc(desc)}">
<meta name="theme-color" content="${cls.startsWith("home") ? "#07050f" : "#eceaf4"}">
${lost ? `<meta name="robots" content="noindex">` : `<link rel="canonical" href="${SITE}${url(l, path)}">
${langsOf(path).map(x => `<link rel="alternate" hreflang="${x}" href="${SITE}${url(x, path)}">`).join("\n")}
<link rel="alternate" hreflang="x-default" href="${SITE}${url("en", path)}">`}
<meta property="og:type" content="website">
<meta property="og:site_name" content="Ultra Labs">
<meta property="og:title" content="${esc(title)}">
<meta property="og:description" content="${esc(desc)}">
<meta property="og:url" content="${SITE}${url(l, path)}">
<meta property="og:locale" content="${LG.find(x => x.code === l).og}">
<meta property="og:image" content="${SITE}/img/og.jpg">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta property="og:image:alt" content="${esc(T("title"))}">
<meta name="twitter:card" content="summary_large_image">
<link rel="icon" href="/favicon.ico" sizes="32x32">
<link rel="icon" href="/img/icon-192.png" type="image/png" sizes="192x192">
<link rel="apple-touch-icon" href="/img/apple-touch-icon.png">
<link rel="manifest" href="/site.webmanifest">
<link rel="preload" href="/fonts/fredoka-latin-wght-normal.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="${files.css}">
<script src="/boot.js"></script>
<script type="module" src="${files.js}"></script>
</head>
<body>
${SYMBOLS}
${body(T)}
</body>
</html>
`;
}
const foot = (l, T) => `<footer>
  <a class="labs" href="${LABS}">${T("by")}</a>
  <nav><a href="${link(l, "privacy/")}">${T("privacy")}</a><a href="${link(l, "terms/")}">${T("terms")}</a><a href="${GH}">GitHub</a><a href="${link(l, "contact/")}">${T("contact")}</a></nav>
  <p${enl(l)}>${words(T("marks"))}</p>
</footer>`;

function home(l, files) {
  const n = ix(l), x = a => words(a[n]), T = Tf(l), el = enl(l);
  const key = k => `<kbd>${k}</kbd>`;
  // Only the first scene is translated in the other languages; the rest of the page stays English.
  const home1 = s => s.id === "hero" && !full(l);
  const nav = s => (home1(s) ? T("heroNav") : deck[s.id].nav[n]);
  const section = (s, i) => {
    const d = deck[s.id], side = s.side, H = i ? "h2" : "h1", mine = home1(s);
    const pic = `/media/${s.still ?? s.clip}`;
    return `<section class="s ${side}" id="${s.id}"${mine ? "" : el} data-name="${esc(nav(s))}"${d.sign ? ` data-sign="${esc(d.sign[n]).replaceAll("\n", "&#10;")}"` : ""}>
  <div class="copy">
    ${d.state ? `<p class="state ${d.state}">${icon(d.state)}${esc(states[d.state][n])}</p>` : ""}
    <${H}>${mine ? words(T("heroTitle")) : x(d.title)}</${H}>
    ${d.text ? `<p class="say">${mine ? words(T("heroText")) : x(d.text)}</p>` : ""}
    ${d.keys ? d.keys.map(k => `<p class="keys"><span>${k.slice(0, -1).map(key).join("")}</span> ${x(k.at(-1))}</p>`).join("") : ""}
    ${i ? "" : `<p class="go"><a class="btn" href="${GH}">${icon("gh")}${esc(T("code"))}</a><a class="btn quiet" href="#all">${esc(T("all"))}</a></p><p class="note">${words(T("honest"))}</p>`}
  </div>
  ${d.tiles ? `<ul class="tiles">${d.tiles.map(([c, a, b]) => `<li><video data-src="/media/${c}.mp4" poster="/media/${c}.webp" width="1000" height="470" muted loop playsinline preload="none" aria-hidden="true" tabindex="-1"></video><h3>${x(a)}</h3><p>${x(b)}</p></li>`).join("")}</ul>`
    : `<img class="still" src="${pic}.webp" width="1280" height="720" alt="" loading="${i ? "lazy" : "eager"}">`}
  ${i ? "" : `<a class="down" href="#island" aria-label="${esc(T("scroll"))}">${icon("down")}</a>`}
</section>`;
  };
  const row = ([s, ...r]) => `<li data-s="${s}"><div><h4>${words(r[n * 2])}</h4><p>${words(r[n * 2 + 1])}</p><span class="state ${s}" title="${esc(states[s][n])}">${icon(s)}<b>${esc(states[s][n])}</b></span></div></li>`;
  const all = features.flatMap(f => f.list), count = s => all.filter(f => f[0] === s).length;
  return shell(l, files, { title: T("title"), desc: T("desc"), path: "", cls: "home flat", body: T => `<a class="skip" href="#all">${T("skip")}</a>
<canvas id="stage" aria-hidden="true"></canvas>
<header class="isle"><div class="box">
  <button class="row" aria-expanded="false" aria-controls="menu"><img src="/img/logo-64.png" width="26" height="26" alt=""><span class="now" data-home="Ultra Accessories"><span>Ultra Accessories</span></span><svg class="ring" viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="9" pathLength="100"/></svg><span class="sr">${T("menu")}</span></button>
  <nav id="menu" inert><ol>${shots.map(s => `<li><a href="#${s.id}"${home1(s) ? "" : el}>${esc(nav(s))}</a></li>`).join("")}<li><a href="#all">${T("all")}</a></li></ol>
    <div class="more"><div class="os" role="group" aria-label="${T("platform")}">${OS.map(o => `<button type="button" aria-pressed="false" data-os="${o}">${OSNAME[o]}</button>`).join("")}</div>
      <p class="contact"><b>${T("contact")}</b><a href="${link(l, "contact/")}#idea">${T("idea")}</a><a href="${MAILTO}">${T("mail")}</a></p>
      ${switcher(l, "", T)}</div>
    <p><a href="${GH}">GitHub</a><button class="move" data-play="${T("play")}" data-pause="${T("pause")}">${T("pause")}</button></p></nav>
</div><a class="dl" href="${url(l, "download/")}" data-dl="${url(l, "download/")}">${icon("dl")}<span>${T("dl")}</span></a></header>
<main>
<div class="deck">${shots.map(section).join("\n")}</div>
<div class="day">
<section id="all"${el} data-name="${T("all")}">
  <header><h2>${words(T("listTitle"))}</h2><p>${words(T("listText"))}</p></header>
  <div class="tools"><label>${icon("find")}<span class="sr">${T("find")}</span><input type="search" placeholder="${T("find")}" autocomplete="off" spellcheck="false"></label>
    <div class="picks" role="group"><button aria-pressed="true" data-s="">${T("every")} <b>${all.length}</b></button>${Object.entries(states).map(([s, w]) => `<button aria-pressed="false" class="state ${s}" data-s="${s}">${icon(s)}${esc(w[n])} <b>${count(s)}</b></button>`).join("")}</div></div>
  <div class="list">${features.map(f => `<section class="cat"><h3>${x(f.name)}</h3><ul>${f.list.map(row).join("")}</ul></section>`).join("")}</div>
  <p class="none" hidden>${words(T("none"))} <a href="${link(l, "contact/")}#idea">${T("suggest")}</a></p>
</section>
<section id="ideas"${el}><header><h2>${words(T("ideasTitle"))}</h2><p>${words(T("ideasText"))}</p></header>
  <ul class="ideas">${ideas.map(([id, a, b]) => `<li class="idea"><div class="demo d-${id}" aria-hidden="true">${demo(id, n)}</div><h3>${x(a)}</h3><p>${x(b)}</p></li>`).join("")}</ul></section>
<section id="plan"${el}><header><h2>${words(T("planTitle"))}</h2><p>${words(T("planText"))}</p></header>
  <div class="plan">${["next", "plan"].map(s => `<div><h3 class="state ${s}">${icon(s)}${esc(states[s][n])}</h3><ul>${all.filter(f => f[0] === s).map(f => `<li><h4>${words(f[1 + n * 2])}</h4><p>${words(f[2 + n * 2])}</p></li>`).join("")}</ul></div>`).join("")}</div></section>
<section id="made"${el}><header><h2>${words(T("madeTitle"))}</h2></header>
  <div class="made"><ul>${t.made.map(([a, b]) => `<li><h3>${x(a)}</h3><p>${x(b)}</p></li>`).join("")}<li><a class="btn" href="${GH}">${icon("gh")}${T("code")}</a></li></ul>
  <figure><div id="nova"></div><figcaption>${words(T("nova"))}</figcaption></figure></div></section>
${foot(l, T)}
</div>
</main>` });
}

function legal(l, files, doc, path) {
  const n = ix(l);
  return shell(l, files, { title: `${doc.title[n]} · Ultra Accessories`, desc: doc.lead[n], path, cls: "text", body: T => `<header class="bar"><a href="${url(l)}"><img src="/img/logo-64.png" width="28" height="28" alt="">Ultra Accessories</a><span><a class="dl" href="${url(l, "download/")}">${icon("dl")}<span>${T("dl")}</span></a><a href="${url(other(l), path)}" lang="${other(l)}" hreflang="${other(l)}">${T("other")}</a></span></header>
<main class="read"><h1>${esc(doc.title[n])}</h1><p class="lead">${words(doc.lead[n])}</p><p class="when">${n ? "Platí od" : "In force since"} ${updated[n]}</p>
${doc.parts.map(p => `<section${p.id ? ` id="${p.id}"` : ""}><h2>${esc(p.h[n])}</h2>${p.p.map(q => `<p>${q[n]}</p>`).join("")}${p.list ? `<ul>${p.list.map(q => `<li>${q[n]}</li>`).join("")}</ul>` : ""}</section>`).join("\n")}</main>
<div class="day">${foot(l, T)}</div>` });
}

// The wishlist of the download page. It is there only where a service takes it: in the dev server (a mock) or when the build knows WISHLIST_API and TURNSTILE_SITEKEY.
let WL = null;
function wishlist(l, T) {
  if (!WL) return "";
  const names = new Intl.DisplayNames([l], { type: "region" });
  const list = COUNTRIES.map(c => [c, names.of(c)]).filter(([c, name]) => name && name !== c).sort((a, b) => a[1].localeCompare(b[1], l));
  const msgs = Object.fromEntries(["wlNeeded", "wlBad", "wlFail", "wlMany", "wlSending", "wlSend"].map(k => [k, T(k)]));
  const cap = s => s[0].toUpperCase() + s.slice(1);
  const field = (name, label, attrs = "") => `<label class="field"><span>${esc(T(label))}</span><input name="${name}" maxlength="${name === "email" ? 254 : 60}" ${attrs} aria-describedby="e-${name}"></label><p class="wrong" id="e-${name}" role="alert"></p>`;
  const select = (name, label, pick, options, attrs = "") => `<label class="field"><span>${esc(T(label))}</span><select name="${name}" ${attrs} aria-describedby="e-${name}"><option value="">${esc(T(pick))}</option>${options.map(([v, text]) => `<option value="${v}">${esc(text)}</option>`).join("")}</select></label><p class="wrong" id="e-${name}" role="alert"></p>`;
  return `<section class="panel wish" id="wishlist" aria-labelledby="wl-h">
  <h2 id="wl-h">${words(T("wlTitle"))}</h2><p class="lead">${words(T("wlLead"))}</p>
  <form novalidate data-api="${esc(WL.api)}" data-sitekey="${esc(WL.sitekey)}" data-fake="${WL.fake ? 1 : 0}" data-words="${esc(JSON.stringify(msgs))}">
    ${field("email", "wlEmail", 'type="email" inputmode="email" autocomplete="email" spellcheck="false"')}
    <div class="pair">${field("firstName", "wlFirst", 'autocomplete="given-name"')}${field("lastName", "wlLast", 'autocomplete="family-name"')}</div>
    ${select("country", "wlCountry", "wlCountryPick", list, 'autocomplete="country"')}
    ${select("source", "wlHow", "wlHowPick", SOURCES.map(s => [s, T("wlSrc" + cap(s))]))}
    <label class="sr" aria-hidden="true">Website<input name="website" tabindex="-1" autocomplete="off"></label>
    <div class="turn"></div>
    <p class="onward"><button type="submit" class="btn"><span>${esc(T("wlSend"))}</span></button></p><p class="wrong" id="e-send" role="alert"></p>
    <p class="small">${words(T("wlNote"))} <a href="${link(l, "privacy/")}#wishlist">${esc(T("wlPrivacy"))}</a>.</p>
  </form>
  <div class="done" hidden><h2 tabindex="-1">${words(T("wlDoneTitle"))}</h2><p>${words(T("wlDoneText"))}</p><p class="go"><button type="button" class="btn quiet" data-again>${esc(T("wlAgain"))}</button></p></div>
</section>`;
}

function download(l, files) {
  const T = Tf(l), x = k => words(T(k)), path = "download/";
  // Every language has the same words, in its own file (English and Slovak also in the old [English, Slovak] pairs).
  const os = { win: { state: "test", status: "statusTest", h: "winH", p: "winP", off: "winOff", cta: "winCta" }, mac: { state: "plan", status: "statusPlan", h: "macH", p: "macP", cta: "ideaCta" }, linux: { state: "plan", status: "statusPlan", h: "linuxH", p: "linuxP", cta: "ideaCta" } };
  const facts = [["fact1H", "fact1P"], ["fact2H", "fact2P"], ["fact3H", "fact3P"]];
  return shell(l, files, { title: T("getTitle"), desc: T("getDesc"), path, cls: "text get", body: T => `<header class="bar top"><a class="logo" href="${url(l)}" aria-label="Ultra Accessories"><img src="/img/logo-64.png" width="30" height="30" alt=""></a>
<div class="os big" role="group" aria-label="${T("platform")}">${OS.map(o => `<button type="button" aria-pressed="${o === "win"}" data-os="${o}">${OSNAME[o]}</button>`).join("")}</div>
${switcher(l, path, T)}</header>
<main class="read wide"><h1>${esc(T("getTitle"))}</h1><p class="lead">${x("getLead")}</p>
${OS.map(o => { const c = os[o]; return `<section class="panel" id="p-${o}" data-os="${o}"><p class="state ${c.state}">${icon(c.state)}${esc(T(c.status))}</p><h2>${x(c.h)}</h2><p>${x(c.p)}</p>
  <p class="go">${c.off ? `<span class="btn off" aria-disabled="true">${icon("dl")}${esc(T(c.off))}</span>` : ""}<a class="btn${c.off ? " quiet" : ""}" href="${c.off ? GH : link(l, "contact/") + "#idea"}">${c.off ? icon("gh") : ""}${esc(T(c.cta))}</a></p></section>`; }).join("\n")}
${wishlist(l, T)}
<ul class="facts">${facts.map(([a, b]) => `<li><h3>${x(a)}</h3><p>${x(b)}</p></li>`).join("")}</ul></main>
<div class="day">${foot(l, T)}</div>` });
}

function contact(l, files) {
  const n = ix(l), w = a => words(a[n]), a = x => esc(x[n]);
  for (const [have, all] of [[c.kind.list, KINDS], [c.place.list, PLACES]]) if (Object.keys(all).sort().join() !== Object.keys(have).sort().join()) throw Error("contact: the page and the service know different choices");
  const chips = (name, list) => `<div class="chips">${Object.entries(list).map(([k, v]) => `<label><input type="radio" name="${name}" value="${k}"><span>${w(v)}</span></label>`).join("")}</div>`;
  const step = (id, ask, inside, go = "") => `<section class="step" data-step="${id}" aria-labelledby="ask-${id}"><h1 id="ask-${id}" tabindex="-1">${w(ask)}</h1>${inside}${go}</section>`;
  const next = `<p class="onward"><button type="button" class="btn" data-next>${w(c.next)}</button></p>`;
  const quiet = `<button type="button" class="btn quiet" data-next>${w(c.next)}</button>`; // only for keys and screen readers: a click on a choice goes on by itself
  const data = { hints: Object.fromEntries(Object.entries(c.words.hints).map(([k, v]) => [k, v[n]])), few: c.words.few[n], full: c.words.full[n], bad: c.words.bad[n], remove: c.words.remove[n], email: c.end.bad[n], hint: c.end.hint[n], needed: c.end.hintNeeded[n], errors: Object.fromEntries(Object.entries(c.errors).map(([k, v]) => [k, v[n]])), mail: MAIL, answer: c.done.answer[n], silent: c.done.silent[n], sending: c.sending[n], send: c.send[n], limits: LIMITS };
  return shell(l, files, { title: `${c.title[n]} · Ultra Accessories`, desc: c.desc[n], path: "contact/", cls: "text contact", body: T => `<header class="bar"><a href="${url(l)}"><img src="/img/logo-64.png" width="28" height="28" alt="">Ultra Accessories</a><a href="${url(other(l), "contact/")}" lang="${other(l)}" hreflang="${other(l)}">${T("other")}</a></header>
<main class="talk"><noscript><p class="lead">${w(c.nojs)} <a href="mailto:${MAIL}">${MAIL}</a>.</p></noscript>
<form novalidate data-words="${esc(JSON.stringify(data))}">
<div class="trail"><button type="button" class="back" data-back>${line("back")}${w(c.back)}</button><ol aria-label="${a(c.change)}"></ol><span class="dots" aria-hidden="true"><i></i></span></div>
<div class="steps">
${step("kind", c.kind.ask, `<div class="kinds">${Object.entries(c.kind.list).map(([k, [x, y]]) => `<label data-kind="${k}"><input type="radio" name="kind" value="${k}"><span>${line(k)}<b>${w(x)}</b><small>${w(y)}</small></span></label>`).join("")}</div>`, quiet)}
${step("place", c.place.ask, `<div class="places">${Object.entries(c.place.list).map(([k, x]) => `<label><input type="radio" name="place" value="${k}"><span>${line(k === "other" ? "elsewhere" : k)}<b>${w(x)}</b></span></label>`).join("")}</div>`, quiet)}
${step("more", c.more.ask, `<fieldset><legend>${w(c.more.often)}</legend>${chips("often", c.more.oftens)}</fieldset><fieldset><legend>${w(c.more.system)}</legend>${chips("system", c.more.systems)}</fieldset><label class="field"><span>${w(c.more.version)}</span><input name="version" maxlength="40" autocomplete="off" placeholder="${a(c.more.versionHint)}"></label>`, next)}
${step("words", c.words.ask, `<label class="field"><span>${w(c.words.label)}</span><textarea name="text" rows="6" maxlength="${LIMITS.text}" aria-describedby="e-text"></textarea></label><p class="wrong" id="e-text" role="alert"></p>
<div class="shots"><label class="drop"><input type="file" accept="image/*" multiple>${line("camera")}<span><b>${w(c.words.drop)}</b><small>${w(c.words.dropHint)}</small></span></label><ul></ul></div><p class="wrong" id="e-pictures" role="alert"></p>`, next)}
${step("end", c.end.ask, `<label class="field"><span>${w(c.end.email)}</span><input name="email" type="email" inputmode="email" autocomplete="email" maxlength="254" spellcheck="false" aria-describedby="e-email h-email"></label><p class="small" id="h-email"></p><p class="wrong" id="e-email" role="alert"></p>
<label class="sr" aria-hidden="true">Website<input name="website" tabindex="-1" autocomplete="off"></label>
<p class="onward"><button type="submit" class="btn"><span>${w(c.send)}</span></button></p><p class="wrong" id="e-send" role="alert"></p><p class="small">${w(c.end.note)} <a href="${url(l, "privacy/")}#contact">${w(c.end.privacy)}</a>.</p>`)}
${step("done", c.done.ask, `<div id="nova" data-mood="cheer"></div><p class="lead">${w(c.done.text)} <b class="number"></b>.</p><p class="small" data-after></p><p class="small" data-preview hidden>${w(c.done.preview)}</p><p class="onward"><a class="btn" href="${url(l)}">${w(c.done.home)}</a><button type="button" class="btn light" data-again>${w(c.done.again)}</button></p>`)}
</div></form></main>
<div class="day">${foot(l, T)}</div>` });
}

/** wishlist: { api, sitekey, fake } or nothing, see wishlist() */
export function pages(files, { wishlist: wl } = {}) {
  const o = {};
  WL = wl ?? null;
  for (const l of CODES) {
    const d = l === "en" ? "" : l + "/";
    o[d + "index.html"] = home(l, files);
    o[d + "download/index.html"] = download(l, files);
    if (!full(l)) continue;
    o[d + "privacy/index.html"] = legal(l, files, privacy, "privacy/");
    o[d + "contact/index.html"] = contact(l, files);
    o[d + "terms/index.html"] = legal(l, files, terms, "terms/");
  }
  o["404.html"] = shell("en", files, { title: "404 · Ultra Accessories", desc: t.lost[0], path: "", cls: "text lost", lost: true, body: () => `<main class="read"><div id="nova" data-mood="lost"></div><h1>${t.lost[0]}</h1><p lang="sk">${t.lost[1]}</p><p><a class="btn" href="/">${t.home[0]}</a></p></main>` });
  o["robots.txt"] = `User-agent: *\nAllow: /\nSitemap: ${SITE}/sitemap.xml\n`;
  o["sitemap.xml"] = `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">\n${["", "download/", "contact/", "privacy/", "terms/"].flatMap(p => langsOf(p).map(l => `<url><loc>${SITE}${url(l, p)}</loc>${langsOf(p).map(m => `<xhtml:link rel="alternate" hreflang="${m}" href="${SITE}${url(m, p)}"/>`).join("")}</url>`)).join("\n")}\n</urlset>\n`;
  o["site.webmanifest"] = JSON.stringify({ name: "Ultra Accessories", short_name: "Accessories", description: t.desc[0], start_url: "/", display: "browser", background_color: "#07050f", theme_color: "#07050f", icons: [192, 512].map(s => ({ src: `/img/icon-${s}.png`, sizes: `${s}x${s}`, type: "image/png" })) });
  return o;
}
