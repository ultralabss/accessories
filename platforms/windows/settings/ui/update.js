"use strict";
// New versions, on the page About. Loaded after app.js. What asks, downloads and installs is in src/update.rs and src/install.rs.
{
  Object.assign(TEXT, {
    updates: ["Automatické aktualizácie", "Automatic updates"],
    updatesNote: ["Raz za deň sa opýtame GitHubu na novú verziu a stiahneme ju. O tebe ani o počítači sa nič neposiela a účet netreba. Nainštaluje sa, až keď klikneš.", "Once a day we ask GitHub for a new version and download it. Nothing about you or the computer is sent and no account is needed. It is installed only when you click."],
    upNew: ["Čo je nové", "What is new"],
    upCheck: ["Skontrolovať", "Check"],
    upAgain: ["Skúsiť znova", "Try again"],
    upInstall: ["Aktualizovať", "Update"],
    upNever: ["Nová verzia", "New version"],
    upLatest: ["Máš najnovšiu verziu", "You have the newest version"],
    upAsking: ["Hľadá sa nová verzia", "Looking for a new version"],
    upLoading: ["Sťahuje sa verzia", "Downloading version"],
    upReady: ["Pripravená verzia", "Ready: version"],
    upReadyNote: ["Appka sa na pár sekúnd zavrie a otvorí v novej verzii. Nastavenia ostanú a úvodné nastavenie sa neukáže. Keby sa nová verzia nespustila, vráti sa táto.", "The app closes for a few seconds and opens in the new version. Settings stay and the first setup does not come back. If the new version does not start, this one returns."],
    upWorking: ["Aktualizuje sa", "Updating"],
    upFailed: ["Nespustila sa verzia", "Did not start: version"],
    upFailedNote: ["Vrátili sme predošlú, nič sa nestratilo. Ponúkneme ti až ďalšiu verziu.", "We put the previous one back and nothing was lost. The next version will be offered again."],
    upNone: ["Aktualizácie v tejto zostave nie sú", "This build has no updates"],
    upNoneNote: ["Chýba v nej podpisový kľúč, podľa ktorého by spoznala pravú verziu.", "It lacks the signing key by which it would know a genuine version."],
    up_net: ["Nedá sa pripojiť", "Cannot connect"],
    up_netNote: ["Skontroluj internet. Sťahovanie pokračuje tam, kde prestalo.", "Check your internet. The download goes on where it stopped."],
    up_disk: ["Nová verzia sa nedala uložiť", "The new version could not be saved"],
    up_diskNote: ["Skontroluj voľné miesto a či je appka v priečinku, do ktorého môžeš zapisovať.", "Check the free space, and that the app is in a folder you may write to."],
    up_changed: ["Súbor nesedí s podpisom", "The file does not match its signature"],
    up_changedNote: ["Z bezpečnosti sme ho nepoužili.", "To be safe, we did not use it."],
    up_busy: ["Ešte sa kopírujú súbory", "Files are still being copied"],
    up_busyNote: ["Počkaj, kým sa dokončí kopírovanie, rozbaľovanie alebo posielanie, a skús to znova.", "Wait until copying, unpacking or sending is done and try again."],
    up_open: ["Niektoré naše okno sa nezavrelo", "One of our windows did not close"],
    up_openNote: ["Zavri ho a skús to znova.", "Close it and try again."],
  });

  /** `{ possible, working, next, done, ready, here, note }`; unknown until the program answers. */
  let at = null, asked = 0, installing = false;
  const plain = v => v.replace(/\.0\.0$/, "");
  const mb = n => Math.round(n / 1e6);
  const shown = () => page === "about";

  async function ask() {
    const now = await backend.call("update_state").catch(() => null);
    // The program that was started needs a moment before it says that it works.
    if (now?.working) asked = 0;
    // The window is closed by a successful installation, so a finished one has failed.
    if (installing && Date.now() - asked > 4000 && now && !now.working) installing = false;
    if (JSON.stringify(now) === JSON.stringify(at)) return;
    at = now;
    if (shown()) render();
  }
  setInterval(() => document.visibilityState === "visible" && shown() && ask(), 800);
  const working = () => at.working || Date.now() - asked < 4000;

  async function look() {
    asked = Date.now();
    render();
    await change("update_look");
  }
  async function install() {
    installing = true;
    asked = Date.now();
    render();
    await change("update_install");
  }

  const when = s => {
    const m = Math.round((s * 1000 - Date.now()) / 60000), f = new Intl.RelativeTimeFormat(sk() ? "sk" : "en", { numeric: "auto" });
    return m > -60 ? f.format(Math.min(0, m), "minute") : m > -1440 ? f.format(Math.round(m / 60), "hour") : f.format(Math.round(m / 1440), "day");
  };
  const button = (text, f, main) => el("button", { class: main ? "btn main" : "btn", "data-id": "upDo", onclick: f }, tr(text));

  /** One row that always says how it is; it keeps its place while it changes. */
  function status() {
    const { possible, next, done, ready, note } = at;
    const r = (text, hint, ...rest) => row("upStatus", text, hint, ...rest);
    if (!possible) return r(tr("upNone"), tr("upNoneNote"));
    if (installing) return r(tr("upWorking"), tr("upReadyNote"), gem());
    if (next && !ready && working()) {
      return el("div", { class: "row busy", style: "min-height:46px", "data-id": "upLoading" },
        el("div", { class: "l" }, el("span", { role: "status" }, `${tr("upLoading")} ${plain(next.version)}`), el("i", {}, el("b", { style: `width:${done / next.size * 100}%` }))),
        el("span", { class: "v" }, `${mb(done)} ${tr("optOf")} ${mb(next.size)} MB`));
    }
    if (working()) return r(tr("upAsking"), null, gem());
    if (note.fault) {
      const here = ["busy", "open"].includes(note.fault) && ready;
      return r(tr("up_" + note.fault), tr(`up_${note.fault}Note`), button("upAgain", here ? install : look));
    }
    if (ready) return r(`${tr("upReady")} ${plain(next.version)}`, tr("upReadyNote"), button("upInstall", install, true));
    if (note.failed) return r(`${tr("upFailed")} ${plain(note.failed)}`, tr("upFailedNote"), button("upCheck", look));
    return r(tr(note.checked && !next ? "upLatest" : "upNever"), null, note.checked ? el("span", { class: "v" }, when(note.checked)) : null, button("upCheck", look));
  }

  const before = PAGES.about.body;
  PAGES.about.finds = ["version", "updates", ...PAGES.about.finds.filter(f => f !== "version")];
  PAGES.about.body = () => {
    const [top, ...rest] = before();
    if (!at) { ask(); return [top, ...rest]; }
    const news = (at.next ?? at.here)?.[sk() ? "sk" : "en"] ?? [];
    return [top,
      card(status(), at.possible ? flag("updates", "updates", "updatesNote") : null),
      ...(news.length ? [head("upNew"), card(...news.map((n, i) => el("div", { class: "row", "data-id": "new" + i }, el("span", { class: "l wrap" }, n))))] : []),
      ...rest];
  };
}
