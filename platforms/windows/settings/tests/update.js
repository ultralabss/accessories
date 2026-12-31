// Updates on the page About, on sample data: npm install --no-save playwright && node tests/update.js [folder for pictures]
const { chromium } = require("playwright");
const assert = require("node:assert/strict");
const { pathToFileURL } = require("node:url");
const { join } = require("node:path");

const shots = process.argv[2];
(async () => {
  const b = await chromium.launch();
  const errors = [];
  const open = async (how, o = {}) => {
    const p = await b.newPage({ viewport: { width: 720, height: 620 }, deviceScaleFactor: 2, locale: "sk-SK", colorScheme: "dark", ...o });
    p.on("pageerror", e => errors.push(`${how}: ${e.stack}`));
    await p.goto(pathToFileURL(join(__dirname, "../ui/index.html")).href + (how ? "?update=" + how : ""));
    await p.locator('#nav [data-id="about"]').click();
    await p.locator('[data-id="upStatus"]').waitFor();
    await p.waitForTimeout(500);
    return p;
  };
  const shot = (p, n) => shots && p.screenshot({ path: join(shots, n + ".png") });
  const text = p => p.locator("#page").innerText();
  await Promise.all([
    ...[["net", "Nedá sa pripojiť"], ["failed", "Nespustila sa verzia 53"], ["none", "nie sú"], ["busy", "kopírujú"], ["ready", "Pripravená verzia 53"]].map(async ([how, want]) => {
      for (const o of [{}, { locale: "en-US", colorScheme: "light" }]) {
        const p = await open(how, o), t = await text(p);
        if (!o.locale) assert(t.includes(want), `${how}: ${t}`);
        assert(!/undefined|NaN|null/.test(t), t);
        assert.deepEqual(await p.evaluate(() => [...document.querySelectorAll("#page .row")].filter(r => r.scrollWidth > r.clientWidth + 1).map(r => r.dataset.id)), [], how + " is too wide");
        await shot(p, how + (o.locale ? "-en" : ""));
      }
    }),
    (async () => {
      const p = await open("");
      assert((await text(p)).includes("Máš najnovšiu verziu"));
      await shot(p, "latest");
      await p.getByRole("button", { name: "Skontrolovať" }).click();
      await p.locator('[data-id="upLoading"]').waitFor();
      await p.waitForTimeout(600);
      await shot(p, "loading");
      await p.getByRole("button", { name: "Aktualizovať", exact: true }).click({ timeout: 8000 });
      assert((await text(p)).includes("Aktualizuje sa"));
      await p.getByRole("switch", { name: "Automatické aktualizácie" }).click();
      assert.equal(await p.evaluate(() => val("updates")), "0");
    })(),
  ]);
  assert.deepEqual(errors, []);
  await b.close();
  console.log("ok");
})().catch(e => { console.error(e); process.exit(1); });
