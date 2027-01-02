"use strict";
let page = "general", recording = false;
let past = [], future = [];

function recorder(key) {
  const now = val(key);
  const b = el("button", { class: "btn keys", "aria-label": tr(key === "shelf_hotkey" ? "hotkey" : key) + ": " + (now || tr("none")), onclick: null, onblur: null, onkeydown: null }, now ? now.replaceAll("+", " + ") : tr("none"));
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
    const pressed = f ? "F" + (c - 111) : (c >= 65 && c <= 90) || (c >= 48 && c <= 57) ? String.fromCharCode(c) : "";
    if (!pressed) {
      b.textContent = mods.length ? mods.join(" + ") + " + …" : tr("press");
      return;
    }
    if (!mods.some(m => f || m !== "Shift")) return toast(tr("needMod"));
    const keys = [...mods, pressed].join("+");
    if (keys === now) return stop();
    if (!await backend.call("hotkey_free", { keys })) return toast(tr("taken"));
    recording = false;
    set(key, keys);
  };
  return b;
}

/** A shortcut that can be recorded and taken away. */
const hotkeyRow = (key, id, note) => row(id, tr(id), tr(note), recorder(key), val(key) ? el("button", { class: "x", "aria-label": tr("remove"), title: tr("remove"), onclick: () => set(key, "") }, svg(10, CROSS)) : null);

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

/** A small screen that shows where the island, the dock and the icons are. */
/** With the icons at the top right the bar keeps the whole row free by itself; the key stays as it was and counts again elsewhere. */
const freeTop = () => {
  const always = val("bar") === "1" && place() === "corner", name = tr("block_top");
  return row("block_top", name, tr(always ? "block_topAlways" : "block_topNote"), toggle(name, always || val("block_top") === "1", on => set("block_top", on ? "1" : "0"), always));
};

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
  if (ask && report) rows.push(el("div", { class: "row report leaf", "data-id": "report" }, el("p", {}, tr("reportNote")), el("pre", { tabindex: "0", "aria-label": tr("ask") }, report), el("button", { class: "btn main", onclick: copyReport }, tr("copy"))));
  return rows;
}

// Pages

const intro = p => el("div", { class: "card intro", "data-id": "intro" }, pageIcon(p), el("strong", {}, tr(p)), el("span", {}, tr(p + "Intro")));
const pageIcon = p => el("span", { class: "ico", style: `--c:${PAGES[p].color}` }, svg(16, PAGES[p].icon));
/** Alt+Tab in small: icons, windows, or windows around a cylinder. */
const switchPicture = look => el("span", { class: "pic swp " + look }, el("b", {}, ...(look === "wheel" ? [0, 1, 2, 3, 4, 5, 6, 7] : [0, 1, 2, 3]).map(n => el("u", { class: n === 1 && look !== "wheel" ? "on" : null, style: `--c:${DOCK[n % DOCK.length]};--n:${n}` }))), look === "wheel" ? el("i") : null);
/** Label on the left, small pictures on the right. */
const pictures = (id, key, options, ...how) => el("div", { class: "row top", "data-id": id }, el("div", { class: "l" }, el("span", {}, tr(id)), TEXT[id + "Note"] ? info(tr(id), tr(id + "Note")) : null), choice("tiles", "tile", tr(id), key, options, ...how));

/** The program sends `account` with a name and a picture once somebody is signed in. Until then, and without a picture, a blob stands for the user. */
const avatar = (size = 34, mood) => state.account?.picture
  ? el("img", { class: "avatar", src: state.account.picture, alt: "" })
  : el("ultra-blob", { class: "avatar", seed: blobSeed(state.account?.id), size, state: mood });
const accountText = () => el("span", {}, el("strong", {}, state.account?.name ?? tr("signedOut")), el("small", {}, "Ultra Account"));

/** The page in the sidebar that a page belongs to. */
const top_ = p => PAGES[p].parent ?? p;
/** A row that opens a page below this one. */
const link = (p, value) => el("button", { class: "row link", "data-id": "to-" + p, onclick: () => go(p) }, pageIcon(p), el("span", { class: "l" }, tr(p)), value ? el("span", { class: "v" }, value) : null, svg(10, '<path d="m3.5 1.5 3.5 3.5-3.5 3.5"/>'));

const PAGES = {
  account: {
    hidden: true,
    finds: [],
    // In account.js.
    body: () => [],
  },
  general: {
    color: "#8e8e93",
    icon: '<circle cx="8" cy="8" r="5.5" stroke-dasharray="1.2 1.68" stroke-width="1.5" stroke-linecap="butt"/><circle cx="8" cy="8" r="4.5" stroke-width="1"/><path stroke-width="1" d="M8 8h4.4M8 8l-2.2 3.8M8 8 5.8 4.2"/>',
    finds: ["autostart", "fullscreen", "tasks", "lang", "mascot", "setup"],
    intro: true,
    body: () => [
      card(row("autostart", tr("autostart"), tr("autostartNote"), toggle(tr("autostart"), state.autostart, on => change("set_autostart", { on }))), flag("fullscreen_hide", "fullscreen", "fullscreenNote"), flag("tasks", "tasks", "tasksNote")),
      card(row("lang", tr("lang"), null, segments("lang", tr("lang"), [["auto", tr("auto")], ["sk", "Slovenčina"], ["en", "English"]])), flag("mascot", "mascot", "mascotNote")),
      card(row("setup", tr("setup"), tr("setupNote"), el("button", { class: "btn", onclick: openSetup }, tr("openIt"))), row("quitAll", tr("quitAll"), tr("quitAllNote"), el("button", { class: "btn", onclick: () => change("quit") }, tr("quitIt")))),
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
    finds: ["show", "placement", "visibility", "hover", "opens", "steps", "sounds"],
    body: () => [
      card(
        el("div", { class: "hero" + (state.running ? "" : " off"), "aria-hidden": "true" }, islandPicture(val("style"), val("placement"))),
        row("show", tr("show"), null, toggle(tr("show"), state.running, running)),
      ),
      card(pictures("placement", "placement", ["floating", "attached"].map(p => [p, el("span", { class: "pic" }, islandPicture(val("style"), p)), tr(p)])), row("visibility", tr("visibility"), tr("edgeNote"), segments("visibility", tr("visibility"), [["always", tr("always")], ["edge", tr("edge")]])), val("visibility") === "edge" ? null : flag("hover", "hover", "hoverNote")),
      card(row("opens", tr("opens"), null, segments("opens", tr("opens"), [["active", tr("opensActive")], ["overview", tr("opensOverview")]])), row("steps", tr("steps"), tr("stepsNote"), segments("steps", tr("steps"), [["icons", tr("stepsIcons")], ["bubbles", tr("stepsBubbles")]]))),
      card(link("island_shows")),
      card(row("sounds", tr("sounds"), tr("soundsNote"), segments("sounds", tr("sounds"), [["glass", tr("soundGlass")], ["soft", tr("soundSoft")], ["off", tr("soundOff")]]))),
    ],
  },
  island_shows: {
    parent: "island",
    color: "#ff375f",
    icon: '<path d="M6 11.6V4l6.4-1.4v7.6"/><circle class="f" cx="4.6" cy="11.6" r="1.6"/><circle class="f" cx="11" cy="10.2" r="1.6"/>',
    finds: ["music", "lyrics", "call", "island_notify", "discord_notify", "volume", "power", "headset", "mic", "sharing"],
    body: () => [card(flag("music", "music", "musicNote"), ...(val("music") === "1" ? under(flag("lyrics", "lyrics", "lyricsNote")) : []), flag("call", "call", "callNote"), ...under(...discordRows()), flag("island_notify", "island_notify", "island_notifyNote"), ...(val("island_notify") === "1" ? under(flag("discord_notify", "discord_notify")) : []), flag("volume", "volume", "volumeNote"), flag("power", "power", "powerNote"), flag("headset", "headset", "headsetNote"), ...under(...headsetRows()), flag("mic", "mic", "micNote"), flag("sharing", "sharing", "sharingNote"))],
  },
  desk: {
    color: "#34c759",
    icon: '<rect x="2" y="2.8" width="12" height="10.4" rx="2.2"/><rect class="f" x="4.6" y="9.2" width="6.8" height="2.2" rx="1.1"/>',
    finds: ["taskbar", "block_top", "block"],
    body: () => [
      card(screen()),
      card(link("desk_dock"), link("desk_bar"), link("desk_icons"), link("widgets")),
      head("windowsBar"),
      // The taskbar always stays when there is no dock.
      card(val("dock") === "1" ? row("taskbar", tr("taskbar"), null, toggle(tr("taskbar"), val("taskbar") === "hide", on => set("taskbar", on ? "hide" : "keep"))) : null, freeTop(), flag("block", "block", "blockNote")),
    ],
  },
  desk_dock: {
    parent: "desk",
    color: "#34c759",
    icon: '<rect x="2" y="5.4" width="12" height="5.2" rx="2.4"/><path d="M5 8h.1M8 8h.1M11 8h.1"/>',
    finds: ["dock", "dock_pos", "dock_size", "dock_zoom", "dock_curve", "dock_preview", "dock_desktop", "dock_look", "dock_badges", "dock_bin", "dock_downloads"],
    body: () => [
      card(screen(), flag("dock", "dock"), ...(val("dock") === "1" ? under(
        row("dock_look", tr("dock_look"), null, segments("dock_look", tr("dock_look"), [["floating", tr("floatingDock")], ["full", tr("fullDock")]])),
        row("dock_pos", tr("dock_pos"), null, menu("dock_pos", tr("dock_pos"), [["bottom", tr("bottom")], ["left", tr("left")], ["right", tr("right")]])),
        row("dock_size", tr("dock_size"), null, slider("dock_size", tr("dock_size"), 28, 80)),
        flag("dock_zoom", "dock_zoom"), ...(val("dock_zoom") === "1" ? under(flag("dock_curve", "dock_curve", "dock_curveNote")) : []), flag("dock_preview", "dock_preview", "dock_previewNote"), flag("dock_desktop", "dock_desktop", "dock_desktopNote"),
        flag("dock_badges", "dock_badges", "dock_badgesNote"), flag("dock_bin", "dock_bin"), flag("dock_downloads", "dock_downloads", "dock_downloadsNote")) : [])),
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
      return [card(screen(), flag("bar", "bar", "barNote"), ...(val("bar") === "1" ? under(
        row("bar_place", tr("bar_place"), null, menu("bar_place", tr("bar_place"), [["corner", tr("corner")], ["island", tr("nextIsland")], ...(val("dock") === "1" ? [["dock", tr("nextDock")]] : [])], place())),
        row("bar_date", tr("bar_date"), null, menu("bar_date", tr("bar_date"), dates.map(f => [f, sampleDate(f)]))),
        flag("weather", "weather"),
        row("control_center", tr("control_center"), tr("control_centerNote"), toggle(tr("control_center"), val("control_center") === "own", on => set("control_center", on ? "own" : "windows"))),
        ...(val("control_center") === "own" ? under(row("control_look", tr("control_look"), null, segments("control_look", tr("control_look"), MAC_WINDOWS))) : []),
        row("tray_icons", tr("tray_icons"), tr("tray_iconsNote"), segments("tray_icons", tr("tray_icons"), [["row", tr("inRow")], ["menu", tr("inMenu")]])),
        flag("tray_menus", "tray_menus", "tray_menusNote"),
        flag("app_menu", "app_menu", "app_menuNote")) : []))];
    },
  },
  desk_icons: {
    parent: "desk",
    color: "#ff9500",
    icon: '<rect x="2.6" y="2.6" width="4.4" height="4.4" rx="1.3"/><rect x="9" y="2.6" width="4.4" height="4.4" rx="1.3"/><rect x="2.6" y="9" width="4.4" height="4.4" rx="1.3"/><rect x="9" y="9" width="4.4" height="4.4" rx="1.3"/>',
    finds: ["desktop", "desktop_sort", "desktop_menu"],
    body: () => [
      card(flag("desktop", "desktop", "desktopNote"), ...(val("desktop") !== "1" ? [] : under(row("desktop_sort", tr("desktop_sort"), null, menu("desktop_sort", tr("desktop_sort"), ["", "none", "grid", "name", "kind", "opened", "added", "modified", "created", "size", "tags", "az", "za"].map(v => [v, tr("sort_" + v)]))),
        flag("desktop_menu", "desktop_menu", "desktop_menuNote")))),
    ],
  },
  widgets: {
    parent: "desk",
    color: "#34c759",
    icon: '<rect x="2.4" y="2.4" width="4.9" height="4.9" rx="1.5"/><rect x="8.9" y="2.4" width="4.7" height="4.9" rx="1.5"/><rect x="2.4" y="8.9" width="11.2" height="4.7" rx="1.5"/>',
    finds: ["widgets_on", "widgets_open"],
    body: () => [card(
      row("widgets_on", tr("widgets_on"), tr("widgets_onNote"), toggle(tr("widgets_on"), val("widgets") === "1", async on => {
        await set("widgets", on ? "1" : "0");
        // Off ends them by itself.
        if (on && val("widgets") === "1") await change("open_widgets", { gallery: false });
      })),
      ...(val("widgets") !== "1" ? [] : under(row("widgets_open", tr("widgets_open"), null, el("button", { class: "btn", onclick: () => change("open_widgets", { gallery: true }) }, tr("openIt"))))),
    )],
  },
  frames: {
    color: "#5e5ce6",
    icon: '<rect x="2" y="2.8" width="12" height="10.4" rx="2.4"/><path d="M2 6.2h12"/><circle class="f" cx="4.4" cy="4.6" r=".7"/><circle class="f" cx="6.6" cy="4.6" r=".7"/>',
    finds: ["win_mac", "win_buttons", "win_shift", "win_strip", "win_grow", "win_round", "win_glass", "tree_scroll", "win_open"],
    intro: true,
    body: () => [
      card(flag("win_mac", "win_mac", "win_macNote")),
      ...(val("win_mac") === "1" ? [card(row("win_buttons", tr("win_buttons"), tr("win_buttonsNote"), segments("win_buttons", tr("win_buttons"), [["left", tr("left")], ["right", tr("right")], ["off", tr("soundOff")]])),
        ...under(...(val("win_buttons") === "left" ? [flag("win_shift", "win_shift", "win_shiftNote"), flag("win_strip", "win_strip", "win_stripNote")] : []),
          val("win_buttons") === "off" ? null : flag("win_grow", "win_grow", "win_growNote"))),
      card(flag("win_round", "win_round", "win_roundNote"))] : []),
      card(
        row("win_open", tr("win_open"), tr("win_openNote"), toggle(tr("win_open"), val("win_open") === "normal", on => set("win_open", on ? "normal" : "any"))),
        flag("win_glass", "win_glass", "win_glassNote"), flag("tree_scroll", "tree_scroll", "tree_scrollNote")),
    ],
  },
  switcher: {
    color: "#34c759",
    icon: '<rect x="1.8" y="4.4" width="7.4" height="7.4" rx="2.2"/><path d="M11.4 5h.6c1.2 0 2.2 1 2.2 2.2v1.8c0 1.2-1 2.2-2.2 2.2h-.6"/>',
    finds: ["switch_on", "switch_look", "switch_windows"],
    intro: true,
    body: () => [
      card(flag("switch", "switch_on", "switch_onNote"),
        ...(val("switch") === "1" ? under(
          pictures("switch_look", "switch_look", [["icons", "switchIcons"], ["previews", "switchPreviews"], ["wheel", "switchWheel"]].map(([k, name]) => [k, switchPicture(k), tr(name)])),
          flag("switch_windows", "switch_windows", "switch_windowsNote")) : [])),
    ],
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
  viewer: {
    color: "#ff6482",
    icon: '<rect x="2" y="3" width="12" height="10" rx="2.2"/><circle cx="5.6" cy="6.4" r="1.2"/><path d="m3 12 3.6-3.4 2 1.8 2.6-2.9L14 10.6"/>',
    finds: ["viewer_use", "viewer_ask"],
    intro: true,
    body: () => {
      const types = state.viewer_types ?? [], ours = types.filter(t => t.ours).length;
      return [card(
        flag("viewer", "viewer_use", "viewer_useNote"),
        ...under(val("viewer") === "1" ? row("viewer_ask", tr("viewer_ask"), tr("viewer_askNote"), types.length ? el("span", { class: "dim" }, ours === types.length ? tr("viewer_all") : tr("viewer_some").replace("%", ours).replace("%", types.length)) : null, el("button", { class: "btn", onclick: () => change("viewer_ask") }, tr("viewer_go"))) : null,
        val("viewer") === "1" && types.length ? el("div", { class: "row chips leaf", "data-id": "viewer_types" }, ...types.map(t => el("span", { class: t.ours ? "chip on" : "chip", "data-id": "type-" + t.ext, title: tr(t.ours ? "viewer_ours" : "viewer_other") }, t.ext.toUpperCase()))) : null),
      )];
    },
  },
  text: {
    color: "#30b978",
    icon: '<path d="M4.6 1.8h5l3.2 3.2v7.7c0 .9-.6 1.5-1.5 1.5H4.6c-.9 0-1.5-.6-1.5-1.5V3.3c0-.9.6-1.5 1.5-1.5z"/><path d="M5.7 6.5h2.6M5.7 9h4.6M5.7 11.5h3.400"/>',
    finds: ["text_use", "text_ask"],
    intro: true,
    body: () => {
      const types = state.text_types ?? [], ours = types.filter(t => t.ours).length;
      return [card(
        flag("text", "text_use", "text_useNote"),
        ...under(val("text") === "1" ? row("text_ask", tr("text_ask"), tr("text_askNote"), types.length ? el("span", { class: "dim" }, ours === types.length ? tr("text_all") : tr("text_some").replace("%", ours).replace("%", types.length)) : null, el("button", { class: "btn", onclick: () => change("text_ask") }, tr("text_go"))) : null,
        val("text") === "1" && types.length ? el("div", { class: "row chips leaf", "data-id": "text_types" }, ...types.map(t => el("span", { class: t.ours ? "chip on" : "chip", "data-id": "type-" + t.ext, title: tr(t.ours ? "text_ours" : "text_other") }, t.ext.toUpperCase()))) : null),
      )];
    },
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
      card(hotkeyRow("shelf_hotkey", "hotkey", "hotkeyNote")),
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
      el("div", { class: "sits", "data-id": "nova" }, nova("hello")),
    ],
  },
};

/** The setup has a window of its own; this one makes room for it. */
async function openSetup() {
  await change("open_setup");
  if (!$("toast").classList.contains("on")) setTimeout(() => backend.close(), 400);
}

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

/** Which pages the sidebar lists: those of Windows or ours. A page opened from elsewhere brings its own list. */
let side = "app";
const sideOf = p => PAGES[p].hidden ? side : PAGES[p].group ?? "app";
const lastIn = { app: "general", windows: "sys_network" };
const WINDOWS = '<path class="f" d="M2.2 2.2h5.4v5.4H2.2zM8.4 2.2h5.4v5.4H8.4zM2.2 8.4h5.4v5.4H2.2zM8.4 8.4h5.4v5.4H8.4z"/>';
/** Our own sign in one colour: the island with its dot and its bars. */
const OURS = '<path class="f" fill-rule="evenodd" d="M4.6 3.7h6.8a4.3 4.3 0 0 1 0 8.6H4.6a4.3 4.3 0 0 1 0-8.6zM4.9 6.2a1.8 1.8 0 1 0 0 3.6 1.8 1.8 0 0 0 0-3.6zM8.55 6.9v2.2a.45.45 0 0 0 .9 0V6.9a.45.45 0 0 0-.9 0zM10.15 5.9v4.2a.45.45 0 0 0 .9 0V5.9a.45.45 0 0 0-.9 0zM11.75 6.9v2.2a.45.45 0 0 0 .9 0V6.9a.45.45 0 0 0-.9 0z"/>';
const sideIcon = body => svg(16, body);
function renderSides() {
  const s = choice("seg", null, tr("sidePick"), null, [["windows", sideIcon(WINDOWS), el("span", { class: "sr" }, tr("sideWindows"))], ["app", sideIcon(OURS), el("span", { class: "sr" }, tr("sideApp"))]], side, v => v !== side && go(lastIn[v]));
  s.prepend(el("span", { class: "thumb" }));
  for (const [i, k] of ["sideWindows", "sideApp"].entries()) s.querySelectorAll("button")[i].title = tr(k);
  morph($("sides"), el("div", { id: "sides" }, s));
}
/** One movement from the old to the new: the old picks up speed and goes, the new goes on from there and comes to rest.
    `way` is to the right or back, `rise` further down or up. */
function pass(old, next, way, rise = 0) {
  const OUT = 100, IN = 340, off = n => way ? `translateX(${n * way}px)` : `translateY(${n * (rise || .4)}px)`;
  next.animate([{ transform: off(32) }, { transform: "none" }], { duration: IN, delay: OUT, easing: "cubic-bezier(.17, 1.12, .32, 1)", fill: "backwards" });
  next.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 170, delay: OUT, easing: "cubic-bezier(.2, .6, .4, 1)", fill: "backwards" });
  return old.animate([{ opacity: 1, transform: "none" }, { opacity: 0, transform: off(-20) }], { duration: OUT, easing: "cubic-bezier(.6, 0, 1, .7)", fill: "forwards" }).finished;
}
/** The other list comes from its side of the switch, after the old one has gone. */
function turnNav() {
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const way = side === "app" ? 1 : -1;
  const old = $("nav").cloneNode(true), nav = $("nav");
  old.id = "oldnav";
  old.inert = true;
  Object.assign(old.style, { left: nav.offsetLeft + "px", top: nav.offsetTop + "px", width: nav.offsetWidth + "px", height: nav.offsetHeight + "px" });
  document.querySelector("#oldnav")?.remove();
  $("list").append(old);
  pass(old, $("nav"), way).finally(() => old.remove());
  $("mark").animate([{ opacity: 0 }, { opacity: 0, offset: .4 }, { opacity: 1 }], { duration: 300, easing: "ease-in-out" });
}

function renderNav() {
  const q = fold($("q").value.trim());
  const icon = pageIcon;
  const items = [];
  // Other files add pages too; About stays last.
  for (const p of Object.keys(PAGES).sort((a, b) => (a === "about") - (b === "about"))) {
    if (!q) {
      if (PAGES[p].hidden || PAGES[p].parent || (PAGES[p].group ?? "app") !== side) continue;
      if (PAGES[p].gap) items.push(el("div", { class: "gap" }));
      items.push(el("button", { "aria-current": p === top_(page) && "page", "data-id": p, onclick: () => go(p) }, icon(p), tr(p)));
      continue;
    }
    if (PAGES[p].deep) continue;
    if (fold(tr(p)).includes(q)) items.push(el("button", { onclick: () => go(p) }, icon(p), tr(p)));
    for (const f of PAGES[p].finds) {
      if (fold(tr(f)).includes(q)) items.push(el("button", { onclick: () => go(p, f) }, icon(p), el("span", {}, tr(f), el("small", {}, tr(p)))));
    }
  }
  morph($("nav"), el("nav", { id: "nav" }, ...(items.length ? items : [el("p", {}, tr("nothing")), el("div", { class: "ledge", "data-id": "nova" }, nova("lost", true))])));
  if (renderNav.page !== page) $("list").querySelector("[aria-current]")?.scrollIntoView({ block: "nearest" });
  renderNav.page = page;
  // A search is only about pages.
  $("account").hidden = !!q;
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
  const n = $("list").getBoundingClientRect();
  // A row scrolled out of the list takes its highlight along.
  const cut = [n.top - r.top, r.bottom - n.bottom].map(v => Math.min(r.height, Math.max(0, v)));
  // Measured from the list, which may be sliding in.
  const x = n.left - s.left + b.offsetLeft;
  const next = { translate: `${x}px ${r.top - s.top}px`, width: r.width + "px", height: r.height + "px", clipPath: `inset(${cut[0] || -20}px -20px ${cut[1] || -20}px)` };
  const text = JSON.stringify(next);
  if (text === placeMark.last && placeMark.page === page) return;
  const glide = placeMark.page && placeMark.page !== page && !matchMedia("(prefers-reduced-motion: reduce)").matches;
  const { translate, width, height, clipPath } = getComputedStyle(m), was = { translate, width, height, clipPath };
  m.className = "";
  placeMark.last = text;
  placeMark.page = page;
  placeMark.glide?.forEach(a => a.cancel());
  placeMark.glide = null;
  Object.assign(m.style, next);
  if (!glide) return;
  // Slow at first, then quick, a hair too far and back. On its way it is a little longer, as a drop is.
  // Only what the graphics card moves by itself, so it stays smooth while the new page is made.
  const to = r.top - s.top, far = to - (parseFloat(was.translate.split(" ")[1]) || 0), down = Math.sign(far);
  if (Math.abs(far) < 1) return;
  const long = Math.min(.34, .05 + Math.abs(far) / 900), over = down * Math.min(3, 1 + Math.abs(far) * .015), o = { duration: 270 + Math.min(110, Math.abs(far) * .3) };
  // The account is taller than the others, and a row can be cut by the edge of the list.
  const same = ["width", "height", "clipPath"].every(k => was[k] === getComputedStyle(m)[k]);
  const from = same ? { translate: was.translate } : was, end = same ? { translate: next.translate } : next;
  m.style.transformOrigin = down > 0 ? "50% 0" : "50% 100%";
  placeMark.glide = [
    m.animate([{ ...from, easing: "cubic-bezier(.6, 0, .3, 1)" }, { ...end, translate: `${x}px ${to + over}px`, offset: .72, easing: "cubic-bezier(.45, 0, .4, 1)" }, end], o),
    m.animate([{ transform: "none", easing: "cubic-bezier(.6, 0, .6, 1)" }, { transform: `scaleY(${1 + long})`, offset: .32, easing: "cubic-bezier(.3, 0, .4, 1)" }, { transform: "none", offset: .74 }, { transform: "none" }], o),
  ];
}

function render() {
  const root = document.documentElement;
  const theme = val("settings_theme");
  root.lang = sk() ? "sk" : "en";
  root.dataset.theme = theme === "auto" ? (systemDark.matches ? "dark" : "light") : theme;
  // The colours are ours and always the same; Windows only adds what is behind the window, under the sidebar.
  root.toggleAttribute("data-clear", state.glass);
  root.toggleAttribute("data-glass", state.glass || val("win_glass") === "1");
  const dark = root.dataset.theme === "dark", look = theme + dark + state.glass;
  if (render.look !== look) {
    render.look = look;
    backend.call("look", { theme, dark }).catch(e => toast(String(e)));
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

  if (sideOf(page) !== side) {
    // Asked first: the old list is still there.
    side = sideOf(page);
    turnNav();
    placeMark.page = null;
    $("list").scrollTop = 0;
  }
  if (!PAGES[page].hidden) lastIn[side] = page;
  renderSides();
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

/** In the middle of a page until its data come: what is loading, or why it failed. The text is `load_<page>`. */
const loading = (id, error = "", again) => el("div", { class: "loading", "data-id": error ? "loadFailed" : "loading", role: "status" },
  error ? null : gem(), el("strong", {}, tr(error ? "loadFailed" : "loading")), el("p", {}, error || tr("load_" + id)),
  error ? el("button", { class: "btn", onclick: again }, tr("again")) : null);

/** In the order of the sidebar; the account stands above it and About is last. */
const placeInList = p => p === "account" ? -1 : p === "about" ? 1e3 : Object.keys(PAGES).indexOf(p);
/** A page below another comes from the right, the way back goes there; others come from where they lie in the sidebar. */
function slide(old, view) {
  const box = $("page");
  const from = old?.dataset.id;
  const near = from && top_(from) === top_(page), list = p => PAGES[top_(p)].group ?? "app";
  // To the other list of the sidebar as the list itself goes; in one list by which page stands further down.
  // A page below a page below has `deep`.
  const level = p => PAGES[p].deep ?? +!!PAGES[p].parent;
  const way = !from ? 0 : near ? Math.sign(level(page) - level(from)) : (list(page) === "app") - (list(from) === "app");
  const rise = !from || near ? 0 : Math.sign(placeInList(top_(page)) - placeInList(top_(from)));
  document.querySelector(".leaving")?.remove();
  if (!from || matchMedia("(prefers-reduced-motion: reduce)").matches) return box.replaceChildren(view);
  view.className = "slid";
  const gone = el("div", { class: "leaving", inert: true, "aria-hidden": "true", style: `top:${box.offsetTop}px;height:${box.offsetHeight}px` });
  old.style.marginTop = -box.scrollTop + "px";
  box.replaceChildren(view);
  gone.append(old);
  box.after(gone);
  pass(old, view, way, rise).finally(() => gone.remove());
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
$("list").addEventListener("scroll", () => { $("list").toggleAttribute("data-down", $("list").scrollTop > 4); placeMark(); });
new ResizeObserver(() => state && placeMark()).observe($("list"));
$("page").addEventListener("scroll", hideTip);
systemDark.addEventListener("change", () => state && render());
addEventListener("contextmenu", e => e.target.tagName !== "INPUT" && e.preventDefault());
addEventListener("keydown", e => {
  if (e.ctrlKey && e.key === "f") { e.preventDefault(); $("q").focus(); }
});

reload().catch(e => { state = { values: {}, version: "", running: false, autostart: false, glass: false }; render(); toast(String(e)); })
  .finally(() => { backend.onChange(() => reload().catch(e => toast(String(e)))); backend.show(); });

visits.start();
