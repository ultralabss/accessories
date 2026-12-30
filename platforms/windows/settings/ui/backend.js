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
  const s = { values: {}, setup: q.has("new"), version: "0.1.0", running: true, autostart: false, headset: { state: "unsupported", name: "Sample Wireless Headset", level: "", charging: "0" }, glass: false, windows_accent: "#0078d4", device: "Sample PC", account: null, viewer_types: ["jpg", "jpeg", "png", "webp", "gif", "heic", "bmp", "mp4", "mov", "mkv", "webm"].map((ext, i) => ({ ext, video: i > 6, ours: i < 3 })) };
  const calls = {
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
    viewer_ask: () => { s.viewer_types.forEach(t => { t.ours = true; }); },
    open_widgets() {},
    rename_device: a => { s.device = a.name.trim(); },
    look() {},
  };
  return { sample: s, call: async (n, a) => calls[n](a), onChange() {}, show() {}, minimize() {}, close() {} };
})();
