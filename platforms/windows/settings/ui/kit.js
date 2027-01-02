"use strict";
/* What the pages of settings and of the first setup share. A page provides `reload` and `render`. */
const DEFAULTS = { style: "glass", lang: "auto", settings_theme: "auto", accent: "windows", music: "1", volume: "1", power: "1", headset: "1", mic: "1", sharing: "1", sounds: "glass", dock: "1", dock_pos: "bottom", dock_size: "48", dock_zoom: "1", dock_curve: "0", dock_preview: "1", dock_desktop: "1", desktop_menu: "1", bar: "1", bar_place: "corner", bar_date: "ddd dd MM", weather: "1", taskbar: "hide", block: "1", control_center: "own", tray_menus: "1", win_mac: "1", win_round: "1", win_buttons: "left", win_grow: "1", win_strip: "1", win_shift: "1", win_glass: "1", tree_scroll: "1", win_open: "normal", search_look: "mac", dock_look: "floating", tray_icons: "row", control_look: "mac", dock_bin: "1", dock_downloads: "1", dock_badges: "1", app_menu: "1", files: "1", tasks: "1", viewer: "1", text: "1", drop: "0", widgets: "1", desktop: "1", desktop_menu: "1", desktop_sort: "", search: "1", search_key: "1", search_files: "1", search_web: "1", search_clip: "1", switch: "1", switch_windows: "1", switch_look: "icons", win_return: "1", hover: "1", fullscreen_hide: "1", placement: "floating", visibility: "always", shelf_hotkey: "Win+Shift+Z", alarms: "", updates: "1", mascot: "1", opens: "active", steps: "icons", lyrics: "1", call: "1", discord_app: "", island_notify: "1", discord_notify: "1" };
const $ = id => document.getElementById(id);
const systemDark = matchMedia("(prefers-color-scheme: dark)");
let state;

const val = k => state.values[k] ?? (k === "block_top" ? (val("dock_look") === "full" ? "0" : "1") : DEFAULTS[k]);
const sk = () => (val("lang") === "auto" ? navigator.language : val("lang")).startsWith("sk");
const tr = k => TEXT[k][sk() ? 0 : 1];

/** Listeners stay on the element and look up their current function, so `morph` can replace it. */
function el(tag, props = {}, ...kids) {
  const e = document.createElement(tag);
  e.on = {};
  for (const [k, v] of Object.entries(props)) {
    if (k.startsWith("on")) {
      e.on[k.slice(2)] = v;
      e.addEventListener(k.slice(2), x => e.on[k.slice(2)]?.(x));
    } else if (v === true) e.setAttribute(k, "");
    else if (v !== false && v != null) e.setAttribute(k, v);
  }
  if (tag === "button") e.type = "button";
  e.append(...kids.filter(k => k != null));
  return e;
}

/** Makes `a` look like `b` but keeps its elements, so transitions run and focus stays. */
function morph(a, b) {
  const same = (x, y) => x && x.nodeName === y.nodeName && x.dataset?.id === y.dataset?.id && Object.keys(x.on ?? {}).join() === Object.keys(y.on ?? {}).join();
  if (a.nodeType === Node.TEXT_NODE) {
    if (a.data !== b.data) a.data = b.data;
    return;
  }
  // Placed by placeThumbs, moving by herself, and filled by the browser.
  if (a.classList.contains("thumb") || a.classList.contains("nova") || a.localName === "selectedcontent") return;
  for (const { name } of [...a.attributes]) if (!b.hasAttribute(name)) a.removeAttribute(name);
  for (const { name, value } of b.attributes) if (a.getAttribute(name) !== value) a.setAttribute(name, value);
  a.on = b.on;
  // Read now: new options move out of `b` below.
  const value = a.localName === "select" ? b.querySelector("[selected]")?.value : a.type === "range" ? b.getAttribute("value") : null;
  let at = a.firstChild;
  for (const y of [...b.childNodes]) {
    let x = at;
    while (x && !same(x, y)) x = x.nextSibling;
    if (!x) {
      a.insertBefore(y, at);
      continue;
    }
    while (at !== x) {
      const gone = at;
      at = at.nextSibling;
      gone.remove();
    }
    morph(x, y);
    at = x.nextSibling;
  }
  while (at) {
    const gone = at;
    at = at.nextSibling;
    // The light of a press goes by itself.
    if (!gone.classList?.contains("press")) gone.remove();
  }
  // Once used, a control no longer follows its attributes.
  if (value != null && a.value !== value) a.value = value;
}
const svg = (box, body) => {
  const d = new DOMParser().parseFromString(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${box} ${box}" aria-hidden="true">${body}</svg>`, "image/svg+xml");
  return document.importNode(d.documentElement, true);
};

let toastTimer;
function toast(s) {
  $("toast").textContent = s;
  $("toast").classList.add("on");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => $("toast").classList.remove("on"), 4000);
}

/** Runs a change, then shows what is really stored, also after a failure. */
async function change(name, args) {
  $("toast").classList.remove("on");
  try {
    await backend.call(name, args);
  } catch (e) {
    toast(tr("failed") + e);
  }
  await reload();
}
const set = (key, value) => change("set", { values: [[key, value],
  // Turning Mac mode on is asking for its buttons.
  ...(key === "win_mac" && value === "1" && val("win_buttons") === "off" ? [["win_buttons", "left"]] : [])] });

/** A style sets these all at once. Each stays a setting of its own. */
const LOOKS = {
  mac: { search_look: "mac", dock_look: "floating", tray_icons: "row", control_look: "mac", dock_bin: "1", dock_downloads: "1", app_menu: "1", bar_place: "corner", dock_zoom: "1", win_mac: "1", win_buttons: "left", block_top: "1" },
  windows: { search_look: "windows", dock_look: "full", tray_icons: "menu", control_look: "windows", dock_bin: "0", dock_downloads: "0", app_menu: "0", bar_place: "dock", dock_pos: "bottom", dock_zoom: "0", win_mac: "0", block_top: "0" },
};
/** The style whose looks are all in use, whatever else was changed since. */
const look = () => Object.keys(LOOKS).find(l => ["search_look", "dock_look", "tray_icons", "control_look"].every(k => val(k) === LOOKS[l][k]));

// A press, as in the file manager

/** What answers a press with light, and what of it swells a little. */
const PRESSED = "#history button, #search, .btn", SWELLS = "#history, #search";
/** Light runs out from the pointer to the edges of `e`, as if the glass had been touched there. */
function glow(e, x, y) {
  const r = e.getBoundingClientRect(), dx = x - r.left, dy = y - r.top;
  const reach = Math.hypot(Math.max(dx, r.width - dx), Math.max(dy, r.height - dy));
  const light = el("i", { class: "press", style: `--x:${dx}px;--y:${dy}px;--d:${Math.max(56, reach * 2.5)}px;--t:${Math.round(Math.min(620, 440 + reach * .6))}ms` });
  light.addEventListener("animationend", () => light.remove());
  e.append(light);
  const glass = e.closest(SWELLS);
  if (!glass) return;
  const grown = 1 + 3 / Math.max(32, glass.offsetWidth);
  glass.animate([{ scale: 1 }, { scale: grown, offset: .3, easing: "cubic-bezier(.4, 0, .3, 1)" }, { scale: 1 - (grown - 1) * .25, offset: .72, easing: "ease-out" }, { scale: 1 }], { duration: 460, easing: "cubic-bezier(.2, .6, .3, 1)" });
}
addEventListener("pointerdown", e => {
  const b = !e.button && !matchMedia("(prefers-reduced-motion: reduce)").matches && e.target.closest(PRESSED);
  if (b && !b.disabled) glow(b, e.clientX, e.clientY);
}, true);

// Controls

/** Switches can also be dragged; while held the knob is a bubble of glass. */
let pull = null;
addEventListener("pointerdown", e => {
  const b = e.button === 0 && e.target.closest?.(".sw:not(:disabled)");
  pull = b ? { b, x: e.clientX, on: b.getAttribute("aria-checked") === "true", at: null } : null;
  if (b) b.setPointerCapture(e.pointerId);
});
addEventListener("pointermove", e => {
  if (!pull) return;
  const d = e.clientX - pull.x;
  if (pull.at == null && Math.abs(d) < 4) return;
  pull.at = Math.min(1, Math.max(0, pull.on + d / 14));
  pull.b.classList.add("pulled");
  pull.b.style.setProperty("--at", pull.at);
});
for (const end of ["pointerup", "pointercancel"]) addEventListener(end, () => {
  const p = pull;
  if (!p || p.at == null) return pull = null;
  p.b.classList.remove("pulled");
  p.b.style.removeProperty("--at");
  // The click that follows a drag must not switch it again.
  setTimeout(() => { if (pull === p) pull = null; });
  if (end === "pointerup" && (p.at > .5) !== p.on) p.b.on.click();
});
addEventListener("click", e => { if (pull?.at != null) { e.stopPropagation(); e.preventDefault(); } }, true);

const toggle = (label, on, f, disabled) => el("button", { class: "sw", role: "switch", "aria-label": label, "aria-checked": String(on), disabled, onclick: () => f(!on) });

/** One choice of several; arrow keys move it, as in native controls. */
function choice(cls, item, label, key, options, now = val(key), pick = v => set(key, v)) {
  const at = options.findIndex(o => o[0] === now);
  const buttons = options.map(([v, ...kids], i) => el("button", { class: item, role: "radio", "aria-checked": String(i === at), tabindex: i === Math.max(at, 0) ? 0 : -1, "data-value": v, onclick: () => pick(v) }, ...kids));
  return el("div", {
    class: cls, role: "radiogroup", "aria-label": label,
    onkeydown: e => {
      const d = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
      if (!d) return;
      e.preventDefault();
      const all = [...e.currentTarget.querySelectorAll("button")];
      const b = all[(at + d + all.length) % all.length];
      b.focus();
      b.click();
    },
  }, ...buttons);
}
function segments(key, label, options) {
  const s = choice("seg", null, label, key, options);
  s.prepend(el("span", { class: "thumb" }));
  return s;
}
/** Puts the indicators under the chosen segments; CSS makes them glide there. */
function placeThumbs() {
  for (const t of document.querySelectorAll(".thumb")) {
    const b = t.parentElement.querySelector("[aria-checked=true]");
    if (!b) continue;
    const first = !t.style.width;
    if (first) t.style.transition = "none";
    t.style.width = b.offsetWidth + "px";
    t.style.transform = `translateX(${b.offsetLeft}px)`;
    if (first) {
      t.offsetWidth;
      t.style.transition = "";
    }
  }
}

const info = (name, note) => el("button", {
  class: "info", "aria-label": `${tr("info")}: ${name}. ${note}`, "data-tip": note,
  onmouseenter: e => showTip(e.currentTarget), onmouseleave: hideTip, onfocus: e => showTip(e.currentTarget), onblur: hideTip, onclick: e => showTip(e.currentTarget),
}, svg(12, '<circle cx="6" cy="6" r="5"/><path d="M6 5.6v2.8M6 3.5v.1"/>'));
function showTip(b) {
  const t = $("tip");
  t.textContent = b.dataset.tip;
  const r = b.getBoundingClientRect();
  const below = r.top < 90;
  t.classList.toggle("below", below);
  const x = Math.max(8, Math.min(innerWidth - t.offsetWidth - 8, r.left + r.width / 2 - t.offsetWidth / 2));
  t.style.left = x + "px";
  t.style.top = (below ? r.bottom + 8 : r.top - t.offsetHeight - 8) + "px";
  t.style.transformOrigin = `${r.left + r.width / 2 - x}px ${below ? 0 : 100}%`;
  t.classList.add("on");
}
function hideTip() {
  $("tip").classList.remove("on");
}

const row = (id, text, note, ...control) => el("div", { class: "row", "data-id": id }, el("div", { class: "l" }, el("span", { "data-id": id + "-name" }, text), note ? info(text, note) : null), ...control);
const flag = (key, id, note) => row(id, tr(id), note && tr(note), toggle(tr(id), val(key) === "1", on => set(key, on ? "1" : "0")));
/** Rows that belong to the one above them stand under it like the branches of a tree, also two deep. */
const under = (...rows) => rows.filter(Boolean).map(r => { r.deep = (r.deep ?? 0) + 1; r.classList.add("under", "deep" + r.deep); r.style.setProperty("--deep", r.deep); return r; });
/** The stem goes on past a row as long as there is another branch below. */
function branches(rows) {
  const more = [];
  for (const r of rows.filter(Boolean).reverse()) {
    const d = r.deep ?? 0;
    for (let k = 1; k <= d; k++) if (more[k]) r.classList.add("stem" + k);
    more.length = d + 1;
    if (!r.classList.contains("leaf")) more[d] = true;
  }
  return rows;
}
const card = (...rows) => el("div", { class: "card", "data-id": "card-" + (rows.find(r => r?.dataset.id)?.dataset.id ?? "") }, ...branches(rows));
const named = (id, e) => { e.dataset.id = id; return e; };
const head = (k, note) => el("h2", { "data-id": "h-" + k }, tr(k), note ? info(tr(k), tr(note)) : null);

function islandPicture(style, placement = "floating") {
  const bars = el("b", {}, ...[9, 15, 12, 17, 8].map(h => el("u", { style: `height:${h}px` })));
  return el("span", { class: `isl ${style} ${placement}` }, el("i"), "Midnight City", bars);
}

const MAC_WINDOWS = [["mac", "Mac"], ["windows", "Windows"]];
/** A pop-up menu; the browser opens, places and closes it. */
const menu = (key, label, options, now = val(key)) => el("select", { "aria-label": label, onchange: e => set(key, e.currentTarget.value) }, el("button", {}, document.createElement("selectedcontent")), ...options.map(([v, text]) => el("option", { value: v, selected: v === now }, text)));
function slider(key, label, min, max) {
  const fill = v => `--fill:${(v - min) / (max - min) * 100}%`;
  return el("input", { type: "range", min, max, step: 2, value: val(key), style: fill(val(key)), "aria-label": label, oninput: e => { e.currentTarget.style = fill(e.currentTarget.value); }, onchange: e => set(key, e.currentTarget.value) });
}
/** Today in a Windows date format. */
function sampleDate(f) {
  const d = new Date(), lang = sk() ? "sk" : "en";
  const part = o => d.toLocaleDateString(lang, o);
  const two = n => String(n).padStart(2, "0");
  const map = { dddd: part({ weekday: "long" }), ddd: part({ weekday: "short" }), dd: two(d.getDate()), d: d.getDate(), MMMM: d.toLocaleDateString(lang, { day: "numeric", month: "long" }).replace(/[\d. ]/g, ""), MMM: part({ month: "short" }), MM: two(d.getMonth() + 1), M: d.getMonth() + 1, yyyy: d.getFullYear() };
  return f.replace(/d+|M+|y+/g, m => map[m] ?? m);
}
/** Without a dock the icons have nothing to stand beside. */
const place = () => val("bar_place") === "dock" && val("dock") !== "1" ? "corner" : val("bar_place");
const DOCK = ["#3478f6", "#34c759", "#ff9500", "#af52de", "#ff3b30"];
const ACCENTS = { blue: "#3478f6", purple: "#9a55a3", pink: "#e55a9c", red: "#ec5f5d", orange: "#e8883a", yellow: "#f6c844", green: "#6fb24c", gray: "#8c8c8c" };
/** With a grey Windows color, what is on would look off, so it is blue then, as in the dock. */
const vivid = hex => { const c = [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16)); return Math.max(...c) - Math.min(...c) >= .14 * 255; };
const accent = a => ACCENTS[a] ?? (state.windows_accent && vivid(state.windows_accent) ? state.windows_accent : ACCENTS.blue);
/** Dark text on light accents such as yellow. */
function inkOn(hex) {
  const [r, g, b] = [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16) / 255);
  return 0.299 * r + 0.587 * g + 0.114 * b > 0.7 ? "#1d1d1f" : "#fff";
}

/** A small desktop with a window, light, dark or half of each. */
const desktop = t => el("span", { class: "pic mini" }, ...(t === "auto" ? ["light", "dark"] : [t]).map(c => el("span", { class: "desk " + c }, el("i"))));
/* The logo as a stone with two equal sides: thick in the middle, thin along its outline. */
const GEM = LOGO.flatMap(([color, ...n]) => {
  const side = [];
  for (let i = 0; i < n.length; i += 2) {
    const [x, y] = [n[i], n[i + 1]];
    const half = y < -.39 ? 1 + (y + .39) * .63 : (.82 - y) / 1.21;
    side.push([x, y, .5 * half * Math.sqrt(Math.max(0, 1 - (x / Math.max(half, .01)) ** 2))]);
  }
  const rgb = [1, 3, 5].map(i => parseInt(color.slice(i, i + 2), 16));
  return [[rgb, side], [rgb, side.map(([x, y, z]) => [x, y, -z])]];
});
/** The sides that face the viewer, as SVG. It turns slower while the logo can be read. */
function gemSides(now) {
  const t = now / 1100, turn = t - .32 * Math.sin(2 * t), c = Math.cos(turn), s = Math.sin(turn);
  return GEM.map(([rgb, side]) => {
    const p = side.map(([x, y, z]) => [x * c + z * s, y, z * c - x * s]);
    const [u, v] = [1, 2].map(i => p[i].map((n, k) => n - p[0][k]));
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    const mid = [0, 1, 2].map(k => p.reduce((m, q) => m + q[k], 0) / p.length);
    // Outwards is away from the middle of the stone.
    const long = Math.hypot(...n) * (n[0] * mid[0] + n[1] * mid[1] + n[2] * mid[2] < 0 ? -1 : 1);
    n = n.map(k => k / long);
    if (n[2] <= 0) return null;
    const light = 1.12 - .5 * n[0] - .3 * n[1];
    const color = `rgb(${rgb.map(k => Math.min(255, Math.round(k * light + 14))).join(" ")})`;
    return [mid[2], `<polygon points="${p.map(q => q[0].toFixed(3) + "," + q[1].toFixed(3)).join(" ")}" fill="${color}" stroke="${color}"/>`];
  }).filter(Boolean).sort((a, b) => a[0] - b[0]).map(f => f[1]).join("");
}
function gem() {
  const g = el("span", { class: "gem", "aria-hidden": "true" });
  g.innerHTML = `<svg viewBox="-1.02 -1.02 2.04 2.04">${gemSides(performance.now())}</svg>`;
  if (!gem.runs && !matchMedia("(prefers-reduced-motion: reduce)").matches) {
    gem.runs = true;
    const step = now => {
      const svg = document.querySelector(".gem svg");
      gem.runs = !!svg;
      if (!svg) return;
      svg.innerHTML = gemSides(now);
      requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  }
  return g;
}
const EASE = "cubic-bezier(.6, 0, .12, 1)";
/** Rows of the page and what else stands in it, except the cards around rows: these follow their rows. */
const parts = view => [...view.children].flatMap(c => c.classList.contains("card") && c.children.length ? [c, ...c.children] : [c]);
/** Redraws a page. What comes, goes or changes its height does so smoothly, and the rest moves along with it. */
function redraw(old, view) {
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) return morph(old, view);
  const isCard = e => e.classList.contains("card") && e.children.length > 0;
  const key = e => e.dataset.id && e.parentNode.dataset.id + "/" + e.dataset.id;
  const was = new Map(parts(old).map(e => [e, { h: e.offsetHeight, top: e.offsetTop, up: e.parentNode, prev: e.previousElementSibling, key: key(e), card: isCard(e) }]));
  morph(old, view);
  const now = parts(old);
  for (const e of now) { e.sizing?.cancel(); e.sizing = null; }
  // A row that changed its place can be a new element.
  const moved = new Map([...was].filter(([e, w]) => !e.isConnected && w.key).map(([e, w]) => [w.key, w]));
  const back = new Set(now.filter(e => !was.has(e)).map(key).filter(k => moved.has(k)));
  const gone = [...was].filter(([e, w]) => !e.isConnected && w.up.isConnected && !back.has(w.key));
  const from = e => was.get(e) ?? moved.get(key(e));
  // A list of the busiest programs that keeps its length only swaps places.
  const swaps = (e, card) => e.matches(".busy") && [...card.children].filter(x => x.matches(".busy")).length === [...was].filter(([x, w]) => w.up === card && x.matches(".busy")).length;
  // All is measured before anything moves.
  const run = [];
  for (const e of now) {
    const w = from(e), to = e.offsetHeight, top = e.offsetTop;
    // A card follows its rows, and a new card opens as a whole.
    if (isCard(e) ? w : e.parentNode !== old && !from(e.parentNode)) continue;
    if (swaps(e, e.parentNode)) {
      if (w?.top !== top) run.push(() => e.animate(w ? [{ transform: `translateY(${w.top - top}px)` }, {}] : [{ opacity: 0 }, {}], { duration: 360, easing: EASE }));
    } else if (!w || Math.abs(w.h - to) > 1) run.push(() => size(e, w ? w.h : 0, to));
  }
  const leave = gone.filter(([e, w]) => w.h && !swaps(e, w.up));
  for (const f of run) f();
  for (const [e, w] of leave) {
    let at = w.prev;
    while (at && at.parentNode !== w.up) at = was.get(at)?.prev;
    if (at) at.after(e); else w.up.prepend(e);
    e.inert = true;
    size(e, w.h, 0);
  }
}
/** Opens or closes `e` from one height to another. An inert one is leaving and goes away at the end. */
function size(e, from, to) {
  e.sizing?.cancel();
  const css = getComputedStyle(e), full = Math.max(from, to, 1);
  const at = h => ({ height: h + "px", minHeight: "0px", opacity: h ? 1 : 0, overflow: "clip", ...Object.fromEntries(["paddingTop", "paddingBottom", "marginTop", "marginBottom"].map(k => [k, h ? css[k] : "0px"])) });
  const a = e.sizing = e.animate([at(from), at(to)], { duration: Math.min(360, 320 + full / 5), easing: EASE, fill: to ? "none" : "forwards" });
  a.onfinish = () => { if (e.inert && !to) e.remove(); else if (e.sizing === a) e.sizing = null; };
}
