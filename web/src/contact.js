// One question at a time. A click on a choice goes on by itself; what was chosen stays above and can be changed.
const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];

export function start(form) {
  const W = JSON.parse(form.dataset.words), L = W.limits, steps = $(".steps", form), trail = $(".trail ol", form), back = $("[data-back]", form), bar = $(".dots i", form);
  const html = document.documentElement, calm = matchMedia("(prefers-reduced-motion: reduce)"), f = form.elements;
  const val = n => f[n].value ?? "";
  const path = () => ["kind", ...(val("kind") === "privacy" ? [] : ["place"]), ...(val("kind") === "bug" ? ["more"] : []), "words", "end"];
  const step = id => $(`[data-step=${id}]`, form);
  let at = "kind", pictures = [], busy = false;
  form.classList.add("live");

  // ---- Moving between the questions ----
  const height = () => { steps.style.height = step(at).offsetHeight + "px"; };
  new ResizeObserver(() => height()).observe(steps);
  $$(".step", form).forEach(s => { s.inert = s.dataset.step !== at; new ResizeObserver(() => s.dataset.step === at && height()).observe(s); });
  function go(id, { focus = true, push = true } = {}) {
    if (id === at) return;
    const way = id === "done" || path().indexOf(id) > path().indexOf(at) ? 1 : -1, old = step(at), el = step(id);
    at = id;
    form.style.setProperty("--way", way);
    $$(".step", form).forEach(s => s.classList.remove("in", "out"));
    old.classList.remove("here"); old.classList.add("out"); el.classList.add("here", "in");
    $$(".step", form).forEach(s => { s.inert = s !== el; });
    setTimeout(() => old.classList.remove("out"), calm.matches ? 0 : 340);
    paint(); height();
    if (push) history.pushState({ step: id }, "");
    if (focus) $("h1", el).focus({ preventScroll: true });
    if (scrollY > 120) scrollTo({ top: 0, behavior: calm.matches ? "instant" : "smooth" });
  }
  const on = () => { const p = path(); go(p[p.indexOf(at) + 1]); };
  function paint() {
    const p = path(), i = p.indexOf(at);
    form.dataset.at = at; form.dataset.kind = val("kind");
    back.disabled = at === "kind" || at === "done";
    bar.style.width = (at === "done" ? 100 : i / p.length * 100) + "%";
    const chosen = at === "done" ? [] : ["kind", "place"].filter(k => p.includes(k) && p.indexOf(k) < i && val(k));
    const want = chosen.map(k => [k, $(`[name=${k}]:checked + span b`, form).textContent]);
    [...trail.children].forEach(li => { if (!want.some(([k, t]) => li.dataset.k === k && li.textContent === t)) li.remove(); });
    want.forEach(([k, t], n) => { if (trail.children[n]?.dataset.k === k) return; const li = document.createElement("li"), b = document.createElement("button"); li.dataset.k = k; b.type = "button"; b.textContent = t; b.addEventListener("click", () => go(k)); li.append(b); trail.append(li); });
    f.text.placeholder = W.hints[val("kind")] ?? "";
    $("#h-email").textContent = val("kind") === "privacy" ? W.needed : W.hint;
  }
  // A mouse or finger chooses and goes on. With arrow keys one only looks round; Enter or Space goes on.
  $$(".kinds input, .places input", form).forEach(r => {
    const next = () => { paint(); setTimeout(() => step(at).contains(r) && on(), calm.matches ? 0 : 170); };
    r.addEventListener("click", e => e.detail && next());
    r.addEventListener("keydown", e => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); r.checked = true; next(); } });
  });
  $$("[data-next]", form).forEach(b => b.addEventListener("click", () => { if ((at === "kind" || at === "place") && !val(at)) return $("input", step(at)).focus(); if (at !== "words" || checkText()) on(); }));
  back.addEventListener("click", () => { const p = path(); go(p[p.indexOf(at) - 1]); });
  addEventListener("popstate", e => { const s = e.state?.step ?? "kind"; if (at !== "done" && s !== "done" && path().includes(s)) go(s, { push: false }); });

  // ---- What can be wrong ----
  const wrong = (id, text) => { const e = $("#e-" + id); e.textContent = text; (f[id] instanceof Element) && f[id].toggleAttribute("aria-invalid", !!text); return !text; };
  const checkText = () => { const ok = val("text").trim().length >= L.textMin; wrong("text", ok ? "" : W.few); if (!ok) f.text.focus(); return ok; };
  const checkMail = () => { const m = val("email").trim(), ok = m ? /^[A-Za-z0-9._%+'-]+@[A-Za-z0-9-]+(\.[A-Za-z0-9-]+)+$/.test(m) : val("kind") !== "privacy"; wrong("email", ok ? "" : m ? W.email : W.needed); if (!ok) f.email.focus(); return ok; };
  f.text.addEventListener("input", () => { if (val("text").trim().length >= L.textMin) wrong("text", ""); });
  f.email.addEventListener("input", () => wrong("email", ""));

  // ---- Pictures: drawn anew, so they are small and carry nothing hidden ----
  const drop = $(".drop", form), pick = $("input", drop), list = $(".shots ul", form);
  async function shrink(file) {
    const img = await createImageBitmap(file); let k = Math.min(1, 2400 / Math.max(img.width, img.height));
    for (let q = .9; ; q -= .12, k *= .85) {
      const cv = document.createElement("canvas"); cv.width = Math.max(1, Math.round(img.width * k)); cv.height = Math.max(1, Math.round(img.height * k));
      const x = cv.getContext("2d"); x.fillStyle = "#fff"; x.fillRect(0, 0, cv.width, cv.height); x.drawImage(img, 0, 0, cv.width, cv.height);
      const b = await new Promise(r => cv.toBlob(r, "image/jpeg", q));
      if (b.size <= L.picture) return b;
      if (q < .4) throw 0;
    }
  }
  async function add(files) {
    wrong("pictures", "");
    for (const file of files) {
      if (pictures.length >= L.pictures) { wrong("pictures", W.full); break; }
      const p = {}; pictures.push(p);
      try { p.blob = await shrink(file); } catch { pictures = pictures.filter(x => x !== p); wrong("pictures", W.bad); continue; }
      const li = document.createElement("li"), img = document.createElement("img"), x = document.createElement("button");
      img.src = URL.createObjectURL(p.blob); img.alt = ""; x.type = "button"; x.setAttribute("aria-label", W.remove); x.innerHTML = '<svg class="line" viewBox="0 0 24 24" aria-hidden="true"><path d="M18 6 6 18M6 6l12 12"/></svg>';
      x.addEventListener("click", () => { pictures = pictures.filter(o => o !== p); wrong("pictures", ""); li.classList.add("gone"); setTimeout(() => { li.remove(); URL.revokeObjectURL(img.src); }, calm.matches ? 0 : 260); pick.focus(); });
      p.li = li; li.append(img, x); list.append(li);
    }
  }
  pick.addEventListener("change", () => { add([...pick.files]); pick.value = ""; });
  form.addEventListener("paste", e => { const files = [...e.clipboardData.files].filter(x => x.type.startsWith("image/")); if (at === "words" && files.length) { e.preventDefault(); add(files); } });
  let over = 0;
  const holds = e => at === "words" && e.dataTransfer?.types.includes("Files");
  addEventListener("dragenter", e => { if (holds(e)) { e.preventDefault(); over++; drop.classList.add("over"); } });
  addEventListener("dragleave", () => { if (over && !--over) drop.classList.remove("over"); });
  addEventListener("dragover", e => { if (e.dataTransfer?.types.includes("Files")) e.preventDefault(); });
  addEventListener("drop", e => { if (e.dataTransfer?.types.includes("Files")) e.preventDefault(); if (holds(e)) add([...e.dataTransfer.files]); over = 0; drop.classList.remove("over"); });

  // ---- Sending ----
  const text64 = b => new Promise((ok, no) => { const r = new FileReader(); r.onload = () => ok(r.result.split(",")[1]); r.onerror = no; r.readAsDataURL(b); });
  const send = $("[type=submit]", form);
  form.addEventListener("submit", async e => {
    e.preventDefault();
    if (at === "words") return checkText() && on();
    if (at !== "end") return at === "more" && on();
    if (busy || !checkMail()) return;
    if (!checkText()) return go("words");
    busy = true; send.classList.add("busy"); send.setAttribute("aria-disabled", "true"); $("span", send).textContent = W.sending; wrong("send", "");
    const p = path();
    let number, error, preview = html.hasAttribute("data-preview");
    try {
      if (preview) { await new Promise(r => setTimeout(r, 900)); number = "UA-AB3CD"; }
      else {
        const ready = pictures.filter(x => x.blob);
        const r = await fetch("/api/contact", { method: "POST", headers: { "Content-Type": "application/json" }, signal: AbortSignal.timeout(60000), body: JSON.stringify({ kind: val("kind"), place: p.includes("place") ? val("place") : "", ...(p.includes("more") ? { often: val("often"), system: val("system"), version: val("version") } : {}), text: val("text"), email: val("email").trim(), website: val("website"), lang: html.lang, pictures: await Promise.all(ready.map(x => text64(x.blob))) }) });
        const a = await r.json().catch(() => ({}));
        if (r.ok && a.ticket) number = a.ticket; else error = r.status === 413 ? "too_large" : a.error ?? "any";
      }
    } catch { error = "any"; }
    busy = false; send.classList.remove("busy"); send.removeAttribute("aria-disabled"); $("span", send).textContent = W.send;
    if (!number) {
      const own = W.errors[error]; wrong("send", own ?? W.errors.any + " ");
      if (!own) { const a = document.createElement("a"); a.href = "mailto:" + W.mail; a.textContent = W.mail; $("#e-send").append(a, "."); }
      return;
    }
    $(".number", form).textContent = number; $("[data-after]", form).textContent = val("email") ? W.answer : W.silent; $("[data-preview]", form).hidden = !preview;
    go("done", { push: false });
  });
  $("[data-again]", form).addEventListener("click", () => { const mail = val("email"); form.reset(); f.email.value = mail; pictures.forEach(p => p.li?.remove()); pictures = []; go("kind", { push: false }); });

  step(at).classList.add("here");
  const from = location.hash.slice(1), r = from && $(`.kinds input[value="${CSS.escape(from)}"]`, form);
  if (r) { r.checked = true; go(path()[1], { focus: false }); }
  paint(); height();
  requestAnimationFrame(() => requestAnimationFrame(() => form.classList.add("moving")));
}
