// Drives the real program through WebView2's debugging port, as ../settings/tests/window.mjs does. Windows only; run it
// from a folder with playwright-core: node ../text/tests/window.mjs <UltraAccessories.exe> <screenshot folder>
import { spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import assert from "node:assert/strict";
const { chromium } = createRequire(join(process.cwd(), "x.js"))("playwright-core");

const [exe, shots] = process.argv.slice(2).map(p => resolve(p));
mkdirSync(shots, { recursive: true });
const APPDATA = mkdtempSync(join(tmpdir(), "ultra-")), home = join(APPDATA, "Ultra Accessories"), dir = join(APPDATA, "Môj priečinok");
mkdirSync(home); mkdirSync(dir);
writeFileSync(join(home, "island.cfg"), "lang=sk\r\n");
const at = n => join(dir, n);
writeFileSync(at("údaje.json"), '{"b":1.50,"a":[true,null]}\r\n');
writeFileSync(at("poznámky.txt"), "prvý\r\ndruhý");
writeFileSync(at("bod.png"), Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==", "base64"));
writeFileSync(at("čítaj.md"), "# Nadpis\n\n![bod](bod.png)\n\n[poznámky](poznámky.txt)\n");

const sleep = ms => new Promise(r => setTimeout(r, ms));
const env = { ...process.env, APPDATA, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=9333" };
const run = (...files) => { const p = spawn(exe, ["--text", ...files], { env, cwd: dir }); return { p, end: new Promise(r => p.on("exit", r)) }; };
const ends = (r, what) => Promise.race([r.end, sleep(15000).then(() => { throw new Error(what); })]);
async function open(...files) {
  const app = run(...files);
  let browser, page;
  for (let i = 0; !browser; i++) { await sleep(500); browser = await chromium.connectOverCDP("http://127.0.0.1:9333").catch(e => { if (i > 60 || app.p.exitCode !== null) throw e; }); }
  for (let i = 0; !page && i < 60; i++) { page = browser.contexts()[0]?.pages()[0]; if (!page) await sleep(500); }
  const errors = [];
  page.on("pageerror", e => errors.push(e.message)); page.on("console", m => m.type() === "error" && errors.push(m.text()));
  await page.waitForFunction(() => typeof shown !== "undefined" && shown && T);
  return { ...app, page, errors, browser };
}
const names = page => page.evaluate(() => tabs.map(titleOf));
const top = (page, n) => page.waitForFunction(n => T && titleOf(T) === n && shown, n, { timeout: 8000 });
const step = s => console.log("ok  ", s);

let a = await open(at("údaje.json")), { page } = a;
await top(page, "údaje.json");
step("starts with a file");

// Further starts, by a path from the folder they are started in too, add tabs and end.
await Promise.all([ends(run(at("poznámky.txt")), "a second window opened"), ends(run("čítaj.md"), "a third window opened")]);
await page.waitForFunction(() => tabs.length === 3, null, { timeout: 8000 });
assert.deepEqual((await names(page)).sort(), ["poznámky.txt", "údaje.json", "čítaj.md"].sort());
step("further starts add tabs");

await page.evaluate(p => openFiles([p]), at("čítaj.md"));
await page.waitForFunction(() => document.querySelector(".paper img")?.naturalWidth === 1, null, { timeout: 8000 });
await page.screenshot({ path: join(shots, "text-page.png") });
await page.locator(".paper a", { hasText: "poznámky" }).click();
await top(page, "poznámky.txt");
step("Markdown with its picture and link");

await page.evaluate(() => { ed.toEnd(); ed.insert("\ntretí"); ed.focus(); });
await page.keyboard.press("Control+s");
for (let i = 0; i < 40 && !readFileSync(at("poznámky.txt"), "utf8").endsWith("tretí"); i++) await sleep(100);
assert.equal(readFileSync(at("poznámky.txt"), "utf8"), "prvý\r\ndruhý\r\ntretí");
assert(!readdirSync(dir).some(n => n.endsWith(".tmp")));
step("saves with the line ends of the file");

await page.evaluate(p => openFiles([p]), at("údaje.json"));
await top(page, "údaje.json");
await page.locator("#tidy").click();
await page.waitForFunction(() => ed.text().includes('"b": 1.50'), null, { timeout: 8000 });
await sleep(500);
await page.screenshot({ path: join(shots, "text-json.png") });
step("formats");

// Closed without saving: the file stays, the text comes back.
assert.deepEqual(a.errors, []);
if (process.env.HOLD) await sleep(+process.env.HOLD);
const text = await page.evaluate(() => ed.text());
await page.evaluate(() => backend.close()).catch(() => {});
await ends(a, "the program did not end");
await a.browser.close().catch(() => {});
assert.equal(readFileSync(at("údaje.json"), "utf8"), '{"b":1.50,"a":[true,null]}\r\n');
assert(existsSync(join(home, "text.json")));
a = await open(); page = a.page;
await top(page, "údaje.json");
assert.equal(await page.evaluate(() => ed.text()), text);
assert.equal((await names(page)).length, 3);
step("unsaved text and the tabs come back");
assert.deepEqual(a.errors, []);
await page.evaluate(() => backend.close()).catch(() => {});
await ends(a, "the program did not end again");
process.exit(0);
