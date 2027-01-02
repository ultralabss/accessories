// The bridge to the program. Opened in a plain browser, the page runs on sample data.
const backend = (() => {
  const t = window.__TAURI__;
  if (t) {
    const w = t.window.getCurrentWindow();
    return {
      call: t.core.invoke,
      onChange: f => { t.event.listen("changed", f); w.onFocusChanged(e => e.payload && f()); },
      show: () => w.show().then(() => w.setFocus()),
      minimize: () => w.minimize(),
      close: () => w.close(),
    };
  }
  const q = new URLSearchParams(location.search);
  const s = { values: {}, setup: q.has("new"), version: "0.1.0", running: true, autostart: false, headset: { state: "unsupported", name: "Sample Wireless Headset", level: "", charging: "0" }, glass: q.has("glass"), windows_accent: "#0078d4", device: "Sample PC", account: null, viewer_types: ["jpg", "jpeg", "png", "webp", "gif", "heic", "bmp", "mp4", "mov", "mkv", "webm"].map((ext, i) => ({ ext, video: i > 6, ours: i < 3 })), text_types: ["txt", "md", "json", "yaml", "yml", "toml", "xml", "ini", "log"].map((ext, i) => ({ ext, ours: i < 3 })) };
  // Pretends that everybody is let in.
  const paint = c => `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48"><rect x="3" y="3" width="42" height="42" rx="11" fill="${c}"/><circle cx="24" cy="24" r="9" fill="#fff"/></svg>`)}`;
  const apps = [["Discord", "#5865f2", true], ["Spotify", "#1db954", true], ["1Password", "#0a6cff"], ["Fotky", "#e5679a"], ["Google Chrome", "#f2a600"], ["Obsidian", "#7c3aed"], ["Poznámkový blok", "#4aa8d8"], ["Signal", "#3a76f0"], ["WhatsApp", "#25d366"]].map(([name, c, open]) => ({ key: "exe:" + name, name, source: "", icon: paint(c), open: !!open }));
  const lock = { on: true, again: "one", hello: false, ready: true, pin: false, reset: null, apps: [] };
  const app = (...names) => names.map(n => { const { key, name, source } = apps.find(a => a.name === n); return { key, name, source }; });
  const mode = (id, icon, more) => ({ id, name: "", icon, notify: "none", only: [], except: [], silent: true, badges_off: true, awake: false, dark: false, away: [], open: [], time: { on: false, from: "09:00", to: "17:00", days: [true, true, true, true, true, false, false] }, with: [], game: false, share: false, ...more });
  const MODES = () => [mode("dnd", "moon", { badges_off: false }), mode("focus", "target", { awake: true, away: app("Discord", "Spotify") }), mode("work", "briefcase", { notify: "except", except: app("Discord", "WhatsApp") }), mode("personal", "person", { notify: "except" }), mode("game", "gamepad", { notify: "only", only: app("Discord") }), mode("sleep", "bed", { dark: true, time: { on: true, from: "23:00", to: "07:00", days: Array(7).fill(true) } }), mode("show", "screen", { awake: true })];
  let modes = MODES();
  // `?quiet=failed` is a Windows that keeps its notifications to itself.
  const on = { there: true, id: "", until: 0, by: "", refused: q.get("quiet") === "failed" };
  // `?account` shows the page as it is with a server.
  s.account_ready = q.has("account");
  let stop = () => {};
  const people = () => [
    { id: "b", name: "MacBook", kind: "mac", current: false, seen: Date.now() - 3 * 3600e3 },
    { id: "a", name: "Sample PC", kind: "desktop", current: true, seen: Date.now() },
    { id: "c", name: "Notebook", kind: "laptop", current: false, seen: Date.now() - 5 * 86400e3 },
  ];
  const calls = {
    account_sign_in: () => new Promise((yes, no) => {
      const t = setTimeout(() => { s.account = { name: "Jana Vzorová", picture: null, devices: people() }; yes(); }, 1500);
      stop = () => { clearTimeout(t); no("cancelled"); };
    }),
    account_cancel: () => stop(),
    account_refresh() {},
    account_rename: a => { s.account.devices.find(d => d.id === a.id).name = a.name; },
    account_remove: a => { s.account.devices = s.account.devices.filter(d => d.id !== a.id); },
    account_sign_out: () => { s.account = null; },
    lock_state: () => structuredClone(lock),
    lock_programs: () => structuredClone(apps),
    lock_add: a => { if (!lock.pin) lock.hello = true; lock.apps.push(apps.find(b => b.key === a.app.key)); return true; },
    lock_remove: a => { lock.apps = lock.apps.filter(b => b.key !== a.key); return true; },
    lock_turn: a => { lock.on = a.on; return true; },
    lock_again: a => { lock.again = a.when; return true; },
    lock_hello: a => { lock.hello = a.on; lock.pin ||= !a.on; return true; },
    lock_pin: () => { lock.pin = true; return true; },
    modes_state: () => structuredClone({ modes, now: on, pictures: {} }),
    modes_now: () => structuredClone(on),
    modes_save: a => { modes = structuredClone(a.modes); },
    modes_reset: a => { modes = modes.map(m => m.id === a.id ? MODES().find(o => o.id === m.id) : m); },
    modes_turn: a => { Object.assign(on, { id: a.id ?? "", by: a.id ? "hand" : "", until: 0 }); },
    state: () => structuredClone(s),
    set: a => { for (const [k, v] of a.values) s.values[k] = v; },
    set_running: a => { s.running = a.on; },
    set_autostart: a => { s.autostart = a.on; },
    hotkey_free: a => a.keys !== "Ctrl+Alt+T",
    headset_report: () => "Ultra Island 0.5.0\nstate: unsupported (no reader for 1234:5678)\n\nSample Wireless Headset  1234:5678\n  page 000C usage 0001 in 2 out 0\n  page FF00 usage 0001 in 64 out 64\n",
    licenses: () => "# Third-party notices\n\nMIT License\n",
    finish_setup: a => { s.finished = a; },
    open_setup() {},
    // Discord asks for two seconds, then it is connected.
    discord_state: () => s.values.discord_app ? s.discord ?? "ask" : "noapp",
    discord_link: a => { s.discord = a.on ? "waiting" : "ask"; if (a.on) setTimeout(() => { s.discord = "ok"; }, 2000); },
    quit() {},
    open_data() {},
    open_files() {},
    open_drop() {},
    reopen: a => { const n = s.closed ?? 5; if (a.open) s.closed = 0; return n; },
    // `?update=net`, `ready`, `failed` or `none` show the row as it is then; without it a check finds a new version.
    update_state: () => {
      const how = q.get("update"), next = { version: "53.0.0", size: 22e6, sk: ["Appka sa vie sama aktualizovať.", "Nové widgety: digitálne hodiny, batérie všetkých zariadení a pripomienky."], en: ["The app updates itself.", "New widgets: a digital clock, batteries of all devices and reminders."] };
      const u = s.update ??= { possible: how !== "none", working: false, next: how === "ready" ? next : null, done: 0, ready: how === "ready", note: { checked: Date.now() / 1000 - 7200, fault: ["net", "disk", "changed", "busy", "open"].includes(how) ? how : "", failed: how === "failed" ? "53.0.0" : "" } };
      if (u.working) {
        if (!u.next) u.next = next;
        u.done = Math.min(next.size, u.done + 6e6);
        if (u.done === next.size) { u.ready = true; u.working = false; }
      }
      return structuredClone(u);
    },
    update_look: () => { s.update.working = true; s.update.note.fault = ""; },
    update_install: () => { s.update.working = true; },
    // `?undo=0` is a Windows the optimization has not changed.
    uninstall_changed: () => +(q.get("undo") ?? 7),
    uninstall: a => { s.uninstalled = a; },
    shot_take() {},
    dictate_state: () => {
      const d = s.dictate ??= { ready: false, done: 0, total: 688923705, fault: "" };
      // `?fault=net` stops the download halfway.
      if (s.values.dictate === "1" && !d.ready && !d.fault) {
        d.done = Math.min(d.total, d.done + 35e6);
        d.ready = d.done === d.total;
        if (q.has("fault") && d.done > 3e8 && !d.tried) d.fault = q.get("fault");
      }
      return structuredClone(d);
    },
    open_dictate: () => { if (s.dictate?.fault) { s.dictate.tried = true; s.dictate.fault = ""; } },
    dictate_remove: () => { s.dictate = null; },
    // `?letters` is a Windows that reads Slovak already.
    shot_slovak: () => !!s.letters || q.has("letters"),
    shot_add_slovak: () => { s.letters = true; return true; },
    viewer_ask: () => { s.viewer_types.forEach(t => { t.ours = true; }); },
    text_ask: () => { s.text_types.forEach(t => { t.ours = true; }); },
    open_widgets() {},
    open_saver() {},
    rename_device: a => { s.device = a.name.trim(); },
    look() {},
  };
  return { sample: s, call: async (n, a) => calls[n](a), onChange() {}, show() {}, minimize() {}, close() {} };
})();
