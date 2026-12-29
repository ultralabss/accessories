"use strict";
// The page that turns off what Windows adds: Copilot, telemetry, ads, background work.
// Loaded after app.js; it adds itself to PAGES and TEXT. The switches themselves are in platforms/windows/optimize.
{
  // [Slovak name, English name, Slovak note, English note]
  const ITEMS = {
    copilot: ["Vypnúť Copilot", "Turn off Copilot", "Zmizne z lišty a z ponuky pravého tlačidla. Samotnú appku odstrániš nižšie v zozname.", "Removes it from the taskbar and the context menu. The app itself can be removed in the list below."],
    recall: ["Vypnúť Recall", "Turn off Recall", "Windows prestane ukladať snímky obrazovky. Doteraz uložené snímky sa zmažú natrvalo.", "Windows stops saving pictures of the screen. Those already saved are deleted for good."],
    clicktodo: ["Vypnúť Click to Do", "Turn off Click to Do", "Ponuky AI nad textom a obrázkami na obrazovke.", "AI actions on text and pictures on the screen."],
    aiservice: ["Nespúšťať službu AI", "Do not start the AI service", "Windows AI Fabric sa zapne, len keď ju niečo potrebuje.", "Windows AI Fabric starts only when something needs it."],
    appai: ["Bez AI v Skicári a Poznámkovom bloku", "No AI in Paint and Notepad", "V Skicári vypne aj odstránenie pozadia.", "Also turns off background removal in Paint."],
    browserai: ["Bez AI v Edgi a Chrome", "No AI in Edge and Chrome", "Prehliadač potom v nastaveniach píše, že ho spravuje organizácia. To je v poriadku.", "The browser then says it is managed by your organization. That is expected."],
    telemetry: ["Obmedziť telemetriu", "Limit telemetry", "Vypne službu DiagTrack a úlohy, ktoré zbierajú údaje. Windows Home a Pro posielajú povinné minimum ďalej. Môžu prestať chodiť achievementy z Xboxu.", "Turns off the DiagTrack service and the tasks that collect data. Windows Home and Pro still send the required minimum. Xbox achievements may stop."],
    activity: ["Vypnúť históriu aktivity", "Turn off activity history", "Štart potom neukáže najpoužívanejšie appky.", "Start then no longer shows the most used apps."],
    adid: ["Vypnúť reklamný identifikátor", "Turn off the advertising ID"],
    feedback: ["Nepýtať si spätnú väzbu", "Do not ask for feedback"],
    typing: ["Neučiť sa z písania", "Do not learn from typing", "Windows si prestane dopĺňať vlastný slovník podľa toho, čo píšeš.", "Windows stops adding to its dictionary from what you type."],
    speech: ["Vypnúť online rozpoznávanie reči", "Turn off online speech recognition", "Prestane fungovať diktovanie cez Win+H.", "Voice typing with Win+H stops working."],
    errors: ["Neposielať hlásenia o chybách", "Do not send error reports"],
    location: ["Vypnúť polohu", "Turn off location", "Pre všetky appky. Počasie a mapy potom nevedia, kde si, a stratený počítač sa nedá nájsť.", "For all apps. Weather and maps no longer know where you are, and a lost PC cannot be found."],
    startads: ["Bez odporúčaní v Štarte", "No suggestions in Start"],
    websearch: ["Hľadať bez webu a obchodu", "Search without web and Store", "Štart ukáže len appky, súbory a nastavenia z počítača.", "Start shows only apps, files and settings of this PC."],
    tips: ["Bez tipov a ponúk v oznámeniach", "No tips and offers in notifications"],
    settingsads: ["Bez reklám v Nastaveniach", "No ads in Settings"],
    lockscreen: ["Bez tipov na zamknutej obrazovke", "No tips on the lock screen"],
    autoapps: ["Neinštalovať odporúčané appky", "Do not install suggested apps"],
    explorerads: ["Bez reklám v Prieskumníkovi", "No ads in File Explorer"],
    edgeads: ["Bez správ a odmien v Edgi", "No news and rewards in Edge", "Edge potom v nastaveniach píše, že ho spravuje organizácia.", "Edge then says it is managed by your organization."],
    widgets: ["Vypnúť widgety", "Turn off widgets"],
    edgebackground: ["Edge len keď je otvorený", "Edge only while it is open", "Nespustí sa dopredu a po zavretí skončí. Píše potom, že ho spravuje organizácia.", "It does not start early and quits when closed. It then says it is managed by your organization."],
    delivery: ["Neposielať aktualizácie iným počítačom", "Do not send updates to other PCs", "Aktualizácie sa sťahujú ďalej, len priamo od Microsoftu.", "Updates still arrive, only directly from Microsoft."],
    maps: ["Nespúšťať službu máp", "Do not start the maps service"],
    startupdelay: ["Spúšťať appky hneď po prihlásení", "Start apps right after sign-in", "Windows inak pred nimi chvíľu čaká.", "Windows otherwise waits a moment first."],
    storeapps: ["Appky z obchodu nenechať na pozadí", "No Store apps in the background", "Neprídu ti oznámenia zo zavretých appiek, napríklad z WhatsAppu.", "Closed apps such as WhatsApp no longer notify you."],
    gamedvr: ["Vypnúť nahrávanie hier", "Turn off game recording", "Vypne nahrávanie a klipy cez Xbox Game Bar.", "Turns off recording and clips with Xbox Game Bar."],
    calmindex: ["Skrotiť indexovanie", "Calm the indexing", "Windows bude indexovať s nízkou prioritou a vynechá priečinky programátorov ako node_modules a .git. Súbory v nich potom hľadanie vo Windowse nenájde.", "Windows indexes at low priority and leaves out developer folders such as node_modules and .git. Windows search then does not find files in them."],
    indexing: ["Vypnúť indexovanie úplne", "Turn off indexing completely", "Hľadanie v Prieskumníkovi bude pomalé, v klasickom Outlooku neúplné a text vnútri dokumentov sa nenájde. Naše vyhľadávanie index Windowsu nepoužíva, hľadá však len podľa názvu.", "Searching in File Explorer is slow, in classic Outlook incomplete, and text inside documents is not found. Our own search does not use the Windows index, but looks at names only."],
    vendorapps: ["Bez appiek od výrobcov", "No apps from manufacturers", "Windows po pripojení myši či slúchadiel nestiahne ich appku. Ovládače to neovplyvní.", "Windows does not download the app of a mouse or headset you connect. Drivers are not affected."],
    sleepnetwork: ["Bez siete počas spánku", "No network during sleep", "Šetrí batériu notebooku. Správy a hudba počas spánku nejdú.", "Saves laptop battery. No messages or music during sleep."],
    font: ["Písmo ako na Macu", "Font like on a Mac", "Celý Windows dostane písmo Inter, podobné tomu z Macu. Programy a weby s vlastným písmom ostanú, ako sú. Vypnutie vráti pôvodné.", "All of Windows gets Inter, which is close to the font of the Mac. Programs and websites with their own font stay as they are. Turning it off brings the old one back."],
    transparency: ["Bez priehľadnosti", "No transparency", "Len okná a ponuky Windowsu. Island a dock ostanú sklenené.", "Only windows and menus of Windows. The island and dock stay glass."],
    animations: ["Bez animácií okien", "No window animations"],
    extensions: ["Zobraziť prípony súborov", "Show file extensions"],
    classicmenu: ["Staré menu pravého tlačidla", "Classic context menu", "Hneď celé, bez Zobraziť ďalšie možnosti.", "Complete at once, without Show more options."],
    endtask: ["Ukončiť úlohu z lišty", "End task from the taskbar", "Pribudne po kliknutí pravým tlačidlom na appku na lište Windowsu.", "Appears when you right-click an app on the Windows taskbar."],
    stickykeys: ["Shift päťkrát nič nespustí", "Pressing Shift five times does nothing", "Vypne skratku, ktorá ponúka funkciu Sticky Keys.", "Turns off the shortcut for Sticky Keys."],
    mouse: ["Vypnúť zrýchlenie myši", "Turn off mouse acceleration", "Kurzor prejde vždy rovnako, ako pohneš rukou. Hodí sa do hier.", "The pointer always moves as far as your hand. Good for games."],
    faststartup: ["Vypínať počítač úplne", "Shut down completely", "Zapnutie trvá o niečo dlhšie, ale Windows začne načisto.", "Starting takes a little longer, but Windows starts clean."],
    longpaths: ["Povoliť dlhé cesty k súborom", "Allow long file paths"],
  };
  const GROUPS = { ai: ["Umelá inteligencia", "Artificial intelligence"], privacy: ["Súkromie", "Privacy"], ads: ["Reklamy a odporúčania", "Ads and suggestions"], background: ["Na pozadí", "In the background"], comfort: ["Vzhľad a ovládanie", "Look and control"] };
  const key = id => "opt_" + id;
  // The first switch of each group; the list above is in the order of the groups.
  const FIRST = { copilot: "ai", telemetry: "privacy", startads: "ads", widgets: "background", font: "comfort" };
  let g;
  const GROUP = Object.fromEntries(Object.keys(ITEMS).map(id => [id, g = FIRST[id] ?? g]));

  Object.assign(TEXT, {
    optimize: ["Optimalizácia", "Optimization"],
    optBasic: ["Základná optimalizácia", "Basic optimization"],
    optBasicNote: ["Vypne sledovanie, reklamy, Copilot a zbytočnosti na pozadí. Aktualizácií, Defendera ani ochrany pre anticheat sa nedotkne. Snímky, ktoré už uložil Recall, sa zmažú natrvalo.", "Turns off tracking, ads, Copilot and needless background work. It does not touch updates, Defender or what anticheat needs. Pictures already saved by Recall are deleted for good."],
    optRun: ["Zapnúť", "Turn on"],
    optAllOn: ["Zapnutá", "On"],
    optLeft: ["Zapne ešte", "Still to turn on:"],
    optUndo: ["Vrátiť všetko späť", "Undo everything"],
    optUndoNote: ["Vráti nastavenia do stavu pred prvou zmenou. Odstránené appky treba nainštalovať nižšie.", "Puts the settings back as they were before the first change. Removed apps have to be installed below."],
    optBack: ["Vrátiť", "Undo"],
    optSure: ["Naozaj?", "Sure?"],
    optProcesses: ["Procesy", "Processes"],
    optMemory: ["Obsadená pamäť", "Memory in use"],
    optBefore: ["predtým", "before"],
    optWait: ["Pracujem. Windows si môže vypýtať povolenie.", "Working. Windows may ask for permission."],
    optBusy: ["Pracujem", "Working"],
    optDone: ["Hotovo", "Done"],
    optDoneRestart: ["Treba reštart", "Restart needed"],
    optCancelled: ["Bez povolenia sa nič nezmenilo.", "Nothing changed without permission."],
    optRestart: ["Všetko sa prejaví po reštarte počítača.", "Everything takes effect after a restart."],
    optNoPoint: ["Bod obnovenia sa nepodarilo vytvoriť, lebo Ochrana systému je asi vypnutá. Zmeny sa dajú vrátiť aj bez neho.", "No restore point could be made, probably because System Protection is off. The changes can be undone without it."],
    optIndex: ["Index Windowsu", "Windows index"],
    optIndexNote: ["Keď indexovanie nekončí, zostav index odznova. Windows ho zmaže a vytvorí znova, čo môže trvať aj deň. Hľadanie je dovtedy neúplné, súborov sa to nedotkne.", "When indexing never ends, build the index again. Windows deletes it and starts over, which can take up to a day. Search is incomplete until then; your files are not touched."],
    optIndexRun: ["Zostaviť znova", "Rebuild"],
    optIndexStarted: ["Windows zostavuje index odznova.", "Windows is building the index again."],
    optIndex_idle: ["Hotový, položiek:", "Done, items:"],
    optIndex_working: ["Indexuje, zostáva:", "Indexing, left:"],
    optIndex_paused: ["Pozastavený, zostáva:", "Paused, left:"],
    optIndex_silent: ["Neodpovedá", "Not answering"],
    optIndexBig: ["Položiek je veľa. Nad 400-tisíc býva index pomalý, pomôže vynechať priečinky.", "That is a lot of items. Above 400 thousand the index tends to be slow; leaving out folders helps."],
    optBroken: ["Windows to vrátil späť", "Windows changed it back"],
    optTag: ["Súčasť základnej optimalizácie", "Part of the basic optimization"],
    optimize_apps: ["Predinštalované appky", "Preinstalled apps"],
    optOf: ["z", "of"],
    optimize_startup: ["Spúšťanie a záťaž", "Startup and load"],
    optStartup: ["Spúšťa sa s Windowsom", "Starts with Windows"],
    optStartupNote: ["Vypnutá appka sa pri ďalšom štarte počítača sama nespustí, otvoriť ju môžeš kedykoľvek. Tú, čo beží teraz, to neukončí. Rovnaký stav ukazuje aj Správca úloh.", "An app that is off does not start by itself the next time the PC starts; you can still open it any time. It does not end the one running now. Task Manager shows the same state."],
    optLocked: ["Necháva sa zapnuté", "Kept on"],
    optLockedNote: ["Patrí Windowsu, ovládačom, antivírusu alebo ochrane hier.", "Belongs to Windows, drivers, antivirus or the protection of games."],
    optBusiest: ["Najviac zaťažuje procesor", "Loads the processor most"],
    optCpu: ["Spolu", "Total"],
    optCalm: ["Nič ho výrazne nezaťažuje", "Nothing loads it much"],
    optNotRunning: ["nebeží", "not running"],
    optApps: ["Predinštalované appky", "Preinstalled apps"],
    optAppsNote: ["Odstráni appku aj s jej údajmi. Nainštalovať sa dá znova, údaje sa už nevrátia.", "Removes the app and its data. It can be installed again, but the data is gone."],
    optRemove: ["Odstrániť", "Remove"],
    optInstall: ["Nainštalovať", "Install"],
    optStore: ["Dokonči inštaláciu v Microsoft Store.", "Finish the installation in Microsoft Store."],
    ...Object.fromEntries(Object.entries(ITEMS).map(([id, t]) => [key(id), t.slice(0, 2)])),
    ...Object.fromEntries(Object.entries(ITEMS).filter(([, t]) => t[2]).map(([id, t]) => [key(id) + "Note", t.slice(2)])),
    ...Object.fromEntries(Object.entries(GROUPS).map(([g, t]) => ["optimize_" + g, t])),
  });

  // In a plain browser the page works on sample data, as in backend.js.
  const call = window.__TAURI__ ? backend.call : (() => {
    const extra = ["appai", "browserai", "speech", "errors", "location", "edgeads", "storeapps", "gamedvr", "calmindex", "indexing", "vendorapps", "sleepnetwork"];
    const items = Object.keys(ITEMS).map(id => ({ id, group: GROUP[id], on: id === "extensions", broken: false, basic: GROUP[id] !== "comfort" && !extra.includes(id), admin: true, restart: true }));
    const apps = ["Copilot", "Clipchamp", "Solitaire & Casual Games", "Teams"].map(name => ({ name, package: name, installed: true }));
    const index = { status: "working", items: 412380, waiting: 18250 };
    const s = { items, apps, changed: 0, restore_point: null, load: { processes: 212, memory_mb: 8120 }, load_before: null };
    const entries = [["Discord", 2.5, 1075], ["Steam", 0.4, 310], ["Medal", 1.1, 807], ["Overwolf", 0, 0], ["ESET", 0.6, 240, true]].map(([name, cpu, memory_mb, locked]) => ({ id: "user:" + name, name, on: true, locked: !!locked, admin: false, running: memory_mb > 0, cpu, memory_mb }));
    const put = (ids, on) => { for (const i of items) if (ids.includes(i.id)) i.on = on; s.changed = items.filter(i => i.on).length; };
    const sample = {
      optimize_startup: () => structuredClone({ entries, cpu: 21.4, busy: [["audiodg.exe", 4.6, 45], ["Discord.exe", 2.5, 1075], ["UltraAccessories.exe", 1.9, 320], ["SearchIndexer.exe", 0.8, 60]].map(([name, cpu, memory_mb]) => ({ name, cpu, memory_mb })) }),
      optimize_set_startup: a => { entries.find(e => e.id === a.id).on = a.on; },
      optimize_index: () => items.find(i => i.id === "indexing").on ? null : { ...index },
      optimize_rebuild_index: () => { index.items = 0; index.waiting = 96400; },
      optimize_state: () => structuredClone(s),
      optimize_set: a => put(a.ids, a.on),
      optimize_basic: () => { s.load_before = { ...s.load }; s.load = { processes: 168, memory_mb: 6340 }; put(items.filter(i => i.basic).map(i => i.id), true); },
      optimize_undo: () => { s.load_before = null; put(items.map(i => i.id), false); },
      optimize_remove_app: a => { apps.find(x => x.package === a.package).installed = false; },
      optimize_restore_app: a => { apps.find(x => x.package === a.package).installed = true; return false; },
    };
    return async (n, a) => { await new Promise(r => setTimeout(r, 150)); return sample[n](a); };
  })();

  let index = null, asked = 0, data, error = "", busy = false, restart = false, sure = "", asking = false, loaded = 0;

  async function load() {
    if (asking) return;
    asking = true;
    try {
      data = await call("optimize_state");
      error = "";
    } catch (e) {
      error = String(e);
    }
    asking = false;
    loaded = Date.now();
    if (state && page.startsWith("optimize")) render();
  }
  /** Separate from the rest, because an indexer that hangs answers late. Looks again while it works. */
  async function askIndex() {
    asked = Infinity;
    index = await call("optimize_index").catch(() => null);
    asked = Date.now();
    if (!document.querySelector('[data-id="optIndex"]') && !index) return;
    if (state && page.startsWith("optimize")) render();
    if (index && index.status !== "idle") setTimeout(() => { if (asked !== Infinity && document.querySelector('[data-id="optIndex"]')) askIndex(); }, 5000);
  }
  // What starts with Windows. Measured only while its page is open.
  let startup = null, startupError = "", startupAsked = 0;
  async function askStartup() {
    startupAsked = Infinity;
    try {
      startup = await call("optimize_startup");
      startupError = "";
    } catch (e) {
      startupError = String(e);
    }
    startupAsked = Date.now();
    if (state && page === "optimize_startup") {
      render();
      setTimeout(() => { if (page === "optimize_startup" && !busy && !document.hidden && Date.now() - startupAsked > 4000) askStartup(); }, 5000);
    }
  }
  /** Asked once, one after another, soon after the window opens, so the pages have something to show at once. */
  async function ahead() {
    if (!data) await load();
    if (!index && !asked) await askIndex();
    if (!startup && !startupAsked) await askStartup();
    // What failed here is asked again when its page opens.
    if (!page.startsWith("optimize")) { error = startupError = ""; if (!startup) startupAsked = 0; }
  }
  setTimeout(ahead, 600);
  /** Programs that people know under another name than their file. */
  const KNOWN = {
    system: ["Jadro Windowsu a ovládače", "Windows kernel and drivers"], audiodg: ["Zvuk Windowsu", "Windows audio"], dwm: ["Vykresľovanie okien", "Drawing of windows"], svchost: ["Služby Windowsu", "Windows services"], explorer: ["Prieskumník", "File Explorer"],
    searchindexer: ["Indexovanie súborov", "File indexing"], searchprotocolhost: ["Indexovanie súborov", "File indexing"], searchfilterhost: ["Indexovanie súborov", "File indexing"], msmpeng: ["Antivírus Defender", "Defender antivirus"], ekrn: ["Antivírus ESET", "ESET antivirus"],
    tiworker: ["Aktualizácie Windowsu", "Windows updates"], trustedinstaller: ["Aktualizácie Windowsu", "Windows updates"], wmiprvse: ["Správa Windowsu (WMI)", "Windows management (WMI)"], ultraaccessories: ["Ultra Accessories", "Ultra Accessories"],
  };
  const programName = file => { const n = file.replace(/\.exe$/i, ""), k = KNOWN[n.toLowerCase()]; return k ? k[sk() ? 0 : 1] : n; };
  const percent = n => n.toLocaleString(sk() ? "sk" : "en", { maximumFractionDigits: 1 }) + " %";
  const size = mb => mb >= 1000 ? gb(mb) : count(mb) + " MB";
  function startupPage() {
    const wait = waiting();
    if (wait) return wait;
    if (!busy && Date.now() - startupAsked > 4000) askStartup();
    if (!startup) return [loading(page, startupError, () => { startupError = ""; startupAsked = 0; render(); })];
    const load = e => el("span", { class: "v" }, e.running ? `${percent(e.cpu)} · ${size(e.memory_mb)}` : tr("optNotRunning"));
    const list = startup.entries.filter(e => !e.locked), locked = startup.entries.filter(e => e.locked);
    return [
      head("optBusiest"),
      card(row("optCpu", tr("optCpu"), null, el("span", { class: "v" }, percent(startup.cpu))),
        ...(startup.busy.length ? startup.busy.map(b => row("busy_" + b.name, programName(b.name), null, el("span", { class: "v" }, `${percent(b.cpu)} · ${size(b.memory_mb)}`))) : [row("optCalm", tr("optCalm"))])),
      ...(list.length ? [head("optStartup", "optStartupNote"), card(...list.map(e => row("start_" + e.id, e.name, null, load(e),
        toggle(e.name, e.on, on => { e.on = on; act("optimize_set_startup", { id: e.id, on }, null, askStartup); }, busy))))] : []),
      ...(locked.length ? [head("optLocked", "optLockedNote"), card(...locked.map(e => row("start_" + e.id, e.name, null, load(e))))] : []),
    ];
  }
  const count = n => n.toLocaleString(sk() ? "sk" : "en");
  function indexRow() {
    if (!index || data.items.some(i => i.id === "indexing" && i.on)) return null;
    const { status, items, waiting } = index;
    const now = tr("optIndex_" + status) + (status === "silent" ? "" : " " + count(status === "idle" ? items : waiting));
    return row("optIndex", tr("optIndex"), [tr("optIndexNote"), items > 400000 ? tr("optIndexBig") : ""].join(" ").trim(), el("span", { class: "v" }, now),
      twice("index", "optIndexRun", () => act("optimize_rebuild_index", {}, () => { toast(tr("optIndexStarted")); askIndex(); })));
  }
  // A small island at the top while the page works and its own line cannot be seen.
  const isle = el("button", { id: "isle", type: "button", tabindex: "-1", onclick: () => { if (page !== "optimize") go("optimize"); $("page").scrollTo({ top: 0, behavior: "smooth" }); } },
    el("span", { class: "spin" }), el("span", { role: "status" }));
  document.querySelector("main").append(isle);
  let done = "", doneTimer;
  function showIsle() {
    const line = document.querySelector('[data-id="optState"]');
    const hidden = page !== "optimize" || !line || line.getBoundingClientRect().bottom < $("page").getBoundingClientRect().top + 12;
    const on = !!data && hidden && (busy || !!done);
    const text = busy ? tr("optBusy") : done;
    // While it leaves, it keeps its words.
    if (on) {
      if (isle.lastChild.textContent !== text) isle.lastChild.textContent = text;
      isle.classList.toggle("done", !busy);
      isle.style.width = isle.lastChild.offsetWidth + 50 + "px";
    } else isle.style.width = "";
    isle.classList.toggle("on", on);
    isle.tabIndex = on ? 0 : -1;
    isle.setAttribute("aria-hidden", String(!on));
  }
  $("page").addEventListener("scroll", showIsle);

  /** One change at a time; afterwards the page shows what is really set. */
  async function act(name, args, then, again = load) {
    if (busy) return;
    busy = true;
    sure = "";
    done = "";
    clearTimeout(doneTimer);
    render();
    showIsle();
    // Another page may be opened meanwhile.
    const watch = setInterval(showIsle, 200);
    let result, failed;
    try {
      result = await call(name, args);
    } catch (e) {
      failed = String(e);
    }
    await again();
    busy = false;
    if (failed) toast(failed === "cancelled" ? tr("optCancelled") : tr("failed") + failed);
    else {
      then?.(result);
      done = tr(restart ? "optDoneRestart" : "optDone");
    }
    render();
    showIsle();
    doneTimer = setTimeout(() => { done = ""; clearInterval(watch); showIsle(); }, 1800);
    if (failed) clearInterval(watch);
  }
  /** A button that must be pressed twice. */
  const twice = (id, label, f, cls = "btn") => el("button", {
    class: cls, disabled: busy, onblur: () => { if (sure === id) { sure = ""; render(); } },
    onclick: () => { if (sure === id) f(); else { sure = id; render(); } },
  }, tr(sure === id ? "optSure" : label));

  function flip(i, on) {
    i.on = on;
    act("optimize_set", { ids: [i.id], on }, () => { restart ||= i.restart; });
  }
  /** Marks the switches of the basic optimization. */
  const basicIcon = () => el("button", {
    class: "info basic", "aria-label": tr("optTag"), "data-tip": tr("optTag"),
    onmouseenter: e => showTip(e.currentTarget), onmouseleave: hideTip, onfocus: e => showTip(e.currentTarget), onblur: hideTip, onclick: e => showTip(e.currentTarget),
  }, svg(12, '<path d="M6.8 1 2.6 6.9h3L5.2 11l4.2-5.9h-3z"/>'));
  const item = i => row(key(i.id), tr(key(i.id)), TEXT[key(i.id) + "Note"] && tr(key(i.id) + "Note"),
    i.broken ? el("span", { class: "v" }, tr("optBroken")) : i.basic ? basicIcon() : null,
    toggle(tr(key(i.id)), i.on, on => flip(i, on), busy || (i.id === "calmindex" && data.items.some(x => x.id === "indexing" && x.on))));

  const gb = mb => (mb / 1024).toLocaleString(sk() ? "sk" : "en", { minimumFractionDigits: 1, maximumFractionDigits: 1 }) + " GB";
  const stat = (name, now, before) => el("div", { class: "stat" }, el("strong", {}, now), el("span", {}, tr(name)), before ? el("small", {}, `${tr("optBefore")} ${before}`) : null);

  /** What a page shows until the state is known. */
  function waiting() {
    // A page that opens shows what the last visit or `ahead` found, and that is asked for again.
    const opened = $("page").firstElementChild?.dataset.id !== page;
    if (!data) {
      if (!error) load();
      return [loading(page, error, () => { error = ""; render(); })];
    }
    // The switches can change outside this window, so look again when the page is opened later.
    if (!busy && Date.now() - loaded > (opened ? 3000 : 30000)) load();
    if (!busy && Date.now() - asked > (opened ? 3000 : 30000)) askIndex();
    return null;
  }
  function body() {
    const wait = waiting();
    if (wait) return wait;
    const left = data.items.filter(i => i.basic && !i.on).length;
    const b = data.load_before;
    return [
      card(
        el("div", { class: "row stats", "data-id": "stats" }, stat("optProcesses", String(data.load.processes), b && String(b.processes)), stat("optMemory", gb(data.load.memory_mb), b && gb(b.memory_mb))),
        row("optBasic", tr("optBasic"), tr("optBasicNote"), left ? el("span", { class: "v" }, `${tr("optLeft")} ${left}`) : null,
          el("button", { class: "btn main", disabled: busy || !left, onclick: () => act("optimize_basic", {}, () => { restart = true; }) }, tr(left ? "optRun" : "optAllOn"))),
        data.changed ? row("optUndo", tr("optUndo"), tr("optUndoNote"), twice("undo", "optBack", () => act("optimize_undo", {}, () => { restart = true; }))) : null,
        busy ? row("optState", el("span", { class: "v", role: "status" }, tr("optWait"))) : restart ? row("optState", el("span", { class: "v", role: "status" }, tr("optRestart"))) : null,
        data.restore_point === false && data.changed ? row("optNoPoint", el("span", { class: "v" }, tr("optNoPoint"))) : null,
      ),
      card(...Object.keys(GROUPS).map(g => {
        const list = data.items.filter(i => i.group === g);
        return list.length ? link("optimize_" + g, `${list.filter(i => i.on).length} ${tr("optOf")} ${list.length}`) : null;
      }), link("optimize_startup"), data.apps.length ? link("optimize_apps") : null),
    ];
  }
  const group = g => waiting() ?? [card(...data.items.filter(i => i.group === g).map(item), g === "background" ? indexRow() : null)];
  const apps = () => waiting() ?? [head("optApps", "optAppsNote"), card(...data.apps.map(a => row("app_" + a.package, a.name, null, a.installed
    ? twice(a.package, "optRemove", () => act("optimize_remove_app", { package: a.package }))
    : el("button", { class: "btn", disabled: busy, onclick: () => act("optimize_restore_app", { package: a.package }, store => store && toast(tr("optStore"))) }, tr("optInstall")))))];

  PAGES.optimize = {
    color: "#34c759",
    icon: '<path d="M3 11.6a5.6 5.6 0 1 1 10 0"/><path d="m8 9.2 2.6-3"/><circle class="f" cx="8" cy="9.4" r="1.1"/>',
    finds: ["optBasic"],
    body,
  };
  const LOOK = {
    ai: ["#af52de", '<path d="M7 2.6 8.3 6 11.8 7.3 8.3 8.6 7 12 5.7 8.6 2.2 7.3 5.7 6zM12.2 10.4v3M10.7 11.9h3"/>'],
    privacy: ["#0a84ff", '<path d="M8 2.2 13 4v3.8c0 3-2.1 5-5 6-2.9-1-5-3-5-6V4z"/>'],
    ads: ["#ff375f", '<path d="M3 6.6v2.8h2l5.4 2.8V3.8L5 6.6zM12.6 6.6a2 2 0 0 1 0 2.8"/>'],
    background: ["#ff9500", '<path d="m8 2.4 6 3-6 3-6-3zM2.4 8.4 8 11.2l5.6-2.8M2.4 11 8 13.8l5.6-2.8"/>'],
    comfort: ["#5e5ce6", '<path d="M2.4 5h5.2M11 5h2.6M2.4 11H5M8.4 11h5.2"/><circle cx="9.3" cy="5" r="1.7"/><circle cx="6.7" cy="11" r="1.7"/>'],
  };
  for (const [g, [color, icon]] of Object.entries(LOOK)) {
    PAGES["optimize_" + g] = { parent: "optimize", color, icon, finds: [...Object.keys(ITEMS).filter(id => GROUP[id] === g).map(key), ...(g === "background" ? ["optIndex"] : [])], body: () => group(g) };
  }
  PAGES.optimize_apps = { parent: "optimize", color: "#8e8e93", icon: '<path d="M8 2 13.2 4.8v6.4L8 14l-5.2-2.8V4.8zM2.8 4.8 8 7.6l5.2-2.8M8 7.6V14"/>', finds: [], body: apps };

  PAGES.optimize_startup = { parent: "optimize", color: "#ff3b30", icon: '<path d="M8 2.4v5.4"/><path d="M11.4 4.6a5 5 0 1 1-6.8 0"/>', finds: ["optStartup", "optBusiest"], body: startupPage };

  // On sample data the first drawing comes before this file.
  if (state) render();

  document.head.append(el("style", {}, `
    .stats { gap: 0; padding-block: 16px 14px; }
    .stat { flex: 1; text-align: center; }
    .stat strong { display: block; font-size: 25px; font-weight: 660; letter-spacing: -.025em; line-height: 1.2; font-variant-numeric: tabular-nums; }
    .stat span { color: var(--dim); font-size: 12px; }
    .stat small { display: block; color: var(--dim); font-size: 11.5px; }
    #isle { position: absolute; z-index: 5; top: 10px; left: 50%; width: 32px; height: 32px; display: flex; align-items: center; gap: 9px; padding: 0 9px; overflow: hidden; white-space: nowrap; border-radius: 16px; color: #fff; font-weight: 560;
      background: linear-gradient(rgba(52,52,56,.72), rgba(22,22,25,.8)); backdrop-filter: blur(18px) saturate(1.6); box-shadow: inset 0 0 0 .5px rgba(255,255,255,.2), inset 0 1px 0 rgba(255,255,255,.18), 0 6px 20px rgba(0,0,0,.28);
      opacity: 0; visibility: hidden; transform: translate(-50%, -48px) scale(.7); transition: transform .45s cubic-bezier(.3,1.3,.45,1), width .45s cubic-bezier(.3,1.2,.45,1), opacity .2s, visibility 0s .45s; }
    #isle.on { opacity: 1; visibility: visible; transform: translate(-50%, 0); transition-delay: 0s; }
    #isle > span:last-child { flex: none; }
    .spin { flex: none; width: 14px; height: 14px; border-radius: 50%; border: 2px solid rgba(255,255,255,.25); border-top-color: #fff; animation: spin .8s linear infinite; }
    #isle.done .spin { width: 6px; height: 11px; margin: -4px 4px 0; border: solid #30d158; border-width: 0 2.2px 2.2px 0; border-radius: 1px; animation: none; rotate: 45deg; }
    @keyframes spin { to { rotate: 1turn; } }
    .info.basic { color: var(--accent); opacity: 1; }
    .info.basic svg { width: 13px; height: 13px; fill: currentColor; stroke-linejoin: round; }`));
}
