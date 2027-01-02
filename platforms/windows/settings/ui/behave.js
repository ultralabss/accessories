"use strict";
// The page about how Windows behaves. What it switches is in platforms/windows/helpers.
// Loaded after app.js; it adds itself to PAGES, TEXT and DEFAULTS.
{
  Object.assign(DEFAULTS, { win_return: "1", reopen: "1", focus_keep: "0", sound_keep: "0", mic_keep: "0", mic_hotkey: "", unzip: "0", unzip_bin: "0", keys_app: "0", keys_fixed: "0", keys_clean: "0", corner_tl: "none", corner_tr: "none", corner_bl: "none", corner_br: "none" });
  Object.assign(TEXT, {
    behave: ["Správanie", "Behavior"],
    behaveIntro: ["Opraví, čo na Windowse najviac hnevá.", "Fixes what annoys most about Windows."],
    win_return: ["Vrátiť okná po uspaní monitora", "Return windows after a monitor sleeps"],
    win_returnNote: ["Keď sa monitor znova zapne alebo pripojí, okná sa vrátia tam, kde boli.", "When a monitor turns on or is connected again, windows go back to where they were."],
    focus_keep: ["Nepustiť iné okno pred písanie", "Keep other windows away while typing"],
    focus_keepNote: ["Keď píšeš a iná appka sa otvorí pred tebou, klávesnica sa hneď vráti a tá appka len upozorní, že niečo chce.", "If another app opens in front of you while you type, you get the keyboard back at once and that app only signals that it wants something."],
    unzip: ["Rozbaliť archív hneď po stiahnutí", "Extract archives right after download"],
    unzipNote: ["ZIP, 7Z, RAR a TAR sa rozbalia do priečinka v Stiahnutých. Keď má archív viac častí, počká sa na všetky. Archív s heslom ostane tak, ako je.", "ZIP, 7Z, RAR and TAR are extracted into a folder in Downloads. If an archive has several parts, all of them are awaited. One with a password stays as it is."],
    unzip_bin: ["Rozbalený archív presunúť do koša", "Move the extracted archive to the bin"],
    unzip_binNote: ["Ostane len priečinok. Archív sa dá z koša vrátiť.", "Only the folder stays. The archive can be brought back from the bin."],
    behave_reopen: ["Obnovenie práce", "Pick up where you left off"],
    reopen: ["Ponúknuť po reštarte, čo bolo otvorené", "Offer what was open after a restart"],
    reopenNote: ["Po prihlásení sa island spýta, či má znova otvoriť appky, priečinky a dokumenty. Neuložený text sa nevráti. Zoznam ostáva len v tomto počítači.", "After you sign in, the island asks whether to open your apps, folders and documents again. Unsaved text does not come back. The list stays on this computer."],
    reopenNow: ["Otvoriť, čo bolo pred reštartom", "Open what was there before the restart"],
    reopenNowNote: ["Okná sa vrátia aj na svoje miesta.", "Windows also go back to their places."],
    reopenNone: ["Všetko je otvorené", "Everything is open"],
    behave_sound: ["Zvuk a mikrofón", "Sound and microphone"],
    sound_keep: ["Neprepínať zvuk na nové zariadenie", "Do not switch sound to a new device"],
    sound_keepNote: ["Zvuk ostane na zvolenom zariadení, aj keď pripojíš slúchadlá alebo monitor. Prepneš ho v ovládacom centre.", "Sound stays where you put it when headphones or a monitor are connected. Switch it in the control center."],
    mic_keep: ["Neprepínať mikrofón na nové zariadenie", "Do not switch the microphone to a new device"],
    mic_keepNote: ["Bluetooth slúchadlá hrajú lepšie, keď sa nepoužíva ich mikrofón.", "Bluetooth headphones sound better while their microphone is not used."],
    mic_hotkey: ["Skratka na stlmenie mikrofónu", "Shortcut to mute the microphone"],
    mic_hotkeyNote: ["Stlmí mikrofón vo všetkých appkách naraz. Klikni na skratku a stlač novú, Esc zruší zmenu.", "Mutes the microphone in all apps at once. Click the shortcut and press a new one, Esc cancels."],
    behave_keys: ["Klávesnica", "Keyboard"],
    keys_app: ["Každej appke jej klávesnicu", "A keyboard layout for each app"],
    keys_appNote: ["Appka sa otvorí so slovenskou alebo anglickou klávesnicou podľa toho, ktorá v nej bola naposledy.", "An app opens with the keyboard layout you last used in it."],
    keys_fixed: ["Neprepínať klávesnicu cez Alt + Shift", "Do not switch layouts with Alt + Shift"],
    keys_fixedNote: ["Vypne aj Ctrl + Shift. Win + medzerník funguje ďalej.", "Also turns off Ctrl + Shift. Win + Space still works."],
    keys_clean: ["Odstrániť klávesnice, ktoré nemáš v zozname", "Remove layouts that are not in your list"],
    keys_cleanNote: ["Windows občas sám pridá anglickú klávesnicu, ktorá v jeho nastaveniach nie je.", "Windows sometimes adds an English layout that its settings do not show."],
    behave_corners: ["Rohy obrazovky", "Screen corners"],
    corners: ["Čo urobí roh, keď doň prídeš myšou", "What a corner does when the pointer reaches it"],
    corner_tl: ["Vľavo hore", "Top left"],
    corner_tr: ["Vpravo hore", "Top right"],
    corner_bl: ["Vľavo dole", "Bottom left"],
    corner_br: ["Vpravo dole", "Bottom right"],
    act_none: ["Nič", "Nothing"],
    act_desktop: ["Ukázať plochu", "Show the desktop"],
    act_windows: ["Všetky okná", "All windows"],
    act_search: ["Hľadanie", "Search"],
    act_lock: ["Zamknúť", "Lock"],
    act_off: ["Vypnúť obrazovku", "Turn off the screen"],
  });
  const CORNERS = ["tl", "tr", "bl", "br"].map(c => "corner_" + c);
  const ACTS = ["none", "desktop", "windows", "search", "lock", "off"];

  PAGES.behave = {
    color: "#ff9f0a",
    icon: '<path d="M2.4 5.2h6.2M12.4 5.2h1.2M2.4 10.8h1.2M7.4 10.8h6.2"/><circle cx="10.5" cy="5.2" r="1.9"/><circle cx="5.5" cy="10.8" r="1.9"/>',
    finds: ["win_return", "focus_keep", "unzip"],
    intro: true,
    body: () => [
      card(flag("win_return", "win_return", "win_returnNote"), flag("focus_keep", "focus_keep", "focus_keepNote")),
      card(flag("unzip", "unzip", "unzipNote"), ...(val("unzip") === "1" ? under(flag("unzip_bin", "unzip_bin", "unzip_binNote")) : [])),
      card(link("behave_reopen"), link("behave_sound"), link("behave_keys"), link("behave_corners")),
    ],
  };
  /** How much is not open yet; unknown until the helpers answer. */
  let closed = null;
  const count = () => backend.call("reopen", { open: false }).then(n => {
    if (n !== closed) {
      closed = n;
      render();
    }
  }, () => {});
  const openAgain = async () => {
    await change("reopen", { open: true });
    closed = 0;
    render();
  };
  PAGES.behave_reopen = {
    parent: "behave",
    color: "#30b0c7",
    icon: '<path d="M3 8a5 5 0 1 0 1.6-3.7M2.8 2.6v2.8h2.8"/><path d="M8 5.4V8l1.8 1.2"/>',
    finds: ["reopen", "reopenNow"],
    body: () => {
      const on = val("reopen") === "1";
      if (on) count();
      const button = closed ? el("button", { class: "btn", onclick: openAgain }, `${tr("openIt")} (${closed})`) : el("span", { class: "v" }, tr("reopenNone"));
      return [card(flag("reopen", "reopen", "reopenNote")), ...(on ? [card(row("reopenNow", tr("reopenNow"), tr("reopenNowNote"), button))] : [])];
    },
  };
  PAGES.behave_sound = {
    parent: "behave",
    color: "#ff375f",
    icon: '<path class="f" d="M2.4 6.2h2.2L8 3.4v9.2L4.6 9.8H2.4z"/><path d="M10.4 6a3 3 0 0 1 0 4M12.3 4.2a5.4 5.4 0 0 1 0 7.6"/>',
    finds: ["sound_keep", "mic_keep", "mic_hotkey"],
    body: () => [
      card(flag("sound_keep", "sound_keep", "sound_keepNote"), flag("mic_keep", "mic_keep", "mic_keepNote")),
      card(hotkeyRow("mic_hotkey", "mic_hotkey", "mic_hotkeyNote")),
    ],
  };
  PAGES.behave_keys = {
    parent: "behave",
    color: "#8e8e93",
    icon: '<rect x="1.8" y="4" width="12.4" height="8" rx="2"/><path d="M4.4 6.6h.1M6.8 6.6h.1M9.2 6.6h.1M11.6 6.6h.1M5.4 9.5h5.2"/>',
    finds: ["keys_app", "keys_fixed", "keys_clean"],
    body: () => [card(flag("keys_app", "keys_app", "keys_appNote"), flag("keys_fixed", "keys_fixed", "keys_fixedNote"), flag("keys_clean", "keys_clean", "keys_cleanNote"))],
  };
  PAGES.behave_corners = {
    parent: "behave",
    color: "#5e5ce6",
    icon: '<path d="M2.6 6V4.2c0-.9.7-1.6 1.6-1.6H6M10 2.6h1.8c.9 0 1.6.7 1.6 1.6V6M13.4 10v1.8c0 .9-.7 1.6-1.6 1.6H10M6 13.4H4.2c-.9 0-1.6-.7-1.6-1.6V10"/>',
    finds: ["corners"],
    body: () => [
      card(
        el("div", { class: "hero cornered", "data-id": "corners-picture", "aria-hidden": "true" }, ...CORNERS.map(c => el("i", { class: c + (val(c) === "none" ? "" : " on") }))),
        named("corners", el("p", { class: "said" }, tr("corners"))),
        ...CORNERS.map(c => row(c, tr(c), null, menu(c, tr(c), ACTS.map(a => [a, tr("act_" + a)])))),
      ),
    ],
  };
}
