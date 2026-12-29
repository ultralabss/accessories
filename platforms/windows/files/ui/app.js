"use strict";
let prefs, side, kinds = {}, KNOWN = [];
const VIRTUAL = ["home", "recents", "apps", "pc"];
const cut = new Set(), removing = new Set();
const systemDark = matchMedia("(prefers-color-scheme: dark)");

// Tabs: each has its own way back, selection and place on the page.
const newTab = at => ({ at, past: [], future: [], sel: new Set(), focus: -1, anchor: -1, scroll: {} });
let tabs = [], now = 0;
const tab = () => tabs[now];
/** What is on show: { at, el, files, items, all, kind } */
let view = null;

// Names of places

const pinName = p => TEXT[p.id] ? tr(p.id) : p.name;
const isPath = at => !VIRTUAL.includes(at);
const parentOf = p => { const d = p.replace(/\\+$/, ""), i = d.lastIndexOf("\\"); return i < 0 ? null : d.startsWith("\\\\") && i < 3 ? null : i === 2 ? d.slice(0, 3) : d.slice(0, i); };
const same = (a, b) => a?.toLowerCase().replace(/\\+$/, "") === b?.toLowerCase().replace(/\\+$/, "");
const under = (p, root) => same(p, root) || p.toLowerCase().startsWith(root.toLowerCase().replace(/\\+$/, "") + "\\");
/** The way to a place, beginning with the nearest one that has a name in the sidebar. */
function crumbs(at) {
  if (!isPath(at)) return [{ name: tr(at), at }];
  const roots = [...side.pins.filter(p => p.path).map(p => ({ name: pinName(p), at: p.path })), ...KNOWN.map(p => ({ name: tr(p.id), at: p.path })), ...side.others.map(o => ({ name: placeName(o), at: o.path }))];
  const root = roots.filter(r => under(at, r.at)).sort((a, b) => b.at.length - a.at.length)[0];
  const drive = side.drives.find(d => under(at, d.path));
  const out = root ? [root] : drive ? [{ name: tr("pc"), at: "pc" }, { name: driveName(drive), at: drive.path }] : [];
  let p = out.at(-1)?.at.replace(/\\+$/, "") ?? (at.startsWith("\\\\") ? "\\" : "");
  for (const s of at.slice(p.length).split("\\").filter(Boolean)) out.push({ name: s, at: p += "\\" + s });
  return out;
}

// Reading a place

const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });
const DEFAULT = { downloads: { mode: "list", by: "created", down: true }, pictures: { mode: "icons", by: "modified", down: true }, apps: { mode: "icons", by: "name", down: false }, recents: { mode: "icons", by: null, down: true } };
const viewKey = at => isPath(at) ? at.toLowerCase().replace(/\\+$/, "") : at;
function look(at) {
  const known = KNOWN.find(k => same(k.path, at))?.id;
  return { mode: "list", by: "name", down: false, ...DEFAULT[known ?? at], ...prefs.views[viewKey(at)] };
}
function sorted(items, { by, down }) {
  if (!by) return items;
  const f = {
    name: (a, b) => collator.compare(a.n, b.n), modified: (a, b) => a.m - b.m, created: (a, b) => a.c - b.c, size: (a, b) => a.s - b.s,
    kind: (a, b) => collator.compare(kinds[ext(a.n)] ?? "", kinds[ext(b.n)] ?? ""), publisher: (a, b) => collator.compare(a.publisher, b.publisher), version: (a, b) => collator.compare(a.version, b.version),
  }[by];
  const s = down ? -1 : 1;
  // Folders stay on top when sorted by name, kind or size; by date they stand among the rest.
  const top = by === "modified" || by === "created" ? () => 0 : (a, b) => b.d - a.d;
  return items.sort((a, b) => top(a, b) || s * f(a, b) || collator.compare(a.n, b.n));
}
async function learnKinds(items) {
  const new_ = [...new Set(items.filter(i => !i.d && !i.app).map(i => ext(i.n)))].filter(e => !(e in kinds));
  if (new_.length) Object.assign(kinds, await backend.call("kinds", { exts: new_ }).catch(() => ({})));
}
const keyed = l => { for (const i of l) i.k = i.p; return l; };
async function load(at) {
  if (at === "home") return keyed(await backend.call("recents", { n: 6 }));
  if (at === "pc") return backend.call("pc");
  if (at === "recents") { const l = keyed(await backend.call("recents", { n: 200 })); await learnKinds(l); return l; }
  if (at === "apps") return (await backend.call("programs")).map(a => ({ ...a, n: a.name, k: a.remove + "|" + a.open + "|" + a.name, p: a.exe, d: false, s: a.bytes, m: 0, app: true }));
  const l = keyed(await backend.call("list", { path: at }));
  await learnKinds(l);
  return l;
}

/** The items of the place as they are shown now: searched, sorted and in groups. */
function arrange(v) {
  const o = look(v.at), words = $("q").value.trim().toLowerCase();
  let items = v.found ?? v.all, groups = null, columns = v.found ? ["where", "modified", "size"] : ["modified", "kind", "size"];
  if (v.at === "apps") {
    columns = ["publisher", "version", "size"];
    items = items.filter(i => i.n.toLowerCase().includes(words) || i.publisher.toLowerCase().includes(words));
    const main = sorted(items.filter(i => i.open.startsWith("shell:")), o), rest = sorted(items.filter(i => !i.open.startsWith("shell:")), o);
    items = [...main, ...rest];
    groups = rest.length ? [[main.length ? tr("inStart") : "", main.length], [tr("otherApps"), rest.length]] : null;
  } else if (v.at === "recents" && !v.found) {
    columns = ["why", "modified", "size"];
    items = items.filter(i => i.n.toLowerCase().includes(words));
    const t = midnight(), names = ["today", "yesterday", "week", "older"].map(k => tr(k)), n = [0, 0, 0, 0];
    for (const i of items) n[i.when >= t ? 0 : i.when >= t - 864e5 ? 1 : i.when >= t - 6 * 864e5 ? 2 : 3]++;
    groups = names.map((k, i) => [k, n[i]]).filter(g => g[1]);
  } else {
    items = sorted(items.filter(i => prefs.hidden || !i.h), o);
  }
  v.items = items;
  v.files.set(items, { ...o, groups, columns, by: o.by }, v.drawn);
  v.drawn = true;
  v.el.querySelector(".empty")?.remove();
  if (!items.length && !v.searching) v.el.append(el("div", { class: "empty" }, icon(words ? "search" : v.at === "recents" ? "recents" : "folder"), el("span", {}, tr(words ? "nothing" : v.at === "recents" ? "noRecents" : "empty"))));
}

let turn = 0;
/** Shows a place. `way`: 1 deeper, -1 back, 0 neither. */
async function go(at, way = null, keep = false) {
  menu.close();
  preview.close();
  const t = tab(), from = t.at, n = ++turn;
  if (!keep && view && !same(from, at)) { t.past.push(from); t.future = []; }
  if (way == null) way = !view || !isPath(at) || !isPath(from) ? 0 : same(at, from) ? 0 : under(at, from) ? 1 : under(from, at) ? -1 : 0;
  if (view) t.scroll[view.at] = view.files?.box.scrollTop ?? view.el.scrollTop;
  t.at = at;
  if (!same(from, at)) { t.sel = new Set(); t.focus = t.anchor = -1; }
  endSearch();
  $("q").value = "";
  bars();
  // A place that answers slowly says so; the old one stays until then.
  const wait = setTimeout(() => n === turn && stage(el("div", { class: "loading" }, el("i"), tr("loading")), 0), 250);
  let data, error;
  try { data = await load(at); } catch (e) { error = String(e); }
  clearTimeout(wait);
  if (n !== turn) return;
  const v = { at, all: data };
  if (error) {
    v.el = el("div", { class: "empty" }, icon("folder"), el("span", {}, TEXT[error] ? tr(error) : error));
    v.items = [];
  } else if (at === "home" || at === "pc") {
    v.el = at === "home" ? homePage(data) : pcPage(data);
    v.items = at === "home" ? data : [];
  } else {
    v.files = new Files();
    v.el = el("div", { class: "place" }, v.files.box);
  }
  view?.files?.gone();
  view = v;
  stage(v.el, way);
  if (v.files) arrange(v);
  (v.files?.box ?? v.el).scrollTop = keep ? t.scroll[at] ?? 0 : 0;
  // Coming back up, the folder one was in is selected.
  if (way === -1 && v.files && isPath(from)) {
    const i = v.items.findIndex(i => i.d && under(from, i.p));
    if (i >= 0) select(i);
  }
  bars();
  backend.call("watch", { path: isPath(at) && !error ? at : "" }).catch(() => {});
}
/** Changes what stands in the window: the old goes, then the new comes, never both at once. */
function stage(e, way) {
  const box = $("stage"), old = box.lastElementChild;
  for (const x of [...box.children].slice(0, -1)) x.remove();
  if (!old || calm.matches) return box.replaceChildren(e);
  old.inert = true;
  const OUT = 110, IN = 240;
  run(old, [{ opacity: 1, transform: "none" }, { opacity: 0, transform: `translateX(${-24 * way}px)` }], { duration: OUT, easing: "cubic-bezier(.6, 0, .9, .5)", fill: "forwards" }).finished.finally(() => old.remove());
  box.append(e);
  run(e, [{ opacity: 0, transform: way ? `translateX(${28 * way}px)` : "translateY(6px)" }, { opacity: 1, offset: .6 }, { opacity: 1, transform: "none" }], { duration: IN, delay: OUT, easing: "cubic-bezier(.5, 0, .1, 1)", fill: "backwards" });
}
/** Reads the place again after a change and keeps what is selected. */
async function refresh() {
  const v = view, n = turn;
  if (!v || v.at === "pc") return;
  let data;
  try { data = await load(v.at); } catch (e) { return String(e) === "gone" && n === turn && go(parentOf(v.at) ?? "home", -1, true); }
  if (v !== view || n !== turn) return;
  v.all = data;
  if (!v.files) {
    if (v.at === "home") { const e = homePage(data); v.items = data; e.scrollTop = v.el.scrollTop; v.el.replaceWith(e); v.el = e; }
    return;
  }
  if (v.found) return;
  arrange(v);
  const all = new Set(v.items.map(i => i.k));
  for (const k of tab().sel) if (!all.has(k)) tab().sel.delete(k);
  v.files.marks();
  foot();
}
const step = d => {
  const t = tab(), [from, to] = d < 0 ? [t.past, t.future] : [t.future, t.past];
  if (!from.length) return;
  to.push(t.at);
  go(from.pop(), d, true);
};
const up = () => { const t = tab().at, p = isPath(t) ? parentOf(t) ?? "pc" : t === "home" ? null : "home"; if (p) go(p, -1); };

// Tabs

function addTab(at = "home") {
  if (view) tab().scroll[view.at] = view.files?.box.scrollTop ?? view.el.scrollTop;
  tabs.splice(now + 1, 0, newTab(at));
  now++;
  go(at, 0, true);
}
function showTab(i) {
  if (i === now) return;
  if (view) tab().scroll[view.at] = view.files?.box.scrollTop ?? view.el.scrollTop;
  now = i;
  view.files?.gone();
  // The place is new to the tab, not one step on from the last.
  view = null;
  go(tab().at, 0, true);
}
function closeTab(i = now) {
  if (tabs.length === 1) return backend.close();
  tabs.splice(i, 1);
  const shown = i === now;
  if (i < now || now === tabs.length) now--;
  if (shown) { view?.files?.gone(); view = null; go(tab().at, 0, true); } else drawTabs();
}
function drawTabs() {
  const box = $("tabs");
  box.classList.toggle("on", tabs.length > 1);
  const nameOf = t => crumbs(t.at).at(-1)?.name ?? t.at;
  box.replaceChildren(...tabs.map((t, i) => el("button", { class: "tab", role: "tab", "aria-selected": String(i === now), "data-drop": isPath(t.at) && t.at, onclick: () => showTab(i), onauxclick: e => e.button === 1 && closeTab(i) },
    el("span", { class: "x", title: tr("close"), onclick: e => { e.stopPropagation(); closeTab(i); } }, icon("cross")), el("span", {}, nameOf(t)))));
}

// The bars around

function bars() {
  if (!side) return;
  const t = tab(), way = crumbs(t.at);
  $("back").disabled = !t.past.length;
  $("forward").disabled = !t.future.length;
  $("where").classList.remove("typing");
  $("where").replaceChildren(...way.flatMap((c, i) => {
    const last = i === way.length - 1;
    return [i ? icon("forward") : null, el("button", { class: last ? "here" : "", title: c.name, "data-drop": isPath(c.at) && c.at, onclick: () => !last && go(c.at, -1) }, c.name)].filter(Boolean);
  }));
  backend.title(way.at(-1)?.name ?? t.at);
  const o = look(t.at), files = !["home", "pc"].includes(t.at);
  for (const b of $("views").children) if (b.dataset.mode) b.setAttribute("aria-checked", String(b.dataset.mode === o.mode));
  $("views").classList.toggle("off", !files);
  $("sort").classList.toggle("off", !files || t.at === "recents");
  $("views").style.setProperty("--at", o.mode === "list" ? 1 : 0);
  $("q").placeholder = tr("search");
  drawTabs();
  markSide();
  foot();
}
function foot() {
  const files = view?.files, sel = files ? chosen() : [];
  const d = side?.drives.find(d => isPath(tab().at) && under(tab().at, d.path));
  const total = sel.filter(i => !i.d).reduce((n, i) => n + i.s, 0);
  $("foot").classList.toggle("on", !!files);
  if (!files) return;
  const words = [view.searching ? tr("searching") : count(view.items.length), sel.length && tr("selected", sel.length) + (total ? ` (${bytes(total)})` : ""), d?.total && !sel.length && tr("free", bytes(d.free)) + bytes(d.total)].filter(Boolean).join("  ·  ");
  const icons = look(view.at).mode === "icons";
  if (!$("foot").firstChild) $("foot").append(el("span"), el("input", { type: "range", min: 40, max: 144, step: 4, "aria-label": tr("size"), oninput: e => { prefs.icon = +e.target.value; e.target.style.setProperty("--p", (prefs.icon - 40) / 104); view.files.canvas.replaceChildren(); view.files.cells.clear(); arrange(view); }, onchange: () => savePrefs({ icon: prefs.icon }) }));
  const [text, range] = $("foot").children;
  text.textContent = words;
  range.classList.toggle("off", !icons);
  range.value = prefs.icon;
  range.style.setProperty("--p", (prefs.icon - 40) / 104);
}

const savePrefs = change => { Object.assign(prefs, change); return backend.call("set_prefs", { change }).catch(fail); };

function drawSide() {
  const pressed = new Set(prefs.closed);
  const row = (at, ic, name, props = {}, ...more) => el("button", { class: "row", title: name, "data-at": at, ...goOn(at), ...props }, icon(ic), el("span", {}, name), ...more);
  const group = (id, title, ...rows) => {
    const body = el("div", { class: "body", id: "g-" + id }, el("div", {}, ...rows));
    const g = el("div", { class: "group" + (pressed.has(id) ? " shut" : "") }, el("button", { class: "title", "aria-expanded": String(!pressed.has(id)), onclick: () => {
      const shut = g.classList.toggle("shut");
      g.firstChild.setAttribute("aria-expanded", String(!shut));
      savePrefs({ closed: shut ? [...prefs.closed, id] : prefs.closed.filter(c => c !== id) });
      markSide(true);
    } }, el("span", {}, title), icon("down")), body);
    return g;
  };
  const list = $("nav"), top = list.scrollTop;
  list.replaceChildren($("mark"),
    row("home", "home", tr("home")), row("recents", "recents", tr("recents")),
    el("button", { class: "row", disabled: true }, icon("shared"), el("span", {}, tr("shared")), el("small", {}, tr("soon"))),
    group("pinned", tr("pinned"), ...side.pins.map(p => row(p.path || p.id, TEXT[p.id] ? p.id : "folder", pinName(p), { "data-pin": p.id, "data-drop": p.path || null, class: "row" + (p.gone ? " faint" : "") }))),
    group("computer", tr("computer"), row("pc", "pc", tr("pc")),
      ...side.drives.map(d => row(d.path, d.kind === "usb" ? "usb" : "drive", driveName(d), { "data-drop": d.path, "data-drive": d.path }, d.kind === "usb" && el("span", { class: "eject", title: tr("eject"), onclick: e => { e.stopPropagation(); eject(d.path); } }, icon("eject")))),
      ...side.others.map(o => row(o.path, o.kind, placeName(o), { "data-drop": o.kind === "network" ? null : o.path }))));
  list.scrollTop = top;
  markSide(true);
}
const eject = path => { if (isPath(tab().at) && under(tab().at, path)) go("pc", 0); backend.call("eject", { path }).catch(fail); };
/** The mark glides behind the row of the place on show, or of the nearest one above it. */
function markSide(still) {
  const m = $("mark"), at = tab().at;
  const rows = [...$("nav").querySelectorAll(".row[data-at]")];
  const r = rows.find(r => same(r.dataset.at, at)) ?? (isPath(at) ? rows.filter(r => isPath(r.dataset.at) && under(at, r.dataset.at)).sort((a, b) => b.dataset.at.length - a.dataset.at.length)[0] : null);
  for (const x of rows) x.toggleAttribute("aria-current", x === r);
  const shut = r?.closest(".shut");
  m.classList.toggle("off", !r || !!shut);
  if (!r) return;
  const place = () => { const a = r.getBoundingClientRect(), b = $("nav").getBoundingClientRect(); m.style.transform = `translateY(${a.top - b.top + $("nav").scrollTop}px)`; m.style.height = a.height + "px"; };
  const first = !m.style.transform || still;
  m.classList.toggle("now", first);
  place();
  // Rows move for a moment while a part opens or closes above them.
  const turn = markSide.turn = {};
  if (still && !calm.matches) { const end = performance.now() + 380; const f = () => { if (markSide.turn !== turn) return; place(); if (performance.now() < end) requestAnimationFrame(f); }; requestAnimationFrame(f); }
}
async function loadSide() {
  side = await backend.call("side");
  drawSide();
}

// Selecting

const chosen = () => view?.files ? [...tab().sel].map(k => view.items[view.files.at.get(k)]).filter(Boolean) : [];
function select(i, how = "") {
  const t = tab(), it = view.items[i];
  if (!it) return;
  if (how === "range") {
    const a = Math.max(0, t.anchor);
    t.sel = new Set(view.items.slice(Math.min(a, i), Math.max(a, i) + 1).map(x => x.k));
  } else if (how === "toggle") {
    if (!t.sel.delete(it.k)) t.sel.add(it.k);
    t.anchor = i;
  } else {
    t.sel = new Set([it.k]);
    t.anchor = i;
  }
  t.focus = i;
  view.files.reveal(i);
  view.files.marks();
  foot();
}
function selectPaths(paths) {
  const l = new Set(paths), n = [];
  view?.items.forEach((i, k) => l.has(i.p) && n.push(k));
  if (!view?.files || !n.length) return;
  select(n[0]);
  n.slice(1).forEach(i => tab().sel.add(view.items[i].k));
  view.files.marks();
  foot();
}
const none = () => { tab().sel.clear(); view.files?.marks(); foot(); };
function sortBy(by, down) {
  setLook({ by, down });
}
function setLook(change) {
  const at = tab().at, o = { ...look(at), ...change };
  if (view.found) return;
  // Pages without an order of their own keep a word there.
  savePrefs({ views: { ...prefs.views, [viewKey(at)]: { mode: o.mode, by: o.by ?? "", down: o.down } } });
  const modes = change.mode && view.files.mode !== change.mode;
  if (modes) run(view.files.canvas, [{ opacity: 0, transform: "scale(.985)" }, { opacity: 1, transform: "none" }], { duration: 260, easing: "cubic-bezier(.5, 0, .1, 1)" });
  arrange(view);
  bars();
}

// Doing something with files

let jobs = 0;
const running = new Map();
backend.on("step", s => running.get(s.id)?.move(s.total ? s.done / s.total : 0));
const base = p => p.split("\\").filter(Boolean).pop() ?? p;
const naming = l => l.length === 1 ? base(l[0]) : count(l.length);
async function work(kind, paths, to = "", clash = "") {
  const id = Date.now() % 1e9 * 2 + (jobs++ % 2);
  const b = island(tr({ copy: "copying", move: "moving", trash: "trashing", delete: "deleting" }[kind], naming(paths)), () => backend.call("stop", { id }));
  running.set(id, b);
  try {
    return await backend.call("work", { job: { id, kind, paths, to, clash } });
  } catch (e) {
    fail(e);
    return null;
  } finally {
    running.delete(id);
    b.end();
    refresh();
  }
}
const undo = async () => { try { toast(tr(await backend.call("undo") ? "undone" : "nothingUndo")); } catch (e) { fail(e); } refresh(); };
/** Copies or moves into a folder, and asks when something of the same name is there. */
async function bring(kind, paths, to) {
  const here = paths.filter(p => same(parentOf(p), to));
  if (kind === "move") paths = paths.filter(p => !here.includes(p) && !same(p, to));
  if (!paths.length) return;
  let clash = kind === "copy" && here.length ? "both" : "";
  const taken = clash ? [] : await backend.call("clashes", { paths, to }).catch(() => []);
  if (taken.length) {
    const k = await ask({ picture: folderIcon(to), title: taken.length === 1 ? tr("clashQ", taken[0]) : tr("clashMany", taken.length), text: tr("clashText"), buttons: [{ key: "replace", text: tr("replace"), red: true }, { key: "skip", text: tr(paths.length === taken.length ? "cancel" : "skip") }, { key: "both", text: tr("both"), main: true }] });
    if (!k) return;
    if (k === "skip") { const s = new Set(taken); paths = paths.filter(p => !s.has(base(p))); if (!paths.length) return; } else clash = k;
  }
  const done = await work(kind, paths, to, clash);
  if (!done?.length) return;
  await refresh();
  if (same(tab().at, to)) selectPaths(done);
  if (kind === "move") toast(tr("moved", naming(paths)), clash === "replace" ? null : [tr("undo"), undo]);
}
async function trash(items, forGood) {
  const paths = items.map(i => i.p);
  if (!paths.length) return;
  if (forGood || !(await backend.call("has_bin", { path: paths[0] }))) {
    const ok = await ask({ picture: el("span", { class: "pic" }, thing(items[0], 64)), title: tr("deleteQ"), text: tr("deleteText", naming(paths)), buttons: [{ key: null, text: tr("cancel") }, { key: "yes", text: tr("del"), red: true, main: true }] });
    if (!ok) return;
    return work("delete", paths);
  }
  const i = Math.min(...items.map(x => view.files?.at.get(x.k) ?? 0));
  const done = await work("trash", paths);
  if (!done?.length) return;
  await refresh();
  if (view.items.length && view.files) select(Math.min(i, view.items.length - 1));
  toast(tr("trashed", naming(paths)), [tr("undo"), undo]);
}
async function openItem(it, verb = "") {
  if (it.app) {
    if (it.open.startsWith("shell:")) await backend.call("open", { path: verb && it.exe ? it.exe : it.open, verb }).catch(fail);
    return;
  }
  if (it.d && !verb) return go(it.p, 1);
  try {
    const to = await backend.call("open", { path: it.p, verb });
    if (to) go(to, 1);
  } catch (e) { fail(e); }
}
function openChosen() {
  const l = chosen();
  if (l.length === 1) return openItem(l[0]);
  for (const i of l.slice(0, 15)) i.d ? addTab(i.p) : openItem(i);
}
async function clip(cutting) {
  const l = chosen().filter(i => !i.app).map(i => i.p);
  if (!l.length) return;
  cut.clear();
  if (cutting) l.forEach(p => cut.add(p));
  view.files.marks();
  await backend.call("clip_set", { paths: l, cut: cutting }).catch(fail);
}
async function paste(to = tab().at) {
  if (!isPath(to)) return;
  const [paths, cutting] = await backend.call("clip_get");
  if (!paths.length) return;
  await bring(cutting ? "move" : "copy", paths, to);
  if (cutting) { cut.clear(); backend.call("clip_clear").catch(() => {}); }
}
const copyPath = l => navigator.clipboard.writeText(l.map(i => i.p).join("\r\n")).then(() => toast(tr("pathCopied")), fail);
async function make(folder) {
  const at = tab().at;
  if (!isPath(at)) return;
  try {
    const p = await backend.call("make", { dir: at, name: tr(folder ? "newFolder" : "textName"), folder });
    await refresh();
    selectPaths([p]);
    renameChosen();
  } catch (e) { fail(e); }
}
function renameChosen() {
  const [it] = chosen();
  const cell = it && !it.app && view.files.cells.get(it.k);
  if (!cell) return;
  const name = cell.querySelector(".name"), was = name.firstChild;
  let over = false;
  const end = async ok => {
    if (over) return;
    over = true;
    const to = input.value.trim();
    input.replaceWith(was);
    view.files.box.focus({ preventScroll: true });
    if (!ok || !to || to === it.n) return;
    was.textContent = to;
    try {
      const p = await backend.call("rename", { path: it.p, name: to });
      await refresh();
      selectPaths([p]);
    } catch (e) { was.textContent = it.n; fail(e); }
  };
  const input = el("input", { value: it.n, spellcheck: "false", onblur: () => end(true), onpointerdown: e => e.stopPropagation(), ondblclick: e => e.stopPropagation(), onkeydown: e => { e.stopPropagation(); if (e.key === "Enter") end(true); if (e.key === "Escape") end(false); } });
  was.replaceWith(input);
  input.focus();
  input.setSelectionRange(0, it.d ? it.n.length : it.n.length - ext(it.n).length);
}

// Programs

async function uninstall(it) {
  const ok = await ask({ picture: el("span", { class: "pic app" }, thing(it, 64)), title: tr("uninstallQ", it.n), text: tr("uninstallText"), buttons: [{ key: null, text: tr("cancel") }, { key: "yes", text: tr("uninstall"), red: true, main: true }] });
  if (!ok) return;
  removing.add(it.remove);
  view.files?.marks();
  const b = island(tr("uninstalling", it.n));
  try { toast(tr(await backend.call("remove_program", { what: it.remove }) ? "uninstalled" : "notUninstalled", it.n)); } catch (e) { fail(e); }
  removing.delete(it.remove);
  b.end();
  if (view.at === "apps") { await refresh(); view.files.marks(); }
}

// Pins

const setPins = async pins => { await savePrefs({ pins }); await loadSide(); if (view?.at === "home") refresh(); };
const pinId = p => KNOWN.find(k => same(k.path, p))?.id ?? p;
function pin(paths, at = prefs.pins.length) {
  const ids = paths.map(pinId), l = prefs.pins.slice();
  const before = l.slice(0, at).filter(i => !ids.some(x => same(x, i))), after = l.slice(at).filter(i => !ids.some(x => same(x, i)));
  return setPins([...before, ...ids, ...after]);
}
const unpin = id => setPins(prefs.pins.filter(p => p !== id));
const isPinned = p => prefs.pins.some(i => same(i, pinId(p)));

// Menus

const inWindows = (paths, folder = tab().at) => backend.call("menu", { folder, paths }).then(v => ({ rename: renameChosen, delete: () => trash(chosen()), cut: () => clip(true), copy: () => clip(false), paste: () => paste() })[v]?.(), fail).finally(refresh);
function fileMenu(l) {
  const [i] = l, one = l.length === 1, dirs = l.every(x => x.d), exe = one && [".exe", ".lnk", ".msi", ".bat", ".cmd"].includes(ext(i.n));
  if (i.app) return [
    { icon: "open", text: tr("open"), off: !i.open.startsWith("shell:"), act: () => openItem(i) },
    i.exe && { icon: "shield", text: tr("runas"), act: () => openItem(i, "runas") },
    i.exe && { icon: "folder", text: tr("showIn"), act: async () => { await go(parentOf(i.exe)); selectPaths([i.exe]); } },
    null,
    { icon: "trash", text: tr("uninstall") + "…", red: true, off: !i.remove || removing.has(i.remove), note: i.remove ? "" : "Windows", act: () => uninstall(i) },
  ].filter(x => x !== "" && x !== undefined);
  return [
    { icon: "open", text: tr("open"), note: "Enter", act: openChosen },
    one && !i.d && { icon: "apps", text: tr("openWith"), act: () => openItem(i, "openas") },
    exe && { icon: "shield", text: tr("runas"), act: () => openItem(i, "runas") },
    dirs && { icon: "tab", text: tr("openTab"), act: () => l.forEach(x => addTab(x.p)) },
    dirs && one && { icon: "window", text: tr("openWindow"), act: () => backend.call("new_window", { at: i.p }).catch(fail) },
    one && (view.found || ["recents", "home"].includes(view.at)) && { icon: "folder", text: tr("showIn"), act: async () => { await go(parentOf(i.p)); selectPaths([i.p]); } },
    one && { icon: "eye", text: tr("preview"), note: sk() ? "Medzera" : "Space", act: () => preview(i) },
    null,
    { icon: "cut", text: tr("cut"), note: "Ctrl+X", act: () => clip(true) },
    { icon: "copy", text: tr("copy"), note: "Ctrl+C", act: () => clip(false) },
    one && i.d && { icon: "paste", text: tr("paste"), act: () => paste(i.p) },
    { icon: "link", text: tr("copyPath"), note: "Ctrl+Shift+C", act: () => copyPath(l) },
    one && { icon: "rename", text: tr("rename"), note: "F2", act: renameChosen },
    dirs && { icon: "pin", text: tr(one && isPinned(i.p) ? "unpin" : "pin"), act: () => one && isPinned(i.p) ? unpin(prefs.pins.find(p => same(p, pinId(i.p)))) : pin(l.map(x => x.p)) },
    null,
    one && { icon: "info", text: tr("properties"), note: "Alt+Enter", act: () => backend.call("properties", { path: i.p }).catch(fail) },
    { icon: "more", text: tr("windowsMenu"), act: () => inWindows(l.map(x => x.p)) },
    null,
    { icon: "trash", text: tr("trash"), note: "Del", red: true, act: () => trash(l) },
  ].filter(x => x !== false);
}
function sortItems() {
  const o = look(tab().at), by = tab().at === "apps" ? ["name", "size", "publisher"] : ["name", "modified", "created", "kind", "size"];
  return [...by.map(b => ({ text: b === "publisher" ? (sk() ? "Vydavateľ" : "Publisher") : tr(b), on: o.by === b, act: () => sortBy(b, o.by === b ? o.down : ["modified", "created", "size"].includes(b)) })), null,
    { text: tr("ascending"), on: !o.down, act: () => sortBy(o.by, false) }, { text: tr("descending"), on: o.down, act: () => sortBy(o.by, true) }];
}
function placeMenu() {
  const at = tab().at, path = isPath(at) && !view.found && !at.startsWith("::"), files = !!view.files;
  return [
    path && { icon: "newFolder", text: tr("newFolder"), note: "Ctrl+Shift+N", act: () => make(true) },
    path && { icon: "newFile", text: tr("newText"), act: () => make(false) },
    path && { icon: "paste", text: tr("paste"), note: "Ctrl+V", act: () => paste() },
    path && null,
    files && at !== "recents" && { icon: "sort", text: tr("sort"), sub: sortItems() },
    files && { icon: "selectAll", text: tr("selectAll"), note: "Ctrl+A", act: selectAll },
    isPath(at) && { icon: "eye", text: tr("hidden"), note: "Ctrl+H", on: prefs.hidden, act: toggleHidden },
    { icon: "undo", text: tr("undo"), note: "Ctrl+Z", act: undo },
    null,
    { icon: "tab", text: tr("newTab"), note: "Ctrl+T", act: () => addTab() },
    { icon: "window", text: tr("newWindow"), note: "Ctrl+N", act: () => backend.call("new_window", { at }).catch(fail) },
    path && null,
    path && { icon: "pin", text: tr(isPinned(at) ? "unpin" : "pin"), act: () => isPinned(at) ? unpin(prefs.pins.find(p => same(p, pinId(at)))) : pin([at]) },
    path && { icon: "link", text: tr("copyPath"), act: () => copyPath([{ p: at }]) },
    path && { icon: "folder", text: tr("inExplorer"), act: () => backend.call("explorer", { path: at }).catch(fail) },
    path && { icon: "info", text: tr("properties"), act: () => backend.call("properties", { path: at }).catch(fail) },
    path && { icon: "more", text: tr("windowsMenu"), act: () => inWindows([]) },
  ].filter(x => x !== false);
}
const toggleHidden = () => { savePrefs({ hidden: !prefs.hidden }); if (view.files) arrange(view); foot(); };
const selectAll = () => { if (view.files) { tab().sel = new Set(view.items.map(i => i.k)); view.files.marks(); foot(); } };
function sideMenu(r) {
  const at = r.dataset.at ?? r.dataset.go, id = r.dataset.pin, drive = side.drives.find(d => d.path === r.dataset.drive);
  return [
    { icon: "open", text: tr("open"), act: () => go(at) },
    { icon: "tab", text: tr("openTab"), act: () => addTab(at) },
    { icon: "window", text: tr("openWindow"), act: () => backend.call("new_window", { at }).catch(fail) },
    isPath(at) && !at.startsWith("::") && { icon: "info", text: tr("properties"), act: () => backend.call("properties", { path: at }).catch(fail) },
    drive?.kind === "usb" && { icon: "eject", text: tr("eject"), act: () => eject(drive.path) },
    !id && isPath(at) && !at.startsWith("::") && !isPinned(at) && { icon: "pin", text: tr("pin"), act: () => pin([at]) },
    id && null,
    id && { icon: "pin", text: tr("unpin"), act: () => unpin(id) },
    id && { icon: "undo", text: tr("pinDefaults"), act: () => setPins([...new Set(["apps", ...KNOWN.map(k => k.id), ...prefs.pins])]) },
  ].filter(x => x !== false);
}
addEventListener("contextmenu", e => {
  if (e.target.tagName === "INPUT") return;
  e.preventDefault();
  if (e.target.closest(".menu, .veil")) return;
  const x = e.clientX, y = e.clientY;
  const c = e.target.closest(".cell"), r = e.target.closest(".row[data-at], .tile[data-go], .drive"), f = e.target.closest(".file");
  if (c) {
    if (!tab().sel.has(c.it.k)) select(view.items.indexOf(c.it));
    const l = chosen();
    // Some things only fit one program at a time.
    if (l[0]) menu(fileMenu(l[0].app ? [c.it] : l), x, y);
  } else if (f) {
    const it = view.items.find(i => i.p === f.dataset.file);
    menu([{ icon: "open", text: tr("open"), act: () => openItem(it) }, { icon: "folder", text: tr("showIn"), act: async () => { await go(parentOf(it.p)); selectPaths([it.p]); } }, { icon: "eye", text: tr("preview"), act: () => preview(it) }, { icon: "link", text: tr("copyPath"), act: () => copyPath([it]) }, null, { icon: "trash", text: tr("trash"), red: true, act: () => trash([it]) }], x, y);
  } else if (r) menu(sideMenu(r), x, y);
  else if (e.target.closest("#stage")) { if (view.files) none(); menu(placeMenu(), x, y); }
  else if (e.target.closest("#side")) menu([{ icon: "undo", text: tr("pinDefaults"), act: () => setPins([...new Set(["apps", ...KNOWN.map(k => k.id), ...prefs.pins])]) }], x, y);
});

// Pointer: selecting, a rectangle, dragging

let press = null;
$("stage").addEventListener("pointerdown", e => {
  if (!view.files || e.target.closest(".heads, input")) return;
  const c = e.target.closest(".cell .in")?.parentNode, b = view.files.box;
  // The scroll bars are not the page.
  if (!c && (e.offsetX > b.clientWidth && e.target === b || e.clientX > b.getBoundingClientRect().left + b.clientWidth || e.clientY > b.getBoundingClientRect().top + b.clientHeight)) return;
  b.focus({ preventScroll: true });
  if (e.button === 1 && c?.it.d) { e.preventDefault(); return addTab(c.it.p); }
  if (e.button !== 0) return;
  if (c) {
    const i = view.items.indexOf(c.it), was = tab().sel.has(c.it.k);
    if (e.shiftKey) select(i, "range"); else if (e.ctrlKey) select(i, "toggle"); else if (!was) select(i);
    press = { x: e.clientX, y: e.clientY, cell: c, i, only: was && !e.ctrlKey && !e.shiftKey };
  } else {
    if (!e.ctrlKey && !e.shiftKey) none();
    const r = view.files.canvas.getBoundingClientRect();
    press = { x: e.clientX, y: e.clientY, cx: e.clientX - r.left, cy: e.clientY - r.top, area: true, before: new Set(tab().sel) };
  }
});
addEventListener("pointermove", e => {
  if (!press || !(e.buttons & 1)) return;
  if (!press.box && !press.gone && Math.hypot(e.clientX - press.x, e.clientY - press.y) < 5) return;
  if (press.area) band(e.clientX, e.clientY);
  else if (!press.gone) {
    press.gone = true;
    const paths = chosen().filter(i => !i.app).map(i => i.p);
    press = null;
    if (paths.length) { mine = paths; backend.call("drag", { paths }).catch(fail).finally(() => { mine = null; leave(); refresh(); }); }
  }
});
function band(x, y) {
  const f = view.files, r = f.canvas.getBoundingClientRect(), b = f.box.getBoundingClientRect();
  press.box ??= f.canvas.appendChild(el("i", { class: "band" }));
  const cx = x - r.left, cy = y - r.top;
  const [x1, x2] = [Math.min(cx, press.cx), Math.max(cx, press.cx)], [y1, y2] = [Math.max(0, Math.min(cy, press.cy)), Math.min(r.height, Math.max(cy, press.cy))];
  Object.assign(press.box.style, { left: Math.max(0, x1) + "px", top: y1 + "px", width: Math.min(x2, r.width) - Math.max(0, x1) + "px", height: y2 - y1 + "px" });
  tab().sel = new Set([...press.before, ...f.within(x1, y1, x2, y2)]);
  f.marks();
  foot();
  // Goes on scrolling while the pointer is past the edge.
  cancelAnimationFrame(press.more);
  const over = y > b.bottom - 12 ? y - b.bottom + 12 : y < b.top + 12 ? y - b.top - 12 : 0;
  if (over) press.more = requestAnimationFrame(() => { if (press?.box) { f.box.scrollTop += Math.max(-24, Math.min(24, over / 2)); band(x, y); } });
}
for (const n of ["pointerup", "pointercancel"]) addEventListener(n, () => {
  if (!press) return;
  cancelAnimationFrame(press.more);
  press.box?.remove();
  if (press.only && n === "pointerup") select(press.i);
  press = null;
});
$("stage").addEventListener("dblclick", e => { const c = e.target.closest(".cell"); if (c && !e.ctrlKey && !e.shiftKey) openItem(c.it); });

// Dropping. Windows does the dragging and tells us where the files are.

let mine = null, load_ = null;
function leave() {
  document.querySelector(".into")?.classList.remove("into");
  $("line")?.remove();
  document.documentElement.removeAttribute("data-drag");
}
/** What lies under the pointer: a folder to drop into, or a place between the pins. */
function target(x, y) {
  const e = document.elementFromPoint(x, y);
  const pins = e?.closest("#g-pinned, .group:has(#g-pinned) .title");
  if (pins && load_?.dirs) {
    const rows = [...$("nav").querySelectorAll("#g-pinned .row")];
    const n = rows.findIndex(r => { const b = r.getBoundingClientRect(); return y < b.top + b.height / 2; });
    const over = e.closest(".row"), b = over?.getBoundingClientRect();
    if (!over?.dataset.drop || y < b.top + b.height * .28 || y > b.bottom - b.height * .28) return { pin: n < 0 ? rows.length : n, rows };
  }
  const d = e?.closest("[data-drop]");
  if (d && !(load_?.paths ?? []).some(p => same(p, d.dataset.drop))) return { to: d.dataset.drop, el: d };
  if (e?.closest("#stage") && isPath(tab().at) && !view.found) return { to: tab().at, el: $("stage") };
  return null;
}
backend.onDrop(async d => {
  if (d.type === "enter") {
    load_ = { paths: d.paths, dirs: false };
    document.documentElement.setAttribute("data-drag", "");
    const mineNow = load_;
    const known = mine && chosen().length ? chosen().every(i => i.d) : null;
    mineNow.dirs = known ?? (await Promise.all(d.paths.slice(0, 20).map(path => backend.call("what", { path })))).every(w => w === "folder");
    return;
  }
  if (d.type === "leave") { load_ = null; return leave(); }
  const t = load_ && target(d.x, d.y);
  const old = document.querySelector(".into");
  if (old !== t?.el) { old?.classList.remove("into"); t?.el?.classList.add("into"); }
  if (t?.pin != null) {
    const line = $("line") ?? el("i", { id: "line" }), last = t.rows.at(-1), r = t.rows[t.pin] ?? last, n = $("nav").getBoundingClientRect(), b = r?.getBoundingClientRect() ?? n;
    if (!line.isConnected) $("nav").append(line);
    line.style.transform = `translateY(${(t.rows[t.pin] ? b.top : b.bottom) - n.top + $("nav").scrollTop - 1}px)`;
  } else $("line")?.remove();
  if (d.type !== "drop") return;
  const paths = load_?.paths ?? d.paths;
  load_ = null;
  leave();
  if (!t) return;
  if (t.pin != null) { await pin(paths, t.pin); return toast(tr("pinnedNow", paths.map(base).join(", "))); }
  bring(await backend.call("drop_moves", { from: paths[0], to: t.to }) ? "move" : "copy", paths, t.to);
});

// Pins change places by dragging; dropped outside the sidebar they go away.
let lift = null;
$("nav").addEventListener("pointerdown", e => {
  const r = e.button === 0 && e.target.closest("[data-pin]");
  if (r) lift = { r, x: e.clientX, y: e.clientY };
});
addEventListener("pointermove", e => {
  if (!lift || !(e.buttons & 1)) return;
  const { r } = lift, rows = [...$("nav").querySelectorAll("#g-pinned .row")];
  if (!lift.on) {
    if (Math.hypot(e.clientX - lift.x, e.clientY - lift.y) < 6) return;
    lift.on = true;
    lift.from = lift.to = rows.indexOf(r);
    r.setPointerCapture(e.pointerId);
    r.classList.add("lift");
    $("nav").classList.add("sorting");
  }
  const h = r.offsetHeight + 1, out = lift.out = e.clientX > $("side").offsetWidth + 40;
  r.style.transform = out ? `translate(${e.clientX - lift.x}px, ${e.clientY - lift.y}px) scale(.9)` : `translateY(${e.clientY - lift.y}px) scale(1.03)`;
  r.style.opacity = out ? .55 : 1;
  lift.to = Math.max(0, Math.min(rows.length - 1, lift.from + Math.round((e.clientY - lift.y) / h)));
  rows.forEach((x, i) => { if (x !== r) x.style.transform = `translateY(${out ? (i > lift.from ? -h : 0) : i > lift.from && i <= lift.to ? -h : i < lift.from && i >= lift.to ? h : 0}px)`; });
});
for (const n of ["pointerup", "pointercancel"]) addEventListener(n, () => {
  const l = lift;
  lift = null;
  if (!l?.on) return;
  // The click that may follow a drag opens nothing.
  const quiet = e => { e.stopPropagation(); e.preventDefault(); };
  addEventListener("click", quiet, true);
  setTimeout(() => { removeEventListener("click", quiet, true); $("nav").classList.remove("sorting"); });
  const ids = prefs.pins.filter(p => side.pins.some(s => s.id === p));
  const [id] = ids.splice(l.from, 1);
  if (n === "pointercancel") return drawSide();
  if (!l.out) ids.splice(l.to, 0, id);
  setPins(ids);
  if (l.out) toast(tr("unpin") + ": " + l.r.textContent, [tr("undo"), () => { ids.splice(l.from, 0, id); setPins(ids); }]);
});

// The width of the sidebar
$("grip").addEventListener("pointerdown", e => { $("grip").setPointerCapture(e.pointerId); $("grip").on = true; });
$("grip").addEventListener("pointermove", e => { if ($("grip").on) { prefs.side = Math.max(170, Math.min(380, innerWidth - 420, Math.round(e.clientX))); $("side").style.width = prefs.side + "px"; } });
$("grip").addEventListener("pointerup", () => { $("grip").on = false; savePrefs({ side: prefs.side }); });

// Searching

let searchId = 0, searchWait;
function endSearch() {
  clearTimeout(searchWait);
  if (searchId) backend.call("search", { id: 0, dir: "", q: "", hidden: false }).catch(() => {});
  searchId = 0;
}
$("q").addEventListener("input", () => {
  endSearch();
  const q = $("q").value.trim(), at = tab().at, v = view;
  if (["apps", "recents"].includes(at)) return arrange(v), foot();
  if (!q) { if (v.found && v.started) return go(at, 0, true); v.found = null; v.searching = false; if (v.files) arrange(v); return foot(); }
  searchWait = setTimeout(() => {
    if (!view.files) {
      // Home searches the user's own folder, the computer its system drive.
      const files = new Files();
      const e = el("div", { class: "place" }, files.box);
      view = { at, files, el: e, all: [], items: [], started: true };
      stage(e, 0);
    }
    Object.assign(view, { found: [], searching: true });
    tab().sel.clear();
    searchId = Date.now() % 1e9 + 1;
    backend.call("search", { id: searchId, dir: at === "home" ? S.home : at === "pc" ? side.drives.find(d => d.windows)?.path ?? "C:\\" : at, q, hidden: prefs.hidden }).catch(fail);
    arrange(view);
    foot();
  }, 180);
});
backend.on("found", f => {
  if (f.id !== searchId || !view?.found) return;
  view.found = view.found.concat(keyed(f.items));
  view.searching = !f.end;
  arrange(view);
  foot();
});
$("q").addEventListener("keydown", e => {
  e.stopPropagation();
  if (e.key === "Escape") { $("q").value = ""; $("q").dispatchEvent(new Event("input")); $("q").blur(); }
  if (e.key === "ArrowDown" || e.key === "Enter") { e.preventDefault(); if (view.items.length && view.files) { $("q").blur(); view.files.box.focus(); if (!chosen().length) select(0); if (e.key === "Enter") openChosen(); } }
});

// Typing a path
function typePath() {
  const w = $("where"), at = tab().at;
  const input = el("input", { value: isPath(at) ? at : "", spellcheck: "false", onblur: () => bars(), onkeydown: async e => {
    e.stopPropagation();
    if (e.key === "Escape") bars();
    if (e.key !== "Enter") return;
    const p = input.value.trim().replace(/^"|"$/g, "").replaceAll("/", "\\"), what = await backend.call("what", { path: p });
    if (what === "folder") go(p);
    else if (what === "file") { await go(parentOf(p)); selectPaths([p]); }
    else run(w, [0, -5, 5, -3, 3, 0].map(x => ({ transform: `translateX(${x}px)` })), { duration: 300 });
  } });
  w.classList.add("typing");
  w.replaceChildren(input);
  input.focus();
  input.select();
}
$("where").addEventListener("dblclick", e => e.stopPropagation());
$("where").addEventListener("click", e => e.target === $("where") && typePath());

// Keyboard

let typed = "", typedAt = 0;
addEventListener("keydown", e => {
  if (e.target.tagName === "INPUT" && e.target.type !== "range" || document.querySelector(".veil.look:not([inert]) pre:focus")) return;
  const k = e.key, c = e.ctrlKey, s = e.shiftKey, f = view?.files, t = tab();
  if (document.querySelector(".veil.look:not([inert])")) {
    if (k === " " || k === "Escape") { e.preventDefault(); return preview.close(); }
    if (!k.startsWith("Arrow")) return;
  }
  const keys = {
    "c+c": () => clip(false), "c+x": () => clip(true), "c+v": () => paste(), "c+a": selectAll, "c+z": undo, "c+h": toggleHidden, "c+t": () => addTab(), "c+w": () => closeTab(), "c+l": typePath, "c+f": () => $("q").focus(), "c+e": () => $("q").focus(), "c+r": refresh, "c+n": () => backend.call("new_window", { at: t.at }).catch(fail),
    "c+s+n": () => make(true), "c+s+c": () => copyPath(chosen()), "c+1": () => f && setLook({ mode: "icons" }), "c+2": () => f && setLook({ mode: "list" }),
    "c+tab": () => showTab((now + 1) % tabs.length), "c+s+tab": () => showTab((now + tabs.length - 1) % tabs.length),
    "a+arrowleft": () => step(-1), "a+arrowright": () => step(1), "a+arrowup": up, "backspace": up, "f5": refresh, "f2": renameChosen, "a+d": typePath, "f4": typePath, "f3": () => $("q").focus(),
    "a+enter": () => chosen()[0] && backend.call("properties", { path: chosen()[0].p }).catch(fail),
    "delete": () => f && (chosen()[0]?.app ? chosen()[0].remove && uninstall(chosen()[0]) : trash(chosen())), "s+delete": () => f && !chosen()[0]?.app && trash(chosen(), true),
    "enter": () => f && openChosen(), " ": () => preview(chosen()[0]), "escape": () => f && none(), "s+f10": () => {}, "contextmenu": () => {},
  };
  const name = (c ? "c+" : "") + (e.altKey ? "a+" : "") + (s ? "s+" : "") + k.toLowerCase();
  if (keys[name]) {
    // A focused button keeps its own Enter and Space.
    if ((k === "Enter" || k === " ") && e.target.closest("button")) return;
    e.preventDefault();
    return keys[name]();
  }
  if (!f || !view.items.length || e.altKey) return;
  const n = view.items.length, i = t.focus < 0 ? -1 : Math.min(t.focus, n - 1), page = Math.max(1, Math.floor(f.box.clientHeight / f.ch) - 1) * f.cols;
  const list = f.mode === "list";
  const to = { ArrowDown: i < 0 ? 0 : i + f.cols, ArrowUp: i < 0 ? 0 : i - f.cols, ArrowRight: list ? null : i + 1, ArrowLeft: list ? null : i - 1, Home: 0, End: n - 1, PageDown: i + page, PageUp: i - page }[k];
  if (to != null) {
    e.preventDefault();
    const j = Math.max(0, Math.min(n - 1, to));
    // Down from the last full row goes to the last item, up from the first row stays.
    if (k === "ArrowUp" && to < 0) return;
    select(j, s ? "range" : "");
    if (document.querySelector(".veil.look:not([inert])")) preview(view.items[j]);
  } else if (k.length === 1 && !c) {
    typed = performance.now() - typedAt < 900 ? typed + k : k;
    typedAt = performance.now();
    const from = typed.length === 1 ? i + 1 : Math.max(0, i), w = typed.toLowerCase();
    for (let j = 0; j < n; j++) { const at = (from + j) % n; if (view.items[at].n.toLowerCase().startsWith(w)) return select(at); }
  }
});
addEventListener("mouseup", e => e.button === 3 ? step(-1) : e.button === 4 && step(1));
addEventListener("mousedown", e => (e.button === 1 || e.button === 3 || e.button === 4) && e.preventDefault());
addEventListener("wheel", e => {
  if (!e.ctrlKey) return;
  e.preventDefault();
  if (view?.files && look(view.at).mode === "icons") { const r = $("foot").lastChild; r.value = +r.value - Math.sign(e.deltaY) * 8; r.dispatchEvent(new Event("input")); r.dispatchEvent(new Event("change")); }
}, { passive: false });

// Colours, as in the settings window

const ACCENTS = { blue: "#3478f6", purple: "#9a55a3", pink: "#e55a9c", red: "#ec5f5d", orange: "#e8883a", yellow: "#f6c844", green: "#6fb24c", gray: "#8c8c8c" };
const rgb = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16));
/** Glass without the help of Windows: its wallpaper, blurred once and then only moved, stays in place while the window moves. */
async function wall() {
  const me = wall.turn = (wall.turn ?? 0) + 1, root = document.documentElement;
  try {
    const w = await backend.call("wall"), key = JSON.stringify([w.path, w.colour, w.how, w.screen]);
    if (me !== wall.turn) return;
    if (wall.key !== key) {
      const c = $("wall").firstElementChild, g = c.getContext("2d"), [, , sw, sh] = w.screen, k = c.width / sw;
      c.height = Math.round(sh * k);
      const img = w.path && await new Promise(r => { const i = new Image(); i.onload = () => r(i); i.onerror = () => r(null); i.src = backend.picture("wall:" + w.path, 320, false, Date.now()); });
      if (me !== wall.turn) return;
      g.fillStyle = w.colour;
      g.fillRect(0, 0, c.width, c.height);
      if (img) {
        const x = c.width / img.width, y = c.height / img.height, z = w.how === "fit" ? Math.min(x, y) : Math.max(x, y);
        const [iw, ih] = w.how === "stretch" ? [c.width, c.height] : [img.width * z, img.height * z];
        g.filter = "blur(5px) saturate(1.6)";
        // A little over the edge, where the blur would mix in nothing.
        g.drawImage(img, (c.width - iw) / 2 - 8, (c.height - ih) / 2 - 8, iw + 16, ih + 16);
        g.filter = "none";
      }
      wall.key = key;
    }
    wall.screen = w.screen;
    wall.move(w.at);
    root.setAttribute("data-wall", "");
    root.setAttribute("data-glass", "");
  } catch { root.removeAttribute("data-wall"); root.toggleAttribute("data-glass", S.glass); }
}
wall.move = ([x, y]) => {
  const [l, t, w, h] = wall.screen, c = $("wall").firstElementChild, d = devicePixelRatio;
  c.style.width = w / d + "px";
  c.style.height = h / d + "px";
  c.style.transform = `translate(${(l - x) / d}px, ${(t - y) / d}px)`;
};
/** With a grey Windows colour, what is on would look off, so it is blue then. */
const vivid = h => Math.max(...rgb(h)) - Math.min(...rgb(h)) >= .14 * 255;
function dress() {
  const root = document.documentElement, v = S.values, theme = v.settings_theme ?? "auto";
  root.lang = lang();
  root.dataset.theme = theme === "auto" ? (systemDark.matches ? "dark" : "light") : theme;
  const own = !S.glass && (v.win_glass ?? "1") === "1";
  if (own) wall(); else root.removeAttribute("data-wall");
  root.toggleAttribute("data-glass", S.glass || own && root.hasAttribute("data-wall"));
  if (dress.look !== theme + S.glass) { dress.look = theme + S.glass; backend.call("look", { theme }).catch(fail); }
  const a = ACCENTS[v.accent] ?? (S.accent && vivid(S.accent) ? S.accent : ACCENTS.blue), [r, g, b] = rgb(a);
  root.style.setProperty("--accent", a);
  root.style.setProperty("--on", .299 * r + .587 * g + .114 * b > .7 * 255 ? "#1d1d1f" : "#fff");
  // This window has its buttons in the sidebar by design; `win_buttons` can only move them to the right.
  const lights = v.win_buttons === "right" ? "right" : "left";
  root.dataset.lights = lights;
  if (lights === "right") $("winbuttons").after($("lights")); else $("side").prepend($("lights"));
  for (const [id, k] of [["min", "minimize"], ["max", "maximize"], ["close", "close"], ["yellowlight", "minimize"], ["greenlight", "maximize"], ["redlight", "close"], ["back", "back"], ["forward", "forward"], ["sort", "sort"], ["more", "more"]]) { $(id).title = tr(k); $(id).setAttribute("aria-label", tr(k)); }
  $("side").style.width = prefs.side + "px";
  $("views").replaceChildren(el("i"), ...["icons", "list"].map(m => el("button", { role: "radio", "data-mode": m, title: tr(m), "aria-label": tr(m), onclick: () => setLook({ mode: m }) }, icon(m === "icons" ? "grid" : "list"))));
}

$("back").append(icon("back"));
$("forward").append(icon("forward"));
$("sort").append(icon("sort"));
$("more").append(icon("more"));
$("find").firstElementChild.append(icon("search"));
$("back").addEventListener("click", () => step(-1));
$("forward").addEventListener("click", () => step(1));
$("sort").addEventListener("click", e => menu.under(e.currentTarget, sortItems()));
$("more").addEventListener("click", e => menu.under(e.currentTarget, placeMenu()));
for (const id of ["min", "yellowlight"]) $(id).addEventListener("click", () => backend.minimize());
for (const id of ["max", "greenlight"]) $(id).addEventListener("click", () => backend.maximize());
for (const id of ["close", "redlight"]) $(id).addEventListener("click", () => backend.close());
for (const n of ["focus", "blur"]) addEventListener(n, () => document.documentElement.toggleAttribute("data-back", !document.hasFocus()));
$("nav").addEventListener("scroll", () => $("nav").toggleAttribute("data-down", $("nav").scrollTop > 4));
addEventListener("resize", () => backend.maximized().then(m => document.documentElement.toggleAttribute("data-max", m)));

let touching;
/** Changes come in bursts; while a name is being typed the page waits. */
const touched = () => { clearTimeout(touching); touching = setTimeout(() => document.querySelector(".cell input") ? touched() : refresh(), 90); };
async function reload() {
  S = await backend.call("state");
  prefs = S.prefs;
  dress();
  if (!KNOWN.length) {
    const all = await backend.call("side");
    side = all;
    KNOWN = all.known;
  }
}
(async () => {
  try {
    await reload();
    // One thing to be shown in its folder
    const [, dir, end] = /^select:(.*\\)([^\\]+)\\?$/.exec(S.at) ?? [];
    tabs = [newTab(dir ? dir.replace(/([^:])\\$/, "$1") : KNOWN.find(k => k.id === S.at)?.path ?? (S.at || "home"))];
    drawSide();
    await go(tab().at, 0, true);
    if (dir) select(view.items.findIndex(i => i.n.toLowerCase() === end.toLowerCase()));
  } catch (e) { fail(e); }
  await document.fonts.ready;
  if (side) markSide(true);
  backend.show();
  backend.on("touched", p => same(p, tab().at) && touched());
  backend.on("changed", async () => { await reload(); drawSide(); bars(); if (view?.files) arrange(view); });
  let leaving;
  backend.on("moved", ([x, y]) => {
    if (!document.documentElement.hasAttribute("data-wall") || x < -30000) return;
    wall.move([x, y]);
    // Perhaps onto another monitor
    clearTimeout(leaving);
    leaving = setTimeout(wall, 250);
  });
  backend.on("prefs", async () => { await reload(); await loadSide(); bars(); });
  let drivesWait;
  backend.on("drives", () => { clearTimeout(drivesWait); drivesWait = setTimeout(async () => { await loadSide(); if (view?.at === "pc") go("pc", 0, true); else if (view?.at === "home") refresh(); }, 700); });
  systemDark.addEventListener("change", dress);
  // Files are also changed while the window is in the back.
  addEventListener("focus", () => ["home", "recents"].includes(tab().at) && refresh());
})();
