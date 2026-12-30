"use strict";
// The window: the picture on its table, tools, the way back, copying and saving.

Object.assign(ICONS, {
  // Lucide, ISC licence, as the others in icons.js
  move: "M13.97 15.76a3 3 0 0 1 1.8-1.8l5.71-2.08a1 1 0 0 0-.1-1.8l-17-7a1 1 0 0 0-1.3 1.3l7 17a1 1 0 0 0 1.86-.04z", arrow: "M13 5h6v6 M19 5 5 19",
  box: "M5 5h14a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2z", oval: "M2 12a10 8 0 1 0 20 0a10 8 0 1 0-20 0z",
  pen: "M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z M15 5l4 4",
  marker: "M9 11l-6 6v3h9l3-3 M22 12l-4.6 4.6a2 2 0 0 1-2.8 0l-5.2-5.2a2 2 0 0 1 0-2.8L14 4", type: "M12 4v16 M4 7V5a1 1 0 0 1 1-1h14a1 1 0 0 1 1 1v2 M9 20h6",
  number: "M2 12a10 10 0 1 0 20 0a10 10 0 1 0-20 0z M10 9.4 12.4 8v8", crop: "M6 2v14a2 2 0 0 0 2 2h14 M18 22V8a2 2 0 0 0-2-2H2",
  blur: "M12 22a7 7 0 0 0 7-7c0-2-1-3.9-3-5.5s-3.5-4-4-6.5c-.5 2.5-2 4.9-4 6.5S5 13 5 15a7 7 0 0 0 7 7",
  redo: "M15 14l5-5-5-5 M20 9H9.5A5.5 5.5 0 0 0 4 14.5 5.5 5.5 0 0 0 9.5 20H13",
  read: "M3 7V5a2 2 0 0 1 2-2h2 M17 3h2a2 2 0 0 1 2 2v2 M21 17v2a2 2 0 0 1-2 2h-2 M7 21H5a2 2 0 0 1-2-2v-2 M7 8h8 M7 12h10 M7 16h6",
  save: "M12 15V3 M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4 M7 10l5 5 5-5",
});

const root = document.documentElement, table = $("table"), sheet = $("sheet"), over = $("over"), canvas = sheet.firstElementChild;
const TOOLS = ["move", "arrow", "box", "oval", "pen", "marker", "type", "number", "blur", "crop"], KEYS = { v: "move", a: "arrow", r: "box", o: "oval", p: "pen", h: "marker", t: "type", n: "number", b: "blur", c: "crop" };
const PLAIN = { c: "red", w: 1 };
/** Colour and thickness of each tool, kept for the next time. */
let own = {};
try { own = JSON.parse(localStorage.own ?? "{}"); } catch { /* as new */ }
const last = k => ({ ...PLAIN, ...(k === "marker" && { c: "yellow" }), ...own[k] });

let picture, g, k = 1, dark, tool = "arrow";
/** What is on the picture. Never changed in place, so the way back is a list of them. */
let doc = { marks: [], crop: null }, filed = doc, kept = doc, past = [], future = [];
let chosen = -1, view = { z: 1, x: 0, y: 0 }, fitted = true, editing = null, cropping = null, held = null;

// Drawing

let frame = 0;
function draw() {
  frame ||= requestAnimationFrame(() => {
    frame = 0;
    paint(g, picture, editing ? doc.marks.filter(m => m !== editing.of) : doc.marks, k, dark);
    outline();
  });
}
const whole = () => [0, 0, picture.width, picture.height];
/** The part on show. */
const part = () => cropping ? whole() : doc.crop ?? whole();
const out = ([x, y]) => [view.x + x * view.z, view.y + y * view.z];
const into = e => { const r = table.getBoundingClientRect(); return [(e.clientX - r.left - view.x) / view.z, (e.clientY - r.top - view.y) / view.z]; };
/** Corners of a mark that can be pulled: [place, name, cursor]. */
function grips(m) {
  if (m.k === "arrow") return [[m.a, "a", "grab"], [m.b, "b", "grab"]];
  if (!TWO.includes(m.k)) return [];
  const [a, b] = [m.a, m.b], lean = (b[0] > a[0]) === (b[1] > a[1]);
  return [[a, "a", lean ? "nwse-resize" : "nesw-resize"], [b, "b", lean ? "nwse-resize" : "nesw-resize"], [[b[0], a[1]], "ba", lean ? "nesw-resize" : "nwse-resize"], [[a[0], b[1]], "ab", lean ? "nesw-resize" : "nwse-resize"]];
}
const SIDES = [["l", "t", "nwse-resize"], ["r", "b", "nwse-resize"], ["r", "t", "nesw-resize"], ["l", "b", "nesw-resize"], ["l", "", "ew-resize"], ["r", "", "ew-resize"], ["", "t", "ns-resize"], ["", "b", "ns-resize"]];
const cropGrips = ([l, t, r, b]) => SIDES.map(([x, y, c]) => [[x ? { l, r }[x] : (l + r) / 2, y ? { t, b }[y] : (t + b) / 2], x + y, c]);
function outline() {
  const kids = [], dot = p => { const [x, y] = out(p); return shape("circle", { cx: x, cy: y, r: 5.5, class: "grip" }); };
  const rect = ([l, t, r, b], cls, rx = 0) => { const [x, y] = out([l, t]); return shape("rect", { x, y, width: Math.max(0, (r - l) * view.z), height: Math.max(0, (b - t) * view.z), rx, class: cls }); };
  if (cropping) {
    const [l, t] = out(cropping), [r, b] = out([cropping[2], cropping[3]]), [L, T] = out([0, 0]), [R, B] = out([picture.width, picture.height]);
    kids.push(shape("path", { class: "shade", "fill-rule": "evenodd", d: `M${L} ${T}H${R}V${B}H${L}zM${l} ${t}V${b}H${r}V${t}z` }), rect(cropping, "cropline"));
    for (const n of [1, 2]) kids.push(shape("path", { class: "third", d: `M${l + (r - l) * n / 3} ${t}V${b}M${l} ${t + (b - t) * n / 3}H${r}` }));
    kids.push(...cropGrips(cropping).map(q => dot(q[0])));
  } else if (tool === "read" && read.all) {
    const [from, to] = read.range();
    read.words.forEach((w, n) => kids.push(rect([w.r[0] - 2 * k, w.r[1] - 2 * k, w.r[0] + w.r[2] + 2 * k, w.r[1] + w.r[3] + 2 * k], "word" + (n >= from && n <= to ? " on" : ""), 3)));
  } else if (doc.marks[chosen] && !editing) {
    const m = doc.marks[chosen];
    if (m.k !== "arrow") { const [l, t, r, b] = bounds(m, k), n = m.k === "blur" ? 0 : 4 / view.z; kids.push(rect([l - n, t - n, r + n, b + n], "chosen", 5)); }
    kids.push(...grips(m).map(q => dot(q[0])));
  }
  over.replaceChildren(...kids);
}

// The view

const dpr = () => devicePixelRatio;
/** `glide`: the way there is seen. */
function place(glide) {
  const [l, t, r, b] = part(), { z, x, y } = view, u = $("under");
  for (const e of [sheet, u, over]) e.classList.toggle("glide", !!glide && !calm.matches);
  sheet.style.transform = `translate(${x}px, ${y}px) scale(${z})`;
  sheet.style.clipPath = `inset(${t}px ${picture.width - r}px ${picture.height - b}px ${l}px)`;
  Object.assign(u.style, { left: x + l * z + "px", top: y + t * z + "px", width: (r - l) * z + "px", height: (b - t) * z + "px" });
  clearTimeout(place.wait);
  if (glide && !calm.matches) place.wait = setTimeout(() => { for (const e of [sheet, u, over]) e.classList.remove("glide"); outline(); }, 330);
  sheet.toggleAttribute("data-near", z * dpr() >= 3);
  if (editing) lay();
  outline();
  const s = $("percent");
  if (s) s.textContent = Math.round(z * dpr() * 100) + " %";
}
/** The room for the picture; the bar at the bottom keeps its place. */
const space = () => ({ w: table.clientWidth, h: table.clientHeight - 74 });
function fit(glide) {
  const [l, t, r, b] = part(), { w, h } = space();
  const z = Math.min(1 / dpr(), Math.max(.02, Math.min((w - 44) / (r - l), (h - 32) / (b - t))));
  // Whole pixels, so an unchanged picture stays sharp.
  const even = v => Math.round(v * dpr()) / dpr();
  view = { z, x: even((w - (r - l) * z) / 2 - l * z), y: even((h - (b - t) * z) / 2 + 4 - t * z) };
  fitted = true;
  place(glide);
}
/** Not farther than to the edge of the room, and in the middle when there is more room than picture. */
function hold(v) {
  const [l, t, r, b] = part(), { w, h } = space(), one = (at, from, to, room) => {
    const n = (to - from) * v.z;
    return n <= room - 24 ? (room - n) / 2 - from * v.z : Math.min(24 - from * v.z, Math.max(room - 24 - to * v.z, at));
  };
  return { z: v.z, x: one(v.x, l, r, w), y: one(v.y, t, b, h) };
}
function zoom(z, at, glide) {
  const { w, h } = space(), [ax, ay] = at ?? [w / 2, h / 2], [px, py] = [(ax - view.x) / view.z, (ay - view.y) / view.z];
  z = Math.max(Math.min(.1, view.z), Math.min(16 / dpr(), z));
  view = hold({ z, x: ax - px * z, y: ay - py * z });
  fitted = false;
  place(glide);
}

// The way back

function buttons() {
  $("undo").disabled = !past.length;
  $("redo").disabled = !future.length;
}
function set(next, before = doc) {
  if (next === before) return;
  past.push(before);
  if (past.length > 200) past.shift();
  future = [];
  doc = next;
  buttons();
  draw();
}
function step(from, to) {
  endText();
  if (!from.length) return;
  const crop = doc.crop;
  to.push(doc);
  doc = from.pop();
  chosen = -1;
  if (cropping) cropping = doc.crop ?? whole();
  buttons();
  tools();
  if (doc.crop !== crop) fit(true);
  draw();
}
const undo = () => step(past, future), redo = () => step(future, past);
const change = (n, m) => ({ ...doc, marks: doc.marks.map((q, i) => i === n ? m : q) });
function remove() {
  if (!doc.marks[chosen]) return;
  const n = chosen;
  chosen = -1;
  set({ ...doc, marks: doc.marks.filter((_, i) => i !== n) });
  tools();
}

// Text on the picture

function lay() {
  const { box, m } = editing, q = measure(m, k), [x, y] = out(m.a), s = q.s * view.z;
  Object.assign(box.style, { left: x + "px", top: y + "px", fontSize: s + "px", color: COLOURS[m.c], webkitTextStroke: `${s * .17}px ${against(m.c)}`, width: Math.max(q.w * view.z, s) + s * .5 + "px", height: q.h * view.z + "px" });
}
/** `of`: the text that is changed, else a new one at `a`. */
function startText(a, of) {
  endText();
  const m = of ?? { k: "type", ...last("type"), a: [a[0], a[1] - size.type(last("type").w, k) * .62], t: "" };
  const box = el("textarea", { id: "typing", spellcheck: "false", rows: 1, "aria-label": tr("type") });
  box.value = m.t;
  editing = { box, m: { ...m }, of };
  box.addEventListener("input", () => { editing.m.t = box.value; lay(); });
  box.addEventListener("pointerdown", e => e.stopPropagation());
  box.addEventListener("keydown", e => { e.stopPropagation(); if (e.key === "Escape" || e.key === "Enter" && e.ctrlKey) { e.preventDefault(); endText(); table.focus(); } });
  table.append(box);
  lay();
  draw();
  tools();
  // The press that made it would take the focus again.
  setTimeout(() => { box.focus(); box.setSelectionRange(box.value.length, box.value.length); });
}
function endText() {
  if (!editing) return;
  const { box, m, of } = editing, at = of ? doc.marks.indexOf(of) : -1;
  editing = null;
  box.remove();
  m.t = m.t.replace(/\s+$/, "");
  if (nothing(m, k)) { if (of) { chosen = -1; set({ ...doc, marks: doc.marks.filter(q => q !== of) }); } }
  else if (!of) {
    // Written over the edge, it moves back in as far as it fits.
    const [l, t, r, b] = doc.crop ?? whole(), q = measure(m, k), one = (at, n, from, to) => Math.max(from, Math.min(at, to - n));
    m.a = [one(m.a[0], q.w + q.s * .1, l, r), one(m.a[1], q.h, t, b)];
    set({ ...doc, marks: [...doc.marks, m] }); chosen = doc.marks.length - 1;
  } else { chosen = at; if (JSON.stringify(m) !== JSON.stringify(of)) set(change(at, m)); }
  draw();
  tools();
}

// The pointer

const near = () => 7 / view.z;
const gripAt = (list, p) => list.find(q => Math.hypot(q[0][0] - p[0], q[0][1] - p[1]) < 11 / view.z);
const inside = ([l, t, r, b], p) => p[0] > l && p[0] < r && p[1] > t && p[1] < b;
function under(p) {
  const m = doc.marks[chosen];
  if (cropping) { const q = gripAt(cropGrips(cropping), p); return q ? { grip: q[1], cursor: q[2] } : inside(cropping, p) && JSON.stringify(cropping) !== JSON.stringify(whole()) ? { body: true, cursor: "move" } : null; }
  if (m) { const q = gripAt(grips(m), p); if (q) return { n: chosen, grip: q[1], cursor: q[2] }; if (hits(m, p, k, near())) return { n: chosen, cursor: "move" }; }
  if (tool !== "move" && tool !== "type") return null;
  for (let n = doc.marks.length - 1; n >= 0; n--) if ((tool === "move" || doc.marks[n].k === "type") && hits(doc.marks[n], p, k, near())) return { n, cursor: "move" };
  return null;
}
const loose = () => { const [l, t, r, b] = part(), { w, h } = space(); return (r - l) * view.z > w - 24 || (b - t) * view.z > h - 24; };
let space_ = false;
const cursor = p => { table.style.cursor = held?.pan ? "grabbing" : space_ ? "grab" : p && under(p)?.cursor || { move: loose() ? "grab" : "default", type: "text", read: "text" }[tool] || "crosshair"; };

table.addEventListener("pointerdown", e => {
  if (e.button > 1 || !picture || held) return;
  const p = into(e), typing = !!editing;
  endText();
  table.focus({ preventScroll: true });
  table.setPointerCapture(e.pointerId);
  const start = { p, x: e.clientX, y: e.clientY, before: doc, view };
  if (e.button === 1 || space_) { e.preventDefault(); held = { ...start, pan: true }; return cursor(); }
  const u = under(p);
  if (cropping) held = u?.grip ? { ...start, crop: u.grip, from: cropping } : u ? { ...start, slide: true, from: cropping } : { ...start, crop: "new", from: cropping };
  else if (tool === "read") { held = { ...start, read: true }; read.start(p); }
  else if (u) { chosen = u.n; held = { ...start, n: u.n, grip: u.grip, m: doc.marks[u.n] }; tools(); }
  else if (tool === "move") { chosen = -1; held = { ...start, pan: true }; tools(); }
  else if (tool === "type") { if (chosen >= 0 || typing) { chosen = -1; tools(); } if (!typing) held = { ...start, type: true }; }
  else {
    const o = { k: tool, ...last(tool) };
    const m = tool === "number" ? { ...o, a: p, n: Math.max(0, ...doc.marks.map(q => q.n ?? 0)) + 1 } : TWO.includes(tool) ? { ...o, a: p, b: p, ...(tool === "blur" && { seed: Math.random() * 2 ** 32 >>> 0 }) } : { ...o, p: [p] };
    doc = { ...doc, marks: [...doc.marks, m] };
    chosen = -1;
    held = { ...start, n: doc.marks.length - 1, fresh: true, grip: "b", m };
  }
  draw();
  cursor(p);
});
table.addEventListener("pointermove", e => {
  if (!picture) return;
  const p = into(e), h = held;
  if (!h) return cursor(p);
  const [dx, dy] = [p[0] - h.p[0], p[1] - h.p[1]], [W, H] = [picture.width, picture.height];
  if (h.pan) { view = hold({ ...h.view, x: h.view.x + e.clientX - h.x, y: h.view.y + e.clientY - h.y }); if (loose()) fitted = false; return place(); }
  if (h.read) return read.move(p);
  if (h.type) return;
  if (h.slide) { const [l, t, r, b] = h.from, x = Math.max(-l, Math.min(W - r, Math.round(dx))), y = Math.max(-t, Math.min(H - b, Math.round(dy))); cropping = [l + x, t + y, r + x, b + y]; return draw(); }
  if (h.crop) {
    const c = [Math.max(0, Math.min(W, Math.round(p[0]))), Math.max(0, Math.min(H, Math.round(p[1])))];
    let [l, t, r, b] = h.from;
    if (h.crop === "new") {
      if (Math.hypot(e.clientX - h.x, e.clientY - h.y) < 5) return;
      const s = [Math.max(0, Math.min(W, Math.round(h.p[0]))), Math.max(0, Math.min(H, Math.round(h.p[1])))];
      [l, t, r, b] = [s[0], s[1], c[0], c[1]];
    } else {
      if (h.crop.includes("l")) l = c[0]; if (h.crop.includes("r")) r = c[0]; if (h.crop.includes("t")) t = c[1]; if (h.crop.includes("b")) b = c[1];
    }
    [l, r] = [Math.min(l, r), Math.max(l, r)]; [t, b] = [Math.min(t, b), Math.max(t, b)];
    const n = Math.min(8, W, H);
    if (r - l < n) { r = Math.min(W, l + n); l = r - n; }
    if (b - t < n) { b = Math.min(H, t + n); t = b - n; }
    cropping = [l, t, r, b];
    return draw();
  }
  let m = h.m;
  if (h.fresh && m.p) {
    const q = doc.marks[h.n].p, z = q.at(-1);
    if (Math.hypot(p[0] - z[0], p[1] - z[1]) < 1.5 / view.z) return;
    m = { ...m, p: e.shiftKey ? [q[0], tool === "marker" ? [p[0], q[0][1]] : straight("arrow", q[0], p)] : [...q, p] };
  } else if (h.grip && TWO.includes(m.k)) {
    // The corner opposite to the one in the hand stays.
    const q = { a: [m.b, m.a], b: [m.a, m.b], ba: [[m.a[0], m.b[1]], [m.b[0], m.a[1]]], ab: [[m.b[0], m.a[1]], [m.a[0], m.b[1]]] }[h.grip][0], c = e.shiftKey ? straight(m.k, q, p) : p;
    m = h.grip === "a" && m.k === "arrow" ? { ...m, a: c } : { ...m, a: q, b: c };
  } else m = moved(m, dx, dy);
  doc = { ...doc, marks: doc.marks.map((q, i) => i === h.n ? m : q) };
  draw();
});
function letGo(e) {
  const h = held;
  if (!h) return;
  held = null;
  if (h.type && e.type === "pointerup") startText(h.p);
  else if (h.n != null) {
    const m = doc.marks[h.n], now = doc, still = Math.hypot(e.clientX - h.x, e.clientY - h.y) < 3;
    doc = h.before;
    if (h.fresh && nothing(m, k)) chosen = -1;
    else if (h.fresh || !still) { set(now, h.before); chosen = m.p && h.fresh ? -1 : h.n; }
    tools();
  }
  draw();
  if (e.clientX != null) cursor(into(e));
}
table.addEventListener("pointerup", letGo);
table.addEventListener("pointercancel", letGo);
table.addEventListener("dblclick", e => {
  const p = into(e), n = doc.marks.findLastIndex(m => m.k === "type" && hits(m, p, k, near()));
  if (cropping && inside(cropping, p)) return choose("move");
  if (n >= 0 && !editing && tool !== "read") startText(null, doc.marks[n]);
});
table.addEventListener("wheel", e => {
  e.preventDefault();
  const r = table.getBoundingClientRect();
  if (e.ctrlKey) return zoom(view.z * Math.exp(-Math.max(-120, Math.min(120, e.deltaY)) * .0022), [e.clientX - r.left, e.clientY - r.top]);
  if (!loose()) return;
  const [x, y] = e.shiftKey ? [e.deltaY, 0] : [e.deltaX, e.deltaY];
  view = hold({ ...view, x: view.x - x, y: view.y - y });
  place();
}, { passive: false });

// Tools at the bottom

function choose(t) {
  endText();
  if (t === tool) return;
  const before = tool;
  tool = t;
  chosen = -1;
  if (before === "crop") {
    const c = cropping, all = JSON.stringify(c) === JSON.stringify(whole());
    cropping = null;
    if (JSON.stringify(c) !== JSON.stringify(doc.crop ?? whole())) set({ ...doc, crop: all ? null : c });
    if (t !== "crop") fit(true);
  }
  if (t === "crop") { cropping = doc.crop ?? whole(); fit(true); }
  if (before === "read") read.shut();
  if (t === "read") read.open();
  tools();
  draw();
  cursor();
}
/** The mark whose colour and thickness are shown: the chosen one, else the next. */
const current = () => editing?.m ?? doc.marks[chosen] ?? (["move", "read", "crop"].includes(tool) ? null : { k: tool, ...last(tool) });
function style(v) {
  const m = current();
  if (!m) return;
  own[m.k] = { ...last(m.k), ...v };
  try { localStorage.own = JSON.stringify(own); } catch { /* only for this time */ }
  if (editing) { Object.assign(editing.m, v); lay(); editing.box.focus(); }
  else if (doc.marks[chosen]) set(change(chosen, { ...m, ...v }));
  tools();
}
const button = (i, name, on, act, key) => el("button", { class: "tool", title: tr(name) + (key ? ` (${key.toUpperCase()})` : ""), "aria-label": tr(name), "aria-pressed": String(!!on), "data-tool": name, onclick: act }, icon(i));
function tools() {
  if (!tools.made) {
    tools.made = true;
    const key = Object.fromEntries(Object.entries(KEYS).map(([a, b]) => [b, a]));
    $("bar").append(el("div", { class: "set" }, el("i", { class: "on" }), ...TOOLS.map(t => button(t, t, false, () => choose(t), key[t]))), el("div", { class: "side" }, el("div", { class: "in style" }), el("div", { class: "in cropped" })));
    $("bar").lastChild.firstChild.append(el("hr"), ...Object.keys(COLOURS).map(c => el("button", { class: "colour", title: tr(c), "aria-label": tr(c), "data-c": c, style: `--c:${COLOURS[c]}`, onclick: () => style({ c }) }, el("i"))), el("hr"),
      ...["thin", "medium", "thick"].map((n, w) => el("button", { class: "width", title: tr(n), "aria-label": tr(n), "data-w": w, onclick: () => style({ w }) }, el("i"))));
    $("bar").lastChild.lastChild.append(el("hr"), el("button", { class: "gbtn", onclick: () => { cropping = whole(); draw(); } }, tr("cropAll")), el("button", { class: "gbtn", id: "cropped", onclick: () => choose("move") }, tr("cropDone")));
  }
  const bar = $("bar"), m = current(), at = TOOLS.indexOf(tool);
  for (const b of bar.querySelectorAll(".tool")) b.setAttribute("aria-pressed", String(b.dataset.tool === tool));
  bar.style.setProperty("--at", Math.max(0, at));
  bar.firstChild.classList.toggle("none", at < 0);
  for (const b of bar.querySelectorAll(".colour")) b.setAttribute("aria-pressed", String(b.dataset.c === m?.c));
  for (const b of bar.querySelectorAll(".width")) b.setAttribute("aria-pressed", String(+b.dataset.w === m?.w));
  // The second half has what the tool needs; the bar grows and shrinks to it.
  const side = bar.lastChild, show = cropping ? 1 : m ? 0 : -1;
  const plain = m?.k === "blur";
  side.firstChild.classList.toggle("plain", plain);
  [...side.children].forEach((e, n) => { e.inert = n !== show; e.classList.toggle("on", n === show); });
  side.style.width = (show < 0 ? 0 : side.children[show].scrollWidth) + "px";
}

// Text in the picture

const read = {
  all: null, words: [], from: -1, to: -1, turn: 0,
  range() { return this.from < 0 ? [0, -1] : [Math.min(this.from, this.to), Math.max(this.from, this.to)]; },
  at(p) {
    let best = -1, far = 1 / 0;
    this.words.forEach((w, n) => { const [x, y, a, b] = w.r, d = Math.hypot(Math.max(x - p[0], 0, p[0] - x - a), 2.5 * Math.max(y - p[1], 0, p[1] - y - b)); if (d < far) { far = d; best = n; } });
    return best;
  },
  start(p) { const n = this.at(p); this.first = n; this.from = this.to = -1; const w = this.words[n]; if (w && inside([w.r[0], w.r[1], w.r[0] + w.r[2], w.r[1] + w.r[3]], p)) this.from = this.to = n; this.show(); },
  move(p) { const n = this.at(p); if (n < 0) return; this.from = this.first; this.to = n; this.show(); },
  text() {
    const [a, b] = this.range();
    if (b < a) return this.all.text;
    let s = "";
    this.words.slice(a, b + 1).forEach((w, i, l) => { s += (i ? (w.line === l[i - 1].line ? " " : "\n") : "") + w.t; });
    return s;
  },
  show() { outline(); const b = $("copytext"); if (b) b.textContent = tr(this.range()[1] >= this.range()[0] ? "copyPart" : "copyText"); },
  async open() {
    root.setAttribute("data-read", "");
    $("text").inert = false;
    $("read").setAttribute("data-on", "");
    const me = ++this.turn, box = $("found");
    this.from = this.to = -1;
    if (!this.all) {
      box.replaceChildren(el("div", { class: "loading" }, el("i"), el("span", {}, tr("reading"))));
      try { const r = await backend.call("words"); if (me !== this.turn) return; this.all = r; } catch (e) { if (me !== this.turn) return; choose("move"); return fail(e); }
      this.words = this.all.lines.flatMap((l, line) => l.words.map(w => ({ ...w, line })));
    }
    const some = this.words.length > 0;
    const parts = [
      some ? el("div", { class: "words", tabindex: 0 }, this.all.text) : el("div", { class: "empty" }, icon("read"), el("span", {}, tr("noText"))),
      some && el("p", {}, tr("pickWords")),
      !this.all.slovak && sk() && el("div", { class: "card" }, el("span", {}, tr("noSlovak")), el("button", { class: "gbtn", onclick: e => this.add(e.currentTarget) }, tr("addSlovak"))),
      some && el("button", { class: "gbtn", id: "copytext", onclick: () => this.copy() }, tr("copyText")),
    ].filter(Boolean);
    box.replaceChildren(...parts);
    run(box, [{ opacity: 0 }, { opacity: 1 }], { duration: 220 });
    this.show();
  },
  shut() { this.turn++; root.removeAttribute("data-read"); $("text").inert = true; $("read").removeAttribute("data-on"); },
  async copy() {
    // Text marked in the list goes first.
    const own = String(getSelection());
    try { await backend.call("copy_text", { text: own.trim() ? own : this.text() }); toast(tr("textCopied")); } catch (e) { fail(e); }
  },
  async add(b) {
    b.disabled = true;
    const i = island(tr("adding"));
    try { if (await backend.call("add_slovak")) { toast(tr("added")); this.all = null; if (tool === "read") await this.open(); } } catch (e) { fail(e); }
    i.end();
    b.disabled = false;
  },
};

// Where it goes

/** The picture as a PNG, or null when it is as in the file. */
async function png() {
  endText();
  if (cropping) choose("move");
  if (doc === filed) return null;
  const [l, t, r, b] = doc.crop ?? whole(), c = document.createElement("canvas"), f = document.createElement("canvas");
  [f.width, f.height, c.width, c.height] = [picture.width, picture.height, r - l, b - t];
  paint(f.getContext("2d"), picture, doc.marks, k, dark);
  c.getContext("2d").drawImage(f, -l, -t);
  const blob = await new Promise(done => c.toBlob(done, "image/png"));
  if (!blob) throw "PNG";
  return new Uint8Array(await blob.arrayBuffer());
}
const file = p => p.slice(p.lastIndexOf("\\") + 1);
let busy = false;
async function finish(what) {
  if (busy) return false;
  busy = true;
  try {
    const data = await png(), now = doc, p = await backend.finish(what, data);
    if (what === "save" || what === "more") { filed = kept = now; S.path = p; S.name = file(p); title(); toast(tr("saved", S.name), [tr("show"), () => backend.call("reveal").catch(fail)]); done($("save")); }
    if (what === "copy") { kept = now; toast(tr("copied")); done($("copy")); }
    return true;
  } catch (e) { fail(e); return false; } finally { busy = false; }
}
/** The button answers with a tick. */
function done(b) {
  const i = b.querySelector(".i"), t = icon("check"), old = icon(b.id);
  i.replaceWith(t);
  run(t, [{ transform: "scale(.4)", opacity: 0 }, { transform: "none", opacity: 1 }], { duration: 300, easing: SPRING });
  clearTimeout(done[b.id]);
  done[b.id] = setTimeout(() => { b.querySelector(".i").replaceWith(old); run(old, [{ opacity: 0 }, { opacity: 1 }], { duration: 200 }); }, 1500);
}
async function leave() {
  endText();
  if (cropping) choose("move");
  if (doc !== kept && doc !== filed) {
    if (leave.asks) return;
    leave.asks = true;
    const a = await ask({ title: tr("keepQ"), text: tr("keepText"), buttons: [{ key: "drop", text: tr("drop_"), red: true }, { key: null, text: tr("stay") }, { key: "save", text: tr("save"), main: true }] });
    leave.asks = false;
    if (!a || a === "save" && !await finish("save")) return;
  }
  backend.close();
}
function more() {
  return menu.under($("more"), [
    { icon: "copy", text: tr("saveMore"), act: () => finish("more") }, { icon: "folder", text: tr("reveal"), act: () => backend.call("reveal").catch(fail) },
    S.values.drop === "1" && { icon: "send", text: tr("drop"), act: () => finish("send") }, null,
    { icon: "eye", text: tr("fit"), note: "Ctrl+0", act: () => fit(true) }, { icon: "search", text: tr("real"), note: "Ctrl+1", act: () => zoom(1 / dpr(), null, true) },
  ].filter(i => i !== false));
}

// The window

const systemDark = matchMedia("(prefers-color-scheme: dark)");
const ACCENTS = { blue: "#3478f6", purple: "#9a55a3", pink: "#e55a9c", red: "#ec5f5d", orange: "#e8883a", yellow: "#f6c844", green: "#6fb24c", gray: "#8c8c8c" };
const rgb = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16));
const vivid = h => { const c = rgb(h); return Math.max(...c) - Math.min(...c) >= .14 * 255; };
async function dress() {
  const v = S.values, theme = v.settings_theme ?? "auto";
  root.lang = lang();
  root.dataset.theme = theme === "auto" ? (systemDark.matches ? "dark" : "light") : theme;
  root.dataset.lights = v.win_buttons === "right" ? "right" : "left";
  const a = ACCENTS[v.accent] ?? (S.accent && vivid(S.accent) ? S.accent : ACCENTS.blue), [r, g, b] = rgb(a);
  root.style.setProperty("--accent", a);
  root.style.setProperty("--on", .299 * r + .587 * g + .114 * b > .7 * 255 ? "#1d1d1f" : "#fff");
  // Without a sidebar nothing of what is behind the window shows, only our own light.
  const glass = await backend.call("look", { theme, dark: root.dataset.theme === "dark" }).catch(() => false);
  root.toggleAttribute("data-glass", glass || (v.win_glass ?? "1") === "1");
}
function title() {
  const n = $("name");
  n.firstElementChild.textContent = S.name.replace(/\.[^.]+$/, "");
  n.lastElementChild.replaceChildren(`${picture?.width ?? 0} × ${picture?.height ?? 0} · `, el("span", { id: "percent" }));
}
function name(id, k, i, words) {
  const b = $(id);
  if (i) b.replaceChildren(icon(i), words ? el("span", {}, tr(k)) : "");
  b.title = tr(k);
  b.setAttribute("aria-label", tr(k));
}
for (const [id, f] of [["undo", undo], ["redo", redo], ["read", () => choose(tool === "read" ? "move" : "read")], ["pin", () => finish("pin")], ["more", more], ["save", () => finish("save")], ["copy", () => finish("copy")],
  ["min", backend.minimize], ["yellowlight", backend.minimize], ["max", backend.maximize], ["greenlight", backend.maximize], ["close", leave], ["redlight", leave]]) $(id).addEventListener("click", () => f());
addEventListener("resize", () => backend.maximized().then(m => root.toggleAttribute("data-max", m)));
for (const n of ["focus", "blur"]) addEventListener(n, () => root.toggleAttribute("data-back", !document.hasFocus()));
addEventListener("contextmenu", e => e.target.closest("textarea, .words") || e.preventDefault());
addEventListener("keydown", e => {
  if (menu.is() || document.querySelector(".veil") || !picture) return;
  const q = e.key.toLowerCase(), c = e.ctrlKey || e.metaKey;
  if (c) {
    const f = { z: () => e.shiftKey ? redo() : undo(), y: redo, s: () => finish(e.shiftKey ? "more" : "save"), c: () => tool === "read" && read.all ? read.copy() : finish("copy"), 0: () => fit(true), 1: () => zoom(1 / dpr(), null, true), "+": () => zoom(view.z * 1.3, null, true), "=": () => zoom(view.z * 1.3, null, true), "-": () => zoom(view.z / 1.3, null, true) }[q];
    if (f) { e.preventDefault(); f(); }
    return;
  }
  if (e.altKey) return;
  const m = doc.marks[chosen], way = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
  if (e.key === " ") { if (e.target.closest("button")) return; e.preventDefault(); space_ = true; cursor(); }
  else if (e.key === "Delete" || e.key === "Backspace") remove();
  else if (e.key === "Escape") { if (cropping) { cropping = doc.crop ?? whole(); choose("move"); } else if (tool === "read") choose("move"); else if (m) { chosen = -1; tools(); draw(); } else leave(); }
  else if (e.key === "Enter" && cropping) { e.preventDefault(); choose("move"); }
  else if (m && way) { e.preventDefault(); const n = e.shiftKey ? 10 : 1; set(change(chosen, moved(m, way[0] * n, way[1] * n))); }
  else if (KEYS[q]) choose(KEYS[q]);
});
addEventListener("keyup", e => { if (e.key === " ") { space_ = false; cursor(); } });

(async () => {
  try {
    S = await backend.call("state");
    title();
    for (const [id, k] of [["min", "minimize"], ["max", "maximize"], ["close", "close"], ["yellowlight", "minimize"], ["greenlight", "maximize"], ["redlight", "close"]]) name(id, k);
    for (const n of ["undo", "redo", "read", "pin", "more"]) name(n, n, n);
    for (const n of ["save", "copy"]) name(n, n, n, true);
    $("text").firstElementChild.textContent = tr("read");
    buttons();
    const font = document.fonts.load(`700 20px Inter`);
    await dress();
    backend.closing?.(leave);
    picture = await createImageBitmap(new Blob([await backend.call("picture")]));
    await font;
    [canvas.width, canvas.height] = [picture.width, picture.height];
    g = canvas.getContext("2d");
    // Lines as thick as on the screen it was taken from; a large photo gets larger ones.
    k = dpr() * Math.max(1, picture.width / (screen.width * dpr()));
    dark = darkness(picture);
    title();
    tools();
    fit();
    draw();
    new ResizeObserver(() => { if (picture) { if (fitted) fit(); else { view = hold(view); place(); } } }).observe(table);
  } catch (e) { fail(e); }
  await backend.show();
  if (S) requestAnimationFrame(() => { lens($("bar"), 23); });
  run(sheet, [{ opacity: 0 }, { opacity: 1 }], { duration: 260 });
  backend.on("changed", async () => { S = { ...S, values: (await backend.call("state")).values }; dress(); });
  systemDark.addEventListener("change", dress);
  table.focus();
})();
