import { nova } from "./nova.js";
const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
const html = document.documentElement, still = matchMedia("(prefers-reduced-motion: reduce)");
const clamp = (x, a = 0, b = 1) => Math.min(b, Math.max(a, x));

const spot = $("#nova");
if (spot) spot.append(nova(spot.dataset.mood ?? "hello"));

const form = $(".talk form");
if (form) import("./contact.js").then(m => m.start(form));

// ---- The language: a click on one is remembered, so that the server does not guess by country again ----
addEventListener("click", e => {
  const a = e.target.closest?.("a[hreflang]"), code = a?.getAttribute("hreflang");
  if (code && /^[a-z]{2}$/.test(code)) document.cookie = `ua-lang=${code}; Path=/; Max-Age=31536000; SameSite=Lax${location.protocol === "https:" ? "; Secure" : ""}`;
});
// the list of languages in the header of the plain pages closes on a click outside and on Escape (in the island it goes with the island)
{
  const bar = $$(".bar details.lang");
  document.addEventListener("pointerdown", e => bar.forEach(d => { if (d.open && !d.contains(e.target)) d.open = false; }));
  addEventListener("keydown", e => { if (e.key === "Escape") bar.forEach(d => { if (d.open) { d.open = false; $("summary", d).focus(); } }); });
}

const wish = $("#wishlist form");
if (wish) {
  const load = () => import("./wishlist.js").then(m => m.start(wish));
  load();
}

const canvas = $("#stage");
if (canvas) {
  const scenes = $$(".deck > .s"), last = scenes.length - 1, day = $(".day");
  let calm = still.matches, stage = null, at = -1;
  const high = () => scenes[0].offsetHeight || innerHeight;
  const place = () => scrollY / high();

  // ---- The island of the page ----
  const box = $(".isle .box"), row = $(".row", box), menu = $("#menu"), now = $(".now", box), links = $$("ol a", menu);
  const fit = () => {
    const open = row.getAttribute("aria-expanded") === "true";
    const w = open ? Math.min(620, innerWidth - 24) : 92 + now.lastElementChild.offsetWidth;
    menu.style.width = Math.min(620, innerWidth - 24) + "px";
    box.style.width = w + "px"; box.parentElement.style.setProperty("--bw", w + "px"); box.style.height = (open ? 48 + menu.offsetHeight : 48) + "px";
  };
  const toggle = on => {
    if (!on) $(".lang", menu)?.removeAttribute("open");
    row.setAttribute("aria-expanded", on); box.classList.toggle("open", on); menu.inert = !on; fit();
  };
  $(".lang", menu)?.addEventListener("toggle", () => { fit(); if ($(".lang", menu).open) requestAnimationFrame(() => $(".lang ul", menu).scrollIntoView({ block: "nearest", behavior: still.matches ? "instant" : "smooth" })); });
  row.addEventListener("click", () => toggle(row.getAttribute("aria-expanded") !== "true"));
  addEventListener("keydown", e => { if (e.key === "Escape" && box.classList.contains("open")) { toggle(false); row.focus(); } });
  document.addEventListener("pointerdown", e => { if (!box.contains(e.target)) toggle(false); });
  links.forEach(a => a.addEventListener("click", () => toggle(false)));
  function rename(text) {
    if (now.lastElementChild.textContent === text) return;
    const old = now.lastElementChild, el = document.createElement("span");
    el.textContent = text; el.className = "in";
    [...now.children].slice(0, -1).forEach(e => e.remove());
    old.className = "out"; now.append(el);
    row.style.setProperty("--w", el.offsetWidth + "px");
    fit();
    setTimeout(() => old.remove(), 400);
  }
  document.fonts.ready.then(() => { row.style.setProperty("--w", now.lastElementChild.offsetWidth + "px"); fit(); });
  addEventListener("resize", fit);

  // ---- One turn of the wheel, one section ----
  const fine = matchMedia("(hover: hover) and (pointer: fine)");
  let fly = 0, goal = 0, free = 0, heard = 0, force = 0, sum = 0;
  const tops = () => [...scenes.map(s => s.offsetTop), day.offsetTop];
  function go(n) {
    const to = tops()[n], from = scrollY, t0 = performance.now(), ms = calm ? 0 : 760 + 90 * Math.min(4, Math.abs(n - place()) - 1);
    goal = n; cancelAnimationFrame(fly);
    html.classList.add("flying");
    const step = t => {
      const k = ms ? clamp((t - t0) / ms) : 1, e = k < .5 ? 8 * k ** 4 : 1 - (-2 * k + 2) ** 4 / 2; // slow, fast, slow
      scrollTo({ top: from + (to - from) * e, behavior: "instant" });
      if (k < 1) fly = requestAnimationFrame(step); else { fly = 0; free = performance.now() + 60; html.classList.remove("flying"); }
    };
    fly = requestAnimationFrame(step);
  }
  const near = () => { const y = scrollY, a = tops(); let b = 0; a.forEach((t, i) => { if (Math.abs(t - y) < Math.abs(a[b] - y)) b = i; }); return b; };
  addEventListener("wheel", e => {
    if (!fine.matches || still.matches || e.ctrlKey || box.contains(e.target)) return;
    const y = scrollY, edge = day.offsetTop, dy = e.deltaY * (e.deltaMode ? 30 : 1), t = e.timeStamp;
    if (!fly && (y > edge + 2 || (y >= edge - 2 && dy > 0))) return; // the light half scrolls as any page
    if (!dy) return;
    e.preventDefault();
    // The tail of a flick only grows weaker. A new turn is stronger, as strong as the last after a moment, or comes after a rest.
    const gap = t - heard, now = Math.abs(dy), fresh = gap > 320 || (gap > 90 && now >= force * .95) || now > force * 1.6 + 12;
    heard = t; force = Math.abs(dy);
    if (fly || (t < free + 420 && !fresh)) { sum = 0; return; }
    sum = fresh && Math.sign(dy) !== Math.sign(sum) ? dy : sum + dy;
    if (Math.abs(sum) < 18) return;
    const n = near(), to = clamp(n + Math.sign(sum), 0, last + 1);
    sum = 0;
    if (to !== n || Math.abs(tops()[n] - y) > 4) go(to);
  }, { passive: false });
  addEventListener("keydown", e => {
    if (e.altKey || e.ctrlKey || e.metaKey || e.target.closest("input, button, a, .box")) return;
    const d = { ArrowDown: 1, PageDown: 1, " ": e.shiftKey ? -1 : 1, ArrowUp: -1, PageUp: -1 }[e.key];
    const edge = day.offsetTop;
    if (!d || scrollY > edge + 2 || (scrollY >= edge - 2 && d > 0)) return;
    e.preventDefault();
    go(clamp((fly ? goal : near()) + d, 0, last + 1));
  });
  $$('a[href^="#"]').forEach(a => a.addEventListener("click", e => {
    const el = $(a.getAttribute("href")), n = a.hash === "#all" ? last + 1 : scenes.indexOf(el);
    if (n < 0) return;
    e.preventDefault(); go(n); history.replaceState(null, "", a.hash);
    (n > last ? $("#all") : el).setAttribute("tabindex", "-1"); (n > last ? $("#all") : el).focus({ preventScroll: true });
  }));

  // ---- What the place on the page changes ----
  const tiles = $$(".tiles video"), flat = [];
  const playTiles = on => tiles.forEach(v => { if (on && !calm) { if (!v.src) v.src = v.dataset.src; v.play().catch(() => {}); } else v.pause(); });
  const names = $$(".day > section");
  function look() {
    const p = place(), n = Math.round(p), light = scrollY > day.offsetTop - innerHeight * .5;
    row.style.setProperty("--k", clamp(scrollY / (html.scrollHeight - innerHeight)) * 100);
    html.classList.toggle("light", scrollY > day.offsetTop - 36);
    if (n !== at) {
      at = n;
      scenes.forEach((s, i) => s.classList.toggle("on", i === n));
      links.forEach((a, i) => a.toggleAttribute("aria-current", i === Math.min(n, last + 1)));
      playTiles(n === 2);
      flat.forEach((v, i) => v && (i === n && !calm ? v.play().catch(() => {}) : v.pause()));
    }
    rename(light ? names.findLast(s => s.offsetTop + day.offsetTop <= scrollY + innerHeight * .5)?.dataset.name ?? names[0].dataset.name : n ? scenes[Math.min(n, last)].dataset.name : now.dataset.home);
  }
  addEventListener("scroll", look, { passive: true });
  look();

  // ---- Pause ----
  const move = $(".move");
  const quiet = on => {
    calm = on; html.classList.toggle("paused", on); move.textContent = on ? move.dataset.play : move.dataset.pause;
    stage?.still(on); playTiles(at === 2);
    const v = flat[at]; if (v) on ? v.pause() : v.play().catch(() => {});
  };
  move.addEventListener("click", () => { quiet(!calm); fit(); });

  // ---- The desk, or plain pictures where there is no graphics card for it ----
  function plain() {
    html.classList.add("flat");
    scenes.forEach((s, i) => {
      const img = $(".still", s);
      if (!img || i === last) return;
      const v = document.createElement("video");
      Object.assign(v, { muted: true, loop: true, playsInline: true, preload: "none", poster: img.getAttribute("src"), src: img.getAttribute("src").replace(".webp", "-s.mp4"), className: "still" });
      v.setAttribute("aria-hidden", "true"); v.tabIndex = -1;
      img.replaceWith(v); flat[i] = v;
    });
    quiet(calm);
  }
  async function desk() {
    const probe = document.createElement("canvas").getContext("webgl2", { failIfMajorPerformanceCaveat: !location.search.includes("soft") });
    if (!probe) throw 0;
    const card = probe.getExtension("WEBGL_debug_renderer_info");
    if (card && !location.search.includes("soft") && /swiftshader|llvmpipe|software|basic render/i.test(probe.getParameter(card.UNMASKED_RENDERER_WEBGL))) throw 0;
    probe.getExtension("WEBGL_lose_context")?.loseContext();
    const { makeStage } = await import("./stage.js");
    await document.fonts.load('700 190px Fredoka', scenes.map(s => s.dataset.sign ?? "").join(""));
    stage = await makeStage(canvas, scenes.map(s => s.dataset.sign), calm);
    canvas.addEventListener("webglcontextlost", e => { e.preventDefault(); stage = null; html.classList.remove("gl"); plain(); });
    html.classList.add("gl");
    const draw = t => {
      if (!stage) return;
      if (scrollY < day.offsetTop && !document.hidden) stage.draw(t, clamp(place(), 0, last)); else stage.rest();
      requestAnimationFrame(draw);
    };
    requestAnimationFrame(draw);
    if (location.search.includes("soft")) window.stage = stage;
  }
  desk().catch(e => { if (e) console.warn(e); plain(); });
  if (calm) quiet(true);

  // ---- The list ----
  const list = $(".list"), field = $("#all input"), picks = $$(".picks button"), rows = $$("li", list), none = $(".none");
  const bare = s => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
  const text = rows.map(r => bare($("h4", r).textContent + " " + $("p", r).textContent));
  let want = "";
  const sift = () => {
    const q = bare(field.value).split(/\s+/).filter(Boolean); let n = 0;
    rows.forEach((r, i) => { const ok = (!want || r.dataset.s === want) && q.every(w => text[i].includes(w)); r.classList.toggle("gone", !ok); n += ok; });
    $$(".cat", list).forEach(c => c.classList.toggle("gone", !$("li:not(.gone)", c)));
    none.hidden = !!n;
  };
  field.addEventListener("input", sift);
  picks.forEach(b => b.addEventListener("click", () => { want = b.dataset.s; picks.forEach(x => x.setAttribute("aria-pressed", x === b)); sift(); }));

  // ---- The small demos run only while somebody sees them ----
  const seen = new IntersectionObserver(es => es.forEach(e => e.target.classList.toggle("run", e.isIntersecting)), { rootMargin: "40px" });
  $$(".demo, #nova").forEach(d => seen.observe(d));
  const shown = new IntersectionObserver(es => es.forEach(e => { if (e.isIntersecting) { e.target.classList.add("seen"); shown.unobserve(e.target); } }), { rootMargin: "0px 0px -12% 0px" });
  $$(".day section > header, .cat, .idea, .plan > div, .made li").forEach(d => shown.observe(d));
}

// ---- Which system: one choice for the island, the download button and the download page ----
{
  const oses = ["win", "mac", "linux"], keep = "ua-os";
  const read = () => { try { return localStorage.getItem(keep); } catch { return null; } };
  const guess = () => { const u = navigator.userAgent; return /Android|iPhone|iPad/.test(u) ? "win" : /Mac/.test(u) ? "mac" : /Linux|X11/.test(u) ? "linux" : "win"; };
  const hash = location.hash.slice(1), panels = $$(".panel[data-os]");
  // The download page opens at its top. The hash only says which system; the panels are named p-<system>, so the browser has nothing to jump to.
  if (panels.length) { try { history.scrollRestoration = "manual"; } catch {} if (hash !== "wishlist") scrollTo(0, 0); }
  const pick = o => {
    if (!oses.includes(o)) return;
    try { localStorage.setItem(keep, o); } catch {}
    $$("button[data-os]").forEach(b => b.setAttribute("aria-pressed", String(b.dataset.os === o)));
    panels.forEach(p => { p.hidden = p.dataset.os !== o; });
    $$("a[data-dl]").forEach(a => { a.href = a.dataset.dl + "#" + o; });
    if (panels.length) history.replaceState(null, "", "#" + o);
  };
  $$("button[data-os]").forEach(b => b.addEventListener("click", () => pick(b.dataset.os)));
  pick(oses.includes(hash) ? hash : oses.includes(read()) ? read() : guess());
  addEventListener("hashchange", () => pick(location.hash.slice(1)));
}
