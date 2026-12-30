// The editor on a sample picture, in Chromium: node tests/page.js [folder for pictures]   (needs playwright)
const { chromium } = require("playwright");
const assert = require("node:assert/strict"), fs = require("node:fs"), http = require("node:http"), path = require("node:path");
const ui = ["../ui", "../../files/ui", "../../settings/ui", "../../settings/ui/font"].map(d => path.join(__dirname, d));
const TYPES = { html: "text/html", js: "text/javascript", css: "text/css" };
const server = http.createServer((q, a) => {
  const n = new URL(q.url, "http://x").pathname.slice(1) || "index.html", f = ui.map(d => path.join(d, n)).find(p => fs.existsSync(p));
  if (!f) { a.statusCode = 404; return a.end(); }
  a.setHeader("Content-Type", TYPES[n.split(".").pop()] ?? ""); a.end(fs.readFileSync(f));
}).listen(0);

/** Drags between two places of the picture. */
async function drag(p, a, b, o = {}) {
  const at = await p.evaluate(l => { const r = table.getBoundingClientRect(); return l.map(q => { const [x, y] = out(q); return [r.left + x, r.top + y]; }); }, [a, b]);
  await p.mouse.move(...at[0]); await p.mouse.down({ button: o.button }); await p.mouse.move((at[0][0] + at[1][0]) / 2, (at[0][1] + at[1][1]) / 2 + (o.bow ?? 0)); await p.mouse.move(...at[1]); await p.mouse.up({ button: o.button });
  await p.waitForTimeout(40);
}
const click = (p, a) => drag(p, a, a);
const marks = p => p.evaluate(() => doc.marks);
const pick = (p, t) => p.locator(`[data-tool=${t}]`).click();
const sent = p => p.evaluate(async () => { const l = backend.log.filter(l => ["copy", "save", "more", "pin", "send"].includes(l[0])).at(-1); if (!l) return null; if (!l[1]) return { what: l[0], same: true }; const b = await createImageBitmap(new Blob([l[1]])), c = document.createElement("canvas"); c.width = b.width; c.height = b.height; window.shot = c.getContext("2d"); window.shot.drawImage(b, 0, 0); return { what: l[0], w: b.width, h: b.height }; });
const pixel = (p, x, y) => p.evaluate(([x, y]) => [...shot.getImageData(x, y, 1, 1).data], [x, y]);
const close = (a, b, n = 12) => assert.ok(a.slice(0, 3).every((v, i) => Math.abs(v - b[i]) <= n), `${a} is not ${b}`);

const tests = {
  async "draws, takes back and draws again"(p) {
    await drag(p, [200, 500], [500, 600]);
    await pick(p, "box"); await drag(p, [600, 450], [900, 600]);
    let m = await marks(p); assert.deepEqual(m.map(q => q.k), ["arrow", "box"]); assert.ok(Math.abs(m[0].b[0] - 500) < 2);
    await p.keyboard.press("Control+z"); assert.equal((await marks(p)).length, 1); await p.keyboard.press("Control+Shift+z"); assert.equal((await marks(p)).length, 2);
    await p.locator("#undo").click(); await p.locator("#undo").click(); assert.equal((await marks(p)).length, 0); assert.ok(await p.locator("#undo").isDisabled());
    // A press without a move leaves nothing, not even in the way back.
    await pick(p, "oval"); await click(p, [300, 300]); assert.equal((await marks(p)).length, 0); assert.equal(await p.evaluate(() => future.length), 2);
  },
  async "a chosen mark moves, changes its size, colour and thickness, and goes"(p) {
    await pick(p, "box"); await drag(p, [600, 450], [900, 600]);
    await drag(p, [900, 600], [950, 640]); await drag(p, [600, 520], [620, 530]);
    let [m] = await marks(p); assert.ok(Math.abs(m.b[0] - 970) < 3 && Math.abs(m.b[1] - 650) < 3 && Math.abs(m.a[0] - 620) < 3, JSON.stringify(m));
    await p.locator("[data-c=green]").click(); await p.locator("[data-w='2']").click(); [m] = await marks(p); assert.deepEqual([m.c, m.w], ["green", 2]);
    await p.keyboard.press("ArrowRight"); assert.ok(Math.abs((await marks(p))[0].a[0] - m.a[0] - 1) < .01);
    // The next one looks the same, also after a new start.
    await drag(p, [100, 450], [200, 500]); assert.equal((await marks(p))[1].c, "green"); assert.equal((await p.evaluate(() => JSON.parse(localStorage.own))).box.w, 2);
    await p.keyboard.press("Delete"); assert.equal((await marks(p)).length, 1);
    await pick(p, "move"); await click(p, [m.a[0], 560]); assert.equal(await p.evaluate(() => chosen), 0); await click(p, [800, 580]); assert.equal(await p.evaluate(() => chosen), -1);
  },
  async "writes text and changes it"(p) {
    await p.keyboard.press("t"); await click(p, [500, 500]); await p.locator("#typing").pressSequentially("Čo je toto?"); await p.keyboard.press("Enter"); await p.locator("#typing").pressSequentially("Aha"); await p.keyboard.press("Escape");
    let [m] = await marks(p); assert.equal(m.t, "Čo je toto?\nAha"); assert.equal(await p.locator("#typing").count(), 0);
    const at = await p.evaluate(() => { const [x, y] = out([doc.marks[0].a[0] + 20, doc.marks[0].a[1] + 15]), r = table.getBoundingClientRect(); return [x + r.left, y + r.top]; });
    await p.mouse.dblclick(...at); await p.waitForSelector("#typing"); await p.waitForTimeout(50); await p.keyboard.press("Control+a"); await p.keyboard.type("Nie"); await p.mouse.click(at[0], at[1] + 90);
    [m] = await marks(p); assert.equal(m.t, "Nie"); assert.equal((await marks(p)).length, 1);
    await p.locator("[data-tool=move]").click(); await pick(p, "type"); await click(p, [1190, 700]); await p.waitForSelector("#typing"); await p.waitForTimeout(50); await p.keyboard.type("Dlhší text"); await p.keyboard.press("Escape");
    assert.ok(await p.evaluate(() => { const b = bounds(doc.marks[1], k); return b[2] <= 1200 && b[0] > 900; })); await p.keyboard.press("Control+z");
    // An empty one is none.
    await click(p, [100, 600]); await p.waitForSelector("#typing"); await p.keyboard.press("Escape"); assert.equal((await marks(p)).length, 1);
  },
  async "numbers count, a pen draws a line, Shift makes it straight"(p) {
    await pick(p, "number"); await click(p, [200, 500]); await click(p, [300, 500]); await click(p, [400, 500]); assert.deepEqual((await marks(p)).map(m => m.n), [1, 2, 3]);
    await pick(p, "pen"); await drag(p, [500, 500], [700, 520], { bow: 30 }); assert.ok((await marks(p))[3].p.length >= 3); assert.equal(await p.evaluate(() => chosen), -1);
    await pick(p, "marker"); await p.keyboard.down("Shift"); await drag(p, [60, 262], [300, 275]); await p.keyboard.up("Shift");
    const m = (await marks(p))[4]; assert.equal(m.p.length, 2); assert.equal(m.p[0][1], m.p[1][1]); assert.equal(m.c, "yellow");
  },
  async "what is blurred cannot be read any more"(p) {
    await pick(p, "blur"); await drag(p, [50, 85], [460, 135]); await p.locator("#copy").click(); await p.waitForTimeout(150);
    assert.deepEqual(await sent(p), { what: "copy", w: 1200, h: 760 });
    // Squares of one colour, no trace of letters: within a square nothing changes.
    const d = await p.evaluate(() => { const d = shot.getImageData(50, 85, 410, 50).data; let jumps = 0; for (let y = 0; y < 50; y++) for (let x = 1; x < 410; x++) if (Math.abs(d[(y * 410 + x) * 4] - d[(y * 410 + x - 1) * 4]) > 1) jumps++; return jumps / 50; });
    assert.ok(d < 26, `${d} changes in a row`);
  },
  async "crops, and the whole picture can come back"(p) {
    await drag(p, [100, 300], [400, 400]); await p.keyboard.press("c"); await p.waitForTimeout(400); await drag(p, [1200, 760], [900, 500]); await drag(p, [0, 0], [100, 50]);
    await p.keyboard.press("Enter"); await p.waitForTimeout(400); const c = await p.evaluate(() => doc.crop); assert.ok(Math.abs(c[0] - 100) <= 2 && Math.abs(c[3] - 500) <= 2, c);
    await p.keyboard.press("Control+c"); await p.waitForTimeout(150); const s = await sent(p); assert.deepEqual([s.w, s.h], [c[2] - c[0], c[3] - c[1]]);
    await p.keyboard.press("Control+z"); assert.equal(await p.evaluate(() => doc.crop), null); await p.keyboard.press("Control+y"); await pick(p, "crop"); await p.getByText("Celá snímka").click(); await p.locator("#cropped").click(); assert.equal(await p.evaluate(() => doc.crop), null);
    // Escape leaves it as it was.
    await pick(p, "crop"); await p.waitForTimeout(400); await drag(p, [1200, 760], [600, 400]); await p.keyboard.press("Escape"); assert.equal(await p.evaluate(() => doc.crop), null);
  },
  async "an unchanged picture is not made anew, a saved one neither"(p) {
    await p.locator("#copy").click(); await p.waitForTimeout(80); assert.deepEqual(await sent(p), { what: "copy", same: true });
    await drag(p, [200, 500], [500, 600]); await p.keyboard.press("Control+s"); await p.waitForTimeout(150); assert.equal((await sent(p)).w, 1200); close(await pixel(p, 460, 587), [255, 59, 48], 30);
    await p.locator("#pin").click(); await p.waitForTimeout(80); assert.deepEqual(await sent(p), { what: "pin", same: true });
    await p.keyboard.press("Control+z"); await p.locator("#copy").click(); await p.waitForTimeout(150); assert.equal((await sent(p)).same, undefined);
    await p.keyboard.press("Control+Shift+s"); await p.waitForTimeout(150); assert.match(await p.locator("#name strong").textContent(), /\(2\)$/);
  },
  async "asks before changes are lost"(p) {
    await p.keyboard.press("Escape"); assert.equal((await p.evaluate(() => backend.log.at(-1)))[0], "close");
    await drag(p, [200, 500], [500, 600]); await p.evaluate(() => { backend.log.length = 0; backend.ask(); }); await p.waitForSelector(".ask"); await p.keyboard.press("Escape"); await p.waitForTimeout(250); assert.ok(!(await p.evaluate(() => backend.log.some(l => l[0] === "close"))));
    await p.locator("#redlight").click(); await p.locator(".ask .main").click(); await p.waitForTimeout(250); const l = await p.evaluate(() => backend.log.map(l => l[0])); assert.deepEqual(l.slice(-2), ["save", "close"]);
  },
  async "finds text, copies all or a part"(p) {
    await p.locator("#read").click(); await p.waitForSelector("#copytext"); await p.waitForTimeout(400); assert.match(await p.locator(".words").textContent(), /Čaj zelený 100 g/);
    await p.locator("#copytext").click(); assert.equal((await p.evaluate(() => backend.log.at(-1)[1].text)).split("\n").length, 7);
    await drag(p, [70, 262], [150, 305]); assert.equal(await p.locator("#copytext").textContent(), "Kopírovať výber"); await p.keyboard.press("Control+c"); await p.waitForTimeout(50);
    assert.equal(await p.evaluate(() => backend.log.at(-1)[1].text), "Káva zrnková 1 kg\n18,90 €\nČaj zelený");
    await pick(p, "arrow"); await p.waitForTimeout(400); assert.ok(await p.evaluate(() => $("text").inert)); await drag(p, [70, 500], [200, 505]); assert.equal((await marks(p)).length, 1);
  },
  async "zooms to the pointer and back"(p) {
    await p.mouse.move(400, 300); const a = await p.evaluate(() => into({ clientX: 400, clientY: 300 })); await p.keyboard.down("Control"); for (let i = 0; i < 6; i++) await p.mouse.wheel(0, -120); await p.keyboard.up("Control"); await p.waitForTimeout(60);
    const b = await p.evaluate(() => into({ clientX: 400, clientY: 300 })); assert.ok(Math.hypot(a[0] - b[0], a[1] - b[1]) < 3, `${a} ${b}`); assert.ok(await p.evaluate(() => view.z) > 2);
    await drag(p, b, [b[0] - 40, b[1]], { button: "middle" }); assert.equal((await marks(p)).length, 0); await p.keyboard.press("Control+0"); await p.waitForTimeout(400); assert.ok(await p.evaluate(() => fitted));
  },
};
const others = {
  async "?noslovak"(p) { await p.locator("#read").click(); await p.getByText("Pridať slovenčinu").click(); await p.waitForTimeout(1000); assert.equal(await p.getByText("Pridať slovenčinu").count(), 0); },
  async "?notext&lang=en"(p) { await p.locator("#read").click(); await p.getByText("No text was found").waitFor(); },
  async "?drop=1"(p) { await p.locator("#more").click(); await p.getByText("uDrop").click(); await p.waitForTimeout(80); assert.deepEqual(await sent(p), { what: "send", same: true }); },
};

(async () => {
  const b = await chromium.launch(), only = process.argv.find(a => a.startsWith("--only="))?.slice(7), dir = process.argv.slice(2).find(a => !a.startsWith("--"));
  let bad = 0;
  const open = async (q, o = {}) => { const c = await b.newContext({ viewport: { width: 1100, height: 720 }, locale: "sk-SK", ...o }), p = await c.newPage(); p.errors = []; p.on("pageerror", e => p.errors.push(e.message)); p.on("console", m => m.type() === "error" && p.errors.push(m.text())); await p.goto(`http://localhost:${server.address().port}/index.html${q}`); await p.waitForFunction(() => picture && g && !frame); await p.waitForTimeout(300); return p; };
  if (dir) {
    for (const [n, q, o] of [["dark", "?settings_theme=dark&wall"], ["light", "?settings_theme=light"]]) {
      const p = await open(q, { deviceScaleFactor: 1.5, ...o }), k = 1.5;
      await p.evaluate(k => { doc = { crop: null, marks: [{ k: "marker", c: "yellow", w: 1, p: [[60, 262], [250, 262]] }, { k: "box", c: "red", w: 1, a: [680, 240], b: [820, 325] }, { k: "arrow", c: "red", w: 1, a: [1000, 480], b: [835, 335] }, { k: "type", c: "red", w: 1, a: [930, 490], t: "Drahšie ako vlani" }, { k: "blur", c: "red", w: 1, a: [195, 155], b: [420, 190], seed: 5 }, { k: "number", c: "blue", w: 1, a: [60, 480], n: 1 }, { k: "number", c: "green", w: 1, a: [130, 480], n: 2 }, { k: "oval", c: "orange", w: 1, a: [40, 370], b: [340, 425] }, { k: "pen", c: "white", w: 1, p: [[400, 600], [450, 560], [500, 610], [560, 570], [640, 620]] }] }; chosen = 1; tools(); draw(); }, k);
      await p.waitForTimeout(500); await p.screenshot({ path: path.join(dir, `edit-${n}.png`) });
      await p.locator("#read").click(); await p.waitForTimeout(800); await p.screenshot({ path: path.join(dir, `read-${n}.png`) });
      await p.locator("[data-tool=crop]").click(); await p.waitForTimeout(500); await drag(p, [1200, 760], [900, 460]); await p.screenshot({ path: path.join(dir, `crop-${n}.png`) });
      await p.context().close();
    }
  } else for (const [n, f] of [...Object.entries(tests), ...Object.entries(others)]) {
    if (only && !n.includes(only)) continue;
    const p = await open(n.startsWith("?") ? n : "");
    try { await f(p); assert.deepEqual(p.errors, []); console.log("ok  ", n); } catch (e) { bad++; console.log("FAIL", n, "\n", e.message, p.errors); }
    await p.context().close();
  }
  await b.close(); server.close(); process.exit(bad ? 1 : 0);
})();
