// The blob avatar: npm install --no-save playwright && node tests/blob.js [folder for pictures]
const { chromium } = require("playwright");
const assert = require("node:assert/strict");
const { pathToFileURL } = require("node:url");
const { join } = require("node:path");

// Drawn by Ultima (apps/desktop/src/ui/blob, commit 9b49654) for the same ids at rest.
const ULTIMA = {
  "1290118342007775232": {"d":"M-2.56 -30.76C6.69 -29.89 24.8 -22.12 30.31 -14.73C35.83 -7.34 34.9 5.76 30.53 13.58C26.17 21.4 13.71 30.89 4.11 32.21C-5.48 33.52 -22.15 30.14 -27.04 21.45C-31.92 12.76 -29.27 -11.23 -25.19 -19.93C-21.11 -28.63 -11.81 -31.62 -2.56 -30.76Z","c":["hsl(198 27% 80%)","hsl(206 30% 64%)","hsl(216 31% 44%)"],"e":["-10.23","10.23","-0.95","5.13","6.41","-10.23","-0.95","2.87"]},
  "ultima": {"d":"M-4.42 -30.2C3.73 -29.52 20.62 -25.1 26.76 -18.92C32.9 -12.74 34.09 -0.77 32.43 6.88C30.77 14.53 25.03 23.95 16.81 26.99C8.58 30.02 -8.61 29.27 -16.91 25.09C-25.21 20.9 -32.1 9.9 -32.98 1.89C-33.85 -6.13 -26.91 -17.63 -22.15 -22.98C-17.39 -28.33 -12.57 -30.88 -4.42 -30.2Z","c":["hsl(262 28% 74%)","hsl(270 32% 58%)","hsl(280 33% 38%)"],"e":["-12.62","12.62","-0.72","5.03","6.29","-12.62","-0.72","2.82"]},
  "person-0": {"d":"M-4.31 -29.39C4.96 -29.6 21.92 -18.31 27.37 -11.52C32.81 -4.74 32.43 4.01 28.36 11.31C24.3 18.6 12.89 32.25 2.99 32.24C-6.91 32.23 -25.84 18.34 -31.04 11.26C-36.24 4.18 -32.66 -3.48 -28.21 -10.26C-23.75 -17.03 -13.57 -29.18 -4.31 -29.39Z","c":["hsl(178 25% 74%)","hsl(186 28% 58%)","hsl(196 29% 38%)"],"e":["-11.80","11.80","-2.51","5.99","7.49","-11.80","-2.51","3.36"]},
};

(async () => {
  const b = await chromium.launch(), errors = [];
  const open = async (o = {}) => {
    const p = await b.newPage({ viewport: { width: 720, height: 620 }, locale: "sk-SK", colorScheme: "dark", ...o });
    p.on("pageerror", e => errors.push(e.stack));
    p.on("console", m => m.type() === "error" && errors.push(m.text()));
    await p.goto(pathToFileURL(join(__dirname, "../ui/index.html")).href);
    await p.waitForFunction(() => document.querySelector("#page .card"));
    await p.evaluate(() => {
      window.put = (seed, size, state) => {
        const e = el("ultra-blob", { seed, size, state });
        $("page").prepend(e);
        return e;
      };
      window.shape = e => e.shadowRoot.querySelector(".body").getAttribute("d");
    });
    return p;
  };
  const wait = ms => new Promise(r => setTimeout(r, ms));

  const still = await open({ reducedMotion: "reduce" });
  for (const [id, want] of Object.entries(ULTIMA)) {
    const got = await still.evaluate(id => {
      const e = put(id, 34), n = s => [...e.shadowRoot.querySelectorAll(s)];
      const [l, r] = n("g ellipse"), [pl] = n("g circle"), at = (x, k) => x.getAttribute(k);
      return { d: shape(e), c: n("stop").map(s => at(s, "stop-color")), e: [at(l, "cx"), at(r, "cx"), at(l, "cy"), at(l, "rx"), at(l, "ry"), at(pl, "cx"), at(pl, "cy"), at(pl, "r")] };
    }, id);
    assert.deepEqual(got, want, id);
  }
  // Without motion it stands.
  const a = await still.evaluate(() => shape($("page").firstChild));
  await wait(300);
  assert.equal(await still.evaluate(() => shape($("page").firstChild)), a);

  const p = await open();
  // The value of this computer is kept, the account goes first.
  const seeds = await p.evaluate(() => [blobSeed(), blobSeed(null), blobSeed("7")]);
  assert(seeds[0].length > 30 && seeds[0] === seeds[1] && seeds[2] === "7");
  await p.evaluate(() => { window.one = put("7", 58); });
  const moves = async () => { const x = await p.evaluate(() => shape(one)); await wait(250); return x !== await p.evaluate(() => shape(one)); };
  await wait(150);
  assert(await moves(), "it moves");
  // A new drawing of the page keeps the element, and a new state does not jump.
  assert(await p.evaluate(() => {
    const box = el("div", {}), first = put("7", 58);
    box.append(first);
    $("page").prepend(box);
    morph(box, el("div", {}, el("ultra-blob", { seed: "8", size: 58, state: "waiting" })));
    return box.firstChild === first && first.getAttribute("seed") === "8" && first.shadowRoot.querySelector(".ring").getAttribute("stroke") === "#e0a545";
  }), "morph");
  const jump = await p.evaluate(() => { const x = shape(one); one.setAttribute("state", "thinking"); return x === shape(one); });
  assert(jump, "a new state jumps");
  await p.evaluate(() => one.setAttribute("state", "offline"));
  await wait(150);
  assert(!await moves(), "offline stands");
  await p.evaluate(() => one.setAttribute("state", "idle"));
  await wait(150);
  assert(await moves(), "awake again");
  await p.evaluate(() => { one.style.marginTop = "-9999px"; one.style.position = "fixed"; });
  await wait(150);
  assert(!await moves(), "out of sight it stands");
  await p.evaluate(() => { one.removeAttribute("style"); window.hasFocus = document.hasFocus; document.hasFocus = () => false; dispatchEvent(new Event("blur")); });
  await wait(150);
  assert(!await moves(), "without focus it stands");

  if (process.argv[2]) {
    const s = await open({ deviceScaleFactor: 2, reducedMotion: "reduce" });
    await s.evaluate(() => {
      const line = (...all) => el("div", { style: "display:flex;gap:18px;align-items:center;margin:22px" }, ...all.map(([seed, size, state]) => el("ultra-blob", { seed, size, state })));
      const n = [...Array(7).keys()].map(i => "person-" + i);
      document.body.append(el("div", { style: "position:fixed;inset:0;z-index:99;background:#151826;padding:10px;box-sizing:border-box" },
        line(...n.map(x => [x, 72])), line(...n.map(x => [x, 34])), line(...[16, 20, 24, 34, 58, 96].map(x => [n[1], x])),
        line(...["idle", "thinking", "waiting", "error", "offline"].map(x => [n[2], 72, x]))));
    });
    await s.screenshot({ path: join(process.argv[2], "blob.png") });
  }
  assert.deepEqual(errors, []);
  await b.close();
  console.log("ok");
})().catch(e => { console.error(e); process.exit(1); });
