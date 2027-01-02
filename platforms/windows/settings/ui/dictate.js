"use strict";
// The page of the dictation. What listens and recognises is in platforms/windows/dictate.
// Loaded after app.js; it adds itself to PAGES, TEXT and DEFAULTS.
{
  Object.assign(DEFAULTS, { dictate: "0", dictate_key: "Win+Shift+D" });
  Object.assign(TEXT, {
    dictate: ["Diktovanie", "Dictation"],
    dictateIntro: ["Hovor po slovensky a text sa napíše tam, kde práve píšeš.", "Speak Slovak and the text is typed where you are writing."],
    dictate_on: ["Diktovanie po slovensky", "Slovak dictation"],
    dictate_onNote: ["Pri zapnutí sa raz stiahne slovenčina zo služieb Hugging Face a PyPI. Potom všetko beží len v tomto počítači, bez internetu, a čo povieš, sa nikam neposiela ani neukladá. Kým diktuješ, zaberie asi 1,3 GB pamäte.", "Turning it on downloads Slovak once from Hugging Face and PyPI. After that everything runs on this computer without the internet, and what you say is not sent or stored anywhere. It takes about 1.3 GB of memory while you dictate."],
    dictate_key: ["Skratka", "Shortcut"],
    dictate_keyNote: ["Stlač ju, hovor a stlač ju znova. Alebo ju drž, kým hovoríš. Esc nahrávku zahodí. Inú skratku nastavíš kliknutím.", "Press it, speak, and press it again. Or hold it while you speak. Esc discards the recording. Click to set another shortcut."],
    dictate_down: ["Sťahuje sa slovenčina", "Downloading Slovak"],
    dictate_downNote: ["Okno môžeš zavrieť, sťahovanie pokračuje. Keď skončí, dáme ti vedieť.", "You can close this window, the download goes on. We will tell you when it is done."],
    dictate_net: ["Sťahovanie prerušil internet", "The connection was lost"],
    dictate_netNote: ["Bude pokračovať tam, kde prestalo.", "It goes on where it stopped."],
    dictate_disk: ["Slovenčina sa nedala uložiť na disk", "Slovak could not be saved to the disk"],
    dictate_diskNote: ["Skontroluj, či máš na disku voľné aspoň 1 GB.", "Check that at least 1 GB is free on the disk."],
    dictate_changed: ["Súbor na serveri sa zmenil", "The file on the server has changed"],
    dictate_changedNote: ["Z bezpečnosti sme ho nepoužili. Skús to znova alebo počkaj na novšiu verziu appky.", "To be safe, we did not use it. Try again or wait for a newer version of the app."],
    dictate_again: ["Skúsiť znova", "Try again"],
    dictate_files: ["Stiahnutá slovenčina", "Downloaded Slovak"],
    dictate_filesNote: ["Ostáva na disku, aby sa pri ďalšom zapnutí nesťahovala znova.", "It stays on the disk so that it is not downloaded again next time."],
  });

  /** `{ ready, done, total, fault }`; unknown until the program answers. */
  let at = null;
  const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
  async function ask() {
    const now = await backend.call("dictate_state").catch(() => null);
    if (same(now, at)) return;
    at = now;
    if (page === "dictate") render();
  }
  setInterval(() => document.visibilityState === "visible" && page === "dictate" && ask(), 700);

  const mb = n => `${Math.round(n / 1e6)} MB`;
  async function turn(on) {
    await set("dictate", on ? "1" : "0");
    if (on && val("dictate") === "1") await change("open_dictate");
    await ask();
  }
  async function again() {
    at = { ...at, fault: "" };
    render();
    await change("open_dictate");
  }

  PAGES.dictate = {
    color: "#30b0c7",
    icon: '<rect x="5.9" y="1.9" width="4.2" height="7.6" rx="2.1"/><path d="M3.4 7.6a4.6 4.6 0 0 0 9.2 0M8 12.2v2"/>',
    finds: ["dictate_on", "dictate_key"],
    intro: true,
    body: () => {
      if (!at) ask();
      const on = val("dictate") === "1", { ready, done, total, fault } = at ?? { ready: true, done: 0, total: 0, fault: "" };
      const main = row("dictate_on", tr("dictate_on"), tr("dictate_onNote"), !on && !ready && !done && total ? el("span", { class: "v" }, mb(total)) : null, toggle(tr("dictate_on"), on, turn));
      if (!on) {
        return [card(main), done || (at && ready)
          ? card(row("dictate_files", tr("dictate_files"), tr("dictate_filesNote"), el("span", { class: "v" }, mb(done)), el("button", { class: "btn", onclick: () => change("dictate_remove").then(ask) }, tr("remove"))))
          : null].filter(Boolean);
      }
      const how = ready ? null
        : fault ? row("dictate_fault", tr("dictate_" + fault), tr(`dictate_${fault}Note`), el("button", { class: "btn", onclick: again }, tr("dictate_again")))
        : el("div", { class: "row busy", "data-id": "dictate_down" },
          el("div", { class: "l" }, el("span", { role: "status" }, tr("dictate_down")), info(tr("dictate_down"), tr("dictate_downNote")), el("i", {}, el("b", { style: `width:${done / total * 100}%` }))),
          el("span", { class: "v" }, `${Math.round(done / 1e6)} ${tr("optOf")} ${mb(total)}`));
      return [card(main, ...under(how)), card(hotkeyRow("dictate_key", "dictate_key", "dictate_keyNote"))];
    },
  };
}
