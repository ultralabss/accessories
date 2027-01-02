"use strict";
// Texts shown by what is in them: a tree, a table, a page.

/** Draws what a tree holds only where it is open. `go(line)` leads to the text. */
function treeView(root, go) {
  const FIRST = 200;
  const box = el("div", { class: "tree", role: "tree", tabindex: 0 });
  const value = n => n.t === "string" ? el("span", { class: "v c-text" }, n.v || "“”") : el("span", { class: `v ${{ number: "c-number", bool: "c-atom", null: "c-note", date: "c-type" }[n.t] ?? ""}` }, n.t === "null" ? "null" : n.v);
  const many = n => n.t === "object" || n.t === "array";
  function row(n, name, path) {
    const kids = n.c ?? [], open = many(n) && kids.length > 0;
    const r = el("div", { class: "twig" + (open ? " shut" : ""), role: "treeitem", "aria-expanded": open ? "false" : null });
    const head = el("button", { class: "leaf", tabindex: -1 }, open ? icon("down") : el("i", { class: "i" }), name != null && el("span", { class: typeof name === "number" ? "k at" : "k c-key" }, String(name)), many(n) ? el("small", {}, open ? count(kids.length) : tr("empty")) : value(n));
    head.at = { n, path, r };
    r.append(head);
    if (open) {
      const inner = el("div", {}), body = el("div", { class: "body" }, inner);
      let made = 0;
      const more = () => {
        inner.lastChild?.classList.contains("rest") && inner.lastChild.remove();
        const to = Math.min(kids.length, made + FIRST);
        for (; made < to; made++) { const k = kids[made], name = k.k ?? made; inner.append(row(k, name, path + (k.k == null ? `[${made}]` : /^[A-Za-z_$][\w$]*$/.test(k.k) ? (path ? "." : "") + k.k : `[${JSON.stringify(k.k)}]`))); }
        if (made < kids.length) inner.append(el("button", { class: "rest gbtn", onclick: more }, tr("moreItems", (kids.length - made).toLocaleString(lang()))));
      };
      r.append(body);
      head.fold = on => {
        if (on && !made) more();
        // The first time it has to be laid out shut, so that it can grow.
        if (on) void body.offsetHeight;
        r.classList.toggle("shut", !on);
        r.setAttribute("aria-expanded", String(on));
      };
    }
    return r;
  }
  const top = row(root, null, "");
  box.append(top);
  const heads = () => [...box.querySelectorAll(".leaf")].filter(h => !h.closest(".body") || !h.parentElement.parentElement.closest(".shut"));
  const mark = h => { box.querySelector(".leaf[data-on]")?.removeAttribute("data-on"); h?.setAttribute("data-on", ""); h?.scrollIntoView({ block: "nearest" }); };
  const marked = () => box.querySelector(".leaf[data-on]");
  const toggle = h => h?.fold?.(h.at.r.classList.contains("shut"));
  box.addEventListener("click", e => { const h = e.target.closest(".leaf"); if (h) { mark(h); if (e.detail < 2) toggle(h); } });
  box.addEventListener("dblclick", e => { const h = e.target.closest(".leaf"); if (h && !h.fold) go(h.at.n.l); });
  const text = n => many(n) ? JSON.stringify(plain(n), null, 2) : n.v ?? (n.t === "null" ? "null" : "");
  const plain = n => n.t === "object" ? Object.fromEntries((n.c ?? []).map(k => [k.k, plain(k)])) : n.t === "array" ? (n.c ?? []).map(plain) : n.t === "number" && Number.isFinite(+n.v) ? +n.v : n.t === "bool" ? /^t/i.test(n.v) : n.t === "null" ? null : n.v ?? "";
  box.addEventListener("contextmenu", e => {
    const h = e.target.closest(".leaf");
    e.preventDefault();
    if (!h) return;
    mark(h);
    menu([{ icon: "copy", text: tr("copyValue"), act: () => copy(text(h.at.n)) }, { icon: "link", text: tr("copyName"), off: !h.at.path, act: () => copy(h.at.path) }, null, { icon: "text", text: tr("inText"), act: () => go(h.at.n.l) }], e.clientX, e.clientY);
  });
  box.addEventListener("keydown", e => {
    const h = marked(), all = heads(), at = all.indexOf(h), shut = h?.at.r.classList.contains("shut");
    const k = { ArrowDown: () => mark(all[Math.min(all.length - 1, at + 1)]), ArrowUp: () => mark(all[Math.max(0, at - 1)]), Home: () => mark(all[0]), End: () => mark(all.at(-1)),
      ArrowRight: () => h?.fold && shut ? h.fold(true) : h?.fold && mark(all[at + 1]), ArrowLeft: () => h?.fold && !shut ? h.fold(false) : mark(h?.at.r.parentElement.closest(".twig")?.firstChild), Enter: () => h && go(h.at.n.l) }[e.key];
    if (e.ctrlKey && e.key.toLowerCase() === "c" && h) { e.preventDefault(); copy(text(h.at.n)); } else if (k && !e.ctrlKey && !e.altKey) { e.preventDefault(); k(); }
  });
  /** Opens level by level while it stays easy to look over, at most `most` rows. */
  const unfold = most => {
    let level = [top.firstChild], shown = 1;
    box.classList.add("still");
    while (level.length) {
      const next = [];
      // A level opens whole or not at all.
      shown += level.reduce((a, h) => a + Math.min(FIRST, h.at.n.c?.length ?? 0), 0);
      if (shown > most) break;
      for (const h of level) if (h.fold) { h.fold(true); next.push(...[...h.at.r.lastChild.firstChild.children].map(r => r.firstChild).filter(x => x?.fold)); }
      level = next;
    }
    void box.offsetHeight;
    box.classList.remove("still");
  };
  top.firstChild.fold?.(true);
  unfold(60);
  return { box, unfold: () => unfold(3000), fold: () => { for (const h of box.querySelectorAll(".leaf")) if (h !== top.firstChild) h.fold?.(false); } };
}

/** Only the rows that can be seen are drawn. */
function tableView({ rows, lines, head }, go) {
  const HIGH = 30, names = head ? rows[0] : null, wide = rows.reduce((a, r) => Math.max(a, r.length), 0);
  const all = rows.slice(head ? 1 : 0).map((r, i) => ({ r, l: lines[i + (head ? 1 : 0)], n: i + 1 }));
  const num = s => { const n = (s ?? "").replace(/[\s\u00a0%€$]/g, "").replace(",", "."); return n && Number.isFinite(+n) ? +n : null; };
  const col = Array.from({ length: wide }, (_, c) => {
    const some = all.slice(0, 200).map(x => x.r[c] ?? ""), full = some.filter(Boolean);
    return { w: Math.round(Math.max(64, Math.min(340, Math.max((names?.[c]?.length ?? 2) + 3, ...some.map(s => Math.min(60, s.length))) * 7.4 + 26))), num: full.length > 0 && full.every(s => num(s) !== null) };
  });
  let list = all, by = -1, down = false, on = null;
  const gut = Math.max(46, String(all.length).length * 8 + 26), sum = gut + col.reduce((a, c) => a + c.w, 0);
  const heads = el("div", { class: "heads", style: `width:${sum}px` }, el("span", { style: `width:${gut}px` }), ...col.map((c, i) => el("button", { style: `width:${c.w}px`, class: c.num ? "right" : null, onclick: () => sort(i) }, el("span", {}, names?.[i] ?? String.fromCharCode(65 + i % 26) + (i > 25 ? Math.floor(i / 26) : "")), icon("down"))));
  const canvas = el("div", { class: "sheet", style: `width:${sum}px;height:${all.length * HIGH + 12}px` });
  const box = el("div", { class: "table", tabindex: 0 }, heads, canvas);
  const live = new Map();
  function draw(again) {
    if (again) { for (const e of live.values()) e.remove(); live.clear(); }
    const a = Math.max(0, Math.floor((box.scrollTop - HIGH) / HIGH) - 6), b = Math.min(list.length, Math.ceil((box.scrollTop + box.clientHeight) / HIGH) + 6);
    for (const [i, e] of live) if (i < a || i >= b) { e.remove(); live.delete(i); }
    for (let i = a; i < b; i++) if (!live.has(i)) {
      const x = list[i], e = el("div", { class: "trow" + (i % 2 ? " odd" : ""), style: `transform:translateY(${i * HIGH}px)` }, el("small", { style: `width:${gut}px` }, String(x.n)), ...col.map((c, n) => { const d = el("span", { style: `width:${c.w}px`, class: c.num ? "right" : null }, (x.r[n] ?? "").replaceAll("\n", " ")); d.at = [x, n]; d.toggleAttribute("data-on", on?.[0] === x && on[1] === n); return d; }));
      live.set(i, e); canvas.append(e);
    }
  }
  function sort(c) {
    // Up, down, and back to the order of the file
    if (by !== c) { by = c; down = false; } else if (!down) down = true; else by = -1;
    const text = new Intl.Collator(lang(), { numeric: true, sensitivity: "base" }), v = x => x.r[c] ?? "";
    list = by < 0 ? all : [...all].sort((a, b) => !v(a) !== !v(b) ? (v(a) ? -1 : 1) : (down ? -1 : 1) * (col[c].num ? num(v(a)) - num(v(b)) : text.compare(v(a), v(b))));
    [...heads.children].slice(1).forEach((h, i) => i === by ? h.setAttribute("aria-sort", down ? "descending" : "ascending") : h.removeAttribute("aria-sort"));
    draw(true);
    run(canvas, [{ opacity: .35 }, { opacity: 1 }], { duration: 240, easing: "ease" });
  }
  const pick = d => { on = d?.at ?? null; for (const e of canvas.querySelectorAll("[data-on]")) e.removeAttribute("data-on"); d?.setAttribute("data-on", ""); };
  const cell = e => { const d = e.target.closest(".trow > span"); return d?.at ? d : null; };
  box.addEventListener("scroll", () => draw());
  box.addEventListener("click", e => pick(cell(e)));
  box.addEventListener("dblclick", e => { const d = cell(e); if (d) go(d.at[0].l); });
  box.addEventListener("contextmenu", e => { e.preventDefault(); const d = cell(e); if (!d) return; pick(d); menu([{ icon: "copy", text: tr("copyValue"), act: () => copy(d.at[0].r[d.at[1]] ?? "") }, null, { icon: "text", text: tr("inText"), act: () => go(d.at[0].l) }], e.clientX, e.clientY); });
  box.addEventListener("keydown", e => {
    if (e.ctrlKey && e.key.toLowerCase() === "c" && on) { e.preventDefault(); return copy(on[0].r[on[1]] ?? ""); }
    const step = { ArrowDown: [1, 0], ArrowUp: [-1, 0], ArrowRight: [0, 1], ArrowLeft: [0, -1] }[e.key];
    if (!step || !on || e.ctrlKey) return;
    e.preventDefault();
    const i = Math.max(0, Math.min(list.length - 1, list.indexOf(on[0]) + step[0])), c = Math.max(0, Math.min(wide - 1, on[1] + step[1]));
    const y = i * HIGH, x = gut + col.slice(0, c).reduce((a, k) => a + k.w, 0);
    if (y < box.scrollTop) box.scrollTop = y; else if (y + 2 * HIGH > box.scrollTop + box.clientHeight) box.scrollTop = y + 2 * HIGH - box.clientHeight;
    if (x < box.scrollLeft) box.scrollLeft = x; else if (x + col[c].w > box.scrollLeft + box.clientWidth) box.scrollLeft = x + col[c].w - box.clientWidth;
    draw();
    pick(live.get(i)?.children[c + 1]);
  });
  new ResizeObserver(() => box.isConnected && draw()).observe(box);
  return { box, rows: all.length };
}

/** `p.html` was made by the program (`markdown.rs`), which lets no HTML of the file through. */
function pageView(p, follow) {
  const paper = el("article", { class: "paper" }), box = el("div", { class: "page" }, paper);
  paper.innerHTML = p.html;
  for (const c of paper.querySelectorAll("pre > code")) { const l = /language-([\w#+-]+)/.exec(c.className)?.[1]; if (l) Code.paint(c, l.toLowerCase()); }
  for (const i of paper.querySelectorAll("img")) if (!i.getAttribute("src")) i.replaceWith(el("span", { class: "nopicture", title: i.title }, icon("pictures"), i.alt || i.title));
  for (const t of paper.querySelectorAll("table")) { const w = el("div", { class: "across" }); t.replaceWith(w); w.append(t); }
  for (const a of paper.querySelectorAll("a[href]")) { const h = a.getAttribute("href"); a.title ||= h; }
  paper.addEventListener("click", e => {
    const a = e.target.closest("a");
    if (!a) return;
    e.preventDefault();
    const h = a.getAttribute("href") ?? "";
    if (h.startsWith("#")) { const to = paper.querySelector(`[id="${CSS.escape(h.slice(1))}"]`) ?? [...paper.querySelectorAll("h1, h2, h3, h4, h5, h6")].find(x => slug(x.textContent) === decodeURI(h.slice(1))); to?.scrollIntoView({ behavior: calm.matches ? "auto" : "smooth", block: "start" }); } else follow(h);
  });
  const slug = s => s.trim().toLowerCase().replace(/[^\p{L}\p{N}\s_-]/gu, "").replace(/\s/g, "-");
  const marks = [...paper.querySelectorAll("[data-line]")].map(e => [+e.dataset.line, e]);
  const y = e => e.getBoundingClientRect().top - box.getBoundingClientRect().top + box.scrollTop;
  return {
    box,
    /** Shows what line `n` of the text became. */
    to(n) { const i = marks.findLastIndex(m => m[0] <= n); if (i < 0) { box.scrollTop = 0; return; } const [a, e] = marks[i], [b, f] = marks[i + 1] ?? [a + 1, null], top = y(e), low = f ? y(f) : top + 60; box.scrollTop = n <= 1 ? 0 : top + (low - top) * Math.min(1, (n - a) / Math.max(1, b - a)) - 12; },
    line() { const t = box.scrollTop + 14, i = marks.findLastIndex(m => y(m[1]) <= t); if (i < 0) return 1; const [a, e] = marks[i], next = marks[i + 1]; return next ? Math.round(a + (next[0] - a) * Math.min(1, (t - y(e)) / Math.max(1, y(next[1]) - y(e)))) : a; },
    head(line) { paper.querySelector("#h" + line)?.scrollIntoView({ behavior: calm.matches ? "auto" : "smooth", block: "start" }); },
  };
}
