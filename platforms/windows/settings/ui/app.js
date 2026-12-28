"use strict";
const DEFAULTS = { style: "glass", lang: "auto", settings_theme: "auto", music: "1", volume: "1", power: "1", hover: "1", fullscreen_hide: "1", placement: "floating", visibility: "always", shelf_hotkey: "Win+Shift+Z", shelf_side: "right", alarms: "" };
const $ = id => document.getElementById(id);
const systemDark = matchMedia("(prefers-color-scheme: dark)");
let state, page = "general", recording = false;

const val = k => state.values[k] ?? DEFAULTS[k];
const sk = () => (val("lang") === "auto" ? navigator.language : val("lang")).startsWith("sk");
const tr = k => TEXT[k][sk() ? 0 : 1];

function el(tag, props = {}, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
    else if (v === true) e.setAttribute(k, "");
    else if (v !== false && v != null) e.setAttribute(k, v);
  }
  if (tag === "button") e.type = "button";
  e.append(...kids.filter(k => k != null));
  return e;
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
const set = (key, value) => change("set", { key, value });

// Controls

const toggle = (label, on, f, disabled) => el("button", { class: "sw", role: "switch", "aria-label": label, "aria-checked": String(on), disabled, onclick: () => f(!on) });

/** One choice of several; arrow keys move it, as in native controls. */
function choice(cls, item, label, key, options) {
  const at = options.findIndex(o => o[0] === val(key));
  const buttons = options.map(([v, ...kids], i) => el("button", { class: item, role: "radio", "aria-checked": String(i === at), tabindex: i === at ? 0 : -1, "data-focus": key + v, onclick: () => set(key, v) }, ...kids));
  return el("div", {
    class: cls, role: "radiogroup", "aria-label": label,
    onkeydown: e => {
      const d = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
      if (!d) return;
      e.preventDefault();
      const b = buttons[(at + d + buttons.length) % buttons.length];
      b.focus();
      b.click();
    },
  }, ...buttons);
}
const segments = (key, label, options) => choice("seg", null, label, key, options);

const row = (id, text, note, ...control) => el("div", { class: "row", "data-id": id }, el("div", { class: "l" }, text, note ? el("small", {}, note) : null), ...control);
const flag = (key, id, note) => row(id, tr(id), note && tr(note), toggle(tr(id), val(key) === "1", on => set(key, on ? "1" : "0")));
const card = (...rows) => el("div", { class: "card" }, ...rows);
const head = k => el("h2", {}, tr(k));
const note = s => el("p", { class: "note" }, s);

function islandPicture(style, placement = "floating") {
  const bars = el("b", {}, ...[9, 15, 12, 17, 8].map(h => el("u", { style: `height:${h}px` })));
  return el("span", { class: `isl ${style} ${placement}` }, el("i"), "Midnight City", bars);
}

function recorder() {
  const now = val("shelf_hotkey");
  const b = el("button", { class: "btn keys", "aria-label": tr("hotkey") + ": " + (now || tr("none")), "data-focus": "hotkey" }, now ? now.replaceAll("+", " + ") : tr("none"));
  const stop = () => { recording = false; render(); };
  b.onclick = () => {
    if (recording) return;
    recording = true;
    b.classList.add("rec");
    b.textContent = tr("press");
  };
  b.onblur = () => recording && stop();
  b.onkeydown = async e => {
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
  const input = el("input", { type: "time", value: "07:00", required: true, "aria-label": tr("newAlarm"), "data-focus": "time" });
  const add = () => input.value && list.length < 4 && save([...list, input.value]);
  input.addEventListener("keydown", e => e.key === "Enter" && add());
  return [
    card(row("newAlarm", tr("newAlarm"), null, input, el("button", { class: "btn main", onclick: add, disabled: list.length >= 4 }, tr("add")))),
    list.length
      ? card(...list.map(t => el("div", { class: "row" }, el("span", { class: "l time" }, t), el("button", { class: "x", "aria-label": `${tr("remove")} ${t}`, title: tr("remove"), onclick: () => save(list.filter(x => x !== t)) }, svg(10, CROSS)))))
      : card(row(null, el("span", { class: "v" }, tr("noAlarms")))),
    note(tr("alarmsNote")),
  ];
}

// Pages

const PAGES = {
  general: {
    color: "#8a8a91",
    icon: '<circle cx="8" cy="8" r="2.2"/><path d="M8 1.6v2M8 12.4v2M1.6 8h2M12.4 8h2M3.5 3.5l1.4 1.4M11.1 11.1l1.4 1.4M12.5 3.5l-1.4 1.4M4.9 11.1l-1.4 1.4"/>',
    finds: ["autostart", "lang"],
    body: () => [
      card(row("autostart", tr("autostart"), tr("autostartNote"), toggle(tr("autostart"), state.autostart, on => change("set_autostart", { on }), !state.installed && !state.autostart))),
      card(row("lang", tr("lang"), null, segments("lang", tr("lang"), [["auto", tr("auto")], ["sk", "Slovenčina"], ["en", "English"]]))),
    ],
  },
  look: {
    color: "#3c3c43",
    icon: '<circle cx="8" cy="8" r="5.6"/><path class="f" d="M8 2.4a5.6 5.6 0 0 1 0 11.2z"/>',
    finds: ["style", "theme"],
    body: () => [
      el("div", { class: "card", "data-id": "style" }, choice("tiles", "tile", tr("style"), "style", ["glass", "solid"].map(s => [s, el("span", { class: "pic" }, islandPicture(s)), tr(s)]))),
      note(tr("styleNote")),
      el("h2"),
      card(row("theme", tr("theme"), null, segments("settings_theme", tr("theme"), [["auto", tr("auto")], ["light", tr("light")], ["dark", tr("dark")]]))),
    ],
  },
  island: {
    gap: true,
    color: "#0a6cff",
    icon: '<rect class="f" x="1.5" y="4.6" width="13" height="6.8" rx="3.4"/>',
    finds: ["show", "placement", "visibility", "music", "volume", "power", "hover", "fullscreen"],
    body: () => [
      card(
        el("div", { class: "hero" + (state.running ? "" : " off"), "aria-hidden": "true" }, islandPicture(val("style"), val("placement"))),
        row("show", tr("show"), state.installed ? null : tr("missing"), toggle(tr("show"), state.running, running, !state.installed && !state.running)),
      ),
      head("placement"),
      el("div", { class: "card", "data-id": "placement" }, choice("tiles", "tile", tr("placement"), "placement", ["floating", "attached"].map(p => [p, el("span", { class: "pic" }, islandPicture(val("style"), p)), tr(p)]))),
      card(row("visibility", tr("visibility"), val("visibility") === "edge" ? tr("edgeNote") : null, segments("visibility", tr("visibility"), [["always", tr("always")], ["edge", tr("edge")]]))),
      head("contents"),
      card(flag("music", "music", "musicNote"), flag("volume", "volume", "volumeNote"), flag("power", "power", "powerNote")),
      head("behavior"),
      card(flag("hover", "hover", "hoverNote"), flag("fullscreen_hide", "fullscreen")),
    ],
  },
  alarms: {
    color: "#f08a00",
    icon: '<circle cx="8" cy="8.8" r="4.8"/><path d="M8 6.2v2.8l1.8 1M2.2 4.2l2-1.8M13.8 4.2l-2-1.8"/>',
    finds: ["newAlarm"],
    body: alarmRows,
  },
  shelf: {
    color: "#7a4fe0",
    icon: '<rect x="2" y="3" width="12" height="10" rx="2.2"/><path d="M9.8 3v10"/>',
    finds: ["hotkey", "side"],
    body: () => [
      card(row("hotkey", tr("hotkey"), tr("hotkeyNote"), recorder(), val("shelf_hotkey") ? el("button", { class: "x", "aria-label": tr("remove"), title: tr("remove"), onclick: () => set("shelf_hotkey", "") }, svg(10, CROSS)) : null)),
      card(row("side", tr("side"), null, segments("shelf_side", tr("side"), [["left", tr("left")], ["right", tr("right")]]))),
      note(tr("shelfNote")),
    ],
  },
  about: {
    gap: true,
    color: "#8a8a91",
    icon: '<circle cx="8" cy="8" r="5.8"/><path d="M8 7.4v3.4M8 5.1v.1"/>',
    finds: ["version", "data"],
    body: () => [
      card(el("div", { class: "about", "data-id": "version" }, el("img", { src: "icon.png", alt: "" }), el("strong", {}, "Ultra Accessories"), el("span", {}, `${tr("version")} ${state.version}`))),
      card(row("data", tr("data"), "%APPDATA%\\Ultra Accessories", el("button", { class: "btn", onclick: () => change("open_data") }, tr("open")))),
    ],
  },
};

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
  const icon = p => el("span", { class: "ico", style: `--c:${PAGES[p].color}` }, svg(16, PAGES[p].icon));
  const items = [];
  for (const p of Object.keys(PAGES)) {
    if (!q) {
      if (PAGES[p].gap) items.push(el("div", { class: "gap" }));
      items.push(el("button", { "aria-current": p === page && "page", "data-focus": "nav" + p, onclick: () => go(p) }, icon(p), tr(p)));
      continue;
    }
    if (fold(tr(p)).includes(q)) items.push(el("button", { onclick: () => go(p) }, icon(p), tr(p)));
    for (const f of PAGES[p].finds) {
      if (fold(tr(f)).includes(q)) items.push(el("button", { onclick: () => go(p, f) }, icon(p), el("span", {}, tr(f), el("small", {}, tr(p)))));
    }
  }
  $("nav").replaceChildren(...(items.length ? items : [el("p", {}, tr("nothing"))]));
}

function render() {
  const root = document.documentElement;
  const theme = val("settings_theme");
  const glass = val("style") === "glass" && state.mica;
  root.lang = sk() ? "sk" : "en";
  root.dataset.theme = theme === "auto" ? (systemDark.matches ? "dark" : "light") : theme;
  root.toggleAttribute("data-glass", glass);
  if (render.look !== theme + glass) {
    render.look = theme + glass;
    backend.call("look", { theme, glass }).catch(e => toast(String(e)));
  }
  $("q").placeholder = tr("search");
  $("q").setAttribute("aria-label", tr("search"));
  for (const [id, k] of [["min", "minimize"], ["close", "close"]]) {
    $(id).title = tr(k);
    $(id).setAttribute("aria-label", tr(k));
  }
  $("title").textContent = tr(page);

  // Redrawing must not take the keyboard focus away from the control in use.
  const a = document.activeElement;
  const mark = a?.dataset.focus ?? a?.getAttribute("aria-label");
  const inPage = $("page").contains(a) || $("nav").contains(a);
  renderNav();
  $("page").replaceChildren(...PAGES[page].body());
  if (inPage && mark) [...document.querySelectorAll("[data-focus], [aria-label]")].find(e => (e.dataset.focus ?? e.getAttribute("aria-label")) === mark)?.focus({ preventScroll: true });
}

function go(p, find) {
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
$("min").addEventListener("click", () => backend.minimize());
$("close").addEventListener("click", () => backend.close());
systemDark.addEventListener("change", () => state && render());
addEventListener("contextmenu", e => e.target.tagName !== "INPUT" && e.preventDefault());
addEventListener("keydown", e => {
  if (e.ctrlKey && e.key === "f") { e.preventDefault(); $("q").focus(); }
});

reload().catch(e => { state = { values: {}, version: "", installed: false, running: false, autostart: false, mica: false }; render(); toast(String(e)); })
  .finally(() => { backend.onChange(() => reload().catch(e => toast(String(e)))); backend.show(); });
