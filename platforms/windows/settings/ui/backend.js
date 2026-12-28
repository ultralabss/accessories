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
  const s = { values: {}, version: "0.1.0", installed: true, running: true, autostart: false, glass: false, windows_accent: "#0078d4" };
  const calls = {
    state: () => structuredClone(s),
    set: a => { s.values[a.key] = a.value; },
    set_running: a => { s.running = a.on; },
    set_autostart: a => { s.autostart = a.on; },
    hotkey_free: a => a.keys !== "Ctrl+Alt+T",
    open_data() {},
    look() {},
  };
  return { sample: s, call: async (n, a) => calls[n](a), onChange() {}, show() {}, minimize() {}, close() {} };
})();
