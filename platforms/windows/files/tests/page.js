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
  async "the colours of the glass are always the same"(p) {
    const look = () => p.evaluate(() => { const r = document.documentElement, w = getComputedStyle(document.getElementById("wall")); return { glass: r.hasAttribute("data-glass"), shown: w.display, light: w.backgroundImage, window: getComputedStyle(r).getPropertyValue("--window"), clip: w.clipPath }; });
    const at = async q => { await p.goto(url + q); await p.waitForFunction(() => typeof view !== "undefined" && view?.drawn); return look(); }, url = p.url();
    const plain = await look(), { clip, ...clear } = await at("&glass&win_glass=0"); assert.deepEqual(clear, { glass: true, shown: "block", light: plain.light, window: plain.window }); assert.equal(plain.clip, "none"); assert.match(clip, /inset/); assert.equal((await calls(p, "look")).at(-1).dark, true);
    assert.equal((await at("&win_glass=0")).glass, false);
  },
  async "one thing shown in its folder"(p) {
    assert.equal(await at(p), "C:\\Big"); assert.deepEqual(await selected(p), ["file 15000.txt"]); assert.ok(await cell(p, "file 15000.txt").isVisible());
  },
  async "a folder shown on its drive"(p) { assert.equal(await at(p), "C:\\"); assert.deepEqual(await selected(p), ["Windows"]); },
  async "icons stay where they are put, in the grid or anywhere"(p) {
    await p.keyboard.press("Control+1"); await p.waitForTimeout(500);
    const spot = t => p.evaluate(t => { const f = view.files; return f.grid[f.items.findIndex(i => i.n === t)]; }, t), pic = t => mid(cell(p, t).locator(".hug"));
    assert.equal(await p.evaluate(() => view.files.free), "snap");
    const was = await spot("Rozpočet.xlsx"), a = await pic("poznámky"), size = await p.evaluate(() => [view.files.cw, view.files.ch]);
    // Into the gap between two cells of an empty row: it takes the nearer one, the others stay.
    const first = await spot("poznámky.txt"), to = { x: a.x + size[0] * (1.4 - 0), y: a.y + size[1] * (4 - first[1]) };
    await drag(p, a, to); assert.equal(await p.locator("#ghosts .ghost").count(), 1); assert.equal(await p.locator("#stage.into").count(), 0); await p.mouse.up();
    await p.waitForFunction(() => places.get(viewKey(tab().at))["poznámky.txt"]); assert.deepEqual(await spot("poznámky.txt"), [first[0] + 1, 4]); assert.deepEqual(await spot("Rozpočet.xlsx"), was);
    await p.waitForFunction(() => !document.querySelector("#ghosts, [data-drag]"));
    // On a taken cell, beside its picture: the nearest free one.
    const b = await cell(p, "Rozpočet").boundingBox(); await p.waitForTimeout(400);
    await drag(p, await pic("poznámky"), { x: b.x + 3, y: b.y + 40 }); await p.mouse.up(); await p.waitForTimeout(450);
    assert.notDeepEqual(await spot("poznámky.txt"), await spot("Rozpočet.xlsx")); assert.deepEqual(await spot("Rozpočet.xlsx"), was);
    // None: exactly there, and the canvas reaches it.
    const pick = async t => { await p.click("#sort"); await p.locator(".menu button", { hasText: t }).first().click(); await p.waitForTimeout(400); };
    await pick("Žiadne"); const c = await pic("poznámky"), from = await spot("poznámky.txt");
    await drag(p, c, { x: c.x + 77, y: c.y + 31 }); await p.mouse.up(); await p.waitForTimeout(450);
    const d = await pic("poznámky"); assert.ok(Math.abs(d.x - c.x - 77) < 1 && Math.abs(d.y - c.y - 31) < 1, JSON.stringify([c, d])); assert.ok((await spot("poznámky.txt"))[0] % 1);
    const edge = await p.locator(".files").boundingBox(); await drag(p, d, { x: edge.x + edge.width - 4, y: d.y }); await p.waitForTimeout(700); await p.mouse.up(); await p.waitForTimeout(450);
    const wide = await p.evaluate(() => [view.files.box.scrollWidth, view.files.box.clientWidth, view.files.box.scrollLeft]); assert.ok(wide[0] > wide[1] + 100 && wide[2] > 100, wide.join());
    // Escape: nothing happens.
    const e = await spot("poznámky.txt"); await drag(p, await pic("poznámky"), { x: 600, y: 300 }); await p.keyboard.press("Escape"); await p.mouse.up(); await p.waitForTimeout(400); assert.deepEqual(await spot("poznámky.txt"), e); assert.equal(await p.locator("#ghosts").count(), 0);
    // An order, and the way back to the free places; then tidy.
    await pick("Názov"); assert.equal(await p.evaluate(() => view.files.free), null); await pick("Žiadne"); assert.deepEqual(await spot("poznámky.txt"), e);
    await pick("Zarovnať"); assert.ok((await p.evaluate(() => view.files.grid)).every(g => g.every(Number.isInteger)));
    await pick("Upratať"); assert.equal(await p.evaluate(() => view.files.loose), false); await p.locator("#toast button").click(); assert.equal(await p.evaluate(() => view.files.loose), true);
    // A new name keeps the place.
    const g = await spot("poznámky.txt"); await p.evaluate(() => selectPaths([view.items.find(i => i.n === "poznámky.txt").p])); await p.keyboard.press("F2"); await p.keyboard.type("nové"); await p.keyboard.press("Enter"); await p.waitForFunction(() => view.items.some(i => i.n === "nové.txt")); assert.deepEqual(await spot("nové.txt"), g);
  },
  async "several icons keep their shape, a folder opens under resting files"(p) {
    await p.keyboard.press("Control+1"); await p.waitForTimeout(500);
    const pic = t => mid(cell(p, t).locator(".hug")), spot = t => p.evaluate(t => { const f = view.files; return f.grid[f.items.findIndex(i => i.n === t)]; }, t);
    await p.mouse.click(...Object.values(await pic("poznámky"))); await p.keyboard.down("Control"); await p.mouse.click(...Object.values(await pic("song"))); await p.keyboard.up("Control");
    const [a, b] = [await spot("poznámky.txt"), await spot("song demo v3.mp3")], h = await p.evaluate(() => view.files.ch), m = await pic("poznámky");
    await drag(p, m, { x: m.x, y: m.y + h * 2 }); assert.equal(await p.locator("#ghosts > b").textContent(), "2"); await p.mouse.up(); await p.waitForTimeout(450);
    const [c, d] = [await spot("poznámky.txt"), await spot("song demo v3.mp3")]; assert.deepEqual([d[0] - c[0], d[1] - c[1]], [b[0] - a[0], b[1] - a[1]]); assert.equal(c[1], a[1] + 2);
    await p.evaluate(at => { prefs.views[at] = { mode: "icons", by: "name", down: false }; }, (U + "\\Downloads\\Fonty").toLowerCase());
    await p.mouse.click(900, 600); await drag(p, await pic("Rozpočet"), await pic("Fonty")); await p.waitForFunction(() => tab().at.endsWith("Fonty"), null, { timeout: 3000 });
    await p.waitForTimeout(400); await p.mouse.move(700, 330, { steps: 3 }); await p.mouse.up(); await cell(p, "Rozpočet").waitFor(); await p.waitForTimeout(400);
    const e = await pic("Rozpočet"); assert.ok(Math.abs(e.x - 700) < 70 && Math.abs(e.y - 330) < 80, JSON.stringify(e));
  },
  async "the mark of an icon, whole names, the raw path"(p) {
    await p.keyboard.press("Control+1"); await p.waitForTimeout(500);
    for (const t of ["Fonty", "Logo", "Rozpočet"]) {
      await cell(p, t).locator(".hug").click(); await p.waitForTimeout(300);
      const [pic, name] = [await cell(p, t).locator(".hug > *").boundingBox(), await cell(p, t).locator(".name").boundingBox()];
      assert.ok(Math.abs(name.y - (pic.y + pic.height + 6) - 1) < .6, t + " " + JSON.stringify([pic, name]));
    }
    const long = cell(p, "Veľmi dlhý"), h = async () => (await long.locator(".name").boundingBox()).height, was = await h();
    await long.locator(".name").hover(); await p.waitForTimeout(1500); assert.equal(await p.locator("#tip.on").count(), 0); await p.waitForTimeout(700); assert.match(await p.locator("#tip.on").textContent(), /^Veľmi dlhý.*\.docx$/);
    await long.locator(".name").click(); await p.waitForTimeout(400); assert.ok(await h() > was * 1.8); assert.equal(await p.locator("#tip.on").count(), 0);
    await cell(p, "Fonty").locator(".hug").click(); await p.waitForTimeout(400); assert.equal(await h(), was);
    await p.locator("#where .here").click({ button: "right" }); await p.locator(".menu button", { hasText: "Vypísať surovú cestu" }).click(); await p.waitForTimeout(300);
    assert.equal(await p.locator("#where input").inputValue(), U + "\\Downloads"); await p.keyboard.type("C:/Riot Games"); await p.keyboard.press("Enter"); await p.waitForFunction(() => tab().at === "C:\\Riot Games");
  },
  async "a double click on the path types it"(p) {
    await p.evaluate(() => go("C:\\Riot Games\\VALORANT")); const box = p.locator("#where input"), way = p.locator("#where button");
    await way.nth(1).dblclick(); await box.waitFor(); assert.equal(await box.inputValue(), "C:\\Riot Games\\VALORANT"); await p.waitForTimeout(400); assert.equal(await at(p), "C:\\Riot Games\\VALORANT"); await p.keyboard.press("Escape");
    await way.nth(3).dblclick(); await box.waitFor(); await p.keyboard.press("Escape");
    // Slow: the folder has opened already, and the way is taken back.
    const m = await mid(way.nth(1)), past = await p.evaluate(() => tab().past.length); await p.mouse.click(m.x, m.y); await p.waitForTimeout(290); await p.mouse.click(m.x, m.y, { clickCount: 2 }); await box.waitFor(); assert.equal(await box.inputValue(), "C:\\Riot Games\\VALORANT"); assert.equal(await p.evaluate(() => tab().past.length), past);
    await p.keyboard.press("Escape"); const w = await p.locator("#where").boundingBox(); await p.mouse.dblclick(w.x + w.width - 20, w.y + 15); await box.waitFor(); assert.equal(await p.evaluate(() => getSelection().toString()), "C:\\Riot Games\\VALORANT"); await p.keyboard.press("Escape");
    await way.nth(2).click(); await p.waitForFunction(() => view.at === "C:\\Riot Games");
  },
  async "folders side by side in columns"(p) {
    const cols = () => p.evaluate(() => view.columns?.map(c => c.at.split("\\").at(-1))), more = p.locator("#views button").nth(2), wide = () => p.evaluate(() => document.getElementById("views").offsetWidth);
    const col = i => p.locator(".column:not([inert])").nth(i), row = (i, t) => col(i).locator(".cell", { hasText: t }).first(), upto = n => p.waitForFunction(n => view.columns?.length === n && !view.leaving, n);
    await p.keyboard.press("Control+1"); await p.waitForTimeout(500); const narrow = await wide(); await p.keyboard.press("Control+2"); await p.waitForTimeout(500); assert.ok(await wide() > narrow + 30);
    await more.click(); await upto(1); await p.waitForTimeout(400);
    await row(0, "Ultra Accessories").click(); await upto(2); await row(1, "v21").click(); await upto(3); assert.deepEqual(await cols(), ["Downloads", "Ultra Accessories", "v21"]);
    assert.deepEqual(await p.locator("#where button").allTextContents().then(l => l.slice(-3)), ["Stiahnuté", "Ultra Accessories", "v21"]);
    // A sibling takes its place and is no step in the way back.
    await row(1, "v20").click(); await p.waitForFunction(() => view.columns[2]?.at.endsWith("v20")); await p.click("#back"); await p.waitForFunction(() => !tab().open && tab().at.endsWith("Ultra Accessories")); await p.waitForTimeout(400);
    // One file shows itself; what was open closes.
    await row(0, "poznámky").click(); await p.locator(".pane strong", { hasText: "poznámky" }).waitFor(); assert.deepEqual(await cols(), ["Downloads"]);
    await p.locator("#q").fill("fonty"); await p.waitForFunction(() => view.found && !view.columns); await p.locator("#q").fill(""); await upto(1); await p.waitForTimeout(400);
    // Keys lead in and out.
    await row(0, "Ultra Accessories").click(); await upto(2); await p.keyboard.press("ArrowRight"); await p.waitForFunction(() => view.col === 1 && chosen().length === 1); await p.keyboard.press("ArrowLeft"); await p.waitForFunction(() => view.col === 0 && chosen()[0].n === "Ultra Accessories");
    // A new folder comes where one is, and dragging goes from column to column.
    await p.keyboard.press("Control+Shift+N"); await p.locator(".column input, .cell input").first().waitFor(); await p.keyboard.type("Nový"); await p.keyboard.press("Enter"); await p.waitForFunction(() => view.columns[1]?.all.some(i => i.n === "Nový")); await p.waitForTimeout(500);
    await drag(p, await mid(row(0, "song demo").locator(".hug, .name").first()), await mid(row(1, "Nový"))); await p.mouse.up(); await p.waitForFunction(() => backend.log.some(l => l[0] === "move" || JSON.stringify(l).includes("song demo"))); await p.waitForTimeout(600);
    assert.equal(await row(0, "song demo").count(), 0);
    await p.keyboard.press("Control+2"); await p.waitForFunction(() => view && !view.columns && view.files); assert.equal(await p.evaluate(() => Object.values(prefs.views).some(v => v.mode === "columns")), false);
  },
  async "many columns scroll sideways"(p) {
    await p.evaluate(() => go("C:\\")); await p.keyboard.press("Control+3"); await p.waitForFunction(() => view.columns); await p.evaluate(() => { view.columns.forEach((c, i) => width(c, 420)); widths.push(420, 420, 420, 420); });
    const row = (i, t) => p.locator(".column:not([inert])").nth(i).locator(".cell", { hasText: t }).first();
    await row(0, "Riot Games").click(); await row(1, "VALORANT").click(); await row(2, "live").click(); await p.waitForFunction(() => view.columns.length === 4 && view.el.scrollLeft > 100 && view.el.scrollLeft > view.el.scrollWidth - view.el.clientWidth - 2);
    await p.waitForTimeout(500); await p.mouse.move(600, 400); await p.mouse.wheel(-2000, 0); await p.waitForTimeout(400); assert.equal(await p.evaluate(() => view.el.scrollLeft), 0);
  },
  async "files are sent with uDrop"(p) {
    await cell(p, "Fonty").click(); await cell(p, "poznámky").click({ modifiers: ["Control"] }); await cell(p, "poznámky").click({ button: "right" }); await p.locator(".menu button", { hasText: "Poslať cez uDrop" }).click();
    await p.waitForFunction(() => backend.log.some(l => l[0] === "send")); assert.deepEqual((await calls(p, "send"))[0].paths.sort(), [U + "\\Downloads\\Fonty", U + "\\Downloads\\poznámky.txt"]);
  },
  async "who holds a drive or a file"(p) {
    const line = t => p.locator(".ask .line", { hasText: t }), eject = () => p.locator('.row[data-drive="E:\\\\"] .eject').click();
    await eject(); await line("Spotify").waitFor(); assert.equal((await calls(p, "eject")).length, 0);
    // Word stays when asked and has to be ended; when all is closed the drive goes by itself.
    await line("Spotify").locator("button").click(); await line("Spotify").waitFor({ state: "detached" });
    await line("Word").locator("button", { hasText: "Zavrieť" }).click(); await line("Word").locator("button", { hasText: "Ukončiť" }).click();
    await p.waitForFunction(() => backend.log.some(l => l[0] === "eject")); assert.equal(await p.locator(".veil:not([inert])").count(), 0);
    assert.deepEqual((await calls(p, "close_program")).map(c => c.force), [false, false, true]);
    await cell(p, "Fonty").click({ button: "right" }); await p.locator(".menu button", { hasText: "Kto to používa?" }).click(); await p.locator("#toast.on", { hasText: "Fonty nikto nepoužíva" }).waitFor();
  },
  async "the bin: overview, files, back and away"(p) {
    const q = (s, o) => p.locator(s, o), kpi = i => q(".kpi").nth(i).locator("strong").textContent(), bin = () => p.evaluate(() => view.all.length), press = t => q(".binbar button", { hasText: t }).click();
    await q("#nav .row", { hasText: "Kôš" }).click(); await q(".binhead").waitFor(); await p.waitForTimeout(400);
    assert.deepEqual([await kpi(0), await kpi(1), await kpi(3)], ["8,5 GB", "15", "3,2 GB"]); assert.match(await q(".kpi small").first().textContent(), /^0,9 % z disku C:$/);
    assert.deepEqual((await names(p)).slice(0, 2), ["7.Days.to.Die.v1.1.torrent", "13. maturitná téma.docx"]);
    // A part of the chart shows only its files.
    await q(".keys button", { hasText: "Archívy" }).click(); assert.deepEqual(await p.evaluate(() => view.items.map(i => i.n)), ["500hunters.zip", "zaloha.7z"]); await q(".keys button", { hasText: "Archívy" }).click(); assert.equal(await p.evaluate(() => view.items.length), 15);
    await p.locator("#q").fill("IMG"); await p.waitForFunction(() => view.items.length === 2); await p.locator("#q").fill(""); await p.waitForFunction(() => view.items.length === 15);
    // Nothing in the bin is opened, cut, renamed or dragged from it.
    await cell(p, "ACLib").dblclick(); await q(".veil.look").waitFor(); await p.keyboard.press("Escape"); await p.keyboard.press("Control+x"); await p.keyboard.press("F2"); assert.equal(await q(".cell input").count(), 0);
    await drag(p, await mid(cell(p, "ACLib").locator(".name")), { x: 100, y: 300 }); assert.equal(await p.evaluate(() => !!carry), false); await p.mouse.up();
    assert.equal(await at(p), "bin"); for (const n of ["open", "clip_set", "drag", "work"]) assert.equal((await calls(p, n)).length, 0, n);
    await cell(p, "500hunters").click(); await press("Obnoviť (1)"); await q("#toast.on", { hasText: "Obnovené: 500hunters.zip" }).waitFor(); await p.waitForFunction(() => view.all.length === 14);
    await q("#toast button").click(); await p.waitForFunction(() => chosen()[0]?.n === "500hunters.zip" && tab().at.endsWith("Downloads")); await p.click("#back"); await p.waitForFunction(() => view.at === "bin");
    await cell(p, "13. maturitná").click(); await p.keyboard.press("Delete"); await q(".ask", { hasText: "nebude dať vrátiť" }).waitFor(); await p.keyboard.press("Escape"); await p.waitForTimeout(250); assert.equal(await bin(), 14);
    await p.keyboard.press("Delete"); await q(".veil:not([inert]) .red").click(); await p.waitForFunction(() => view.all.length === 13); assert.equal((await calls(p, "bin_delete")).length, 1);
    await p.evaluate(() => none()); await press("Obnoviť všetko"); await q(".veil:not([inert]) .ask", { hasText: "Obnoviť všetko z koša" }).waitFor(); await p.keyboard.press("Escape"); await p.waitForTimeout(250); await press("Vysypať"); await q(".bin .empty").waitFor(); assert.equal(await kpi(1), "0"); assert.equal(await q(".charts").isVisible(), false);
  },
  async "files dropped on the bin in the sidebar go there"(p) {
    const row = p.locator("#nav .row", { hasText: "Kôš" }); await row.scrollIntoViewIfNeeded();
    await drag(p, await mid(cell(p, "poznámky").locator(".name")), await mid(row)); assert.equal(await p.locator(".row.into").count(), 1); await p.waitForTimeout(1300); assert.notEqual(await at(p), "bin"); await p.mouse.up();
    await p.waitForFunction(() => !view.items.some(i => i.n === "poznámky.txt")); assert.deepEqual((await calls(p, "work")).map(w => w.job.kind), ["trash"]);
  },
  async "a held file goes when it is free"(p) {
    await p.goto(p.url() + "&held=1"); await p.waitForFunction(() => typeof view !== "undefined" && view?.drawn); await p.waitForTimeout(400);
    await cell(p, "Zmluva").click(); await p.keyboard.press("Delete"); await p.locator(".ask .line", { hasText: "Word" }).waitFor(); await p.keyboard.press("Escape"); await p.waitForTimeout(300); assert.equal(await cell(p, "Zmluva").count(), 1);
    await p.keyboard.press("Delete"); await p.locator(".ask .line button").nth(1).click(); await p.locator(".ask .line button", { hasText: "Zavrieť" }).click(); await p.locator(".ask .line button", { hasText: "Ukončiť" }).click();
    await p.waitForFunction(() => !view.items.some(i => i.n.startsWith("Zmluva")));
  },
  async "pressed three times it is asked once"(p) {
    await p.goto(p.url() + "&held=1"); await p.waitForFunction(() => typeof view !== "undefined" && view?.drawn); await p.waitForTimeout(400);
    await cell(p, "Zmluva").click(); await cell(p, "poznámky").click({ modifiers: ["Control"] });
    await p.evaluate(() => { const l = chosen(); trash(l); trash(l); trash(l.slice(0, 1)); }); await p.keyboard.press("Delete"); await p.keyboard.press("Delete");
    await p.locator(".ask .line", { hasText: "Word" }).waitFor(); await p.waitForTimeout(400);
    assert.equal(await p.locator(".ask").count(), 1); assert.equal((await calls(p, "work")).length, 1); assert.equal(await p.locator(".ask strong").first().textContent(), "2 položky sa práve používajú");
    // Once it is answered the same can be done again.
    await p.keyboard.press("Escape"); await p.locator(".ask").waitFor({ state: "detached" }); await p.keyboard.press("Delete"); await p.locator(".ask .line", { hasText: "Word" }).waitFor(); assert.equal((await calls(p, "work")).length, 2);
  },
  async "what a removed program left goes to the bin"(p) {
    await p.evaluate(() => go("apps")); await cell(p, "Discord").click({ button: "right" }); await p.locator(".menu button", { hasText: "Odinštalovať" }).click(); await p.locator(".ask .red").click();
    const rows = p.locator(".ask .line"); await rows.first().waitFor(); assert.equal(await rows.count(), 2); const sum = await p.locator(".sum").textContent();
    await rows.nth(1).click(); assert.equal(await rows.nth(1).getAttribute("aria-checked"), "false"); assert.notEqual(await p.locator(".sum").textContent(), sum);
    await p.locator(".ask .main").click(); await p.waitForFunction(() => backend.log.some(l => l[0] === "work")); assert.deepEqual((await calls(p, "work"))[0].job.paths, [U + "\\AppData\\Roaming\\discord"]); assert.equal((await calls(p, "work"))[0].job.kind, "trash");
    // Nothing to ask about the others
    await p.waitForTimeout(400); await cell(p, "Figma").click({ button: "right" }); await p.locator(".menu button", { hasText: "Odinštalovať" }).click(); await p.locator(".ask .red").click(); await cell(p, "Figma").waitFor({ state: "detached" }); await p.waitForTimeout(300); assert.equal((await calls(p, "leftovers")).length, 1);
  },
  async "new versions of programs"(p) {
    const badge = p.locator('.row[data-at="apps"] .count'); assert.equal(await badge.textContent(), "5");
    await p.locator('.row[data-at="apps"]').click(); await p.locator(".news strong", { hasText: "5 appiek má novú verziu" }).waitFor();
    await p.locator(".newshead .round").click(); await p.locator(".news .line", { hasText: "7-Zip" }).locator("button").click(); await p.waitForFunction(() => news.list.length === 4 && !news.now); assert.equal(await badge.textContent(), "4");
    await p.locator(".newshead .gbtn").click(); await p.locator(".ask .main").click(); await p.waitForFunction(() => news.list.length === 1 && !news.now);
    assert.deepEqual((await calls(p, "update_program")).map(c => c.id), ["7zip.7zip", "Discord.Discord", "Valve.Steam", "Microsoft.VisualStudioCode", "Opera.OperaGX"]); assert.match(await p.locator(".news .line", { hasText: "Steam" }).textContent(), /najprv ju zavri/);
    // It is still there after another look at the page
    await p.keyboard.press("F5"); await p.waitForTimeout(300); assert.equal(await p.locator(".news").count(), 1);
  },
  async "the map of a drive"(p) {
    const tile = t => p.locator(".tiles > .tilebox", { has: p.locator("strong", { hasText: new RegExp("^" + t.replace(/[().]/g, "\\$&") + "$") }) });
    await p.evaluate(() => go("pc")); await p.locator('.drive[data-drive="C:\\\\"] .mapit').click(); await tile("Users").waitFor(); await p.waitForFunction(() => view.level?.done); await p.waitForTimeout(600);
    // Tiles fill the place, do not overlap, and are as large as their folders.
    const r = await p.evaluate(() => { const b = view.box, l = [...b.children].map(e => [e.offsetLeft, e.offsetTop, e.offsetWidth, e.offsetHeight, e.it.s]); return { W: b.clientWidth, H: b.clientHeight, l }; });
    const area = r.l.reduce((n, t) => n + (t[2] + 4) * (t[3] + 4), 0); assert.ok(Math.abs(area / (r.W * r.H) - 1) < .03, area / (r.W * r.H));
    for (const a of r.l) for (const c of r.l) if (a !== c) assert.ok(a[0] + a[2] <= c[0] + 1 || c[0] + c[2] <= a[0] + 1 || a[1] + a[3] <= c[1] + 1 || c[1] + c[3] <= a[1] + 1);
    await tile("Users").click({ position: { x: 20, y: 12 } }); await tile("sample").waitFor(); await p.waitForTimeout(700); assert.equal(await p.locator(".layer").count(), 0); assert.equal(await p.locator(".tiles > .tilebox").count(), 3);
    assert.deepEqual(await p.locator("#where button").allTextContents(), ["Tento počítač", "Mapa disku C:", "Users"]);
    // Quickly in and back out: nothing of the old stays.
    await tile("sample").click({ position: { x: 20, y: 12 } }); await p.waitForTimeout(150); await p.click("#back"); await p.waitForTimeout(100); await p.click("#back"); await p.waitForTimeout(900); assert.equal(await at(p), "map:C:\\"); assert.equal(await p.locator(".layer").count(), 0); assert.equal(await p.locator(".tiles > .tilebox").count(), 10);
    await tile("Riot Games").click({ button: "right", position: { x: 20, y: 12 } }); await p.locator(".menu button", { hasText: "Presunúť do koša" }).click(); await tile("Riot Games").waitFor({ state: "detached" });
    await tile("Users").click({ button: "right", position: { x: 20, y: 12 } }); await p.locator(".menu button", { hasText: /^Otvoriť$/ }).click(); await p.waitForFunction(() => view.at === "C:\\Users" && view.files);
  },
  async "one mark glides in the sidebar"(p) {
    // Slow at first, then quick, a little too far and back, all within .4 s.
    const go = (sel) => p.evaluate(async sel => { const m = document.getElementById("mark"), l = [], t = performance.now(); document.querySelector(sel).click(); const a = m.getAnimations(), T = Math.max(...a.map(x => x.effect.getComputedTiming().endTime)); a.forEach(x => x.pause()); for (let i = 0; i <= 40; i++) { a.forEach(x => { x.currentTime = Math.min(T * i / 40, T - .01); }); l.push(parseFloat(getComputedStyle(m).translate.split(" ")[1])); } a.forEach(x => x.finish()); return { T, l }; }, sel);
    for (const [sel, way] of [['#nav .row[data-at="home"]', -1], ['#nav .row[data-at="pc"]', 1]]) {
      const { T, l } = await go(sel), far = Math.abs(l.at(-1) - l[0]), way_ = l.map(y => (y - l[0]) * way), over = Math.max(...way_) - far;
      assert.ok(T <= 400 && far > 60, `${T} ${far}`); assert.ok(way_[4] < far * .08, "slow at first"); assert.ok(way_[20] > far * .6, "then quick"); assert.ok(over > .8 && over <= 3.1, `${over} too far`); await p.waitForTimeout(500);
    }
  },
  async "sections open and close by their height"(p) {
    const tall = () => p.evaluate(() => document.querySelector("#g-pinned").offsetHeight), full = await tall();
    const play = () => p.evaluate(async () => { const g = document.querySelector("#g-pinned"), l = [], end = performance.now() + 600; g.previousElementSibling.click();
      // The program tells every window that the preferences have changed; this one must not be drawn anew.
      backend.say("prefs"); while (performance.now() < end) { await new Promise(requestAnimationFrame); l.push(document.querySelector("#g-pinned").offsetHeight); } return { l, same: g.isConnected }; });
    for (const end of [0, full]) { const { l, same } = await play(); assert.ok(same); assert.equal(l.at(-1), end); assert.ok(l.filter(h => h > 4 && h < full - 4).length > 2, l.join()); }
  },
  async "preview"(p) {
    await cell(p, "poznámky").click(); await p.keyboard.press("Space"); await p.locator(".peek pre", { hasText: "chlieb" }).waitFor(); await p.keyboard.press("Space"); await p.waitForFunction(() => !document.querySelector(".peek"));
  },
  async "a column pulled wider scrolls sideways"(p) {
    const b = await p.locator(".edge").boundingBox(), f = () => p.evaluate(() => view.files.box.scrollWidth - view.files.box.clientWidth);
    assert.equal(await f(), 0);
    await p.mouse.move(b.x + 4, b.y + 9); await p.mouse.down(); await p.mouse.move(b.x + 304, b.y + 9, { steps: 4 }); await p.mouse.up(); assert.equal(await f(), 300);
    assert.deepEqual(await p.evaluate(() => prefs.views), {});
  },
  async "the whole field of a heading sorts"(p) {
    await p.locator("#views button").nth(1).click(); await p.locator(".heads:not([hidden])").waitFor(); await p.waitForTimeout(400);
    const how = () => p.evaluate(() => [look(view.at).by, look(view.at).down].join()), at = async (i, f, y) => { const b = await p.locator(".heads button").nth(i).boundingBox(); await p.mouse.move(b.x + b.width * f, b.y + y); };
    await at(3, .1, 28); await p.mouse.down(); await p.evaluate(() => refresh()); await p.waitForTimeout(80); await p.mouse.up(); assert.equal(await how(), "size,true");
    await at(2, .9, 2); await p.mouse.down(); await p.mouse.up(); assert.equal(await how(), "kind,false"); await p.mouse.down(); await p.mouse.up(); assert.equal(await how(), "kind,true");
    await p.locator(".heads button").nth(1).focus(); await p.keyboard.press("Enter"); assert.equal(await how(), "modified,true");
    // Down on one and up on another is no click.
    await at(0, .7, 15); await p.mouse.down(); await at(2, .5, 15); await p.mouse.up(); assert.equal(await how(), "modified,true");
  },
  async "light answers a press where it was"(p) {
    for (const s of ["#sort", "#find", "#views button"]) {
      const b = await p.locator(s).first().boundingBox(); await p.mouse.move(b.x + 9, b.y + 12); await p.mouse.down();
      assert.deepEqual(await p.evaluate(s => { const l = document.querySelectorAll(s + " .press"); return [l.length, l[0]?.style.getPropertyValue("--y")]; }, s), [1, "12px"]);
      await p.mouse.up(); await p.waitForFunction(() => !document.querySelector(".press")); await p.keyboard.press("Escape");
    }
    await p.emulateMedia({ reducedMotion: "reduce" }); await p.mouse.down(); assert.equal(await p.locator(".press").count(), 0); await p.mouse.up();
  },
  async "a column opens at once, the row runs along"(p) {
    await p.evaluate(() => go("C:\\")); await p.locator("#views button").nth(2).click(); await p.waitForFunction(() => view.columns); await p.waitForTimeout(400); await p.evaluate(() => widths.push(420, 420, 420, 420));
    const row = (i, t) => p.locator(".column:not([inert])").nth(i).locator(".cell", { hasText: t }).first(), wide = () => p.evaluate(() => view.el.lastElementChild.offsetWidth);
    await row(0, "Riot Games").click(); await p.waitForTimeout(450); const spot = await mid(row(1, "VALORANT"));
    await p.evaluate(() => { window.seen = []; const f = () => { if (view.columns?.length === 3) seen.push([view.el.lastElementChild.offsetWidth, view.el.scrollWidth - view.el.clientWidth - view.el.scrollLeft]); if (seen.length < 40) requestAnimationFrame(f); }; f(); });
    await p.mouse.click(spot.x, spot.y); await p.waitForFunction(() => seen.length === 40);
    const seen = await p.evaluate(() => window.seen); assert.ok(seen.some(([w]) => w > 20 && w < 400), "it opens out"); assert.ok(seen.every(([, r]) => r < 3), "its edge stays in view: " + Math.max(...seen.map(s => s[1]))); assert.equal(await wide(), 420);
    // The second click of a double click means what the first one did, wherever the row is by then.
    const live = await mid(row(2, "live")); await p.evaluate(() => { window.gone = []; const g = go; go = (...a) => (gone.push(a[0]), g(...a)); });
    await p.mouse.click(live.x, live.y); await p.waitForTimeout(190); await p.mouse.down({ clickCount: 2 }); await p.mouse.up({ clickCount: 2 });
    assert.deepEqual(await p.evaluate(() => gone.map(a => a.split("\\").at(-1))), ["live"]);
  },
  async "a slow folder opens empty and fills"(p) {
    await p.goto(p.url() + "&slow=700"); await p.waitForFunction(() => typeof view !== "undefined" && view?.drawn); await p.locator("#views button").nth(2).click(); await p.waitForFunction(() => view.columns); await p.waitForTimeout(400);
    await cell(p, "Ultra Accessories").click(); await p.waitForTimeout(250); assert.deepEqual(await p.evaluate(() => [view.columns.length, !!view.columns[1]?.el.querySelector(".wait")]), [2, true]);
    await cell(p, "v21").waitFor(); assert.equal(await p.locator(".wait").count(), 0); assert.equal(await p.evaluate(() => view.columns.length), 2);
  },
  async "an archive opens, and only what is ticked comes out"(p) {
    await cell(p, "fotky-vianoce").dblclick(); const box = p.locator(".inside"), row = t => p.locator(".inrow", { hasText: t }).first();
    assert.match(await box.locator("footer small").textContent(), /^53 .* · \d+ MB$/);
    await row("Vianoce 2026").locator(".inname").click(); await row("recepty").waitFor(); assert.equal(await p.locator(".inrow").count() < 40, true);
    await p.locator(".inlist").evaluate(e => { e.scrollTop = 1e5; }); await row("IMG_2448").waitFor(); await p.locator(".inlist").evaluate(e => { e.scrollTop = 0; });
    await row("recepty").locator(".ticker").click(); await row("IMG_2401").locator(".inname").click();
    assert.equal(await p.locator(".tickall").getAttribute("aria-checked"), "mixed"); await p.waitForTimeout(300);
    await box.locator("button", { hasText: "Rozbaliť vybrané" }).click(); await cell(p, "recepty").waitFor();
    assert.deepEqual((await calls(p, "archive_unpack")).map(a => [a.to, a.only]), [[U + "\\Downloads", ["Vianoce 2026/recepty", "Vianoce 2026/IMG_2401.jpg"]]]);
    assert.deepEqual((await selected(p)).sort(), ["IMG_2401.jpg", "recepty"]);
    await p.locator("#toast button").click(); await p.waitForFunction(() => !view.items.some(i => i.n === "recepty"));
    await cell(p, "fotky-vianoce").dblclick(); await row("Vianoce").waitFor(); await row("Vianoce").locator(".inname").click(); await row("recepty").waitFor();
    await p.keyboard.press("Backspace"); await row("zoznam.txt").waitFor(); await p.keyboard.press("Escape"); await p.waitForFunction(() => !document.querySelector(".inside")); assert.ok((await names(p)).includes("Fonty"));
  },
  async "parts come out once, with a password, and errors are told"(p) {
    await p.evaluate(async U => { for (const n of ["tajne.part1.rar", "tajne.part2.rar", "chýba.part1.rar", "poškodený.7z"]) await backend.call("make", { dir: U + "\\Downloads", name: n, folder: false }); refresh(); }, U);
    await cell(p, "tajne.part1").click(); await cell(p, "tajne.part2").click({ modifiers: ["Control"] }); await cell(p, "tajne.part2").click({ button: "right" });
    await p.locator(".menu button", { hasText: "Rozbaliť" }).click();
    await p.locator(".ask input").fill("zle"); await p.keyboard.press("Enter"); await p.locator(".ask", { hasText: "nesedí" }).locator("input").waitFor();
    await p.keyboard.type("heslo"); await p.keyboard.press("Enter"); await p.waitForFunction(() => view.items.some(i => i.n === "tajne" && i.d));
    assert.equal((await calls(p, "archive_unpack")).filter(a => a.password === "heslo").length, 1); assert.deepEqual(await selected(p), ["tajne"]);
    for (const [n, t] of [["chýba", "Chýba časť chýba.part2.rar"], ["poškodený", "poškodený"]]) { await cell(p, n).click({ button: "right" }); await p.locator(".menu:not([inert]) button", { hasText: "Rozbaliť" }).click(); await p.locator("#toast.on", { hasText: t }).waitFor(); }
  },
  async "compressing asks for a name, a format, parts and a password"(p) {
    await cell(p, "Fonty").click(); await cell(p, "poznámky").click({ modifiers: ["Control"] }); await cell(p, "poznámky").click({ button: "right" });
    await p.locator(".menu button", { hasText: "Skomprimovať" }).click(); assert.equal(await p.evaluate(() => getSelection().toString()), "Downloads");
    await p.keyboard.type("a?b"); await p.keyboard.press("Enter"); await p.locator("#toast.on", { hasText: "nedovolí" }).waitFor();
    await p.locator(".field input").first().fill("moje"); await p.locator(".seg button", { hasText: "7Z" }).click(); await p.locator(".pick").click(); await p.locator(".menu button", { hasText: "100 MB" }).click();
    await p.locator(".field input").nth(1).fill("tajné"); await p.locator(".ask .main").click(); await cell(p, "moje.7z.003").waitFor();
    assert.deepEqual((await calls(p, "archive_make")).map(a => [a.paths.map(x => x.split("\\").pop()), a.plan]), [[["Fonty", "poznámky.txt"], { name: "moje", kind: "7z", password: "tajné", part: 100e6 }]]);
    await p.waitForFunction(() => chosen().length === 3); await p.locator("#toast button").click(); await p.waitForFunction(() => !view.items.some(i => i.n.startsWith("moje")));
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
  // A few at a time: with all at once the pages are too slow to measure their movement.
  const todo = Object.entries(tests).filter(([n]) => !process.argv[2] || n.includes(process.argv[2]));
  const one = async ([name, f]) => {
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
  };
  await Promise.all([1, 2, 3, 4, 5, 6].map(async () => { while (todo.length) await one(todo.shift()); }));
  await b.close();
  server.close();
  process.exit(bad ? 1 : 0);
})();
