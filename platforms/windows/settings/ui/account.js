"use strict";
// The page of the Ultra Labs account. Loaded after app.js. Signing in itself is in platforms/windows/drop (account.rs).
// While `state.account_ready` is false no server is set up; signing in then only explains the account and says so.
{
  Object.assign(TEXT, {
    acc_free: ["Appka funguje celá aj bez účtu", "Everything works without an account"],
    acc_in: ["Prihlásiť sa", "Sign in"],
    acc_info: ["Info", "Info"],
    acc_close: ["Zavrieť", "Close"],
    acc_what: ["Jeden účet pre všetky tvoje zariadenia. Appka je zadarmo a funguje celá aj bez neho.", "One account for all your devices. The app is free and works completely without it."],
    acc_a: ["Zariadenia sa spoznajú samy", "Devices know each other"],
    acc_aText: ["uDrop si tvoje počítače overí cez účet, kód netreba.", "uDrop checks your computers through the account, no code needed."],
    acc_b: ["Všetky na jednom mieste", "All in one place"],
    acc_bText: ["Premenuješ ich, alebo odoberieš to, ktoré už nemáš.", "Rename them, or remove one you no longer have."],
    acc_c: ["Tvoje veci ostanú u teba", "Your things stay with you"],
    acc_cText: ["Heslo zadáš len v prehliadači. Súbory a nastavenia ostanú v počítači.", "You type your password only in the browser. Files and settings stay on your computer."],
    acc_soon: ["Prihlásenie ešte pripravujeme. Zatiaľ ti bez neho nič nechýba.", "Signing in is still being prepared. You miss nothing without it for now."],
    acc_face: ["Vybrať iný avatar", "Pick another avatar"],
    acc_faces: ["Vyber si avatar", "Pick your avatar"],
    acc_more: ["Ukázať ďalšie", "Show others"],
    acc_wait: ["Čaká na prehliadač", "Waiting for the browser"],
    acc_cancel: ["Zrušiť", "Cancel"],
    acc_devices: ["Zariadenia", "Devices"],
    acc_this: ["Toto zariadenie", "This device"],
    acc_name: ["Názov zariadenia", "Name of the device"],
    acc_drop: ["Odobrať", "Remove"],
    acc_dropNote: ["Odobraté zariadenie sa odhlási a ostatné mu prestanú veriť.", "A removed device is signed out and the others stop trusting it."],
    acc_out: ["Odhlásiť sa", "Sign out"],
    acc_outNote: ["Odhlásením sa tento počítač odoberie z účtu. Nastavenia a súbory ostanú.", "Signing out takes this computer off the account. Settings and files stay."],
    acc_other: ["Zmeniť účet", "Change account"],
    acc_sure: ["Naozaj?", "Sure?"],
    acc_now: ["práve teraz", "just now"],
    err_taken: ["Tento počítač už patrí k inému účtu. Najprv ho tam odober.", "This computer already belongs to another account. Remove it there first."],
    err_offline: ["Nedá sa pripojiť. Skontroluj internet a skús to znova.", "Cannot connect. Check your internet and try again."],
    err_denied: ["Prihlásenie bolo odmietnuté.", "The sign-in was refused."],
    err_time: ["Prihlásenie trvalo príliš dlho. Skús to znova.", "Signing in took too long. Try again."],
    err_full: ["Účet už má 10 zariadení. Najprv niektoré odober.", "The account already has 10 devices. Remove one first."],
    err_signed_out: ["Prihlásenie vypršalo alebo bolo zrušené inde. Prihlás sa znova.", "You were signed out elsewhere or it expired. Sign in again."],
    err_server: ["Server neodpovedá správne. Skús to neskôr.", "The server does not answer properly. Try again later."],
  });

  let waiting = false, busy = false, sure = "";
  const why = e => TEXT["err_" + e] ? tr("err_" + e) : tr("failed") + e;

  async function signIn() {
    if (waiting) return;
    waiting = true;
    render();
    let failed = "";
    try {
      await backend.call("account_sign_in");
    } catch (e) {
      failed = String(e);
    }
    waiting = false;
    render();
    await reload();
    if (failed && failed !== "cancelled") toast(why(failed));
  }
  /** Each change shows what the server has kept, also after a failure. */
  async function ask(name, args) {
    if (busy) return;
    busy = true;
    sure = "";
    render();
    let failed = "";
    try {
      await backend.call(name, args);
    } catch (e) {
      failed = String(e);
    }
    busy = false;
    render();
    await reload();
    if (failed) toast(why(failed));
    return !failed;
  }
  /** This computer belongs to one account at a time, so it leaves the present one first. */
  const changeAccount = async () => { if (await ask("account_sign_out")) signIn(); };
  /** What cannot be taken back waits for a second click. */
  const twice = (id, label, name, f) => el("button", {
    class: "btn", "data-id": "twice-" + id, disabled: busy, "aria-label": `${tr(sure === id ? "acc_sure" : label)} ${name}`.trim(),
    onblur: () => { if (sure === id) { sure = ""; render(); } },
    onclick: () => { if (sure === id) f(); else { sure = id; render(); } },
  }, tr(sure === id ? "acc_sure" : label));

  const KINDS = {
    laptop: '<rect x="3" y="3.4" width="10" height="7" rx="1.4"/><path d="M1.6 12.8h12.8"/>',
    phone: '<rect x="4.6" y="1.8" width="6.8" height="12.4" rx="1.8"/><path d="M7.2 12h1.6"/>',
    desktop: '<rect x="2" y="2.8" width="12" height="8" rx="1.6"/><path d="M8 10.8v2.4M5.6 13.4h4.8"/>',
  };
  function seen(d) {
    const t = d.seen == null ? NaN : new Date(d.seen).getTime();
    if (d.current || Number.isNaN(t)) return "";
    const m = Math.round((t - Date.now()) / 60000), f = new Intl.RelativeTimeFormat(sk() ? "sk" : "en", { numeric: "auto" });
    return m > -2 ? tr("acc_now") : m > -60 ? f.format(m, "minute") : m > -1440 ? f.format(Math.round(m / 60), "hour") : f.format(Math.round(m / 1440), "day");
  }
  const device = d => el("div", { class: "row device", "data-id": "device-" + d.id },
    el("span", { class: "ico" }, svg(16, KINDS[d.kind === "mac" ? "laptop" : d.kind] ?? KINDS.desktop)),
    el("div", { class: "l" },
      el("input", { type: "text", maxlength: 40, spellcheck: "false", value: d.name, disabled: busy, "aria-label": `${tr("acc_name")} ${d.name}`, onchange: async e => {
        const field = e.target, name = field.value.trim();
        if (name && name !== d.name) await ask("account_rename", { id: d.id, name });
        field.value = state.account?.devices?.find(x => x.id === d.id)?.name ?? d.name;
      } }),
      el("small", {}, d.current ? tr("acc_this") : seen(d))),
    d.current ? null : twice("drop-" + d.id, "acc_drop", d.name, () => ask("account_remove", { id: d.id })));

  /** A question or an explanation over the window; Esc and a click beside it close it. */
  function sheet(name, ...kids) {
    document.querySelector("dialog")?.remove();
    const d = el("dialog", { class: "sheet", "aria-label": name, onclick: e => e.target === e.currentTarget && close() }, el("div", {}, ...kids));
    const close = () => { d.classList.add("bye"); setTimeout(() => d.remove(), matchMedia("(prefers-reduced-motion: reduce)").matches ? 0 : 200); };
    d.addEventListener("cancel", e => { e.preventDefault(); close(); });
    document.body.append(d);
    hideTip();
    d.showModal();
    return close;
  }
  const GOOD = {
    a: '<rect x="1.8" y="3.4" width="8.6" height="6.4" rx="1.4"/><path d="M4 12.4h4.2"/><rect x="10.6" y="6" width="3.6" height="6.8" rx="1.1"/>',
    b: '<path d="M6 4.4h7.4M6 8h7.4M6 11.6h7.4M2.8 4.4h.1M2.8 8h.1M2.8 11.6h.1"/>',
    c: '<path d="M8 1.9 3.2 3.8v3.7c0 3.1 2 5.4 4.8 6.6 2.8-1.2 4.8-3.5 4.8-6.6V3.8zM6.1 7.9l1.4 1.4 2.5-2.6"/>',
  };
  function about() {
    const close = sheet("Ultra Account", el("div", { class: "logo" }, gem()), el("h3", {}, "Ultra Account"), el("p", {}, tr("acc_what")),
      ...Object.entries(GOOD).map(([k, icon]) => el("div", { class: "good" }, el("span", { class: "ico" }, svg(16, icon)), el("div", {}, el("strong", {}, tr("acc_" + k)), el("span", {}, tr(`acc_${k}Text`))))),
      state.account_ready || state.account ? null : el("p", { class: "soon" }, tr("acc_soon")),
      el("div", { class: "does" }, state.account_ready && !state.account ? el("button", { class: "btn", onclick: () => { close(); signIn(); } }, tr("acc_in")) : null, el("button", { class: "btn", autofocus: true, onclick: () => close() }, tr("acc_close"))));
  }
  /** Another blob for this computer; the first one is the present one. */
  function faces() {
    const some = first => [...(first ? [blobSeed()] : []), ...Array.from({ length: first ? 11 : 12 }, () => crypto.randomUUID())];
    const pick = seed => { localStorage.setItem("blob", seed); close(); render(); };
    const all = seeds => el("div", { class: "faces" }, ...seeds.map((seed, i) => el("button", { "aria-label": `${tr("acc_face")} ${i + 1}`, "aria-current": seed === blobSeed() && "true", onclick: () => pick(seed) }, el("ultra-blob", { seed, size: 52 }))));
    const close = sheet(tr("acc_faces"), el("h3", {}, tr("acc_faces")), all(some(true)),
      el("div", { class: "does" }, el("button", { class: "btn", onclick: e => e.currentTarget.closest("dialog").querySelector(".faces").replaceWith(all(some())) }, tr("acc_more")), el("button", { class: "btn", onclick: () => close() }, tr("acc_close"))));
  }

  PAGES.account.body = () => {
    const a = state.account, own = !a?.picture && !a?.id;
    const who = el("div", { class: "who", "data-id": "who" },
      el("div", { class: "face" }, avatar(92, waiting ? "thinking" : null),
        own ? el("button", { class: "badge", "aria-label": tr("acc_face"), title: tr("acc_face"), onclick: faces }, svg(16, '<path d="M3.4 12.6l.6-2.7 6.3-6.3a1.2 1.2 0 0 1 1.7 0l.4.4a1.2 1.2 0 0 1 0 1.7L6.1 12z"/>')) : null),
      el("strong", {}, a?.name ?? tr(waiting ? "acc_wait" : "signedOut")), el("small", {}, a?.mail ?? "Ultra Account"),
      el("div", { class: "does" },
        a ? null : el("button", { class: "btn", "data-id": "acc_in", onclick: () => waiting ? backend.call("account_cancel") : state.account_ready ? signIn() : about() }, tr(waiting ? "acc_cancel" : "acc_in")),
        ...(a && state.account_ready ? [twice("other", "acc_other", "", changeAccount), twice("out", "acc_out", "", () => ask("account_sign_out"))] : []),
        el("button", { class: "btn", "data-id": "acc_info", onclick: about }, tr("acc_info"))),
      a && !state.account_ready ? null : el("p", {}, tr(a ? "acc_outNote" : "acc_free")));
    if (!a) return [card(who)];
    const all = [...(a.devices ?? [])].sort((x, y) => !!y.current - !!x.current);
    return [
      card(who),
      ...(all.length ? [head("acc_devices", "acc_dropNote"), card(...all.map(device))] : []),
    ];
  };

  // Another computer may have changed the list.
  const before = go;
  go = (p, find) => {
    const from = page;
    before(p, find);
    if (p === "account" && from !== p) {
      sure = "";
      if (state.account && state.account_ready) ask("account_refresh");
    }
  };
}
