// Draws the icons of our own programs: `node make.mjs`, needs Playwright. The signs are Lucide icons (ISC).
import { createRequire } from "node:module";
import { dirname } from "node:path";
import { fileURLToPath } from "node:url";
const { chromium } = createRequire(import.meta.url)("playwright");
const here = dirname(fileURLToPath(import.meta.url));

// name: colours from the top to the bottom, sign, its colour
const APPS = {
  files: ["#52b6ff", "#0a63ea", `<path fill="#fff" stroke="none" d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/><path stroke="#1c7cf2" d="M7 15.4h10"/>`],
  tasks: ["#4a5160", "#14161c", `<path stroke="#3ee87a" d="M22 12h-2.48a2 2 0 0 0-1.93 1.46l-2.35 8.36a.25.25 0 0 1-.48 0L9.24 2.18a.25.25 0 0 0-.48 0l-2.35 8.36A2 2 0 0 1 4.49 12H2"/>`],
  settings: ["#b4bac6", "#626a79", `<path d="M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915"/><circle cx="12" cy="12" r="3"/>`],
  setup: ["#a98bff", "#5b2fe0", `<path d="M11.017 2.814a1 1 0 0 1 1.966 0l1.051 5.558a2 2 0 0 0 1.594 1.594l5.558 1.051a1 1 0 0 1 0 1.966l-5.558 1.051a2 2 0 0 0-1.594 1.594l-1.051 5.558a1 1 0 0 1-1.966 0l-1.051-5.558a2 2 0 0 0-1.594-1.594l-5.558-1.051a1 1 0 0 1 0-1.966l5.558-1.051a2 2 0 0 0 1.594-1.594z"/>`],
  view: ["#ffb04a", "#f0386b", `<rect x="3" y="3" width="18" height="18" rx="3"/><circle cx="8.8" cy="8.8" r="1.8"/><path d="m21 15-3.1-3.1a2 2 0 0 0-2.8 0L6 21"/>`],
  text: ["#7fe0a0", "#0f9d6b", `<path fill="#fff" stroke="none" d="M6 2a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8.4a2 2 0 0 0-.6-1.4l-4.4-4.4A2 2 0 0 0 13.6 2Z"/><path stroke="#12a06c" d="M8 9.5h4M8 13.5h8M8 17.5h5.5"/>`],
  shot: ["#3fe0c5", "#0a8f9b", `<path d="M3 8V6a3 3 0 0 1 3-3h2M16 3h2a3 3 0 0 1 3 3v2M21 16v2a3 3 0 0 1-3 3h-2M8 21H6a3 3 0 0 1-3-3v-2"/><circle cx="12" cy="12" r="3.6"/>`],
  drop: ["#5fe3ff", "#1583f0", `<circle cx="12" cy="13" r="1.6" fill="#fff"/><path d="M8.4 16.3a5 5 0 1 1 7.2 0M5.4 19a9 9 0 1 1 13.2 0"/>`],
};
const svg = ([top, low, sign]) => `<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256" viewBox="0 0 256 256">
<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop stop-color="${top}"/><stop offset="1" stop-color="${low}"/></linearGradient>
<linearGradient id="e" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#fff" stop-opacity=".55"/><stop offset=".35" stop-color="#fff" stop-opacity=".08"/><stop offset="1" stop-color="#fff" stop-opacity=".16"/></linearGradient>
<filter id="s" x="-20%" y="-20%" width="140%" height="150%"><feDropShadow dx="0" dy=".5" stdDeviation=".5" flood-opacity=".28"/></filter></defs>
<rect x="6" y="6" width="244" height="244" rx="58" fill="url(#g)"/><rect x="8" y="8" width="240" height="240" rx="56" fill="none" stroke="url(#e)" stroke-width="4"/>
<g transform="translate(56 56) scale(6)" fill="none" stroke="#fff" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" filter="url(#s)">${sign}</g></svg>`;

const b = await chromium.launch();
const p = await b.newPage({ viewport: { width: 256, height: 256 } });
for (const [name, app] of Object.entries(APPS)) {
  await p.setContent(`<style>*{margin:0;background:none}svg{display:block}</style>${svg(app)}`);
  await p.screenshot({ path: `${here}/${name}.png`, omitBackground: true });
}
await b.close();
