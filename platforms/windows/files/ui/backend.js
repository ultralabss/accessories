// The bridge to the program. Opened in a plain browser, the page runs on sample data.
const backend = (() => {
  const t = window.__TAURI__;
  if (t) {
    const w = t.window.getCurrentWindow();
    return {
      call: t.core.invoke,
      picture: (p, s, icon, v, tight) => `${t.core.convertFileSrc(p, "icon")}?s=${Math.round(s * devicePixelRatio)}&i=${+icon}&v=${v}${tight ? "&t=1" : ""}`,
      on: (n, f) => w.listen(n, e => f(e.payload)),
      onDrop: f => t.webview.getCurrentWebview().onDragDropEvent(e => {
        const p = e.payload;
        f({ type: p.type, paths: p.paths, x: p.position?.x / devicePixelRatio, y: p.position?.y / devicePixelRatio });
      }),
      show: () => window.QUIET || w.show().then(() => w.setFocus()),
      title: s => w.setTitle(s),
      minimize: () => w.minimize(), maximize: () => w.toggleMaximize(), maximized: () => w.isMaximized(), close: () => w.close(),
    };
  }

  // Sample data
  const H = 3600e3, D = 24 * H, now = Date.now();
  const listeners = {};
  const say = (n, v) => (listeners[n] ?? []).forEach(f => f(v));
  const U = "C:\\Users\\sample";
  const tree = {};
  const put = (dir, n, s, ago, d = false, h = false) => (tree[dir] ??= []).push({ n, p: (dir.endsWith("\\") ? dir : dir + "\\") + n, d, s, m: now - ago, c: now - ago - H, h, l: false });
  for (const [i, n] of ["Desktop", "Downloads", "Documents", "Pictures", "Music", "Videos", "iCloudDrive"].entries()) { put(U, n, 0, i * D, true); tree[U + "\\" + n] = []; }
  for (const [n, s, a] of [["Zmluva o spolupráci 2027.pdf", 482e3, .4 * H], ["Logo Ultra Labs.png", 1.2e6, 2 * H], ["ultra-setup.exe", 9.6e6, 5 * H], ["Výpis z účtu december.pdf", 88e3, 26 * H], ["fotky-vianoce.zip", 412e6, 2 * D], ["Prezentácia pre klienta.pptx", 7.4e6, 3 * D], ["song demo v3.mp3", 8.1e6, 6 * D], ["poznámky.txt", 1.4e3, 12 * D], ["Rozpočet.xlsx", 44e3, 30 * D], ["Veľmi dlhý názov súboru, ktorý sa nikam nezmestí, lebo ho niekto stiahol z webu (1) (2).docx", 21e3, 31 * D]]) put(U + "\\Downloads", n, s, a);
  put(U + "\\Downloads", "Fonty", 0, D, true);
  put(U + "\\Downloads", "Ultra Accessories", 0, 3 * H, true);
  tree[U + "\\Downloads\\Fonty"] = [];
  tree[U + "\\Downloads\\Ultra Accessories"] = [];
  for (let i = 1; i <= 21; i++) put(U + "\\Downloads\\Ultra Accessories", "v" + i, 0, i * H, true), tree[U + "\\Downloads\\Ultra Accessories\\v" + i] = [];
  for (const [n, a] of [["Projekty", D], ["Faktúry", 3 * D], ["Škola", 90 * D]]) { put(U + "\\Documents", n, 0, a, true); tree[U + "\\Documents\\" + n] = []; }
  put(U + "\\Documents", "Zoznam úloh.md", 3e3, H);
  for (let i = 1; i <= 60; i++) put(U + "\\Pictures", `IMG_${1000 + i}.jpg`, 3e6 + i * 1e4, i * 7 * H);
  for (const n of ["Program Files", "Program Files (x86)", "Riot Games", "Users", "Windows"]) { put("C:\\", n, 0, 20 * D, true); tree["C:\\" + n] = []; }
  put("C:\\", "pagefile.sys", 8e9, D, false, true);
  put("C:\\Riot Games", "VALORANT", 0, 200 * D, true);
  tree["C:\\Riot Games\\VALORANT"] = [];
  put("C:\\Riot Games\\VALORANT", "live", 0, 200 * D, true);
  tree["C:\\Riot Games\\VALORANT\\live"] = [];
  tree["C:\\Big"] = Array.from({ length: 20000 }, (_, i) => ({ n: `file ${i}.txt`, p: `C:\\Big\\file ${i}.txt`, d: false, s: i * 1000, m: now - i * H, c: now - i * H, h: false, l: false }));
  tree["D:\\"] = [];

  const known = { desktop: "Desktop", downloads: "Downloads", documents: "Documents", pictures: "Pictures", music: "Music", videos: "Videos" };
  const prefs = { pins: ["apps", ...Object.keys(known)], closed: [], side: 216, hidden: false, views: {}, size: [1080, 680], icon: 72 };
  const q = new URLSearchParams(location.search);
  const values = Object.fromEntries([...q].filter(([k]) => k !== "at"));
  const name = p => p.split("\\").filter(Boolean).pop();
  const dir = p => { const d = p.slice(0, p.lastIndexOf("\\")); return d.length < 3 ? d + "\\" : d; };
  const find = p => (tree[dir(p)] ?? []).find(i => i.p === p);
  const app = (n, publisher, bytes, remove = "key:" + n, store = false) => ({ name: n, open: "shell:AppsFolder\\" + n, exe: "C:\\x\\" + n + ".exe", version: "1." + n.length, publisher, bytes, date: "20261220", store, remove });
  let programs = [app("7-Zip", "Igor Pavlov", 5.6e6), app("Calculator", "Microsoft", 0, "", true), app("ChatGPT", "OpenAI", 0, "pkg:x", true), app("Claude", "Anthropic", 4.1e8), app("Discord", "Discord Inc.", 3.2e8), app("Figma", "Figma, Inc.", 2.8e8), app("Medal", "Medal B.V.", 3e8), app("Opera GX", "Opera", 7e8), app("Paint", "Microsoft", 0, "", true), app("Razer Synapse", "Razer Inc.", 5e8), app("Spotify", "Spotify AB", 2.9e8), app("Steam", "Valve", 1.1e9), app("Telegram", "Telegram FZ-LLC", 1.7e8), app("VALORANT", "Riot Games", 0), app("Visual Studio Code", "Microsoft", 4e8), { ...app("Microsoft Visual C++ 2022 Redistributable (x64)", "Microsoft", 2e7), open: "", exe: "" }];
  const put_ = {};
  let clip = [[], false], back = [], held = false;
  const touch = d => setTimeout(() => say("touched", d), 30);
  const sleep = ms => new Promise(r => setTimeout(r, ms));
  const calls = {
    state: () => ({ values, prefs: structuredClone(prefs), glass: q.has("glass"), accent: "#0078d4", at: q.get("at") ?? "", home: U }),
    set_prefs: a => Object.assign(prefs, structuredClone(a.change)),
    wall: () => { if (!q.has("wall")) throw "none"; return { path: "wall.jpg", colour: "#204060", how: "fill", screen: [0, 0, 1920, 1080], at: [300, 150] }; },
    places: a => structuredClone(put_[a.path.toLowerCase()] ?? {}), set_places: a => { put_[a.path.toLowerCase()] = structuredClone(a.places); },
    look() {}, watch() {}, stop() {}, properties() {}, explorer() {}, eject() {}, new_window() {}, send() {}, menu: () => "",
    side: () => ({
      pins: prefs.pins.map(id => ({ id, path: id === "apps" ? "" : known[id] ? U + "\\" + known[id] : id, name: name(known[id] ?? id), gone: false })),
      known: Object.entries(known).map(([id, n]) => ({ id, path: U + "\\" + n, name: n, gone: false })),
      drives: [{ path: "C:\\", name: "", kind: "disk", ssd: true, system: "NTFS", total: 999e9, free: 212e9, ready: true, windows: true }, { path: "D:\\", name: "Hry", kind: "disk", ssd: false, system: "NTFS", total: 2e12, free: 140e9, ready: true, windows: false }, { path: "E:\\", name: "KINGSTON", kind: "usb", ssd: null, system: "exFAT", total: 64e9, free: 41e9, ready: true, windows: false }],
      others: [{ name: "iCloud Drive", path: U + "\\iCloudDrive", kind: "cloud" }, { name: "Ubuntu", path: "\\\\wsl.localhost\\Ubuntu", kind: "linux" }, { name: "", path: "::{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}", kind: "network" }],
    }),
    pc: () => ({ name: "FIUIPKO", windows: "Windows 11 Pro 25H2", cpu: "AMD Ryzen 7 7800X3D 8-Core Processor", gpu: "NVIDIA GeForce RTX 4070", memory: 34e9, memory_free: 15e9, up: 93600 }),
    list: async a => { await sleep(+q.get("slow") || 0); const l = tree[a.path] ?? tree[a.path + "\\"]; if (!l) throw a.path.includes("denied") ? "denied" : "gone"; return structuredClone(l); },
    recents: a => [...tree[U + "\\Downloads"], ...tree[U + "\\Documents"], ...tree[U + "\\Pictures"].slice(0, 12)].filter(i => !i.d).map((i, k) => ({ ...i, why: ["downloaded", "edited", "opened"][k % 3], when: i.m })).sort((x, y) => y.when - x.when).slice(0, a.n),
    kinds: a => Object.fromEntries(a.exts.map(e => [e, { ".pdf": "Dokument PDF", ".txt": "Textový dokument", ".exe": "Aplikácia", ".jpg": "Obrázok JPG" }[e] ?? "Súbor " + e.slice(1).toUpperCase()])),
    what: a => tree[a.path] ? "folder" : find(a.path) ? "file" : "",
    read_text: a => /\.(txt|md)$/.test(a.path) ? "Nakúpiť:\n- chlieb\n- mlieko\n" : null,
    search: async a => { if (!a.id) return; const w = a.q.toLowerCase(); await sleep(60); say("found", { id: a.id, items: Object.entries(tree).filter(([d]) => d.startsWith(a.dir)).flatMap(e => e[1]).filter(i => i.n.toLowerCase().includes(w)).slice(0, 500), end: true }); },
    work: async ({ job: j }) => {
      for (let i = 1; i <= 5; i++) { say("step", { id: j.id, done: i, total: 5 }); await sleep(+q.get("work") || 10); }
      const out = [], undo = [];
      for (const p of j.paths) {
        const i = find(p);
        if (j.kind !== "copy") tree[dir(p)] = tree[dir(p)].filter(x => x !== i);
        if (j.kind === "copy" || j.kind === "move") {
          const l = tree[j.to] ??= [];
          let n = i.n;
          if (j.clash === "replace") tree[j.to] = l.filter(x => x.n !== n); else while (tree[j.to].some(x => x.n === n)) n = n.replace(/(\.[^.]*)?$/, " 2$1");
          const c = { ...i, n, p: (j.to.endsWith("\\") ? j.to : j.to + "\\") + n };
          tree[j.to].push(c);
          out.push(c.p);
          undo.push(() => { tree[j.to] = tree[j.to].filter(x => x !== c); if (j.kind === "move") tree[dir(p)].push(i); });
          touch(j.to);
        } else { out.push(p); undo.push(() => tree[dir(p)].push(i)); }
        touch(dir(p));
      }
      back.push(() => { undo.forEach(f => f()); j.paths.forEach(p => touch(dir(p))); if (j.to) touch(j.to); });
      return out;
    },
    clashes: a => a.paths.filter(p => dir(p) !== a.to).map(name).filter(n => tree[a.to]?.some(i => i.n === n)),
    rename: a => { const i = find(a.path), to = a.path.slice(0, a.path.lastIndexOf("\\") + 1) + a.name; if (find(to) && to !== a.path) throw "taken"; if (/[?*]/.test(a.name)) throw "name"; if (tree[i.p]) { tree[to] = tree[i.p]; delete tree[i.p]; } i.n = a.name; i.p = to; touch(dir(to)); return to; },
    make: a => { const l = tree[a.dir]; let n = a.name, k = 2; while (l.some(i => i.n === n)) n = a.name + " " + k++; put(a.dir, n, 0, 0, a.folder); const p = l.at(-1).p; if (a.folder) tree[p] = []; back.push(() => { tree[a.dir] = tree[a.dir].filter(i => i.p !== p); touch(a.dir); }); touch(a.dir); return p; },
    undo: () => { const f = back.pop(); f?.(); return !!f; },
    has_bin: a => !a.path.startsWith("E:"),
    clip_set: a => { clip = [a.paths, a.cut]; }, clip_get: () => clip, clip_clear: () => { clip = [[], false]; },
    open: a => find(a.path)?.d ? a.path : null,
    drop_moves: a => !held && a.from[0] === a.to[0],
    programs: () => structuredClone(programs),
    remove_program: async a => { await sleep(+q.get("work") || 400); programs = programs.filter(p => p.remove !== a.what); return true; },
    // Windows drags files for us; here the pointer does.
    drag: a => new Promise(done => {
      const move = e => { held = e.ctrlKey; say("drop", { type: "over", x: e.clientX, y: e.clientY }); };
      const up = e => { removeEventListener("pointermove", move, true); removeEventListener("pointerup", up, true); say("drop", { type: "drop", paths: a.paths, x: e.clientX, y: e.clientY }); done(); };
      addEventListener("pointermove", move, true);
      addEventListener("pointerup", up, true);
      say("drop", { type: "enter", paths: a.paths, x: 0, y: 0 });
    }),
  };
  const hue = s => [...s].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 7);
  return {
    log: [],
    call(n, a = {}) { this.log.push([n, a]); return (async () => structuredClone(await calls[n](a)))(); },
    picture(p, size) {
      const h = hue(name(p)), pic = /\.(jpg|png)$/.test(p), prog = p.startsWith("shell:");
      const s = pic ? `<rect width="96" height="64" y="16" rx="3" fill="hsl(${h} 60% 62%)"/><circle cx="70" cy="34" r="8" fill="#fff8"/><path d="M0 80 34 40l22 24 12-12 28 28z" fill="hsl(${h} 50% 35%)"/>`
        : prog ? `<rect x="6" y="6" width="84" height="84" rx="20" fill="hsl(${h} 65% 50%)"/><text x="48" y="62" font-size="40" text-anchor="middle" fill="#fff" font-family="sans-serif">${name(p)[0]}</text>`
        : `<path d="M22 6h36l18 18v62a4 4 0 0 1-4 4H22a4 4 0 0 1-4-4V10a4 4 0 0 1 4-4z" fill="#f4f4f6" stroke="#0002"/><path d="M58 6v14a4 4 0 0 0 4 4h14z" fill="#d5d5da"/><text x="47" y="70" font-size="15" font-weight="700" text-anchor="middle" fill="hsl(${h} 60% 45%)" font-family="sans-serif">${(/\.(\w{1,4})$/.exec(p)?.[1] ?? "").toUpperCase()}</text>`;
      const [x, y, w, t] = pic ? [0, 16, 96, 64] : prog ? [6, 6, 84, 84] : [17, 5, 60, 86], k = size * devicePixelRatio / Math.max(w, t);
      return "data:image/svg+xml," + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="${w * k}" height="${t * k}" viewBox="${x} ${y} ${w} ${t}">${s}</svg>`);
    },
    say, on: (n, f) => (listeners[n] ??= []).push(f), onDrop: f => (listeners.drop ??= []).push(f),
    show() {}, title(s) { document.title = s; }, minimize() {}, maximize() {}, maximized: async () => false, close() {},
  };
})();
