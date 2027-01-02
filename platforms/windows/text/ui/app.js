"use strict";
// The window: tabs, opening and saving, the views, sidebar, menus and keys.

Object.assign(ICONS, {
  // Lucide, ISC licence, as the others in icons.js
  panel: "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z M9 3v18", plus: "M5 12h14 M12 5v14", up: "M18 15l-6-6-6 6",
  text: "M4 6h16 M4 12h10 M4 18h13", tree: "M4 4v13a2 2 0 0 0 2 2h4 M4 9h6 M14 6.5h6a1 1 0 0 1 1 1v3a1 1 0 0 1-1 1h-6a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1z M14 16.5h6a1 1 0 0 1 1 1v3a1 1 0 0 1-1 1h-6a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1z",
  table: "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z M3 9h18 M3 15h18 M12 3v18", both: "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z M12 3v18",
  tidy: "M21.64 3.64l-1.28-1.28a1.21 1.21 0 0 0-1.72 0L2.36 18.64a1.21 1.21 0 0 0 0 1.72l1.28 1.28a1.2 1.2 0 0 0 1.72 0L21.64 5.36a1.2 1.2 0 0 0 0-1.72 M14 7l3 3 M5 6v4 M19 14v4 M10 2v2 M7 8H3 M21 16h-4 M11 3H9",
  save: "M15.2 3a2 2 0 0 1 1.4.6l3.8 3.8a2 2 0 0 1 .6 1.4V19a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z M17 21v-7a1 1 0 0 0-1-1H8a1 1 0 0 0-1 1v7 M7 3v4a1 1 0 0 0 1 1h7",
  wrap: "M3 6h18 M3 12h15a3 3 0 1 1 0 6h-4 M16 16l-2 2 2 2 M3 18h7", redo: "M15 14l5-5-5-5 M20 9H9.5a5.5 5.5 0 0 0 0 11H13",
});

const name = p => p.slice(p.lastIndexOf("\\") + 1), folder = p => p.slice(0, Math.max(0, p.lastIndexOf("\\")));
const same = (a, b) => a.toLowerCase() === b.toLowerCase();
const copy = s => navigator.clipboard.writeText(s).then(() => toast(tr("copied")), fail);
const kindName = l => NAMES[l] ?? tr("l_" + l);
const VIEWS = { json: ["text", "tree"], jsonc: ["text", "tree"], jsonl: ["text", "tree"], yaml: ["text", "tree"], toml: ["text", "tree"], csv: ["text", "table"], markdown: ["text", "both", "page"] };
const PROSE = ["text", "markdown"], WRAPPED = ["text", "markdown", "log"], TIDY = ["json", "jsonc", "yaml", "toml", "xml"], CHECKED = [...TIDY, "jsonl"];
/** Beyond this the program is not asked at every pause in writing. */
const LONG = 3e6;

let tabs = [], T = null, prefs, ed, shown = null, moveWait = 0;
const closed = [];
const newId = () => [...crypto.getRandomValues(new Uint8Array(8))].map(b => b.toString(16).padStart(2, "0")).join("");
const titleOf = t => t.path ? name(t.path) : t.auto || tr("untitled");
const isFixed = t => t.part;
const wraps = t => prefs.wrap[t.lang] ?? WRAPPED.includes(t.lang);
/** Signs that a text is drawn in columns, which only letters of one width keep. */
const even = s => /[│┌┐└┘─═║╔╗╚╝]/.test(s) || (s.match(/^.*\S(?: {3,}|\t+)\S.*$/gm)?.length ?? 0) > 3;
const how = t => ({ lang: t.lang, prose: PROSE.includes(t.lang), wrap: wraps(t), fixed: isFixed(t), step: t.step });

// Tabs

function blank(o = {}) { return { id: newId(), path: "", lang: "text", own: false, enc: "utf8", eol: "crlf", mixed: false, stamp: 0, size: 0, part: false, fixed: false, dirty: false, draft: "", view: "", state: null, saved: null, ...o }; }
/** Puts the content of a file, or what was not saved of it, into a tab. */
async function load(t, enc) {
  let f = null;
  if (t.path) {
    try { f = await backend.call("open", { path: t.path, enc: enc ?? (t.enc && t.state === null && t.draft ? t.enc : null) }); } catch (e) { if (!t.draft) throw e; t.missing = e === "gone"; }
  }
  const own = t.draft ? await backend.call("draft_read", { id: t.draft }) : null;
  const text = own ?? f?.text ?? "";
  if (f) {
    // Text of ours that was not saved belongs to the file as it was then; saving will notice if it is another one now.
    if (own === null || !t.stamp) { t.stamp = f.stamp; t.enc = f.enc; t.eol = f.eol; }
    Object.assign(t, { path: f.path, size: f.size, part: f.part, fixed: f.fixed, mixed: f.mixed, now: f.stamp });
    if (!t.own) t.lang = f.lang;
  } else if (!t.own) t.lang = t.lang || "text";
  t.step = /^( {2,8}|\t)\S/m.exec(text)?.[1] ?? "  ";
  t.even = even(text.slice(0, 2e5));
  t.state = ed.state(text, { ...how(t), at: t.at });
  t.saved = own === null ? t.state.doc : f ? ed.state(f.text, how(t)).doc : null;
  t.dirty = own !== null && own !== (f?.text ?? "");
  if (own !== null && !t.dirty) t.draft = "";
  if (!t.path) nameIt(t);
  // JSON of one long line is easier to read as a tree.
  if (!t.view) t.view = prefs.views[t.lang] ?? ({ markdown: "page", csv: "table" }[t.lang] ?? (["json", "jsonc"].includes(t.lang) && text.slice(0, 4000).split("\n").some(l => l.length > 400) ? "tree" : "text"));
  if (!t.path && t.lang !== "csv") t.view = "text";
}
/** A text without a file is called by its first words. */
function nameIt(t) { const d = t === T ? ed.view.state.doc : t.state.doc; t.auto = d.sliceString(0, 200).split("\n").map(s => s.replace(/^[#\s*>-]+/, "").trim()).find(Boolean)?.slice(0, 40) ?? ""; }

let turn = 0;
/** Shows a tab. Where its file cannot be read it goes away again. */
async function go(t, still) {
  if (!t || t === T && shown) return;
  const me = ++turn, before = T, way = Math.sign(tabs.indexOf(t) - tabs.indexOf(before)) || 1;
  if (!t.state) {
    try { await load(t); } catch (e) { drop(t); if (me === turn) { refuse(t.path, e); if (!T || !tabs.includes(T)) go(tabs[0] ?? add()); } return; }
    if (me !== turn) return;
  }
  if (draftWait && T && tabs.includes(T)) putAside();
  putBack();
  T = t;
  ed.show(t.state, t.place);
  sayEven();
  await showView(true);
  if (!still && before && before !== t) run($("stage"), [{ opacity: 0, transform: `translateX(${way * 24}px)` }, { opacity: 1, transform: "none" }], { duration: 300, easing: "cubic-bezier(.2, .8, .3, 1)" });
  drawTabs(); bars(); note(); findBeside(); check(true); keepSoon();
  if (t.view === "text") ed.focus();
}
/** What the editor holds goes back into its tab. */
function putBack() { if (T && tabs.includes(T)) { T.state = ed.view.state; T.place = ed.place(); T.at = ed.where().at; if (shown?.box) T.top = shown.box.scrollTop; } }
function sayEven() { ed.view.contentDOM.classList.toggle("even", !!T.even && T.lang === "text"); }
function add(o) { const t = blank(o); tabs.splice(T ? tabs.indexOf(T) + 1 : tabs.length, 0, t); return t; }
function drop(t) { const i = tabs.indexOf(t); if (i >= 0) tabs.splice(i, 1); }

/** Opens files, each in a tab. One that is open already is only shown. */
async function openFiles(paths) {
  let last = null;
  for (const p of paths) {
    const there = tabs.find(t => t.path && same(t.path, p));
    if (there) { last = there; continue; }
    const t = blank({ path: p, enc: "" });
    try { await load(t); } catch (e) { refuse(p, e); continue; }
    // An empty new text gives its place to the first file.
    const free = T && !T.path && !T.dirty && !ed.view.state.doc.length ? T : null;
    const at = free ? tabs.indexOf(free) : tabs.length;
    tabs.splice(at, free ? 1 : 0, t);
    if (free) T = null;
    seen(t.path);
    last = t;
  }
  if (last) await go(last); else if (!T) await go(tabs[0] ?? add());
}
function seen(path) { prefs.recent = [path, ...prefs.recent.filter(r => !same(r, path))].slice(0, 30); drawSide(); }
function refuse(path, e) {
  if (e === "binary") return toast(tr("binary", name(path)), [tr("openWith"), () => backend.call("open_with", { path, name: "" }).catch(fail)]);
  if (e === "gone") { prefs.recent = prefs.recent.filter(r => !same(r, path)); drawSide(); return toast(tr("fixedOpen", name(path))); }
  if (e === "folder" || e === "held") return toast(tr(e, name(path)));
  fail(e);
}
async function choose() { const l = await backend.call("choose", { dir: T?.path ? folder(T.path) : null }).catch(e => (fail(e), [])); if (l.length) openFiles(l); }

/** Asks where something would be lost. Resolves with false when the user wants to stay. */
async function close(t = T) {
  if (t.dirty) {
    if (t !== T) await go(t);
    const a = await ask({ title: tr("saveQ"), text: tr("saveText", titleOf(t)), buttons: [{ key: "no", text: tr("dontSave"), red: true }, { key: "back", text: tr("cancel") }, { key: "yes", text: tr("save"), main: true }] });
    if (a !== "no" && (a !== "yes" || !await save(t))) return false;
  }
  const i = tabs.indexOf(t);
  if (i < 0) return true;
  if (t.path) closed.push(t.path);
  const e = $("tabs").querySelector(`[data-id="${t.id}"]`);
  if (e && tabs.length > 2) await run(e, [{ maxWidth: e.offsetWidth + "px", opacity: 1 }, { maxWidth: 0, opacity: 0, paddingLeft: 0, paddingRight: 0, marginRight: "-4px" }], { duration: 200, easing: EASE, fill: "forwards" }).finished.catch(() => {});
  drop(t);
  if (t === T) { T = null; shown = null; await go(tabs[Math.min(i, tabs.length - 1)] ?? add()); } else drawTabs();
  keepSoon();
  return true;
}
async function closeOthers(t) { for (const o of [...tabs]) if (o !== t && !await close(o)) return; go(t); }

function drawTabs() {
  const box = $("tabs"), old = new Map([...box.children].map(e => [e.dataset.id, e]));
  const list = tabs.map(t => {
    const known = old.get(t.id), e = known ?? el("div", { class: "tab", role: "tab", "data-id": t.id }, el("span", { class: "name" }), el("button", { class: "x", tabindex: -1, onclick: e => { e.stopPropagation(); close(t); } }, icon("cross")));
    e.t = t;
    e.setAttribute("aria-selected", String(t === T));
    e.toggleAttribute("data-dirty", t.dirty);
    e.title = t.path || titleOf(t);
    e.firstChild.textContent = titleOf(t);
    e.lastChild.title = tr("closeTab"); e.lastChild.setAttribute("aria-label", tr("closeTab"));
    if (!known && old.size) run(e, [{ maxWidth: 0, opacity: 0 }, { maxWidth: "260px", opacity: 1 }], { duration: 300, easing: "cubic-bezier(.6, 0, .12, 1)" });
    return e;
  });
  if (list.length !== box.children.length || list.some((e, i) => box.children[i] !== e)) box.replaceChildren(...list);
  box.classList.toggle("on", tabs.length > 1);
}
// A tab is taken, moved among the others and let go.
$("tabs").addEventListener("pointerdown", e => {
  const b = e.target.closest(".tab");
  if (!b || e.target.closest(".x")) return;
  if (e.button === 1) { e.preventDefault(); return close(b.t); }
  if (e.button) return;
  go(b.t);
  const x = e.clientX, wide = b.offsetWidth + 4;
  let from = tabs.indexOf(b.t), moved = false;
  const move = m => {
    const d = m.clientX - x;
    if (!moved && Math.abs(d) < 6) return;
    if (!moved) { moved = true; b.setPointerCapture(e.pointerId); b.classList.add("held"); }
    const start = from, to = Math.max(0, Math.min(tabs.length - 1, start + Math.round(d / wide)));
    b.style.transform = `translateX(${Math.max(-start * wide, Math.min((tabs.length - 1 - start) * wide, d))}px)`;
    [...$("tabs").children].forEach((o, i) => { if (o !== b) { o.style.transition = "transform .26s var(--move)"; o.style.transform = i > start && i <= to ? `translateX(${-wide}px)` : i < start && i >= to ? `translateX(${wide}px)` : ""; } });
    move.to = to;
  };
  const end = () => {
    removeEventListener("pointermove", move); removeEventListener("pointerup", end); removeEventListener("pointercancel", end);
    if (!moved) return;
    const was = b.getBoundingClientRect().left;
    for (const o of $("tabs").children) { o.style.transition = o.style.transform = ""; }
    b.classList.remove("held");
    if (move.to !== from) { tabs.splice(move.to, 0, ...tabs.splice(from, 1)); drawTabs(); keepSoon(); }
    run(b, [{ transform: `translateX(${was - b.getBoundingClientRect().left}px)` }, { transform: "none" }], { duration: 240, easing: SPRING });
  };
  addEventListener("pointermove", move); addEventListener("pointerup", end); addEventListener("pointercancel", end);
});
$("tabs").addEventListener("contextmenu", e => { e.preventDefault(); const t = e.target.closest(".tab")?.t; if (t) menu([{ icon: "cross", text: tr("closeTab"), note: "Ctrl+W", act: () => close(t) }, { text: tr("closeOthers"), act: () => closeOthers(t) }, null, { icon: "link", text: tr("copyPath"), off: !t.path, act: () => copy(t.path) }, { icon: "folder", text: tr("showIn"), off: !t.path, act: () => reveal(t) }], e.clientX, e.clientY); });
$("tabs").addEventListener("wheel", e => { const i = tabs.indexOf(T) + Math.sign(e.deltaY); if (tabs[i] && performance.now() - (go.wheel ?? 0) > 120) { go.wheel = performance.now(); go(tabs[i]); } }, { passive: true });

// Putting away

let keepWait, draftWait = 0;
const session = () => ({ ...prefs, tabs: tabs.filter(t => t.path || t.draft).map(t => ({ path: t.path, draft: t.draft, lang: t.own ? t.lang : "", view: t.view, at: t === T ? ed.where().at : t.at ?? 0, enc: t.enc, eol: t.eol, stamp: t.stamp })), active: Math.max(0, tabs.filter(t => t.path || t.draft).indexOf(T)) });
const keepNow = () => { clearTimeout(keepWait); return backend.call("keep", { session: session() }).catch(fail); };
function keepSoon() { clearTimeout(keepWait); keepWait = setTimeout(keepNow, 500); }
/** Text that is not saved is put aside soon after each change, so that neither a crash nor a restart loses it. */
async function putAside() {
  clearTimeout(draftWait);
  draftWait = 0;
  const t = T;
  if (!t) return;
  if (!t.dirty) { if (t.draft) { t.draft = ""; await keepNow(); } return; }
  const text = ed.text();
  t.draft ||= newId();
  await backend.call("draft", { id: t.draft, text }).catch(fail);
  await keepNow();
}
/** The text of the tab on show has changed. */
function changed(byUser) {
  const t = T, d = ed.view.state.doc, was = t.dirty;
  t.dirty = t.other || (t.saved ? !ed.same(d, t.saved) : d.length > 0);
  if (!t.path) nameIt(t);
  if (was !== t.dirty || !t.path) { drawTabs(); bars(); }
  if (byUser || t.dirty !== was) { clearTimeout(draftWait); draftWait = setTimeout(putAside, d.length > 1e6 ? 3000 : 700); }
  clearTimeout(changed.wait);
  changed.wait = setTimeout(() => { if (t === T) { check(); if (T.view === "both") showView(); else if (T.lang === "markdown") outline(); } }, d.length > 2e5 ? 900 : 260);
}

// Saving

const EXT = { text: "txt", markdown: "md", rust: "rs", python: "py", shell: "sh", powershell: "ps1", ruby: "rb", csharp: "cs", kotlin: "kt", docker: "txt", ini: "ini", jsonc: "json" };
async function save(t = T, as = false) {
  if (t !== T) await go(t);
  if (t.part) return false;
  let path = t.path;
  if (!path || as || t.fixed) {
    const ext = EXT[t.lang] ?? t.lang, offer = path ? name(path) : (t.auto || tr("untitled")).replace(/[\\/:*?"<>|\x00-\x1f\s]+/g, " ").replace(/[. ]+$/, "").trim() + "." + ext;
    [path] = await backend.call("choose", { save: offer, ext, dir: t.path ? folder(t.path) : null }).catch(e => (fail(e), []));
    if (!path) return false;
  }
  const own = !!t.path && same(path, t.path), doc = ed.view.state.doc;
  for (let stamp = own && !t.missing ? t.stamp : null; ;) {
    try {
      const r = await backend.call("save", { path, text: doc.toString(), enc: t.enc, eol: t.eol, stamp });
      const other = tabs.find(o => o !== t && o.path && same(o.path, path));
      if (other) drop(other);
      Object.assign(t, { path, stamp: r.stamp, now: r.stamp, size: r.size, saved: doc, other: false, missing: false, fixed: false, mixed: false, draft: "" });
      if (!own && !t.own && r.lang && r.lang !== t.lang) speak(t, r.lang, false);
      changed();
      clearTimeout(draftWait);
      if (!t.dirty) t.draft = "";
      seen(path); drawTabs(); bars(); note(); findBeside(); await keepNow();
      flash();
      return true;
    } catch (e) {
      if (e === "changed") {
        if (await ask({ title: tr("changedQ"), text: tr("changedText", name(path)), buttons: [{ key: "no", text: tr("cancel") }, { key: "yes", text: tr("overwrite"), main: true }] }) !== "yes") return false;
        stamp = null;
      } else if (e === "chars") {
        if (await ask({ title: tr("charsQ"), text: tr("charsText", encName(t.enc)), buttons: [{ key: "no", text: tr("cancel") }, { key: "yes", text: tr("save"), main: true }] }) !== "yes") return false;
        t.enc = "utf8";
      } else if (e === "denied") { toast(tr("deniedSave"), [tr("saveAs"), () => save(t, true)]); return false; } else { if (e === "held" || e === "full") toast(tr(e)); else fail(e); return false; }
    }
  }
}
/** The dot of an unsaved text turns into a tick for a moment. */
function flash() { const i = icon("check"); i.classList.add("saved"); $("title").firstElementChild.append(i); run(i, [{ opacity: 0, transform: "scale(.4)" }, { opacity: 1, transform: "none", offset: .25 }, { opacity: 1, offset: .75 }, { opacity: 0 }], { duration: 1300, easing: "ease" }).finished.catch(() => {}).then(() => i.remove()); if (calm.matches) toast(tr("saved")); }

// The file on the disk

let looking = false;
/** Looks whether files were changed elsewhere. What the user has not touched follows them, the rest asks. */
async function watch(all) {
  if (looking || document.hidden) return;
  looking = true;
  try {
    const l = tabs.filter(t => t.path && t.state && (all || t === T));
    const now = l.length ? await backend.call("stamps", { paths: l.map(t => t.path) }) : [];
    for (const [i, t] of l.entries()) {
      if (!tabs.includes(t)) continue;
      const s = now[i], missing = !s;
      if (missing !== !!t.missing) { t.missing = missing; if (t === T) note(); }
      if (!s || s[0] === t.now) continue;
      const grown = s[1] > t.size;
      t.now = s[0];
      if (t.dirty) { if (t === T) note(); continue; }
      if (t.part && t.lang !== "log") continue;
      if (t !== T) { t.state = null; t.place = null; continue; }
      if (t.lang === "log" && grown && !t.enc.startsWith("utf16")) {
        const a = await backend.call("added", { path: t.path, from: t.size, enc: t.enc });
        if (t !== T || t.dirty) continue;
        t.size = a.size; t.stamp = t.now = a.stamp;
        if (a.text) quietly(() => ed.append(a.text));
      } else await reload(t);
    }
  } catch { /* The next look will tell. */ } finally { looking = false; }
}
/** A change of ours that is no work of the user: the text is as saved after it. */
function quietly(f) { quietly.on = true; try { f(); } finally { quietly.on = false; } T.saved = ed.view.state.doc; T.dirty = false; if (T.view !== "text") showView(); check(); bars(); }
async function reload(t = T, enc) {
  try {
    const f = await backend.call("open", { path: t.path, enc: enc ?? null });
    if (t !== T) return;
    Object.assign(t, { stamp: f.stamp, now: f.stamp, size: f.size, enc: f.enc, eol: f.eol, mixed: f.mixed, part: f.part, fixed: f.fixed, other: false, missing: false, draft: "" });
    quietly(() => ed.renew(f.text));
    drawTabs(); note(); keepSoon();
  } catch (e) { refuse(t.path, e); }
}
setInterval(() => watch(false), 1500);

/** One line above the text, for the most important thing. */
function note() {
  const t = T, b = $("note"), button = (k, act, main) => el("button", { class: "gbtn", onclick: act }, tr(k));
  const say = t.missing ? [tr("goneNote")] : t.dirty && t.now !== t.stamp && t.path ? [tr("changedNote"), button("reload", () => reload(t)), button("keepMine", () => { t.stamp = t.now; note(); })] : t.part ? [tr("partNote", bytes(t.size))] : t.fixed ? [tr("fixedNote")] : null;
  b.classList.toggle("on", !!say);
  if (say) b.firstElementChild.replaceChildren(el("span", {}, say[0]), ...say.slice(1));
}

// Views

let page = null, shaping = 0;
const wrongText = w => w.what === "yaml" || w.what === "toml" ? w.more : tr(w.what, w.more);
async function showView(fresh) {
  const t = T, me = ++shaping, list = VIEWS[t.lang] ?? ["text"];
  if (!list.includes(t.view)) t.view = "text";
  const root = document.documentElement, was = root.dataset.view;
  if (t.view === "text") { root.dataset.view = "text"; shown = { kind: "text" }; $("shape").replaceChildren(); views(); foot(); if (t.lang === "markdown") outline(); ed.measure(); return; }
  const text = ed.text(), kind = t.view === "both" ? "page" : t.view, top = fresh ? t.top ?? 0 : shown?.box?.scrollTop ?? 0;
  let v;
  try {
    if (kind === "tree" && text.length > 2e7) throw { what: "large", line: 1, col: 1 };
    if (kind === "tree" && !text.trim()) v = { box: nothing("tree", tr("empty")) };
    else if (kind === "tree") v = treeView(await backend.call("tree", { text, lang: t.lang }), toText);
    else if (kind === "table") v = tableView(await backend.call("table", { text }), toText);
    else { const p = await backend.call("page", { text, path: t.path }); v = pageView(p, h => follow(h)); heads(p.heads); }
  } catch (w) {
    if (!w?.what) { fail(w); w = { what: "large", line: 1, col: 1 }; }
    v = { box: nothing("tree", tr("atLine", w.line, wrongText(w)), el("button", { class: "gbtn", onclick: () => toText(w.line, w.col) }, tr("inText"))) };
  }
  if (me !== shaping || t !== T) return;
  shown = { kind, ...v };
  if (kind === "page") page = v;
  $("shape").replaceChildren(v.box);
  root.dataset.view = t.view;
  v.box.scrollTop = top;
  views(); foot();
  if (t.view === "both") { ed.measure(); if (!top) page.to(ed.topLine()); }
  if (!fresh && was !== t.view) run(v.box, [{ opacity: 0, transform: "translateY(14px)" }, { opacity: 1, transform: "none" }], { duration: 320, easing: "cubic-bezier(.2, .8, .3, 1)" });
}
const nothing = (i, text, ...more) => el("div", { class: "nothing" }, icon(i), el("strong", {}, text), ...more);
async function setView(v) {
  if (T.view === v) return;
  // The place stays when a text becomes a page and back.
  const line = T.view === "page" && page ? page.line() : T.view === "text" ? ed.topLine() : 0;
  T.view = v; T.top = 0;
  prefs.views = { ...prefs.views, [T.lang]: v };
  await showView();
  if (line && v === "text") { ed.toTop(line); run($("edit"), [{ opacity: 0, transform: "translateY(-10px)" }, { opacity: 1, transform: "none" }], { duration: 280, easing: "cubic-bezier(.2, .8, .3, 1)" }); } else if (line && shown.to) shown.to(line);
  if (v === "text" || v === "both") ed.focus(); else shown.box.focus?.({ preventScroll: true });
  keepSoon();
}
/** From a tree, a table or an error to the same place in the text. */
async function toText(line, col) { if (T.view !== "both") await setView("text"); ed.go(line, col); }
async function follow(url) {
  const p = await backend.call("follow", { path: T.path, url }).catch(e => (fail(e), null));
  if (p) openFiles([p]);
}
// Side by side, both halves scroll together; the one under the pointer leads.
let leader = null;
$("edit").addEventListener("pointerenter", () => { leader = "edit"; });
$("shape").addEventListener("pointerenter", () => { leader = "shape"; });
$("shape").addEventListener("scroll", () => { if (T?.view === "both" && leader === "shape" && page) ed.toTop(page.line()); }, { capture: true, passive: true });

function views() {
  const list = VIEWS[T.lang], b = $("views");
  b.classList.toggle("off", !list);
  if (!list) return;
  const names = { text: "text", tree: "tree", table: "table", both: "both", page: "eye" };
  if (b.dataset.l !== list.join() + lang()) {
    b.dataset.l = list.join() + lang();
    b.replaceChildren(el("i"), ...list.map(m => el("button", { role: "radio", "data-mode": m, title: tr(m + "View"), "aria-label": tr(m + "View"), onclick: () => setView(m) }, icon(names[m]))));
  }
  b.style.setProperty("--count", list.length);
  b.style.setProperty("--at", list.indexOf(T.view));
  for (const e of b.querySelectorAll("button")) e.setAttribute("aria-checked", String(e.dataset.mode === T.view));
}

// Right or wrong, and formatting

let checking = 0;
async function check(now) {
  const t = T, me = ++checking, long = ed.view.state.doc.length > LONG;
  let w = null;
  if (CHECKED.includes(t.lang) && !long && !t.part) w = await backend.call("check", { text: ed.text(), lang: t.lang }).catch(() => null);
  if (me !== checking || t !== T) return;
  t.wrong = w;
  ed.wrong(w);
  foot();
}
async function tidy(small = false) {
  const t = T;
  if (!TIDY.includes(t.lang) || t.part) return;
  const text = ed.text();
  try {
    const now = await backend.call("format", { text, lang: t.lang, small });
    if (t !== T || ed.text() !== text) return;
    if (!ed.replace(now)) return toast(tr("tidyAlready"));
    t.step = /^( {2,8}|\t)\S/m.exec(now)?.[1] ?? t.step;
    if (t.view === "text") run($("edit"), [{ opacity: .3 }, { opacity: 1 }], { duration: 260, easing: "ease" }); else showView();
    toast(tr("tidied"), [tr("undo"), () => { if (T === t) { ed.undo(); if (t.view !== "text") showView(); } }]);
  } catch (w) { if (!w?.what) return fail(w); toast(tr("atLine", w.line, wrongText(w))); toText(w.line, w.col); }
}
/** Gives a text another language. */
function speak(t, l, own = true) {
  t.lang = l; t.own = own;
  if (!(VIEWS[l] ?? ["text"]).includes(t.view)) t.view = "text";
  if (t !== T) { t.state = null; return; }
  ed.dress(how(t)); sayEven(); showView(); bars(); check(); drawSide(); keepSoon();
}

// Around the text

const ENCS = { utf8: "UTF-8", utf8bom: "UTF-8 BOM", utf16le: "UTF-16 LE", utf16be: "UTF-16 BE" };
const encName = e => ENCS[e] ?? e.replace("windows-", "Windows-").replace("iso-", "ISO-");
const encList = () => [...new Set([...Object.keys(ENCS), S.old, "windows-1250", "windows-1252", "iso-8859-2"])];
function bars() {
  const t = T, title = $("title");
  title.firstElementChild.firstChild?.nodeType === 3 ? title.firstElementChild.firstChild.data = titleOf(t) : title.firstElementChild.prepend(titleOf(t));
  title.lastElementChild.textContent = t.path ? folder(t.path).replaceAll("\\", " › ") : "";
  title.toggleAttribute("data-dirty", t.dirty);
  title.title = t.path;
  backend.title(`${t.dirty ? "• " : ""}${titleOf(t)} – Ultra Text`);
  $("tidy").classList.toggle("off", !TIDY.includes(t.lang) || t.part);
  foot();
}
let words = { doc: null, n: 0 }, wordsWait;
function foot() {
  const t = T, w = ed.where(), b = (id, text, title, items) => el("button", { "data-id": id, title, onclick: e => above(e.currentTarget, items()) }, text);
  const say = t.wrong ? el("button", { class: "wrong", onclick: () => toText(t.wrong.line, t.wrong.col) }, tr("atLine", t.wrong.line, wrongText(t.wrong)))
    : t.view === "table" ? el("span", {}, tr("rows", (shown?.rows ?? 0).toLocaleString(lang()))) : t.view === "text" || t.view === "both" ? el("span", {}, w.chosen ? tr("chosen", w.chosen.toLocaleString(lang())) : tr("place", w.line, w.col)) : null;
  const n = words.doc === ed.view.state.doc ? words.n : null;
  $("foot").replaceChildren(...[say, n != null && PROSE.includes(t.lang) && el("span", { class: "extra" }, tr(n === 1 ? "word1" : n > 1 && n < 5 ? "word2" : "word5", n.toLocaleString(lang()))), el("i"),
    prefs.zoom !== 100 && el("button", { title: tr("zoom"), onclick: () => zoom(100) }, prefs.zoom + " %"),
    b("eol", { crlf: "CRLF", lf: "LF", cr: "CR" }[t.eol] + (t.mixed ? ` (${tr("mixed")})` : ""), tr("ends"), () => [["crlf", "Windows (CRLF)"], ["lf", "Mac, Linux (LF)"]].map(([k, s]) => ({ text: s, on: t.eol === k, off: t.part, act: () => other(t, { eol: k, mixed: false }) }))),
    b("enc", encName(t.enc), tr("enc"), () => [{ text: tr("again"), off: !t.path || t.dirty, sub: encList().map(k => ({ text: encName(k), on: t.enc === k, act: () => reload(t, k) })) }, { text: tr("saveIn"), off: t.part, sub: encList().map(k => ({ text: encName(k), on: t.enc === k, act: () => other(t, { enc: k }) })) }]),
    b("lang", kindName(t.lang), tr("language"), () => langItems()),
  ].filter(Boolean));
  if (n == null && PROSE.includes(t.lang) && w.length < 2e6) { clearTimeout(wordsWait); wordsWait = setTimeout(() => { const doc = ed.view.state.doc; words = { doc, n: doc.toString().match(/[\p{L}\p{N}][\p{L}\p{N}'’_-]*/gu)?.length ?? 0 }; foot(); }, 220); }
}
/** Another encoding or other line ends: the text is the same, the file will not be. */
function other(t, o) { if (Object.keys(o).every(k => t[k] === o[k])) return; Object.assign(t, o); if (t.path) t.other = true; changed(true); drawTabs(); bars(); }
const langItems = () => Code.langs.map(l => ({ text: kindName(l), on: T.lang === l, act: () => speak(T, l) })).sort((a, b) => a.text.localeCompare(b.text, lang()));
/** A menu over a button at the bottom. */
function above(b, list) { const r = b.getBoundingClientRect(), high = list.reduce((a, i) => a + (i ? 28 : 11), 12); b.setAttribute("data-open", ""); return menu(list, r.left, Math.max(8, r.top - high - 8)).finally(() => b.removeAttribute("data-open")); }

function zoom(n) { prefs.zoom = Math.max(60, Math.min(260, n)); document.documentElement.style.setProperty("--zoom", prefs.zoom / 100); ed.measure(); foot(); keepSoon(); }

let near = [], nearOf = "", outlined = [];
async function findBeside() {
  const d = T.path ? folder(T.path) : "", key = d + "|" + T.path;
  if (key === nearOf) return drawSide();
  nearOf = key;
  near = d ? await backend.call("beside", { path: T.path }).catch(() => []) : [];
  drawSide();
}
async function outline() { const t = T; if (ed.view.state.doc.length > LONG) return heads([]); const p = await backend.call("page", { text: ed.text(), path: t.path }).catch(() => null); if (p && t === T) heads(p.heads); }
function heads(l) { l = l.slice(0, 200); if (JSON.stringify(l) === JSON.stringify(outlined)) return; outlined = l; drawSide(); }
const shut = new Set();
function drawSide() {
  if (!T) return;
  const group = (id, title, rows) => {
    if (!rows.length) return null;
    const g = el("div", { class: "group" + (shut.has(id) ? " shut" : "") }, el("button", { class: "title", "aria-expanded": String(!shut.has(id)), onclick: () => { const s = g.classList.toggle("shut"); s ? shut.add(id) : shut.delete(id); g.firstChild.setAttribute("aria-expanded", String(!s)); mark(true); } }, el("span", {}, title), icon("down")), el("div", { class: "body" }, el("div", {}, ...rows)));
    return g;
  };
  const file = (p, n) => el("button", { class: "row", "data-at": p, title: p, onclick: () => openFiles([p]) }, icon("file"), el("span", {}, n));
  const least = Math.min(...outlined.map(h => h.level));
  const list = $("nav"), top = list.scrollTop;
  list.replaceChildren(...[$("mark"),
    group("outline", tr("outline"), T.lang === "markdown" ? outlined.map(h => el("button", { class: `row head deep${Math.min(3, h.level - least)}`, title: h.text, onclick: () => { if (T.view === "page") page.head(h.line); else { ed.go(h.line); if (T.view === "both") page.head(h.line); } } }, el("span", {}, h.text || "–"))) : []),
    group("beside", tr("beside"), near.map(f => file(f.p, f.n))),
    group("recent", tr("recent"), prefs.recent.filter(r => !near.some(f => same(f.p, r))).slice(0, 12).map(r => file(r, name(r)))),
  ].filter(Boolean));
  list.scrollTop = top;
  mark(drawSide.of !== T);
  drawSide.of = T;
}
/** The mark of the file on show, on the first row that has it. */
function mark(still) {
  const m = $("mark"), nav = $("nav"), r = T.path ? [...nav.querySelectorAll(".row[data-at]")].find(r => same(r.dataset.at, T.path)) : null;
  for (const x of nav.querySelectorAll("[aria-current]")) x.removeAttribute("aria-current");
  r?.setAttribute("aria-current", "true");
  m.classList.toggle("off", !r || !!r.closest(".shut"));
  if (!r) return;
  const place = () => { m.style.translate = `0 ${r.getBoundingClientRect().top - nav.getBoundingClientRect().top + nav.scrollTop}px`; };
  place();
  if (still) { const end = performance.now() + 400, f = () => { if (!r.isConnected) return; place(); if (performance.now() < end) requestAnimationFrame(f); }; requestAnimationFrame(f); }
}
function sideWidth() {
  const r = document.documentElement, on = prefs.side_on && innerWidth >= 700;
  r.style.setProperty("--sideown", prefs.side + "px");
  $("side").style.width = prefs.side + "px";
  r.style.setProperty("--sidewidth", (on ? prefs.side : 0) + "px");
  $("side").inert = !on;
}
$("grip").addEventListener("pointerdown", e => { $("grip").setPointerCapture(e.pointerId); $("grip").on = true; $("side").classList.add("dragged"); });
$("grip").addEventListener("pointermove", e => { if ($("grip").on) { prefs.side = Math.max(170, Math.min(380, innerWidth - 380, Math.round(e.clientX))); sideWidth(); } });
$("grip").addEventListener("pointerup", () => { $("grip").on = false; $("side").classList.remove("dragged"); keepSoon(); });
const toggleSide = () => { prefs.side_on = !prefs.side_on; sideWidth(); keepSoon(); };

const reveal = t => backend.call("reveal", { path: t.path }).catch(fail);
function setWrap() { prefs.wrap = { ...prefs.wrap, [T.lang]: !wraps(T) }; ed.dress(how(T)); keepSoon(); }
async function find() { if (T.view !== "text" && T.view !== "both") await setView("text"); ed.find(); }
async function moreMenu(b) {
  const t = T, apps = t.path ? await backend.call("apps", { path: t.path }).catch(() => []) : [];
  menu.under(b, [
    { icon: "open", text: tr("openFile"), note: "Ctrl+O", act: choose }, { icon: "recents", text: tr("recent"), off: !prefs.recent.length, sub: prefs.recent.slice(0, 15).map(r => ({ text: name(r), act: () => openFiles([r]) })) },
    { icon: "save", text: tr("save"), note: "Ctrl+S", off: t.part, act: () => save() }, { text: tr("saveAs"), note: "Ctrl+Shift+S", off: t.part, act: () => save(T, true) }, null,
    ...(TIDY.includes(t.lang) ? [{ icon: "tidy", text: tr("tidy"), note: "Shift+Alt+F", off: t.part, act: () => tidy() }, ["json", "jsonc"].includes(t.lang) && { text: tr("small"), off: t.part, act: () => tidy(true) }].filter(Boolean) : []),
    { icon: "wrap", text: tr("wrap"), note: "Alt+Z", on: wraps(t), act: setWrap }, { icon: "text", text: tr("language"), sub: langItems() },
    ...(t.view === "tree" && shown?.fold || !PROSE.includes(t.lang) && t.view === "text" ? [{ text: tr("fold"), act: () => shown?.fold ? shown.fold() : ed.foldAll() }, { text: tr("unfold"), act: () => shown?.unfold ? shown.unfold() : ed.unfoldAll() }] : []), null,
    { icon: "copy", text: tr("copyAll"), act: () => copy(ed.text()) }, { icon: "folder", text: tr("showIn"), off: !t.path, act: () => reveal(t) }, { icon: "send", text: tr("send"), off: !t.path, act: () => backend.call("send", { path: t.path }).catch(fail) },
    { icon: "apps", text: tr("openWith"), off: !t.path, sub: [...apps.map(n => ({ text: n, act: () => backend.call("open_with", { path: t.path, name: n }).catch(fail) })), apps.length ? null : undefined, { text: tr("otherApp"), act: () => backend.call("open_with", { path: t.path, name: "" }).catch(fail) }].filter(x => x !== undefined) }, null,
    { text: tr("reopen"), note: "Ctrl+Shift+T", off: !closed.length, act: () => openFiles([closed.pop()]) }, { icon: "cross", text: tr("closeTab"), note: "Ctrl+W", act: () => close() },
  ]);
}
$("edit").addEventListener("contextmenu", e => {
  if (e.target.closest(".finder")) return;
  e.preventDefault();
  const some = ed.selected(), fixed = isFixed(T);
  menu([{ icon: "undo", text: tr("undo"), note: "Ctrl+Z", off: !ed.canUndo(), act: () => ed.undo() }, { icon: "redo", text: tr("redo"), note: "Ctrl+Y", off: !ed.canRedo(), act: () => ed.redo() }, null,
    { icon: "cut", text: tr("cut"), note: "Ctrl+X", off: !some || fixed, act: () => navigator.clipboard.writeText(some).then(() => { ed.insert(""); ed.focus(); }, fail) }, { icon: "copy", text: tr("copy"), note: "Ctrl+C", off: !some, act: () => navigator.clipboard.writeText(some).catch(fail) }, { icon: "paste", text: tr("paste"), note: "Ctrl+V", off: fixed, act: async () => { const s = await backend.call("clip").catch(() => null); if (s) ed.insert(s); ed.focus(); } }, { icon: "selectAll", text: tr("selectAll"), note: "Ctrl+A", act: () => ed.selectAll() }, null,
    { icon: "search", text: tr("find"), note: "Ctrl+F", act: find }, ...(TIDY.includes(T.lang) ? [{ icon: "tidy", text: tr("tidy"), off: fixed, act: () => tidy() }] : [])], e.clientX, e.clientY);
});
// Where there is nothing of ours to offer, WebView2 would show its own menu.
addEventListener("contextmenu", e => { if (!e.target.closest("input, .paper")) e.preventDefault(); });

for (const [id, i] of [["sides", "panel"], ["tidy", "tidy"], ["search", "search"], ["add", "plus"], ["more", "more"]]) $(id).append(icon(i));
$("sides").addEventListener("click", toggleSide);
$("tidy").addEventListener("click", () => tidy());
$("search").addEventListener("click", () => ed.isFinding() ? (ed.endFind(), ed.focus()) : find());
$("add").addEventListener("click", () => go(add()));
$("more").addEventListener("click", e => moreMenu(e.currentTarget));
$("redlight").addEventListener("click", () => backend.close());
$("yellowlight").addEventListener("click", () => backend.minimize());
$("greenlight").addEventListener("click", () => backend.maximize());
for (const n of ["focus", "blur"]) addEventListener(n, () => { document.documentElement.toggleAttribute("data-back", !document.hasFocus()); if (n === "blur") { clearTimeout(draftWait); putAside(); } else watch(true); });
addEventListener("resize", () => { sideWidth(); backend.maximized().then(m => { document.documentElement.toggleAttribute("data-max", m); prefs.max = m; if (!m) { prefs.width = innerWidth; prefs.height = innerHeight; } }); });
addEventListener("wheel", e => { if (e.ctrlKey) { e.preventDefault(); zoom(prefs.zoom + (e.deltaY < 0 ? 10 : -10)); } }, { passive: false });
addEventListener("keydown", e => {
  if (menu.is() || document.querySelector(".veil:not([inert])")) return;
  const c = e.ctrlKey && !e.altKey, k = e.key.toLowerCase(), s = e.shiftKey, next = d => go(tabs[(tabs.indexOf(T) + d + tabs.length) % tabs.length]);
  const act = c && k === "s" ? () => save(T, s) : c && k === "o" ? choose : c && !s && (k === "n" || k === "t") ? () => go(add()) : c && s && k === "t" ? () => closed.length && openFiles([closed.pop()]) : c && (k === "w" || k === "f4") ? () => close()
    : c && k === "tab" ? () => next(s ? -1 : 1) : c && (k === "pageup" || k === "pagedown") ? () => next(k === "pageup" ? -1 : 1) : c && !s && /^[1-9]$/.test(k) ? () => go(k === "9" ? tabs.at(-1) : tabs[k - 1]) : c && !s && (k === "f" || k === "h") ? find : c && k === "b" ? toggleSide
    : c && (k === "+" || k === "=") ? () => zoom(prefs.zoom + 10) : c && k === "-" ? () => zoom(prefs.zoom - 10) : c && k === "0" ? () => zoom(100) : e.altKey && s && !e.ctrlKey && k === "f" ? () => tidy() : e.altKey && !e.ctrlKey && k === "z" ? setWrap
    // Keys of a browser that would only harm here
    : k === "f5" || c && (k === "r" || k === "p" || k === "j" || k === "u" && !s) || k === "f7" ? () => {} : null;
  if (!act) return;
  e.preventDefault();
  e.stopPropagation();
  if (!e.repeat || k === "tab" || "+=-".includes(k)) act();
}, true);

// Start

const systemDark = matchMedia("(prefers-color-scheme: dark)");
const ACCENTS = { blue: "#3478f6", purple: "#9a55a3", pink: "#e55a9c", red: "#ec5f5d", orange: "#e8883a", yellow: "#f6c844", green: "#6fb24c", gray: "#8c8c8c" };
/** Colours as in the file manager. */
function dress() {
  const r = document.documentElement, v = S.values, rgb = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16)), vivid = h => Math.max(...rgb(h)) - Math.min(...rgb(h)) >= .14 * 255;
  const theme = v.settings_theme ?? "auto", dark = theme === "auto" ? systemDark.matches : theme === "dark", look = theme + dark + S.glass;
  r.lang = lang();
  r.dataset.theme = dark ? "dark" : "light";
  r.toggleAttribute("data-clear", S.glass);
  r.toggleAttribute("data-glass", S.glass || (v.win_glass ?? "1") === "1");
  if (dress.look !== look) { dress.look = look; backend.call("look", { theme, dark }).catch(fail); }
  const a = ACCENTS[v.accent] ?? (S.accent && vivid(S.accent) ? S.accent : ACCENTS.blue), [x, g, b] = rgb(a);
  r.style.setProperty("--accent", a);
  r.style.setProperty("--on", .299 * x + .587 * g + .114 * b > .7 * 255 ? "#1d1d1f" : "#fff");
  r.dataset.lights = v.win_buttons === "right" ? "right" : "left";
  if (r.dataset.lights === "right") document.querySelector("main > header").append($("lights")); else $("side").before($("lights"));
  for (const [id, k] of [["redlight", "close"], ["yellowlight", "minimize"], ["greenlight", "maximize"], ["sides", "sides"], ["tidy", "tidy"], ["search", "find"], ["add", "add"], ["more", "more"]]) { $(id).title = tr(k); $(id).setAttribute("aria-label", tr(k)); }
}
systemDark.addEventListener("change", dress);

(async () => {
  // Something appears soon even if the first file is slow.
  const late = setTimeout(() => backend.show(), 1200);
  try {
    S = await backend.call("state");
    prefs = { ...S.session };
    dress();
    sideWidth();
    document.documentElement.style.setProperty("--zoom", prefs.zoom / 100);
    ed = Code.make($("edit"), { tr, icon, phrases: sk() ? PHRASES : {}, changed: u => { if (T && !quietly.on) changed(u); }, moved: () => { if (T && !moveWait) moveWait = requestAnimationFrame(() => { moveWait = 0; if (T) foot(); }); } });
    ed.view.scrollDOM.addEventListener("scroll", () => { if (T?.view === "both" && leader !== "shape" && page) page.to(ed.topLine()); }, { passive: true });
    const files = await backend.call("waiting");
    // Started with a file, only that one and what was not saved; without one, all that was open the last time.
    const back = S.session.tabs.filter(t => t.draft || !files.length);
    tabs = back.map(t => blank({ ...t, lang: t.lang || "text", own: !!t.lang, dirty: !!t.draft }));
    // Texts without a file get their names.
    for (const t of [...tabs]) if (!t.path) await load(t);
    const last = files.length ? null : S.session.tabs[S.session.active];
    if (files.length) await openFiles(files);
    if (!T) await go(tabs[Math.max(0, back.indexOf(last))] ?? add(), true);
    await document.fonts.ready;
  } catch (e) { fail(e); }
  clearTimeout(late);
  await backend.show();
  if (T?.view === "text") ed.focus();
  backend.on("waiting", async () => { const l = await backend.call("waiting"); if (l.length) openFiles(l); });
  backend.on("changed", async () => { const n = await backend.call("state"); Object.assign(S, { values: n.values, accent: n.accent, glass: n.glass }); dress(); views(); bars(); drawSide(); });
  backend.on("closing", async () => { try { putBack(); await putAside(); await keepNow(); } finally { backend.call("done"); } });
  backend.onDrop(l => openFiles(l));
  // Files that came while the page was being made
  const more = await backend.call("waiting");
  if (more.length) openFiles(more);
})();
