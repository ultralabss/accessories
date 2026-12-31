"use strict";
// Archives: looking inside, taking things out and making new ones. The work itself is done by `../archive`.

const ARCHIVE = /.\.((zip|7z|rar|tar|tgz|tbz2?|txz|tzst|gz|bz2|xz|zst)(\.\d{3})?|z\d{2,3}|r\d{2})$/i;
const isArchive = i => !i.d && !i.app && ARCHIVE.test(i.n);
const stemOf = n => n.replace(ARCHIVE, m => m[0]).replace(/\.(part\d+|tar)$/i, "");
/** What the worker answers when it can't; the user stopping it is no error. */
function archiveFail(e) {
  const [k, ...rest] = String(e).split("|");
  const t = { damaged: "arcDamaged", unknown: "arcUnknown", space: "arcSpace", missing: "arcMissing", parts: "arcParts" }[k];
  if (k === "stopped") return;
  if (t) toast(tr(t, rest.join("|"))); else fail(k === "held" ? tr("heldQ", base(rest.join("|"))) : e);
}

/** One job with its island; asks for a password for as long as it is needed. `f(id, password)` */
async function archiveJob(name, text, f, password = "") {
  for (;;) {
    const id = Date.now() % 1e9 * 2 + (jobs++ % 2), b = island(text, () => backend.call("stop", { id }));
    let e;
    running.set(id, b);
    try { return [await f(id, password), password]; } catch (x) { e = String(x); } finally { running.delete(id); b.end(); }
    if (e === "password" || e === "wrong") {
      password = await askPassword(name, password && e === "wrong");
      if (!password) throw "stopped";
    } else if (!isHeld(e) || !await inTheWay(e, [e.slice(5)])) throw e;
  }
}
function secret(label, extra) {
  const input = el("input", { type: "password", "aria-label": label, placeholder: label, autocomplete: "off", spellcheck: "false", ...extra });
  const eye = el("button", { class: "eye", "aria-label": tr("showPassword"), title: tr("showPassword"), onclick: () => { const on = input.type === "password"; input.type = on ? "text" : "password"; eye.replaceChildren(icon(on ? "eyeOff" : "eye")); input.focus(); } }, icon("eye"));
  return [el("label", { class: "field" }, input, eye), input];
}
async function askPassword(name, wrong) {
  const [field, input] = secret(tr("password"), { "data-first": true });
  const ok = await ask({ picture: el("span", { class: "sign big" }, icon("lock")), title: tr(wrong ? "wrongPassword" : "passwordQ", name), body: el("div", { class: "form" }, field), buttons: [{ key: null, text: tr("cancel") }, { key: "yes", text: tr("ok"), main: true, check: () => input.value || void refuse(field) }] });
  return ok && input.value;
}
/** A field that can't stay as it is says so. */
const refuse = e => { e.querySelector("input")?.focus(); run(e, [0, -6, 5, -3, 2, 0].map(x => ({ translate: x + "px" })), { duration: 320, easing: "ease-out" }); };

/** Takes archives out, each beside itself. `only`: some things of one of them. */
async function unpack(paths, { only = null, password = "" } = {}) {
  const seen = [], made = [];
  try {
    for (const p of paths) {
      // Parts of one archive may all be chosen.
      if (seen.some(s => same(s, p))) continue;
      const to = parentOf(p);
      seen.push(...await backend.call("archive_set", { path: p }));
      const [l] = await archiveJob(base(p), tr("unpacking", base(p)), (id, password) => backend.call("archive_unpack", { id, path: p, to, password, only }), password);
      made.push(l);
    }
  } catch (e) { archiveFail(e); }
  await arrived(made, "unpacked");
}
/** Shows what is new and offers the way back. `made` has one list for each job, as each is undone on its own. */
async function arrived(made, word) {
  await refresh();
  const l = made.flat();
  if (!l.length) return;
  const mine = l.filter(p => same(parentOf(p), tab().at));
  if (mine.length) selectPaths(mine);
  toast(tr(word, naming(l)), [tr("undo"), async () => { for (let i = 1; i < made.length; i++) await backend.call("undo").catch(fail); undo(); }]);
}

// Looking inside

/** Folders by their path with `/` at the end; an archive need not name them all. */
function insides(entries) {
  const dirs = new Map([["", []]]);
  const dir = p => {
    let l = dirs.get(p);
    if (l) return l;
    dirs.set(p, l = []);
    const up = p.slice(0, p.lastIndexOf("/", p.length - 2) + 1);
    const it = { n: p.slice(up.length, -1), p: p.slice(0, -1), d: true, s: 0, m: 0 };
    dir(up).push(it);
    l.it = it;
    return l;
  };
  for (const e of entries) {
    if (e.d) { const l = dir(e.n + "/"); if (l.it) l.it.m = e.m; continue; }
    const at = e.n.lastIndexOf("/") + 1;
    dir(e.n.slice(0, at)).push({ n: e.n.slice(at), p: e.n, d: false, s: e.s, m: e.m });
    for (let i = at; i > 0; i = e.n.lastIndexOf("/", i - 2) + 1) dirs.get(e.n.slice(0, i)).it.s += e.s;
  }
  for (const l of dirs.values()) l.sort((a, b) => b.d - a.d || collator.compare(a.n, b.n));
  return dirs;
}
const ROW = 38;
async function openArchive(it) {
  let c, password;
  try {
    [c, password] = await archiveJob(it.n, tr("lookingInto", it.n), (_, password) => backend.call("archive_list", { path: it.p, password }));
  } catch (e) {
    // Another program may know more kinds.
    if (e === "unknown") return backend.call("open", { path: it.p, verb: "" }).catch(() => archiveFail(e));
    return archiveFail(e);
  }
  const dirs = insides(c.entries), on = new Set();
  let at = "", l = dirs.get(""), from = -1;
  const canvas = el("div", { class: "rows" }), list = el("div", { class: "inlist", tabindex: -1, onscroll: () => draw() }, canvas);
  const where = el("div", { class: "inwhere" }), all = el("button", { class: "tickall", role: "checkbox", "aria-label": tr("selectAll"), title: tr("selectAll"), onclick: () => { if (on.size === l.length) on.clear(); else l.forEach(x => on.add(x.p)); draw(true); } }, el("i", { class: "tick" }, icon("check")));
  const sum = el("small"), go_ = el("button", { class: "gbtn main", onclick: () => take() }), rest = el("button", { class: "gbtn", onclick: () => take(true) }, tr("unpackAll"));
  const tick = x => { if (!on.delete(x.p)) on.add(x.p); draw(true); };
  const row = (x, i) => el("div", { class: "inrow" + (i % 2 ? " odd" : ""), style: `top:${i * ROW}px`, "data-name": x.n },
    el("button", { class: "ticker", role: "checkbox", "aria-checked": String(on.has(x.p)), "aria-label": x.n, onclick: () => tick(x) }, el("i", { class: "tick" }, icon("check"))),
    el("button", { class: "inname", title: x.n, onclick: () => x.d ? enter(x.p + "/", 1) : tick(x) }, el("span", { class: "pic" }, x.d ? folderIcon("") : kindPicture(x.n)), el("span", {}, x.n), el("small", {}, x.d && !x.s ? "" : bytes(x.s)), el("small", { class: "when" }, date(x.m)), icon("forward")));
  /** Only the rows in view exist. */
  function draw(anew) {
    const first = Math.max(0, Math.floor(list.scrollTop / ROW) - 6), n = Math.ceil((list.clientHeight || 420) / ROW) + 12;
    if (anew || first !== from) {
      const had = canvas.contains(document.activeElement) && document.activeElement, key = had && [had.className, had.parentElement.dataset.name];
      from = first;
      canvas.replaceChildren(...l.slice(first, first + n).map((x, i) => row(x, first + i)));
      if (key) [...canvas.children].find(r => r.dataset.name === key[1])?.getElementsByClassName(key[0])[0]?.focus({ preventScroll: true });
    }
    const some = l.filter(x => on.has(x.p));
    all.setAttribute("aria-checked", some.length && some.length === l.length ? "true" : some.length ? "mixed" : "false");
    sum.textContent = some.length ? `${tr("selected", some.length)} · ${bytes(some.reduce((n, x) => n + x.s, 0))}` : [count(c.entries.filter(e => !e.d).length) + (c.more ? "+" : ""), c.size && bytes(c.size), c.files.length > 1 && tr("inParts", c.files.length), c.locked && tr("locked")].filter(Boolean).join(" · ");
    go_.textContent = tr(some.length ? "unpackChosen" : "unpackAll");
    rest.classList.toggle("off", !some.length);
    rest.inert = !some.length;
  }
  function enter(p, way) {
    at = p;
    l = dirs.get(p);
    on.clear();
    from = -1;
    canvas.style.height = l.length * ROW + "px";
    list.scrollTop = 0;
    const parts = p.split("/").slice(0, -1);
    where.replaceChildren(all, ...["", ...parts].flatMap((n, i) => {
      const to = parts.slice(0, i).map(x => x + "/").join(""), last = i === parts.length;
      return [i > 0 && icon("forward"), el("button", { class: last ? "here" : "", disabled: last, onclick: () => enter(to, -1) }, i ? n : it.n)];
    }).filter(Boolean));
    draw();
    if (way) run(canvas, [{ opacity: 0, transform: `translateX(${28 * way}px)` }, { opacity: 1, transform: "none" }], { duration: 300, easing: "cubic-bezier(.16, .8, .24, 1)" });
    if (way) list.focus({ preventScroll: true });
  }
  function take(whole) {
    const only = whole || !on.size ? null : [...on];
    end();
    unpack([it.p], { only, password });
  }
  const box = el("div", { class: "peek inside glass", role: "dialog", "aria-modal": "true", "aria-label": it.n },
    el("header", {}, el("button", { class: "round", "aria-label": tr("close"), onclick: () => end() }, icon("cross")), el("strong", {}, it.n), el("i", { class: "room" })),
    where, l.length ? list : el("div", { class: "inlist empty" }, icon("archive"), el("span", {}, tr("arcEmpty"))), el("footer", {}, sum, l.length > 0 && rest, l.length > 0 && go_));
  const veil = el("div", { class: "veil", onpointerdown: e => e.target === veil && end() }, box);
  const before = document.activeElement;
  function end() {
    if (veil.inert) return;
    veil.inert = true;
    run(veil, [{ opacity: 1, transform: "none" }, { opacity: 0, transform: "scale(.96)" }], { duration: 160, easing: "ease-in", fill: "forwards" }).finished.finally(() => veil.remove());
    before?.focus?.({ preventScroll: true });
  }
  veil.addEventListener("keydown", e => {
    e.stopPropagation();
    const k = e.key;
    if (k === "Escape") return end();
    if (k === "Backspace" && at) return enter(at.slice(0, at.lastIndexOf("/", at.length - 2) + 1), -1);
    if (k === "a" && e.ctrlKey) { e.preventDefault(); l.forEach(x => on.add(x.p)); return draw(true); }
    if (k === "Enter" && !e.target.closest("button")) return take();
    if (k === "ArrowDown" || k === "ArrowUp") {
      e.preventDefault();
      const now = l.findIndex(x => x.n === e.target.closest?.(".inrow")?.dataset.name), i = Math.max(0, Math.min(l.length - 1, now + (k === "ArrowDown" ? 1 : -1)));
      const top = i * ROW;
      if (top < list.scrollTop) list.scrollTop = top; else if (top + ROW > list.scrollTop + list.clientHeight) list.scrollTop = top + ROW - list.clientHeight;
      draw();
      [...canvas.children].find(r => r.dataset.name === l[i]?.n)?.querySelector(".inname").focus({ preventScroll: true });
    }
    if (k === "Tab") {
      const f = [...box.querySelectorAll("button:not(:disabled)")].filter(b => !b.closest("[inert]")), i = f.indexOf(document.activeElement);
      if (e.shiftKey ? i <= 0 : i === f.length - 1) { e.preventDefault(); f.at(e.shiftKey ? -1 : 0).focus(); }
    }
  });
  document.body.append(veil);
  enter("");
  list.focus({ preventScroll: true });
  run(veil, [{ opacity: 0 }, { opacity: 1 }], { duration: 160 });
  run(box, [{ opacity: 0, transform: "scale(.8)" }, { opacity: 1, offset: .5 }, { opacity: 1, transform: "none" }], { duration: 340, easing: SPRING });
}
/** The icon of a kind of files; there is no file yet to ask. */
function kindPicture(n) {
  const img = el("img", { alt: "", draggable: "false", src: backend.picture("*" + ext(n), 22, true, 0) });
  img.onerror = () => img.replaceWith(icon("file"));
  return img;
}

// Making

const SPLITS = [[0, "whole"], [25e6, "25 MB"], [100e6, "100 MB"], [2e9, "2 GB"], [4e9, "4 GB"]];
async function pack(items) {
  const paths = items.map(i => i.p), [i] = items, to = isPath(here()) && !view.found ? here() : parentOf(i.p);
  const plan = { name: items.length > 1 ? base(to).replace(":", "") : i.d ? i.n : i.n.replace(/(.)\.[^.]*$/, "$1"), kind: "zip", password: "", part: 0 };
  const end = el("span", { class: "end" }), name = el("input", { type: "text", "aria-label": tr("name"), spellcheck: "false", autocomplete: "off", value: plan.name, "data-first": true });
  const field = el("label", { class: "field" }, name, end), [lock, input] = secret(tr("passwordFree"));
  const thumb = el("i", { class: "thumb" });
  const kinds = [["zip", "ZIP"], ["7z", "7Z"]].map(([k, t]) => el("button", { role: "radio", "aria-checked": "false", onclick: () => choose(k) }, t));
  const choose = k => { plan.kind = k; end.textContent = "." + k; kinds.forEach((b, i) => { const me = (i ? "7z" : "zip") === k; b.setAttribute("aria-checked", String(me)); if (me) thumb.style.translate = i * 100 + "% 0"; }); };
  const split = el("button", { class: "gbtn pick", onclick: () => menu.under(split, SPLITS.map(([n, t]) => ({ text: n ? t : tr(t), on: plan.part === n, act: () => { plan.part = n; told(); } }))) });
  const told = () => split.replaceChildren(plan.part ? SPLITS.find(s => s[0] === plan.part)[1] : tr("whole"), icon("down"));
  choose("zip");
  told();
  const line = (text, note, control) => el("div", { class: "opt" }, el("span", {}, text, note && hint(note)), control);
  const ok = await ask({
    picture: el("span", { class: "sign big" }, icon("archive")), title: tr("packQ", naming(paths)), wide: true,
    body: el("div", { class: "form" }, field, el("div", { class: "opts" }, line(tr("format"), tr("formatNote"), el("div", { class: "seg", role: "radiogroup", "aria-label": tr("format") }, thumb, ...kinds)), line(tr("splitIt"), tr("splitNote"), split)), lock),
    buttons: [{ key: null, text: tr("cancel") }, { key: "yes", text: tr("pack"), main: true, check: () => {
      plan.name = name.value.trim().replace(/[ .]+$/, "");
      return plan.name && !/[\\/:*?"<>|]/.test(plan.name) || void (refuse(field), plan.name && toast(tr("badName")));
    } }],
  });
  if (!ok) return;
  plan.password = input.value;
  const whole = plan.name + "." + plan.kind;
  try {
    const [l] = await archiveJob(whole, tr("packing", whole), id => backend.call("archive_make", { id, paths, to, plan }));
    await arrived([l], "packed");
  } catch (e) { archiveFail(e); refresh(); }
}
/** A small "i" whose note shows under the pointer. */
function hint(note) {
  const show = e => {
    const t = $("tip"), r = e.currentTarget.getBoundingClientRect();
    t.textContent = note;
    const x = Math.max(8, Math.min(innerWidth - t.offsetWidth - 8, r.left + r.width / 2 - t.offsetWidth / 2)), over = r.bottom + 8 + t.offsetHeight > innerHeight;
    Object.assign(t.style, { left: x + "px", top: (over ? r.top - t.offsetHeight - 6 : r.bottom + 6) + "px", transformOrigin: `${r.left + r.width / 2 - x}px ${over ? 100 : 0}%` });
    t.classList.add("on");
  };
  return el("button", { class: "hint", "aria-label": note, tabindex: -1, onpointerenter: show, onclick: show, onpointerleave: () => $("tip").classList.remove("on") }, icon("info"));
}
