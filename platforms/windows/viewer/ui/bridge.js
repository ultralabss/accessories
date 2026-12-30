// The bridge to the program. Opened in a plain browser, the page runs on sample data.
const backend = (() => {
  const t = window.__TAURI__;
  if (t) {
    const w = t.window.getCurrentWindow();
    return {
      call: t.core.invoke,
      media: (p, v = 0) => `${t.core.convertFileSrc(p, "media")}?v=${v}`,
      thumb: (p, s, v = 0) => `${t.core.convertFileSrc(p, "thumb")}?s=${Math.round(s * devicePixelRatio)}&v=${v}`,
      on: (n, f) => w.listen(n, e => f(e.payload)),
      show: () => window.QUIET || w.show().then(() => w.setFocus()),
      title: s => w.setTitle(s),
      full: on => w.setFullscreen(on), isFull: () => w.isFullscreen(),
      move: () => w.startDragging(),
      minimize: () => w.minimize(), maximize: () => w.toggleMaximize(), maximized: () => w.isMaximized(), close: () => w.close(),
    };
  }

  // Sample data
  const q = new URLSearchParams(location.search), D = "C:\\Users\\sample\\Pictures\\", now = Date.now();
  const listeners = {};
  let items = (q.get("files") ?? "hory.svg,jazero.svg,les.svg,mesto.svg,film.webm,IMG_2041.heic,plaz.svg,portret.svg").split(",").map((n, i) => ({ n, p: D + n, d: false, s: 1.4e6 * (i + 1), m: now - i * 864e5, c: now - i * 864e5, h: false, l: false, video: /\.(webm|mp4|mkv|mov)$/.test(n), plain: !/\.(heic|tif|nef)$/.test(n) }));
  const bin = [], left = {};
  const mem = { volume: .8, muted: false, strip: q.has("strip"), info: q.has("info") };
  const file = p => p.split("\\").pop();
  const calls = {
    state: () => ({ values: Object.fromEntries([...q].filter(([k]) => !["at", "files"].includes(k))), accent: "#0078d4", at: D + (q.get("at") ?? items[0].n), double: .25, ...mem }),
    keep: a => { for (const k in a) if (a[k] != null) mem[k] = a[k]; },
    leave: a => { left[a.path] = a.at; }, left: a => left[a.path] ?? (q.has("left") ? +q.get("left") : null),
    folder: () => ({ items: structuredClone(items), by: q.get("by") ?? "name", down: q.has("down") }),
    facts: a => /webm/.test(a.path) ? { rate: "30 snímok/s", bits: "8 000 kb/s" } : { camera: "iPhone 17 Pro", lens: "Hlavný 24 mm", taken: "24. 12. 2026 18:04", aperture: "f/1,8", exposure: "1/120 s", iso: "ISO-80", focal: "24 mm" },
    inside: a => ({ hevc: /hevc/.test(a.path), sound: true }),
    subtitles: a => q.has("subs") && /film/.test(a.path) ? [D + "film.sk.srt"] : [],
    turn: a => { if (!/\.jpe?g$/.test(a.path)) throw "turn"; }, undo: () => { const i = bin.pop(); if (i) items.push(i); return !!i; },
    trash: a => { const i = items.findIndex(x => x.p === a.path); bin.push(...items.splice(i, 1)); }, has_bin: () => !q.has("nobin"),
    apps: () => ["Fotky", "Skicár", "Figma"],
    wallpaper() {}, copy_file() {}, reveal() {}, send() {}, edit() {}, read() {}, open_with() {}, print() {}, store() {}, fit() {},
  };
  return {
    log: [],
    call(n, a = {}) { this.log.push([n, a]); return (async () => structuredClone(await calls[n](a)))(); },
    media: (p, v = 0) => "sample/" + encodeURIComponent(file(p)) + "?v=" + v,
    thumb: (p, s, v = 0) => "sample/" + encodeURIComponent(file(p)) + "?thumb&v=" + v,
    say: (n, v) => (listeners[n] ?? []).forEach(f => f(v)), on: (n, f) => (listeners[n] ??= []).push(f),
    show() {}, title(s) { document.title = s; }, isfull: false, full(on) { this.isfull = on; }, async isFull() { return this.isfull; }, move() { this.log.push(["move"]); }, minimize() {}, maximize() {}, maximized: async () => false, close() { this.log.push(["close"]); },
  };
})();
