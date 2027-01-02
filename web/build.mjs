// Builds the whole site into dist/. `node build.mjs dev` also serves it on 127.0.0.1:3518 and builds again after a change.
import { build as bundle } from "esbuild";
import { cpSync, mkdirSync, readdirSync, rmSync, watch, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { CODES, LANGS } from "./src/langs.mjs";

const root = dirname(fileURLToPath(import.meta.url)), out = join(root, "dist"), mode = process.argv[2], dev = mode === "dev" || mode === "rebuild"; // "rebuild": the dev build again after a change, without a second server
// The wishlist form is on the download page only where a service takes it: in the dev server (a mock) or when both are set (see README.md).
const { WISHLIST_API, TURNSTILE_SITEKEY } = process.env;
const wishlist = dev ? { api: "/api/wishlist-mock", sitekey: "", fake: true } : WISHLIST_API && TURNSTILE_SITEKEY ? { api: WISHLIST_API, sitekey: TURNSTILE_SITEKEY, fake: false } : null;
// The same policy as in README.md, so that a break shows while developing. Turnstile and the wishlist service are added only where the form is live.
const CSP = (wl => ["default-src 'self'", `script-src 'self' 'wasm-unsafe-eval'${wl && !wl.fake ? " https://challenges.cloudflare.com" : ""}`, "style-src 'self'", "img-src 'self' data: blob:", "media-src 'self' blob:", "font-src 'self'", `connect-src 'self' blob:${wl && !wl.fake ? " " + new URL(wl.api).origin : ""}`, ...(wl && !wl.fake ? ["frame-src https://challenges.cloudflare.com"] : []), "object-src 'none'", "base-uri 'none'", "form-action 'none'", "frame-ancestors 'none'"].join("; "))(wishlist);

// nginx reads this to send a first-time visitor to the language of the country Cloudflare says they are in (see nginx.conf).
// Only the countries of the languages that are not English; English is the page at /. The cookie is checked against the known codes, so nothing else can get into a redirect.
const geo = () => `# Made by build.mjs from src/langs.mjs. Do not edit.
map $http_cf_ipcountry $geo_lang {
  default "";
${LANGS.filter(l => l.code !== "en").flatMap(l => l.countries.map(c => `  ${c} ${l.code};`)).join("\n")}
}
# The language the visitor chose on the site: the cookie ua-lang (a hyphen is not allowed in $cookie_ names, so it is read from the whole header).
map $http_cookie $cookie_lang {
  default "";
  "~*(?:^|;\\s*)ua-lang=(${CODES.join("|")})\\s*(?:;|$)" $1;
}
# A chosen language wins over the country; English stays on /.
map $cookie_lang $want_lang {
  "" $geo_lang;
  en "";
  default $cookie_lang;
}
`;

async function build() {
  rmSync(out, { recursive: true, force: true });
  mkdirSync(join(out, "assets"), { recursive: true });
  cpSync(join(root, "public"), out, { recursive: true });
  const made = await bundle({ entryPoints: { app: join(root, "src/main.js"), style: join(root, "src/style.css") }, bundle: true, splitting: true, format: "esm", target: "es2022", minify: true, legalComments: "linked", outdir: join(out, "assets"), entryNames: "[name]-[hash]", chunkNames: "[name]-[hash]", external: ["/fonts/*", "/media/*", "/img/*"], metafile: true, logLevel: "warning" });
  const names = Object.keys(made.metafile.outputs).map(f => f.split("/").pop());
  const pick = (n, e) => "/assets/" + names.find(f => f.startsWith(n + "-") && f.endsWith(e));
  const files = { js: pick("app", ".js"), css: pick("style", ".css") };
  const { pages } = await import("./src/html.mjs");
  for (const [path, html] of Object.entries(pages(files, { wishlist }))) { mkdirSync(dirname(join(out, path)), { recursive: true }); writeFileSync(join(out, path), html); }
  writeFileSync(join(out, "geo.conf"), geo());
  console.log("built", names.filter(n => !n.endsWith(".txt")).join(" "), "| wishlist", wishlist ? (wishlist.fake ? "mock" : wishlist.api) : "off");
  if (!dev && wishlist) console.log("the proxy must send this policy:\nContent-Security-Policy \"" + CSP + "\"");
}

await build();
if (mode === "dev") {
  const { createServer, request } = await import("node:http"), { spawn } = await import("node:child_process"), { createReadStream, existsSync, statSync } = await import("node:fs");
  const types = { html: "text/html; charset=utf-8", js: "text/javascript", css: "text/css", webp: "image/webp", png: "image/png", svg: "image/svg+xml", mp4: "video/mp4", woff2: "font/woff2", webmanifest: "application/manifest+json", xml: "application/xml", txt: "text/plain", glb: "model/gltf-binary", ico: "image/x-icon" };
  createServer((q, r) => {
    // the contact service, when it runs beside (see README.md)
    if (q.url === "/api/contact") return q.pipe(request({ host: "127.0.0.1", port: 3519, path: q.url, method: q.method, headers: q.headers }, a => { r.writeHead(a.statusCode, a.headers); a.pipe(r); }).on("error", () => r.writeHead(502).end()));
    // the wishlist service of Studio is not here: a stand-in that answers as it does (202 for a good body, 400 for a bad one)
    if (q.url === "/api/wishlist-mock" && q.method === "POST") {
      let raw = ""; q.on("data", c => { raw += c; if (raw.length > 4096) q.destroy(); });
      return q.on("end", () => {
        const want = ["email", "firstName", "lastName", "country", "source", "platform", "locale", "cfTurnstileToken", "website"];
        let b; try { b = JSON.parse(raw); } catch { b = null; }
        const good = b && typeof b === "object" && Object.keys(b).sort().join() === [...want].sort().join() && b.website === "" && /^[A-Z]{2}$/.test(b.country) && /^[^\s@]+@[^\s@]+$/.test(b.email);
        const bad = !good ? 400 : b.email.startsWith("fail") ? 503 : b.email.startsWith("many") ? 429 : 0;
        console.log("wishlist-mock", bad || 202, good ? `${b.country} ${b.source} ${b.platform} ${b.locale}` : "");
        r.writeHead(bad || 202, { "Content-Type": "application/json", "Cache-Control": "no-store" }).end(JSON.stringify(bad ? { s: "error", t: Date.now() } : { d: { ok: true }, s: "ok", t: Date.now() }));
      });
    }
    let f = join(out, decodeURIComponent(new URL(q.url, "http://x").pathname));
    if (!f.startsWith(out)) return r.writeHead(400).end();
    if (existsSync(f) && statSync(f).isDirectory()) f = join(f, "index.html");
    const ok = existsSync(f); if (!ok) f = join(out, "404.html");
    const size = statSync(f).size, h = { "Content-Type": types[f.split(".").pop()] ?? "application/octet-stream", "Accept-Ranges": "bytes", "Content-Security-Policy": CSP }, m = /bytes=(\d+)-(\d*)/.exec(q.headers.range ?? "");
    if (m) { const a = +m[1], b = m[2] ? +m[2] : size - 1; r.writeHead(206, { ...h, "Content-Range": `bytes ${a}-${b}/${size}`, "Content-Length": b - a + 1 }); return createReadStream(f, { start: a, end: b }).pipe(r); }
    r.writeHead(ok ? 200 : 404, { ...h, "Content-Length": size }); createReadStream(f).pipe(r);
  }).listen(+(process.env.PORT ?? 3518), "127.0.0.1", function () { console.log("http://127.0.0.1:" + this.address().port); });
  let wait; for (const d of ["src", "public", "content"]) watch(join(root, d), { recursive: true }, () => { clearTimeout(wait); wait = setTimeout(() => spawn(process.execPath, [join(root, "build.mjs"), "rebuild"],{ stdio: "inherit" }), 150); });
}
