// Installs an update on a real Windows with debug builds, which take a key and a folder instead of GitHub:
//   node tests/install.mjs <UltraAccessories.exe> <the same, built as version 999.0.0>
// It starts all parts, so run it on a computer where nothing of ours is in use.
import { execFileSync, spawn } from "node:child_process";
import { createHash, generateKeyPairSync, sign } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import assert from "node:assert/strict";

const [older, newer] = process.argv.slice(2);
const { publicKey, privateKey } = generateKeyPairSync("ed25519");
const key = publicKey.export({ type: "spki", format: "der" }).subarray(-32).toString("hex");
const sha = p => createHash("sha256").update(readFileSync(p)).digest("hex");
const sleep = ms => new Promise(r => setTimeout(r, ms));

function release(dir, exe, version) {
  mkdirSync(dir);
  copyFileSync(exe, join(dir, "UltraAccessories.exe"));
  const body = JSON.stringify({ version, url: `https://github.com/ultralabss/accessories/releases/download/v${version}/UltraAccessories.exe`, size: readFileSync(exe).length, sha256: sha(exe), sk: ["Nové"], en: ["New"] });
  writeFileSync(join(dir, "update.txt"), sign(null, Buffer.from("Ultra Accessories update\n" + body), privateKey).toString("hex") + "\n" + body);
}
/** What runs from a file: the arguments of each process. */
function parts(exe) {
  const all = JSON.parse(execFileSync("powershell", ["-NoProfile", "-Command", "ConvertTo-Json -Compress @(Get-CimInstance Win32_Process -Filter \"Name like 'UltraAccessories%'\" | Select-Object ExecutablePath, CommandLine)"], { encoding: "utf8" }) || "[]");
  return all.filter(p => p.ExecutablePath?.toLowerCase() === exe.toLowerCase()).map(p => p.CommandLine.split(/\.exe"?\s*/i)[1] ?? "").sort();
}

async function run(name, next, version, check) {
  const root = mkdtempSync(join(tmpdir(), "ultra-install-")), exe = join(root, "app", "UltraAccessories.exe");
  const APPDATA = join(root, "roaming"), LOCALAPPDATA = join(root, "local"), state = join(LOCALAPPDATA, "Ultra Accessories", "update");
  for (const d of [join(root, "app"), join(APPDATA, "Ultra Accessories"), LOCALAPPDATA]) mkdirSync(d, { recursive: true });
  const cfg = join(APPDATA, "Ultra Accessories", "island.cfg");
  writeFileSync(cfg, "setup=done\nstyle=solid\ndock_size=60\nupdates=0\n");
  copyFileSync(older, exe);
  release(join(root, "feed"), next, version);
  const env = { ...process.env, APPDATA, LOCALAPPDATA, ULTRA_UPDATE_KEY: key, ULTRA_UPDATE_FROM: join(root, "feed") };
  const call = (...args) => new Promise(r => spawn(exe, args, { env }).on("exit", r));

  spawn(exe, ["--autostart"], { env, detached: true, stdio: "ignore" }).unref();
  await sleep(8000);
  console.log(name, "before:", parts(exe));
  await call("--update", "--now");
  const note = () => JSON.parse(readFileSync(join(state, "state.json"), "utf8"));
  assert.equal(note().fault, "");
  const start = Date.now();
  await call("--update", "--install");
  console.log(name, "installed in", Date.now() - start, "ms", note(), readdirSync(join(root, "app")));
  if (existsSync(join(state, "update.log"))) console.log(readFileSync(join(state, "update.log"), "utf8"));
  await sleep(3000);
  const now = parts(exe);
  console.log(name, "after:", now);
  assert(readFileSync(cfg, "utf8").startsWith("setup=done\nstyle=solid\ndock_size=60\nupdates=0\n"), readFileSync(cfg, "utf8"));
  assert(!now.some(p => p.includes("--setup")), "the first setup opened");
  assert.equal(note().fault, "");
  check(exe, now, note());
  // Leaves nothing for the next one.
  execFileSync("powershell", ["-NoProfile", "-Command", "Get-Process UltraAccessories* | Stop-Process -Force"]);
  await sleep(2000);
}

await run("good", newer, "999.0.0", (exe, now) => {
  assert.equal(sha(exe), sha(newer));
  assert(now.includes("--updated"), "the new version does not run");
  assert(now.includes("--settings about"), "the settings did not come back");
});
// A program that ends at once with a failure stands for a version that crashes.
await run("bad", join(process.env.SystemRoot, "System32", "where.exe"), "1000.0.0", (exe, now, note) => {
  assert.equal(sha(exe), sha(older));
  assert.equal(note.failed, "1000.0.0");
  assert(now.includes("--resume"), "the old version did not come back");
});
console.log("ok");
