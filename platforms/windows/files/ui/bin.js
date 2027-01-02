"use strict";
// The Recycle Bin: a small overview of what it holds, and the files below it.

/** What takes the space, in a fixed order so each keeps its colour. */
const BINKINDS = ["folders", "media", "docs", "archives", "programs", "others"];
const BINEXT = Object.fromEntries(Object.entries({
  media: "jpg jpeg png gif webp bmp heic avif tif tiff psd raw cr2 nef arw dng svg ico mp4 mov mkv avi webm m4v wmv mp3 m4a flac wav ogg aac opus",
  docs: "pdf doc docx odt rtf txt md xls xlsx ods csv ppt pptx odp pages numbers key epub html htm json xml",
  archives: "zip 7z rar tar gz xz bz2 tgz iso img cab",
  programs: "exe msi msix appx lnk url bat cmd ps1 jar dll apk",
}).flatMap(([k, l]) => l.split(" ").map(e => ["." + e, k])));
const binKind = i => i.d ? "folders" : BINEXT[ext(i.n)] ?? "others";
const DAYS = 14;

/** The items of the bin; what is known about its drives stays in `loadBin.drives`. */
async function loadBin() {
  const b = await backend.call("bin_list");
  loadBin.drives = b.drives;
  const l = b.items.map(i => ({ ...i, k: i.p, bin: true, c: i.t, h: false, l: false }));
  await learnKinds(l);
  return l;
}
const binDirs = () => (loadBin.drives ?? []).map(d => d.dir);

/** The part above the files. Made once for the page; `draw` changes it in place, so everything in it moves to its new size. */
function binPart() {
  const kpi = (k, more) => { const value = el("strong"), sub = el("small"); return { value, sub, el: el(more ? "button" : "div", { class: "card kpi", ...more }, el("span", {}, tr(k)), value, sub) }; };
  const size = kpi("binSize"), number = kpi("binNumber"), free = kpi("binFree");
  const most = kpi("binMost", { title: tr("show"), onclick: () => { const i = view.items.indexOf(most.it); if (i >= 0) select(i); } });
  const disk = el("span", { class: "disk" }, el("i"), el("i"));
  size.el.append(disk);
  const parts = Object.fromEntries(BINKINDS.map(k => [k, el("i", { "data-kind": k, onclick: () => only(k) })]));
  const keys = Object.fromEntries(BINKINDS.map(k => [k, el("button", { "data-kind": k, "aria-pressed": "false", onclick: () => only(k) }, el("i"), el("span", {}, tr("bk_" + k)), el("b"))]));
  const days = Array.from({ length: DAYS }, () => el("span", {}, el("i")));
  const oldest = el("small"), chart = el("div", { class: "days", role: "img" }, ...days);
  const charts = el("div", { class: "charts" },
    el("div", { class: "card chart" }, el("h3", {}, tr("binWhat")), el("div", { class: "stack" }, ...Object.values(parts)), el("div", { class: "keys" }, ...Object.values(keys))),
    el("div", { class: "card chart" }, el("h3", {}, tr("binWhen", DAYS), oldest), chart, el("div", { class: "axis" }, el("span"), el("span", {}, tr("today")))));
  const back = el("button", { class: "gbtn", onclick: () => putBack(chosen().length ? chosen() : view.all, !chosen().length) }), away = el("button", { class: "gbtn red", onclick: () => chosen().length ? erase(chosen()) : emptyBin() });
  const note = el("span"), all = el("button", { class: "all", onclick: () => only(null) }, icon("cross"));
  const head = el("div", { class: "binhead" }, el("div", { class: "kpis" }, size.el, number.el, free.el, most.el), charts, el("div", { class: "binbar" }, el("h2", {}, note, all), back, away));
  const only = k => { const v = view; v.only = v.only === k ? null : k; tab().sel.clear(); arrange(v); v.files.box.scrollTop = 0; foot(); };
  const sum = l => l.reduce((n, i) => n + i.s, 0);
  const share = x => x ? (x < .001 ? "< 0,1" : (x * 100).toLocaleString(lang(), { maximumFractionDigits: x < .1 ? 1 : 0 })).replace(",", sk() ? "," : ".") + " %" : "0 %";
  const draw = v => {
    const l = v.all, total = sum(l), dirs = l.filter(i => i.d).length;
    // The drives that matter: those with something in their bin, or the first one.
    const mine = d => sum(l.filter(i => under(i.p, d.dir))), full = (loadBin.drives ?? []).map(d => ({ ...d, bin: mine(d) })), on = full.filter(d => d.bin), ds = on.length ? on : full.slice(0, 1);
    const space = ds.reduce((n, d) => n + d.total, 0), left = ds.reduce((n, d) => n + d.free, 0), name = ds.map(d => d.path.slice(0, 2)).join(" + ");
    size.value.textContent = bytes(total);
    size.sub.textContent = space ? share(total / space) + " " + tr("binShare", name) : "";
    disk.hidden = !space;
    disk.children[0].style.width = space ? Math.max(0, 1 - (left + total) / space) * 100 + "%" : 0;
    disk.children[1].style.width = space && total ? `max(3px, ${total / space * 100}%)` : 0;
    size.el.dataset.tip = ds.map(d => `${d.path.slice(0, 2)}  ${tr("binHere", bytes(d.bin))}, ${tr("free", bytes(d.free))}${bytes(d.total)}`).join("\n");
    number.value.textContent = l.length.toLocaleString(lang());
    number.sub.textContent = [[l.length - dirs, "file"], [dirs, "dir"]].filter(n => n[0]).map(([n, k]) => tr(k + (n === 1 ? 1 : n < 5 ? 2 : 5), n.toLocaleString(lang()))).join("  ·  ");
    free.value.textContent = bytes(left + total);
    free.sub.textContent = tr("binNow", bytes(left));
    const top = most.it = l.reduce((a, b) => !a || b.s > a.s ? b : a, null);
    most.value.textContent = top ? bytes(top.s) : "–";
    most.sub.textContent = top?.n ?? "";
    most.el.disabled = !top;
    for (const k of BINKINDS) {
      const of = l.filter(i => binKind(i) === k), s = sum(of), none = !of.length;
      parts[k].style.flexGrow = total ? s / total : 0;
      parts[k].hidden = keys[k].hidden = none;
      keys[k].lastChild.textContent = bytes(s);
      keys[k].setAttribute("aria-pressed", String(v.only === k));
      parts[k].dataset.tip = keys[k].dataset.tip = `${tr("bk_" + k)}: ${bytes(s)} · ${count(of.length)}`;
    }
    charts.classList.toggle("picked", !!v.only);
    for (const e of [...Object.values(parts), ...Object.values(keys)]) e.classList.toggle("on", e.dataset.kind === v.only);
    const now = midnight(), day = i => Math.round((now - midnight(i.t)) / 864e5), per = days.map((_, n) => l.filter(i => day(i) === DAYS - 1 - n)), sizes = per.map(sum), high = Math.max(...sizes, 1);
    days.forEach((e, n) => {
      const d = new Date(now); d.setDate(d.getDate() - (DAYS - 1 - n));
      e.firstChild.style.height = per[n].length ? Math.max(6, sizes[n] / high * 100) + "%" : "0%";
      e.dataset.tip = `${d.toLocaleDateString(lang(), { day: "numeric", month: "long" })}: ${per[n].length ? bytes(sizes[n]) + " · " + count(per[n].length) : tr("binNone")}`;
      if (!n) charts.querySelector(".axis").firstChild.textContent = d.toLocaleDateString(lang(), { day: "numeric", month: "short" });
    });
    chart.setAttribute("aria-label", days.map(e => e.dataset.tip).join("; "));
    const old = l.reduce((a, i) => Math.min(a, i.t), Infinity);
    oldest.textContent = l.length ? tr("binOldest", new Date(old).toLocaleDateString(lang(), { day: "numeric", month: "short", year: "numeric" })) : "";
    head.classList.toggle("bare", !l.length);
    buttons(v);
  };
  /** What the buttons do depends on what is selected. */
  const buttons = v => {
    const n = chosen().length, some = n ? ` (${n.toLocaleString(lang())})` : "";
    note.textContent = v.only ? tr("bk_" + v.only) : tr("binFiles");
    all.hidden = !v.only;
    all.title = tr("all");
    back.textContent = n ? tr("putBack") + some : tr("putBackAll");
    away.textContent = n ? tr("eraseIt") + some : tr("emptyBin") + "…";
    back.disabled = away.disabled = !v.all.length;
  };
  // A bubble at once; the one for long names waits.
  head.addEventListener("pointerover", e => {
    const t = e.target.closest("[data-tip]"), b = $("tip");
    e.stopPropagation();
    hideTip();
    if (!t?.dataset.tip) return;
    b.textContent = t.dataset.tip;
    const r = t.getBoundingClientRect(), w = b.offsetWidth, h = b.offsetHeight;
    b.style.left = Math.max(12, Math.min(innerWidth - w - 12, r.left + r.width / 2 - w / 2)) + "px";
    b.style.top = (r.top - h - 6 < 8 ? r.bottom + 6 : r.top - h - 6) + "px";
    b.classList.add("on");
  });
  head.addEventListener("pointerleave", hideTip);
  return { el: head, draw, buttons };
}

const called = l => l.length === 1 ? l[0].n : count(l.length);
/** Work in the bin with its progress. Asks who is in the way when something is held. */
async function binWork(call, l, text) {
  const id = Date.now() % 1e9 * 2 + (jobs++ % 2), b = island(tr(text, called(l)), () => backend.call("stop", { id })), paths = l.map(i => i.p);
  running.set(id, b);
  const over = () => { running.delete(id); b.end(); };
  try { return await backend.call(call, { id, paths }) ?? true; } catch (e) {
    over();
    const again = await inTheWay(e, paths);
    if (again === null) fail(e);
    if (!again) return null;
    const now = new Set((await backend.call("bin_list")).items.map(i => i.p)), left = l.filter(i => now.has(i.p));
    return left.length ? binWork(call, left, text) : null;
  } finally { over(); await refresh(); }
}
const mineIn = (l, paths) => l.filter(i => paths.includes(i.p));
/** Back to where they were. `ask_` for the whole bin, as it spreads files over many folders. */
const putBack = (l, ask_) => l.length && single(l.map(i => i.p), async paths => {
  l = mineIn(l, paths);
  if (ask_ && l.length > 1 && !await ask({ picture: el("span", { class: "sign big" }, icon("undo")), title: tr("putBackQ"), text: tr("putBackText", count(l.length)), buttons: [{ key: null, text: tr("cancel") }, { key: "yes", text: tr("putBack"), main: true }] })) return;
  const done = await binWork("bin_restore", l, "puttingBack");
  if (!done?.length) return;
  const dir = parentOf(done[0]), one = done.every(p => same(parentOf(p), dir));
  toast(tr("gotBack", called(l)), one ? [tr("show"), async () => { await go(dir); selectPaths(done); }] : [tr("undo"), undo]);
});
const erase = l => l.length && single(l.map(i => i.p), async paths => {
  l = mineIn(l, paths);
  const ok = await ask({ picture: el("span", { class: "pic" }, thing(l[0], 64)), title: tr("deleteQ"), text: tr("eraseText", called(l)), buttons: [{ key: null, text: tr("cancel") }, { key: "yes", text: tr("del"), red: true, main: true }] });
  if (ok && await binWork("bin_delete", l, "deleting")) toast(tr("erased", called(l)));
});
/** The quick emptying has a panel of its own, which asks first. */
const emptyBin = () => backend.call("bin_empty").catch(fail);

const binMenu = l => [
  { icon: "undo", text: tr("putBack"), act: () => putBack(l) },
  l.length === 1 && { icon: "eye", text: tr("preview"), note: sk() ? "Medzera" : "Space", act: () => preview(l[0]) },
  { icon: "link", text: tr("copyWas"), note: "Ctrl+Shift+C", act: () => copyPath(l) },
  null,
  { icon: "trash", text: tr("eraseIt"), note: "Del", red: true, act: () => erase(l) },
].filter(x => x !== false);
