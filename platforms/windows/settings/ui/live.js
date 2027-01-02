"use strict";
/* Live examples: what a page of the settings changes, shown at once on a made-up desktop in a box above its rows. The parts of
   that desktop are those of the first setup (setup-stage.js). Loaded after all pages. Nothing here touches anything real. */
Object.assign(TEXT, {
  lv_notify: ["Nová správa", "New message"], lv_call: ["Hovor, traja ľudia", "Call, three people"], lv_headset: ["Slúchadlá", "Headphones"], lv_mic: ["Mikrofón vypnutý", "Microphone off"], lv_sharing: ["Zdieľaš obrazovku", "Sharing your screen"],
  lv_alarm: ["Budík", "Alarm"], lv_saved: ["Snímka hotová", "Screenshot taken"], lv_said: ["Dobrý deň, posielam faktúru.", "Hello, here is the invoice."], lv_phone: ["Druhé zariadenie", "The other device"], lv_trip: ["Výlet", "Trip"], lv_video: ["Video", "Video"], lv_money: ["Rozpočet", "Budget"], lv_project: ["Projekt", "Project"],
});
{
  LINE.bell ??= '<path d="M4.2 11V7.2a3.8 3.8 0 0 1 7.6 0V11l1 1.4H3.2zM6.8 14h2.4"/>';
  const SHOWS = ["music", "call", "island_notify", "volume", "power", "headset", "mic", "sharing"];
  /** What was turned on last is shown first. */
  let showing = 0, were = {};
  globalThis.liveIsland = () => {
    if (page === "alarms") return "alarm";
    if (page === "shots") return val("shot") === "1" && val("shot_after") === "island" ? "thumb" : "idle";
    if (page === "island_shows") {
      const on = SHOWS.filter(k => val(k) === "1");
      return on[showing % on.length] ?? "idle";
    }
    return val("music") === "1" ? "music" : "idle";
  };
  const next = () => {
    const now = new Date(), t = now.toTimeString().slice(0, 5), all = val("alarms").split(",").filter(Boolean).sort();
    return all.find(a => a > t) ?? all[0] ?? "07:00";
  };
  globalThis.liveParts = () => [
    span("v-live v-headset", line("headset"), tr("lv_headset"), el("b", {}, "82 %")),
    span("v-live v-call", line("sound", "green"), tr("lv_call")),
    span("v-live v-island_notify", line("bell"), tr("lv_notify")),
    span("v-live v-mic", line("mic", "red"), tr("lv_mic")),
    span("v-live v-sharing", line("screen", "green"), tr("lv_sharing")),
    span("v-live v-alarm", line("clock"), tr("lv_alarm"), el("b", {}, next())),
    span("v-live v-thumb", el("i"), tr("lv_saved")),
  ];

  const beside = () => val("dock_pos") === "bottom" || val("dock") !== "1" ? "" : " beside-" + val("dock_pos");
  /** The box. `tall` and `near` are its height and how close one looks. */
  const box = (tall, near, ...parts) => el("div", { class: "hero live", "data-id": "live-" + page, "aria-hidden": "true", style: `--tall:${tall}px;--near:${near}` },
    el("div", { "data-id": "scene", class: `scene s-${page} ${val("style")}${beside()}`, style: `--size:${Math.round(val("dock_size") * .8)}px` }, ...parts));
  const dock = () => {
    const d = dockStage();
    // The window over an icon stands there as long as this is on.
    d.children[0]?.append(span("peek" + (page === "desk_dock" && val("dock_preview") === "1" ? "" : " gone")));
    return d;
  };
  const appMenu = () => shown("appm", val("bar") === "1" && val("app_menu") === "1", line("windows"), el("b", {}, tr("s_files")), tr("s_edit"));
  const desktop_ = (...more) => box(206, .64, appMenu(), dock(), trayStage(), islandStage(), ...more);

  const FILES = [["s_docs", "#3478f6", "folder"], ["s_photos", "#ff9500", "photo"], ["s_music", "#ff375f", "sound"], ["lv_project", "#5e5ce6", "clip"], ["lv_money", "#34c759", "calc"], ["lv_trip", "#30b0c7", "photo"], ["lv_video", "#af52de", "screen"]];
  const FREE = [[4, 8], [15, 60], [30, 22], [44, 66], [55, 12], [27, 62], [42, 28]], GRID = [[2, 6], [14, 54], [26, 6], [50, 54], [50, 6], [26, 54], [38, 6]];
  function icons() {
    const how = val("desktop") === "1" ? val("desktop_sort") : "", name = f => tr(f[0]);
    const byName = [...FILES].sort((a, b) => name(a).localeCompare(name(b), sk() ? "sk" : "en"));
    const order = how === "name" || how === "az" ? byName : how === "za" ? byName.reverse() : how === "kind" ? [...FILES].sort((a, b) => a[2].localeCompare(b[2]))
      // Other orders depend on the files, so here they only differ from each other.
      : ["opened", "added", "modified", "created", "size", "tags"].includes(how) ? FILES.map((f, i) => [f, (i * 3 + how.length) % 7]).sort((a, b) => a[1] - b[1]).map(x => x[0]) : FILES;
    return FILES.map((f, i) => {
      const n = order.indexOf(f), [x, y] = how === "none" ? FREE[i] : how === "grid" ? GRID[i] : [2 + Math.floor(n / 2) * 12, 6 + n % 2 * 48];
      return el("div", { class: "lv dicon", "data-id": "f-" + f[0], style: `left:${x}%;top:${y}%` }, el("i", { style: `--c:${f[1]}` }, line(f[2])), tr(f[0]));
    });
  }

  function widgets() {
    const on = val("widgets") === "1", d = new Date(), lang = sk() ? "sk" : "en", start = new Date(d);
    start.setDate(d.getDate() - (d.getDay() + 6) % 7 - 7);
    const days = Array.from({ length: 21 }, (_, i) => { const x = new Date(start); x.setDate(start.getDate() + i); return el("i", { class: x.toDateString() === d.toDateString() ? "now" : null }, String(x.getDate())); });
    const w = (cls, left, ...kids) => { const e = shown("lv wd lglass " + cls, on, ...kids); e.dataset.id = cls; e.style = `left:${left}px;top:22px`; return e; };
    return box(150, .87, w("wd-a", 14, line("clock"), el("b", {}, d.toLocaleTimeString(lang, { hour: "2-digit", minute: "2-digit", hour12: false })), el("small", {}, d.toLocaleDateString(lang, { weekday: "long" }))),
      w("wd-b", 154, line("cloud"), el("b", {}, "−2°"), el("small", {}, "Bratislava")), w("wd-c", 294, el("small", {}, d.toLocaleDateString(lang, { month: "long", year: "numeric" })), span("days", ...days)));
  }

  const mkeys = () => span("mkeys", el("i"), el("i"), el("i"));
  function otherWindow() {
    const mac = val("win_mac") === "1", at = mac ? val("win_buttons") : "off";
    // Beside its icons, above them, or where the program has room: on the right.
    const moved = at === "left" && val("win_shift") === "1", strip = at === "left" && !moved && val("win_strip") === "1";
    const where = at === "left" && !moved && !strip ? "right" : at;
    return el("div", { class: `win2 b-${where}${moved ? " moved" : ""}${strip ? " strip" : ""}${mac && val("win_round") === "1" ? " round" : ""}`, "data-id": "win2" },
      el("div", { class: "strip2" }), mkeys(), span("wkeys", ...['<path d="M3 8h10"/>', '<rect x="3.5" y="3.5" width="9" height="9" rx="1"/>', '<path d="m3.5 3.5 9 9M12.5 3.5l-9 9"/>'].map(p => svg(16, p))),
      el("div", { class: "tabs2" }, line("apps"), line("find"), span("tab2", "Ultra Labs")), el("div", { class: "body2" }, el("u"), el("u"), el("u")));
  }

  function switcher() {
    if (val("switch_look") === "wheel") {
      // The apps go around twice; the one in front is chosen, and the cylinder always turns on.
      const n = APPS.length * 2, far = i => { const d = Math.abs(i - beat % n); return Math.min(d, n - d); };
      const e = shown("lv sw2 wheel", val("switch") === "1", el("div", { class: "drum", "data-id": "drum", style: `--turn:${beat}` },
        ...Array.from({ length: n }, (_, i) => el("i", { class: far(i) ? far(i) > 2 ? "far" : null : "on", "data-id": "w" + i, style: `--n:${i}` }, el("span", { class: "ic2", style: `--c:${APPS[i % 5][0]}` }, line(APPS[i % 5][1]))))));
      e.dataset.id = "sw2w";
      const back = shown("lv sw2f", val("switch") === "1");
      back.dataset.id = "sw2b";
      back.style.setProperty("--c", APPS[beat % 5][0]);
      return box(230, 1, back, e);
    }
    const e = shown(`lv sw2 lglass ${val("switch_look")}`, val("switch") === "1", ...APPS.map(([c, i], n) => el("i", { class: n === beat % 5 ? "on" : null, "data-id": i }, el("span", { class: "ic2", style: `--c:${c}` }, line(i)))));
    e.dataset.id = "sw2";
    return box(170, val("switch_look") === "previews" ? .72 : 1, e);
  }

  const part = (id, cls, on, ...kids) => { const e = shown(`lv ${cls}`, on, ...kids); e.dataset.id = id; return e; };
  const caps = key => part("caps", "caps", !!val(key), ...(val(key) || "–").split("+").map(k => el("b", { class: "lglass" }, k)));

  /** The box of each page, and whether it moves by itself. */
  const LIVE = {
    island_shows: [() => box(118, 1.5, islandStage()), true],
    desk: [() => desktop_()],
    desk_dock: [() => desktop_()],
    desk_bar: [() => desktop_(controlStage(val("bar") === "1" && val("control_center") === "own"))],
    desk_icons: [() => box(186, .8, ...icons(), menuStage("deskm", val("desktop") === "1", val("desktop_menu") === "1", [[tr("s_newFolder")], [tr("s_sortBy"), true], [tr("s_paste")], [null], [tr("s_wallpaper")]]))],
    widgets: [widgets],
    frames: [() => box(176, .7, windowStage(true), otherWindow())],
    switcher: [switcher, true],
    find: [() => box(val("search") === "1" ? 214 : 96, .9, searchStage(val("search") === "1"))],
    viewer: [() => box(212, .95, part("pv", "pv", val("viewer") === "1", span("shot"), mkeys(), span("strip3 lglass", ...[["#f79a63", "#6a62a8"], ["#5b8de8", "#4c9a6a"], ["#ff7ab0", "#7a3fc0"], ["#ffd27a", "#e8653a"]].map(([a, b]) => el("i", { style: `--a:${a};--b:${b}` })))))],
    text: [() => box(212, .95, part("pv", "pv tx", val("text") === "1", mkeys(), span("tabs4", el("b", { class: "on" }, "plan.json"), el("b", {}, "todo.txt")),
      el("div", { class: "code4" }, ...[[0, 26], [14, 44, "k", 74, "s"], [14, 62, "k", 30, "n"], [14, 36, "k", 96, "s"], [14, 52, "k", 40, "n"], [0, 12]].map(([pad, a, c, b, d]) => el("div", { style: `padding-left:${pad}px` }, el("i", { class: c, style: `width:${a}px` }), b && el("i", { class: d, style: `width:${b}px` }))))))],
    drop: [() => {
      const on = val("drop") === "1", dev = (id, i, name) => el("div", { class: `lv dev ${id}${on ? "" : " off2"}`, "data-id": id }, span("round2 lglass", line(i)), el("b", {}, name));
      return box(158, 1, dev("dev-a", "screen", state.device || "PC"), dev("dev-b", "phone", tr("lv_phone")), part("flyer", "flyer", on, line("photo")));
    }],
    alarms: [() => box(112, 1.5, islandStage())],
    shelf: [() => box(176, .95, caps("shelf_hotkey"), part("shelf2", "shelf2 lglass", true, ...[["#3478f6", "folder"], ["#ff9500", "photo"], ["#34c759", "clip"]].map(([c, i]) => el("i", { style: `--c:${c}` }, line(i)))))],
    shots: [() => {
      const on = val("shot") === "1", then = val("shot_after");
      return box(186, 1, part("pick", "pick", on, el("em", {}, "640 × 360")), islandStage(), part("toolbar2", "toolbar2 lglass", on && then === "editor", ...["clip", "photo", "find", "bin"].map(i => line(i))));
    }],
    saver: [() => box(212, 1, part("verse", "verse", val("saver") === "1", ...tr("lv_verse").split("|").map(t => el("b", {}, t)), span("v-bar", el("i"), span("bars", ...[9, 15, 11, 17, 8, 13, 16, 7, 12, 10].map(h => el("u", { style: `height:${h}px` }))))))],
    dictate: [() => box(132, 1, part("say2", "say2 lglass" + (val("dictate") === "1" ? "" : " off2"), true, line("mic"), span("bars", ...[10, 16, 12, 18, 9].map(h => el("u", { style: `height:${h}px` }))), tr("lv_said")))],
  };

  for (const [p, [draw]] of Object.entries(LIVE)) {
    const body = PAGES[p].body;
    PAGES[p].body = () => {
      if (p === "island_shows") {
        const on = SHOWS.filter(k => val(k) === "1"), fresh = on.find(k => were[k] === "0");
        if (fresh) showing = on.indexOf(fresh);
        were = Object.fromEntries(SHOWS.map(k => [k, val(k)]));
      }
      const parts = body().filter(Boolean), first = parts.find(e => e.classList.contains("card") && !e.classList.contains("intro"));
      // In place of the small screen, where there was one.
      first.querySelector(":scope > .screen")?.remove();
      // Where the rows are in several boxes, the example has one of its own and stays in sight above all of them.
      if (["frames", "find", "shots"].includes(p)) parts.splice(parts.indexOf(first), 0, el("div", { class: "card stay", "data-id": "stay" }, draw()));
      else first.prepend(draw());
      return parts;
    };
  }

  const still = matchMedia("(prefers-reduced-motion: reduce)");
  function redrawLive() {
    const old = $("page").querySelector(".live");
    if (old && LIVE[page]) morph(old, LIVE[page][0]());
  }
  setInterval(() => {
    if (!state || !LIVE[page]?.[1] || still.matches || document.visibilityState !== "visible" || !document.hasFocus()) return;
    beat++;
    showing++;
    redrawLive();
  }, 2200);
  // The dock answers the pointer as the real one does.
  const place_ = e => {
    const b = e.target.closest?.(".live"), d = b?.querySelector(".dk");
    if (!d) return;
    const r = b.getBoundingClientRect(), near = parseFloat(b.style.getPropertyValue("--near")) || 1;
    swell(e.type === "pointerout" ? null : val("dock_pos") === "bottom" ? (e.clientX - r.left) / near : (e.clientY - r.top) / near, b);
  };
  addEventListener("pointermove", place_);
  addEventListener("pointerout", place_);
}
