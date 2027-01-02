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
  const G = 1e9, sizes = {
    "C:\\": { "Users": 268 * G, "Program Files (x86)": 214 * G, "Windows": 46 * G, "Riot Games": 38 * G, "Program Files": 61 * G, "pagefile.sys": 20 * G, "hiberfil.sys": 13 * G, "ProgramData": 29 * G, "XboxGames": 74 * G },
    "C:\\Users": { "sample": 266 * G, "Public": 2 * G },
    "C:\\Users\\sample": { "AppData": 118 * G, "Videos": 71 * G, "Downloads": 39 * G, "Pictures": 24 * G, "Documents": 9 * G, "Desktop": 5 * G },
    "C:\\Program Files (x86)": { "Steam": 201 * G, "Microsoft": 7 * G, "Razer": 4 * G, "Ostatné.zip": 2 * G },
    "C:\\Program Files": { "NVIDIA Corporation": 14 * G, "Adobe": 26 * G, "Docker": 12 * G, "WindowsApps": 9 * G }, "C:\\Windows": { "WinSxS": 14 * G, "System32": 17 * G, "Installer": 11 * G }, "C:\\Riot Games": { "VALORANT": 38 * G }, "C:\\XboxGames": { "Forza Horizon 5": 74 * G },
    [U + "\\Downloads"]: { "fotky-vianoce.zip": 22 * G, "Ultra Accessories": 12 * G, "Fonty": 5 * G },
  };
  const M = 60e3, inside = [["Vianoce 2026", 0, 1], ...Array.from({ length: 48 }, (_, i) => [`Vianoce 2026/IMG_${2401 + i}.jpg`, 3.1e6 + i * 7e4]), ["Vianoce 2026/video/koledy.mp4", 212e6], ["Vianoce 2026/video/ohňostroj.mp4", 148e6], ["Vianoce 2026/recepty/kapustnica.docx", 38e3], ["Vianoce 2026/recepty/medovníky.pdf", 412e3], ["zoznam.txt", 1200]].map(([n, s, d], i) => ({ n, s, d: !!d, m: now - 5 * D - i * 3 * M }));
  const news_ = (dir, n, s, d) => { let m = n, k = 2; while ((tree[dir] ??= []).some(x => x.n === m)) m = d ? `${n} ${k++}` : n.replace(/(?=\.[^.]*$)/, " " + k++); put(dir, m, s, 0, d); const i = tree[dir].at(-1); if (d) tree[i.p] = []; touch(dir); return i.p; };
  const slowly = async id => { for (let i = 1; i <= 5; i++) { say("step", { id, done: i, total: 5 }); await sleep(+q.get("work") || 10); } };
  const undoes = l => { back.push(() => l.forEach(p => { tree[dir(p)] = tree[dir(p)].filter(i => i.p !== p); touch(dir(p)); })); return l; };
  const archived = a => { if (/poškodený/.test(a.path)) throw "damaged"; if (/tajne/.test(a.path) && a.password !== "heslo") throw a.password ? "wrong" : "password"; };
  let mapAt = 0, fresh = [["Discord", "Discord.Discord", "1.0.9170", "1.0.9181"], ["Steam", "Valve.Steam", "2.10.91", "3.1.0"], ["7-Zip 24.08 (x64)", "7zip.7zip", "24.08", "26.01"], ["Visual Studio Code", "Microsoft.VisualStudioCode", "1.107.0", "1.108.1"], ["Opera GX Stable 124.0", "Opera.OperaGX", "124.0.5705", "125.0.5729"]].map(([name, id, version, new_]) => ({ name, id, version, new: new_ }));
  let holding = [{ name: "Microsoft Word", exe: "C:\\Office\\WINWORD.EXE", kind: "app", processes: [{ id: 1, began: "1" }], files: ["E:\\Zmluva o spolupráci 2027.pdf"] }, { name: "Spotify", exe: "C:\\x\\Spotify.exe", kind: "app", processes: [{ id: 2, began: "1" }], files: ["E:\\Hudba\\song demo v3.mp3"] }];
  const put_ = {};
  let clip = [[], false], back = [], held = false;
  const touch = d => setTimeout(() => say("touched", d), 30);
  const sleep = ms => new Promise(r => setTimeout(r, ms));
  const BIN = d => d + "$Recycle.Bin\\S-1-5-21-1001";
  let bin = q.get("bin") === "0" ? [] : [["7.Days.to.Die.v1.1.torrent", "Downloads", 149e3, .2], ["13. maturitná téma.docx", "Downloads", 21e3, .5], ["500hunters.zip", "Downloads", 1.9e9, .6], ["ACLib", "Downloads", 13e3, .6, 1], ["AdvancedSeasons-1.9.9.jar", "Downloads", 1.66e6, .7], ["Výlet Tatry.mp4", "Videos", 3.4e9, 1.4], ["IMG_2045.jpg", "Pictures", 4.1e6, 1.5], ["IMG_2046.jpg", "Pictures", 4.3e6, 1.5], ["starý projekt", "Documents", 2.2e9, 3.2, 1], ["node_modules", "Documents\\Projekty", 8.1e8, 5.1, 1], ["Audacity.lnk", "Desktop", 1e3, 6], ["faktúra 2025.pdf", "Documents", 2.4e5, 8.3], ["obsinstaller.exe", "Downloads", 1.4e8, 9.2], ["podcast 12.mp3", "Music", 6.1e7, 12.1], ["zaloha.7z", "Documents", 6.4e8, 41]].map(([n, f, s, ago, d], i) => ({ n, from: U + "\\" + f, p: BIN("C:\\") + "\\$R" + String(i).padStart(6, "A") + (/\.\w+$/.exec(n)?.[0] ?? ""), d: !!d, s, m: now - (ago + 30) * D, t: now - ago * D }));
  const inBin = async (a, f) => { if (q.get("held") === "1" && holding.length && a.paths.some(p => bin.find(i => i.p === p)?.n.includes("Tatry"))) throw "held|$RAAAAA5.mp4: Proces nemá prístup k súboru."; await slowly(a.id); const l = bin.filter(i => a.paths.includes(i.p)); bin = bin.filter(i => !l.includes(i)); setTimeout(() => say("touched", BIN("C:\\")), 30); return f(l); };
  const calls = {
    bin_list: () => ({ items: structuredClone(bin), drives: [{ path: "C:\\", dir: BIN("C:\\"), total: 999e9, free: 212e9 }, { path: "D:\\", dir: BIN("D:\\"), total: 2e12, free: 140e9 }] }),
    bin_restore: a => inBin(a, l => { back.push(() => { bin.push(...l); }); return l.map(i => { put(i.from, i.n, i.d ? 0 : i.s, 0, i.d); const p = tree[i.from].at(-1).p; if (i.d) tree[p] = []; return p; }); }),
    bin_delete: a => inBin(a, () => null), bin_empty: () => { bin = []; say("touched", BIN("C:\\")); },
    state: () => ({ values, prefs: structuredClone(prefs), glass: q.has("glass"), accent: "#0078d4", at: q.get("at") ?? "", home: U }),
    set_prefs: a => Object.assign(prefs, structuredClone(a.change)),
    places: a => structuredClone(put_[a.path.toLowerCase()] ?? {}), set_places: a => { put_[a.path.toLowerCase()] = structuredClone(a.places); },
    look() {}, watch() {}, stop() {}, properties() {}, explorer() {}, eject() {}, new_window() {}, send() {}, menu: () => "",
    side: () => ({
      pins: prefs.pins.map(id => ({ id, path: id === "apps" ? "" : known[id] ? U + "\\" + known[id] : id, name: name(known[id] ?? id), gone: false })),
      known: Object.entries(known).map(([id, n]) => ({ id, path: U + "\\" + n, name: n, gone: false })),
      drives: [{ path: "C:\\", name: "", kind: "disk", ssd: true, system: "NTFS", total: 999e9, free: 212e9, ready: true, windows: true }, { path: "D:\\", name: "Hry", kind: "disk", ssd: false, system: "NTFS", total: 2e12, free: 140e9, ready: true, windows: false }, { path: "E:\\", name: "KINGSTON", kind: "usb", ssd: null, system: "exFAT", total: 64e9, free: 41e9, ready: true, windows: false }],
      others: [{ name: "iCloud Drive", path: U + "\\iCloudDrive", kind: "cloud" }, { name: "Ubuntu", path: "\\\\wsl.localhost\\Ubuntu", kind: "linux" }, { name: "", path: "::{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}", kind: "network" }],
    }),
    pc: () => ({ name: "SAMPLE-PC", windows: "Windows 11 Pro 25H2", cpu: "AMD Ryzen 7 7800X3D 8-Core Processor", gpu: "NVIDIA GeForce RTX 4070", memory: 34e9, memory_free: 15e9, up: 93600 }),
    list: async a => { await sleep(+q.get("slow") || 0); const l = tree[a.path] ?? tree[a.path + "\\"]; if (!l) throw a.path.includes("denied") ? "denied" : "gone"; return structuredClone(l); },
    recents: a => [...tree[U + "\\Downloads"], ...tree[U + "\\Documents"], ...tree[U + "\\Pictures"].slice(0, 12)].filter(i => !i.d).map((i, k) => ({ ...i, why: ["downloaded", "edited", "opened"][k % 3], when: i.m })).sort((x, y) => y.when - x.when).slice(0, a.n),
    kinds: a => Object.fromEntries(a.exts.map(e => [e, { ".pdf": "Dokument PDF", ".txt": "Textový dokument", ".exe": "Aplikácia", ".jpg": "Obrázok JPG" }[e] ?? "Súbor " + e.slice(1).toUpperCase()])),
    what: a => tree[a.path] ? "folder" : find(a.path) ? "file" : "",
    read_text: a => /\.(txt|md)$/.test(a.path) ? "Nakúpiť:\n- chlieb\n- mlieko\n" : null,
    search: async a => { if (!a.id) return; const w = a.q.toLowerCase(); await sleep(60); say("found", { id: a.id, items: Object.entries(tree).filter(([d]) => d.startsWith(a.dir)).flatMap(e => e[1]).filter(i => i.n.toLowerCase().includes(w)).slice(0, 500), end: true }); },
    work: async ({ job: j }) => {
      if (j.kind !== "copy" && q.get("held") === "1" && holding.length && j.paths.some(p => /Zmluva/.test(p))) throw "held|Zmluva o spolupráci 2027.pdf: Proces nemá prístup k súboru.";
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
    archive_list: a => { archived(a); return { entries: inside, size: inside.reduce((n, e) => n + e.s, 0), packed: 5e8, locked: /tajne/.test(a.path), files: /part/.test(a.path) ? [1, 2, 3] : [a.path], more: false }; },
    archive_set: a => { if (/chýba/.test(a.path)) throw "missing|chýba.part2.rar"; const m = a.path.match(/(.*)\.part\d+\.rar$/); return m ? tree[dir(a.path)].map(i => i.p).filter(p => p.startsWith(m[1] + ".part")) : [a.path]; },
    archive_unpack: async a => { archived(a); await slowly(a.id); return undoes(a.only ? a.only.map(n => { const e = inside.find(i => i.n === n); return news_(a.to, n.split("/").pop(), e?.s ?? 0, !e || e.d); }) : [news_(a.to, name(a.path).replace(/(\.part\d+)?\.\w+$/, ""), 0, true)]); },
    archive_make: async a => { await slowly(a.id); const n = `${a.plan.name}.${a.plan.kind}`; return undoes(a.plan.part ? [1, 2, 3].map(i => news_(a.to, `${n}.00${i}`, a.plan.part)) : [news_(a.to, n, 4e7)]); },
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
    held_by: a => { if (q.get("held") === "0") return []; return holding.filter(h => a.paths.some(p => p.length <= 3 || /Zmluva|Fonty/.test(p))); },
    close_program: async a => { await sleep(150); if (a.exe.includes("WINWORD") && !a.force) return false; holding = holding.filter(h => h.exe !== a.exe); return true; },
    trace: a => a.name === "Discord" ? { name: a.name, publisher: "", dir: "", exe: a.exe } : null,
    leftovers: () => { const l = ["AppData\\Roaming\\discord", "AppData\\Local\\Discord"]; for (const p of l) { const d = dir(U + "\\" + p); if (!(tree[d] ?? []).length) put(d, name(p), 0, 0, true); } return l.map((p, i) => ({ path: U + "\\" + p, bytes: [4.2e8, 9.6e7][i] })); },
    new_versions: async a => { if (a.how !== "known") await sleep(+q.get("work") || 120); return { at: now - 2 * 60e3, list: structuredClone(fresh) }; },
    update_program: async a => { await sleep(+q.get("work") || 120); if (a.id === "Valve.Steam") throw "running"; fresh = fresh.filter(u => u.id !== a.id); return ""; },
    map_start: a => { if (a.again || !mapAt) mapAt = Date.now(); }, map_forget: a => { for (const p of a.paths) if (!find(p) && dir(p) in sizes) delete sizes[dir(p)][name(p)]; },
    map_level: a => {
      const done = Date.now() - mapAt > (+q.get("map") || 300), part = done ? 1 : .4, l = sizes[a.path] ?? {};
      const tiles = Object.entries(l).map(([n, s]) => { const p = (a.path.endsWith("\\") ? a.path : a.path + "\\") + n, k = sizes[p]; return { n, p, d: !/\.\w{2,4}$/.test(n), s: s * part, c: k ? 5000 : 1, k: Object.entries(k ?? {}).map(([n, s]) => [n, s * part, true]) }; }).sort((a, b) => b.s - a.s);
      const size = tiles.reduce((n, t) => n + t.s, 0);
      return { size: size * 1.02, count: 48210, tiles, rest: [1290, size * .02], done, stopped: false, shut: 3, at: mapAt };
    },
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
