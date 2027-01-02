// The wishlist of the download page: a small form that posts JSON to the service named in data-api (see README.md).
// Turnstile of Cloudflare is loaded only when somebody comes to the form; in the dev server (data-fake) it is not loaded at all.
const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
const SYSTEMS = { win: "windows", mac: "mac", linux: "linux" };
const FAKE = "DEV.FAKE.TURNSTILE.TOKEN";

export function start(form) {
  const W = JSON.parse(form.dataset.words), fake = form.dataset.fake === "1", f = form.elements, box = $(".turn", form), send = $("button[type=submit]", form);
  const done = $(".done", form.parentElement), html = document.documentElement;
  let widget = null, busy = false, loading = null;

  // ---- Turnstile, when somebody comes to the form ----
  let resolve = null, current = new Promise(ok => { resolve = ok; });
  const fresh = () => { current = new Promise(ok => { resolve = ok; }); };
  function turnstile() {
    if (fake) { resolve(FAKE); return Promise.resolve(); }
    return (loading ??= new Promise((ok, no) => {
      const s = document.createElement("script");
      s.src = "https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit"; s.async = true;
      s.onload = () => {
        widget = window.turnstile.render(box, { sitekey: form.dataset.sitekey, callback: t => resolve(t), "expired-callback": () => fresh(), "error-callback": () => fresh() });
        ok();
      };
      s.onerror = () => { loading = null; no(new Error("turnstile")); };
      document.head.append(s);
    }));
  }
  form.addEventListener("focusin", () => { turnstile().catch(() => {}); }, { once: true });
  if (fake) resolve(FAKE);

  // ---- Checking what was written ----
  const say = (name, text) => {
    const p = $("#e-" + name, form), input = f[name];
    if (p) p.textContent = text;
    if (input) text ? input.setAttribute("aria-invalid", "true") : input.removeAttribute("aria-invalid");
  };
  const checks = {
    email: v => (!v ? W.wlNeeded : v.length > 254 || !/^[\x21-\x7e]+$/.test(v) || !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(v) ? W.wlBad : ""),
    firstName: v => (!v ? W.wlNeeded : v.length > 60 ? W.wlBad : ""),
    lastName: v => (!v ? W.wlNeeded : v.length > 60 ? W.wlBad : ""),
    country: v => (/^[A-Z]{2}$/.test(v) ? "" : W.wlNeeded),
    source: v => (["instagram", "facebook", "google", "friend", "other"].includes(v) ? "" : W.wlNeeded),
  };
  const value = n => (n === "country" || n === "source" ? f[n].value : f[n].value.trim());
  Object.keys(checks).forEach(n => {
    f[n].addEventListener("blur", () => { if (f[n].value) say(n, checks[n](value(n))); });
    f[n].addEventListener("input", () => { if (f[n].hasAttribute("aria-invalid")) say(n, checks[n](value(n))); });
    f[n].addEventListener("change", () => { if (f[n].tagName === "SELECT") say(n, checks[n](value(n))); });
  });
  const system = () => SYSTEMS[$("button[data-os][aria-pressed=true]")?.dataset.os] ?? "windows";

  form.addEventListener("submit", async e => {
    e.preventDefault();
    if (busy) return;
    say("send", "");
    let first = null;
    for (const n of Object.keys(checks)) { const m = checks[n](value(n)); say(n, m); if (m && !first) first = f[n]; }
    if (first) { first.focus(); return; }
    busy = true; send.classList.add("busy"); send.disabled = true; $("span", send).textContent = W.wlSending;
    const failed = text => { say("send", text); };
    try {
      await turnstile();
      const cfTurnstileToken = await Promise.race([current, new Promise((_, no) => setTimeout(() => no(new Error("token")), 25000))]);
      const body = { email: value("email"), firstName: value("firstName"), lastName: value("lastName"), country: value("country"), source: value("source"), platform: system(), locale: html.lang, cfTurnstileToken, website: f.website.value };
      const r = await fetch(form.dataset.api, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body), credentials: "omit", referrerPolicy: "no-referrer" });
      if (r.status === 202) finish();
      else { failed(r.status === 429 ? W.wlMany : W.wlFail); if (r.status !== 400) console.warn("wishlist", r.status); }
    } catch (err) {
      console.warn("wishlist", err);
      failed(W.wlFail);
    } finally {
      // a token is good for one try only
      if (!fake && widget !== null) { fresh(); try { window.turnstile.reset(widget); } catch {} }
      busy = false; send.classList.remove("busy"); send.disabled = false; $("span", send).textContent = W.wlSend;
    }
  });

  // ---- Thank you, and one more ----
  function finish() {
    form.hidden = true; $("#wishlist > p.lead")?.setAttribute("hidden", ""); done.hidden = false;
    $("h2", done).focus({ preventScroll: true });
  }
  $("[data-again]", done).addEventListener("click", () => {
    form.reset(); $$("[aria-invalid]", form).forEach(x => x.removeAttribute("aria-invalid")); $$(".wrong", form).forEach(p => { p.textContent = ""; });
    done.hidden = true; form.hidden = false; $("#wishlist > p.lead")?.removeAttribute("hidden");
    f.email.focus();
  });
}
