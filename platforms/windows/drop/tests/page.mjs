// The page for phones against the real engine: `cargo build --release --example try && node tests/page.mjs [folder for pictures]`
// Chromium names downloads by the language of the system, so it needs one with UTF-8 (LANG=C.UTF-8).
import { spawn } from "node:child_process";
import { createHash, randomBytes } from "node:crypto";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
const { chromium, devices } = createRequire(import.meta.url)("playwright");

const dir = mkdtempSync(join(tmpdir(), "ultra-drop-page-")), pictures = process.argv[2];
const sum = b => createHash("sha256").update(b).digest("hex"), ok = (v, s) => { if (!v) throw Error(s); console.log("ok", s); };
const give = randomBytes(3 * 1048576 + 77), take = randomBytes(24 * 1048576 + 5);
writeFileSync(join(dir, "Faktúra.pdf"), give); writeFileSync(join(dir, "IMG_2041.MOV"), take); writeFileSync(join(dir, "prázdny.txt"), "");
const start = env => new Promise(done => {
  const p = spawn(new URL("../target/release/examples/try", import.meta.url).pathname, [dir, join(dir, "Faktúra.pdf")], { env: { ...process.env, IP: "127.0.0.1", ...env } });
  p.stdout.once("data", d => done([p, d.toString().trim()]));
});
const b = await chromium.launch({ env: { ...process.env, LANG: "C.UTF-8" } });
const { deviceScaleFactor, ...phone } = devices["iPhone 15"];
let [p, url] = await start({});
try {
  for (const colorScheme of ["light", "dark"]) {
    const c = await b.newContext({ ...phone, deviceScaleFactor, colorScheme, locale: "sk-SK", acceptDownloads: true, reducedMotion: "reduce" });
    const g = await c.newPage(), errors = [];
    g.on("pageerror", e => errors.push(e)); g.on("console", m => m.type() === "error" && errors.push(m.text()));
    await g.goto(url);
    await g.waitForSelector("#give:not([hidden])");
    ok((await g.textContent("#to")).includes("Skúška"), "knows the computer");
    if (pictures) await g.screenshot({ path: join(pictures, `page-${colorScheme}.png`) });
    if (colorScheme === "light") {
      const [d] = await Promise.all([g.waitForEvent("download"), g.click("#list button")]);
      const got = readFileSync(await d.path());
      ok(d.suggestedFilename() === "Faktúra.pdf" && sum(got) === sum(give), `takes a file whole: ${d.suggestedFilename()}, ${got.length} of ${give.length}, first difference at ${got.findIndex((x, i) => x !== give[i])}`);
      const t = Date.now();
      await g.setInputFiles("#files", [join(dir, "IMG_2041.MOV"), join(dir, "prázdny.txt")]);
      await g.waitForFunction(() => document.getElementById("what").textContent === "Odoslané", null, { timeout: 40000 });
      ok(sum(readFileSync(join(dir, "in/IMG_2041.MOV"))) === sum(take) && existsSync(join(dir, "in/prázdny.txt")), `sends files whole, ${Math.round(24000 / (Date.now() - t))} MB/s`);
    }
    ok(!errors.length, "no errors " + errors.join());
    await c.close();
  }
  p.kill(); [p, url] = await start({ NO: "1" });
  const g = await b.newPage({ locale: "en-US" });
  await g.goto(url.replace(/#../, "#00"));
  await g.waitForFunction(() => document.getElementById("to").textContent.startsWith("This link no longer"));
  ok(await g.isHidden("#give"), "a wrong key gets nothing");
  await g.goto("about:blank"); await g.goto(url);
  await g.setInputFiles("#files", join(dir, "IMG_2041.MOV"));
  await g.waitForFunction(() => document.getElementById("what").textContent === "The computer declined");
  ok(true, "hears a no");
} finally { p.kill(); await b.close(); rmSync(dir, { recursive: true }); }
