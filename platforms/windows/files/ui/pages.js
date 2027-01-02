"use strict";
// What stands in the window: files as icons or a list, the start page and the computer.

const ext = n => { const i = n.lastIndexOf("."); return i > 0 ? n.slice(i).toLowerCase() : ""; };
const PICTURED = new Set(".jpg .jpeg .png .gif .webp .bmp .heic .avif .tif .tiff .psd .raw .cr2 .nef .arw .dng .mp4 .mov .mkv .avi .webm .m4v .wmv .mp3 .m4a .flac .pdf .svg .3mf .stl".split(" "));
const OWN = new Set([".exe", ".lnk", ".ico", ".url", ".appref-ms", ".cur", ".msc", ".scr"]);
/** Files without a picture of their own share the icon of the first of their kind. */
const shared = new Map();
function pictureOf(it, size, tight) {
  const e = ext(it.n);
  if (it.app || OWN.has(e)) return backend.picture(it.open ?? it.p, size, true, it.m ?? 0, tight);
  if (PICTURED.has(e)) return backend.picture(it.p, size, false, it.m, tight);
  const k = e + size + !!tight;
  if (!shared.has(k)) shared.set(k, backend.picture(it.p, size, true, 0, tight));
  return shared.get(k);
}
/** The folder in the accent colour. Those Windows knows carry their sign, pressed into the front. */
function folderIcon(path) {
  const id = side?.pins.concat(KNOWN).find(p => p.path && p.path === path && TEXT[p.id])?.id;
  return shape("svg", { viewBox: "5 9 54 46", class: "folder" },
    shape("path", { class: "fb", d: "M5 15a6 6 0 0 1 6-6h12.2a6 6 0 0 1 4.3 1.8l3 3.1a4 4 0 0 0 2.9 1.2H53a6 6 0 0 1 6 6V48a7 7 0 0 1-7 7H12a7 7 0 0 1-7-7z" }),
    shape("path", { class: "ff", d: "M5 25.5a5 5 0 0 1 5-5h44a5 5 0 0 1 5 5V48a7 7 0 0 1-7 7H12a7 7 0 0 1-7-7z" }),
    shape("path", { class: "fl", d: "M5.7 27v-1.5A4.3 4.3 0 0 1 10 21.2h44a4.3 4.3 0 0 1 4.3 4.3V27" }),
    ...(id ? [shape("path", { class: "fs", d: ICONS[id], transform: "translate(21 26.500) scale(.92)" })] : []));
}
/** `tight`: the picture without empty edges, as large as it is, so that what marks it lies close to it. */
function thing(it, size, tight) {
  if (it.d) return folderIcon(it.p);
  if (it.app && !it.open) return el("span", { class: "noicon" }, icon("apps"));
  const img = el("img", { alt: "", draggable: "false", class: PICTURED.has(ext(it.n)) && !it.app ? "photo" : "" });
  img.onerror = () => img.replaceWith(el("span", { class: "noicon" }, icon("file")));
  if (tight) img.onload = () => { img.style.width = Math.min(size, img.naturalWidth / devicePixelRatio) + "px"; };
  img.src = pictureOf(it, size, tight);
  return img;
}

const COLUMNS = {
  modified: { w: 168, text: i => date(i.when ?? i.m) },
  kind: { w: 170, text: i => i.d ? tr("folder") : kinds[ext(i.n)] ?? "" },
  size: { w: 92, text: i => i.d && !i.bin ? "" : i.app && !i.s ? "" : bytes(i.s), right: true },
  why: { w: 120, text: i => tr(i.why) },
  where: { w: 220, text: i => crumbs(i.p.slice(0, i.p.lastIndexOf("\\"))).map(c => c.name).join(" › ") },
  publisher: { w: 190, text: i => i.publisher },
  version: { w: 130, text: i => i.version },
};
Object.assign(COLUMNS, { from: { w: 220, text: i => COLUMNS.where.text({ p: i.from + "\\" }) }, deleted: { w: 168, text: i => date(i.t) } });
const NAMED = { why: "sort", where: "folder" };

/** Files or programs. Only what is in view exists as elements, so a folder of 100 000 files stays quick. */
class Files {
  constructor() {
    this.head = el("div", { class: "heads", role: "row" });
    let down = null;
    this.head.addEventListener("pointerdown", e => { down = e.button ? null : this.headAt(e.clientX); });
    this.head.addEventListener("pointerup", e => { const b = down; down = null; if (b && b === this.headAt(e.clientX)) this.sort(b.dataset.by); });
    this.canvas = el("div", { class: "canvas" });
    this.box = el("div", { class: "files", tabindex: -1 }, this.head, this.canvas);
    this.cells = new Map();
    this.items = [];
    this.box.addEventListener("scroll", () => this.draw(), { passive: true });
    this.watch = new ResizeObserver(() => { if (this.box.clientWidth !== this.w) this.place(true); else this.draw(); });
    this.watch.observe(this.box);
  }
  /** `groups`: [title, number of items] in order, or null. */
  set(items, { mode, groups = null, columns, by, down, narrow = false, free = null, spots = {}, onspots }, moving) {
    const fresh = this.mode !== mode || this.icon !== prefs.icon || this.columns?.join() !== columns.join();
    Object.assign(this, { items, mode, columns, by, down, narrow, free, spots, onspots, icon: prefs.icon, groups: groups ?? [["", items.length]] });
    this.at = new Map(items.map((i, n) => [i.k, n]));
    if (fresh) { this.canvas.replaceChildren(); this.cells.clear(); }
    this.box.dataset.mode = mode;
    this.box.style.setProperty("--icon", (mode === "icons" ? prefs.icon : 20) + "px");
    this.heads();
    this.place(moving && !fresh);
  }
  heads() {
    this.head.hidden = this.mode !== "list" || this.narrow;
    this.box.classList.toggle("narrow", !!this.narrow);
    // The same buttons stay: a click is not lost when the folder is read again between down and up.
    const key = sk() + this.columns.join();
    if (this.named !== key) {
      this.named = key;
      const edge = el("i", { class: "edge", title: "",
        onpointerdown: e => { e.stopPropagation(); edge.setPointerCapture(e.pointerId); edge.from = [e.clientX, this.cw - this.others]; },
        onpointermove: e => { if (edge.from) { Files.wide = Math.max(160, Math.min(1200, edge.from[1] + e.clientX - edge.from[0])); this.place(); } },
        onpointerup: () => { edge.from = null; },
        onclick: e => e.stopPropagation(),
        // Makes room for the longest name, or fits the window again.
        ondblclick: e => { e.stopPropagation(); Files.wide = Files.wide ? 0 : this.longest(); this.place(); } });
      this.head.replaceChildren(...["name", ...this.columns].map(c => el("button", { style: `width:var(--c-${c})`, class: COLUMNS[c]?.right && "right", "data-by": c, onclick: e => { if (!e.detail) this.sort(c); } },
        c === "why" ? "" : c === "where" ? tr("folder") : TEXT[c] ? tr(c) : c === "version" ? (sk() ? "Verzia" : "Version") : sk() ? "Vydavateľ" : "Publisher", icon("down"), c === "name" && edge)));
    }
    for (const b of this.head.children) {
      const c = b.dataset.by;
      b.disabled = !!NAMED[c] || !this.by;
      if (this.by === c) b.setAttribute("aria-sort", this.down ? "descending" : "ascending"); else b.removeAttribute("aria-sort");
    }
  }
  sort(c) { sortBy(c, this.by === c ? !this.down : ["modified", "deleted", "size"].includes(c)); }
  /** The heading at a place, whatever of it lies there: its whole field counts, and so do the ends of the row. */
  headAt(x) {
    const l = [...this.head.children], b = l.find(b => x < b.getBoundingClientRect().right) ?? l.at(-1);
    return b && !b.disabled ? b : null;
  }
  longest() {
    const g = Files.pen ??= el("canvas").getContext("2d");
    g.font = "13px Inter";
    const long = [...this.items].sort((a, b) => b.n.length - a.n.length).slice(0, 30);
    return Math.max(160, Math.ceil(Math.max(0, ...long.map(i => g.measureText(i.n).width))) + 60);
  }
  /** Works out where everything lies. With `moving` what is in view glides there. */
  place(moving) {
    const w = this.w = this.box.clientWidth;
    if (!w) return;
    if (this.mode === "icons") {
      const c = Math.max(prefs.icon + 40, 104);
      this.cols = Math.max(1, Math.floor((w - 24) / c));
      // Where icons stay where they are put, a wider window does not push them apart.
      this.cw = this.free ? c : Math.min((w - 24) / this.cols, c * 1.35);
      this.ch = prefs.icon + 58;
      this.canvas.style.width = this.head.style.width = "";
    } else {
      this.cols = 1;
      this.ch = this.narrow ? 28 : 32;
      if (this.narrow) {
        this.cw = w;
        this.box.style.setProperty("--c-name", w - 34 + "px");
        this.canvas.style.width = "";
      } else {
      const others = this.others = this.columns.reduce((n, c) => n + COLUMNS[c].w, 0) + 24;
      // It fits the window until the user pulls the column wider; then the list scrolls sideways.
      const name = Math.max(Files.wide || 0, Files.wide ? 160 : 240, w - others);
      this.cw = name + others;
      for (const c of this.columns) this.box.style.setProperty("--c-" + c, COLUMNS[c].w + "px");
      this.box.style.setProperty("--c-name", name + "px");
      this.canvas.style.width = this.head.style.width = this.cw + "px";
      }
    }
    this.grid = this.free ? this.lay() : null;
    let y = this.mode === "list" ? 4 : 8, n = 0;
    this.spans = this.groups.map(([title, count]) => {
      const s = { title, start: n, count, top: y, y: y + (title ? 40 : 0) };
      n += count;
      y = s.y + Math.ceil(count / this.cols) * this.ch + (title ? 8 : 0);
      return s;
    });
    if (this.grid) {
      const [c, r] = this.grid.reduce((m, g) => [Math.max(m[0], g[0]), Math.max(m[1], g[1])], [0, 0]);
      const wide = 24 + (c + 1) * this.cw;
      this.canvas.style.width = wide > w ? wide + "px" : "";
      y = 8 + (r + 1) * this.ch;
    }
    this.canvas.style.height = y + 16 + "px";
    if (moving) { this.canvas.classList.add("moves"); clearTimeout(this.still); this.still = setTimeout(() => this.canvas.classList.remove("moves"), 380); }
    this.draw(moving);
  }
  /** The free cell nearest to a place in the grid. */
  static nearest(taken, c, r) {
    let best = null, near = Infinity;
    const a = Math.round(c), b = Math.round(r);
    for (let ring = 0; ring < 400 && ring - 1 < near; ring++) for (let x = a - ring; x <= a + ring; x++) for (let y = b - ring; y <= b + ring; y += ring && Math.abs(x - a) < ring ? 2 * ring : 1) {
      if (x < 0 || y < 0 || taken.has(x + "," + y)) continue;
      const d = Math.hypot(x - c, y - r);
      if (d < near) { near = d; best = [x, y]; }
    }
    return best ?? [a, b];
  }
  /** Column and row of each icon. What was never moved fills the cells that are free, row by row. */
  lay() {
    const out = [], rest = [], taken = new Set(), snap = this.free === "snap";
    this.items.forEach((it, i) => (Object.hasOwn(this.spots, it.n) ? out[i] = this.spots[it.n] : rest.push(i)));
    this.loose = rest.length < this.items.length;
    if (!this.loose) return rest.map(i => [i % this.cols, Math.floor(i / this.cols)]);
    if (snap) {
      // Those already in the grid keep their cells, the others look for one.
      const l = Object.keys(out).map(Number), off = i => Math.hypot(out[i][0] - Math.round(out[i][0]), out[i][1] - Math.round(out[i][1]));
      for (const i of l.sort((a, b) => off(a) - off(b))) { out[i] = Files.nearest(taken, ...out[i]); taken.add(out[i].join()); }
    } else for (const [c, r] of Object.values(out)) for (const x of [Math.floor(c), Math.ceil(c)]) for (const y of [Math.floor(r), Math.ceil(r)]) if (Math.abs(x - c) < .7 && Math.abs(y - r) < .7) taken.add(x + "," + y);
    let n = 0;
    for (const i of rest) {
      while (taken.has(n % this.cols + "," + Math.floor(n / this.cols))) n++;
      out[i] = [n % this.cols, Math.floor(n / this.cols)];
      n++;
    }
    return out;
  }
  /** Icons put down: [name, x, y] on the canvas. From then on every icon here keeps its place. `held`: they glide from the pointer. */
  land(l, held) {
    const names = new Set(l.map(i => i[0])), spots = { ...this.spots };
    // Names of files that are gone wait a while, one may come back from the bin.
    if (Object.keys(spots).length > 2 * this.items.length + 200) for (const n of Object.keys(spots)) if (!this.items.some(i => i.n === n)) delete spots[n];
    this.items.forEach((it, i) => { spots[it.n] = this.grid[i]; });
    let to = l.map(([, x, y]) => [(x - 12) / this.cw, (y - 8) / this.ch]);
    // Past the left or upper edge all of them move in together.
    const dx = Math.max(0, -Math.min(...to.map(t => t[0]))), dy = Math.max(0, -Math.min(...to.map(t => t[1])));
    to = to.map(([c, r]) => [c + dx, r + dy]);
    if (this.free === "snap") {
      const taken = new Set(this.items.filter(i => !names.has(i.n)).map(i => spots[i.n].map(Math.round).join()));
      to = to.map(t => { const s = Files.nearest(taken, ...t); taken.add(s.join()); return s; });
    }
    l.forEach(([n], i) => { spots[n] = to[i].map(v => Math.round(v * 1000) / 1000); });
    this.spots = spots;
    this.onspots(spots);
    this.canvas.classList.remove("moves");
    if (held) for (const [n, x, y] of l) {
      const it = this.items.find(i => i.n === n), e = it && this.cells.get(it.k);
      if (e) { e.style.transform = `translate(${x}px, ${y}px)`; this.canvas.append(e); }
    }
    void this.canvas.offsetWidth;
    this.place(true);
  }
  /** Makes the canvas larger while something is dragged to its edge. */
  grow(w, h) {
    if (w > this.canvas.offsetWidth) this.canvas.style.width = w + "px";
    if (h > this.canvas.offsetHeight) this.canvas.style.height = h + "px";
  }
  /** The next icon in a direction, by where they lie. */
  beside(i, key) {
    const g = this.grid, order = (a, b) => Math.round(g[a][1]) - Math.round(g[b][1]) || g[a][0] - g[b][0];
    const all = g.map((_, n) => n), ends = () => all.sort(order);
    if (key === "Home" || i < 0 || !g[i]) return ends()[0];
    if (key === "End") return ends().at(-1);
    const page = Math.max(1, Math.floor(this.box.clientHeight / this.ch) - 1), [c, r] = g[i];
    const [dx, dy] = { ArrowRight: [1, 0], ArrowLeft: [-1, 0], ArrowDown: [0, 1], ArrowUp: [0, -1], PageDown: [0, page], PageUp: [0, -page] }[key];
    let best = -1, near = Infinity;
    for (const n of all) {
      if (n === i) continue;
      const x = g[n][0] - c, y = g[n][1] - r, on = dx ? x * dx : y * Math.sign(dy), aside = Math.abs(dx ? y : x);
      if (on < .3 || dx && aside > .7) continue;
      const d = Math.abs(on - Math.abs(dx || dy)) + aside * 2.5;
      if (d < near) { near = d; best = n; }
    }
    return best;
  }
  spot(i) {
    if (this.grid) return [12 + this.grid[i][0] * this.cw, 8 + this.grid[i][1] * this.ch];
    const s = this.spans.findLast(s => s.start <= i && s.count) ?? this.spans[0];
    const n = i - s.start, row = Math.floor(n / this.cols);
    return this.mode === "icons" ? [12 + (n % this.cols) * this.cw, s.y + row * this.ch] : [0, s.y + row * this.ch];
  }
  draw(moving) {
    if (!this.spans || !this.w) return;
    const top = this.box.scrollTop - 200, end = top + this.box.clientHeight + 400;
    const seen = new Set();
    for (const s of this.spans) {
      if (!s.count || !this.grid && (s.top > end || s.y + Math.ceil(s.count / this.cols) * this.ch < top)) continue;
      if (s.title) {
        const k = "\0" + s.title;
        seen.add(k);
        let e = this.cells.get(k);
        if (!e) { this.cells.set(k, e = el("h2", {}, s.title)); this.canvas.append(e); }
        e.style.transform = `translateY(${s.top}px)`;
      }
      const a = this.grid ? 0 : Math.max(0, Math.floor((top - s.y) / this.ch)) * this.cols, b = this.grid ? s.count : Math.min(s.count, Math.ceil((end - s.y) / this.ch) * this.cols);
      for (let i = s.start + a; i < s.start + b; i++) {
        if (this.grid) { const g = 8 + this.grid[i][1] * this.ch; if (g > end || g + this.ch < top) continue; }
        const it = this.items[i];
        seen.add(it.k);
        let e = this.cells.get(it.k);
        if (e && e.it !== it && (e.it.n !== it.n || e.it.m !== it.m || e.it.s !== it.s)) { e.remove(); e = null; }
        if (!e) {
          this.cells.set(it.k, e = this.cell(it));
          this.canvas.append(e);
          if (moving) run(e, [{ opacity: 0, scale: .8 }, { opacity: 1, scale: 1 }], { duration: 300, easing: SPRING });
        }
        e.it = it;
        const [x, y] = this.spot(i);
        e.style.transform = `translate(${x}px, ${y}px)`;
        e.style.width = this.cw + "px";
        e.classList.toggle("odd", this.mode === "list" && !this.narrow && !!((i - s.start) % 2));
        this.mark(e);
      }
    }
    for (const [k, e] of this.cells) if (!seen.has(k)) {
      this.cells.delete(k);
      // What was deleted shrinks away; what was scrolled away just goes.
      if (moving && e.it && !this.at.has(k)) { e.style.pointerEvents = "none"; run(e, [{ opacity: 1, scale: 1 }, { opacity: 0, scale: .7 }], { duration: 220, easing: EASE, fill: "forwards" }).finished.finally(() => e.remove()); } else e.remove();
    }
  }
  cell(it) {
    const big = this.mode === "icons";
    const name = el("span", { class: "name" }, el("span", {}, it.n));
    const pic = el("span", { class: "pic" }, big ? el("span", { class: "hug" }, thing(it, prefs.icon, true)) : thing(it, 20));
    const e = el("div", { class: "cell" + (it.h ? " faint" : ""), "data-k": it.k, "data-drop": it.d && it.p, role: "option" });
    if (big) e.append(el("div", { class: "in" }, pic, name));
    else e.append(el("div", { class: "in" }, el("span", { class: "col", style: "width:var(--c-name)" }, pic, name), ...this.columns.map(c => el("span", { class: "col dim" + (COLUMNS[c].right ? " right" : ""), style: `width:var(--c-${c})` }, el("span", {}, COLUMNS[c].text(it)))), this.narrow && it.d && icon("forward")));
    return e;
  }
  mark(e) {
    if (!e.it) return;
    const sel = this.picked();
    e.classList.toggle("sel", sel.has(e.it.k));
    this.whole(e, this.mode === "icons" && sel.size === 1 && sel.has(e.it.k));
    e.setAttribute("aria-selected", sel.has(e.it.k));
    e.classList.toggle("cut", cut.has(e.it.p));
    e.classList.toggle("away", removing.has(e.it.remove));
  }
  /** The one selected icon shows its whole name, over what lies below it. */
  picked() { return tab().sel; }
  whole(e, on) {
    if (e.classList.contains("only") === on) return;
    const name = e.querySelector(".name"), was = name.offsetHeight;
    e.classList.toggle("only", on);
    const now = name.offsetHeight;
    if (Math.abs(now - was) < 2) return;
    // While it closes it is still above the others.
    e.classList.add("over");
    run(name, [{ height: was + "px" }, { height: now + "px" }], { duration: 260, easing: EASE }).finished.catch(() => {}).finally(() => e.classList.remove("over"));
  }
  marks() { for (const e of this.cells.values()) this.mark(e); }
  reveal(i) {
    const [x, y] = this.spot(i), top = this.mode === "list" && !this.narrow ? 34 : 0, b = this.box;
    if (y < b.scrollTop) b.scrollTop = y < this.ch ? 0 : y - 6;
    else if (y + this.ch + top > b.scrollTop + b.clientHeight) b.scrollTop = y + this.ch + top - b.clientHeight + 6;
    if (this.grid) { if (x < b.scrollLeft) b.scrollLeft = x < this.cw ? 0 : x - 6; else if (x + this.cw > b.scrollLeft + b.clientWidth) b.scrollLeft = x + this.cw - b.clientWidth + 6; }
  }
  /** Items touched by a rectangle of the canvas. */
  within(x1, y1, x2, y2) {
    if (this.grid) return this.items.filter((_, i) => { const [x, y] = this.spot(i); return x + this.cw - 8 > x1 && x + 8 < x2 && y + this.ch - 8 > y1 && y + 8 < y2; }).map(i => i.k);
    const out = [];
    for (const s of this.spans) {
      const a = Math.max(0, Math.floor((y1 - s.y) / this.ch)), b = Math.min(Math.ceil(s.count / this.cols) - 1, Math.floor((y2 - s.y) / this.ch));
      for (let r = a; r <= b; r++) for (let c = 0; c < this.cols; c++) {
        const i = s.start + r * this.cols + c;
        if (i >= s.start + s.count) break;
        const [x, y] = this.spot(i), pad = this.mode === "icons" ? 8 : 0;
        if (x + this.cw - pad > x1 && x + pad < x2 && y + this.ch - pad > y1 && y + pad < y2) out.push(this.items[i].k);
      }
    }
    return out;
  }
  gone() { this.watch.disconnect(); }
}

/** Percent used as a ring; what is nearly full turns orange, then red. */
function ring(used, size = 62) {
  const c = shape("circle", { cx: 32, cy: 32, r: 26, pathLength: 1, class: "use", "stroke-dasharray": `${Math.max(.012, used)} 1` });
  const s = shape("svg", { viewBox: "0 0 64 64", class: "gauge" + (used > .95 ? " full" : used > .88 ? " nearly" : ""), width: size }, shape("circle", { cx: 32, cy: 32, r: 26 }), c);
  run(c, [{ strokeDasharray: "0 1" }, { strokeDasharray: `${used} 1` }], { duration: 900, delay: 120, easing: EASE, fill: "backwards" });
  return el("span", { class: "gaugebox" }, s, el("b", {}, Math.round(used * 100) + " %"));
}
const driveName = d => `${d.name || tr({ disk: "disk", usb: "usb", network: "netdisk", cd: "cd" }[d.kind])} (${d.path.slice(0, 2)})`;
const placeName = o => o.kind === "network" ? tr("network") : o.name;
const goOn = (at, props = {}) => ({ ...props, "data-go": at, onclick: e => e.ctrlKey ? addTab(at) : go(at), onauxclick: e => e.button === 1 && addTab(at) });

function drives(all) {
  return el("div", { class: "drives" }, ...all.map(d => el("button", { class: "card drive", "data-drop": d.path, "data-drive": d.path, ...goOn(d.path) },
    d.ready && d.total ? ring(1 - d.free / d.total) : el("span", { class: "gaugebox none" }, icon("drive")),
    el("span", { class: "about" }, el("strong", {}, driveName(d)), el("span", {}, d.ready && d.total ? tr("free", bytes(d.free)) + bytes(d.total) : tr("notReady")),
      el("small", {}, [d.windows && tr("systemDisk"), d.ssd != null ? (d.ssd ? "SSD" : "HDD") : d.kind === "usb" && "USB", d.system].filter(Boolean).join(" · "))),
    d.ready && d.total > 0 && el("span", { class: "mapit", role: "button", title: tr("map"), onclick: e => { e.stopPropagation(); go("map:" + d.path); } }, icon("map")))));
}
const section = (title, body, more) => el("section", {}, el("h2", {}, title, more), body);

function homePage(lately) {
  const quick = el("div", { class: "quick" }, ...side.pins.filter(p => !p.gone).map(p => el("button", { class: "card tile", "data-drop": p.path || null, "data-pin": p.id, ...goOn(p.path || p.id) }, el("span", { class: "sign" }, icon(TEXT[p.id] ? p.id : "folder")), el("span", {}, pinName(p)))));
  const files = lately.length ? el("div", { class: "lately" }, ...lately.map(i => el("button", { class: "card file", title: i.p, "data-file": i.p, ondblclick: () => openItem(i), onkeydown: e => e.key === "Enter" && openItem(i) }, el("span", { class: "pic" }, thing(i, 40)), el("span", { class: "about" }, el("strong", {}, i.n), el("small", {}, tr(i.why) + " · " + date(i.when)))))) : el("p", { class: "none" }, tr("noRecents"));
  files.items = lately;
  return el("div", { class: "page" }, section(tr("quick"), quick), section(tr("lately"), files, el("button", { class: "all", ...goOn("recents") }, tr("all"), icon("forward"))), section(tr("drives"), drives(side.drives)));
}

function pcPage(pc) {
  const used = pc.memory ? 1 - pc.memory_free / pc.memory : 0;
  const h = Math.floor(pc.up / 3600), up = h >= 24 ? `${Math.floor(h / 24)} d ${h % 24} h` : h ? `${h} h ${Math.floor(pc.up % 3600 / 60)} min` : `${Math.floor(pc.up / 60)} min`;
  const fact = (i, k, v, more) => v && el("div", { class: "fact" }, icon(i), el("span", {}, el("small", {}, tr(k)), el("b", { title: v }, v)), more);
  return el("div", { class: "page" },
    el("div", { class: "card hero" }, el("div", { class: "screen" }, el("i")), el("div", { class: "about" }, el("strong", {}, pc.name), el("span", {}, pc.windows)),
      el("div", { class: "facts" }, fact("cpu", "cpu", pc.cpu.replace(/ \d+-Core Processor| Processor|\(R\)|\(TM\)/g, "")), fact("desktop", "gpu", pc.gpu), fact("memory", "memory", `${bytes(pc.memory - pc.memory_free)} / ${bytes(pc.memory)}`, el("i", { class: "bar", style: `--p:${used}` })), fact("recents", "uptime", up))),
    section(tr("drives"), drives(side.drives)),
    section(tr("places"), el("div", { class: "quick" }, ...side.others.map(o => el("button", { class: "card tile", "data-drop": o.kind === "network" ? null : o.path, ...goOn(o.path) }, el("span", { class: "sign" }, icon(o.kind)), el("span", {}, placeName(o)))))));
}

/** A large picture of a file, or the beginning of its text. */
async function preview(it) {
  if (!it || it.app) return;
  preview.at = it.k;
  const text = it.d || PICTURED.has(ext(it.n)) ? null : await backend.call("read_text", { path: it.p }).catch(() => null);
  if (preview.at !== it.k) return;
  const body = text != null ? el("pre", {}, text) : el("div", { class: "large" }, thing(it, 512));
  const box = el("div", { class: "peek glass" }, el("header", {}, el("button", { class: "round", "aria-label": tr("close"), onclick: () => preview.close() }, icon("cross")), el("strong", {}, it.n), el("button", { class: "gbtn", onclick: () => { preview.close(); it.bin ? putBack([it]) : openItem(it); } }, tr(it.bin ? "putBack" : "open"))), body,
    el("small", {}, [it.d ? tr("folder") : kinds[ext(it.n)], (!it.d || it.bin) && bytes(it.s), date(it.m)].filter(Boolean).join(" · ")));
  const old = document.querySelector(".veil.look");
  const veil = el("div", { class: "veil look", onpointerdown: e => e.target === veil && preview.close() }, box);
  document.body.append(veil);
  old?.remove();
  if (!old) {
    run(veil, [{ opacity: 0 }, { opacity: 1 }], { duration: 160 });
    run(box, [{ opacity: 0, transform: "scale(.7)" }, { opacity: 1, offset: .5 }, { opacity: 1, transform: "none" }], { duration: 340, easing: SPRING });
  }
}
preview.close = () => {
  const v = document.querySelector(".veil.look:not([inert])");
  preview.at = null;
  if (!v) return false;
  v.inert = true;
  run(v, [{ opacity: 1, transform: "none" }, { opacity: 0, transform: "scale(.96)" }], { duration: 160, easing: "ease-in", fill: "forwards" }).finished.finally(() => v.remove());
  return true;
};
