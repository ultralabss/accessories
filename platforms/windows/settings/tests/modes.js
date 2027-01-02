// The pages of the modes on sample data: npm install --no-save playwright && node tests/modes.js [folder for pictures]
const { chromium } = require("playwright");
const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const { pathToFileURL } = require("node:url");
const { join } = require("node:path");

const shots = process.argv[2];
const at = q => pathToFileURL(join(__dirname, "../ui/index.html")).href + "?page=" + q;

(async () => {
  const b = await chromium.launch();
  const errors = [];
  const open = async (q = "modes", o = {}) => {
    const p = await b.newPage({ viewport: { width: 720, height: 900 }, locale: "sk-SK", colorScheme: "dark", ...o });
    p.on("pageerror", e => errors.push(`${q}: ${e.stack}`));
    p.on("console", m => m.type() === "error" && errors.push(`${q}: ${m.text()}`));
    await p.goto(at(q));
    await p.waitForSelector("[data-id=to-mode_focus]");
    return p;
  };
  const saved = p => p.evaluate(async () => (await backend.call("modes_state")).modes);
  const to = async (p, id) => { await p.evaluate(id => go(id), id); await p.waitForTimeout(500); };

  const tries = [
    async () => {
      const signs = readFileSync(join(__dirname, "../ui/modes.js"), "utf8").match(/const SIGNS = (\{[^}]*\})/)[1];
      assert.deepEqual(Function(`return ${signs}`)(), JSON.parse(readFileSync(join(__dirname, "../../ui/modes.json"), "utf8")));
    },
    ...[{}, { locale: "en-US", colorScheme: "light" }].map(o => async () => {
      const p = await open("modes", o);
      await p.evaluate(() => backend.call("modes_turn", { id: "focus" }).then(() => backend.call("modes_state")));
      await p.waitForSelector("[data-id=modes_on]");
      for (const n of ["modes", "mode_focus", "mode_sleep", "mode_game", "mode_focus_away"]) {
        await to(p, n);
        if (n.endsWith("away")) await p.waitForSelector("[data-id=all]");
        const wide = await p.evaluate(() => [...document.querySelectorAll("#page .row")].filter(r => r.scrollWidth > r.clientWidth + 1).map(r => r.dataset.id));
        assert.deepEqual(wide, [], n + " is too wide");
        const text = await p.locator("#page").innerText();
        assert(!/undefined|NaN|null/.test(text), text);
        if (shots) await p.screenshot({ path: join(shots, `${n}${o.locale ? "-en" : ""}.png`) });
      }
    }),
    async () => {
      // On and off, also when it changes elsewhere.
      const p = await open();
      await to(p, "mode_work");
      await p.getByRole("switch", { name: "Zapnúť teraz" }).click();
      assert.equal((await p.evaluate(() => backend.call("modes_now"))).id, "work");
      await p.locator("#back").click();
      await p.getByRole("button", { name: "Vypnúť" }).click();
      assert.equal((await p.evaluate(() => backend.call("modes_now"))).id, "");
      await p.evaluate(() => backend.call("modes_turn", { id: "sleep" }));
      await p.waitForSelector("[data-id=modes_on]", { timeout: 4000 });
    },
    async () => {
      // What comes through, when, and with which programs.
      const p = await open();
      await to(p, "mode_dnd");
      await p.getByRole("combobox", { name: "Môžu prísť" }).evaluate(e => { e.value = "only"; e.dispatchEvent(new Event("change", { bubbles: true })); });
      await p.locator("[data-id=to-mode_dnd_only]").click();
      await p.waitForSelector("[data-id=all]");
      await p.waitForTimeout(500);
      await p.getByRole("textbox", { name: "Nájsť appku" }).fill("sig");
      assert.equal(await p.locator("[data-id=all] .row.app:visible").count(), 1);
      await p.getByRole("button", { name: "Vybrať Signal" }).click();
      await p.locator("#back").click();
      await p.waitForTimeout(500);
      await p.getByRole("switch", { name: "V určenom čase" }).click();
      await p.getByRole("button", { name: "Sobota" }).click();
      await p.locator("input[type=time]").first().fill("08:30");
      await p.locator("input[type=time]").first().dispatchEvent("change");
      const m = (await saved(p))[0];
      assert.deepEqual([m.notify, m.only.map(a => a.name), m.time.on, m.time.from, m.time.days[5]], ["only", ["Signal"], true, "08:30", true]);
      await p.getByRole("button", { name: "Obnoviť" }).click();
      await p.waitForTimeout(300);
      assert.equal((await saved(p))[0].notify, "none");
    },
    async () => {
      // One of the user's own: added, named, given a sign, deleted; the way back does not lead to it.
      const p = await open();
      await p.getByRole("button", { name: "Pridať", exact: true }).click();
      await p.waitForTimeout(500);
      await p.getByRole("textbox", { name: "Názov" }).fill("Štúdium");
      await p.getByRole("textbox", { name: "Názov" }).press("Enter");
      await p.locator(".sign[data-value=cup]").click();
      assert.equal(await p.locator("#title").innerText(), "Štúdium");
      if (shots) await p.screenshot({ path: join(shots, "own.png") });
      let m = await saved(p);
      assert.deepEqual([m.length, m[7].name, m[7].icon], [8, "Štúdium", "cup"]);
      await p.getByRole("button", { name: "Odstrániť" }).click();
      await p.waitForTimeout(500);
      m = await saved(p);
      assert.equal(m.length, 7);
      assert.equal(await p.evaluate(() => [...past, ...future].some(p => p.startsWith("mode_u"))), false);
      for (let i = 0; i < 3; i++) await p.getByRole("button", { name: "Pridať", exact: true }).click().then(() => p.waitForTimeout(400)).then(() => p.locator("#back").click()).then(() => p.waitForTimeout(400));
      assert.equal(await p.getByRole("button", { name: "Pridať", exact: true }).isDisabled(), true);
    },
  ].map(f => f());
  for (const r of await Promise.allSettled(tries)) if (r.status === "rejected") errors.push(r.reason.stack.slice(0, 700));
  await b.close();
  console.log(errors.length ? errors.join("\n\n") : "ok");
  process.exit(errors.length ? 1 : 0);
})();
