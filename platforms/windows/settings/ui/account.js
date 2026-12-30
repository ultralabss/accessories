"use strict";
// The page of the Ultra Labs account. Loaded after app.js. Signing in itself is in platforms/windows/drop (account.rs).
// While `state.account_ready` is false no server is set up, and the page offers no signing in at all.
{
  Object.assign(TEXT, {
    acc_free: ["Appka funguje celá aj bez účtu", "Everything works without an account"],
    acc_freeText: ["Účet len prepojí tvoje zariadenia, aby sa hneď spoznali.", "An account only links your devices, so that they know each other at once."],
    acc_in: ["Prihlásiť sa", "Sign in"],
    acc_inNote: ["Otvorí sa prehliadač. Heslo zadáš len tam, appka ho neuvidí.", "Your browser opens. You type your password only there; the app never sees it."],
    acc_go: ["Prihlásiť", "Sign in"],
    acc_wait: ["Čaká na prehliadač", "Waiting for the browser"],
    acc_cancel: ["Zrušiť", "Cancel"],
    acc_devices: ["Zariadenia", "Devices"],
    acc_this: ["Toto zariadenie", "This device"],
    acc_name: ["Názov zariadenia", "Name of the device"],
    acc_drop: ["Odobrať", "Remove"],
    acc_dropNote: ["Odobraté zariadenie sa odhlási a ostatné mu prestanú veriť.", "A removed device is signed out and the others stop trusting it."],
    acc_out: ["Odhlásiť sa", "Sign out"],
    acc_outNote: ["Tento počítač sa odoberie z účtu. Nastavenia a súbory ostanú.", "Takes this computer off the account. Settings and files stay."],
    acc_leave: ["Odhlásiť", "Sign out"],
    acc_sure: ["Naozaj?", "Sure?"],
    acc_now: ["práve teraz", "just now"],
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
  }
  /** What cannot be taken back waits for a second click. */
  const twice = (id, label, name, f) => el("button", {
    class: "btn", disabled: busy, "aria-label": `${tr(sure === id ? "acc_sure" : label)} ${name}`.trim(),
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

  PAGES.account.body = () => {
    const who = el("div", { class: "intro", "data-id": "who" }, avatar(), accountText()), a = state.account;
    if (!a) {
      return [
        card(who, state.account_ready
          ? row("acc_in", tr(waiting ? "acc_wait" : "acc_in"), tr("acc_inNote"), el("button", { class: "btn", onclick: () => waiting ? backend.call("account_cancel") : signIn() }, tr(waiting ? "acc_cancel" : "acc_go")))
          : null),
        card(el("div", { class: "row say", "data-id": "acc_free" }, el("div", { class: "l" }, el("strong", {}, tr("acc_free")), state.account_ready ? el("span", {}, tr("acc_freeText")) : null))),
      ];
    }
    const all = [...(a.devices ?? [])].sort((x, y) => !!y.current - !!x.current);
    return [
      card(who),
      ...(all.length ? [head("acc_devices", "acc_dropNote"), card(...all.map(device))] : []),
      ...(state.account_ready ? [card(row("acc_out", tr("acc_out"), tr("acc_outNote"), twice("out", "acc_leave", "", () => ask("account_sign_out"))))] : []),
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
