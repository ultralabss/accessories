"use strict";
const DEFAULTS = { style: "glass", lang: "auto", settings_theme: "auto", accent: "windows", music: "1", volume: "1", power: "1", headset: "1", mic: "1", sharing: "1", vpn: "1", sounds: "glass", dock: "1", dock_pos: "bottom", dock_size: "48", dock_zoom: "1", dock_preview: "1", dock_desktop: "1", desktop_menu: "1", bar: "1", bar_place: "corner", bar_date: "ddd dd MM", weather: "1", taskbar: "hide", block: "1", control_center: "own", tray_menus: "1", win_mac: "1", win_round: "1", win_buttons: "left", win_grow: "1", win_glass: "1", tree_scroll: "1", win_open: "normal", search_look: "mac", dock_look: "floating", tray_icons: "row", control_look: "mac", dock_bin: "1", dock_downloads: "1", dock_badges: "1", app_menu: "1", files: "1", drop: "0", desktop: "1", desktop_menu: "1", desktop_sort: "", search: "1", search_key: "1", search_files: "1", search_web: "1", search_clip: "1", switch: "1", switch_windows: "1", hover: "1", fullscreen_hide: "1", placement: "floating", visibility: "always", shelf_hotkey: "Win+Shift+Z", alarms: "" };
const $ = id => document.getElementById(id);
const systemDark = matchMedia("(prefers-color-scheme: dark)");
let state, page = "general", recording = false;
let past = [], future = [];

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
  // Placed by placeThumbs, and filled by the browser.
  if (a.classList.contains("thumb") || a.localName === "selectedcontent") return;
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
    gone.remove();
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
const set = (key, value) => change("set", { values: [[key, value]] });

/** A style sets these all at once. Each stays a setting of its own. */
const LOOKS = {
  mac: { search_look: "mac", dock_look: "floating", tray_icons: "row", control_look: "mac", dock_bin: "1", dock_downloads: "1", app_menu: "1", bar_place: "corner", dock_zoom: "1", win_mac: "1", block_top: "1" },
  windows: { search_look: "windows", dock_look: "full", tray_icons: "menu", control_look: "windows", dock_bin: "0", dock_downloads: "0", app_menu: "0", bar_place: "dock", dock_pos: "bottom", dock_zoom: "0", win_mac: "0", block_top: "0" },
};
/** The style whose looks are all in use, whatever else was changed since. */
const look = () => Object.keys(LOOKS).find(l => ["search_look", "dock_look", "tray_icons", "control_look"].every(k => val(k) === LOOKS[l][k]));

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
const card = (...rows) => el("div", { class: "card", "data-id": "card-" + (rows.find(r => r?.dataset.id)?.dataset.id ?? "") }, ...rows);
const named = (id, e) => { e.dataset.id = id; return e; };
const head = (k, note) => el("h2", { "data-id": "h-" + k }, tr(k), note ? info(tr(k), tr(note)) : null);

function islandPicture(style, placement = "floating") {
  const bars = el("b", {}, ...[9, 15, 12, 17, 8].map(h => el("u", { style: `height:${h}px` })));
  return el("span", { class: `isl ${style} ${placement}` }, el("i"), "Midnight City", bars);
}

function recorder() {
  const now = val("shelf_hotkey");
  const b = el("button", { class: "btn keys", "aria-label": tr("hotkey") + ": " + (now || tr("none")), onclick: null, onblur: null, onkeydown: null }, now ? now.replaceAll("+", " + ") : tr("none"));
  const stop = () => { recording = false; render(); };
  b.on.click = e => {
    const b = e.currentTarget;
    if (recording) return;
    recording = true;
    b.classList.add("rec");
    b.textContent = tr("press");
  };
  b.on.blur = () => recording && stop();
  b.on.keydown = async e => {
    const b = e.currentTarget;
    if (!recording) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.key === "Escape") return stop();
    const mods = [e.metaKey && "Win", e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift"].filter(Boolean);
    // keyCode is the Windows virtual key, so it fits the user's keyboard layout.
    const c = e.keyCode;
    const f = c >= 112 && c <= 135;
    const key = f ? "F" + (c - 111) : (c >= 65 && c <= 90) || (c >= 48 && c <= 57) ? String.fromCharCode(c) : "";
    if (!key) {
      b.textContent = mods.length ? mods.join(" + ") + " + …" : tr("press");
      return;
    }
    if (!mods.some(m => f || m !== "Shift")) return toast(tr("needMod"));
    const keys = [...mods, key].join("+");
    if (keys === now) return stop();
    if (!await backend.call("hotkey_free", { keys })) return toast(tr("taken"));
    recording = false;
    set("shelf_hotkey", keys);
  };
  return b;
}

const CROSS = '<path d="m1 1 8 8M9 1 1 9"/>';
function alarmRows() {
  const list = val("alarms").split(",").filter(Boolean);
  const save = l => set("alarms", [...new Set(l)].sort().join(","));
  const input = el("input", { type: "time", value: "07:00", required: true, "aria-label": tr("newAlarm") });
  // The field on the page may be an earlier one that `morph` kept.
  const add = e => {
    const t = e.currentTarget.closest(".row").querySelector("input").value;
    if (t && list.length < 4) save([...list, t]);
  };
  input.on.keydown = e => e.key === "Enter" && add(e);
  input.addEventListener("keydown", e => input.on.keydown(e));
  return [
    card(row("newAlarm", tr("newAlarm"), tr("alarmsNote"), input, el("button", { class: "btn main", onclick: add, disabled: list.length >= 4 }, tr("add")))),
    // The card stays the same one when its first alarm changes.
    named("alarms", list.length
      ? card(...list.map(t => el("div", { class: "row", "data-id": t }, el("span", { class: "l time" }, t), el("button", { class: "x", "aria-label": `${tr("remove")} ${t}`, title: tr("remove"), onclick: () => save(list.filter(x => x !== t)) }, svg(10, CROSS)))))
      : card(row("none", el("span", { class: "v" }, tr("noAlarms"))))),
  ];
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
/** A small screen that shows where the island, the dock and the icons are. */
function screen() {
  const dock = val("dock") === "1", bar = val("bar") === "1", pos = val("dock_pos");
  return el("div", { class: `hero screen pos-${pos}${val("dock_look") === "full" ? " full" : ""} tray-${place()}${dock ? "" : " nodock"}${bar ? "" : " nobar"}`, style: `--size:${val("dock_size") / 48}`, "aria-hidden": "true" },
    el("span", { class: "strip" }), el("span", { class: "sisl" }),
    el("span", { class: "sdock" }, ...DOCK.map(c => el("i", { style: `background:${c}` }))),
    el("span", { class: "stray" }, el("i"), el("i"), el("i"), el("b")));
}

/** Details for a support request while they are shown. */
let report = "", reportFor;
async function askSupport() {
  try {
    report = await backend.call("headset_report");
    reportFor = state.headset.state + state.headset.name;
    if (!report) toast(tr("noReport"));
  } catch (e) {
    toast(String(e));
  }
  render();
  const r = $("page").querySelector(".report");
  setTimeout(() => r?.scrollIntoView({ block: "nearest", behavior: "smooth" }), 300);
}
async function copyReport() {
  try {
    await navigator.clipboard.writeText(report);
    toast(tr("copied"));
  } catch (e) {
    toast(String(e));
  }
}
/** The headphones the island sees, under their switch. */
function headsetRows() {
  const h = state.headset ?? {};
  const known = { ok: "", off: "hsOff", error: "hsError", unsupported: "hsUnsupported", none: "hsNone" };
  const ask = h.state === "unsupported" || h.state === "none";
  if (!ask || val("headset") !== "1" || reportFor !== h.state + h.name) report = "";
  if (val("headset") !== "1" || !(h.state in known)) return [];
  const level = Math.min(100, +h.level || 0);
  const charging = h.charging === "1";
  const status = h.state === "ok"
    ? el("span", { class: "battery" + (charging ? " charging" : level <= 20 ? " low" : ""), "aria-label": `${level} %${charging ? ", " + tr("charging") : ""}` },
      `${level} %`, el("i", {}, el("b", { style: `width:${level}%` })), charging ? svg(10, '<path d="M6 0 1.6 5.8h2.8L3.8 10l4.6-6H5.5z"/>') : null)
    : el("span", { class: "v" }, h.name ? tr(known[h.state]) : "");
  const rows = [el("div", { class: "row sub", "data-id": "headsetState" }, el("div", { class: "l", title: h.name || null }, h.name || tr(known[h.state])), status,
    ask ? el("button", { class: "btn", "aria-expanded": String(!!report), onclick: () => report ? (report = "", render()) : askSupport() }, tr(report ? "hide" : "ask")) : null)];
  if (ask && report) rows.push(el("div", { class: "row report", "data-id": "report" }, el("p", {}, tr("reportNote")), el("pre", { tabindex: "0", "aria-label": tr("ask") }, report), el("button", { class: "btn main", onclick: copyReport }, tr("copy"))));
  return rows;
}

// Pages

const ACCENTS = { blue: "#3478f6", purple: "#9a55a3", pink: "#e55a9c", red: "#ec5f5d", orange: "#e8883a", yellow: "#f6c844", green: "#6fb24c", gray: "#8c8c8c" };
/** With a grey Windows color, what is on would look off, so it is blue then, as in the dock. */
const vivid = hex => { const c = [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16)); return Math.max(...c) - Math.min(...c) >= .14 * 255; };
const accent = a => ACCENTS[a] ?? (state.windows_accent && vivid(state.windows_accent) ? state.windows_accent : ACCENTS.blue);
/** Dark text on light accents such as yellow. */
function inkOn(hex) {
  const [r, g, b] = [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16) / 255);
  return 0.299 * r + 0.587 * g + 0.114 * b > 0.7 ? "#1d1d1f" : "#fff";
}

const intro = p => el("div", { class: "card intro", "data-id": "intro" }, pageIcon(p), el("strong", {}, tr(p)), el("span", {}, tr(p + "Intro")));
const pageIcon = p => el("span", { class: "ico", style: `--c:${PAGES[p].color}` }, svg(16, PAGES[p].icon));
/** A small desktop with a window, light, dark or half of each. */
const desktop = t => el("span", { class: "pic mini" }, ...(t === "auto" ? ["light", "dark"] : [t]).map(c => el("span", { class: "desk " + c }, el("i"))));
/** Label on the left, small pictures on the right. */
const pictures = (id, key, options, ...how) => el("div", { class: "row top", "data-id": id }, el("div", { class: "l" }, el("span", {}, tr(id)), TEXT[id + "Note"] ? info(tr(id), tr(id + "Note")) : null), choice("tiles", "tile", tr(id), key, options, ...how));

/** Nobody can sign in yet. Later the program sends `account` with a name and a picture. */
const avatar = () => state.account?.picture
  ? el("img", { class: "avatar", src: state.account.picture, alt: "" })
  : el("span", { class: "avatar" }, svg(16, '<circle cx="8" cy="6.1" r="2.7"/><path d="M2.9 14.2a5.2 5.2 0 0 1 10.2 0z"/>'));
const accountText = () => el("span", {}, el("strong", {}, state.account?.name ?? tr("signedOut")), el("small", {}, "Ultra Account"));

/** The page in the sidebar that a page belongs to. */
const top_ = p => PAGES[p].parent ?? p;
/** A row that opens a page below this one. */
const link = (p, value) => el("button", { class: "row link", "data-id": "to-" + p, onclick: () => go(p) }, pageIcon(p), el("span", { class: "l" }, tr(p)), value ? el("span", { class: "v" }, value) : null, svg(10, '<path d="m3.5 1.5 3.5 3.5-3.5 3.5"/>'));

const PAGES = {
  account: {
    hidden: true,
    finds: [],
    body: () => [card(el("div", { class: "intro", "data-id": "who" }, avatar(), accountText()), state.account ? null : row("signIn", tr("signIn"), null, el("span", { class: "v" }, tr("signInSoon"))))],
  },
  general: {
    color: "#8e8e93",
    icon: '<circle cx="8" cy="8" r="5.5" stroke-dasharray="1.2 1.68" stroke-width="1.5" stroke-linecap="butt"/><circle cx="8" cy="8" r="4.5" stroke-width="1"/><path stroke-width="1" d="M8 8h4.4M8 8l-2.2 3.8M8 8 5.8 4.2"/>',
    finds: ["autostart", "fullscreen", "lang"],
    intro: true,
    body: () => [
      card(row("autostart", tr("autostart"), tr("autostartNote"), toggle(tr("autostart"), state.autostart, on => change("set_autostart", { on }))), flag("fullscreen_hide", "fullscreen", "fullscreenNote")),
      card(row("lang", tr("lang"), null, segments("lang", tr("lang"), [["auto", tr("auto")], ["sk", "Slovenčina"], ["en", "English"]]))),
    ],
  },
  look: {
    color: "#48484a",
    icon: '<circle cx="8" cy="8" r="5.6"/><path class="f" d="M8 2.4a5.6 5.6 0 0 1 0 11.2z"/>',
    finds: ["looks", "theme", "style", "accent"],
    body: () => [
      card(pictures("looks", null, Object.keys(LOOKS).map(l => [l, el("span", { class: "pic whole " + l }, el("i"), el("b", {}, ...DOCK.map(c => el("u", { style: `background:${c}` })))), tr("look_" + l)]), look(), l => change("set", { values: Object.entries(LOOKS[l]) }))),
      card(
        pictures("theme", "settings_theme", ["light", "dark", "auto"].map(t => [t, desktop(t), tr(t)])),
        pictures("style", "style", ["glass", "solid"].map(k => [k, el("span", { class: "pic" }, islandPicture(k)), tr(k)])),
      ),
      head("colors"),
      card(row("accent", tr("accent"), null, choice("swatches", "swatch", tr("accent"), "accent", ["windows", ...Object.keys(ACCENTS)].map(a => [a, el("i", { style: `--a:${accent(a)}` }), el("span", {}, tr(a))])))),
    ],
  },
  island: {
    gap: true,
    color: "#007aff",
    icon: '<rect class="f" x="1.5" y="4.6" width="13" height="6.8" rx="3.4"/>',
    finds: ["show", "placement", "visibility", "hover", "sounds"],
    body: () => [
      card(
        el("div", { class: "hero" + (state.running ? "" : " off"), "aria-hidden": "true" }, islandPicture(val("style"), val("placement"))),
        row("show", tr("show"), null, toggle(tr("show"), state.running, running)),
      ),
      card(pictures("placement", "placement", ["floating", "attached"].map(p => [p, el("span", { class: "pic" }, islandPicture(val("style"), p)), tr(p)])), row("visibility", tr("visibility"), tr("edgeNote"), segments("visibility", tr("visibility"), [["always", tr("always")], ["edge", tr("edge")]])), val("visibility") === "edge" ? null : flag("hover", "hover", "hoverNote")),
      card(link("island_shows")),
      card(row("sounds", tr("sounds"), tr("soundsNote"), segments("sounds", tr("sounds"), [["glass", tr("soundGlass")], ["soft", tr("soundSoft")], ["off", tr("soundOff")]]))),
    ],
  },
  island_shows: {
    parent: "island",
    color: "#ff375f",
    icon: '<path d="M6 11.6V4l6.4-1.4v7.6"/><circle class="f" cx="4.6" cy="11.6" r="1.6"/><circle class="f" cx="11" cy="10.2" r="1.6"/>',
    finds: ["music", "volume", "power", "headset", "mic", "sharing", "vpn"],
    body: () => [card(flag("music", "music", "musicNote"), flag("volume", "volume", "volumeNote"), flag("power", "power", "powerNote"), flag("headset", "headset", "headsetNote"), ...headsetRows(), flag("mic", "mic", "micNote"), flag("sharing", "sharing", "sharingNote"), flag("vpn", "vpn", "vpnNote"))],
  },
  desk: {
    color: "#34c759",
    icon: '<rect x="2" y="2.8" width="12" height="10.4" rx="2.2"/><rect class="f" x="4.6" y="9.2" width="6.8" height="2.2" rx="1.1"/>',
    finds: ["taskbar", "block_top", "block"],
    body: () => [
      card(screen()),
      card(link("desk_dock"), link("desk_bar"), link("desk_icons")),
      head("windowsBar"),
      // The taskbar always stays when there is no dock.
      card(val("dock") === "1" ? row("taskbar", tr("taskbar"), null, toggle(tr("taskbar"), val("taskbar") === "hide", on => set("taskbar", on ? "hide" : "keep"))) : null, flag("block_top", "block_top", "block_topNote"), flag("block", "block", "blockNote")),
    ],
  },
  desk_dock: {
    parent: "desk",
    color: "#34c759",
    icon: '<rect x="2" y="5.4" width="12" height="5.2" rx="2.4"/><path d="M5 8h.1M8 8h.1M11 8h.1"/>',
    finds: ["dock", "dock_pos", "dock_size", "dock_zoom", "dock_preview", "dock_desktop", "dock_look", "dock_badges", "dock_bin", "dock_downloads"],
    body: () => [
      card(screen(), flag("dock", "dock"), ...(val("dock") === "1" ? [
        row("dock_look", tr("dock_look"), null, segments("dock_look", tr("dock_look"), [["floating", tr("floatingDock")], ["full", tr("fullDock")]])),
        row("dock_pos", tr("dock_pos"), null, menu("dock_pos", tr("dock_pos"), [["bottom", tr("bottom")], ["left", tr("left")], ["right", tr("right")]])),
        row("dock_size", tr("dock_size"), null, slider("dock_size", tr("dock_size"), 28, 80)),
        flag("dock_zoom", "dock_zoom"), flag("dock_preview", "dock_preview", "dock_previewNote"), flag("dock_desktop", "dock_desktop", "dock_desktopNote"),
        flag("dock_badges", "dock_badges", "dock_badgesNote"), flag("dock_bin", "dock_bin"), flag("dock_downloads", "dock_downloads", "dock_downloadsNote")] : [])),
    ],
  },
  desk_bar: {
    parent: "desk",
    color: "#0a84ff",
    icon: '<rect x="2" y="2.8" width="12" height="10.4" rx="2.4"/><path d="M2 6.4h12M10.6 4.6h1.2"/>',
    finds: ["bar", "bar_place", "bar_date", "weather", "control_center", "tray_menus", "tray_icons", "control_look", "app_menu"],
    body: () => {
      const dates = ["ddd dd MM", "ddd d MMM", "dddd d. MMMM", "d. M. yyyy"];
      if (!dates.includes(val("bar_date"))) dates.push(val("bar_date"));
      return [card(screen(), flag("bar", "bar", "barNote"), ...(val("bar") === "1" ? [
        row("bar_place", tr("bar_place"), null, menu("bar_place", tr("bar_place"), [["corner", tr("corner")], ["island", tr("nextIsland")], ...(val("dock") === "1" ? [["dock", tr("nextDock")]] : [])], place())),
        row("bar_date", tr("bar_date"), null, menu("bar_date", tr("bar_date"), dates.map(f => [f, sampleDate(f)]))),
        flag("weather", "weather"),
        row("control_center", tr("control_center"), tr("control_centerNote"), toggle(tr("control_center"), val("control_center") === "own", on => set("control_center", on ? "own" : "windows"))),
        val("control_center") === "own" ? row("control_look", tr("control_look"), null, segments("control_look", tr("control_look"), MAC_WINDOWS)) : null,
        row("tray_icons", tr("tray_icons"), tr("tray_iconsNote"), segments("tray_icons", tr("tray_icons"), [["row", tr("inRow")], ["menu", tr("inMenu")]])),
        flag("tray_menus", "tray_menus", "tray_menusNote"),
        flag("app_menu", "app_menu", "app_menuNote")] : []))];
    },
  },
  desk_icons: {
    parent: "desk",
    color: "#ff9500",
    icon: '<rect x="2.6" y="2.6" width="4.4" height="4.4" rx="1.3"/><rect x="9" y="2.6" width="4.4" height="4.4" rx="1.3"/><rect x="2.6" y="9" width="4.4" height="4.4" rx="1.3"/><rect x="9" y="9" width="4.4" height="4.4" rx="1.3"/>',
    finds: ["desktop", "desktop_sort", "desktop_menu"],
    body: () => [
      card(flag("desktop", "desktop", "desktopNote"), val("desktop") === "1" ? row("desktop_sort", tr("desktop_sort"), null, menu("desktop_sort", tr("desktop_sort"), ["", "none", "grid", "name", "kind", "opened", "added", "modified", "created", "size", "tags", "az", "za"].map(v => [v, tr("sort_" + v)]))) : null,
        val("desktop") === "1" ? flag("desktop_menu", "desktop_menu", "desktop_menuNote") : null),
    ],
  },
  frames: {
    color: "#5e5ce6",
    icon: '<rect x="2" y="2.8" width="12" height="10.4" rx="2.4"/><path d="M2 6.2h12"/><circle class="f" cx="4.4" cy="4.6" r=".7"/><circle class="f" cx="6.6" cy="4.6" r=".7"/>',
    finds: ["win_mac", "win_buttons", "win_grow", "win_round", "win_glass", "tree_scroll", "win_open"],
    intro: true,
    body: () => [
      card(flag("win_mac", "win_mac", "win_macNote")),
      ...(val("win_mac") === "1" ? [card(row("win_buttons", tr("win_buttons"), tr("win_buttonsNote"), segments("win_buttons", tr("win_buttons"), [["left", tr("left")], ["right", tr("right")], ["off", tr("soundOff")]])),
        val("win_buttons") === "off" ? null : flag("win_grow", "win_grow", "win_growNote")),
      card(flag("win_round", "win_round", "win_roundNote"))] : []),
      card(
        row("win_open", tr("win_open"), tr("win_openNote"), toggle(tr("win_open"), val("win_open") === "normal", on => set("win_open", on ? "normal" : "any"))),
        flag("win_glass", "win_glass", "win_glassNote"), flag("tree_scroll", "tree_scroll", "tree_scrollNote")),
    ],
  },
  switcher: {
    color: "#34c759",
    icon: '<rect x="1.8" y="4.4" width="7.4" height="7.4" rx="2.2"/><path d="M11.4 5h.6c1.2 0 2.2 1 2.2 2.2v1.8c0 1.2-1 2.2-2.2 2.2h-.6"/>',
    finds: ["switch_on", "switch_windows"],
    intro: true,
    body: () => [card(flag("switch", "switch_on", "switch_onNote"), val("switch") === "1" ? flag("switch_windows", "switch_windows", "switch_windowsNote") : null)],
  },
  find: {
    color: "#ff375f",
    icon: '<circle cx="7.2" cy="7.2" r="4.4"/><path d="m10.6 10.6 3 3"/>',
    finds: ["search_on", "search_key", "search_files", "search_clip", "search_web", "search_look"],
    intro: true,
    body: () => [
      card(flag("search", "search_on")),
      ...(val("search") === "1" ? [card(row("search_look", tr("search_look"), null, segments("search_look", tr("search_look"), MAC_WINDOWS)), flag("search_key", "search_key", "search_keyNote"), flag("search_files", "search_files", "search_filesNote"), flag("search_clip", "search_clip", "search_clipNote"), flag("search_web", "search_web", "search_webNote"))] : []),
    ],
  },
  files: {
    color: "#0a84ff",
    icon: '<path d="M2 5.2c0-1 .7-1.7 1.7-1.7h2.6l1.5 1.6h4.5c1 0 1.7.7 1.7 1.7v4.4c0 1-.7 1.7-1.7 1.7H3.7c-1 0-1.7-.7-1.7-1.7z"/>',
    finds: ["files_use", "files_open"],
    intro: true,
    body: () => [card(flag("files", "files_use", "files_useNote"), row("files_open", tr("files_open"), null, el("button", { class: "btn", onclick: () => change("open_files") }, tr("openIt"))))],
  },
  drop: {
    color: "#30b0c7",
    icon: '<path d="M8 9.6V2.4M5.2 5 8 2.2 10.8 5"/><path d="M4.6 7.6H3.8c-.9 0-1.6.7-1.6 1.6v2.8c0 .9.7 1.6 1.6 1.6h8.4c.9 0 1.6-.7 1.6-1.6V9.2c0-.9-.7-1.6-1.6-1.6h-.8"/>',
    finds: ["drop_on", "drop_name", "drop_open"],
    intro: true,
    body: () => [card(
      row("drop_on", tr("drop_on"), tr("drop_onNote"), toggle(tr("drop_on"), val("drop") === "1", async on => {
        await set("drop", on ? "1" : "0");
        // Off ends it by itself.
        if (on && val("drop") === "1") await change("open_drop", { hidden: true });
      })),
      row("drop_name", tr("drop_name"), tr("drop_nameNote"), el("input", { type: "text", maxlength: 40, spellcheck: "false", value: state.device ?? "", "aria-label": tr("drop_name"), onchange: async e => {
        const field = e.target, name = field.value.trim();
        if (name && name !== state.device) await change("rename_device", { name });
        field.value = state.device ?? "";
      } })),
      row("drop_open", tr("drop_open"), null, el("button", { class: "btn", onclick: () => change("open_drop", { hidden: false }) }, tr("openIt"))),
    )],
  },
  alarms: {
    color: "#ff9500",
    icon: '<circle cx="8" cy="8.8" r="4.8"/><path d="M8 6.2v2.8l1.8 1M2.2 4.2l2-1.8M13.8 4.2l-2-1.8"/>',
    finds: ["newAlarm"],
    intro: true,
    body: alarmRows,
  },
  shelf: {
    color: "#af52de",
    icon: '<rect x="2" y="3" width="12" height="10" rx="2.2"/><path d="M9.8 3v10"/>',
    finds: ["hotkey"],
    intro: true,
    body: () => [
      card(row("hotkey", tr("hotkey"), tr("hotkeyNote"), recorder(), val("shelf_hotkey") ? el("button", { class: "x", "aria-label": tr("remove"), title: tr("remove"), onclick: () => set("shelf_hotkey", "") }, svg(10, CROSS)) : null)),
    ],
  },
  about: {
    gap: true,
    color: "#8e8e93",
    icon: '<circle cx="8" cy="8" r="5.8"/><path d="M8 7.4v3.4M8 5.1v.1"/>',
    finds: ["version", "data", "licenses"],
    body: () => [
      card(el("div", { class: "about", "data-id": "version" }, el("img", { src: "icon.png", alt: "" }), el("strong", {}, "Ultra Accessories"), el("span", {}, `${tr("version")} ${state.version}`))),
      card(row("data", tr("data"), "%APPDATA%\\Ultra Accessories", el("button", { class: "btn", onclick: () => change("open_data") }, tr("open"))),
        row("licenses", tr("licenses"), null, el("button", { class: "btn", "aria-expanded": String(!!licenses), onclick: showLicenses }, tr(licenses ? "hide" : "show_"))),
        licenses ? el("div", { class: "row report", "data-id": "licenseText" }, el("pre", { tabindex: "0", "aria-label": tr("licenses") }, licenses)) : null),
    ],
  },
};

let licenses = "";
async function showLicenses() {
  try {
    licenses = licenses ? "" : await backend.call("licenses");
    render();
  } catch (e) {
    toast(String(e));
  }
}

/** The island needs a moment to open or close, so wait until it has. */
async function running(on) {
  state.running = on;
  render();
  try {
    await backend.call("set_running", { on });
    for (let i = 0; i < 20 && (await backend.call("state")).running !== on; i++) await new Promise(r => setTimeout(r, 100));
  } catch (e) {
    toast(tr("failed") + e);
  }
  await reload();
}

function fold(s) {
  return s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

function renderNav() {
  const q = fold($("q").value.trim());
  const icon = pageIcon;
  const items = [];
  // Other files add pages too; About stays last.
  for (const p of Object.keys(PAGES).sort((a, b) => (a === "about") - (b === "about"))) {
    if (!q) {
      if (PAGES[p].hidden || PAGES[p].parent) continue;
      if (PAGES[p].gap) items.push(el("div", { class: "gap" }));
      items.push(el("button", { "aria-current": p === top_(page) && "page", "data-id": p, onclick: () => go(p) }, icon(p), tr(p)));
      continue;
    }
    if (fold(tr(p)).includes(q)) items.push(el("button", { onclick: () => go(p) }, icon(p), tr(p)));
    for (const f of PAGES[p].finds) {
      if (fold(tr(f)).includes(q)) items.push(el("button", { onclick: () => go(p, f) }, icon(p), el("span", {}, tr(f), el("small", {}, tr(p)))));
    }
  }
  morph($("nav"), el("nav", { id: "nav" }, ...(items.length ? items : [el("p", {}, tr("nothing"))])));
  placeMark();
}

/** Moves the highlight to the chosen page: gliding to another page, at once when only its place changed. */
function placeMark() {
  const m = $("mark");
  const b = document.querySelector("#account[aria-current], #nav [aria-current]");
  if (!b) {
    m.className = "off";
    placeMark.page = null;
    return;
  }
  const r = b.getBoundingClientRect();
  const s = $("side").getBoundingClientRect();
  const n = $("nav").getBoundingClientRect();
  // A row scrolled out of the list takes its highlight along.
  const cut = b.id === "account" ? [0, 0] : [n.top - r.top, r.bottom - n.bottom].map(v => Math.min(r.height, Math.max(0, v)));
  const next = { transform: `translate(${r.left - s.left}px, ${r.top - s.top}px)`, width: r.width + "px", height: r.height + "px", clipPath: `inset(${cut[0]}px 0px ${cut[1]}px)` };
  const text = JSON.stringify(next);
  if (text === placeMark.last && placeMark.page === page) return;
  m.className = placeMark.page && placeMark.page !== page ? "" : "now";
  placeMark.last = text;
  placeMark.page = page;
  Object.assign(m.style, next);
}

function render() {
  const root = document.documentElement;
  const theme = val("settings_theme");
  root.lang = sk() ? "sk" : "en";
  root.dataset.theme = theme === "auto" ? (systemDark.matches ? "dark" : "light") : theme;
  root.toggleAttribute("data-glass", state.glass);
  // The program sets the blur too, or takes it away.
  if (render.look !== theme + state.glass) {
    render.look = theme + state.glass;
    backend.call("look", { theme }).catch(e => toast(String(e)));
  }
  $("q").placeholder = tr("search");
  $("q").setAttribute("aria-label", tr("search"));
  for (const [id, k] of [["min", "minimize"], ["close", "close"], ["yellowlight", "minimize"], ["redlight", "close"], ["back", "back"], ["forward", "forward"]]) {
    $(id).title = tr(k);
    $(id).setAttribute("aria-label", tr(k));
  }
  $("title").textContent = tr(page);
  $("title").classList.toggle("hidden", !!PAGES[page].intro);
  $("back").disabled = !past.length;
  $("forward").disabled = !future.length;
  root.style.setProperty("--accent", accent(val("accent")));
  root.style.setProperty("--on", inkOn(accent(val("accent"))));

  // Mac buttons, as in the windows of other programs.
  const lights = val("win_mac") === "1" ? val("win_buttons") : "off";
  root.dataset.lights = lights;
  if (lights === "right") $("winbuttons").after($("lights"));
  else $("side").prepend($("lights"));
  morph($("account"), el("button", { id: "account", type: "button", "aria-current": page === "account" && "page" }, avatar(), accountText()));

  renderNav();
  const old = $("page").firstElementChild;
  const view = el("div", { "data-id": page }, PAGES[page].intro ? intro(page) : null, ...PAGES[page].body());
  if (old?.dataset.id !== page) {
    hideTip();
    slide(old, view);
  } else if (old.querySelector(".loading") && !view.querySelector(".loading")) {
    $("page").replaceChildren(view);
  } else {
    redraw(old, view);
  }
  placeThumbs();
}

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
/** In the middle of a page until its data come: what is loading, or why it failed. The text is `load_<page>`. */
const loading = (id, error = "", again) => el("div", { class: "loading", "data-id": error ? "loadFailed" : "loading", role: "status" },
  error ? null : gem(), el("strong", {}, tr(error ? "loadFailed" : "loading")), el("p", {}, error || tr("load_" + id)),
  error ? el("button", { class: "btn", onclick: again }, tr("again")) : null);

/** A page below another comes from the right, the way back goes there; others just change. */
function slide(old, view) {
  const box = $("page");
  const from = old?.dataset.id;
  const way = !from || top_(from) !== top_(page) ? 0 : !!PAGES[page].parent - !!PAGES[from].parent;
  document.querySelector(".leaving")?.remove();
  if (!way || matchMedia("(prefers-reduced-motion: reduce)").matches) return box.replaceChildren(view);
  view.className = "slid";
  const gone = el("div", { class: "leaving", inert: true, "aria-hidden": "true", style: `top:${box.offsetTop}px;height:${box.offsetHeight}px` });
  old.style.marginTop = -box.scrollTop + "px";
  box.replaceChildren(view);
  gone.append(old);
  box.after(gone);
  // First the old page goes, then the new one comes, so the two are never seen together.
  // Both start slowly and then speed up; the new one also settles.
  const OUT = 140, IN = 260;
  const move = (e, frames, o) => e.animate(frames.map(x => ({ transform: `translateX(${x * way}px)` })), o);
  move(old, [0, -26], { duration: OUT, easing: "cubic-bezier(.6, 0, .9, .5)", fill: "forwards" });
  old.animate([{ opacity: 1 }, { opacity: 0 }], { duration: OUT, easing: "cubic-bezier(.6, 0, .8, .6)", fill: "forwards" }).finished.finally(() => gone.remove());
  move(view, [30, 0], { duration: IN, delay: OUT, easing: "cubic-bezier(.5, 0, .1, 1)", fill: "backwards" });
  view.animate([{ opacity: 0 }, { opacity: 1 }], { duration: IN * .6, delay: OUT, easing: "ease-in-out", fill: "backwards" });
}

const EASE = "cubic-bezier(.45, 0, .1, 1)";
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
      if (w?.top !== top) run.push(() => e.animate(w ? [{ transform: `translateY(${w.top - top}px)` }, {}] : [{ opacity: 0 }, {}], { duration: 380, easing: EASE }));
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
  const a = e.sizing = e.animate([at(from), at(to)], { duration: Math.min(420, 260 + full / 3), easing: EASE, fill: to ? "none" : "forwards" });
  a.onfinish = () => { if (e.inert && !to) e.remove(); else if (e.sizing === a) e.sizing = null; };
}

/** How far each page was scrolled when it was left. */
const seen = {};
/** One step in the visited pages, back or forward. */
function step(from, to) {
  if (!from.length) return;
  to.push(page);
  seen[page] = $("page").scrollTop;
  page = from.pop();
  render();
  $("page").scrollTop = seen[page] ?? 0;
}
function go(p, find) {
  if (p !== page) {
    past.push(page);
    future = [];
    seen[page] = $("page").scrollTop;
  }
  page = p;
  $("toast").classList.remove("on");
  $("q").value = "";
  render();
  $("page").scrollTop = 0;
  const r = find && $("page").querySelector(`[data-id="${find}"]`);
  if (r) {
    r.scrollIntoView({ block: "center" });
    r.classList.add("found");
  }
}

let last = "";
async function reload() {
  const s = await backend.call("state");
  const text = JSON.stringify(s);
  // A redraw would close an open time field or a half-recorded shortcut.
  if (text === last && state && JSON.stringify(state) === text || (recording && state)) return;
  state = s;
  last = text;
  render();
}

$("q").addEventListener("input", renderNav);
$("q").addEventListener("keydown", e => {
  if (e.key === "Enter" && $("q").value.trim()) $("nav").querySelector("button")?.click();
  if (e.key === "Escape") { $("q").value = ""; renderNav(); }
});
$("back").addEventListener("click", () => step(past, future));
$("forward").addEventListener("click", () => step(future, past));
addEventListener("mouseup", e => e.button === 3 ? step(past, future) : e.button === 4 && step(future, past));
// The island updates the headphones without a message.
setInterval(() => document.visibilityState === "visible" && top_(page) === "island" && state.running && reload().catch(() => {}), 3000);
for (const id of ["min", "yellowlight"]) $(id).addEventListener("click", () => backend.minimize());
for (const id of ["close", "redlight"]) $(id).addEventListener("click", () => backend.close());
$("account").addEventListener("click", () => go("account"));
for (const e of ["focus", "blur"]) addEventListener(e, () => document.documentElement.toggleAttribute("data-back", !document.hasFocus()));
document.fonts.ready.then(() => state && (placeThumbs(), placeMark()));
$("nav").addEventListener("scroll", placeMark);
new ResizeObserver(() => state && placeMark()).observe($("nav"));
$("page").addEventListener("scroll", hideTip);
systemDark.addEventListener("change", () => state && render());
addEventListener("contextmenu", e => e.target.tagName !== "INPUT" && e.preventDefault());
addEventListener("keydown", e => {
  if (e.ctrlKey && e.key === "f") { e.preventDefault(); $("q").focus(); }
});

reload().catch(e => { state = { values: {}, version: "", running: false, autostart: false, glass: false }; render(); toast(String(e)); })
  .finally(() => { backend.onChange(() => reload().catch(e => toast(String(e)))); backend.show(); });
