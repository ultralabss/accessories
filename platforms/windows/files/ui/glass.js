"use strict";
// What every page uses: elements, liquid glass, menus, questions, messages.
const $ = id => document.getElementById(id);
const calm = matchMedia("(prefers-reduced-motion: reduce)");
const EASE = "cubic-bezier(.45, 0, .1, 1)", SPRING = "cubic-bezier(.3, 1.35, .5, 1)";

/** `on…` props are listeners, `true` is an attribute without a value, false and null leave it out. */
function el(tag, props = {}, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
    else if (v === true) e.setAttribute(k, "");
    else if (v !== false && v != null) e.setAttribute(k, v);
  }
  if (tag === "button") e.type = "button";
  e.append(...kids.filter(k => k != null && k !== false));
  return e;
}
const SVG = "http://www.w3.org/2000/svg";
function shape(tag, props, ...kids) {
  const e = document.createElementNS(SVG, tag);
  for (const [k, v] of Object.entries(props)) e.setAttribute(k, v);
  e.append(...kids);
  return e;
}
/** An outline icon in the colour of the text. */
const icon = n => shape("svg", { viewBox: "0 0 24 24", class: "i", "aria-hidden": "true" }, shape("path", { d: ICONS[n] }));
const run = (e, frames, o) => calm.matches ? { finished: Promise.resolve(), cancel() {} } : e.animate(frames, o);

// A press

/** What answers a press with light, and what of it swells a little. */
const PRESSED = ".pill button, .round, #find, .gbtn, .mapit, .heads button", SWELLS = ".pill, .round, #find";
/** Light runs out from the pointer to the edges of `e`, as if the glass had been touched there. */
function glow(e, x, y) {
  const r = e.getBoundingClientRect(), dx = x - r.left, dy = y - r.top;
  const reach = Math.hypot(Math.max(dx, r.width - dx), Math.max(dy, r.height - dy));
  const light = el("i", { class: "press", style: `--x:${dx}px;--y:${dy}px;--d:${Math.max(56, reach * 2.5)}px;--t:${Math.round(Math.min(620, 440 + reach * .6))}ms` });
  light.addEventListener("animationend", () => light.remove());
  e.append(light);
  const glass = e.closest(SWELLS);
  if (!glass) return;
  const grown = 1 + 3 / Math.max(32, glass.offsetWidth);
  glass.animate([{ scale: 1 }, { scale: grown, offset: .3, easing: "cubic-bezier(.4, 0, .3, 1)" }, { scale: 1 - (grown - 1) * .25, offset: .72, easing: "ease-out" }, { scale: 1 }], { duration: 460, easing: "cubic-bezier(.2, .6, .3, 1)" });
}
addEventListener("pointerdown", e => {
  const b = !e.button && !calm.matches && !e.target.closest(".edge") && e.target.closest(PRESSED);
  if (b && !b.disabled) glow(b, e.clientX, e.clientY);
}, true);

// Liquid glass

const lenses = new Map();
/** Bends what lies under the rim of `e`, as thick glass does. The map tells each pixel where to look: red is x, green is y. */
function lens(e, radius) {
  const w = Math.round(e.offsetWidth), h = Math.round(e.offsetHeight);
  if (!w || !h || w * h > 5e5) return;
  const key = [w, h, radius].join("-");
  if (!lenses.has(key)) {
    const c = el("canvas", { width: w, height: h }), g = c.getContext("2d"), d = g.createImageData(w, h);
    const band = Math.min(22, w / 3, h / 3);
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
      // Distance to the rounded edge, and which way it lies.
      const px = x + .5 - w / 2, py = y + .5 - h / 2;
      const qx = Math.abs(px) - w / 2 + radius, qy = Math.abs(py) - h / 2 + radius;
      const out = Math.hypot(Math.max(qx, 0), Math.max(qy, 0));
      const depth = radius - out - Math.min(Math.max(qx, qy), 0);
      let nx = 0, ny = 0;
      if (qx > 0 && qy > 0) { nx = qx / (out || 1); ny = qy / (out || 1); } else if (qx > qy) nx = 1; else ny = 1;
      const f = depth < band ? (1 - depth / band) ** 2 : 0, i = (y * w + x) * 4;
      d.data[i] = 128 - Math.sign(px) * nx * f * 127;
      d.data[i + 1] = 128 - Math.sign(py) * ny * f * 127;
      d.data[i + 2] = 128;
      d.data[i + 3] = 255;
    }
    g.putImageData(d, 0, 0);
    const id = "lens" + key;
    $("lenses").firstElementChild.append(shape("filter", { id, x: 0, y: 0, width: w, height: h, filterUnits: "userSpaceOnUse", primitiveUnits: "userSpaceOnUse", "color-interpolation-filters": "sRGB" },
      shape("feGaussianBlur", { in: "SourceGraphic", stdDeviation: 9, result: "b" }),
      shape("feImage", { href: c.toDataURL(), x: 0, y: 0, width: w, height: h, result: "m", preserveAspectRatio: "none" }),
      shape("feDisplacementMap", { in: "b", in2: "m", scale: 46, xChannelSelector: "R", yChannelSelector: "G", result: "d" }),
      shape("feColorMatrix", { in: "d", type: "saturate", values: 1.6 })));
    lenses.set(key, id);
    if (lenses.size > 24) { const [k, old] = lenses.entries().next().value; lenses.delete(k); $(old)?.remove(); }
  }
  e.style.backdropFilter = `url(#${lenses.get(key)})`;
}

// Menus

/** `items`: null divides; { icon, text, note, on, off, red, act, sub }. Resolves when it is closed. */
const menu = (() => {
  let open = [];
  let after = null;
  const close = (from = 0, chosen) => {
    for (const m of open.splice(from)) {
      m.box.inert = true;
      m.row?.removeAttribute("data-open");
      const a = run(m.box, [{ opacity: 1, transform: "none" }, { opacity: 0, transform: "scale(.97)" }], { duration: 130, easing: "ease-in", fill: "forwards" });
      a.finished.then(() => m.box.remove(), () => m.box.remove());
    }
    if (!from) { const f = after; after = null; f?.(chosen); }
  };
  function show(items, x, y, row) {
    const level = open.length;
    const box = el("div", { class: "menu glass", role: "menu", tabindex: -1 }, ...items.map(i => !i ? el("hr") : el("button", {
      role: "menuitem", disabled: i.off, class: i.red && "red", "data-sub": !!i.sub,
      onpointerenter: e => { clearTimeout(box.wait); e.currentTarget.focus({ preventScroll: true }); box.wait = setTimeout(() => sub(e.target.closest("button"), i, level), i.sub ? 90 : 220); },
      onclick: e => i.sub ? sub(e.currentTarget, i, level) : (close(0, i), i.act?.()),
    }, i.icon ? icon(i.icon) : el("i", { class: "i" }), el("span", {}, i.text), i.note && el("small", {}, i.note), i.on && icon("check"), i.sub && icon("forward"))));
    document.body.append(box);
    const w = box.offsetWidth, h = box.offsetHeight;
    let left = x, top = y;
    if (row) { const r = row.getBoundingClientRect(); left = r.right - 3; top = r.top - 6; if (left + w > innerWidth - 8) left = r.left - w + 3; }
    else if (left + w > innerWidth - 8) left = Math.max(8, x - w);
    left = Math.max(8, Math.min(left, innerWidth - w - 8));
    top = Math.max(8, Math.min(top, innerHeight - h - 8));
    Object.assign(box.style, { left: left + "px", top: top + "px", transformOrigin: `${x - left}px ${y - top}px` });
    if (row) box.style.transformOrigin = left < row.getBoundingClientRect().left ? "100% 20px" : "0 20px";
    lens(box, 16);
    run(box, [{ opacity: 0, transform: "scale(.9)" }, { opacity: 1, offset: .5 }, { opacity: 1, transform: "none" }], { duration: 260, easing: SPRING });
    open.push({ box, row, items });
    if (!row) box.focus({ preventScroll: true });
    return box;
  }
  function sub(row, i, level) {
    if (!row?.isConnected || open[level]?.box.inert) return;
    if (open[level + 1]?.row === row) return;
    close(level + 1);
    if (!i.sub || open.length !== level + 1) return;
    row.setAttribute("data-open", "");
    show(i.sub, 0, 0, row);
  }
  addEventListener("pointerdown", e => { if (open.length && !e.target.closest(".menu")) { close(); if (e.button === 0 && !e.target.closest("#side, header, .cell")) e.stopPropagation(); } }, true);
  addEventListener("blur", () => open.length && close());
  addEventListener("keydown", e => {
    if (!open.length) return;
    e.stopPropagation();
    const m = open.at(-1), all = [...m.box.querySelectorAll("button:not(:disabled)")], at = all.indexOf(document.activeElement);
    const k = e.key;
    if (k === "Tab") e.preventDefault();
    if (k === "ArrowDown" || k === "ArrowUp") { e.preventDefault(); all[(at + (k === "ArrowDown" ? 1 : at < 0 ? 0 : -1) + all.length) % all.length]?.focus(); }
    else if (k === "Escape") { const r = m.row; close(open.length - 1); r?.focus(); }
    else if (k === "ArrowLeft" && m.row) { const r = m.row; close(open.length - 1); r.focus(); }
    else if (k === "ArrowRight" && document.activeElement.hasAttribute("data-sub")) { document.activeElement.click(); open.at(-1).box.querySelector("button:not(:disabled)")?.focus(); }
  }, true);
  const f = (items, x, y) => { close(); return new Promise(r => { after = r; show(items, x, y); }); };
  f.close = () => close();
  f.under = (b, items) => { const r = b.getBoundingClientRect(); b.setAttribute("data-open", ""); return f(items, r.left, r.bottom + 7).finally(() => b.removeAttribute("data-open")); };
  f.is = () => open.length > 0;
  return f;
})();

// Questions

/** Asks in the middle of the window. Resolves with the key of the button; Escape and a click beside it are `null`.
 * `body` is an element of the caller, and `close(key)` of what comes back ends it from there. `check` of a button may refuse. */
function ask({ picture, title, text, body, wide, buttons }) {
  let close;
  const answer = new Promise(done => {
    const before = document.activeElement;
    const end = v => {
      if (veil.inert) return;
      veil.inert = true;
      run(box, [{ opacity: 1, transform: "none" }, { opacity: 0, transform: "scale(.94)" }], { duration: 170, easing: "cubic-bezier(.6, 0, .9, .5)", fill: "forwards" });
      run(veil, [{ opacity: 1 }, { opacity: 0 }], { duration: 190, easing: "ease-in", fill: "forwards" }).finished.finally(() => veil.remove());
      before?.focus?.({ preventScroll: true });
      done(v);
    };
    close = end;
    const box = el("div", { class: "ask glass" + (wide ? " wide" : ""), role: "alertdialog", "aria-modal": "true", "aria-label": title }, picture, el("strong", {}, title), text && el("p", {}, text), body,
      el("div", { class: "buttons" }, ...buttons.map(b => el("button", { class: ["gbtn", b.red && "red", b.main && "main"].filter(Boolean).join(" "), onclick: () => (!b.check || b.check()) && end(b.key) }, b.text))));
    const veil = el("div", { class: "veil", onpointerdown: e => e.target === veil && end(null) }, box);
    veil.addEventListener("keydown", e => {
      e.stopPropagation();
      if (e.key === "Escape") return end(null);
      const typing = e.target.tagName === "INPUT";
      if (typing && e.key === "Enter") { e.preventDefault(); return box.querySelector(".buttons .main").click(); }
      if (typing && e.key !== "Tab") return;
      const all = [...box.querySelectorAll("button:not(:disabled, [tabindex='-1']), input")], at = all.indexOf(document.activeElement);
      if (["Tab", "ArrowRight", "ArrowLeft"].includes(e.key)) { e.preventDefault(); all[(at + (e.key === "ArrowLeft" || e.shiftKey ? -1 : 1) + all.length) % all.length].focus(); }
    });
    document.body.append(veil);
    lens(box, 28);
    run(veil, [{ opacity: 0 }, { opacity: 1 }], { duration: 180 });
    run(box, [{ opacity: 0, transform: "scale(.86) translateY(8px)" }, { opacity: 1, offset: .45 }, { opacity: 1, transform: "none" }], { duration: 380, easing: SPRING });
    const first = box.querySelector("[data-first]");
    first?.select();
    (first ?? box.querySelector(".buttons .main") ?? box.querySelector(".buttons button:last-child")).focus({ preventScroll: true });
  });
  answer.close = close;
  return answer;
}

// Messages

let toastTimer;
/** A short message; `act` puts a button behind it: [text, function]. */
function toast(s, act) {
  const t = $("toast");
  t.replaceChildren(el("span", {}, s), act ? el("button", { onclick: () => { t.classList.remove("on"); act[1](); } }, act[0]) : "");
  t.classList.add("on");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => t.classList.remove("on"), act ? 6000 : 3800);
}

/** Islands at the top for what takes a while. `move(part)` with 0 to 1, `end()` takes it away. */
function island(text, stop) {
  const ring = shape("circle", { cx: 10, cy: 10, r: 7.5, pathLength: 1, "stroke-dasharray": "0 1" });
  const b = el("div", { class: "busy glass", role: "status" }, shape("svg", { viewBox: "0 0 20 20", class: "ring" }, shape("circle", { cx: 10, cy: 10, r: 7.5 }), ring), el("span", {}, text),
    stop && el("button", { title: tr("stop"), "aria-label": tr("stop"), onclick: stop }, icon("cross")));
  b.classList.add("turn");
  // Quick work shows nothing.
  const wait = setTimeout(() => { $("work").append(b); run(b, [{ opacity: 0, transform: "translateY(-22px) scale(.8)", marginBottom: -b.offsetHeight + "px" }, { opacity: 1, transform: "none", marginBottom: 0 }], { duration: 420, easing: SPRING }); }, 350);
  return {
    move(p) { b.classList.remove("turn"); ring.setAttribute("stroke-dasharray", `${Math.max(.02, p)} 1`); },
    end() {
      clearTimeout(wait);
      if (b.isConnected) run(b, [{ opacity: 1, transform: "none", marginBottom: 0 }, { opacity: 0, transform: "translateY(-18px) scale(.85)", marginBottom: -b.offsetHeight + "px" }], { duration: 240, easing: EASE, fill: "forwards" }).finished.finally(() => b.remove());
    },
  };
}

// Words

let S;
const sk = () => { const l = S?.values.lang ?? "auto"; return (l === "auto" ? navigator.language : l).startsWith("sk"); };
const tr = (k, ...a) => a.reduce((s, x) => s.replace("%", () => x), TEXT[k][sk() ? 0 : 1]);
const lang = () => sk() ? "sk" : "en";
const count = n => tr(n === 1 ? "item1" : n > 1 && n < 5 ? "item2" : "item5", n.toLocaleString(lang()));
function bytes(n) {
  let u = 0;
  while (n >= 1000 && u < 4) { n /= 1024; u++; }
  return n.toLocaleString(lang(), { maximumFractionDigits: u && n < 10 ? 1 : 0 }) + " " + ["B", "KB", "MB", "GB", "TB"][u];
}
const midnight = (t = Date.now()) => new Date(t).setHours(0, 0, 0, 0);
function date(t) {
  if (!t) return "";
  const d = new Date(t), hm = d.toLocaleTimeString(lang(), { hour: "2-digit", minute: "2-digit" });
  const days = Math.round((midnight() - midnight(t)) / 864e5);
  if (days === 0 || days === 1) return tr(days ? "yesterday" : "today") + " " + hm;
  return d.toLocaleDateString(lang(), { day: "numeric", month: "short", year: "numeric" }) + " " + hm;
}
/** Errors of the program are words of `TEXT` or sentences of Windows. An empty one means the user said no. */
function fail(e) {
  e = String(e).replace(/^held\|/, "");
  const known = { denied: "denied", gone: "gone", name: "badName", taken: "taken", inside: "inside" }[e];
  if (e) toast(known ? tr(known) : tr("failed") + e);
}
