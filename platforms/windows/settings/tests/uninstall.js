// Leaving, on the page About, on sample data: node tests/uninstall.js [folder for pictures]
const { chromium } = require("playwright");
const assert = require("node:assert/strict");
const { pathToFileURL } = require("node:url");
const { join } = require("node:path");

const shots = process.argv[2];
(async () => {
  const b = await chromium.launch(), errors = [];
  for (const [name, query, o] of [["sk", "?page=uninstall", {}], ["en", "?undo=0", { locale: "en-US", colorScheme: "light" }]]) {
    const p = await b.newPage({ viewport: { width: 720, height: 620 }, deviceScaleFactor: 2, locale: "sk-SK", colorScheme: "dark", ...o });
    p.on("pageerror", e => errors.push(`${name}: ${e.stack}`));
    await p.goto(pathToFileURL(join(__dirname, "../ui/index.html")).href + query);
    if (name === "en") {
      await p.locator('#nav [data-id="about"]').click();
      await p.locator('[data-id="unOpen"]').click();
    }
    await p.locator('[data-id="unDo"]').waitFor();
    await p.waitForTimeout(1200);
    assert.equal(await p.locator('[data-id="unUndo"]').count(), name === "sk" ? 1 : 0);
    assert.deepEqual(await p.evaluate(() => [...document.querySelectorAll("#page .row")].filter(r => r.scrollWidth > r.clientWidth + 1).map(r => r.dataset.id)), []);
    assert(!/undefined|NaN|null/.test(await p.locator("#page").innerText()));
    if (shots) await p.screenshot({ path: join(shots, `uninstall-${name}.png`) });
    // Going back asks nothing of the program.
    await p.locator('[data-id="unCancel"]').click();
    await p.locator('[data-id="unDo"]').waitFor({ state: "detached" });
    await p.locator('[data-id="unOpen"]').click();
    if (name === "sk") await p.getByRole("switch", { name: "Vymazať aj moje" }).click();
    await p.locator('[data-id="unDo"]').click();
    await p.waitForTimeout(200);
    assert.deepEqual(await p.evaluate(() => backend.sample.uninstalled), name === "sk" ? { undo: true, all: true } : { undo: false, all: false });
  }
  assert.deepEqual(errors, []);
  await b.close();
  console.log("ok");
})().catch(e => { console.error(e); process.exit(1); });
