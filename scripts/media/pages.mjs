/* Our pages in the animations of the README. Chromium shows them in a window over the wallpaper, on their sample data,
   and time only passes from picture to picture, so every animation of the page is caught whole. */
import fs from "node:fs";
import http from "node:http";
import path from "node:path";

const TYPES = { html: "text/html", js: "text/javascript", css: "text/css", svg: "image/svg+xml", png: "image/png", woff2: "font/woff2" };
export const FPS = 30;

/** Our own words in place of those of the sample data, which is Slovak and names programs of others. */
const WORDS = {
  "Zmluva o spolupráci 2027.pdf": "Contract 2027.pdf", "Logo Ultra Labs.png": "Aurora.png", "ultra-setup.exe": "setup.exe", "Výpis z účtu december.pdf": "Statement December.pdf", "fotky-vianoce.zip": "Holiday photos.zip",
  "Prezentácia pre klienta.pptx": "Slides.pptx", "song demo v3.mp3": "Demo v3.mp3", "poznámky.txt": "Notes.txt", "Rozpočet.xlsx": "Budget.xlsx", "Veľmi dlhý názov súboru, ktorý sa nikam nezmestí, lebo ho niekto stiahol z webu (1) (2).docx": "Travel plan.docx",
  "Fonty": "Fonts", "Projekty": "Projects", "Faktúry": "Invoices", "Škola": "School", "Zoznam úloh.md": "To do.md", "Riot Games": "Games", "VALORANT": "Racing", "\"Hry\"": "\"Games\"", "KINGSTON": "USB", "iCloud Drive": "Cloud", "Ubuntu": "Linux",
  "hory.svg,jazero.svg,les.svg,mesto.svg,film.webm,IMG_2041.heic,plaz.svg,portret.svg": "Aurora.svg,Dunes.svg,Lake.svg,Peaks.svg,Dusk.svg,Shore.svg", "hory.svg": "Aurora.svg",
  "Textový dokument": "Text document", "Aplikácia": "Application", "Obrázok JPG": "JPG picture", "Dokument PDF": "PDF document", "\"Súbor \" + e.slice(1).toUpperCase()": "e.slice(1).toUpperCase() + \" file\"",
  "AMD Ryzen 7 7800X3D 8-Core Processor": "8 cores, 4.2 GHz", "NVIDIA GeForce RTX 4070": "12 GB",
  "Faktúra č. 2026-118": "Invoice 2026-118", "Dodávateľ: Kaviareň Pod lipou": "From: The Corner Café", "Káva zrnková 1 kg": "Coffee beans 1 kg", "Čaj zelený 100 g": "Green tea 100 g", "Spolu 25,30": "Total 25.30", "18,90": "18.90", "6,40": "6.40",
  "Snímka 2026-12-30 o 03.20.11.png": "Screenshot 2026-12-28.png",
};
/** Landscapes for the viewer and the pictures. */
function land(name) {
  const h = 185 + [...name].reduce((a, c) => (a * 31 + c.charCodeAt(0)) % 110, 7), r = n => ((Math.sin(h * 12.9 + n * 78.2) * 43758.5) % 1 + 1) % 1;
  const ridge = (y, d) => `M0 ${y}` + Array.from({ length: 9 }, (_, i) => `Q${i * 200 + 100} ${y - d * r(y + i)} ${i * 200 + 200} ${y - d * .4 * r(y + i + .5)}`).join("") + "V1000H0z";
  return `<svg xmlns="http://www.w3.org/2000/svg" width="1600" height="1000" viewBox="0 0 1600 1000"><defs><linearGradient id="s" x2="0" y2="1"><stop stop-color="hsl(${h} 62% 30%)"/><stop offset=".62" stop-color="hsl(${(h + 60) % 360} 78% 66%)"/><stop offset="1" stop-color="hsl(${(h + 95) % 360} 90% 78%)"/></linearGradient></defs><rect width="1600" height="1000" fill="url(#s)"/><circle cx="${400 + 800 * r(1)}" cy="${300 + 160 * r(2)}" r="${70 + 60 * r(3)}" fill="#fff4d6" opacity=".92"/>${[[640, 260, 34], [760, 220, 25], [880, 160, 16]].map(([y, d, l], i) => `<path d="${ridge(y, d)}" fill="hsl(${(h + 20 * i) % 360} 48% ${l}%)"/>`).join("")}</svg>`;
}

export async function serve(root, here) {
  const win = path.join(root, "platforms/windows");
  const server = http.createServer((q, a) => {
    const [, part, ...rest] = decodeURIComponent(new URL(q.url, "http://x").pathname).split("/"), n = rest.join("/");
    const send = (b, x) => { a.setHeader("Content-Type", TYPES[x] ?? ""); a.end(b); };
    if (part === "stage") return send(fs.readFileSync(path.join(here, "stage.html")), "html");
    if (part === "wall.svg") return send(fs.readFileSync(path.join(here, "wall.svg")), "svg");
    if (n.startsWith("sample/")) return send(land(n.slice(7)), "svg");
    // The parts of a program lie in several folders, as in the program itself.
    const f = [`${part}/ui`, "files/ui", "settings/ui", "settings/ui/font"].map(d => path.join(win, d, path.basename(n) || "index.html")).find(p => fs.existsSync(p));
    if (!f) { a.statusCode = 404; return a.end(); }
    let b = fs.readFileSync(f);
    if (/^(backend|bridge)\.js$/.test(path.basename(f))) {
      b = b.toString();
      for (const [from, to] of Object.entries(WORDS)) b = b.replaceAll(from, to);
    }
    send(b, f.split(".").pop());
  });
  await new Promise(r => server.listen(0, "127.0.0.1", r));
  return server;
}

/** A page in its window on the stage. `url` is `<part>/?…`, `at` the window in the dips of the stage. */
export class Shoot {
  constructor(page, take) { Object.assign(this, { page, take, x: 0, y: 0 }); }
  static async open(browser, port, { size, zoom = 1.4, url, at }, take) {
    const page = await browser.newPage({ viewport: { width: Math.round(size[0] / zoom), height: Math.round(size[1] / zoom) }, deviceScaleFactor: zoom, colorScheme: "dark", locale: "en-US" });
    page.on("pageerror", e => console.error(url, e.message));
    await page.clock.install({ time: new Date("2026-12-28T20:51:00") });
    await page.goto(`http://127.0.0.1:${port}/stage/?${new URLSearchParams({ url: "/" + url, at: at.join() })}`);
    const s = new Shoot(page, take);
    s.in = page.frames().find(f => f !== page.mainFrame());
    s.at = at;
    [s.x, s.y] = [at[0] + at[2] * .62, at[1] + at[3] * .7];
    await page.clock.pauseAt(new Date("2026-12-28T20:51:02"));
    // It starts at rest.
    for (let i = 0; i < 50; i++) await s.pass(1000 / FPS);
    await s.arrow();
    return s;
  }
  /** Lets time pass, for scripts and for everything the page animates. */
  async pass(ms) {
    await this.page.clock.runFor(ms);
    for (const f of this.page.frames()) await f.evaluate(ms => {
      const seen = window.__seen ??= new WeakMap();
      for (const a of document.getAnimations()) {
        if (!seen.has(a)) { a.pause(); seen.set(a, 0); a.currentTime ??= 0; }
        const t = seen.get(a) + ms, end = a.effect?.getComputedTiming().endTime ?? 0;
        seen.set(a, t);
        if (t >= end && end !== Infinity) { try { a.finish(); } catch {} } else a.currentTime = t;
      }
    }, ms);
  }
  arrow() { return this.page.evaluate(([x, y]) => { document.querySelector("#arrow").style.transform = `translate(${x}px,${y}px)`; }, [this.x, this.y]); }
  async frame() { await this.pass(1000 / FPS); await this.arrow(); await this.take(await this.page.screenshot()); }
  async wait(s) { for (let i = 0; i < Math.round(s * FPS); i++) await this.frame(); }
  /** To an element of the page, or to a place in the window in dips. */
  async to(what, s = .5) {
    let to = what;
    if (!Array.isArray(what)) { const b = await (typeof what === "string" ? this.in.locator(what).first() : what).boundingBox(); to = [b.x + b.width / 2, b.y + b.height / 2]; }
    else to = [this.at[0] + what[0], this.at[1] + what[1]];
    const from = [this.x, this.y], n = Math.round(s * FPS);
    for (let i = 1; i <= n; i++) {
      const k = i / n, e = k ** 3 * (k * (k * 6 - 15) + 10);
      [this.x, this.y] = [0, 1].map(j => from[j] + (to[j] - from[j]) * e);
      await this.page.mouse.move(this.x, this.y);
      await this.frame();
    }
  }
  async click(what, { s, n = 1 } = {}) {
    await this.to(what, s);
    for (let i = 0; i < n; i++) { await this.page.mouse.down({ clickCount: i + 1 }); await this.frame(); await this.page.mouse.up({ clickCount: i + 1 }); await this.frame(); }
  }
  async drag(a, b, s = .7) { await this.to(a); await this.page.mouse.down(); await this.to(b, s); await this.page.mouse.up(); await this.frame(); }
  async key(k) { await this.page.keyboard.press(k); await this.frame(); }
  async type(t, s = .09) { for (const c of t) { await this.page.keyboard.type(c); await this.wait(s); } }
}
