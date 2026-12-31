// The page on sample files, in Chromium: node tests/page.js   (needs playwright and ffmpeg)
const { chromium } = require("playwright");
const assert = require("node:assert/strict"), { execFileSync } = require("node:child_process"), fs = require("node:fs"), http = require("node:http"), os = require("node:os"), path = require("node:path");
const ui = ["../ui", "../../files/ui", "../../settings/ui/font"].map(d => path.join(__dirname, d));
const TYPES = { html: "text/html", js: "text/javascript", css: "text/css", svg: "image/svg+xml", webm: "video/webm", jpg: "image/jpeg" };
const dir = fs.mkdtempSync(path.join(os.tmpdir(), "ultra-view-"));
const film = path.join(dir, "film.webm");
execFileSync("ffmpeg", ["-v", "error", "-f", "lavfi", "-i", "testsrc=s=320x180:d=80:r=5,format=yuv420p", "-c:v", "libvpx", "-g", "10", "-deadline", "realtime", "-cpu-used", "8", film]);
execFileSync("ffmpeg", ["-v", "error", "-f", "lavfi", "-i", "color=c=0x336699:s=1200x800", "-frames:v", "1", path.join(dir, "foto.jpg")]);
fs.writeFileSync(path.join(dir, "film.sk.srt"), Buffer.from("1\r\n00:00:00,000 --> 00:00:30,000\r\n<i>Za\xe8iatok</i>\r\n\r\n2\r\n00:00:40,000 --> 00:01:00,000\r\nDruh\xfd\r\n", "latin1"));
const svg = n => { const [w, h] = n.startsWith("portret") ? [600, 1200] : [1600, 1000]; return `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}"><rect width="100%" height="100%" fill="hsl(${n.length * 40} 60% 50%)"/></svg>`; };
const server = http.createServer((q, a) => {
  const n = decodeURIComponent(new URL(q.url, "http://x").pathname.slice(1)) || "index.html", x = n.split(".").pop();
  const f = n.startsWith("sample/") ? path.join(dir, n.slice(7)) : ui.map(d => path.join(d, n)).find(p => fs.existsSync(p));
  a.setHeader("Content-Type", TYPES[x] ?? ""); a.setHeader("Access-Control-Allow-Origin", "*");
  const b = f && fs.existsSync(f) ? fs.readFileSync(f) : x === "svg" ? Buffer.from(svg(n.slice(7))) : null;
  if (!b) { a.statusCode = n.endsWith(".heic") ? 415 : 404; return a.end(); }
  // Parts of 64 KB, as the program gives out parts too
  const r = /bytes=(\d+)-(\d*)/.exec(q.headers.range ?? "");
  if (!r) return a.end(b);
  const s = +r[1], e = Math.min(b.length - 1, r[2] ? +r[2] : Infinity, s + 65535);
  a.writeHead(206, { "Content-Range": `bytes ${s}-${e}/${b.length}`, "Accept-Ranges": "bytes" }); a.end(b.subarray(s, e + 1));
}).listen(0);

const name = p => p.evaluate(() => it()?.n);
const calls = (p, n) => p.evaluate(n => backend.log.filter(l => l[0] === n).map(l => l[1]), n);
const on = (p, n) => p.waitForFunction(n => shot?.i.n === n && !document.querySelector("#view[data-wait]"), n);
const z = p => p.evaluate(() => shot.lay.percent);

const tests = {
  async "through the folder in its order, by keys, buttons and small pictures"(p) {
    await on(p, "hory.svg"); assert.equal(await p.locator("#title small").textContent(), "2 z 8");
    await p.keyboard.press("ArrowRight"); await on(p, "IMG_2041.heic"); await p.locator("#next").click(); await on(p, "jazero.svg");
    await p.keyboard.press("End"); await on(p, "portret.svg"); assert.equal(await p.locator("#next.off").count(), 1);
    await p.keyboard.press("ArrowRight"); await p.waitForTimeout(350); assert.equal(await name(p), "portret.svg");
    await p.keyboard.press("t"); await p.waitForTimeout(450); await p.locator("#strip button").nth(4).click(); await on(p, "les.svg"); assert.equal(await p.locator("#strip [aria-selected]").getAttribute("data-p"), "C:\\Users\\sample\\Pictures\\les.svg");
    assert.equal((await calls(p, "fit")).length, 1); assert.deepEqual((await calls(p, "keep")).at(-1), { strip: true });
  },
  async "arrows pressed quickly end at the right picture"(p) {
    await on(p, "hory.svg"); await p.evaluate(() => { for (let i = 0; i < 4; i++) step(1); }); await on(p, "mesto.svg"); assert.equal(await p.locator(".shot").count(), 1);
  },
  async "sorted as in the file manager"(p) { assert.deepEqual(await p.evaluate(() => items.slice(0, 3).map(i => i.n)), ["portret.svg", "plaz.svg", "IMG_2041.heic"]); },
  async "zoom keeps the place under the pointer, dragging stays inside"(p) {
    await on(p, "hory.svg"); const fit = await z(p); assert.equal(fit, 63);
    await p.waitForTimeout(500); const under = () => p.evaluate(() => { const r = shot.e.getBoundingClientRect(); return [(300 - r.left) / r.width, (200 - r.top) / r.height]; });
    await p.mouse.move(300, 200); const a = await under(); await p.mouse.wheel(0, -500); await p.waitForTimeout(700); const b = await under();
    assert.ok(await z(p) > 140); assert.ok(Math.hypot(a[0] - b[0], a[1] - b[1]) < .002, `${a} ${b}`);
    await p.mouse.down(); await p.mouse.move(980, 620, { steps: 5 }); await p.mouse.up(); await p.waitForTimeout(100);
    const r = await p.evaluate(() => { const r = shot.e.getBoundingClientRect(); return [r.left, r.top, r.right >= innerWidth, r.bottom >= innerHeight]; }); assert.ok(r[0] <= .5 && r[1] <= .5 && r[2] && r[3], r);
    await p.mouse.dblclick(500, 300); await p.waitForTimeout(700); assert.equal(await z(p), fit); await p.mouse.dblclick(500, 300); await p.waitForTimeout(700); assert.equal(await z(p), 100);
    await p.keyboard.press("0"); await p.waitForTimeout(500); await p.mouse.move(500, 300); await p.mouse.down(); await p.mouse.move(520, 320, { steps: 3 }); await p.mouse.up(); assert.equal((await p.evaluate(() => backend.log.filter(l => l[0] === "move").length)), 1);
  },
  async "turning fits again and only a JPEG can keep it"(p) {
    await on(p, "foto.jpg"); assert.equal(await p.locator(".keep.on").count(), 0); await p.keyboard.press("r"); await p.waitForTimeout(700);
    const r = await p.evaluate(() => { const r = shot.e.getBoundingClientRect(); return [Math.round(r.height), innerHeight, Math.round(r.width / r.height * 100)]; }); assert.deepEqual([r[0], r[2]], [r[1], 67]);
    await p.locator(".keep.on").click(); await p.waitForFunction(() => backend.log.some(l => l[0] === "turn")); assert.deepEqual(await calls(p, "turn"), [{ path: "C:\\Users\\sample\\Pictures\\foto.jpg", quarters: 1 }]);
    await p.waitForFunction(() => shot.i.v === 1 && shot.lay.quarters === 0); await p.keyboard.press("ArrowRight"); await on(p, "hory.svg"); await p.keyboard.press("Shift+R"); await p.waitForTimeout(500); assert.equal(await p.locator(".keep.on").count(), 0); assert.equal(await p.evaluate(() => shot.lay.quarters), 3);
  },
  async "to the bin and back"(p) {
    await on(p, "hory.svg"); await p.keyboard.press("Delete"); await on(p, "IMG_2041.heic"); assert.equal(await p.evaluate(() => items.length), 7);
    await p.locator("#toast.on button").click(); await on(p, "hory.svg"); assert.equal(await p.evaluate(() => items.length), 8);
  },
  async "a second Delete does not take a picture nobody has seen yet"(p) {
    await on(p, "hory.svg"); await p.evaluate(() => { trash(); trash(); }); await on(p, "IMG_2041.heic"); await p.evaluate(() => { step(1); trash(); }); await p.waitForTimeout(400);
    assert.equal((await calls(p, "trash")).length, 1);
  },
  async "asks where there is no bin, and the last one leaves an empty window"(p) {
    await on(p, "hory.svg"); await p.keyboard.press("Delete"); await p.locator(".ask").waitFor(); await p.keyboard.press("Escape"); await p.waitForTimeout(300); assert.equal((await calls(p, "trash")).length, 0);
    await p.keyboard.press("Delete"); await p.locator(".veil:not([inert]) .red").click(); await p.waitForFunction(() => at === -1); await p.locator(".wrong", { hasText: "už nie sú" }).waitFor(); await p.keyboard.press("ArrowRight"); await p.keyboard.press("r");
  },
  async "what cannot be shown says what is missing"(p) {
    await on(p, "IMG_2041.heic"); await p.locator(".wrong", { hasText: "HEIC" }).waitFor(); await p.locator(".wrong .main").click(); assert.deepEqual(await calls(p, "store"), [{ what: "heif" }]);
    await p.locator(".wrong .gbtn").last().click(); await p.locator(".menu button", { hasText: "Skicár" }).click(); assert.equal((await calls(p, "open_with"))[0].name, "Skicár");
    await p.keyboard.press("PageUp"); await on(p, "hevc.webm"); await p.locator(".wrong", { hasText: "HEVC" }).waitFor();
  },
  async "edits and reads the text of still pictures only"(p) {
    await on(p, "foto.jpg"); await p.keyboard.press("e"); await p.locator("#more").click(); await p.locator(".menu button", { hasText: "text z obrázka" }).click();
    assert.equal((await calls(p, "edit")).length, 1); assert.equal((await calls(p, "read")).length, 1);
    await p.keyboard.press("PageDown"); await p.waitForFunction(() => shot && !/foto/.test(shot.i.n)); await p.keyboard.press("e"); assert.equal((await calls(p, "edit")).length, 1);
  },
  async "picture into the clipboard"(p) {
    await on(p, "foto.jpg"); await p.keyboard.press("Control+c"); await p.locator("#toast.on", { hasText: "schránke" }).waitFor();
    assert.equal(await p.evaluate(async () => { const b = await createImageBitmap(await (await navigator.clipboard.read())[0].getType("image/png")); return b.width; }), 1200);
  },
  async "video plays, seeks, and remembers its place"(p) {
    await on(p, "film.webm"); await p.waitForFunction(() => !shot.e.paused && shot.e.currentTime > .3);
    await p.locator("#words", { hasText: "Začiatok" }).waitFor();
    await p.keyboard.press("5"); await p.waitForFunction(() => Math.abs(shot.e.currentTime - 40) < 2); await p.locator("#words", { hasText: "Druhý" }).waitFor(); await p.keyboard.press("c"); await p.waitForFunction(() => !document.querySelector("#words span"));
    await p.keyboard.press("ArrowRight"); await p.waitForFunction(() => shot.e.currentTime > 44); await p.keyboard.press(" "); await p.waitForFunction(() => backend.log.some(l => l[0] === "leave")); const left = (await calls(p, "leave")).at(-1); assert.ok(left.at > 44 && left.long > 79);
    const b = await p.locator(".time").boundingBox(); await p.mouse.move(b.x + b.width * .25, b.y + 17); await p.locator("#look.on[data-on]").waitFor(); assert.equal(await p.locator("#look span").textContent(), "0:20");
    await p.mouse.down(); await p.mouse.move(b.x + b.width * .75, b.y + 17, { steps: 6 }); await p.mouse.up(); await p.waitForFunction(() => Math.abs(shot.e.currentTime - 60) < 1.5);
    await p.keyboard.press("m"); assert.equal(await p.evaluate(() => shot.e.muted), true); await p.keyboard.press("ArrowUp"); assert.equal(await p.evaluate(() => shot.e.muted), false);
    await p.keyboard.press("Shift+>"); assert.equal(await p.evaluate(() => shot.e.playbackRate), 1.25); await p.locator(".tool.word").click(); await p.locator(".menu button", { hasText: "Normálna" }).click(); assert.equal(await p.evaluate(() => shot.e.playbackRate), 1);
    await p.keyboard.press("PageDown"); await on(p, "hory.svg"); assert.equal(await p.locator("#words").count(), 0); await p.keyboard.press("PageUp"); await on(p, "film.webm"); await p.locator("#toast.on", { hasText: "Pokračuje sa od 1:0" }).waitFor(); await p.locator("#toast button").click(); await p.waitForFunction(() => shot.e.currentTime < 5);
  },
  async "controls go when the pointer rests, and come back"(p) {
    await on(p, "hory.svg"); await p.mouse.move(500, 300); await p.waitForFunction(() => document.documentElement.hasAttribute("data-rest"), null, { timeout: 4000 });
    await p.mouse.move(510, 300); assert.equal(await p.evaluate(() => document.documentElement.hasAttribute("data-rest")), false); await p.locator("#bar").hover(); await p.waitForTimeout(3100); assert.equal(await p.evaluate(() => document.documentElement.hasAttribute("data-rest")), false);
  },
  async "full screen, Escape, facts"(p) {
    await on(p, "hory.svg"); await p.keyboard.press("f"); await p.waitForFunction(() => backend.isfull); await p.keyboard.press("Escape"); await p.waitForFunction(() => !backend.isfull); assert.equal((await p.evaluate(() => backend.log.filter(l => l[0] === "close").length)), 0);
    await p.keyboard.press("i"); await p.locator("#info", { hasText: "iPhone 17 Pro" }).waitFor(); assert.match(await p.locator("#info").textContent(), /1600 × 1000 \(1,6 MP\)/); await p.keyboard.press("Escape"); assert.equal((await p.evaluate(() => backend.log.filter(l => l[0] === "close").length)), 1);
  },
};
const START = {
  "edits and reads the text of still pictures only": "files=foto.jpg,hory.svg",
  "sorted as in the file manager": "by=size&down", "turning fits again and only a JPEG can keep it": "files=foto.jpg,hory.svg", "picture into the clipboard": "files=foto.jpg",
  "asks where there is no bin, and the last one leaves an empty window": "files=hory.svg&nobin", "what cannot be shown says what is missing": "files=hevc.webm,IMG_2041.heic&at=IMG_2041.heic", "video plays, seeks, and remembers its place": "files=film.webm,hory.svg&subs",
};
(async () => {
  const b = await chromium.launch({ args: ["--autoplay-policy=no-user-gesture-required"] });
  const only = process.argv[2], all = Object.entries(tests).filter(([n]) => !only || n.includes(only));
  let bad = 0;
  const one = async ([n, f]) => {
    const c = await b.newContext({ viewport: { width: 1000, height: 640 }, locale: "sk-SK", permissions: ["clipboard-read", "clipboard-write"] }), p = await c.newPage(), said = [];
    p.setDefaultTimeout(8000);
    p.on("pageerror", e => said.push(e.stack));
    try { await p.goto(`http://localhost:${server.address().port}/?${START[n] ?? ""}`); await p.waitForFunction(() => typeof shot !== "undefined" && shot); await f(p); assert.deepEqual(said, []); console.log("ok  ", n); }
    catch (e) { bad++; console.log("FAIL", n, "\n", e.stack.split("\n").slice(0, 8).join("\n"), said.join("\n")); }
    await c.close();
  };
  const queue = [...all];
  await Promise.all([1, 2, 3].map(async () => { while (queue.length) await one(queue.shift()); }));
  await b.close(); server.close(); fs.rmSync(dir, { recursive: true });
  console.log(all.length - bad, "of", all.length); process.exit(bad ? 1 : 0);
})();
