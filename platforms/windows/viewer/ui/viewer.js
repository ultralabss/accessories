"use strict";
// The window: what is on show, the way through the folder, controls, menus and keys.

Object.assign(ICONS, {
  // Lucide, ISC licence, as the others in icons.js. Play, pause and the double arrows are our own.
  turn: "M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8 M21 3v5h-5", plus: "M5 12h14 M12 5v14", minus: "M5 12h14",
  play: "M8 5.2v13.6a.9.9 0 0 0 1.37.76l10.9-6.8a.9.9 0 0 0 0-1.52L9.37 4.44A.9.9 0 0 0 8 5.2z", pause: "M8.5 5v14 M15.5 5v14",
  volume: "M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298z M16 9a5 5 0 0 1 0 6 M19.364 18.364a9 9 0 0 0 0-12.728",
  quiet: "M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298z M16 9a5 5 0 0 1 0 6",
  muted: "M11 4.702a.7.7 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.7.7 0 0 0 11 19.298z M16.5 14.5l5-5 M16.5 9.5l5 5",
  captions: "M5 5h14a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2z M7 15h4 M15 15h2 M7 11h2 M13 11h4",
  pip: "M21 9V6a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2v10c0 1.1.9 2 2 2h4 M14 13h6a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2h-6a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2z",
  full: "M8 3H5a2 2 0 0 0-2 2v3 M21 8V5a2 2 0 0 0-2-2h-3 M3 16v3a2 2 0 0 0 2 2h3 M16 21h3a2 2 0 0 0 2-2v-3", small: "M8 3v3a2 2 0 0 1-2 2H3 M21 8h-3a2 2 0 0 1-2-2V3 M3 16h3a2 2 0 0 1 2 2v3 M16 21v-3a2 2 0 0 1 2-2h3",
  strip: "M5 3h14a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z M4 21h1 M9 21h1 M14 21h1 M19 21h1", gauge: "M12 14l4-4 M3.34 19a10 10 0 1 1 17.32 0",
  repeat: "M17 2l4 4-4 4 M3 11v-1a4 4 0 0 1 4-4h14 M7 22l-4-4 4-4 M21 13v1a4 4 0 0 1-4 4H3",
  text: "M3 7V5a2 2 0 0 1 2-2h2 M17 3h2a2 2 0 0 1 2 2v2 M21 17v2a2 2 0 0 1-2 2h-2 M7 21H5a2 2 0 0 1-2-2v-2 M7 8h8 M7 12h10 M7 16h6",
  printer: "M6 18H4a2 2 0 0 1-2-2v-5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v5a2 2 0 0 1-2 2h-2 M6 9V3a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1v6 M7 14h10a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1v-6a1 1 0 0 1 1-1z",
  wallpaper: "M12 17v4 M8 21h8 M9 17l6.1-6.1a2 2 0 0 1 2.81.01L22 15 M6 9a2 2 0 1 0 4 0a2 2 0 1 0-4 0z M4 3h16a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z",
  slides: "M2 3h20 M21 3v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V3 M7 21l5-5 5 5",
  broken: "M2 2l20 20 M10.41 10.41a2 2 0 1 1-2.83-2.83 M13.5 13.5 6 21 M18 12l3 3 M3.59 3.59A2 2 0 0 0 3 5v14a2 2 0 0 0 2 2h14c.55 0 1.052-.22 1.41-.59 M21 15V5a2 2 0 0 0-2-2H9",
  rewind: "M11 6l-6 6 6 6 M19 6l-6 6 6 6", ahead: "M13 6l6 6-6 6 M5 6l6 6-6 6",
});

let items = [], at = -1, shot = null, turnNo = 0, full = false, show = null;
const it = () => items[at];
const ext = n => n.slice(n.lastIndexOf(".") + 1).toLowerCase();
const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });
const isJpeg = i => ["jpg", "jpeg", "jfif"].includes(ext(i.n));
const url = i => backend.media(i.p, i.m + "." + (i.v ?? 0));

/** As in the file manager */
function sortLike(l, { by, down }) {
  const f = { modified: (a, b) => a.m - b.m, created: (a, b) => a.c - b.c, size: (a, b) => a.s - b.s, kind: (a, b) => collator.compare(ext(a.n), ext(b.n)) }[by] ?? ((a, b) => collator.compare(a.n, b.n));
  return l.sort((a, b) => (down ? -1 : 1) * f(a, b) || collator.compare(a.n, b.n));
}

/** Changes the icon of a button with a small pop. */
function swapIcon(b, name) {
  if (b.dataset.i === name) return;
  const first = !b.dataset.i;
  b.dataset.i = name;
  const i = icon(name);
  b.querySelector(".i")?.replaceWith(i);
  if (!first) run(i, [{ transform: "scale(.55)", opacity: .3 }, { transform: "none", opacity: 1 }], { duration: 260, easing: SPRING });
}
/** What a key or the wheel has just changed, for a moment in the middle of the top. */
function hint(i, text) {
  const h = $("hint");
  h.replaceChildren(icon(i), el("span", {}, text));
  h.classList.add("on");
  clearTimeout(hint.wait);
  hint.wait = setTimeout(() => h.classList.remove("on"), 900);
}
/** A menu over a button at the bottom. */
function above(b, list) {
  const r = b.getBoundingClientRect(), high = list.reduce((a, i) => a + (i ? 28 : 11), 12);
  b.setAttribute("data-open", "");
  awake();
  return menu(list, r.left, Math.max(8, r.top - high - 12)).finally(() => { b.removeAttribute("data-open"); awake(); });
}

// On show

const ready = new Map();
/** Pictures beside the one on show are read ahead. */
function ahead() {
  const near = [1, -1].map(d => items[at + d]).filter(i => i && !i.video && i.plain && i.s < 4e7);
  for (const i of near) if (!ready.has(url(i))) { const e = picture(i); ready.set(url(i), e); e.decode().catch(() => {}); }
  for (const k of ready.keys()) if (ready.size > 4 && !near.some(i => url(i) === k)) ready.delete(k);
}
function picture(i) { const e = new Image(); e.crossOrigin = "anonymous"; e.draggable = false; e.alt = i.n; e.src = url(i); return e; }

const loaded = e => e.tagName === "VIDEO"
  ? new Promise((r, no) => { if (e.error) no(); e.addEventListener("loadeddata", () => e.videoWidth ? r() : no(), { once: true }); e.addEventListener("loadedmetadata", () => e.videoWidth || no(), { once: true }); e.addEventListener("error", no, { once: true }); })
  : e.decode().catch(() => { if (!e.naturalWidth) throw 0; });

/** Shows the item `n`. `way` is where it comes from: 1 the next one, -1 the one before. */
async function open(n, way = 0, quick = false) {
  const i = items[n], me = ++turnNo, old = shot;
  if (!i) return;
  at = n;
  title();
  old?.player?.end();
  const known = ready.get(url(i)), e = i.video ? el("video", { crossorigin: "anonymous", playsinline: true, preload: "auto" }) : known ?? picture(i);
  ready.delete(url(i));
  if (i.video) e.src = url(i);
  const wait = setTimeout(() => me === turnNo && $("view").setAttribute("data-wait", ""), 260);
  const gone = old && leaveShot(old, way, quick);
  let bad = false;
  await Promise.all([gone, loaded(e).catch(() => { bad = true; })]);
  clearTimeout(wait);
  if (me !== turnNo) { if (i.video) { e.removeAttribute("src"); e.load(); } return; }
  $("view").removeAttribute("data-wait");
  // Icons drawn as vectors have no size of their own.
  const w = e.videoWidth || e.naturalWidth || 1024, h = e.videoHeight || e.naturalHeight || 1024;
  const box = el("div", { class: "shot" }, bad ? await wrong(i) : e);
  if (me !== turnNo) return;
  shot = { i, e, box, w, h, bad };
  if (!bad) {
    e.className = "it";
    e.toggleAttribute("data-vector", ext(i.n) === "svg");
    shot.lay = lay(e, w, h, zoomed);
    if (i.video) shot.player = player(e, i, url(i));
  }
  $("view").replaceChildren(box);
  if (!open.first) { open.first = true; await backend.call("fit", bad ? { w: 620, h: 420 } : { w, h }).catch(() => {}); }
  shot.lay?.fit(true);
  if (!quick) run(box, way ? [{ opacity: 0, transform: `translateX(${way * 30}px)` }, { opacity: 1, transform: "none" }] : [{ opacity: 0, transform: "scale(.96)" }, { opacity: 1, transform: "none" }], { duration: way ? 260 : 340, easing: "cubic-bezier(.2, .8, .3, 1)" });
  theme();
  document.documentElement.toggleAttribute("data-bad", bad);
  glow(i, bad);
  tools();
  mark();
  facts();
  shot.player?.begin();
  ahead();
}
function leaveShot(s, way, quick) {
  s.lay?.end();
  if (quick || calm.matches || document.hidden) return;
  return s.box.animate([{ opacity: 1, transform: "none" }, { opacity: 0, transform: way ? `translateX(${-way * 30}px)` : "scale(.97)" }], { duration: 130, easing: "cubic-bezier(.6, 0, .9, .5)", fill: "forwards" }).finished.catch(() => {});
}
/** The colours of the picture, softly around it. A video stands in the dark. */
function glow(i, bad) {
  const l = $("light"), e = el("i");
  if (!i.video && !bad) e.style.backgroundImage = `url("${backend.thumb(i.p, 96, i.m + "." + (i.v ?? 0)).replace(/["\\\n]/g, encodeURIComponent)}")`;
  l.append(e);
  run(e, [{ opacity: 0 }, { opacity: 1 }], { duration: 420, easing: "ease" }).finished.catch(() => {}).then(() => { while (l.firstChild !== e && l.contains(e)) l.firstChild.remove(); });
}
async function wrong(i) {
  const x = ext(i.n), raw = ["dng", "cr2", "cr3", "nef", "arw"].includes(x);
  const need = i.video ? ((await backend.call("inside", { path: i.p }).catch(() => null))?.hevc ? "hevc" : "") : x.startsWith("hei") ? "heif" : raw ? "raw" : "";
  return el("div", { class: "wrong" }, icon("broken"), el("strong", {}, tr(i.video ? "cantVideo" : "cantPicture")), el("p", {}, tr({ hevc: "needHevc", heif: "needHeif", raw: "needRaw" }[need] ?? "damaged")),
    el("div", { class: "buttons" }, need && el("button", { class: "gbtn main", onclick: () => backend.call("store", { what: need }).catch(fail) }, tr("get")), el("button", { class: "gbtn", onclick: () => otherApps(i) }, tr("openWith"))));
}
function step(d, quick) {
  if (!items.length) return;
  const n = at + d;
  if (n < 0 || n >= items.length) {
    // The end of the folder gives a little.
    if (shot && !quick) run(shot.box, [{ transform: "none" }, { transform: `translateX(${-d * 14}px)`, offset: .35 }, { transform: "none" }], { duration: 300, easing: "ease-out" });
    return;
  }
  return open(n, d, quick);
}

// Around it

function title() {
  const i = it(), t = $("title");
  t.firstElementChild.textContent = i?.n ?? "";
  t.lastElementChild.textContent = items.length > 1 ? tr("of", at + 1, items.length) : "";
  backend.title(i?.n ?? "Ultra View");
  $("before").classList.toggle("off", at <= 0);
  $("next").classList.toggle("off", at >= items.length - 1);
}
let percent, keepTurn;
const tool = (i, k, act, more = {}) => el("button", { class: "tool", title: tr(k), "aria-label": tr(k), onclick: act, ...more }, icon(i));
function tools() {
  const bar = $("bar"), s = shot, video = !!s?.player;
  document.documentElement.toggleAttribute("data-video", video);
  $("look")?.remove();
  percent = keepTurn = null;
  const wide = tool(full ? "small" : "full", full ? "small" : "full", () => setFull(!full), { id: "wide" });
  const strip = tool("strip", "strip", () => setStrip(!S.strip), { "data-on": S.strip, hidden: items.length < 2 });
  const from = bar.offsetWidth;
  if (video) { bar.replaceChildren(...s.player.controls(), strip, wide); $("low").append(s.player.look); }
  else if (!s || s.bad) bar.replaceChildren(strip, tool("trash", "trash", trash), wide);
  else {
    percent = el("button", { class: "tool word percent", title: tr("real"), onclick: () => s.lay.fitted ? s.lay.zoom(s.lay.real) : s.lay.fit() });
    keepTurn = el("button", { class: "gbtn main keep", onclick: saveTurn, inert: true }, el("span", {}, tr("saveTurn")));
    bar.replaceChildren(tool("minus", "zoomOut", () => s.lay.by(1 / 1.4)), percent, tool("plus", "zoomIn", () => s.lay.by(1.4)), el("hr"), tool("turn", "turn", () => turn(90)), keepTurn, tool("trash", "trash", trash), strip, wide);
    zoomed();
  }
  // From one set of buttons to the other the bar changes its width, not its place.
  bar.style.width = "";
  const to = bar.offsetWidth;
  if (from && Math.abs(from - to) > 2) run(bar, [{ width: from + "px" }, { width: to + "px" }], { duration: 320, easing: EASE });
  requestAnimationFrame(() => video ? bar.style.backdropFilter = "" : lens(bar, 22));
}
function zoomed() {
  const l = shot?.lay;
  if (!l) return;
  if (percent) percent.textContent = l.percent + " %";
  $("view").toggleAttribute("data-loose", l.loose);
  if (keepTurn) {
    const on = isJpeg(shot.i) && l.quarters !== 0;
    if (on === keepTurn.inert) { keepTurn.inert = !on; keepTurn.classList.toggle("on", on); $("bar").style.backdropFilter = ""; }
  }
}
function turn(d) {
  if (!shot?.lay) return;
  shot.lay.turn(d);
  awake();
}
async function saveTurn() {
  const s = shot, q = s?.lay?.quarters;
  if (!q || !isJpeg(s.i)) return;
  keepTurn.disabled = true;
  try {
    await backend.call("turn", { path: s.i.p, quarters: q });
    s.i.v = (s.i.v ?? 0) + 1;
    toast(tr("turnSaved"));
    thumbs();
    // The turned file takes the place of the turned picture, unseen.
    if (shot === s) await open(at, 0, true);
  } catch (e) { e === "turn" ? toast(tr("noTurn")) : fail(e); }
  if (keepTurn) keepTurn.disabled = false;
}

// The row of small pictures

function thumbs() {
  const box = $("strip"), first = items.findIndex(i => i.p === box.firstChild?.dataset?.p) < 0;
  if (!S.strip) return;
  box.replaceChildren(...items.map((i, n) => el("button", { role: "option", "data-p": i.p, title: i.n, "aria-label": i.n, onclick: () => n !== at && open(n, Math.sign(n - at)) }, i.video && icon("play"))));
  const seen = new IntersectionObserver(l => { for (const x of l) if (x.isIntersecting) { seen.unobserve(x.target); const i = items.find(i => i.p === x.target.dataset.p); if (i) { const g = el("img", { alt: "", draggable: "false", onerror: e => e.target.remove() }); g.src = backend.thumb(i.p, 60, i.m + "." + (i.v ?? 0)); x.target.prepend(g); } } }, { root: box, rootMargin: "0px 400px" });
  thumbs.seen?.disconnect();
  thumbs.seen = seen;
  for (const b of box.children) seen.observe(b);
  mark(first);
}
function mark(at_once) {
  const box = $("strip"), b = box.children[at];
  for (const x of box.querySelectorAll("[aria-selected]")) x.removeAttribute("aria-selected");
  if (!S.strip || !b) return;
  b.setAttribute("aria-selected", "true");
  box.scrollTo({ left: b.offsetLeft + b.offsetWidth / 2 - box.clientWidth / 2, behavior: at_once || calm.matches ? "instant" : "smooth" });
}
function setStrip(on, first) {
  S.strip = on;
  document.documentElement.toggleAttribute("data-strip", on && items.length > 1);
  $("bar").querySelector("[data-i=strip]");
  for (const b of $("bar").children) if (b.title === tr("strip")) b.toggleAttribute("data-on", on);
  if (on) thumbs();
  if (!first) backend.call("keep", { strip: on }).catch(() => {});
}

// Facts

async function facts() {
  const box = $("info"), s = shot;
  document.documentElement.toggleAttribute("data-info", S.info);
  box.inert = !S.info;
  $("infos").toggleAttribute("data-on", S.info);
  if (!S.info || !s) return;
  const i = s.i, f = await backend.call("facts", { path: i.p }).catch(() => ({}));
  if (shot !== s) return;
  const row = (k, v) => v && el("div", {}, el("span", {}, tr(k)), el("b", {}, v));
  const mp = s.w * s.h / 1e6;
  box.replaceChildren(el("strong", {}, i.n),
    el("section", {}, row("pixels", !s.bad && `${s.w} × ${s.h}` + (!i.video && mp >= 1 ? ` (${mp.toLocaleString(lang(), { maximumFractionDigits: 1 })} MP)` : "")), row("length", s.player && clock(s.e.duration)), row("size", bytes(i.s)), row("rate", f.rate), row("bits", f.bits)),
    ...(["taken", "coded", "camera", "lens"].some(k => f[k]) ? [el("section", {}, ...["taken", "coded", "camera", "lens", "aperture", "exposure", "iso", "focal"].map(k => row(k, f[k])))] : []),
    el("section", {}, row("created", date(i.c)), row("modified", date(i.m)), row("folder", i.p.slice(0, i.p.lastIndexOf("\\")))));
}
function setInfo(on) { S.info = on; backend.call("keep", { info: on }).catch(() => {}); facts(); }

// What can be done with it

async function copyPicture() {
  const s = shot;
  if (!s || s.bad) return;
  try {
    const q = s.lay.quarters, [w, h] = q % 2 ? [s.h, s.w] : [s.w, s.h];
    const c = el("canvas", { width: w, height: h }), g = c.getContext("2d");
    g.translate(w / 2, h / 2);
    g.rotate(q * Math.PI / 2);
    g.drawImage(s.e, -s.w / 2, -s.h / 2, s.w, s.h);
    await navigator.clipboard.write([new ClipboardItem({ "image/png": new Promise((r, no) => c.toBlob(b => b ? r(b) : no(new Error("png")), "image/png")) })]);
    toast(tr("copied"));
  } catch (e) { fail(e); }
}
async function trash() {
  const i = it(), s = shot;
  // While the next one is still being read, the user has not seen what would go.
  if (!i || s?.i !== i || trash.busy) return;
  trash.busy = true;
  try { await bin(i, s); } finally { trash.busy = false; }
}
async function bin(i, s) {
  if (!await backend.call("has_bin", { path: i.p }).catch(() => true)) {
    if (await ask({ title: tr("deleteQ"), text: tr("deleteText", i.n), buttons: [{ key: null, text: tr("cancel") }, { key: "del", text: tr("del"), red: true, main: true }] }) !== "del") return;
  }
  try {
    // A video that is being read cannot go.
    s?.player?.end();
    await backend.call("trash", { path: i.p });
    if (s) await run(s.box, [{ opacity: 1, transform: "none" }, { opacity: 0, transform: "translateY(26px) scale(.86)" }], { duration: 200, easing: "cubic-bezier(.6, 0, .9, .5)", fill: "forwards" }).finished;
    items = items.filter(x => x !== i);
    shot = null;
    if (items.length) { at = Math.min(at, items.length - 1); thumbs(); await open(at); setStrip(S.strip, true); } else none();
    toast(tr("trashed", i.n), [tr("undo"), async () => {
      try { if (await backend.call("undo")) await list(i.p); } catch (e) { fail(e); }
    }]);
  } catch (e) { if (s?.player && shot === s) open(at, 0, true); fail(e); }
}
function none() {
  at = -1;
  title();
  $("view").replaceChildren(el("div", { class: "shot" }, el("div", { class: "wrong" }, icon("pictures"), el("p", {}, tr("nothing")))));
  $("light").replaceChildren();
  tools();
  setStrip(S.strip, true);
}
async function otherApps(i) {
  const l = await backend.call("apps", { path: i.p }).catch(() => []), r = $("more").getBoundingClientRect();
  menu(appItems(i, l), r.left, r.bottom + 7);
}
const appItems = (i, l) => {
  const go = name => { shot?.e.pause?.(); backend.call("open_with", { path: i.p, name }).catch(fail); };
  return [...l.map(name => ({ icon: "open", text: name, act: () => go(name) })), l.length && null, { icon: "apps", text: tr("otherApp"), act: () => go("") }].filter(x => x !== 0);
};
async function allItems() {
  const i = it();
  if (!i) return [];
  const l = await backend.call("apps", { path: i.p }).catch(() => []), good = shot && !shot.bad, still = good && editable(i);
  return [
    good && { icon: "copy", text: tr(i.video ? "copyFrame" : "copyPicture"), note: "Ctrl C", act: copyPicture },
    still && { icon: "text", text: tr("readText"), act: () => backend.call("read", { path: i.p }).catch(fail) },
    { icon: "file", text: tr("copyFile"), note: "Ctrl Shift C", act: copyFile },
    { icon: "send", text: tr("send"), act: () => backend.call("send", { path: i.p }).catch(fail) }, null,
    still && { icon: "rename", text: tr("edit"), note: "E", act: edit },
    { icon: "apps", text: tr("openWith"), sub: appItems(i, l) },
    { icon: "folder", text: tr("showIn"), act: () => backend.call("reveal", { path: i.p }).catch(fail) },
    !i.video && ["jpg", "jpeg", "png", "bmp"].includes(ext(i.n)) && { icon: "wallpaper", text: tr("wallpaper"), act: () => backend.call("wallpaper", { path: i.p }).then(() => toast(tr("wallpaperSet")), fail) },
    !i.video && { icon: "printer", text: tr("print"), note: "Ctrl P", act: print },
    items.length > 1 && { icon: "slides", text: tr("slides"), note: "F5", act: slides }, null,
    good && i.video && { icon: "turn", text: tr("turn"), note: "R", act: () => turn(90) },
    { icon: "trash", text: tr("trash"), note: "Delete", red: true, act: trash },
  ].filter(x => x !== false && x != null || x === null).filter((x, n, a) => x !== null || a[n - 1] !== null);
}
/** Drawings and moving pictures would lose what makes them so. */
const editable = i => !i.video && !["svg", "gif"].includes(ext(i.n));
const edit = () => it() && shot?.i === it() && !shot.bad && editable(it()) && backend.call("edit", { path: it().p }).catch(fail);
const copyFile = () => it() && backend.call("copy_file", { path: it().p }).then(() => toast(tr("fileCopied")), fail);
const print = () => it() && !it().video && backend.call("print", { path: it().p }).catch(fail);

// The whole monitor

async function setFull(on) {
  if (!on) endSlides();
  full = on;
  document.documentElement.toggleAttribute("data-full", on);
  theme();
  try { await backend.full(on); } catch (e) { fail(e); }
  const b = $("wide");
  if (b) { swapIcon(b, on ? "small" : "full"); b.title = tr(on ? "small" : "full"); }
}
async function slides() {
  if (!full) await setFull(true);
  if (at === items.length - 1) await open(0);
  show = true;
  turnPage();
}
function turnPage() {
  clearTimeout(turnPage.wait);
  // A video shows itself to its end.
  if (show && !shot?.player) turnPage.wait = setTimeout(async () => { if (!show) return; if (at < items.length - 1) { await step(1); turnPage(); } else endSlides(); }, 4500);
}
function endSlides() { show = null; clearTimeout(turnPage.wait); }
async function ended() { if (show) { if (at < items.length - 1) { await step(1); turnPage(); } else endSlides(); } }

// Controls come with the pointer and go when it rests.

let rest;
const busy = () => menu.is() || document.querySelector(".veil, .slide[data-held], .glass:hover, #title:hover, #strip:hover") || document.activeElement?.matches?.(":focus-visible");
function awake() {
  const r = document.documentElement;
  r.removeAttribute("data-rest");
  clearTimeout(rest);
  rest = setTimeout(function sleep() { if (busy() || !shot || shot.bad) rest = setTimeout(sleep, 700); else r.setAttribute("data-rest", ""); }, 2200);
}
let lastX, lastY;
addEventListener("pointermove", e => { if (e.clientX !== lastX || e.clientY !== lastY) { lastX = e.clientX; lastY = e.clientY; awake(); } });
document.documentElement.addEventListener("pointerleave", () => { clearTimeout(rest); if (!menu.is() && shot && !shot.bad && !document.querySelector(".slide[data-held]")) rest = setTimeout(() => document.documentElement.setAttribute("data-rest", ""), 350); });

// Pointer on the picture

let press = null;
$("view").addEventListener("pointerdown", e => {
  if (e.button || !shot || e.target.closest("button")) return;
  press = { x: e.clientX, y: e.clientY, moved: false, pan: shot.lay?.loose };
  if (press.pan) { $("view").setPointerCapture(e.pointerId); $("view").setAttribute("data-held", ""); }
});
$("view").addEventListener("pointermove", e => {
  if (!press) return;
  const dx = e.clientX - press.x, dy = e.clientY - press.y;
  if (!press.moved && Math.hypot(dx, dy) < 4) return;
  press.moved = true;
  if (press.pan) { shot.lay.pan(dx, dy); press.x = e.clientX; press.y = e.clientY; }
  // Not larger than the window: the window itself is moved.
  else { press = null; if (!full) backend.move(); }
});
for (const n of ["pointerup", "pointercancel"]) $("view").addEventListener(n, () => {
  $("view").removeAttribute("data-held");
  if (press && !press.moved && n === "pointerup" && shot?.player) shot.player.toggle();
  press = null;
});
$("view").addEventListener("dblclick", e => { if (shot?.player) setFull(!full); else shot?.lay?.swap(e.clientX, e.clientY); });
$("view").addEventListener("wheel", e => {
  e.preventDefault();
  if (!shot?.lay) return;
  const wheel = e.deltaMode === 1 ? 33 : 1, dy = e.deltaY * wheel, dx = e.deltaX * wheel;
  if (shot.player && !e.ctrlKey) { if (dy) { awake(); shot.player.sound(Math.max(0, Math.min(1, (S.muted ? 0 : S.volume) - Math.sign(dy) * .05)), true); } return; }
  // Two fingers on a touchpad push, a wheel zooms.
  if (!e.ctrlKey && dx && shot.lay.loose) return shot.lay.pan(-dx, -dy);
  shot.lay.by(Math.exp(-dy * (e.ctrlKey && Math.abs(dy) < 40 ? .012 : .0019)), e.clientX, e.clientY);
}, { passive: false });
addEventListener("contextmenu", async e => { e.preventDefault(); if (e.target.closest(".menu, .veil")) return; menu(await allItems(), e.clientX, e.clientY); });
for (const n of ["dragstart", "dragover", "drop"]) addEventListener(n, e => e.preventDefault());

// Keys

addEventListener("keydown", e => {
  if (menu.is() || document.querySelector(".veil:not([inert])")) return;
  const k = e.key.length === 1 ? e.key.toLowerCase() : e.key, c = e.ctrlKey, p = shot?.player, l = shot?.lay;
  if (e.altKey) return;
  const on = document.activeElement?.closest?.("button");
  if (on && (k === "Enter" || k === " ")) return;
  const go = (d) => { endSlides(); step(d, e.repeat); };
  const acts = c ? {
    ArrowRight: () => go(1), ArrowLeft: () => go(-1), c: () => e.shiftKey ? copyFile() : copyPicture(), p: print, w: () => backend.close(), 0: () => l?.fit(), 1: () => l?.zoom(l.real), "+": () => l?.by(1.4), "=": () => l?.by(1.4), "-": () => l?.by(1 / 1.4), z: () => {},
  } : {
    PageDown: () => go(1), PageUp: () => go(-1), Delete: trash, F11: () => setFull(!full), f: () => setFull(!full), F5: slides, i: () => setInfo(!S.info), t: () => setStrip(!S.strip), e: edit, r: () => turn(e.shiftKey ? -90 : 90), "+": () => l?.by(1.4), "=": () => l?.by(1.4), "-": () => l?.by(1 / 1.4),
    Escape: () => full ? setFull(false) : backend.close(), ContextMenu: () => {},
    ...(p ? {
      " ": p.toggle, k: p.toggle, ArrowRight: () => p.seek(5), ArrowLeft: () => p.seek(-5), l: () => p.seek(10), j: () => p.seek(-10), ArrowUp: () => p.sound(Math.min(1, (S.muted ? 0 : S.volume) + .05), true), ArrowDown: () => p.sound(Math.max(0, (S.muted ? 0 : S.volume) - .05), true), m: () => p.sound(null, true),
      ",": () => p.frame(-1), ".": () => p.frame(1), "<": () => p.faster(-1), ">": () => p.faster(1), c: p.words, p: p.floating, Home: () => p.to(0), End: () => p.to(1), ...Object.fromEntries([...Array(10).keys()].map(n => [n, () => p.to(n / 10)])),
    } : { ArrowRight: () => go(1), ArrowLeft: () => go(-1), " ": () => go(1), Backspace: () => go(-1), ArrowUp: () => l?.loose ? l.glide(0, 90) : go(-1), ArrowDown: () => l?.loose ? l.glide(0, -90) : go(1), Home: () => open(0, -1), End: () => open(items.length - 1, 1), 0: () => l?.fit(), 1: () => l?.zoom(l.real), Enter: () => l?.swap() }),
  };
  const f = acts[k];
  if (!f || e.repeat && ["e", "f", "F11", "Delete", "i", "t", "Escape", " ", "k"].includes(k) && (p || k !== " ")) return f && e.preventDefault();
  e.preventDefault();
  if (!["Escape"].includes(k) && p) awake();
  f();
});
addEventListener("mouseup", e => e.button === 3 ? step(-1) : e.button === 4 && step(1));
addEventListener("mousedown", e => e.button && e.button !== 2 && e.preventDefault());

// Start

const systemDark = matchMedia("(prefers-color-scheme: dark)");
/** Light or dark as our other windows; films and the whole monitor are dark in any case. */
function theme() {
  const t = S.values.settings_theme ?? "auto";
  document.documentElement.dataset.theme = full || it()?.video || (t === "auto" ? systemDark.matches : t === "dark") ? "dark" : "light";
}
systemDark.addEventListener("change", theme);
const ACCENTS = { blue: "#3478f6", purple: "#9a55a3", pink: "#e55a9c", red: "#ec5f5d", orange: "#e8883a", yellow: "#f6c844", green: "#6fb24c", gray: "#8c8c8c" };
/** Colours as in the file manager. */
function dress() {
  const r = document.documentElement, rgb = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16)), vivid = h => Math.max(...rgb(h)) - Math.min(...rgb(h)) >= .14 * 255;
  r.lang = lang();
  theme();
  const a = ACCENTS[S.values.accent] ?? (S.accent && vivid(S.accent) ? S.accent : ACCENTS.blue), [x, g, b] = rgb(a);
  r.style.setProperty("--accent", a);
  r.style.setProperty("--on", .299 * x + .587 * g + .114 * b > .7 * 255 ? "#1d1d1f" : "#fff");
  r.dataset.lights = S.values.win_buttons === "right" ? "right" : "left";
  for (const [id, k] of [["redlight", "close"], ["yellowlight", "minimize"], ["greenlight", "maximize"], ["infos", "info"], ["more", "more"], ["before", "before"], ["next", "next"]]) { $(id).title = tr(k); $(id).setAttribute("aria-label", tr(k)); }
}
async function list(path) {
  const f = await backend.call("folder", { path });
  items = sortLike(f.items, f);
  // A picture dropped out of the folder in the meantime
  const n = Math.max(0, items.findIndex(i => i.p.toLowerCase() === path.toLowerCase()));
  setStrip(S.strip, true);
  await open(n);
}
/** The folder may have changed while the window was in the back. */
async function again() {
  const i = it();
  if (!i || again.on) return;
  again.on = true;
  try {
    const f = await backend.call("folder", { path: i.p }), key = l => l.map(x => x.p + x.m).join("|");
    if (it() !== i) return;
    const old = new Map(items.map(x => [x.p, x])), l = sortLike(f.items, f);
    if (key(l) === key(items)) return;
    items = l.map(x => { const o = old.get(x.p); return o && o.m === x.m ? o : x; });
    at = Math.max(0, items.findIndex(x => x.p === i.p));
    if (shot && items[at].m !== i.m && !i.video) await open(at, 0, true); else if (shot) shot.i = items[at];
    title();
    setStrip(S.strip, true);
  } catch { /* It is gone; what is on show stays until the user goes on. */ } finally { again.on = false; }
}

$("before").append(icon("back"));
$("next").append(icon("forward"));
$("infos").append(icon("info"));
$("more").append(icon("more"));
$("before").addEventListener("click", () => { endSlides(); step(-1); });
$("next").addEventListener("click", () => { endSlides(); step(1); });
$("infos").addEventListener("click", () => setInfo(!S.info));
$("more").addEventListener("click", async e => { const b = e.currentTarget, l = await allItems(); if (l.length) menu.under(b, l); });
$("redlight").addEventListener("click", () => backend.close());
$("yellowlight").addEventListener("click", () => backend.minimize());
$("greenlight").addEventListener("click", () => full ? setFull(false) : backend.maximize());
for (const n of ["top", "title"]) $(n).setAttribute("data-tauri-drag-region", "");
for (const e of $("title").children) e.setAttribute("data-tauri-drag-region", "");
$("strip").addEventListener("wheel", e => { e.preventDefault(); $("strip").scrollLeft += e.deltaY || e.deltaX; }, { passive: false });
for (const n of ["focus", "blur"]) addEventListener(n, () => document.documentElement.toggleAttribute("data-back", !document.hasFocus()));
new ResizeObserver(() => shot?.lay?.resized()).observe($("view"));

(async () => {
  // Something appears soon even if the first file is slow.
  const shown = setTimeout(() => backend.show(), 900);
  try {
    S = await backend.call("state");
    dress();
    awake();
    await list(S.at);
    await document.fonts.ready;
  } catch (e) { none(); fail(e); }
  clearTimeout(shown);
  await backend.show();
  addEventListener("focus", again);
  backend.on("changed", async () => { const n = await backend.call("state"); Object.assign(S, { values: n.values, accent: n.accent }); dress(); tools(); title(); });
})();
