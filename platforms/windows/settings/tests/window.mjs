// Drives the real program through WebView2's debugging port. Windows only:
//   npm install --no-save playwright-core && node tests/window.mjs <UltraAccessories.exe> <screenshot folder>
import { execFileSync, spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import assert from "node:assert/strict";
import { chromium } from "playwright-core";

const [exe, shots] = process.argv.slice(2);
mkdirSync(shots, { recursive: true });
const APPDATA = mkdtempSync(join(tmpdir(), "ultra-"));
const file = join(APPDATA, "Ultra Accessories", "island.cfg");
mkdirSync(join(APPDATA, "Ultra Accessories"));
writeFileSync(file, "from_newer_version=1\r\nstyle=glass\r\n");

const app = spawn(exe, ["--settings"], { env: { ...process.env, APPDATA, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=9333" } });
const exited = new Promise(r => app.on("exit", r));
exited.then(code => console.log("the program ended with", code));
const sleep = ms => new Promise(r => setTimeout(r, ms));
/** What is there when no page answers: a question on the screen, or a browser started otherwise than asked. */
function why() {
  const ps = c => execFileSync("powershell", ["-NoProfile", "-Command", c], { encoding: "utf8" });
  console.log(ps("Get-Process | Where-Object MainWindowTitle | Format-Table Id, Name, MainWindowTitle -AutoSize | Out-String -Width 200"));
  console.log(ps("Get-CimInstance Win32_Process -Filter \"Name='msedgewebview2.exe' or Name like 'UltraAcc%'\" | ForEach-Object { \"$($_.ProcessId) $($_.ParentProcessId) $($_.CommandLine)\" }"));
}
let browser;
for (let i = 0; !browser; i++) {
  await sleep(500);
  browser = await chromium.connectOverCDP("http://127.0.0.1:9333").catch(e => { if (i > 60 || app.exitCode !== null) { why(); throw e; } });
}
// The port answers before the page is there.
let page;
for (let i = 0; !page && i < 60; i++) {
  page = browser.contexts()[0]?.pages()[0];
  if (!page) await sleep(500);
}
if (!page) { why(); throw new Error("no page"); }
const errors = [];
page.on("pageerror", e => errors.push(e.message));
page.on("console", m => m.type() === "error" && errors.push(m.text()));
await page.locator("#nav button").first().waitFor();

const cfg = () => readFileSync(file, "utf8");
const has = async line => {
  for (let i = 0; i < 20 && !cfg().split("\n").includes(line); i++) await sleep(100);
  assert(cfg().split("\n").includes(line), `${line} not in:\n${cfg()}`);
};
const state = () => page.evaluate(() => backend.call("state"));
console.log("state", JSON.stringify(await state()), "size", await page.evaluate(() => [innerWidth, innerHeight]));

await page.evaluate(() => go("look"));
await page.getByRole("radio", { name: "Solid" }).click();
await has("style=solid");
await has("from_newer_version=1");
await page.evaluate(() => go("island"));
await page.locator('[data-value="attached"]').click();
await has("placement=attached");
await sleep(500);
await page.screenshot({ path: join(shots, "page.png") });

// The other program changes the file and broadcasts the message.
writeFileSync(file, cfg().replace("placement=attached", "placement=floating"));
await page.evaluate(() => backend.call("set", { values: [["hover", "0"]] }));
await page.locator('[data-value="floating"][aria-checked=true]').waitFor({ timeout: 5000 });

await assert.rejects(page.evaluate(() => backend.call("set", { values: [["style", "x\ny=1"]] })));
assert.equal(await page.evaluate(() => backend.call("hotkey_free", { keys: "Win+L" })), false);
assert.equal(await page.evaluate(() => backend.call("hotkey_free", { keys: "Ctrl+Alt+Shift+F11" })), true);

const second = spawn(exe, ["--settings"], { env: { ...process.env, APPDATA } });
await new Promise((r, j) => { second.on("exit", r); setTimeout(() => j(new Error("a second window opened")), 15000).unref(); });

assert.deepEqual(errors, []);
if (process.env.HOLD) await sleep(+process.env.HOLD);
await page.evaluate(() => backend.close()).catch(() => {});
await Promise.race([exited, sleep(10000).then(() => { throw new Error("the program did not end"); })]);
console.log("ok");
process.exit(0);
