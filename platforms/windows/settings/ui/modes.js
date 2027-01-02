"use strict";
// The pages of the modes. Loaded after app.js; every mode gets a page of its own in PAGES. The modes themselves are in
// platforms/windows/helpers/src/modes.
{
  /** The same as in ../../ui/modes.json, which a test compares. */
  const SIGNS = {
    moon: "M20.985 12.486a9 9 0 1 1-9.473-9.472c.405-.022.617.46.402.803a6 6 0 0 0 8.268 8.268c.344-.215.825-.004.803.401",
    target: "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0z M6 12a6 6 0 1 0 12 0a6 6 0 1 0 -12 0z M10 12a2 2 0 1 0 4 0a2 2 0 1 0 -4 0z",
    briefcase: "M16 20V4a2 2 0 0 0-2-2h-4a2 2 0 0 0-2 2v16 M4 6h16a2 2 0 0 1 2 2v10a2 2 0 0 1 -2 2h-16a2 2 0 0 1 -2 -2v-10a2 2 0 0 1 2 -2z",
    person: "M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2 M8 7a4 4 0 1 0 8 0a4 4 0 1 0 -8 0z",
    gamepad: "M6 11L10 11 M8 9L8 13 M15 12L15.01 12 M18 10L18.01 10 M17.32 5H6.68a4 4 0 0 0-3.978 3.59l-.017.152C2.604 9.416 2 14.456 2 16a3 3 0 0 0 3 3c1 0 1.5-.5 2-1l1.414-1.414A2 2 0 0 1 9.828 16h4.344a2 2 0 0 1 1.414.586L17 18c.5.5 1 1 2 1a3 3 0 0 0 3-3c0-1.545-.604-6.584-.685-7.258q-.01-.075-.017-.151A4 4 0 0 0 17.32 5",
    bed: "M2 20v-8a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v8 M4 10V6a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v4 M12 4v6 M2 18h20",
    screen: "M2 3h20 M21 3v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V3 m7 21 5-5 5 5",
    book: "M12 5v16 M20.001 19A2 2 0 0 0 22 17V5a2 2 0 0 0-1.999-2L16 3.002A5 5 0 0 0 12 5a5 5 0 0 0-4-2H4a2 2 0 0 0-2 2v12a2 2 0 0 0 1.999 2H8a5 5 0 0 1 4 2 5 5 0 0 1 4-2z",
    car: "M19 17h2c.6 0 1-.4 1-1v-3c0-.9-.7-1.7-1.5-1.9C18.7 10.6 16 10 16 10s-1.3-1.4-2.2-2.3c-.5-.4-1.1-.7-1.8-.7H5c-.6 0-1.1.4-1.4.9l-1.4 2.9A3.7 3.7 0 0 0 2 12v4c0 .6.4 1 1 1h2 M5 17a2 2 0 1 0 4 0a2 2 0 1 0 -4 0z M9 17h6 M15 17a2 2 0 1 0 4 0a2 2 0 1 0 -4 0z",
    heart: "M2 9.5a5.5 5.5 0 0 1 9.591-3.676.56.56 0 0 0 .818 0A5.49 5.49 0 0 1 22 9.5c0 2.29-1.5 4-3 5.5l-5.492 5.313a2 2 0 0 1-3 .019L5 15c-1.5-1.5-3-3.2-3-5.5",
    star: "M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.12 2.12 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.12 2.12 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.12 2.12 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.12 2.12 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.12 2.12 0 0 0 1.597-1.16z",
    cup: "M10 2v2 M14 2v2 M16 8a1 1 0 0 1 1 1v8a4 4 0 0 1-4 4H7a4 4 0 0 1-4-4V9a1 1 0 0 1 1-1h14a4 4 0 1 1 0 8h-1 M6 2v2",
  };
  Object.assign(DEFAULTS, { mode_hotkey: "" });
  Object.assign(TEXT, {
    modes: ["Režimy", "Modes"],
    modesIntro: ["Jedným klikom ticho a pokoj na to, čo práve robíš.", "One click for quiet, whatever you are doing."],
    load_modes: ["Zisťujem, aké máš appky.", "Looking at which apps you have."],
    load_modes_list: ["Hľadám appky v počítači.", "Looking for apps on this PC."],
    modes_mine: ["Tvoje režimy", "Your modes"],
    modes_mineNote: ["Zapneš ich aj v ovládacom centre v hornej lište.", "You can also turn them on in the control center in the top bar."],
    modes_new: ["Pridať vlastný režim", "Add your own mode"],
    modes_newName: ["Môj režim", "My mode"],
    modes_most: ["Viac ako 10 režimov sa do ovládacieho centra nezmestí.", "The control center has room for 10 modes."],
    modes_off: ["Vypnúť", "Turn off"],
    modes_idle: ["Režimy sa dajú zapnúť, keď beží Ultra Accessories.", "Modes can be turned on while Ultra Accessories is running."],
    modes_refused: ["Windows nedovolil stíšiť oznámenia", "Windows did not let us quiet notifications"],
    modes_refusedNote: ["Zvyšok režimu funguje. Oznámenia stíšiš sám cez zvonček vo Windowse.", "The rest of the mode works. You can quiet notifications yourself with the bell in Windows."],
    mode_hotkey: ["Skratka", "Shortcut"],
    mode_hotkeyNote: ["Zapne naposledy použitý režim alebo vypne ten, ktorý je zapnutý.", "Turns on the mode you used last, or turns off the one that is on."],
    mode_dnd: ["Nerušiť", "Do Not Disturb"],
    mode_focus: ["Sústredenie", "Focus"],
    mode_work: ["Práca", "Work"],
    mode_personal: ["Čas pre seba", "Personal"],
    mode_game: ["Hranie", "Gaming"],
    mode_sleep: ["Spánok", "Sleep"],
    mode_show: ["Prezentácia", "Presenting"],
    m_on: ["Zapnúť teraz", "Turn on now"],
    m_isOn: ["Zapnutý", "On"],
    m_until: ["Do", "Until"],
    m_by_time: ["Zapol sa podľa času", "Turned on by time"],
    m_by_app: ["Zapla ho otvorená appka", "Turned on by an open app"],
    m_by_share: ["Zaplo ho zdieľanie obrazovky", "Turned on by screen sharing"],
    m_by_game: ["Zapla ho hra", "Turned on by a game"],
    m_name: ["Názov", "Name"],
    m_icon: ["Ikona", "Icon"],
    m_quiet: ["Oznámenia", "Notifications"],
    m_notify: ["Môžu prísť", "Allowed"],
    m_notifyNote: ["Platí pre oznámenia Windowsu. Stíšené si nájdeš v zozname oznámení. Appky s vlastnými bublinami utíšiš tým, že ich odložíš.", "This is about the notifications of Windows. The quiet ones wait in the list of notifications. Apps that draw their own are quieted by putting them away."],
    m_none: ["Žiadne", "None"],
    m_only: ["Len z vybraných appiek", "Only from chosen apps"],
    m_except: ["Všetky okrem vybraných", "All but from chosen apps"],
    m_badges: ["Skryť počty na ikonách v docku", "Hide the numbers on dock icons"],
    m_silent: ["Stíšiť zvuky islandu", "Mute the sounds of the island"],
    m_silentNote: ["Budík a časovač zazvonia vždy.", "Alarms and timers always ring."],
    m_self: ["Zapne sa sám", "Turns on by itself"],
    m_time: ["V určenom čase", "At a set time"],
    m_from: ["Od", "From"],
    m_to: ["Do", "To"],
    m_days: ["Dni", "Days"],
    m_game: ["Keď hráš hru", "While you play a game"],
    m_gameNote: ["Keď je hra v popredí.", "While a game is in front."],
    m_share: ["Keď zdieľaš obrazovku", "While you share your screen"],
    m_shareNote: ["Aj počas prezentácie v PowerPointe.", "Also during a slide show in PowerPoint."],
    m_also: ["Čo sa ešte zmení", "What else changes"],
    m_awake: ["Počítač nezaspí", "Keep the PC awake"],
    m_dark: ["Tmavý vzhľad Windowsu", "Dark look of Windows"],
    m_darkNote: ["Po vypnutí režimu sa vráti predošlý vzhľad.", "The look you had comes back when the mode ends."],
    m_list_only: ["Appky, ktoré prejdú", "Apps that come through"],
    m_list_except: ["Appky, ktoré budú ticho", "Apps that stay quiet"],
    m_list_away: ["Odložiť appky", "Put apps away"],
    m_list_open: ["Otvoriť appky", "Open apps"],
    m_list_with: ["Keď je otvorená appka", "While an app is open"],
    m_say_only: ["Oznámenia prídu len z týchto appiek.", "Only these apps may notify you."],
    m_say_except: ["Oznámenia týchto appiek počkajú, ostatné prídu.", "Notifications of these apps wait, all others come."],
    m_say_away: ["Appky sa zmenšia do docku a stíchnu. Keď si niektorú otvoríš, je zase tvoja.", "These apps go to the dock and fall silent. Open one and it is yours again."],
    m_say_open: ["Appky sa otvoria spolu s režimom.", "These apps open together with the mode."],
    m_say_with: ["Režim je zapnutý, kým je niektorá z nich otvorená.", "The mode is on while one of these is open."],
    m_chosen: ["Vybrané", "Chosen"],
    m_all: ["Všetky appky", "All apps"],
    m_pick: ["Vybrať", "Choose"],
    m_find: ["Nájsť appku", "Find an app"],
    m_empty: ["Zatiaľ žiadna.", "None yet."],
    m_reset: ["Pôvodné nastavenie režimu", "The mode as it came"],
    m_resetDo: ["Obnoviť", "Restore"],
    m_delete: ["Odstrániť tento režim", "Delete this mode"],
    m_deleteDo: ["Odstrániť", "Delete"],
  });
  const DAYS = [["Po", "Pondelok", "Mo", "Monday"], ["Ut", "Utorok", "Tu", "Tuesday"], ["St", "Streda", "We", "Wednesday"], ["Št", "Štvrtok", "Th", "Thursday"], ["Pi", "Piatok", "Fr", "Friday"], ["So", "Sobota", "Sa", "Saturday"], ["Ne", "Nedeľa", "Su", "Sunday"]];
  const LISTS = ["only", "except", "away", "open", "with"], MOST = 10;

  let data, apps, failed = {}, query = "", busy = false;
  const reading = {};
  const sign = k => `<g transform="scale(.6667)" style="stroke-width:1.9">${SIGNS[k].split(/(?= M)/).map(d => `<path d="${d.trim()}"/>`).join("")}</g>`;
  const pageOf = id => "mode_" + id, listOf = (id, k) => `mode_${id}_${k}`;
  const title = m => m.name || tr(pageOf(m.id));
  const get = id => data.modes.find(m => m.id === id);
  const here = () => top_(page) === "modes";

  async function read(what, take) {
    if (reading[what]) return;
    reading[what] = true;
    failed[what] = "";
    try {
      take(await backend.call(what));
    } catch (e) {
      failed[what] = String(e);
    }
    reading[what] = false;
    if (here()) render();
  }
  const readNow = () => read("modes_state", s => { data = s; pages(); });
  const readApps = () => read("lock_programs", l => { apps = l; });
  /** Only what is on; the page is drawn again when that has changed. */
  async function look() {
    if (!data || busy || recording) return;
    const now = await backend.call("modes_now").catch(() => null);
    if (!now || busy || JSON.stringify(now) === JSON.stringify(data.now)) return;
    data.now = now;
    if (here()) render();
  }

  async function ask(name, args) {
    busy = true;
    $("toast").classList.remove("on");
    try {
      await backend.call(name, args);
    } catch (e) {
      toast(tr("failed") + e);
      busy = false;
      return readNow();
    }
    busy = false;
  }
  /** Shown at once, written after it. */
  function edit(id, f) {
    f(get(id));
    pages();
    render();
    return ask("modes_save", { modes: data.modes });
  }
  async function turn(id) {
    Object.assign(data.now, { id: id ?? "", by: id ? "hand" : "", until: 0 });
    render();
    await ask("modes_turn", { id });
    setTimeout(look, 400);
  }

  const clock = t => new Date(t * 1000).toLocaleTimeString(sk() ? "sk" : "en", { hour: "numeric", minute: "2-digit" });
  const status = () => data.now.until ? `${tr("m_until")} ${clock(data.now.until)}` : data.now.by && data.now.by !== "hand" ? tr("m_by_" + data.now.by) : tr("m_isOn");
  const ico = k => el("span", { class: "ico" }, svg(16, sign(k)));
  const refused = () => data.now.refused && data.now.id ? card(row("modes_refused", tr("modes_refused"), tr("modes_refusedNote"))) : null;
  const waits = what => [loading("modes", failed[what], () => { failed = {}; readNow(); render(); })];

  function body() {
    if (!data) {
      if (!failed.modes_state) readNow();
      return waits("modes_state");
    }
    const on = get(data.now.id);
    return [
      !data.now.there ? card(row("modes_idle", el("span", { class: "v" }, tr("modes_idle")))) : on ? card(el("div", { class: "row", "data-id": "modes_on" }, ico(on.icon), el("span", { class: "l" }, title(on)), el("span", { class: "v" }, status()), el("button", { class: "btn", onclick: () => turn(null) }, tr("modes_off")))) : null,
      refused(),
      head("modes_mine", "modes_mineNote"),
      card(...data.modes.map(m => link(pageOf(m.id), m.id === data.now.id ? tr("m_isOn") : m.time.on ? `${m.time.from} – ${m.time.to}` : null))),
      card(row("modes_new", tr("modes_new"), data.modes.length >= MOST ? tr("modes_most") : null, el("button", { class: "btn", disabled: data.modes.length >= MOST, onclick: add }, tr("add"))), hotkeyRow("mode_hotkey", "mode_hotkey", "mode_hotkeyNote")),
    ].filter(Boolean);
  }
  function add() {
    const id = "u" + Date.now().toString(36), used = new Set(data.modes.map(m => m.icon));
    data.modes.push({ id, name: tr("modes_newName"), icon: Object.keys(SIGNS).find(k => !used.has(k)) ?? "star", notify: "none", only: [], except: [], silent: true, badges_off: true, awake: false, dark: false, away: [], open: [], time: { on: false, from: "09:00", to: "17:00", days: DAYS.map((_, i) => i < 5) }, with: [], game: false, share: false });
    pages();
    ask("modes_save", { modes: data.modes });
    go(pageOf(id));
  }
  function remove(id) {
    go("modes");
    data.modes = data.modes.filter(m => m.id !== id);
    for (const p of [pageOf(id), ...LISTS.map(k => listOf(id, k))]) delete PAGES[p];
    past = past.filter(p => PAGES[p]);
    future = future.filter(p => PAGES[p]);
    render();
    ask("modes_save", { modes: data.modes });
  }

  /** One mode. */
  function mode(id) {
    const m = get(id), on = data.now.id === id, own = !!m.name;
    const sw = (k, label, note) => row(label, tr(label), note && tr(note), toggle(tr(label), m[k], v => edit(id, m => { m[k] = v; })));
    const list = k => link(listOf(id, k), m[k].length ? String(m[k].length) : null);
    const time = k => el("input", { type: "time", value: m.time[k], required: true, "aria-label": tr("m_" + k), onchange: e => { const v = e.currentTarget.value; if (v) edit(id, m => { m.time[k] = v; }); } });
    const notify = menu("m_notify", tr("m_notify"), ["none", "only", "except"].map(v => [v, tr("m_" + v)]), m.notify);
    notify.on.change = e => { const v = e.currentTarget.value; edit(id, m => { m.notify = v; }); };
    const rename = e => { const v = e.currentTarget.value.trim().slice(0, 40); if (v) edit(id, m => { m.name = v; }); else e.currentTarget.value = m.name; };
    return [
      card(row("m_on", tr("m_on"), data.now.there ? null : tr("modes_idle"), on ? el("span", { class: "v" }, status()) : null, toggle(tr("m_on"), on, v => turn(v ? id : null), !data.now.there))),
      on ? refused() : null,
      own ? card(row("m_name", tr("m_name"), null, el("input", { type: "text", spellcheck: "false", maxlength: 40, value: m.name, "aria-label": tr("m_name"), onchange: rename })),
        el("div", { class: "row top", "data-id": "m_icon" }, el("div", { class: "l" }, el("span", {}, tr("m_icon"))), choice("signs", "sign", tr("m_icon"), null, Object.keys(SIGNS).map(k => [k, svg(16, sign(k))]), m.icon, v => edit(id, m => { m.icon = v; })))) : null,
      head("m_quiet"),
      card(row("m_notify", tr("m_notify"), tr("m_notifyNote"), notify), ...under(m.notify === "none" ? null : list(m.notify)), sw("badges_off", "m_badges"), sw("silent", "m_silent", "m_silentNote")),
      head("m_also"),
      card(list("away"), list("open"), sw("awake", "m_awake"), sw("dark", "m_dark", "m_darkNote")),
      head("m_self"),
      card(row("m_time", tr("m_time"), null, toggle(tr("m_time"), m.time.on, v => edit(id, m => { m.time.on = v; }))),
        ...under(m.time.on ? row("m_from", tr("m_from"), null, time("from"), el("span", {}, tr("m_to").toLowerCase()), time("to")) : null,
        m.time.on ? row("m_days", tr("m_days"), null, el("div", { class: "days" }, ...DAYS.map((d, i) => el("button", { "aria-pressed": String(m.time.days[i]), "aria-label": d[sk() ? 1 : 3], title: d[sk() ? 1 : 3], onclick: () => edit(id, m => { m.time.days[i] = !m.time.days[i]; }) }, d[sk() ? 0 : 2])))) : null),
        sw("game", "m_game", "m_gameNote"), sw("share", "m_share", "m_shareNote"), list("with")),
      card(own ? row("m_delete", tr("m_delete"), null, el("button", { class: "btn", onclick: () => remove(id) }, tr("m_deleteDo")))
        : row("m_reset", tr("m_reset"), null, el("button", { class: "btn", onclick: async () => { await ask("modes_reset", { id }); readNow(); } }, tr("m_resetDo")))),
    ].filter(Boolean);
  }

  /** The programs of one list, and below all that can be added. */
  const fits = a => fold(a.name).includes(fold(query.trim()));
  function list(id, k) {
    const m = get(id), mine = new Set(m[k].map(a => a.key));
    const picture = a => { const src = a.icon || apps?.find(b => b.key === a.key)?.icon || data.pictures[a.source]; return src ? el("img", { class: "appicon", src, alt: "" }) : el("span", { class: "appicon" }); };
    const line = (a, hidden, ...rest) => el("div", { class: "row app", "data-id": a.key, hidden }, picture(a), el("span", { class: "l" }, a.name), ...rest);
    const chosen = card(row("m_say", el("span", { class: "v" }, tr("m_say_" + k))), ...m[k].map(a => line(a, false, el("button", { class: "x", "aria-label": `${tr("remove")} ${a.name}`, title: tr("remove"), onclick: () => edit(id, m => { m[k] = m[k].filter(b => b.key !== a.key); }) }, svg(10, CROSS)))));
    if (!apps) {
      if (!failed.lock_programs) readApps();
      return [named("chosen", chosen), loading("modes_list", failed.lock_programs, () => { failed = {}; readApps(); render(); })];
    }
    return [
      named("chosen", chosen),
      head("m_all"),
      card(row("m_find", tr("m_find"), null, el("input", { type: "text", spellcheck: "false", value: query, "aria-label": tr("m_find"), oninput: e => {
        query = e.currentTarget.value;
        for (const r of $("page").querySelectorAll("[data-id=all] .row.app")) r.hidden = !fits(apps.find(a => a.key === r.dataset.id));
      } }))),
      named("all", card(...apps.filter(a => !mine.has(a.key)).map(a => line(a, !fits(a), el("button", { class: "btn", "aria-label": `${tr("m_pick")} ${a.name}`, onclick: () => edit(id, m => { m[k].push({ key: a.key, name: a.name, source: a.source }); }) }, tr("m_pick")))))),
    ];
  }

  /** A page for each mode and for each of its lists. */
  function pages() {
    for (const m of data.modes) {
      const p = pageOf(m.id), { id } = m;
      if (m.name) TEXT[p] = [m.name, m.name];
      PAGES[p] = { parent: "modes", color: "#5e5ce6", icon: sign(m.icon), finds: [], body: () => data ? mode(id) : body() };
      for (const k of LISTS) {
        TEXT[listOf(id, k)] = TEXT["m_list_" + k];
        PAGES[listOf(id, k)] = { parent: "modes", deep: 2, color: "#5e5ce6", icon: ICONS[k], finds: [], body: () => list(id, k) };
      }
    }
  }
  const ICONS = {
    only: '<path d="M3 8.4 6.4 12 13 4.6"/>',
    except: '<path d="M4 11.2h8M5 11.2V7.4a3 3 0 0 1 4.6-2.5M11 7.2v4M7 13.4h2M2.8 2.8l10.4 10.4"/>',
    away: '<path d="M8 2.6v6M5.4 6.2 8 8.8l2.6-2.6M3 12.6h10"/>',
    open: '<path d="M8 8.8v-6M5.4 5.2 8 2.6l2.6 2.6M3 12.6h10"/>',
    with: '<rect x="2.6" y="3.4" width="10.8" height="9.2" rx="2"/><path d="M2.6 6.4h10.8"/>',
  };
  PAGES.modes = { color: "#5e5ce6", icon: sign("moon"), finds: ["modes_new", "mode_hotkey"], intro: true, body };

  const before = go;
  go = (p, find) => {
    const from = page;
    before(p, find);
    if (!here() || from === p) return;
    query = "";
    if (top_(from) !== "modes") {
      failed = {};
      readNow();
    }
    // Programs may have been installed since.
    if (PAGES[p].deep && apps) readApps();
  };
  backend.onChange(() => here() && !busy && readNow());
  setInterval(() => document.visibilityState === "visible" && here() && look(), 2000);
}
