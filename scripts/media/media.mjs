// Makes the animations of the README: node scripts/media/media.mjs [names…] [--stills] [--out folder]
// Needs: npm install --no-save playwright, ffmpeg, Rust. On Linux also wine, xvfb and the target x86_64-pc-windows-gnu.
import { execFileSync, spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import { createRequire } from "node:module";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { FPS, serve, Shoot } from "./pages.mjs";
import { scenes } from "./scenes.mjs";

const here = path.dirname(fileURLToPath(import.meta.url)), root = path.join(here, "../.."), win = path.join(root, "platforms/windows");
const args = process.argv.slice(2);
const take = flag => { const i = args.indexOf(flag); return i < 0 ? null : args.splice(i, 2)[1]; };
const out = path.resolve(take("--out") ?? path.join(root, "docs/media"));
const stills = args.includes("--stills");
const names = args.filter(a => !a.startsWith("--"));
for (const n of names) if (!scenes[n]) throw new Error(`No scene "${n}". There are: ${Object.keys(scenes).join(", ")}`);
const todo = names.length ? names : Object.keys(scenes);

const playwright = () => { for (const from of [root, process.cwd()]) try { return createRequire(from + "/")("playwright"); } catch {} return createRequire(import.meta.url)("playwright"); };
const work = fs.mkdtempSync(path.join(os.tmpdir(), "ultra-media-"));
const browser = await playwright().chromium.launch();
process.on("exit", () => fs.rmSync(work, { recursive: true, force: true }));

/** The wallpaper in a size, and all parts of art.html. */
async function art() {
  const svg = fs.readFileSync(path.join(here, "wall.svg"), "utf8");
  const wall = async (name, [w, h]) => {
    const p = await browser.newPage({ viewport: { width: w, height: h } });
    await p.setContent(`<style>*{margin:0}svg{display:block}</style>` + svg.replace("<svg ", `<svg width="${w}" height="${h}" `));
    await p.screenshot({ path: path.join(work, name + ".png") });
    await p.close();
  };
  await Promise.all([wall("wall", [512, 512]), ...todo.map(n => wall(n, scenes[n].size))]);
  const p = await browser.newPage({ viewport: { width: 900, height: 1400 } });
  await p.goto("file://" + path.join(here, "art.html"));
  for (const e of await p.locator("[id]:not(defs *)").all()) await e.screenshot({ path: path.join(work, (await e.getAttribute("id")) + ".png"), omitBackground: true });
  await p.close();
  for (const f of fs.readdirSync(path.join(win, "ui/apps")).filter(f => f.endsWith(".png"))) fs.copyFileSync(path.join(win, "ui/apps", f), path.join(work, f));
}

/** Our windows as small pictures, for previews. */
async function windows() {
  const port = server.address().port;
  for (const [n, url] of Object.entries({ "win-files": "files/", "win-disk": "files/", "win-apps": "files/?at=C:\\Users\\sample\\Pictures", "win-view": "viewer/", "win-tasks": "settings/?page=general" })) {
    const p = await browser.newPage({ viewport: { width: 880, height: 550 }, colorScheme: "dark", locale: "en-US" });
    await p.goto(`http://127.0.0.1:${port}/${url}`);
    await p.waitForTimeout(900);
    if (n === "win-disk") { await p.locator("#nav .row", { hasText: "This PC" }).click(); await p.waitForTimeout(900); }
    await p.screenshot({ path: path.join(work, n + ".png") });
    await p.close();
  }
}

/** Builds a part with its scenes and returns its program. */
const built = {};
function build(part) {
  if (built[part]) return built[part];
  const cross = process.platform === "win32" ? [] : ["--target", "x86_64-pc-windows-gnu"];
  const log = execFileSync("cargo", ["build", "--release", "--features", "shots", "--message-format", "json", ...cross], { cwd: path.join(win, part), maxBuffer: 1 << 28, stdio: ["ignore", "pipe", "inherit"] }).toString();
  return built[part] = log.split("\n").filter(Boolean).map(l => JSON.parse(l)).findLast(m => m.executable).executable;
}
/** The island takes the folder and the scene, every other part `--film` before them. */
function film(part, scene, s) {
  const exe = build(part), a = [...(part === "island" ? [] : ["--film"]), ".", scene], o = { cwd: work, stdio: ["ignore", "inherit", "inherit"] };
  const only = stills && { ULTRA_FRAMES: String(Math.ceil((s.for ?? 0) * FPS) + 2) };
  const r = process.platform === "win32" ? spawnSync(exe, a, { ...o, env: { ...process.env, ...only } })
    // Wine stumbles over many variables of the shell.
    : spawnSync("xvfb-run", ["-a", "wine", exe, ...a], { ...o, env: { PATH: process.env.PATH, HOME: process.env.HOME, LANG: "C.UTF-8", WINEDEBUG: "-all", ...only, ...(process.env.WINEPREFIX && { WINEPREFIX: process.env.WINEPREFIX }) } });
  if (r.status !== 0) throw new Error(`${part}: the scene "${scene}" ended with ${r.status}`);
}

const pack = to => ["-c:v", "libwebp_anim", "-quality", "82", "-compression_level", "5", "-loop", "0", to];
const target = name => stills ? path.join(out, "stills", name + ".png") : path.join(out, name + ".webp");
const last = (s, graph) => stills ? [graph + `,select='gte(t,${s.for ?? 0})'`, ["-frames:v", "1", "-update", "1"]] : [graph, null];

function native(name, s) {
  for (const [part, scene] of s.native) film(part, scene, s);
  const size = s.size.join("x"), raw = f => ["-f", "rawvideo", "-pix_fmt", "bgra", "-s", size, "-r", FPS, "-i", path.join(work, f + ".bgra")];
  let graph = "", from = "[0]";
  s.native.forEach((_, i) => { graph += `${i ? ";" : ""}${from}[${i + 1}]overlay=alpha=premultiplied:shortest=1:format=rgb[v${i}]`; from = `[v${i}]`; });
  const [end, one] = last(s, `${from}format=${stills ? "rgb24" : "yuv420p"}`);
  execFileSync("ffmpeg", ["-v", "error", "-y", "-loop", "1", "-framerate", FPS, "-i", path.join(work, name + ".png"), ...s.native.flatMap(n => raw(n[2])), "-filter_complex", `${graph};${end}`, ...(one ? [...one, target(name)] : pack(target(name)))].map(String), { stdio: "inherit" });
  for (const n of s.native) fs.rmSync(path.join(work, n[2] + ".bgra"), { force: true });
}

async function page(name, s) {
  const [graph, one] = last(s, "format=" + (stills ? "rgb24" : "yuv420p"));
  const pipe = spawn("ffmpeg", ["-v", "error", "-y", "-f", "image2pipe", "-c:v", "png", "-framerate", FPS, "-i", "-", "-vf", `scale=${s.size.join(":")},${graph}`, ...(one ? [...one, target(name)] : pack(target(name)))].map(String), { stdio: ["pipe", "inherit", "inherit"] });
  const done = new Promise((ok, no) => pipe.on("close", c => c ? no(new Error("ffmpeg: " + c)) : ok()));
  pipe.stdin.on("error", () => {});
  const shoot = await Shoot.open(browser, server.address().port, s, b => new Promise(r => pipe.stdin.write(b, r)));
  await s.play(shoot);
  await shoot.page.close();
  pipe.stdin.end();
  await done;
}

fs.mkdirSync(path.dirname(target("x")), { recursive: true });
const server = await serve(root, here);
await Promise.all([art(), windows()]);
for (const name of todo) {
  const s = scenes[name], began = Date.now();
  if (s.native) native(name, s); else await page(name, s);
  console.log(`${path.relative(process.cwd(), target(name))}  ${(fs.statSync(target(name)).size / 1e6).toFixed(1)} MB  ${((Date.now() - began) / 1000).toFixed(0)} s`);
}
await browser.close();
server.close();
// A picture that the README asks for and nobody made would be a hole in the page.
for (const [, n] of fs.readFileSync(path.join(root, "README.md"), "utf8").matchAll(/docs\/media\/([\w-]+)\.webp/g)) if (!scenes[n]) console.error(`README.md shows "${n}", which is not in scenes.mjs`);
