"use strict";
// Folders side by side, as in the columns of the Finder: from the nearest place in the sidebar down to the open folder.
// One column has the focus: `view.files`, `view.items` and `tab().at` are its own, so selecting, dragging, renaming and
// menus work as in any list. What is open to the right of it belongs to the one thing selected in it.

/** The folder that is open in the end. In columns it can be deeper than the one with the focus. */
const here = () => tab().open ?? tab().at;
const rootOf = at => crumbs(at).find(c => isPath(c.at))?.at ?? at;
const WIDE = 232;
/** Widths the user has pulled, by the number of the column. */
const widths = [];

function column(at, all, error) {
  const c = { at, all: all ?? [], items: [], picked: new Set() };
  const edge = el("i", { class: "edge", title: "",
    onpointerdown: e => { e.stopPropagation(); edge.setPointerCapture(e.pointerId); edge.from = e.clientX - c.el.offsetWidth; },
    onpointermove: e => { if (edge.from != null) width(c, e.clientX - edge.from); },
    onpointerup: () => { edge.from = null; },
    ondblclick: e => { e.stopPropagation(); width(c, c.files ? c.files.longest() : WIDE); } });
  if (error) c.el = el("div", { class: "column" }, el("div", { class: "empty" }, icon("folder"), el("span", {}, TEXT[error] ? tr(error) : error)), edge);
  else {
    c.files = new Files();
    c.files.picked = () => view?.files === c.files ? tab().sel : c.picked;
    c.el = el("div", { class: "column" }, c.files.box, edge);
  }
  c.el.col = c;
  return c;
}
function width(c, w) {
  const i = view.columns.indexOf(c);
  widths[i] = Math.max(140, Math.min(720, Math.round(w)));
  c.el.style.width = widths[i] + "px";
}
function arrangeColumn(c) {
  if (!c.files) return;
  const o = look(c.at);
  c.items = sorted(c.all.filter(i => prefs.hidden || !i.h), o);
  c.files.set(c.items, { ...o, mode: "list", narrow: true, columns: [] }, c.drawn);
  c.drawn = true;
  c.el.querySelector(".empty")?.remove();
  if (!c.items.length) c.el.append(el("div", { class: "empty" }, el("span", {}, tr("empty"))));
}
/** Every column shows what leads on to the next one. */
function marks(v = view) {
  v.columns.forEach((c, i) => {
    const next = v.columns[i + 1]?.at ?? (i === v.columns.length - 1 ? v.pane?.at : null);
    c.picked = new Set(c.items.filter(x => next && same(x.p, next)).map(x => x.k));
    c.el.classList.toggle("focus", i === v.col);
    c.files?.marks();
  });
}
const watched = v => backend.call("watch", { paths: v.columns.filter(c => c.files).map(c => c.at) }).catch(() => {});

/** Shows the columns down to `at`. Those that are there already stay. False when `at` cannot be read. */
async function openColumns(at, way, n, rise = 0) {
  const way_ = crumbs(at).filter(c => isPath(c.at)).map(c => c.at), old = view?.columns && !view.found ? view : null;
  let keep = 0;
  while (old && keep < way_.length && same(old.columns[keep]?.at, way_[keep]) && old.columns[keep].files) keep++;
  const got = await Promise.all(way_.slice(keep).map(p => load(p).then(all => [p, all], e => [p, null, String(e)])));
  if (n !== turn) return true;
  if (got.at(-1)?.[2]) return false;
  const v = keep ? old : { at, columns: [], el: el("div", { class: "columns" }) }, fresh = !keep;
  if (fresh) { dispose(); view = v; stage(v.el, way, rise); }
  v.token = {};
  const gone = cutColumns(v, keep), added = got.map(g => column(...g));
  swap(v, gone, added);
  v.col = -1;
  tab().open = null;
  focusColumn(v.columns.length - 1);
  if (fresh) v.el.scrollLeft = 1e6; else end(v);
  bars();
  watched(v);
  return true;
}
/** Takes the columns from the `n`th on out of the row, and returns what they looked like. */
function cutColumns(v, n) {
  const out = v.columns.splice(n);
  out.forEach(c => c.files?.gone());
  const l = [...out.map(c => c.el), v.pane?.el].filter(Boolean);
  v.pane = null;
  return [...(v.leaving ?? []), ...l].filter((e, i, a) => a.indexOf(e) === i);
}
/** The new come where the old were; without new ones the old close. */
function swap(v, old, added, pane) {
  v.leaving = null;
  for (const e of old) if (added.length || pane) e.remove(); else if (e.isConnected && !e.inert) {
    e.inert = true;
    run(e, [{ width: e.offsetWidth + "px", opacity: 1 }, { width: 0, opacity: 0 }], { duration: 260, easing: EASE, fill: "forwards" }).finished.finally(() => e.remove());
  }
  for (const c of added) {
    v.columns.push(c);
    c.el.style.width = (widths[v.columns.length - 1] ?? WIDE) + "px";
    v.el.append(c.el);
    arrangeColumn(c);
  }
  if (pane) { v.pane = pane; v.el.append(pane.el); }
  const box = e => run(e, [{ opacity: 0, transform: "translateX(-14px)" }, { opacity: 1, transform: "none" }], { duration: 240, easing: "cubic-bezier(.4, 0, .1, 1)" });
  for (const c of added) box(c.el.firstElementChild);
  if (pane) box(pane.el.firstElementChild);
}
/** The row glides to its end. A moment later, so a second click still meets what the first one did. */
function end(v) {
  clearTimeout(end.wait);
  end.wait = setTimeout(() => {
    if (view !== v || carry) return;
    const from = v.el.scrollLeft, to = v.el.scrollWidth - v.el.clientWidth, begin = performance.now();
    if (to - from < 1) return;
    if (calm.matches) { v.el.scrollLeft = to; return; }
    const token = v.glide = {}, step = now => {
      if (v.glide !== token) return;
      const p = Math.min(1, (now - begin) / 380), e = p < .35 ? 1.9 * p * p : 1 - Math.pow(1 - p, 3) * (1 - 1.9 * .1225) / Math.pow(.65, 3);
      v.el.scrollLeft = from + (to - from) * e;
      if (p < 1) requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  }, 260);
}
/** Moves the focus; what is open stays open. */
function focusColumn(i) {
  const v = view, c = v.columns[i], t = tab();
  if (!c?.files || v.col === i) return;
  const last = v.columns.at(-1);
  v.col = i;
  v.at = t.at = c.at;
  v.all = c.all;
  v.items = c.items;
  v.files = c.files;
  t.open = last === c ? null : last.at;
  marks();
  t.sel = new Set(c.picked);
  t.focus = t.anchor = c.items.findIndex(x => c.picked.has(x.k));
  v.shown = [...t.sel][0] ?? null;
  marks();
  foot();
}
/** Gives the focus to the column of a folder that is open. */
function enter(at) {
  const i = view?.columns ? view.columns.findIndex(c => same(c.at, at)) : -1;
  if (i >= 0) focusColumn(i);
}
/** After a change of the selection: one folder opens beside it, one file shows itself, anything else closes what was there. */
async function branch() {
  const v = view, t = tab(), l = chosen(), it = l.length === 1 ? l[0] : null, key = it?.k ?? null;
  // Nothing moves while the button is down: it may be the start of a drag into one of these columns.
  if (v.shown === key || press || carry) return;
  v.shown = key;
  const token = v.token = {}, was = here(), sibling = t.open && v.columns.length === v.col + 2;
  const old = cutColumns(v, v.col + 1);
  t.open = it?.d ? it.p : null;
  if (it?.d && !same(was, it.p) && !(sibling && same(parentOf(was), t.at))) { t.past.push(was); t.future = []; }
  if (!it?.d) {
    swap(v, old, [], it && pane(it));
    marks();
    bars();
    if (it) end(v);
    return watched(v);
  }
  bars();
  marks();
  // The old column stays until the new one is read.
  v.leaving = old;
  const c = await load(it.p).then(all => [it.p, all], e => [it.p, null, String(e)]);
  if (v.token !== token || view !== v) return;
  swap(v, old, [column(...c)]);
  marks();
  end(v);
  watched(v);
}
/** What a file is, at the end of the row. */
function pane(it) {
  const row = (k, x) => x && el("div", {}, el("span", {}, tr(k)), el("b", {}, x));
  return { at: it.p, el: el("div", { class: "column pane" }, el("div", { class: "about" }, el("div", { class: "shown", ondblclick: () => openItem(it) }, thing(it, 176, true)), el("strong", {}, it.n), el("small", {}, [kinds[ext(it.n)], bytes(it.s)].filter(Boolean).join(" · ")), row("created", date(it.c)), row("modified", date(it.m)), el("button", { class: "gbtn", onclick: () => openItem(it) }, tr("open")))) };
}
async function refreshColumns(v, n) {
  const l = [...v.columns], got = await Promise.all(l.map(c => load(c.at).then(all => ({ all }), e => ({ error: String(e) }))));
  if (v !== view || n !== turn) return;
  if (got[0].error === "gone") return go(parentOf(l[0].at) ?? "home", -1, true);
  l.forEach((c, i) => { if (got[i].all && c.files) c.all = got[i].all; });
  const bad = l.findIndex((c, i) => got[i].error === "gone" && v.columns[i] === c);
  if (bad > 0) {
    if (v.col >= bad) focusColumn(bad - 1);
    v.token = {};
    swap(v, cutColumns(v, bad), []);
    tab().open = v.columns.at(-1) === v.columns[v.col] ? null : v.columns.at(-1).at;
    if (bad === v.col + 1) { tab().sel.clear(); v.shown = null; }
    watched(v);
  }
  arrange(v);
  const all = new Set(v.items.map(i => i.k));
  for (const k of tab().sel) if (!all.has(k)) tab().sel.delete(k);
  marks();
  // What was selected has gone, what is open beside it has not.
  if (!tab().sel.size) { const c = v.columns[v.col], next = v.columns[v.col + 1]?.at; tab().sel = new Set(c.items.filter(x => next && same(x.p, next)).map(x => x.k)); c.files?.marks(); }
  bars();
  foot();
}
/** Lets go of what the page holds, before another place comes. */
function dispose() {
  if (view?.map) { clearTimeout(view.wait); view.watch.disconnect(); }
  if (view?.columns) view.columns.forEach(c => c.files?.gone()); else view?.files?.gone();
}
// Whatever is done in a column gives it the focus first.
for (const n of ["pointerdown", "contextmenu"]) $("stage").addEventListener(n, e => {
  const c = view?.columns && e.target.closest(".column")?.col;
  if (view?.columns) view.glide = null;
  if (c && !e.target.closest(".edge")) focusColumn(view.columns.indexOf(c));
}, true);
