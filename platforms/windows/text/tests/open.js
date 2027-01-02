// The page in Chromium with the real answers of the program: `cargo build --example shape` first.
const { chromium } = require("playwright");
const { spawn } = require("node:child_process"), fs = require("node:fs"), http = require("node:http"), path = require("node:path"), readline = require("node:readline");
const { files } = require("./samples.js");
const ui = ["../ui", "../../files/ui", "../../settings/ui/font"].map(d => path.join(__dirname, d));
const TYPES = { html: "text/html; charset=utf-8", js: "text/javascript; charset=utf-8", css: "text/css; charset=utf-8" };

exports.start = async (scale = 1) => {
  const exe = path.join(process.env.CARGO_TARGET_DIR ?? path.join(__dirname, "../target"), "debug/examples/shape");
  const rust = spawn(exe, { stdio: ["pipe", "pipe", "inherit"] }), waits = [];
  readline.createInterface({ input: rust.stdout }).on("line", l => waits.shift()(JSON.parse(l)));
  const ask = (n, a) => new Promise(r => { waits.push(r); rust.stdin.write(JSON.stringify({ n, a }) + "\n"); });
  const server = http.createServer((q, a) => {
    const n = decodeURIComponent(new URL(q.url, "http://x").pathname.slice(1)) || "index.html", f = ui.map(d => path.join(d, n)).find(p => fs.existsSync(p));
    a.setHeader("Content-Type", TYPES[n.split(".").pop()] ?? "");
    if (!f) { a.statusCode = 404; return a.end(); }
    a.end(fs.readFileSync(f));
  }).listen(0);
  const browser = await chromium.launch();
  return {
    async page(query = "", { more = {}, session, drafts, size = [1080, 720], scheme = "dark" } = {}) {
      const c = await browser.newContext({ viewport: { width: size[0], height: size[1] }, deviceScaleFactor: scale, colorScheme: scheme, permissions: ["clipboard-read", "clipboard-write"] }), p = await c.newPage();
      p.errors = [];
      p.on("pageerror", e => p.errors.push(e.stack)); p.on("console", m => m.type() === "error" && !/404/.test(m.text()) && p.errors.push(m.text()));
      await p.exposeFunction("rust", ask);
      await p.addInitScript(([s, x, d]) => { window.SAMPLES = s; window.SESSION = x; window.DRAFTS = d; }, [{ ...files, ...more }, session, drafts]);
      await p.goto(`http://localhost:${server.address().port}/?lang=sk&${query}`);
      await p.waitForFunction(() => typeof shown !== "undefined" && shown && T && !document.fonts.loading);
      return p;
    },
    async end() { await browser.close(); server.close(); rust.stdin.end(); },
  };
};
