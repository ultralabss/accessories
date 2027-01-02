"use strict";
// The page of the app lock. Loaded after app.js; it adds itself to PAGES and TEXT. The lock itself is in platforms/windows/lock.
{
  Object.assign(TEXT, {
    lock: ["Zámok appiek", "App lock"],
    lockIntro: ["Vybrané appky sa otvoria až po Windows Hello alebo PIN-e.", "Chosen apps open only after Windows Hello or a PIN."],
    load_lock: ["Zisťujem, čo je zamknuté.", "Checking what is locked."],
    load_lock_add: ["Hľadám appky, ktoré sa dajú zamknúť.", "Looking for apps that can be locked."],
    lock_on: ["Zamykať appky", "Lock apps"],
    lock_apps: ["Zamknuté appky", "Locked apps"],
    lock_none: ["Zatiaľ nie je zamknutá žiadna appka.", "No app is locked yet."],
    lock_add: ["Pridať appku", "Add an app"],
    lock_hello: ["Windows Hello", "Windows Hello"],
    lock_helloNote: ["Tvár, odtlačok alebo PIN Windowsu.", "Face, fingerprint or the PIN of Windows."],
    lock_helloMissing: ["Windows Hello v tomto počítači nie je nastavené. Zapneš ho v nastaveniach Windowsu, Kontá, Možnosti prihlásenia.", "Windows Hello is not set up on this PC. Turn it on in the settings of Windows, Accounts, Sign-in options."],
    lock_pin: ["PIN zámku", "PIN of the lock"],
    lock_pinNote: ["Samostatný PIN len pre zámok. S Windows Hello je ako záloha.", "A PIN of its own, only for the lock. Beside Windows Hello it is a backup."],
    lock_pinSet: ["Nastaviť", "Set"],
    lock_pinChange: ["Zmeniť", "Change"],
    lock_again: ["Zamknúť znova", "Lock again"],
    lock_againNote: ["Minúty sa rátajú od minimalizovania alebo zavretia appky. Po zamknutí Windowsu sa zamkne hneď.", "Minutes count from when the app is minimized or closed. Locking Windows locks it at once."],
    lock_close: ["Po zavretí", "When closed"],
    lock_one: ["Po 1 minúte", "After 1 minute"],
    lock_five: ["Po 5 minútach", "After 5 minutes"],
    lock_fifteen: ["Po 15 minútach", "After 15 minutes"],
    lock_true: ["Čo od zámku čakať", "What to expect"],
    lock_yes: ["Chráni", "Protects"],
    lock_yesText: ["Kto si sadne k tvojmu odomknutému počítaču, zamknutú appku len tak neotvorí.", "Somebody who sits down at your unlocked PC cannot simply open a locked app."],
    lock_no: ["Nechráni", "Does not protect"],
    lock_noText: ["Zámok obíde každý, kto ukončí Ultra Accessories. Súbory appky a jej oznámenia ostávajú prístupné, obsah okna môže na chvíľu preblysnúť a posledný obrázok ostáva v Alt+Tab od Windowsu. Pred cudzími zamkni celý Windows cez Win+L.", "Anyone who quits Ultra Accessories gets past the lock. The app's files and notifications stay accessible, a window may flash for a moment, and its last picture stays in Alt+Tab of Windows. Against strangers lock all of Windows with Win+L."],
    lock_out: ["Keď nevieš odomknúť", "If you cannot unlock"],
    lock_outText: ["V okne zámku zvoľ Neviem odomknúť a o hodinu sa zámok zruší. Alebo ukonči Ultra Accessories, appky sa potom otvoria ako predtým.", "Choose I cannot unlock in the lock's window and the lock is removed in an hour. Or quit Ultra Accessories, and apps open as before."],
    lock_reset: ["Zámok sa zruší o", "The lock is removed in"],
    lock_find: ["Nájsť appku", "Find an app"],
    lock_open: ["otvorená", "open"],
    lock_do: ["Zamknúť", "Lock"],
    lock_done: ["Zamknutá", "Locked"],
    lock_left: ["Hry a súčasti Windowsu tu nie sú. Anticheat by si zámok mohol pomýliť s podvádzaním a bez Windowsu by si sa nedostal k počítaču.", "Games and parts of Windows are not listed. An anticheat could take the lock for cheating, and without Windows you could not use your PC."],
  });

  /** What the program said last, and why it could not. */
  let now, list, failed = {}, busy = false, query = "";
  const reading = {};
  async function read(what, take) {
    if (reading[what]) return;
    reading[what] = true;
    failed[what] = "";
    try {
      take(await backend.call(what));
    } catch (e) {
      failed[what] = String(e);
    }
    reading[what] = false;
    if (top_(page) === "lock") render();
  }
  const readNow = () => read("lock_state", s => { now = s; });
  const readList = () => read("lock_programs", l => { list = l; });

  /** Runs a change; Windows Hello or the PIN may be asked for meanwhile. */
  async function ask(name, args) {
    if (busy) return;
    busy = true;
    $("toast").classList.remove("on");
    render();
    try {
      await backend.call(name, args);
    } catch (e) {
      toast(tr("failed") + e);
    }
    busy = false;
    await readNow();
  }

  const say = (id, k) => el("div", { class: "row say", "data-id": id }, el("div", { class: "l" }, el("strong", {}, tr(k)), el("span", {}, tr(k + "Text"))));
  const picture = a => a.icon ? el("img", { class: "appicon", src: a.icon, alt: "" }) : el("span", { class: "appicon" });
  const app = (a, ...rest) => el("div", { class: "row app", "data-id": a.key, hidden: !!a.hidden }, picture(a), el("span", { class: "l" }, a.name), ...rest);

  function body() {
    if (!now) {
      if (!failed.lock_state) readNow();
      return [loading("lock", failed.lock_state, () => { readNow(); render(); })];
    }
    const some = now.apps.length > 0, ways = now.hello || now.pin;
    return [
      some ? card(row("lock_on", tr("lock_on"), null, toggle(tr("lock_on"), now.on, on => ask("lock_turn", { on }))),
        ...under(now.reset != null ? row("lock_reset", tr("lock_reset"), null, el("span", { class: "v" }, Math.max(1, now.reset) + " min")) : null)) : null,
      head("lock_apps"),
      card(...(some ? now.apps.map(a => app(a, el("button", { class: "x", disabled: busy, "aria-label": `${tr("remove")} ${a.name}`, title: tr("remove"), onclick: () => ask("lock_remove", { key: a.key }) }, svg(10, CROSS)))) : [row("lock_none", el("span", { class: "v" }, tr("lock_none")))]),
        link("lock_add")),
      ways ? card(
        row("lock_hello", tr("lock_hello"), tr(now.ready ? "lock_helloNote" : "lock_helloMissing"), toggle(tr("lock_hello"), now.hello, on => ask("lock_hello", { on }), busy || !now.ready && !now.hello)),
        row("lock_pin", tr("lock_pin"), tr("lock_pinNote"), el("button", { class: "btn", disabled: busy, onclick: () => ask("lock_pin") }, tr(now.pin ? "lock_pinChange" : "lock_pinSet"))),
        row("lock_again", tr("lock_again"), tr("lock_againNote"), again())) : null,
      head("lock_true"),
      card(say("lock_yes", "lock_yes"), say("lock_no", "lock_no"), say("lock_out", "lock_out")),
    ].filter(Boolean);
  }
  function again() {
    const m = menu("lock_again", tr("lock_again"), ["close", "one", "five", "fifteen"].map(v => [v, tr("lock_" + v)]), now.again);
    m.on.change = e => ask("lock_again", { when: e.currentTarget.value });
    return m;
  }

  const fits = a => fold(a.name).includes(fold(query.trim()));
  function adding() {
    // Read anew every time the page is opened, as other programs may be open by then.
    if (!now && !failed.lock_state) readNow();
    if (!list || !now) {
      if (!list && !failed.lock_programs) readList();
      return [loading("lock_add", failed.lock_programs || failed.lock_state, () => { failed = {}; render(); })];
    }
    const locked = new Set(now.apps.map(a => a.key));
    return [
      card(row("lock_find", tr("lock_find"), tr("lock_left"), el("input", { type: "text", spellcheck: "false", value: query, "aria-label": tr("lock_find"), oninput: e => {
        query = e.currentTarget.value;
        for (const r of $("page").querySelectorAll(".row.app")) r.hidden = !fits(list.find(a => a.key === r.dataset.id));
      } }))),
      card(...list.map(a => app({ ...a, hidden: !fits(a) }, a.open ? el("span", { class: "v" }, tr("lock_open")) : null,
        locked.has(a.key) ? el("span", { class: "v" }, tr("lock_done")) : el("button", { class: "btn", disabled: busy, "aria-label": `${tr("lock_do")} ${a.name}`, onclick: () => ask("lock_add", { app: { key: a.key, name: a.name, source: a.source } }) }, tr("lock_do"))))),
    ];
  }

  const icon = '<rect class="f" x="3.4" y="7" width="9.2" height="6.6" rx="1.8"/><path d="M5.4 7V5.2a2.6 2.6 0 0 1 5.2 0V7"/>';
  PAGES.lock = { color: "#5856d6", icon, finds: ["lock_on", "lock_apps", "lock_hello", "lock_pin", "lock_again"], intro: true, body };
  PAGES.lock_add = { parent: "lock", color: "#34c759", icon: '<path d="M8 3.4v9.2M3.4 8h9.2"/>', finds: [], body: adding };

  // Fresh data whenever one of the pages is opened; what was read before shows until then.
  const before = go;
  go = (p, find) => {
    const from = page;
    before(p, find);
    if (top_(p) === "lock" && from !== p) {
      failed = {};
      readNow();
      if (p === "lock_add") readList();
    }
  };
  backend.onChange(() => top_(page) === "lock" && !busy && readNow());
}
