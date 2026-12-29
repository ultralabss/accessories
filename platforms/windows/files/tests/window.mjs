// The real program on Windows, without a window appearing: node tests/window.mjs <UltraAccessories.exe>
// Reads only, and prints numbers instead of names.
import { spawn } from "node:child_process";
const app = spawn(process.argv[2], ["--files", "downloads"], { env: { ...process.env, ULTRA_FILES_QUIET: "1", WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=9341" } });
const sleep = ms => new Promise(r => setTimeout(r, ms));
const begin = Date.now();
let list;
setTimeout(() => { console.log("too long", JSON.stringify(list?.map(p => [p.type, p.url]))); app.kill(); process.exit(2); }, 60000).unref();
let page;
while (!page) { await sleep(100); page = await fetch("http://127.0.0.1:9341/json").then(r => r.json()).then(l => (list = l).find(p => p.type === "page" && /tauri\.localhost/.test(p.url)), () => null); }
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((r, e) => { ws.onopen = r; ws.onerror = e; });
let n = 0;
const wait = new Map(), said = [];
let pages = 0;
ws.onmessage = m => { const d = JSON.parse(m.data); if (d.id) wait.get(d.id)?.(d); else if (d.method === "Page.frameNavigated") pages++; else if (d.method === "Runtime.exceptionThrown") said.push(d.params.exceptionDetails.exception?.description ?? d.params.exceptionDetails.text); else if (d.method === "Log.entryAdded") said.push(d.params.entry.text + " " + decodeURIComponent(d.params.entry.url ?? "").replace(/^.*(\.[^.\\/?]*)(\?.*)?$/, "$1 $2")); };
const send = (method, params = {}) => new Promise(r => { wait.set(++n, r); ws.send(JSON.stringify({ id: n, method, params })); });
const js = async s => { const r = await send("Runtime.evaluate", { expression: `(async () => { ${s} })()`, awaitPromise: true, returnByValue: true }); if (r.result?.exceptionDetails) return "threw " + (r.result.exceptionDetails.exception?.description ?? r.result.exceptionDetails.text); return r.result?.result?.value ?? r.result?.exceptionDetails?.exception?.description ?? r; };
await send("Runtime.enable");
await send("Log.enable");
await send("Page.enable");
await sleep(2000);
const ready = "for (let i = 0; i < 200 && !(typeof view !== 'undefined' && view); i++) await new Promise(r => setTimeout(r, 50)); await new Promise(r => setTimeout(r, 1500));";
const pictures = "[...document.querySelectorAll('#stage img')].reduce((a, i) => (a[i.complete && i.naturalWidth ? 'shown' : 'missing']++, a), { shown: 0, missing: 0, icons: document.querySelectorAll('.noicon').length })";
console.log("first page after ms", Date.now() - begin);
console.log("downloads", JSON.stringify(await js(`${ready} return { at: view.at === KNOWN.find(k => k.id === 'downloads').path, items: view.items.length, error: view.el.className, glass: S.glass, lights: document.documentElement.dataset.lights, side: document.querySelectorAll('#nav .row').length, drives: side.drives.length, others: side.others.map(o => o.kind), pictures: ${pictures} }`)));
for (const at of ["home", "recents", "apps", "pc"]) console.log(at, JSON.stringify(await js(`const t = performance.now(); await go('${at}'); const ms = Math.round(performance.now() - t); await new Promise(r => setTimeout(r, 2500)); return { ms, error: view.el.className, items: view.items.length, removable: view.items.filter(i => i.remove).length, pictures: ${pictures}, facts: document.querySelectorAll('.fact').length, toast: document.querySelector('#toast.on')?.textContent }`)));
// A picture from the program makes the canvas unreadable, so "SecurityError" says that the wallpaper is in it.
console.log("glass", JSON.stringify(await js("const c = document.querySelector('#wall canvas'), read = () => { try { c.getContext('2d').getImageData(0, 0, 1, 1); return 'no picture'; } catch (e) { return e.name; } }; return { glass: S.glass, own: document.documentElement.hasAttribute('data-wall'), height: c.height, moved: c.style.transform, canvas: read(), call: await backend.call('wall').then(w => ({ how: w.how, screen: w.screen, at: w.at, path: !!w.path }), String) }")));
console.log("drop events", JSON.stringify(await js("return !!window.__TAURI__.webview")));
console.log("page loaded again", pages);
const whole = await js("return view.items !== undefined");
console.log("errors", JSON.stringify(said));
await js("backend.close()");
await sleep(1500);
console.log("ended by itself", app.exitCode !== null);
if (app.exitCode === null) app.kill();
process.exit(whole === true ? 0 : 1);
