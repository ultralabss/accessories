// The bridge to the program. Opened in a plain browser, the page runs on sample files; what Rust does with a text comes
// from `window.rust`, which tests/page.js provides.
const backend = (() => {
  const t = window.__TAURI__;
  if (t) {
    const w = t.window.getCurrentWindow();
    return {
      call: t.core.invoke,
      on: (n, f) => w.listen(n, e => f(e.payload)),
      onDrop: f => w.listen("tauri://drag-drop", e => f(e.payload.paths)),
      show: () => window.QUIET || w.show().then(() => w.setFocus()),
      title: s => w.setTitle(s),
      minimize: () => w.minimize(), maximize: () => w.toggleMaximize(), maximized: () => w.isMaximized(), close: () => w.close(),
    };
  }

  // Sample data
  const q = new URLSearchParams(location.search), D = "C:\\Users\\sample\\Documents\\", listeners = {};
  const files = {}, drafts = {}, times = {};
  let clock = 1e12, chosen = [], clip = "";
  const put = (p, text, o = {}) => { files[p] = { text, enc: "utf8", eol: "crlf", mixed: false, part: false, fixed: false, ...o }; times[p] = ++clock; };
  for (const [n, v] of Object.entries(window.SAMPLES ?? { "poznámky.txt": "Nákup\n\nchlieb\nmlieko\n" })) put(D + n, v.text ?? v, typeof v === "object" ? v : {});
  const LANG = { txt: "text", md: "markdown", json: "json", yaml: "yaml", yml: "yaml", toml: "toml", xml: "xml", log: "log", csv: "csv", rs: "rust", ini: "ini", js: "js", py: "python" };
  const lang = p => LANG[p.split(".").pop().toLowerCase()] ?? "text";
  const waiting = (q.get("open") ?? "").split(",").filter(Boolean).map(n => D + n);
  let session = { tabs: [], active: 0, recent: [], width: 1080, height: 720, max: false, side: 212, side_on: !q.has("noside"), zoom: 100, wrap: {}, views: {}, ...window.SESSION };
  Object.assign(drafts, window.DRAFTS);
  const rust = async (n, a) => { const r = await window.rust(n, a); if ("no" in r) throw r.no; return r.ok; };
  const calls = {
    state: () => ({ values: Object.fromEntries([...q].filter(([k]) => !["open", "noside"].includes(k))), accent: "#0078d4", glass: q.has("clear"), session, old: "windows-1250" }),
    look() {}, waiting: () => waiting.splice(0), done() {}, keep: a => { session = a.session; }, draft: a => { drafts[a.id] = a.text; }, draft_read: a => drafts[a.id] ?? null,
    open: a => { const f = files[a.path]; if (!f) throw "gone"; if (f.no) throw f.no; return { path: a.path, ...f, enc: a.enc ?? f.enc, lang: lang(a.path), stamp: times[a.path], size: f.text.length }; },
    stamps: a => a.paths.map(p => files[p] ? [times[p], files[p].text.length] : null),
    added: a => ({ text: files[a.path].text.slice(a.from), size: files[a.path].text.length, stamp: times[a.path] }),
    save: a => {
      if (a.path.includes("System32")) throw "denied";
      if (a.stamp != null && files[a.path] && times[a.path] !== a.stamp) throw "changed";
      if (a.enc === "windows-1250" && /[^\u0000-\u024f€„“”‚‘’–—…•™]/.test(a.text)) throw "chars";
      put(a.path, a.text, { enc: a.enc, eol: a.eol }); return { stamp: times[a.path], size: a.text.length, lang: lang(a.path) };
    },
    beside: () => Object.keys(files).sort().map(p => ({ p, n: p.split("\\").pop() })), choose: () => chosen,
    reveal() {}, send() {}, apps: () => ["Poznámkový blok", "Visual Studio Code"], open_with() {}, follow: a => a.url.startsWith("http") ? null : D + decodeURI(a.url), clip: () => clip,
  };
  for (const n of ["tree", "table", "check", "format", "page"]) calls[n] = a => rust(n, a);
  return {
    log: [], files, drafts, put, choose: l => { chosen = l; }, session: () => session, clip: s => { clip = s; },
    call(n, a = {}) { this.log.push([n, a]); return (async () => structuredClone(await calls[n](a)))(); },
    say: (n, v) => (listeners[n] ?? []).forEach(f => f(v)), on: (n, f) => (listeners[n] ??= []).push(f), onDrop: f => (listeners.drop ??= []).push(f),
    show() {}, title(s) { document.title = s; }, minimize() {}, maximize() {}, maximized: async () => false, close() { this.log.push(["close"]); },
  };
})();
