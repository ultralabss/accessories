"use strict";
// The pointer on the files: selecting, a rectangle, and dragging as in the Finder. Inside the window the page drags
// by itself; past its edge Windows takes over, so files can go to any program and come from there.

let press = null;
/** The last click in columns: the row runs on at once, so the second click of a double click can meet something else. */
let once = null, twice = false;
$("stage").addEventListener("pointerdown", e => {
  if (!view?.files || carry || e.target.closest(".heads, .binhead, .news, input")) return;
  const f = view.files, b = f.box, big = f.mode === "icons";
  const c = e.target.closest(big ? ".hug, .name" : ".cell .in")?.closest(".cell");
  // The scroll bars are not the page.
  if (!c && (e.offsetX > b.clientWidth && e.target === b || e.clientX > b.getBoundingClientRect().left + b.clientWidth || e.clientY > b.getBoundingClientRect().top + b.clientHeight)) return;
  b.focus({ preventScroll: true });
  if (e.button === 1 && c?.it.d) { e.preventDefault(); return addTab(c.it.p); }
  if (e.button !== 0) return;
  twice = !!once && once.cell !== c && e.timeStamp - once.t < 450 && Math.hypot(e.clientX - once.x, e.clientY - once.y) < 5;
  if (twice) { const { it } = once; once = null; return void openItem(it); }
  once = view.columns && c && !e.ctrlKey && !e.shiftKey ? { cell: c, it: c.it, x: e.clientX, y: e.clientY, t: e.timeStamp } : null;
  // The button is down: columns stay as they are until it is let go.
  press = {};
  if (c) {
    const i = view.items.indexOf(c.it), was = tab().sel.has(c.it.k);
    if (e.shiftKey) select(i, f.loose ? "add" : "range"); else if (e.ctrlKey) select(i, "toggle"); else if (!was) select(i);
    press = { x: e.clientX, y: e.clientY, cell: c, i, only: was && !e.ctrlKey && !e.shiftKey };
    if (once && !was && c.it.d) read(c.it.p);
  } else {
    if (!e.ctrlKey && !e.shiftKey) none();
    const r = f.canvas.getBoundingClientRect();
    press = { x: e.clientX, y: e.clientY, cx: e.clientX - r.left, cy: e.clientY - r.top, area: true, before: new Set(tab().sel) };
  }
});
addEventListener("pointermove", e => {
  if (carry && !carry.outside) return carried(e);
  if (!press || !(e.buttons & 1)) return;
  if (!press.box && Math.hypot(e.clientX - press.x, e.clientY - press.y) < 5) return;
  if (press.area) return band(e.clientX, e.clientY);
  const { x, y } = press;
  press = null;
  lift_(x, y);
  if (carry) carried(e); else if (view?.columns) branch();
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
for (const n of ["pointerup", "pointercancel"]) addEventListener(n, e => {
  if (carry && !carry.outside) { if (n === "pointerup") put(e.clientX, e.clientY); else back(); return; }
  if (!press) return;
  cancelAnimationFrame(press.more);
  press.box?.remove();
  if (press.only && n === "pointerup") select(press.i);
  press = null;
  if (view?.columns) branch();
});
$("stage").addEventListener("dblclick", e => { if (twice) return; const c = e.target.closest(".cell"); if (c && !e.ctrlKey && !e.shiftKey) openItem(c.it); });

// Dragging

/** Our own files under way: { items, paths, from, off, ghosts, x, y, outside }. `off` says where each lies from the pointer. */
let carry = null;
/** What is being dragged, also from other programs: { paths, dirs } */
let load_ = null;

function lift_(x, y) {
  const items = chosen().filter(i => !i.app && !i.bin), f = view.files;
  if (!items.length) return;
  const r = f.canvas.getBoundingClientRect(), big = f.mode === "icons";
  const off = items.map((it, n) => { if (!big) return drift(n); const [a, b] = f.spot(f.at.get(it.k)); return [a + r.left - x, b + r.top - y]; });
  const layer = el("div", { id: "ghosts", "data-mode": f.mode, style: `--icon:${prefs.icon}px` });
  // What is out of sight is not drawn; the number tells how many there are.
  for (const it of items) {
    const c = f.cells.get(it.k), part = c?.querySelector(big ? ".in" : ".col"), b = part?.getBoundingClientRect();
    if (!b || layer.childElementCount > 60) continue;
    const g = part.cloneNode(true);
    g.className = "ghost sel " + part.className;
    Object.assign(g.style, { left: b.left + "px", top: b.top + "px", width: big ? b.width + "px" : "auto" });
    layer.append(g);
  }
  if (items.length > 1) layer.append(el("b", { style: `left:${x + 10}px;top:${y + 8}px` }, items.length));
  document.body.append(layer);
  carry = { items, paths: items.map(i => i.p), from: tab().at, off, layer, x0: x, y0: y, x, y };
  load_ = { paths: carry.paths, dirs: items.every(i => i.d) };
  document.documentElement.setAttribute("data-drag", "");
}
/** Places beside each other for things that had none, from the pointer. */
const drift = n => { const f = view?.files, w = f?.cw && f.mode === "icons" ? f.cw : 112, h = f?.mode === "icons" ? f.ch : 130; return [(n % 4 - .5) * w, Math.floor(n / 4) * h - prefs.icon / 2]; };

function carried(e) {
  const { clientX: x, clientY: y } = e;
  if (x < 0 || y < 0 || x >= innerWidth || y >= innerHeight) return outside();
  document.documentElement.toggleAttribute("data-copy", e.ctrlKey);
  follow(x, y);
  hover(x, y);
}
function follow(x, y) {
  carry.x = x;
  carry.y = y;
  carry.layer.style.transform = `translate(${x - carry.x0}px, ${y - carry.y0}px)`;
  carry.layer.classList.remove("off");
}
/** Past the edge of the window Windows drags. It tells us when the files come back in. */
function outside() {
  const c = carry;
  c.outside = true;
  c.layer.classList.add("off");
  leave();
  backend.call("drag", { paths: c.paths }).catch(fail).finally(() => { if (carry === c) { load_ = null; leave(); c.layer.remove(); carry = null; } if (view?.columns) branch(); refresh(); });
}
addEventListener("keydown", e => { if (carry && e.key === "Escape") { e.preventDefault(); e.stopPropagation(); back(); } }, true);

/** Nothing happens: the pictures fly home, also from another folder. */
async function back() {
  const c = carry;
  carry = load_ = null;
  leave();
  document.documentElement.removeAttribute("data-drag");
  if (view?.columns) branch();
  if (!same(c.from, tab().at)) { c.layer.remove(); return go(c.from, -1); }
  await run(c.layer, [{}, { transform: "none", opacity: .5 }], { duration: 300, easing: EASE, fill: "forwards" }).finished;
  c.layer.remove();
}
async function put(x, y) {
  const c = carry, t = target(x, y), paths = c.paths;
  if (!t || t.to && same(t.to, c.from) && !free(view) && !document.documentElement.hasAttribute("data-copy")) return back();
  carry = load_ = null;
  leave();
  document.documentElement.removeAttribute("data-drag");
  return drop(t, x, y, paths, c);
}
/** Where icons stay where they are put. */
const free = v => !!v?.files?.free;

/** The drop itself. `c`: what we know about our own files. */
async function drop(t, x, y, paths, c) {
  const inward = () => { if (c) run(c.layer, [{}, { opacity: 0, scale: .4 }], { duration: 200, easing: "ease-in", fill: "forwards" }).finished.finally(() => c.layer.remove()); };
  if (c) c.layer.style.transformOrigin = `${c.x0}px ${c.y0}px`;
  if (t.pin != null) { inward(); await pin(paths, t.pin); return toast(tr("pinnedNow", paths.map(base).join(", "))); }
  if (t.to === "bin") { inward(); return trash(c?.items ?? paths.map(p => ({ n: base(p), p, k: p, d: false }))); }
  const here = t.el === $("stage"), f = here && free(view) ? view.files : null;
  const r = f?.canvas.getBoundingClientRect(), at = tab().at, off = paths.map((_, n) => c?.off[n] ?? drift(n));
  const spots = f && off.map(([a, b]) => [x + a - r.left, y + b - r.top]);
  const moves = await backend.call("drop_moves", { from: paths[0], to: t.to });
  if (f && moves && c && same(c.from, at) && view.files === f) {
    f.land(c.items.map((i, n) => [i.n, ...spots[n]]), true);
    c.layer.remove();
    return;
  }
  if (here) c?.layer.remove(); else inward();
  // The new ones get their places before they are shown.
  await bring(moves ? "move" : "copy", paths, t.to, f && (done => { if (view.files === f && same(at, tab().at)) f.land(done.map((p, n) => [base(p), ...spots[n] ?? spots.at(-1)])); }));
  if (view?.columns) branch();
}

function leave() {
  document.querySelector(".into")?.classList.remove("into");
  $("line")?.remove();
  clearTimeout(spring.wait);
  spring.el = null;
  cancelAnimationFrame(edge.more);
  if (!carry) for (const a of ["data-drag", "data-copy"]) document.documentElement.removeAttribute(a);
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
  // Between icons is the place itself, not the nearest folder.
  const d = e?.closest(".cell") && view.files?.mode === "icons" && !e.closest(".hug, .name") ? null : e?.closest("[data-drop]");
  if (d && !(load_?.paths ?? []).some(p => same(p, d.dataset.drop))) return { to: d.dataset.drop, el: d };
  if (e?.closest("#stage") && tab().at === "bin") return { to: "bin", el: $("stage") };
  const col = e?.closest(".column")?.col;
  if (col?.files) return { to: col.at, el: col.el };
  if (view?.columns) return null;
  if (e?.closest("#stage") && isPath(tab().at) && !view.found) return { to: tab().at, el: $("stage") };
  return null;
}
/** The place itself, not a folder in it. */
const whole = t => t?.el === $("stage") || !!t?.el?.col;
/** Shows where the files would go. */
function hover(x, y) {
  const t = load_ && target(x, y), old = document.querySelector(".into");
  // In their own place files only change where they lie.
  const mark = carry && whole(t) && same(carry.from, t.to) ? null : t?.el;
  if (old !== mark) { old?.classList.remove("into"); mark?.classList.add("into"); }
  if (t?.pin != null) {
    const line = $("line") ?? el("i", { id: "line" }), last = t.rows.at(-1), r = t.rows[t.pin] ?? last, n = $("nav").getBoundingClientRect(), b = r?.getBoundingClientRect() ?? n;
    if (!line.isConnected) $("nav").append(line);
    line.style.transform = `translateY(${(t.rows[t.pin] ? b.top : b.bottom) - n.top + $("nav").scrollTop - 1}px)`;
  } else $("line")?.remove();
  spring(t?.to && t.to !== "bin" && !whole(t) ? t : null, x, y);
  edge(x, y);
}
/** A folder under resting files blinks and opens. */
function spring(t, x, y) {
  spring.at = [x, y];
  if (spring.el === (t?.el ?? null)) return;
  clearTimeout(spring.wait);
  spring.el = t?.el ?? null;
  if (!t || same(t.to, tab().at)) return;
  spring.wait = setTimeout(async () => {
    await run(t.el, [1, .35, 1, .35, 1].map(opacity => ({ opacity })), { duration: 360 }).finished;
    if (spring.el !== t.el || !load_) return;
    await go(t.to, t.el.closest(".cell") ? 1 : null);
    spring.el = null;
    if (load_) hover(...spring.at);
  }, 750);
}
/** Near an edge the files scroll. Where icons lie freely, there is always more room to the right and below. */
function edge(x, y) {
  cancelAnimationFrame(edge.more);
  const wrap = view?.columns && view.el, f = wrap ? document.elementFromPoint(x, y)?.closest(".column")?.col?.files : view?.files;
  if (!f) return;
  const b = (wrap || f.box).getBoundingClientRect(), near = (p, a, z) => p < a || p > z ? 0 : p < a + 36 ? p - a - 36 : p > z - 36 ? p - z + 36 : 0;
  if (x < b.left || x > b.right || y < b.top || y > b.bottom) return;
  const dx = near(x, b.left, b.right) / 3, dy = near(y, b.top + (f.mode === "list" && !wrap ? 30 : 0), b.bottom) / 3;
  if (!dx && !dy) return;
  edge.more = requestAnimationFrame(() => {
    if (!load_ || !f.box.isConnected) return;
    if (f.free) f.grow(dx > 0 ? f.box.scrollLeft + f.box.clientWidth + dx : 0, dy > 0 ? f.box.scrollTop + f.box.clientHeight + dy : 0);
    (wrap || f.box).scrollLeft += dx;
    f.box.scrollTop += dy;
    hover(x, y);
  });
}

// Files from other programs, and ours after they were outside. Windows tells us where they are.
backend.onDrop(async d => {
  if (d.type === "enter") {
    const l = load_ = { paths: d.paths, dirs: carry ? carry.items.every(i => i.d) : false };
    document.documentElement.setAttribute("data-drag", "");
    if (!carry) l.dirs = (await Promise.all(d.paths.slice(0, 20).map(path => backend.call("what", { path })))).every(w => w === "folder");
    return;
  }
  if (d.type === "leave") { load_ = null; carry?.layer.classList.add("off"); return leave(); }
  if (d.type !== "drop") { if (carry) follow(d.x, d.y); return hover(d.x, d.y); }
  const paths = load_?.paths ?? d.paths, t = load_ && target(d.x, d.y), c = carry;
  if (c) follow(d.x, d.y);
  carry = load_ = null;
  leave();
  if (t) return drop(t, d.x, d.y, paths, c);
  c?.layer.remove();
});
