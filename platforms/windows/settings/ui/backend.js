// The bridge to the program. Opened in a plain browser, the page runs on sample data.
const backend = (() => {
  const t = window.__TAURI__;
  if (t) {
    const w = t.window.getCurrentWindow();
    return {
      call: t.core.invoke,
      onChange: f => { t.event.listen("changed", f); w.onFocusChanged(e => e.payload && f()); },
      onMove: f => t.event.listen("moved", e => f(e.payload)),
      show: () => w.show().then(() => w.setFocus()),
      minimize: () => w.minimize(),
      close: () => w.close(),
    };
  }
  const q = new URLSearchParams(location.search);
  const s = { values: {}, setup: q.has("new"), version: "0.1.0", running: true, autostart: false, headset: { state: "unsupported", name: "Sample Wireless Headset", level: "", charging: "0" }, glass: false, windows_accent: "#0078d4", device: "Sample PC", account: null, viewer_types: ["jpg", "jpeg", "png", "webp", "gif", "heic", "bmp", "mp4", "mov", "mkv", "webm"].map((ext, i) => ({ ext, video: i > 6, ours: i < 3 })) };
  // Pretends that everybody is let in.
  const paint = c => `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48"><rect x="3" y="3" width="42" height="42" rx="11" fill="${c}"/><circle cx="24" cy="24" r="9" fill="#fff"/></svg>`)}`;
  const apps = [["Discord", "#5865f2", true], ["Spotify", "#1db954", true], ["1Password", "#0a6cff"], ["Fotky", "#e5679a"], ["Google Chrome", "#f2a600"], ["Obsidian", "#7c3aed"], ["Poznámkový blok", "#4aa8d8"], ["Signal", "#3a76f0"], ["WhatsApp", "#25d366"]].map(([name, c, open]) => ({ key: "exe:" + name, name, source: "", icon: paint(c), open: !!open }));
  const lock = { on: true, again: "one", hello: false, ready: true, pin: false, reset: null, apps: [] };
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
    state: () => structuredClone(s),
    set: a => { for (const [k, v] of a.values) s.values[k] = v; },
    set_running: a => { s.running = a.on; },
    set_autostart: a => { s.autostart = a.on; },
    hotkey_free: a => a.keys !== "Ctrl+Alt+T",
    headset_report: () => "Ultra Island 0.5.0\nstate: unsupported (no reader for 1234:5678)\n\nSample Wireless Headset  1234:5678\n  page 000C usage 0001 in 2 out 0\n  page FF00 usage 0001 in 64 out 64\n",
    licenses: () => "# Third-party notices\n\nMIT License\n",
    finish_setup: a => { s.finished = a; },
    open_setup() {},
    quit() {},
    open_data() {},
    open_files() {},
    open_drop() {},
    reopen: a => { const n = s.closed ?? 5; if (a.open) s.closed = 0; return n; },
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
    open_widgets() {},
    rename_device: a => { s.device = a.name.trim(); },
    look() {},
    // `?wall` lays a wallpaper under the window, as where Windows does not blur.
    wall: () => { if (!q.has("wall")) throw "none"; const d = devicePixelRatio; return { path: "sample", colour: "#204060", how: "fill", screen: [0, 0, 1920 * d, 1080 * d], at: [500 * d, 180 * d] }; },
    wall_picture: () => {
      const c = document.createElement("canvas"), g = c.getContext("2d");
      [c.width, c.height] = [320, 180];
      g.fillStyle = "#241452";
      g.fillRect(0, 0, 320, 180);
      for (const [x, y, r, h] of [[70, 40, 150, "#8a4be0"], [250, 130, 140, "#1f8f9c"], [180, 60, 90, "#3a4fd8"]]) {
        const s = g.createRadialGradient(x, y, 0, x, y, r);
        s.addColorStop(0, h);
        s.addColorStop(1, h + "00");
        g.fillStyle = s;
        g.fillRect(0, 0, 320, 180);
      }
      return new Promise(r => c.toBlob(r));
    },
  };
  return { sample: s, call: async (n, a) => calls[n](a), onChange() {}, onMove() {}, show() {}, minimize() {}, close() {} };
})();
