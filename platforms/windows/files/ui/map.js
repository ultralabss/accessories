"use strict";
// The map of a drive: tiles as large as what they stand for. A place of its own, `map:<path>`, that zooms into folders.

const isMap = at => at?.startsWith("map:") ?? false;
const mapped = at => at.slice(4);

/** Tiles as near to squares as they can be (Bruls, Huizing, van Wijk): [{ s }] into [x, y, w, h] each. */
function squares(items, x, y, w, h) {
  const total = items.reduce((n, i) => n + i.s, 0), out = [];
  if (!total || w <= 0 || h <= 0) return items.map(() => [x, y, 0, 0]);
  const k = w * h / total;
  let at = 0;
  const worst = (sum, big, small, side) => Math.max(side * side * big / (sum * sum), sum * sum / (side * side * small));
  while (at < items.length) {
    const side = Math.min(w, h);
    let sum = items[at].s * k, end = at + 1, bad = worst(sum, sum, sum, side);
    const big = sum;
    while (end < items.length) {
      const a = items[end].s * k, next = worst(sum + a, big, a, side);
      if (next > bad) break;
      sum += a;
      bad = next;
      end++;
    }
    const thick = sum / side;
    let along = 0;
    for (; at < end; at++) {
      const len = items[at].s * k / thick;
      out.push(w >= h ? [x, y + along, thick, len] : [x + along, y, len, thick]);
      along += len;
    }
    if (w >= h) { x += thick; w -= thick; } else { y += thick; h -= thick; }
  }
  return out;
}

/** Shows `map:<path>`. `way`: 1 into a tile, -1 out of one. */
async function openMap(at, way, n) {
  const path = mapped(at), old = view?.map ? view : null, from = old && mapped(old.at);
  const drive = side.drives.find(d => under(path, d.path));
  await backend.call("map_start", { path, again: false, gentle: drive?.ssd === false }).catch(fail);
  if (n !== turn) return;
  let v = old;
  if (!v) {
    const box = el("div", { class: "tiles", role: "list" });
    const head = el("div", { class: "maphead" }, el("span", { class: "about" }, el("strong"), el("small")), el("button", { class: "round", title: tr("mapAgain"), "aria-label": tr("mapAgain"), onclick: () => redoMap() }, icon("refresh")));
    v = { map: true, box, head, items: [], el: el("div", { class: "map" }, head, box) };
    dispose();
    v.at = at;
    view = v;
    stage(v.el, way);
    v.watch = new ResizeObserver(() => v === view && v.level && drawMap(v));
    v.watch.observe(box);
    v.files = undefined;
  }
  // From where the tile lies, or to where it will lie
  const deep = from && !same(from, path) && under(path, from), out = from && !same(from, path) && under(from, path);
  const step = (a, b) => { const r = b.slice(a.replace(/\\+$/, "").length).split("\\").filter(Boolean)[0]; return r && a.replace(/\\+$/, "") + "\\" + r; };
  const rect = p => { const e = [...v.box.children].find(e => e.it && same(e.it.p, p) && !e.inert); return e && [e.offsetLeft, e.offsetTop, e.offsetWidth, e.offsetHeight]; };
  v.finish?.();
  const begin = deep && rect(step(from, path));
  v.at = at;
  v.level = null;
  clearTimeout(v.wait);
  if (await readMap(v, path) === false || view !== v || v.at !== at) return;
  const layer = [...v.box.children].filter(e => !e.inert);
  drawMap(v, layer);
  const end = out && rect(step(path, from));
  if (begin || end) zoom(v, layer, begin || end, !!begin); else for (const e of layer) e.remove();
  bars();
}
/** The old tiles grow past the edges while the new come out of one of them, or the other way round. */
function zoom(v, old, [x, y, w, h], into) {
  const W = v.box.clientWidth, H = v.box.clientHeight, now = [...v.box.children].filter(e => !e.inert && !old.includes(e));
  const small = `translate(${x}px, ${y}px) scale(${w / W}, ${h / H})`, big = `translate(${-x * W / w}px, ${-y * H / h}px) scale(${W / w}, ${H / h})`;
  const wrap = l => { const b = el("div", { class: "layer" }, ...l); v.box.append(b); return b; };
  const a = wrap(old), b = wrap(now), o = { duration: 420, easing: "cubic-bezier(.55, 0, .12, 1)" };
  a.inert = true;
  v.finish = () => { v.finish = null; a.remove(); b.replaceWith(...b.childNodes); if (v === view && v.level) drawMap(v); };
  const end = v.finish;
  if (into) b.style.zIndex = 1; else a.style.zIndex = 1;
  run(a, [{ transform: "none", opacity: 1 }, { opacity: into ? 1 : .9, offset: .5 }, { transform: into ? big : small, opacity: 0 }], { ...o, fill: "forwards" });
  run(b, [{ transform: into ? small : big, opacity: 0 }, { opacity: 1, offset: .55 }, { transform: "none", opacity: 1 }], o).finished.catch(() => {}).finally(() => v.finish === end && end());
}
/** Asks for the level and, while the drive is still being read, again and again. */
async function readMap(v, path) {
  const l = await backend.call("map_level", { path }).catch(() => null);
  if (view !== v || mapped(v.at) !== path) return false;
  if (l?.stopped) await backend.call("map_start", { path, again: false, gentle: false }).catch(() => {});
  const first = !v.level;
  v.level = l ?? { size: 0, count: 0, tiles: [], rest: [0, 0], done: false, stopped: true };
  const done = l?.done;
  if (!done) v.wait = setTimeout(async () => { if (await readMap(v, path) !== false) drawMap(v); }, first ? 250 : 600);
  else if (v.reading) loadSide();
  v.reading = !done;
  return true;
}
function drawMap(v, leaving = []) {
  // Tiles on their way are drawn again when they have arrived.
  if (v.finish) return;
  const l = v.level, path = mapped(v.at), drive = side.drives.find(d => same(d.path, path));
  const [strong, small] = v.head.firstChild.children;
  strong.textContent = l.done ? bytes(l.size) : tr("mapping") + " " + bytes(l.size);
  small.textContent = [count(l.count), l.done && drive?.total && tr("free", bytes(drive.free)) + bytes(drive.total), l.done && l.shut > 0 && drive && tr("mapShut"), l.done && tr("lookedAt", date(l.at).toLowerCase())].filter(Boolean).join("  ·  ");
  v.head.classList.toggle("turning", !l.done);
  const W = v.box.clientWidth, H = v.box.clientHeight;
  if (!W) return;
  const items = l.tiles.map(t => ({ ...t, k: t.p }));
  l.tiles.forEach((t, i) => { items[i].inner = t.k; });
  if (l.rest[1] > 0) items.push({ n: tr("mapRest", l.rest[0].toLocaleString(lang())), s: l.rest[1], rest: true, k: "rest" });
  items.sort((a, b) => b.s - a.s);
  v.items = items.filter(i => !i.rest);
  const spots = squares(items, 0, 0, W, H), gone = new Set(leaving);
  const by = new Map([...v.box.querySelectorAll(":scope > .tilebox")].filter(e => !gone.has(e) && e.it).map(e => [e.it.k, e]));
  const most = items[0]?.s || 1;
  items.forEach((t, i) => {
    const [x, y, w, h] = spots[i], G = 2;
    let e = by.get(t.k);
    by.delete(t.k);
    if (!e) {
      e = el(t.rest ? "div" : "button", { class: "tilebox" + (t.d ? " dir" : t.rest ? " rest" : ""), role: "listitem", onclick: () => { if (t.d) go("map:" + t.p, 1); else if (!t.rest) mapMenu(e.it, e); } });
      v.box.append(e);
      if (!leaving.length && v.drawn) run(e, [{ opacity: 0, scale: .9 }, { opacity: 1, scale: 1 }], { duration: 260, easing: EASE });
    }
    e.it = t;
    Object.assign(e.style, { left: x + G + "px", top: y + G + "px", width: Math.max(0, w - 2 * G) + "px", height: Math.max(0, h - 2 * G) + "px" });
    e.style.setProperty("--w", Math.round(16 + 58 * Math.sqrt(t.s / most)) + "%");
    e.title = `${t.n}\n${bytes(t.s)}${t.d ? " · " + count(t.c) : ""}`;
    const roomy = w > 54 && h > 30, more = t.d && t.inner?.length && w > 110 && h > 92;
    e.replaceChildren(...(roomy ? [el("span", { class: "label" }, el("strong", {}, t.n), h > 46 && el("small", {}, bytes(t.s)))] : []), ...(more ? inner(t, w - 2 * G - 10, h - 2 * G - 50) : []));
  });
  for (const e of by.values()) e.remove();
  v.drawn = true;
  v.box.classList.toggle("bare", !items.length);
  let none = v.el.querySelector(".empty");
  if (l.done && !items.length) none ??= v.el.appendChild(el("div", { class: "empty" }, icon("folder"), el("span", {}, tr("empty")))); else none?.remove();
}
/** What is in a folder, as a hint of where its size comes from. */
function inner(t, w, h) {
  const l = t.inner.map(([n, s, d]) => ({ n, s, d })), rest = t.s - l.reduce((n, i) => n + i.s, 0);
  if (rest > 0) l.push({ n: "", s: rest });
  l.sort((a, b) => b.s - a.s);
  const at = squares(l, 0, 0, w, h);
  return [el("span", { class: "inner" }, ...l.map((i, k) => { const [x, y, a, b] = at[k]; return el("i", { style: `left:${x + 1}px;top:${y + 1}px;width:${Math.max(0, a - 2)}px;height:${Math.max(0, b - 2)}px` }, a > 48 && b > 18 && i.n); }))];
}
function mapMenu(t, e, x, y) {
  const r = e.getBoundingClientRect();
  menu([
    t.d && { icon: "map", text: tr("mapInto"), act: () => go("map:" + t.p, 1) },
    t.d ? { icon: "open", text: tr("open"), act: () => go(t.p, 1) } : { icon: "folder", text: tr("showIn"), act: async () => { await go(parentOf(t.p)); selectPaths([t.p]); } },
    t.d && { icon: "tab", text: tr("openTab"), act: () => addTab(t.p) },
    { icon: "link", text: tr("copyPath"), act: () => copyPath([t]) },
    null,
    { icon: "trash", text: tr("trash"), red: true, act: () => trash([{ ...t, h: false }]) },
  ].filter(i => i !== false), x ?? r.left + Math.min(40, r.width / 2), y ?? r.top + Math.min(40, r.height / 2));
}
async function redoMap() {
  const v = view, path = mapped(v.at), root = crumbs(v.at).find(c => isMap(c.at));
  await backend.call("map_start", { path: mapped(root.at), again: true, gentle: false }).catch(fail);
  if (view !== v) return;
  clearTimeout(v.wait);
  if (await readMap(v, path) !== false) drawMap(v);
}
/** After something was deleted elsewhere on the page. */
async function refreshMap(v) {
  await backend.call("map_forget", { paths: v.items.map(i => i.p) }).catch(() => {});
  clearTimeout(v.wait);
  if (await readMap(v, mapped(v.at)) !== false) drawMap(v);
}
