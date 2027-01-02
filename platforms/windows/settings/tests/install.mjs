// Installs an update on a real Windows with debug builds, which take a key and a folder instead of GitHub:
//   node tests/install.mjs <UltraAccessories.exe> <the same, built as version 999.0.0>
// Then it uninstalls one. It starts all parts, so run it on a computer where nothing of ours is in use.
import { execFileSync, spawn } from "node:child_process";
import { createHash, generateKeyPairSync, sign } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, openSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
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

/** Starts everything and waits until the parts run. What comes too early would meet them as they start. */
async function begin(exe, env) {
  const words = join(exe, "..", "..", "words.txt"), p = spawn(exe, ["--autostart"], { env, detached: true, stdio: ["ignore", "ignore", openSync(words, "w")] });
  let end = "runs";
  p.on("exit", (code, signal) => end = `ended with ${code === null ? signal : "0x" + (code >>> 0).toString(16)}`);
  p.unref();
  const start = Date.now(), up = () => ["--autostart", "--widgets"].every(p => parts(exe).includes(p));
  while (!up()) {
    if (Date.now() - start > 60000) {
      console.log(execFileSync("powershell", ["-NoProfile", "-Command", "Get-CimInstance Win32_Process -Filter \"Name like 'UltraAccessories%'\" | Format-List ProcessId, CreationDate, ExecutablePath, CommandLine"], { encoding: "utf8" }));
      const logs = join(env.APPDATA, "Ultra Accessories");
      for (const f of [words, ...readdirSync(logs).filter(f => f.endsWith(".log")).map(f => join(logs, f))]) console.log("----", f + "\n" + readFileSync(f, "utf8").slice(-30000));
      console.log(execFileSync("powershell", ["-NoProfile", "-Command", "Get-WinEvent -FilterHashtable @{LogName='Application';StartTime=(Get-Date).AddMinutes(-3)} -ErrorAction SilentlyContinue | Where-Object Message -match 'UltraAcc' | Format-List TimeCreated, Message; (Get-Item '" + exe + "' -ErrorAction SilentlyContinue).Length; Get-MpComputerStatus -ErrorAction SilentlyContinue | Format-List RealTimeProtectionEnabled, BehaviorMonitorEnabled; Get-MpThreatDetection -ErrorAction SilentlyContinue | Format-List InitialDetectionTime, Resources"], { encoding: "utf8" }));
      assert.fail("the parts did not start, the first one " + end);
    }
    await sleep(1000);
  }
  console.log("parts after", Date.now() - start, "ms");
  await sleep(5000);
}

async function run(name, next, version, check) {
  const root = mkdtempSync(join(tmpdir(), "ultra-install-")), exe = join(root, "app", "UltraAccessories.exe");
  const APPDATA = join(root, "roaming"), LOCALAPPDATA = join(root, "local"), state = join(LOCALAPPDATA, "Ultra Accessories", "update");
  for (const d of [join(root, "app"), join(APPDATA, "Ultra Accessories"), LOCALAPPDATA]) mkdirSync(d, { recursive: true });
  const cfg = join(APPDATA, "Ultra Accessories", "island.cfg");
  writeFileSync(cfg, "setup=done\nstyle=solid\ndock_size=60\nupdates=0\n");
  copyFileSync(older, exe);
  if (existsSync("two/pdb")) for (const f of readdirSync("two/pdb")) copyFileSync(join("two/pdb", f), join(root, "app", f));
  release(join(root, "feed"), next, version);
  const env = { ...process.env, APPDATA, LOCALAPPDATA, ULTRA_UPDATE_KEY: key, ULTRA_UPDATE_FROM: join(root, "feed") };
  const call = (...args) => new Promise(r => spawn(exe, args, { env, stdio: ["ignore", "ignore", openSync(join(root, "words.txt"), "a")] }).on("exit", r));

  await begin(exe, env);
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
  try {
    check(exe, now, note());
  } catch (e) {
    // Why a part is missing is in what the parts wrote.
    const logs = join(APPDATA, "Ultra Accessories");
    console.log(readFileSync(join(root, "words.txt"), "utf8"));
    for (const f of readdirSync(logs).filter(f => f.endsWith(".log"))) console.log("----", f + "\n" + readFileSync(join(logs, f), "utf8").slice(-3000));
    throw e;
  }
  // Leaves nothing for the next one.
  execFileSync("powershell", ["-NoProfile", "-Command", "Get-Process UltraAccessories* | Stop-Process -Force"]);
  await sleep(2000);
}

// Again and again for somebody new: once in a few times nothing came up.
for (let i = 0; i < 2; i++) {
  const root = mkdtempSync(join(tmpdir(), "ultra-start-")), exe = join(root, "app", "UltraAccessories.exe");
  const env = { ...process.env, APPDATA: join(root, "roaming"), LOCALAPPDATA: join(root, "local") };
  for (const d of [join(root, "app"), join(env.APPDATA, "Ultra Accessories"), env.LOCALAPPDATA]) mkdirSync(d, { recursive: true });
  writeFileSync(join(env.APPDATA, "Ultra Accessories", "island.cfg"), "setup=done\nupdates=0\n");
  copyFileSync(older, exe);
  await begin(exe, env);
  execFileSync("powershell", ["-NoProfile", "-Command", "Get-Process UltraAccessories* | Stop-Process -Force"]);
  await sleep(2000);
}
for (let i = 0; i < 12; i++) await run("good", newer, "999.0.0", (exe, now) => {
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
// Leaving. The registry is that of the whole account, so nothing of ours may be there before.
const reg = (...a) => { try { return execFileSync("reg", a, { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }); } catch { return ""; } };
const traces = () => [
  ["run", reg("query", "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run", "/v", "Ultra Accessories")],
  ["apps", reg("query", "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Ultra Accessories")],
  ["notes", reg("query", "HKCU\\Software\\Ultra Accessories")],
  ["programs", reg("query", "HKCU\\Software\\RegisteredApplications", "/v", "Ultra View")],
  ["types", reg("query", "HKCU\\Software\\Classes", "/f", "UltraAccessories", "/k").includes("UltraAccessories.") ? "there" : ""],
  ["desktop", reg("query", "HKCU\\Software\\Classes\\DesktopBackground\\Shell", "/f", "UltraAccessories", "/k").includes("UltraAccessories.") ? "there" : ""],
].filter(t => t[1]).map(t => t[0]);
const SNIP = ["query", "HKCU\\Control Panel\\Keyboard", "/v", "PrintScreenKeyForSnippingEnabled"];
for (const all of [false, true]) {
  const root = mkdtempSync(join(tmpdir(), "ultra-leave-")), dir = join(root, "a & b %TEMP%"), exe = join(dir, "UltraAccessories.exe");
  const APPDATA = join(root, "roaming"), LOCALAPPDATA = join(root, "local"), ours = join(APPDATA, "Ultra Accessories"), local = join(LOCALAPPDATA, "Ultra Accessories");
  for (const d of [dir, ours, join(local, "clipboard"), join(local, "dictation")]) mkdirSync(d, { recursive: true });
  writeFileSync(join(ours, "island.cfg"), "setup=done\nupdates=0\nshot_print=1\n");
  writeFileSync(join(ours, "lock.dat"), "x");
  copyFileSync(older, exe);
  writeFileSync(join(dir, "mine.txt"), "x");
  const env = { ...process.env, APPDATA, LOCALAPPDATA }, print = reg(...SNIP);
  await begin(exe, env);
  const before = traces();
  console.log("leave", { all }, "before:", before, parts(exe).length, "parts");
  for (const t of ["apps", "notes", "programs", "types"]) assert(before.includes(t), t + " was never there");
  const start = Date.now();
  await new Promise(r => spawn(exe, ["--uninstall", "--now", "--undo", "--quiet", ...(all ? ["--all"] : [])], { env }).on("exit", r));
  console.log("left in", Date.now() - start, "ms");
  for (let i = 0; i < 40 && existsSync(exe); i++) await sleep(500);
  assert(!existsSync(exe), "the program is still there");
  assert.deepEqual(readdirSync(dir), ["mine.txt"]);
  assert.deepEqual(parts(exe), []);
  console.log(reg("query", "HKCU\\Software\\Ultra Accessories", "/s"));
  assert.deepEqual(traces(), []);
  assert.equal(reg(...SNIP), print);
  assert(!existsSync(join(ours, "lock.dat")) && !existsSync(join(local, "dictation")));
  assert.equal(existsSync(join(ours, "island.cfg")), !all);
  assert.equal(existsSync(join(local, "clipboard")), !all);
  console.log("taskbar:", execFileSync("powershell", ["-NoProfile", "-Command", `Add-Type '[System.Runtime.InteropServices.DllImport("user32.dll",CharSet=System.Runtime.InteropServices.CharSet.Unicode)]public static extern System.IntPtr FindWindowW(string a,string b);[System.Runtime.InteropServices.DllImport("user32.dll")]public static extern bool IsWindowVisible(System.IntPtr h);' -Name U -Namespace W; $h=[W.U]::FindWindowW("Shell_TrayWnd",$null); "$($h -ne 0) $([W.U]::IsWindowVisible($h))"`], { encoding: "utf8" }).trim());
}
console.log("ok");
