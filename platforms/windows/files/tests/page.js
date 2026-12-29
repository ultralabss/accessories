// The page on sample data, in Chromium: node tests/page.js   (needs playwright)
const { chromium } = require("playwright");
const assert = require("node:assert/strict"), fs = require("node:fs"), http = require("node:http"), path = require("node:path");
const ui = path.join(__dirname, "../ui"), font = path.join(__dirname, "../../settings/ui/font");
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css" };
const server = http.createServer((q, a) => {
  const n = new URL(q.url, "http://x").pathname.slice(1) || "index.html";
  try { const b = fs.readFileSync(path.join(n.endsWith(".woff2") ? font : ui, n)); a.setHeader("Content-Type", TYPES[path.extname(n)] ?? ""); a.end(b); } catch { a.statusCode = 404; a.end(); }
}).listen(0);

const U = "C:\\Users\\sample";
const names = p => p.locator(".cell .name").allTextContents();
const at = p => p.evaluate(() => tab().at);
const selected = p => p.evaluate(() => chosen().map(i => i.n));
const cell = (p, t) => p.locator(".cell", { hasText: t }).first();
const calls = (p, n) => p.evaluate(n => backend.log.filter(l => l[0] === n).map(l => l[1]), n);
const drag = async (p, a, b) => { await p.mouse.move(a.x, a.y); await p.mouse.down(); await p.mouse.move(a.x + 9, a.y + 9, { steps: 3 }); await p.mouse.move(b.x, b.y, { steps: 6 }); await p.waitForTimeout(60); };
const mid = async l => { const b = await l.boundingBox(); return { x: b.x + b.width / 2, y: b.y + b.height / 2 }; };

const tests = {
  async "sidebar leads to places, the way back works"(p) {
    for (const t of ["Stiahnuté", "Tento počítač", "Nedávne", "Aplikácie"]) { await p.locator("#nav .row", { hasText: t }).click(); await p.waitForFunction(t => document.querySelector("#where .here").textContent === t, t); }
    assert.equal(await p.locator("#nav .row", { hasText: "Zdieľané" }).isDisabled(), true);
    await p.click("#back"); await p.waitForFunction(() => view.at === "recents");
    await p.click("#forward"); await p.waitForFunction(() => view.at === "apps");
  },
  async "folders open, up selects the one left"(p) {
    await cell(p, "Riot Games").dblclick(); await cell(p, "VALORANT").dblclick(); await cell(p, "live").waitFor();
    assert.deepEqual(await p.locator("#where button").allTextContents(), ["Tento počítač", "Disk (C:)", "Riot Games", "VALORANT"]);
    await p.keyboard.press("Alt+ArrowUp"); await p.waitForFunction(() => view.at.endsWith("Riot Games") && chosen().length);
    assert.deepEqual(await selected(p), ["VALORANT"]);
    await p.locator("#where button", { hasText: "Disk" }).click(); await cell(p, "Windows").waitFor();
    assert.ok(!(await names(p)).includes("pagefile.sys"));
    await p.keyboard.press("Control+h"); await cell(p, "pagefile").waitFor();
  },
  async "rename, new folder, undo"(p) {
    await cell(p, "poznámky.txt").click(); await p.keyboard.press("F2");
    assert.equal(await p.evaluate(() => getSelection().toString()), "poznámky");
    await p.keyboard.type("nápady"); await p.keyboard.press("Enter"); await cell(p, "nápady.txt").waitFor();
    await p.waitForFunction(() => chosen()[0]?.n === "nápady.txt");
    await p.keyboard.press("F2"); await p.keyboard.type("a?"); await p.keyboard.press("Enter");
    await p.locator("#toast.on", { hasText: "nedovolí" }).waitFor(); assert.ok((await names(p)).includes("nápady.txt"));
    await p.keyboard.press("Control+Shift+N"); await p.locator(".cell input").waitFor(); await p.keyboard.type("Moje"); await p.keyboard.press("Enter"); await cell(p, "Moje").waitFor();
  },
  async "bin with a way back, and a question where there is no bin"(p) {
    await cell(p, "Rozpočet").click(); await p.keyboard.press("Delete");
    await p.locator("#toast button").click(); await cell(p, "Rozpočet").waitFor();
    await cell(p, "Rozpočet").click(); await p.keyboard.press("Shift+Delete"); await p.locator(".ask").waitFor(); await p.keyboard.press("Escape");
    assert.deepEqual((await calls(p, "work")).map(w => w.job.kind), ["trash"]);
    await p.keyboard.press("Shift+Delete"); await p.locator(".veil:not([inert]) .red").click(); await p.waitForFunction(() => !view.items.some(i => i.n === "Rozpočet.xlsx"));
  },
  async "copy, paste and names that are taken"(p) {
    await cell(p, "Fonty").click(); await p.keyboard.press("Control+c"); await p.keyboard.press("Control+v"); await cell(p, "Fonty 2").waitFor();
    await cell(p, "poznámky").click(); await p.keyboard.press("Control+c");
    await p.locator("#nav .row", { hasText: "Dokumenty" }).click(); await cell(p, "Projekty").waitFor();
    await p.keyboard.press("Control+v"); await cell(p, "poznámky").waitFor(); await p.waitForFunction(() => chosen()[0]?.n === "poznámky.txt");
    await p.keyboard.press("Control+v"); await p.locator(".ask button", { hasText: "Nechať oboje" }).click(); await cell(p, "poznámky 2").waitFor();
    await p.locator("#nav .row", { hasText: "Stiahnuté" }).click(); await cell(p, "Fonty").waitFor(); await cell(p, "poznámky").click(); await p.keyboard.press("Control+x");
    await p.locator("#nav .row", { hasText: "Dokumenty" }).click(); await cell(p, "Projekty").waitFor(); await p.keyboard.press("Control+v");
    await p.locator(".ask", { hasText: "tu už je" }).waitFor(); await p.locator(".ask button", { hasText: "Nahradiť" }).click();
    await p.waitForFunction(() => backend.log.some(l => l[0] === "work" && l[1].job.kind === "move" && l[1].job.clash === "replace"));
  },
  async "dragging into folders and to the pins"(p) {
    await drag(p, await mid(cell(p, "poznámky").locator(".name")), await mid(cell(p, "Fonty").locator(".name")));
    assert.equal(await p.locator(".cell.into .name").textContent(), "Fonty"); await p.mouse.up();
    await p.waitForFunction(() => !view.items.some(i => i.n === "poznámky.txt"));
    const row = await p.locator("#nav .row", { hasText: "Dokumenty" }).boundingBox();
    await drag(p, await mid(cell(p, "Ultra Accessories").locator(".name")), { x: row.x + 60, y: row.y + 2 });
    await p.waitForFunction(() => document.getElementById("line")); await p.mouse.up();
    await p.waitForFunction(() => prefs.pins.length === 8);
    assert.deepEqual((await p.evaluate(() => prefs.pins)).slice(2, 5), ["downloads", U + "\\Downloads\\Ultra Accessories", "documents"]);
  },
  async "pins change places and go away"(p) {
    const row = t => p.locator("#g-pinned .row", { hasText: t });
    await drag(p, await mid(row("Videá")), await mid(row("Aplikácie"))); await p.mouse.up();
    await p.waitForFunction(() => prefs.pins[0] === "videos"); assert.equal(await at(p), U + "\\Downloads");
    await p.waitForTimeout(80);
    await drag(p, await mid(row("Hudba")), { x: 700, y: 400 }); await p.mouse.up();
    await p.waitForFunction(() => !prefs.pins.includes("music"));
    await row("Fotky").click({ button: "right" }); await p.locator(".menu button", { hasText: "Odopnúť" }).click(); await p.waitForFunction(() => prefs.pins.length === 5);
  },
  async "selecting with a rectangle and the keyboard"(p) {
    await p.locator("#nav .row", { hasText: "Fotky" }).click(); await cell(p, "IMG_1001").waitFor(); await p.waitForTimeout(400);
    const a = await p.locator(".cell").nth(0).boundingBox(), b = await p.locator(".cell").nth(2).boundingBox();
    await drag(p, { x: a.x + 1, y: a.y - 3 }, { x: b.x + b.width / 2, y: b.y + 60 }); await p.mouse.up(); assert.equal((await selected(p)).length, 3);
    await p.keyboard.press("Home"); await p.keyboard.press("ArrowDown"); const cols = await p.evaluate(() => view.files.cols); assert.deepEqual(await selected(p), ["IMG_" + (1001 + cols) + ".jpg"]);
    await p.keyboard.press("Shift+End"); assert.equal((await selected(p)).length, 60 - cols);
    await p.keyboard.press("Control+a"); assert.equal((await selected(p)).length, 60);
    await p.keyboard.press("Escape"); await p.keyboard.type("img_1033"); assert.deepEqual(await selected(p), ["IMG_1033.jpg"]);
    await p.keyboard.press("Control+2"); await p.waitForFunction(() => view.files.mode === "list" && getComputedStyle(document.querySelector(".cell")).height === "32px");
  },
  async "programs are searched and removed only after yes"(p) {
    await p.locator("#nav .row", { hasText: "Aplikácie" }).click(); await cell(p, "Discord").waitFor();
    await p.fill("#q", "disc"); await p.waitForFunction(() => view.items.length === 1); await p.fill("#q", "");
    await cell(p, "Paint").click({ button: "right" }); assert.equal(await p.locator(".menu .red").isDisabled(), true); await p.keyboard.press("Escape"); await p.waitForTimeout(200);
    const remove = async () => { await cell(p, "Discord").click({ button: "right" }); await p.locator(".menu .red").click(); await p.locator(".ask").waitFor(); };
    await remove(); await p.locator(".ask button", { hasText: "Zrušiť" }).click(); assert.equal((await calls(p, "remove_program")).length, 0); await p.waitForTimeout(250);
    await remove(); await p.locator(".ask .red").click(); await p.waitForFunction(() => view.items.every(i => i.n !== "Discord"));
    assert.deepEqual(await calls(p, "remove_program"), [{ what: "key:Discord" }]);
  },
  async "search below a folder and from the start page"(p) {
    await p.locator("#nav .row", { hasText: "Domov" }).click(); await p.waitForFunction(() => view.at === "home");
    await p.keyboard.press("Control+f"); await p.keyboard.type("img_100"); await p.waitForFunction(() => view.items.length === 9 && !view.searching);
    await p.keyboard.press("Enter"); await p.waitForFunction(() => backend.log.some(l => l[0] === "open"));
    await p.fill("#q", ""); await p.locator(".quick").waitFor(); await p.waitForFunction(() => !document.querySelector(".place"));
  },
  async "tabs"(p) {
    await cell(p, "Fonty").click({ button: "middle" }); await p.waitForFunction(() => tabs.length === 2 && view?.at.endsWith("Fonty"));
    await p.locator(".tab").first().click(); await cell(p, "poznámky").waitFor(); await p.keyboard.press("Control+w"); await p.waitForFunction(() => tabs.length === 1 && view?.at.endsWith("Fonty"));
  },
  async "typed paths, files that vanish, changes from outside"(p) {
    await p.keyboard.press("Control+l"); await p.keyboard.type("C:\\Riot Games"); await p.keyboard.press("Enter"); await cell(p, "VALORANT").waitFor();
    await p.evaluate(() => backend.call("make", { dir: "C:\\Riot Games", name: "Nové", folder: true })); await cell(p, "Nové").waitFor();
    await p.evaluate(() => go("C:\\nie je")); await p.locator(".empty", { hasText: "neexistuje" }).waitFor();
  },
  async "without the blur of Windows the wallpaper is the glass"(p) {
    const has = () => p.evaluate(() => document.documentElement.hasAttribute("data-glass"));
    assert.equal(await has(), false);
    await p.goto(p.url() + "&wall"); await p.waitForFunction(() => document.documentElement.hasAttribute("data-wall")); assert.equal(await has(), true);
    const t = () => p.evaluate(() => document.querySelector("#wall canvas").style.transform);
    assert.equal(await t(), "translate(-300px, -150px)");
    await p.waitForFunction(() => tab()); await p.waitForTimeout(400); await p.evaluate(() => backend.say("moved", [500, 90])); assert.equal(await t(), "translate(-500px, -90px)");
    await p.goto(p.url() + "&win_glass=0"); await p.waitForFunction(() => typeof view !== "undefined" && view?.drawn); assert.equal(await has(), false);
  },
  async "one thing shown in its folder"(p) {
    assert.equal(await at(p), "C:\\Big"); assert.deepEqual(await selected(p), ["file 15000.txt"]); assert.ok(await cell(p, "file 15000.txt").isVisible());
  },
  async "a folder shown on its drive"(p) { assert.equal(await at(p), "C:\\"); assert.deepEqual(await selected(p), ["Windows"]); },
  async "preview"(p) {
    await cell(p, "poznámky").click(); await p.keyboard.press("Space"); await p.locator(".peek pre", { hasText: "chlieb" }).waitFor(); await p.keyboard.press("Space"); await p.waitForFunction(() => !document.querySelector(".peek"));
  },
  async "a column pulled wider scrolls sideways"(p) {
    const b = await p.locator(".edge").boundingBox(), f = () => p.evaluate(() => view.files.box.scrollWidth - view.files.box.clientWidth);
    assert.equal(await f(), 0);
    await p.mouse.move(b.x + 4, b.y + 9); await p.mouse.down(); await p.mouse.move(b.x + 304, b.y + 9, { steps: 4 }); await p.mouse.up(); assert.equal(await f(), 300);
    assert.deepEqual(await p.evaluate(() => prefs.views), {});
  },
  async "20 000 files stay quick"(p) {
    const ms = await p.evaluate(async () => { const t = performance.now(); await go("C:\\Big"); return performance.now() - t; });
    await cell(p, "file 0.txt").waitFor(); await p.evaluate(() => { view.files.box.scrollTop = 1e9; }); await cell(p, "file 19999.txt").waitFor();
    const n = await p.locator(".cell").count(); assert.ok(n < 80, `${n} elements`); assert.ok(ms < 1500, `${ms} ms`);
  },
};
const START = { "one thing shown in its folder": `select:C:\\Big\\file 15000.TXT`, "a folder shown on its drive": "select:C:\\Windows\\", "folders open, up selects the one left": "C:\\" };
(async () => {
  const b = await chromium.launch();
  let bad = 0;
  await Promise.all(Object.entries(tests).map(async ([name, f]) => {
    const c = await b.newContext({ viewport: { width: 1080, height: 680 }, locale: "sk-SK", colorScheme: "dark" }), p = await c.newPage(), errors = [];
    p.setDefaultTimeout(8000);
    p.on("pageerror", e => errors.push(e.stack));
    try {
      await p.goto(`http://localhost:${server.address().port}/?at=${encodeURIComponent(START[name] ?? "downloads")}`);
      await p.waitForFunction(() => typeof view !== "undefined" && view?.drawn);
      await p.waitForTimeout(400);
      await f(p);
      assert.deepEqual(errors, []);
      console.log("ok  ", name);
    } catch (e) { bad++; console.log("FAIL", name, "\n", String(e.stack).split("\n").slice(0, 9).join("\n"), errors.join("\n")); }
    await c.close();
  }));
  await b.close();
  server.close();
  process.exit(bad ? 1 : 0);
})();
