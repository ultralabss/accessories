// The bridge to the program. Opened in a plain browser, the page runs on sample data.
const backend = (() => {
  const t = window.__TAURI__;
  if (t) {
    const w = t.window.getCurrentWindow();
    return {
      call: t.core.invoke,
      /** `what` happens to the picture; null: as it lies in the file. */
      finish: (what, png) => t.core.invoke("finish", png ?? new Uint8Array(), { headers: { "x-act": what } }),
      on: (n, f) => w.listen(n, e => f(e.payload)),
      show: () => w.show().then(() => w.setFocus()),
      minimize: () => w.minimize(), maximize: () => w.toggleMaximize(), close: () => w.destroy(), closing: f => w.onCloseRequested(async e => { e.preventDefault(); f(); }),
    };
  }

  // Sample data
  const q = new URLSearchParams(location.search), listeners = {};
  let path = "C:\\Users\\sample\\Pictures\\Screenshots\\Snímka 2026-12-30 o 03.20.11.png", added = false;
  const [w, h] = (q.get("size") ?? "1200x760").split("x").map(Number);
  const LINES = [["Faktúra č. 2026-118", 60, 90, 34], ["Dodávateľ: Kaviareň Pod lipou", 60, 160, 20], ["Káva zrnková 1 kg", 60, 250, 20], ["18,90 €", 700, 250, 20], ["Čaj zelený 100 g", 60, 290, 20], ["6,40 €", 700, 290, 20], ["Spolu 25,30 €", 60, 380, 26]];
  const sheet = () => {
    const c = Object.assign(document.createElement("canvas"), { width: w, height: h }), g = c.getContext("2d"), dark = q.has("dark");
    g.fillStyle = dark ? "#1b1c20" : "#fbfbfd"; g.fillRect(0, 0, w, h);
    g.fillStyle = dark ? "#2a2c33" : "#e9ebf2"; g.fillRect(0, 0, w, 40);
    g.fillStyle = dark ? "#33405e" : "#cfdcff"; g.fillRect(40, 235, 800, 90);
    g.fillStyle = dark ? "#f0f0f2" : "#22242a";
    for (const [t, x, y, s] of LINES) { g.font = `600 ${s}px Inter, sans-serif`; g.fillText(t, x, y + s); }
    return c;
  };
  const boxes = () => {
    const g = document.createElement("canvas").getContext("2d");
    return LINES.map(([t, x, y, s]) => {
      g.font = `600 ${s}px Inter, sans-serif`;
      let at = x;
      return { words: t.split(" ").map(p => { const n = g.measureText(p).width, r = [at, y + s * .2, n, s]; at += n + g.measureText(" ").width; return { t: p, r }; }) };
    });
  };
  const calls = {
    state: () => ({ values: Object.fromEntries([...q].filter(([k]) => k !== "size")), accent: "#0078d4", path, name: path.split("\\").pop() }),
    picture: () => new Promise(r => sheet().toBlob(async b => r(await b.arrayBuffer()))),
    words: async () => { await new Promise(r => setTimeout(r, 200)); if (q.has("notext")) return { lines: [], text: "", slovak: true }; const lines = boxes(); return { lines, text: LINES.map(l => l[0]).join("\n"), slovak: added || !q.has("noslovak") }; },
    add_slovak: async () => { await new Promise(r => setTimeout(r, 500)); return added = true; },
    copy_text() {}, reveal() {}, look: () => q.has("glass"),
    wall: () => { if (!q.has("wall")) throw "none"; return { path: "", colour: "#4a6fa5", how: "fill", screen: [0, 0, 1920, 1080], at: [200, 100] }; }, wall_picture: () => { throw "none"; },
  };
  return {
    log: [],
    call(n, a = {}) { this.log.push([n, a]); return (async () => await calls[n](a))(); },
    async finish(what, png) { this.log.push([what, png]); if (what === "more") path = path.replace(".png", " (2).png"); return path; },
    say: (n, v) => (listeners[n] ?? []).forEach(f => f(v)), on: (n, f) => (listeners[n] ??= []).push(f),
    show() {}, minimize() {}, maximize() {}, close() { this.log.push(["close"]); }, closing(f) { this.ask = f; },
  };
})();
