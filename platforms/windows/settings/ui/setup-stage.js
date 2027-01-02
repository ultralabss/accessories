"use strict";
/* The desktop beside the steps. It shows the chosen settings on a few made-up things and touches nothing real. */

const LINE = {
  cloud: '<path d="M4.4 12h6.4a2.6 2.6 0 0 0 .3-5.2A3.8 3.8 0 0 0 3.9 7.5 2.3 2.3 0 0 0 4.4 12z"/>',
  find: '<circle cx="7" cy="7" r="4"/><path d="m10 10 3 3"/>',
  sliders: '<path d="M2.5 5h6M12 5h1.5M2.5 11H4M7.5 11h6"/><circle cx="10.2" cy="5" r="1.7"/><circle cx="5.8" cy="11" r="1.7"/>',
  wifi: '<path d="M2.5 6.6a8 8 0 0 1 11 0M4.7 9a4.8 4.8 0 0 1 6.6 0M8 11.8v.1"/>',
  blue: '<path d="m4.6 5.2 6.4 5.4L8 13V3l3 2.4-6.4 5.4"/>',
  moon: '<path d="M12.8 9.6A5.2 5.2 0 0 1 6.4 3.2a5.2 5.2 0 1 0 6.4 6.4z"/>',
  headset: '<path d="M3 9.4V8a5 5 0 0 1 10 0v1.4"/><rect class="f" x="2" y="8.8" width="3" height="4.4" rx="1.4"/><rect class="f" x="11" y="8.8" width="3" height="4.4" rx="1.4"/>',
  photo: '<rect x="2" y="3" width="12" height="10" rx="2.2"/><circle cx="5.6" cy="6.4" r="1.2"/><path d="m3 12 3.6-3.4 2 1.8 2.6-2.9L14 10.6"/>',
  phone: '<rect x="4.6" y="1.8" width="6.8" height="12.4" rx="1.8"/><path d="M7.2 12h1.6"/>',
  mic: '<rect x="6.2" y="2.4" width="3.6" height="6.8" rx="1.8"/><path d="M4 7.6a4 4 0 0 0 8 0M8 11.6v2"/>',
  call: '<path class="f" d="M4.3 2.2c.5-.3 1.1-.1 1.4.4l1 1.8c.3.5.2 1-.2 1.4l-.8.8c.7 1.5 1.8 2.6 3.3 3.3l.8-.8c.4-.4 1-.5 1.4-.2l1.8 1c.5.3.7.9.4 1.4-.6 1.2-1.6 2-2.9 1.9C6.4 12.8 3 9.3 2.6 5.1 2.5 3.8 3.2 2.8 4.3 2.2z"/>',
  chat: '<path class="f" d="M8 2.6c3.3 0 5.8 2.1 5.8 4.9S11.3 12.4 8 12.4c-.6 0-1.2-.1-1.7-.2L3.4 13.6l.5-2.4C2.8 10.3 2.2 9 2.2 7.5 2.2 4.7 4.7 2.6 8 2.6z"/>',
  sun: '<circle cx="8" cy="8" r="2.4"/><path d="M8 2.6v.6M8 12.8v.6M2.6 8h.6M12.8 8h.6M4.2 4.2l.4.4M11.4 11.4l.4.4M11.8 4.2l-.4.4M4.6 11.4l-.4.4"/>',
  sound: '<path d="M3 6.4v3.2h2l2.8 2.2V4.2L5 6.4zM10.4 6a3 3 0 0 1 0 4M12 4.4a5.2 5.2 0 0 1 0 7.2"/>',
  bolt: '<path class="f" d="M9 1.8 3.6 9h3.6L6.6 14.2 12.4 7H8.8z"/>',
  up: '<path d="m4.5 9.8 3.5-3.6 3.5 3.6"/>',
  more: '<path d="m6 3.5 4.5 4.5L6 12.5"/>',
  folder: '<path class="f" d="M1.8 4.6c0-.9.7-1.6 1.6-1.6h2.7l1.5 1.5h5c.9 0 1.6.7 1.6 1.6v5.4c0 .9-.7 1.6-1.6 1.6H3.4c-.9 0-1.6-.7-1.6-1.6z"/>',
  windows: '<path class="f" d="M2.4 2.4h5.2v5.2H2.4zM8.4 2.4h5.2v5.2H8.4zM2.4 8.4h5.2v5.2H2.4zM8.4 8.4h5.2v5.2H8.4z"/>',
  bin: '<path d="M3.4 4.6h9.2M6.4 4.4V3h3.2v1.4M4.4 4.8l.6 8.2h6l.6-8.2"/>',
  back: '<path class="f" d="M7.6 4 2.4 8l5.2 4zM13.4 4 8.2 8l5.2 4z"/>',
  pause: '<path class="f" d="M4.6 3.4h2.4v9.2H4.6zM9 3.4h2.4v9.2H9z"/>',
  next: '<path class="f" d="m8.4 4 5.2 4-5.2 4zM2.6 4l5.2 4-5.2 4z"/>',
  calc: '<rect x="3.4" y="2" width="9.2" height="12" rx="2"/><path d="M5.8 5h4.4M5.8 8.4h.1M8 8.4h.1M10.2 8.4h.1M5.8 11h.1M8 11h.1M10.2 11h.1"/>',
  clip: '<rect x="3.6" y="3.2" width="8.8" height="10.6" rx="2"/><path d="M6.2 3.2c0-.8.6-1.4 1.8-1.4s1.8.6 1.8 1.4M6 7.4h4M6 10.2h2.6"/>',
  update: '<path d="M8 2.6v7M5.2 7 8 9.8 10.8 7M3 12.8h10"/>',
  gauge: '<path d="M2.6 11.4a5.8 5.8 0 1 1 10.8 0M8 9.6l2.6-3.2"/>',
  shield: '<path d="M8 2 3.4 3.8v3.6c0 3 1.9 5.3 4.6 6.6 2.7-1.3 4.6-3.6 4.6-6.6V3.8zM6.2 8l1.3 1.3L10 6.8"/>',
  calendar: '<rect x="2.4" y="3.2" width="11.2" height="10.4" rx="2.2"/><path d="M2.4 6.6h11.2M5.4 2v2M10.6 2v2"/>',
  clock: '<circle cx="8" cy="8" r="5.6"/><path d="M8 4.8V8l2.2 1.4"/>',
  screen: '<rect x="2" y="3" width="12" height="8" rx="1.8"/><path d="M5.8 13.4h4.4"/>',
  apps: '<rect x="2.6" y="2.6" width="4.4" height="4.4" rx="1.3"/><rect x="9" y="2.6" width="4.4" height="4.4" rx="1.3"/><rect x="2.6" y="9" width="4.4" height="4.4" rx="1.3"/><rect x="9" y="9" width="4.4" height="4.4" rx="1.3"/>',
};
const line = (name, cls) => { const s = svg(16, LINE[name]); s.setAttribute("class", "ln " + (cls ?? "")); return s; };
const span = (cls, ...kids) => el("span", { class: cls }, ...kids);
/** Something that is there or fades away; it stays in the page, so both can be seen. */
const shown = (cls, on, ...kids) => el("div", { class: cls + (on ? "" : " gone"), "data-id": cls.split(" ")[0] }, ...kids);

/** What the island tells about now; `beat` moves it on. */
let beat = 0, over = false;
function islandNow() {
  // A page of the settings shows what it is about.
  if (typeof liveIsland === "function") return liveIsland();
  if (step().id === "discord") {
    const talk = [["call", "talk"], ["discord_notify", "note"]].filter(([k]) => val(k) === "1" && (k === "call" || val("island_notify") === "1"));
    if (talk.length) return talk[beat % talk.length][1];
  }
  const all = [["music", "music"], ["music", "big"], ["island_notify", "note"], ["volume", "volume"], ["power", "power"]].filter(([k, s]) => val(k) === "1" && (s !== "big" || val("hover") === "1" || val("visibility") === "edge"));
  if (over && val("music") === "1") return "big";
  return (step().id === "island" ? all[beat % all.length] : all[0])?.[1] ?? "idle";
}
function islandStage() {
  const art = () => el("i", { class: "art" });
  const bars = () => span("bars", ...[10, 16, 12, 18, 9].map(h => el("u", { style: `height:${h}px` })));
  // With "on mouse approach" it hides in every other beat.
  const away = $("stage") && val("visibility") === "edge" && !over && step().id !== "discord" && (step().id !== "island" || beat % 3 === 2);
  return el("div", { class: `isle ${val("placement")}${state.running ? "" : " gone"}${away ? " away" : ""}`, "data-id": "isle", "data-now": islandNow() },
    span("v-music", art(), "Midnight City", bars()),
    span("v-big", span("top", art(), span("names", el("b", {}, "Midnight City"), "M83"), bars()), span("time", el("u")), span("keys", line("back"), line("pause"), line("next"))),
    span("v-volume", line("sound"), span("meter", el("u")), "64"),
    span("v-power", line("bolt", "green"), tr("s_charge"), el("b", {}, "82 %")),
    span("v-talk", line("call", "green"), span("heads", ...["#ff9f0a", "#5e5ce6", "#30b0c7"].map(c => el("i", { style: `--c:${c}` }))), bars()),
    span("v-note", span("from", line("chat")), span("names", el("b", {}, tr("s_dcWho")), tr("s_dcSays"))),
    ...(typeof liveIsland === "function" ? liveParts() : []), span("v-idle"));
}

const APPS = [["#3478f6", "folder"], ["#34c759", "sound"], ["#ff9500", "calendar"], ["#af52de", "moon"], ["#ff3b30", "clip"]];
const DAY = () => { const d = new Date(); return [sampleDate(val("bar_date")), d.toLocaleTimeString(sk() ? "sk" : "en", { hour: "2-digit", minute: "2-digit", hour12: false })]; };

function trayStage() {
  const beside = place() === "dock", menu = val("tray_icons") === "menu";
  const [day, time] = DAY();
  return shown(`tray at-${beside ? "dock" : place()}`, val("bar") === "1",
    menu ? line("up") : null, ...(menu || beside ? [] : [el("i", { style: "--c:#af52de" }), el("i", { style: "--c:#34c759" })]),
    val("weather") === "1" && !beside ? span("sky", line("cloud"), "−2°") : null,
    line("find"), line("sliders"), span("when", beside ? null : el("span", {}, day), el("b", {}, time)));
}

function controlStage(on) {
  const win = val("control_look") === "windows";
  const tile = (icon, name, lit) => span("tl" + (lit ? " lit" : ""), line(icon), win ? null : span("", name));
  const bar = (name, icon, at) => span("sl", win ? null : el("b", {}, name), span("", line(icon), span("meter", el("u", { style: `width:${at}%` }))));
  return shown(`cc ${val("control_look")} at-${place()}`, on,
    span("tls", tile("wifi", "Wi-Fi", true), tile("blue", "Bluetooth", true), tile("moon", tr("dark"), false), tile("mic", tr("mic"), false)),
    bar(tr("s_brightness"), "sun", 46), bar(tr("s_sound"), "sound", 64));
}

function menuStage(kind, on, own, rows) {
  return shown(`${kind} pop${own ? "" : " plain"}`, on, ...rows.map(([text, arrow], i) => text ? span("it" + (i === 1 ? " hot" : ""), text, arrow ? line("more") : null) : el("hr")));
}

function searchStage(on) {
  const win = val("search_look") === "windows";
  return shown(`spot ${val("search_look")}`, on,
    span("ask", line("find"), span("", tr("s_query")), el("i")),
    span("hit hot", span("ic", line("calc")), span("", tr("s_calc"), el("small", {}, tr("s_app")))),
    val("search_files") === "1" ? span("hit", span("ic grey", line("folder")), span("", tr("s_calc").toLowerCase() + ".xlsx", el("small", {}, tr("s_docs")))) : null,
    val("search_clip") === "1" ? span("hit", span("ic grey", line("clip")), span("", "“" + tr("s_query") + " 2026”", el("small", {}, tr("s_clip")))) : null,
    win ? span("pins", ...APPS.map(([c, i]) => el("i", { style: `--c:${c}` }, line(i)))) : null);
}

function windowStage(on) {
  const mac = val("win_mac") === "1", at = mac ? val("win_buttons") : "off";
  const side = [["s_docs", "folder"], ["s_downloads", "update"], ["s_photos", "sun"], ["s_music", "sound"]];
  const keys = at === "off" ? span("wkeys", ...['<path d="M3 8h10"/>', '<rect x="3.5" y="3.5" width="9" height="9" rx="1"/>', '<path d="m3.5 3.5 9 9M12.5 3.5l-9 9"/>'].map(p => svg(16, p))) : span("mkeys", el("i"), el("i"), el("i"));
  return shown(`win b-${at}${mac && val("win_round") === "1" ? " round" : ""}${val("win_glass") === "1" ? " clear" : ""}`, on,
    span("tb", keys, span("tt", tr("s_docs"))),
    span("in", span("sb", ...side.map(([t, i], n) => span(n ? "" : "hot", line(i), tr(t)))), span("fs", ...Array.from({ length: 6 }, () => span("", line("folder"), el("u"))))));
}

function dockStage() {
  const size = Math.round(val("dock_size") * .84), full = val("dock_look") === "full";
  const more = [val("dock_downloads") === "1" && ["#8e8e93", "update"], val("dock_bin") === "1" && ["#8e8e93", "bin"]].filter(Boolean);
  return shown(`dk p-${val("dock_pos")}${full ? " full" : ""}`, val("dock") === "1",
    ...[...APPS, ...more].map(([c, i], n) => el("i", { class: n >= APPS.length ? "last" : null, "data-id": i, style: `--c:${c}` }, line(i), n === 1 && val("dock_badges") === "1" ? el("em", {}, "3") : null)));
}

/** How wide the two bubbles beside the island are: whole, or as wide as the island leaves them. */
const fit = {};
const ISLE = { music: 156, big: 292, volume: 196, power: 186, talk: 150, note: 214, idle: 84 };
function makeRoom() {
  const box = $("stage"), isle = box.querySelector(".isle");
  const wide = isle.matches(".gone, .away") ? 0 : ISLE[isle.dataset.now] ?? 0;
  for (const [name, find] of [["appm", ".appm"], ["tray", ".tray:not(.at-dock)"]]) {
    const e = box.querySelector(find);
    if (!e) { delete fit[name]; continue; }
    // The contents never wrap or shrink, so they say how wide it would be.
    const whole = Math.ceil(e.querySelector(".in").offsetWidth);
    const room = wide ? (box.clientWidth - wide) / 2 - 10 - 7 : whole;
    fit[name] = Math.min(whole, room);
    e.style.width = fit[name] + "px";
    e.classList.toggle("tight", room < whole);
  }
}
/** A bubble that can give way. Its contents are there twice, sharp and blurred, and `tight` fades between them towards the
    island. It starts as it was, so that a redraw changes nothing before `makeRoom`. */
function fitted(name, e) {
  if (e.matches(".at-dock")) return e;
  const old = $("stage").querySelector("." + name), inside = span("in", ...e.childNodes);
  e.append(span("clip sharp", inside), span("clip soft", inside.cloneNode(true)));
  if (fit[name]) { e.style.width = fit[name] + "px"; e.classList.toggle("tight", !!old?.classList.contains("tight")); }
  return e;
}

function drawStage() {
  const at = step().id, tray = val("bar") === "1";
  const cc = at === "bar" && tray && val("control_center") === "own";
  const pops = at === "menus";
  const spot = at === "search" && val("search") === "1";
  const view = el("div", { "data-id": "scene", class: `scene s-${at} ${val("style")}${val("dock_pos") === "bottom" || val("dock") !== "1" ? "" : " beside-" + val("dock_pos")}`, style: `--size:${Math.round(val("dock_size") * .84)}px` },
    windowStage(!cc && !pops && !spot),
    fitted("appm", shown("appm", tray && val("app_menu") === "1", line("windows"), el("b", {}, tr("s_files")), tr("s_edit"))),
    dockStage(), fitted("tray", trayStage()), controlStage(cc),
    menuStage("traym", pops && tray, val("tray_menus") === "1", [["Discord"], [tr("mic")], [tr("s_sound"), true], [null], [tr("close")]]),
    menuStage("deskm", pops && val("desktop") === "1", val("desktop_menu") === "1", [[tr("s_newFolder")], [tr("s_sortBy"), true], [tr("s_paste")], [null], [tr("s_wallpaper")]]),
    searchStage(spot), islandStage());
  const old = $("stage").firstElementChild;
  if (old) morph(old, view); else $("stage").replaceChildren(view);
  makeRoom();
}

/** Icons grow around the pointer, as in the dock itself. `at` is a place on the screen, or null. */
function swell(at, box = $("stage")) {
  const d = box.querySelector(".dk");
  if (!d) return;
  const tall = !d.classList.contains("p-bottom");
  for (const i of d.querySelectorAll(":scope > i")) {
    const c = tall ? i.offsetTop + d.offsetTop + i.offsetHeight / 2 : i.offsetLeft + d.offsetLeft + i.offsetWidth / 2;
    const far = at == null || val("dock_zoom") !== "1" ? 1 : Math.min(1, Math.abs(at - c) / 95);
    i.style.setProperty("--grow", (.42 * (1 + Math.cos(Math.PI * far)) / 2).toFixed(3));
  }
}
let sweeping = 0;
/** Shows the magnification once by itself. */
function sweep() {
  const d = $("stage").querySelector(".dk"), id = ++sweeping;
  if (!d || val("dock_zoom") !== "1" || calm.matches) return swell(null);
  const tall = !d.classList.contains("p-bottom"), from = tall ? d.offsetTop : d.offsetLeft, long = tall ? d.offsetHeight : d.offsetWidth, start = performance.now();
  const go = now => {
    if (id !== sweeping) return;
    const t = (now - start) / 1300;
    if (t >= 1) return swell(null);
    swell(from - 60 + (long + 120) * (.5 - .5 * Math.cos(Math.PI * t)));
    requestAnimationFrame(go);
  };
  requestAnimationFrame(go);
}
const calm = matchMedia("(prefers-reduced-motion: reduce)");

if ($("stage")) {
$("stage").addEventListener("pointermove", e => {
  const box = $("stage").getBoundingClientRect(), d = $("stage").querySelector(".dk")?.getBoundingClientRect(), i = $("stage").querySelector(".isle")?.getBoundingClientRect();
  if (d) {
    const near = e.clientX > d.left - 12 && e.clientX < d.right + 12 && e.clientY > d.top - 12 && e.clientY < d.bottom + 12;
    if (near) { sweeping++; swell(val("dock_pos") === "bottom" ? e.clientX - box.left : e.clientY - box.top); swell.on = true; }
    else if (swell.on) { swell.on = false; swell(null); }
  }
  const edge = val("visibility") === "edge", top = e.clientY - box.top;
  const on = !!i && state.running && e.clientX > i.left && e.clientX < i.right && (edge ? top < (over ? 150 : 24) : e.clientY > i.top && e.clientY < i.bottom) && (edge || val("hover") === "1");
  if (on !== over) { over = on; drawStage(); }
});
$("stage").addEventListener("pointerleave", () => { swell(null); if (over) { over = false; drawStage(); } });
}
setInterval(() => { if ($("stage") && state && !over && ["island", "discord"].includes(step().id) && document.visibilityState === "visible") { beat++; drawStage(); } }, 2600);
