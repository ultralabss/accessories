// Puts CodeMirror and `editor.js` into one file for the page, and the licences of what is in it beside it:
// npm ci && npm run build
import { build } from "esbuild";
import { readFileSync, writeFileSync } from "node:fs";
const r = await build({ entryPoints: ["editor.js"], bundle: true, minify: true, format: "iife", target: "chrome110", outfile: "../ui/editor.js", legalComments: "none", metafile: true, banner: { js: "// Made by ../editor/build.mjs from CodeMirror (MIT) and ../editor/editor.js. Do not edit." } });
const names = [...new Set(Object.keys(r.metafile.inputs).map(p => /node_modules\/((?:@[^/]+\/)?[^/]+)/.exec(p)?.[1]).filter(Boolean))].sort();
const by = new Map();
for (const n of names) {
  const p = JSON.parse(readFileSync(`node_modules/${n}/package.json`, "utf8")), l = readFileSync(`node_modules/${n}/LICENSE`, "utf8").trim();
  if (p.license !== "MIT") throw new Error(`${n}: ${p.license}`);
  by.set(l, [...(by.get(l) ?? []), `${n} ${p.version}`]);
}
writeFileSync("../THIRD-PARTY.md", `## CodeMirror\n\nThe editor in Ultra Text, https://codemirror.net\n\n` + [...by].map(([l, n]) => `${n.join(", ")}\n\n${l}\n`).join("\n"));
