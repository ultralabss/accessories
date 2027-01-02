"use strict";
// Help with what Windows leaves to the user: who holds a file, what a removed program left, new versions of programs.

// Who holds it

const isHeld = e => String(e).startsWith("held|");
const drive_ = p => p.length <= 3;
/** Shows what holds `paths` and offers to close it. True: nothing holds them any more, or the user wants to try again anyway. */
async function holders(paths, { found, asked } = {}) {
  let l = found ?? await looking(paths);
  if (!l) return false;
  if (!l.length) { if (asked) toast(tr("notHeld", heldName(paths))); return !asked; }
  let gone = false;
  const list = el("div", { class: "lines" });
  const again = async () => {
    const next = await backend.call("held_by", { paths }).catch(() => l);
    if (gone) return;
    l = next;
    if (!l.length) return q.close("free");
    draw();
  };
  // Those that did not go when asked can be ended.
  const stays = new Set();
  const draw = () => glideHeight(list, () => list.replaceChildren(...l.map(h => {
    const force = stays.has(h.exe), b = el("button", { class: "gbtn" + (force ? " red" : ""), onclick: async () => {
      b.disabled = true;
      b.textContent = tr("closing");
      try {
        const ok = await backend.call("close_program", { exe: h.exe, processes: h.processes, force });
        if (!ok) stays.add(h.exe);
      } catch (e) { fail(e); }
      await again();
    } }, tr(force ? "endIt" : "closeIt"));
    return el("div", { class: "line" }, el("span", { class: "pic" }, h.exe ? thing({ n: base(h.exe), p: h.exe, app: true, open: h.exe }, 32) : icon("shield")),
      el("span", { class: "about", title: h.files.join("\n") }, el("strong", {}, h.kind === "explorer" ? tr("explorerWindow") : h.name), el("small", {}, h.kind === "system" ? tr("partOfWindows") : force ? tr("unsaved") : h.files[0] ? base(h.files[0]) : "")),
      h.kind !== "system" && b);
  })), !list.isConnected);
  const q = ask({ picture: el("span", { class: "sign big" }, icon(drive_(paths[0]) ? "usb" : "lock")), title: tr(paths.length > 1 ? paths.length < 5 ? "heldFew" : "heldMany" : "heldQ", heldName(paths)), body: list, wide: true, buttons: asked ? [{ key: null, text: tr("close"), main: true }] : [{ key: null, text: tr("cancel") }, { key: "again", text: tr("tryAgain"), main: true }] });
  draw();
  const k = await q;
  gone = true;
  if (k === "free" && asked) toast(tr("notHeld", heldName(paths)));
  return !!k;
}
const heldName = l => drive_(l[0]) ? driveName(side.drives.find(d => same(d.path, l[0])) ?? { name: "", kind: "usb", path: l[0] }) : naming(l);
async function looking(paths) {
  const b = island(tr("lookingHolders", heldName(paths)));
  try { return await backend.call("held_by", { paths }); } catch (e) { fail(e); return null; } finally { b.end(); }
}
/** After a change that Windows refused: shows who is in the way. False when nobody is, so the reason itself is told. */
async function inTheWay(e, paths) {
  if (!isHeld(e)) return null;
  const l = await looking(paths);
  if (!l?.length) return null;
  return holders(paths, { found: l });
}
/** Changes what is inside and lets the height follow. */
function glideHeight(e, f, still) {
  const was = e.offsetHeight;
  f();
  const now = e.offsetHeight;
  if (!still && Math.abs(now - was) > 1) run(e, [{ height: was + "px", overflow: "hidden" }, { height: now + "px", overflow: "hidden" }], { duration: 300, easing: EASE });
}

// What a removed program left

async function leftovers(trace, name) {
  const b = island(tr("lookingLeft", name));
  const l = await backend.call("leftovers", { trace }).catch(() => []);
  b.end();
  if (!l.length) return false;
  const on = new Set(l.map(x => x.path));
  const sum = el("small", { class: "sum" }), told = () => { sum.textContent = tr("leftSum", bytes(l.filter(x => on.has(x.path)).reduce((n, x) => n + x.bytes, 0))); };
  const list = el("div", { class: "lines" }, ...l.map(x => {
    const r = el("button", { class: "line", role: "checkbox", "aria-checked": "true", title: x.path, onclick: () => { if (!on.delete(x.path)) on.add(x.path); r.setAttribute("aria-checked", String(on.has(x.path))); told(); } },
      el("i", { class: "tick" }, icon("check")), el("span", { class: "pic" }, folderIcon(x.path)), el("span", { class: "about" }, el("strong", {}, base(x.path)), el("small", {}, parentOf(x.path))), el("span", { class: "num" }, bytes(x.bytes)));
    return r;
  }), sum);
  told();
  const ok = await ask({ picture: el("span", { class: "sign big" }, icon("trash")), title: tr("leftQ", name), text: tr("leftText"), body: list, wide: true, buttons: [{ key: null, text: tr("keep") }, { key: "yes", text: tr("trash"), main: true }] });
  if (!ok || !on.size) return true;
  const paths = [...on], done = await work("trash", paths);
  if (done?.length) toast(tr("trashed", naming(paths)), [tr("undo"), undo]);
  return true;
}

// New versions

const news = { at: 0, list: [], busy: false, now: null, error: "", queue: new Set(), open: false };
const newsBadge = () => { const r = $("nav").querySelector('.row[data-at="apps"]'); if (!r) return; r.querySelector(".count")?.remove(); if (news.list.length) r.append(el("b", { class: "count", title: tr(news.list.length === 1 ? "news1" : news.list.length < 5 ? "news2" : "news5", news.list.length) }, news.list.length)); };
/** `known` is what an earlier look found, "" looks again after six hours, `again` now. */
async function findNews(how) {
  if (news.busy || news.queue.size) return;
  if (how !== "known") { news.busy = true; drawNews(); }
  try { Object.assign(news, { error: "" }, await backend.call("new_versions", { how })); } catch (e) { news.error = String(e); }
  news.busy = false;
  newsBadge();
  drawNews();
}
/** The part above the programs. It is made once for the page and drawn again in place. */
function newsPart() {
  news.el = el("div", { class: "news" });
  setTimeout(() => findNews(""));
  drawNews(true);
  return news.el;
}
function drawNews(still) {
  const e = news.el;
  if (!e) return;
  const n = news.list.length, all = news.queue.size > 0;
  const words = news.now ? tr("updating", news.now.name) : news.busy ? tr("lookingNews") : news.error === "winget" ? tr("noWinget") : news.error ? tr("newsFailed") : n ? tr(n === 1 ? "news1" : n < 5 ? "news2" : "news5", n) : tr("noNews");
  glideHeight(e, () => {
    e.replaceChildren(el("div", { class: "card newscard" },
      el("div", { class: "newshead" }, el("span", { class: "sign" + (news.busy || news.now ? " turning" : "") }, icon("refresh")),
        el("span", { class: "about" }, el("strong", {}, words), el("small", {}, news.error && news.error !== "winget" ? news.error : news.at && !news.busy ? tr("lookedAt", date(news.at).toLowerCase()) : "")),
        all ? el("button", { class: "gbtn", onclick: () => { news.queue.clear(); drawNews(); } }, tr("stopAfter")) : n > 0 && el("button", { class: "gbtn", onclick: updateAll }, tr("updateAll")),
        n > 0 ? el("button", { class: "round", title: tr("newsList"), "aria-label": tr("newsList"), "aria-expanded": String(news.open), onclick: () => { news.open = !news.open; drawNews(); } }, icon("down")) : !news.busy && el("button", { class: "round", title: tr("lookAgain"), "aria-label": tr("lookAgain"), onclick: () => findNews("again") }, icon("search"))),
      news.open && n > 0 && el("div", { class: "lines" }, ...news.list.map(u => {
        const it = view?.all?.find(a => a.app && fits(a.n, u.name)), waits = news.queue.has(u.id), now = news.now?.id === u.id;
        return el("div", { class: "line" }, el("span", { class: "pic" }, it?.open ? thing(it, 32) : icon("apps")), el("span", { class: "about" }, el("strong", {}, u.name), el("small", {}, u.failed ? why(u.failed) : `${u.version} → ${u.new}`)),
          el("button", { class: "gbtn", disabled: waits || now, onclick: () => update([u]) }, tr(now ? "updatingNow" : waits ? "waits" : "update")));
      }), el("div", { class: "line last" }, el("small", {}, tr("newsNote")), el("button", { class: "all", onclick: () => findNews("again") }, tr("lookAgain")), el("button", { class: "all", onclick: () => backend.call("open", { path: "ms-windows-store://downloadsandupdates", verb: "" }).catch(fail) }, "Microsoft Store")))));
  }, still === true);
}
const why = e => ({ running: tr("closeFirst"), no: tr("saidNo") })[e] ?? e;
/** The same program in winget's list and in Start's, whose names differ in versions and brackets. */
const plainName = s => s.toLowerCase().replace(/\(.*?\)|\[.*?\]|…$|\b(x64|x86|64-bit|32-bit|version)\b|\bv?\d+(\.\d+)+\S*/g, "").replace(/[^\p{L}\p{N}]/gu, "");
const fits = (a, b) => { const x = plainName(a), y = plainName(b); return x.length > 1 && (x === y || b.endsWith("…") && y.length > 7 && x.startsWith(y)); };
async function updateAll() {
  const l = news.list.slice();
  const ok = await ask({ picture: el("span", { class: "sign big" }, icon("refresh")), title: tr("updateAllQ", l.length), text: tr("updateText"), buttons: [{ key: null, text: tr("cancel") }, { key: "yes", text: tr("update"), main: true }] });
  if (ok) update(l);
}
async function update(l) {
  for (const u of l) news.queue.add(u.id);
  drawNews();
  if (update.on) return;
  update.on = true;
  const done = [];
  let restart = false, bad = 0;
  while (news.queue.size) {
    const [id] = news.queue, u = news.list.find(x => x.id === id);
    if (u) {
      news.now = u;
      drawNews();
      const b = island(tr("updating", u.name), () => { news.queue.clear(); drawNews(); });
      try {
        if (await backend.call("update_program", { id }) === "restart") restart = true;
        done.push(u.name);
        news.list = news.list.filter(x => x.id !== id);
      } catch (e) { u.failed = String(e); bad++; }
      b.end();
    }
    news.queue.delete(id);
  }
  update.on = false;
  news.now = null;
  if (bad) news.open = true;
  newsBadge();
  drawNews();
  if (done.length || bad) toast([done.length && tr("updated", done.length === 1 ? done[0] : done.length), bad && tr("notUpdated", bad), restart && tr("restartNeeded")].filter(Boolean).join(" · "));
  if (view?.at === "apps") refresh();
}
