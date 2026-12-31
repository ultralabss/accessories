// Goes through the first setup as a new user, in the real program. Windows only, with the debugging port allowed as in
// .github/workflows/windows-settings.yml. It ends every UltraAccessories.exe, so not for a computer that uses it:
//   npm install --no-save playwright-core && node tests/setup.mjs <UltraAccessories.exe> <screenshot folder>
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";
import assert from "node:assert/strict";
import { chromium } from "playwright-core";

const [exe, shots] = process.argv.slice(2).map(p => resolve(p));
mkdirSync(shots, { recursive: true });
const APPDATA = mkdtempSync(join(tmpdir(), "ultra-new-"));
const folder = join(APPDATA, "Ultra Accessories"), file = join(folder, "island.cfg");
const env = { ...process.env, APPDATA, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=9333" };
const sleep = ms => new Promise(r => setTimeout(r, ms));
const ps = c => execFileSync("powershell", ["-NoProfile", "-Command", c], { encoding: "utf8" }).trim();
/** What each of our processes was started with. */
const ours = () => ps(`Get-CimInstance Win32_Process -Filter "Name='${basename(exe)}'" | ForEach-Object { $_.CommandLine }`).split(/\r?\n/).filter(Boolean).map(l => l.replace(/^("[^"]*"|\S+)\s*/, ""));
const screen = name => ps(`Add-Type -AssemblyName System.Windows.Forms, System.Drawing; $b = [System.Windows.Forms.SystemInformation]::VirtualScreen; $i = New-Object System.Drawing.Bitmap $b.Width, $b.Height; [System.Drawing.Graphics]::FromImage($i).CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size); $i.Save('${join(shots, name)}')`);
const cfg = () => existsSync(file) ? readFileSync(file, "utf8").split(/\r?\n/) : [];
const until = async (what, f, ms = 20000) => {
  for (const end = Date.now() + ms; Date.now() < end; await sleep(200)) if (await f()) return;
  throw new Error(`not so after ${ms} ms: ${what}\n${cfg().join("\n")}\nprocesses: ${JSON.stringify(ours())}`);
};
const errors = [];
async function open() {
  const app = spawn(exe, [], { env });
  const ended = new Promise(r => app.on("exit", r));
  let browser;
  for (let i = 0; !browser; i++) {
    await sleep(500);
    browser = await chromium.connectOverCDP("http://127.0.0.1:9333").catch(e => { if (i > 60 || app.exitCode !== null) { screen("setup-failed.png"); throw e; } });
  }
  // The port answers before the page is there.
  let page;
  for (let i = 0; !page && i < 60; i++) {
    page = browser.contexts()[0]?.pages()[0];
    if (!page) await sleep(500);
  }
  if (!page) { screen("setup-failed.png"); throw new Error("no page"); }
  page.on("pageerror", e => errors.push(e.message));
  page.on("console", m => m.type() === "error" && errors.push(m.text()));
  await page.locator("#foot .next").waitFor();
  return { page, gone: () => Promise.race([ended, sleep(15000).then(() => { throw new Error("the window did not close"); })]) };
}
const step = page => page.evaluate(() => document.body.dataset.step);

// The first start: the setup alone, and nothing written yet.
let { page, gone } = await open();
assert.equal(await step(page), "welcome");
assert.deepEqual(ours(), [""]);
assert(!existsSync(folder) || readdirSync(folder).length === 0, "something was written before the first choice");
await sleep(1200);
await page.screenshot({ path: join(shots, "setup-0.png") });
screen("setup-screen.png");
for (let n = 1; n < 4; n++) {
  await page.locator("#foot .next").click();
  await until(`step ${n} is kept`, () => cfg().includes(`setup=${n}`));
}
await page.evaluate(() => backend.close()).catch(() => {});
await gone();
assert.deepEqual(ours(), [], "a part runs although the setup is not finished");

// Closed halfway, it goes on at the same step.
({ page, gone } = await open());
assert.equal(await step(page), "island");
for (let n = 4; await step(page) !== "done"; n++) {
  await sleep(900);
  await page.screenshot({ path: join(shots, `setup-${n - 1}.png`) });
  await page.locator("#foot .next").click();
  await until(`step ${n} is kept`, () => cfg().includes(`setup=${n}`));
}
await sleep(1500);
await page.screenshot({ path: join(shots, "setup-done.png") });
assert.deepEqual(errors, []);

// The end: the window goes and everything starts.
await page.locator("#foot .next").click();
await until("setup=done", () => cfg().includes("setup=done"));
await gone();
await until("the parts run", () => ["--bar", "--search", "--frames", "--desktop"].every(p => ours().includes(p)));
await sleep(4000);
console.log("running", JSON.stringify(ours()));
screen("setup-after.png");

// The next start does not ask again.
spawn(exe, [], { env });
await sleep(6000);
const pages = await fetch("http://127.0.0.1:9333/json").then(r => r.json(), () => []);
assert(!pages.some(p => p.url.includes("setup.html")), "the setup came back");
console.log("ok");
execFileSync("taskkill", ["/F", "/IM", basename(exe)], { stdio: "ignore" });
process.exit(0);
