// The pages "Windows" on sample data: npm install --no-save playwright && node tests/system.js [folder for pictures]
const { chromium } = require("playwright");
const assert = require("node:assert/strict");
const { pathToFileURL } = require("node:url");
const { join } = require("node:path");

const shots = process.argv[2];
const at = q => pathToFileURL(join(__dirname, "../ui/index.html")).href + "?page=" + q;
const PAGES = ["network", "bluetooth", "display", "sound", "sys_look", "notify", "input", "power", "storage", "apps", "privacy", "more", "sys_about"];

(async () => {
  const b = await chromium.launch();
  const errors = [];
  const open = async (q, o = {}) => {
    const p = await b.newPage({ viewport: { width: 720, height: 620 }, locale: "sk-SK", colorScheme: "dark", ...o });
    p.on("pageerror", e => errors.push(`${q}: ${e.stack}`));
    p.on("console", m => m.type() === "error" && errors.push(`${q}: ${m.text()}`));
    await p.goto(at(q));
    await p.waitForFunction(() => document.querySelector("#page .card, #page [data-id=loadFailed]"));
    await p.waitForTimeout(450);
    await p.waitForFunction(() => document.getAnimations().every(a => a.playState !== "running" || a.effect.getTiming().iterations === Infinity));
    return p;
  };
  const log = p => p.evaluate(() => JSON.stringify(systemLog));
  const text = p => p.locator("#page").innerText();

  const looks = PAGES.map(async (n, i) => {
    for (const o of [{}, { locale: "en-US", colorScheme: "light" }]) {
      const p = await open(n, o);
      const wide = await p.evaluate(() => [...document.querySelectorAll("#page .row")].filter(r => r.scrollWidth > r.clientWidth + 1).map(r => r.dataset.id));
      assert.deepEqual(wide, [], n + " is too wide");
      // The mark lies behind the chosen page.
      const off = await p.evaluate(() => { const a = document.querySelector("#mark").getBoundingClientRect(), b = document.querySelector("#nav [aria-current]").getBoundingClientRect(); return Math.abs(a.x - b.x) + Math.abs(a.y - b.y) + Math.abs(a.width - b.width); });
      assert(off < 1.5, `${n}: the mark is ${off} px away`);
      assert(!/undefined|NaN|null/.test(await text(p)), n + ": " + await text(p));
      if (shots) await p.screenshot({ path: join(shots, `${i}-${n}${o.locale ? "-en" : ""}.png`) });
      await p.close();
    }
  });

  const tries = [
    async () => {
      const p = await open("display");
      const size = p.getByRole("combobox", { name: "Rozlíšenie" });
      await size.selectOption("1920 × 1080");
      await p.getByRole("button", { name: "Vrátiť" }).click();
      await p.waitForTimeout(500);
      assert.equal(await size.inputValue(), "2560 × 1440");
      await p.locator('[data-id="keep"]').waitFor({ state: "detached", timeout: 3000 });
      await p.getByRole("combobox", { name: "Obnovovacia frekvencia" }).selectOption("144");
      await p.locator('[data-id="keep"]').waitFor();
      assert(await size.isDisabled(), "a second change can start");
      assert.match(await p.locator(".left").innerText(), /^1\d s$/);
      if (shots) await p.screenshot({ path: join(shots, "keep.png") });
      await p.getByRole("button", { name: "Nechať" }).click();
      await p.waitForTimeout(500);
      assert.equal(await p.getByRole("combobox", { name: "Obnovovacia frekvencia" }).inputValue(), "144");
      assert.equal(await log(p), '[["display.size",{"id":"1","to":[1920,1080]}],["display.keep",false],["display.hz",{"id":"1","to":144}],["display.keep",true]]');
      await p.locator('.screens [data-id="2"]').click();
      await p.waitForTimeout(450);
      assert.match(await text(p), /DELL/);
      assert.doesNotMatch(await text(p), /HDR/);
    },
    async () => {
      // Nobody answers, so Windows takes it back.
      const p = await open("display");
      await p.getByRole("combobox", { name: "Rozlíšenie" }).selectOption("1280 × 720");
      await p.locator('[data-id="keep"]').waitFor();
      await p.waitForTimeout(17500);
      assert.equal(await p.locator('[data-id="keep"]').count(), 0);
      assert.equal(await p.getByRole("combobox", { name: "Rozlíšenie" }).inputValue(), "2560 × 1440");
    },
    async () => {
      const p = await open("sound");
      const s = p.getByRole("slider", { name: "Hlasitosť" });
      const r = await s.boundingBox();
      await p.mouse.move(r.x + r.width * .42, r.y + 10);
      await p.mouse.down();
      await p.mouse.move(r.x + r.width * .9, r.y + 10, { steps: 25 });
      await p.waitForTimeout(3600);
      // Reading in between must not take the slider out of the hand.
      const held = +await s.inputValue();
      assert(held > 85, "the slider jumped to " + held);
      await p.mouse.up();
      await p.waitForTimeout(400);
      assert.equal(+await s.inputValue(), held);
      const sent = JSON.parse(await log(p));
      assert(sent.length < 27 && sent.at(-1)[1] === held, JSON.stringify(sent));
      await p.getByRole("combobox", { name: "Kam ide zvuk" }).selectOption("b");
      await p.waitForTimeout(300);
      assert.equal(JSON.parse(await log(p)).at(-1).join(), "sound.device_out,b");
    },
    async () => {
      const p = await open("privacy");
      await p.getByRole("switch", { name: "Appky smú používať mikrofón" }).click();
      await p.waitForTimeout(700);
      assert.equal(await p.getByRole("switch", { name: "Xbox Game Bar" }).count(), 0);
      await p.getByRole("switch", { name: "Kamera", exact: true }).click();
      await p.waitForTimeout(400);
      assert.equal(await log(p), '[["privacy.mic_on",false],["privacy.camera_app",{"id":"k","on":false}]]');
    },
    async () => {
      // What Windows refuses goes back.
      const p = await open("notify&refuse");
      const s = p.getByRole("switch", { name: "Discord" });
      await s.click();
      await p.waitForTimeout(400);
      assert.equal(await s.getAttribute("aria-checked"), "true");
      assert.match(await p.locator("#toast").innerText(), /Nepodarilo sa zmeniť/);
    },
    async () => {
      const p = await open("power&fail=power");
      assert.match(await text(p), /Skúsiť znova/);
    },
    async () => {
      const p = await open("bluetooth");
      const x = p.getByRole("button", { name: "Odstrániť" }).first();
      await x.click();
      assert.equal(await log(p), "[]");
      await p.getByRole("button", { name: "Naozaj?" }).click();
      // The row leaves with an animation, slower while the other pages load.
      await p.waitForFunction(() => !document.getElementById("page").innerText.includes("Slúchadlá"), null, { timeout: 5000 });
    },
    async () => {
      // The two lists, and a search through both.
      const p = await open("network");
      await p.getByRole("radio", { name: "Accessories" }).click();
      await p.waitForTimeout(500);
      assert.equal(await p.evaluate(() => page), "general");
      assert.equal(await p.locator("#oldnav").count(), 0);
      await p.getByRole("radio", { name: "Windows" }).click();
      await p.waitForTimeout(500);
      assert.equal(await p.evaluate(() => page), "sys_network");
      await p.locator("#q").fill("rozlisenie");
      await p.locator("#nav button").first().click();
      await p.waitForTimeout(500);
      assert.equal(await p.evaluate(() => page), "sys_display");
      await p.locator("#q").fill("dock");
      await p.locator("#nav button").first().click();
      await p.waitForTimeout(500);
      assert.equal(await p.getByRole("radio", { name: "Accessories" }).getAttribute("aria-checked"), "true");
      await p.locator("#account").click();
      await p.waitForTimeout(300);
      assert.equal(await p.getByRole("radio", { name: "Accessories" }).getAttribute("aria-checked"), "true");
    },
    async () => {
      for (const [q, want] of [["ms-settings:sound", "sys_sound"], ["ms-settings:about", "sys_about"], ["ms-settings:colors", "sys_look"], ["ms-settings:startupapps", "optimize_startup"], ["ms-settings:", "sys_network"], ["look", "look"], ["nonsense", "general"]]) {
        const p = await open(q);
        assert.equal(await p.evaluate(() => page), want, q);
        await p.close();
      }
    },
    async () => {
      // Our own light in the glass, and what is behind the window under the sidebar where Windows blurs.
      const at = p => p.evaluate(() => [...["data-glass", "data-clear"].map(a => document.documentElement.hasAttribute(a)), getComputedStyle($("wall")).display, getComputedStyle($("wall")).clipPath]);
      const p = await open("network"), q = await open("network&glass");
      assert.deepEqual(await at(p), [true, false, "block", "none"]);
      assert.deepEqual(await at(q), [true, true, "block", "inset(0px 0px 0px 204px)"]);
      await p.evaluate(() => set("win_glass", "0"));
      assert.deepEqual((await at(p)).slice(0, 3), [false, false, "none"]);
    },
  ].map(f => f());
  for (const r of await Promise.allSettled([...looks, ...tries])) if (r.status === "rejected") errors.push(r.reason.stack.slice(0, 700));
  await b.close();
  console.log(errors.length ? errors.join("\n\n") : "ok");
  process.exit(errors.length ? 1 : 0);
})();
