"use strict";
/* The first setup: one question at a time, shown at once on the desktop beside it. */

/** The Ultra Labs mascot, drawn in nova.js. */
const mascot = mood => span(`mascot m-${mood}`, nova(mood));

let at = 0, device = null, autostart = null, busy = false;
/** Whether this build looks for new versions; one without a signing key, or older than that, does not. */
let updating = false;
/** Signing in happens in the browser; meanwhile it can be called off or left behind. Without a server there is nothing to press. */
let signing = false;
async function signIn() {
  if (signing) return;
  signing = true;
  render();
  try {
    // Signing in makes this computer a device, so its name comes first.
    if (device?.trim()) await backend.call("rename_device", { name: device.trim() });
    await backend.call("account_sign_in");
  } catch (e) {
    if (e !== "cancelled") toast(tr(["offline", "denied", "time", "full", "taken"].includes(e) ? "s_sign_" + e : "s_sign_failed"));
  }
  signing = false;
  last = "";
  await reload().catch(e => toast(String(e)));
}
const signOff = () => signing && backend.call("account_cancel").catch(() => {});
function accountCard() {
  const who = state.account, ready = state.account_ready;
  const does = who ? span("v", tr("s_signed")) : !ready ? span("v", tr("s_soon")) : el("button", { class: "btn", "data-id": "sign", onclick: signing ? signOff : signIn }, tr(signing ? "s_signStop" : "s_sign"));
  return card(named("account", el("div", { class: "row acc" }, el("ultra-blob", { class: "avatar", seed: blobSeed(who?.id), size: 34 }), el("div", { class: "l" }, who?.name ?? tr("s_account"), el("small", {}, state.device ?? "")), does)),
    who ? null : el("div", { class: "row note", "data-id": "accountNote" }, tr(signing ? "s_signWait" : ready ? "s_signText" : "s_accountText")));
}
const flags = (...keys) => keys.map(([key, id, note]) => flag(key, id, note));
const big = (id, key, options, ...how) => el("div", { class: "row big", "data-id": id }, el("div", { class: "l" }, tr(id)), choice("tiles", "tile", tr(id), key, options, ...how));
const either = (id, key, options, note) => row(id, tr(id), note && tr(note), segments(key, tr(id), options));
/** A card with one switch at the top and the rest only while it is on. */
const main = (id, on, f, ...rest) => card(named(id, el("div", { class: "row lead" }, el("div", { class: "l" }, tr(id)), toggle(tr(id), on, f))), ...(on ? rest.filter(Boolean) : []));
const lead = (key, id, ...rest) => main(id, val(key) === "1", on => set(key, on ? "1" : "0"), ...rest);

const COLORS = { files: "#0a84ff", drop: "#30b0c7", clip: "#ff375f", icons: "#ff9500", vpn: "#34c759", optimize: "#5e5ce6", calendar: "#ff3b30", widgets: "#30b0c7", switch: "#5e5ce6", win_return: "#0a84ff" };
const feature = (id, icon, name, text, control) => el("div", { class: "row feat", "data-id": id }, el("span", { class: "ico", style: `--c:${COLORS[id]}` }, line(icon)), el("div", { class: "l" }, tr(name), el("small", {}, tr(text))), control);
const featureSwitch = (id, icon, name, text, key) => feature(id, icon, name, text, toggle(tr(name), val(key) === "1", on => set(key, on ? "1" : "0")));

async function setDrop(on) {
  await set("drop", on ? "1" : "0");
  // Before the end of the first setup nothing runs; it starts with the rest.
  if (on && !state.setup) await change("open_drop", { hidden: true });
}
/** Turning the island on or off takes it a moment while it runs. */
async function setIsland(on) {
  state.running = on;
  render();
  await change("set_running", { on });
  if (!state.setup) setTimeout(reload, 900);
}

const madeBy = () => el("button", { class: "made", "data-id": "made", title: tr("s_madeSite"), onclick: () => backend.call("system_open", { link: "https://ultra-labs.eu" }).catch(e => toast(String(e))) },
  gem(), el("span", {}, tr("s_made"), " ", el("b", {}, "Ultra Labs")), svg(10, '<path d="M3 7 7 3M3.6 3H7v3.4"/>'));

const STEPS = [
  { id: "welcome", body: () => [card(either("lang", "lang", [["auto", tr("auto")], ["sk", "Slovenčina"], ["en", "English"]])), madeBy()] },
  { id: "style", body: () => [card(big("looks", null, Object.keys(LOOKS).map(l => [l, el("span", { class: "pic whole " + l }, el("i"), el("b", {}, ...DOCK.map(c => el("u", { style: `background:${c}` })))), tr("look_" + l)]), look(), l => change("set", { values: Object.entries(LOOKS[l]) })))] },
  { id: "look", body: () => [
    card(big("s_material", "style", ["glass", "solid"].map(k => [k, span("pic", islandPicture(k)), tr(k)])), big("s_theme", "settings_theme", ["light", "dark", "auto"].map(t => [t, desktop(t), tr(t)]))),
    card(el("div", { class: "row big", "data-id": "accent" }, el("div", { class: "l" }, tr("accent")), choice("swatches", "swatch", tr("accent"), "accent", ["windows", ...Object.keys(ACCENTS)].map(a => [a, el("i", { style: `--a:${accent(a)}` }), el("span", {}, tr(a))])))),
  ] },
  { id: "island", body: () => [
    main("show", state.running, setIsland,
      either("placement", "placement", [["floating", tr("floating")], ["attached", tr("s_attached")]]),
      either("visibility", "visibility", [["always", tr("always")], ["edge", tr("edge")]], "edgeNote"),
      val("visibility") === "edge" ? null : flag("hover", "hover", "hoverNote"),
      either("sounds", "sounds", [["glass", tr("soundGlass")], ["soft", tr("soundSoft")], ["off", tr("soundOff")]], "soundsNote")),
    ...(state.running ? [card(...flags(["music", "music"], ["island_notify", "s_notify"], ["volume", "volume"], ["power", "power"], ["headset", "headset", "headsetNote"]))] : []),
  ] },
  { id: "discord", body: () => state.running ? [
    card(flag("call", "s_call", "s_callNote"),
      // Discord's notifications come with all the others, so they need those on as well.
      row("discord_notify", tr("s_dcNotify"), tr("s_dcNotifyNote"), toggle(tr("s_dcNotify"), val("discord_notify") === "1" && val("island_notify") === "1", on => change("set", { values: on ? [["island_notify", "1"], ["discord_notify", "1"]] : [["discord_notify", "0"]] })))),
    ...(val("call") === "1" ? [card(el("div", { class: "row note", "data-id": "dcWhy" }, tr(state.setup ? "s_dcLater" : "s_dcWhy")), ...discordRows())] : []),
  ] : [card(el("div", { class: "row note", "data-id": "none" }, tr("s_dcNone")))] },
  { id: "bar", body: () => [
    lead("bar", "bar",
      row("bar_place", tr("bar_place"), null, menu("bar_place", tr("bar_place"), [["corner", tr("corner")], ...(state.running ? [["island", tr("nextIsland")]] : []), ...(val("dock") === "1" ? [["dock", tr("nextDock")]] : [])], place())),
      either("tray_icons", "tray_icons", [["row", tr("inRow")], ["menu", tr("inMenu")]], "tray_iconsNote"),
      flag("weather", "weather"),
      row("control_center", tr("control_center"), tr("control_centerNote"), toggle(tr("control_center"), val("control_center") === "own", on => set("control_center", on ? "own" : "windows"))),
      val("control_center") === "own" ? either("control_look", "control_look", MAC_WINDOWS) : null),
  ] },
  { id: "dock", body: () => [
    lead("dock", "dock",
      either("dock_look", "dock_look", [["floating", tr("floatingDock")], ["full", tr("fullDock")]]),
      either("dock_pos", "dock_pos", [["left", tr("left")], ["bottom", tr("bottom")], ["right", tr("right")]]),
      row("dock_size", tr("dock_size"), null, slider("dock_size", tr("dock_size"), 28, 80)),
      flag("dock_zoom", "dock_zoom"), flag("dock_badges", "dock_badges", "dock_badgesNote"), flag("dock_downloads", "dock_downloads", "dock_downloadsNote"), flag("dock_bin", "dock_bin")),
    // The taskbar always stays when there is no dock.
    ...(val("dock") === "1" ? [card(row("taskbar", tr("taskbar"), null, toggle(tr("taskbar"), val("taskbar") === "hide", on => set("taskbar", on ? "hide" : "keep"))))] : []),
  ] },
  { id: "menus", body: () => {
    const rows = [...(val("bar") === "1" ? flags(["tray_menus", "tray_menus", "tray_menusNote"], ["app_menu", "app_menu", "app_menuNote"]) : []), ...(val("desktop") === "1" ? flags(["desktop_menu", "desktop_menu", "desktop_menuNote"]) : [])];
    return [rows.length ? card(...rows) : card(el("div", { class: "row note", "data-id": "none" }, tr("s_menusNone")))];
  } },
  { id: "search", body: () => [lead("search", "search_on", either("search_look", "search_look", MAC_WINDOWS), ...flags(["search_key", "search_key", "search_keyNote"], ["search_files", "search_files", "search_filesNote"], ["search_clip", "search_clip", "search_clipNote"], ["search_web", "search_web", "search_webNote"]))] },
  { id: "windows", body: () => [
    lead("win_mac", "win_mac",
      either("win_buttons", "win_buttons", [["left", tr("left")], ["right", tr("right")], ["off", tr("soundOff")]], "win_buttonsNote"),
      ...(val("win_buttons") === "left" ? [flag("win_shift", "win_shift", "win_shiftNote"), flag("win_strip", "win_strip", "win_stripNote")] : []),
      val("win_buttons") === "off" ? null : flag("win_grow", "win_grow", "win_growNote"), flag("win_round", "win_round", "win_roundNote")),
    card(flag("win_glass", "win_glass", "win_glassNote"), row("win_open", tr("win_open"), tr("win_openNote"), toggle(tr("win_open"), val("win_open") === "normal", on => set("win_open", on ? "normal" : "any")))),
  ] },
  { id: "more", body: () => [
    card(
      featureSwitch("files", "folder", "files", "s_filesText", "files"),
      feature("drop", "update", "drop", "s_dropText", toggle(tr("drop"), val("drop") === "1", setDrop)),
      ...(val("drop") === "1" ? [row("device", tr("s_device"), tr("s_deviceNote"), deviceField()), el("div", { class: "row note", "data-id": "dropNote" }, tr("s_dropNote"))] : []),
      featureSwitch("icons", "apps", "s_icons", "s_iconsText", "desktop"),
      featureSwitch("widgets", "clock", "widgets", "s_widgetsText", "widgets")),
    card(
      featureSwitch("switch", "windows", "s_switch", "s_switchText", "switch"),
      featureSwitch("win_return", "screen", "s_return", "s_returnText", "win_return")),
    card(
      feature("vpn", "shield", "s_vpn", "s_vpnText", span("v", tr(val("bar") === "1" ? "s_inBar" : "s_needsBar"))),
      feature("calendar", "calendar", "s_calendar", "s_calendarText", span("v", tr(val("bar") === "1" ? "s_inBar" : "s_needsBar"))),
      feature("optimize", "gauge", "s_optimize", "s_optimizeText", span("v", tr("s_later")))),
  ] },
  { id: "updates", mood: "wait", body: () => [
    lead("updates", "s_wantUpdates", el("div", { class: "row note", "data-id": "wantNote" }, tr(updating ? "s_wantNow" : "s_wantNote"))),
    accountCard(),
  ] },
  { id: "done", mood: "cheer", body: () => [
    el("div", { class: "chips", "data-id": "chips" }, ...[[state.running, "s_island"], [val("bar") === "1", "s_bar"], [val("dock") === "1", "s_dock"], [val("search") === "1", "s_search"], [val("win_mac") === "1", "win_mac"], [val("files") === "1", "files"], [val("drop") === "1", "drop"], [val("desktop") === "1", "s_icons"]].filter(c => c[0]).map(([, k], n) => el("span", { style: `--n:${n}` }, svg(10, '<path d="m2 5.4 2 2 4-4.6"/>'), tr(k)))),
    card(row("autostart", tr("autostart"), tr("autostartNote"), toggle(tr("autostart"), startsAlong(), on => { autostart = on; render(); }))),
  ] },
];
const step = () => STEPS[at];
/** A new user gets the start with Windows offered as on; for others it is as they have it. */
const startsAlong = () => autostart ?? (state.setup || state.autostart);

function deviceField() {
  const e = el("input", { type: "text", class: "field", maxlength: 40, value: device ?? (state.device ?? ""), spellcheck: "false", "aria-label": tr("s_device") });
  e.addEventListener("input", () => { device = e.value; });
  return e;
}

function text(id) {
  if (id === "welcome") return tr(state.setup ? "s_welcomeNew" : "s_welcomeAgain");
  return tr(id === "done" && !state.setup ? "s_doneAgain" : `s_${id}Text`);
}

function render() {
  const root = document.documentElement, s = step(), theme = val("settings_theme");
  root.lang = sk() ? "sk" : "en";
  root.dataset.theme = theme === "auto" ? (systemDark.matches ? "dark" : "light") : theme;
  root.dataset.style = val("style");
  root.dataset.lights = val("win_mac") === "1" ? val("win_buttons") : "off";
  root.style.setProperty("--accent", accent(val("accent")));
  root.style.setProperty("--on", inkOn(accent(val("accent"))));
  const dark = root.dataset.theme === "dark";
  if (render.look !== theme + dark) {
    render.look = theme + dark;
    backend.call("look", { theme, dark }).catch(e => toast(String(e)));
  }
  document.body.dataset.step = s.id;
  for (const [id, k] of [["min", "minimize"], ["close", "close"], ["yellowlight", "minimize"], ["redlight", "close"]]) {
    $(id).title = tr(k);
    $(id).setAttribute("aria-label", tr(k));
  }

  const view = el("div", { "data-id": s.id, class: "step" + (s.id === "welcome" || s.mood ? " mid" : "") },
    s.id === "welcome" || s.mood ? mascot(s.mood ?? "hello") : null,
    el("h1", { tabindex: "-1" }, tr("s_" + s.id)), el("p", {}, text(s.id)), ...s.body());
  const old = $("page").firstElementChild;
  if (old?.dataset.id === s.id) redraw(old, view); else turn(old, view);

  const last = at === STEPS.length - 1;
  morph($("foot"), el("footer", { id: "foot" },
    at ? el("button", { class: "btn", "data-id": "back", onclick: () => go(at - 1) }, tr("back")) : el("button", { class: "btn", "data-id": "quick", onclick: () => go(STEPS.length - 2) }, tr("s_quick")),
    el("div", { class: "dots", role: "img", "data-id": "dots", "aria-label": `${tr("s_step")} ${at + 1} ${tr("s_of")} ${STEPS.length}` }, ...STEPS.map((_, n) => el("i", { class: n === at ? "now" : n < at ? "past" : null }))),
    el("button", { class: "btn next", "data-id": "next", disabled: busy, onclick: () => last ? finish() : go(at + 1) }, tr(last ? (state.setup ? "s_run" : "s_finish") : at ? "s_next" : "s_start"))));
  drawStage();
  placeThumbs();
}

/** The old step leaves, then the new one comes part by part: slowly at first, then faster, and it settles. */
let way = 1;
function turn(old, view) {
  const box = $("page");
  document.querySelector(".leaving")?.remove();
  hideTip();
  if (!old || calm.matches) { box.replaceChildren(view); box.scrollTop = 0; return; }
  const OUT = 170, up = box.scrollTop;
  const gone = el("div", { class: "leaving", inert: true, "aria-hidden": "true", style: `top:${box.offsetTop}px;height:${box.offsetHeight}px;width:${box.offsetWidth}px` });
  box.replaceChildren(view);
  box.scrollTop = 0;
  gone.append(old);
  old.style.marginTop = -up + "px";
  box.after(gone);
  old.animate([{ transform: "none", opacity: 1, filter: "blur(0)" }, { transform: `translateX(${-34 * way}px) scale(.985)`, opacity: 0, filter: "blur(4px)" }], { duration: OUT, easing: "cubic-bezier(.6, 0, .9, .5)", fill: "forwards" }).finished.finally(() => gone.remove());
  [...view.children].forEach((e, n) => {
    const delay = OUT + 30 + n * 45;
    e.animate([{ transform: `translateX(${44 * way}px)` }, { transform: "none" }], { duration: 460, delay, easing: "cubic-bezier(.45, 0, .1, 1)", fill: "backwards" });
    e.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 260, delay, easing: "ease-in-out", fill: "backwards" });
  });
}

async function go(n) {
  if (busy || n < 0 || n >= STEPS.length || n === at) return;
  signOff();
  way = n > at ? 1 : -1;
  at = n;
  beat = 0;
  render();
  $("page").querySelector("h1").focus({ preventScroll: true });
  if (step().id === "dock") setTimeout(sweep, 700);
  // Closed halfway, the first setup goes on here.
  if (state.setup) await backend.call("set", { values: [["setup", String(n)]] }).catch(e => toast(tr("failed") + e));
}

async function finish() {
  busy = true;
  render();
  try {
    await backend.call("finish_setup", { autostart: startsAlong(), device: device?.trim() || null, updates: val("updates") });
    document.body.classList.add("bye");
    setTimeout(() => backend.close(), calm.matches ? 0 : 620);
  } catch (e) {
    busy = false;
    render();
    toast(tr("failed") + e);
  }
}

let last = "";
async function reload() {
  const s = await backend.call("state"), text = JSON.stringify(s);
  if (text === last) return;
  const zoom = state && val("dock_zoom");
  state = s;
  last = text;
  render();
  if (step().id === "dock" && zoom === "0" && val("dock_zoom") === "1") sweep();
}

for (const id of ["min", "yellowlight"]) $(id).addEventListener("click", () => backend.minimize());
for (const id of ["close", "redlight"]) $(id).addEventListener("click", () => backend.close());
for (const e of ["focus", "blur"]) addEventListener(e, () => document.documentElement.toggleAttribute("data-back", !document.hasFocus()));
$("page").addEventListener("scroll", hideTip);
systemDark.addEventListener("change", () => state && render());
document.fonts.ready.then(() => state && placeThumbs());
addEventListener("contextmenu", e => e.target.tagName !== "INPUT" && e.preventDefault());
addEventListener("keydown", e => {
  if (e.key === "Enter" && !e.target.closest("button, input, select")) { e.preventDefault(); $("foot").querySelector(".next").click(); }
});

Promise.resolve().then(() => backend.call("update_state")).then(u => { updating = !!u?.possible; if (state) render(); }).catch(() => {});
backend.call("state").then(s => {
  state = s;
  last = JSON.stringify(s);
  if (s.setup) at = Math.min(STEPS.length - 1, parseInt(s.values.setup) || 0);
  render();
}).catch(e => { state = { values: {}, version: "", running: true, autostart: false, glass: false, setup: false, device: "" }; render(); toast(String(e)); })
  .finally(() => { backend.onChange(() => reload().catch(e => toast(String(e)))); backend.show(); });
