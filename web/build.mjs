// Builds the whole site into dist/. `node build.mjs dev` also serves it on 127.0.0.1:3518 and builds again after a change.
import { build as bundle } from "esbuild";
import { cpSync, mkdirSync, readdirSync, rmSync, watch, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

// The same policy as in README.md, so that a break shows while developing.
const CSP = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self' data: blob:; media-src 'self' blob:; font-src 'self'; connect-src 'self' blob:; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";
const root = dirname(fileURLToPath(import.meta.url)), out = join(root, "dist"), dev = process.argv[2] === "dev";

async function build() {
  rmSync(out, { recursive: true, force: true });
  mkdirSync(join(out, "assets"), { recursive: true });
  cpSync(join(root, "public"), out, { recursive: true });
  const made = await bundle({ entryPoints: { app: join(root, "src/main.js"), style: join(root, "src/style.css") }, bundle: true, splitting: true, format: "esm", target: "es2022", minify: true, legalComments: "linked", outdir: join(out, "assets"), entryNames: "[name]-[hash]", chunkNames: "[name]-[hash]", external: ["/fonts/*", "/media/*", "/img/*"], metafile: true, logLevel: "warning" });
  const names = Object.keys(made.metafile.outputs).map(f => f.split("/").pop());
  const pick = (n, e) => "/assets/" + names.find(f => f.startsWith(n + "-") && f.endsWith(e));
  const files = { js: pick("app", ".js"), css: pick("style", ".css") };
  const { pages } = await import("./src/html.mjs");
  for (const [path, html] of Object.entries(pages(files))) { mkdirSync(dirname(join(out, path)), { recursive: true }); writeFileSync(join(out, path), html); }
  console.log("built", names.filter(n => !n.endsWith(".txt")).join(" "));
}

await build();
if (dev) {
  const { createServer, request } = await import("node:http"), { spawn } = await import("node:child_process"), { createReadStream, existsSync, statSync } = await import("node:fs");
  const types = { html: "text/html; charset=utf-8", js: "text/javascript", css: "text/css", webp: "image/webp", png: "image/png", svg: "image/svg+xml", mp4: "video/mp4", woff2: "font/woff2", webmanifest: "application/manifest+json", xml: "application/xml", txt: "text/plain", glb: "model/gltf-binary", ico: "image/x-icon" };
  createServer((q, r) => {
    // the contact service, when it runs beside (see README.md)
    if (q.url === "/api/contact") return q.pipe(request({ host: "127.0.0.1", port: 3519, path: q.url, method: q.method, headers: q.headers }, a => { r.writeHead(a.statusCode, a.headers); a.pipe(r); }).on("error", () => r.writeHead(502).end()));
    let f = join(out, decodeURIComponent(new URL(q.url, "http://x").pathname));
    if (!f.startsWith(out)) return r.writeHead(400).end();
    if (existsSync(f) && statSync(f).isDirectory()) f = join(f, "index.html");
    const ok = existsSync(f); if (!ok) f = join(out, "404.html");
    const size = statSync(f).size, h = { "Content-Type": types[f.split(".").pop()] ?? "application/octet-stream", "Accept-Ranges": "bytes", "Content-Security-Policy": CSP }, m = /bytes=(\d+)-(\d*)/.exec(q.headers.range ?? "");
    if (m) { const a = +m[1], b = m[2] ? +m[2] : size - 1; r.writeHead(206, { ...h, "Content-Range": `bytes ${a}-${b}/${size}`, "Content-Length": b - a + 1 }); return createReadStream(f, { start: a, end: b }).pipe(r); }
    r.writeHead(ok ? 200 : 404, { ...h, "Content-Length": size }); createReadStream(f).pipe(r);
  }).listen(3518, "127.0.0.1", () => console.log("http://127.0.0.1:3518"));
  let wait; for (const d of ["src", "public", "content"]) watch(join(root, d), { recursive: true }, () => { clearTimeout(wait); wait = setTimeout(() => spawn(process.execPath, [join(root, "build.mjs")], { stdio: "inherit" }), 150); });
}
