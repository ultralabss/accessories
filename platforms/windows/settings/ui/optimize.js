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
    powertoys: ["Nespúšťať PowerToys", "Do not start PowerToys", "PowerToys ostanú nainštalované. Kým ich neotvoríš, nepôjde Awake, FancyZones, Command Palette ani ich skratky. V ich nastaveniach bude písať, že spúšťanie riadi organizácia. To je v poriadku.", "PowerToys stays installed. Until you open it, Awake, FancyZones, Command Palette and its shortcuts do not work. Its settings then say that startup is managed by your organization. That is expected."],
    startupdelay: ["Spúšťať appky hneď po prihlásení", "Start apps right after sign-in", "Windows inak pred nimi chvíľu čaká.", "Windows otherwise waits a moment first."],
    onedrivefolders: ["OneDrive nech neberie Plochu a Dokumenty", "Keep OneDrive away from Desktop and Documents", "OneDrive prestane ponúkať, že si vezme Plochu, Dokumenty a Obrázky. Jeho vlastný priečinok sa synchronizuje ďalej. Priečinky, ktoré už má, vrátiš na stránke Priečinky z OneDrivu.", "OneDrive no longer offers to take over Desktop, Documents and Pictures. Its own folder still syncs. Folders it already has can be brought back on the page Folders from OneDrive."],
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
    sameview: ["Rovnaký vzhľad všetkých priečinkov", "Same view for all folders", "Prieskumník Windowsu prestane meniť vzhľad podľa toho, čo je v priečinku, a Stiahnuté nerozdelí podľa dátumu. Uložené vzhľady sa odložia, všetky priečinky začnú ako zoznam s podrobnosťami. Keď niektorý zmeníš, zapamätá si ho. Vypnutie vráti pôvodné.", "File Explorer stops changing the view by what is in a folder and does not group Downloads by date. Saved views are put aside, and every folder starts as a list with details. One you change is remembered. Turning this off brings the old views back."],
    alttab: ["Alt+Tab bez kariet prehliadača", "Alt+Tab without browser tabs", "Alt+Tab ukáže len okná, nie jednotlivé karty z Edgu.", "Alt+Tab shows only windows, not single tabs of Edge."],
    classicmenu: ["Staré menu pravého tlačidla", "Classic context menu", "Hneď celé, bez Zobraziť ďalšie možnosti.", "Complete at once, without Show more options."],
    endtask: ["Ukončiť úlohu z lišty", "End task from the taskbar", "Pribudne po kliknutí pravým tlačidlom na appku na lište Windowsu.", "Appears when you right-click an app on the Windows taskbar."],
    stickykeys: ["Shift päťkrát nič nespustí", "Pressing Shift five times does nothing", "Vypne skratku, ktorá ponúka funkciu Sticky Keys.", "Turns off the shortcut for Sticky Keys."],
    mouse: ["Vypnúť zrýchlenie myši", "Turn off mouse acceleration", "Kurzor prejde vždy rovnako, ako pohneš rukou. Hodí sa do hier.", "The pointer always moves as far as your hand. Good for games."],
    windowedgames: ["Rýchlejšie hry v okne", "Faster games in a window", "Hry s DirectX 10 a 11 v okne alebo v celoobrazovkovom okne bez okrajov majú nižšie oneskorenie a prepneš sa z nich hneď. Hru treba spustiť znova. Hry vo výhradnej celej obrazovke to nezmení.", "DirectX 10 and 11 games in a window or borderless window get lower latency, and you switch out of them at once. Restart the game. Games in exclusive full screen do not change."],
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
    optStartOn: ["Spúšťa sa s Windowsom", "Starts with Windows"],
    optStartOff: ["Nespúšťa sa", "Does not start"],
    optSafe: ["Pokojne vypni", "Safe to turn off"],
    optSafeNote: ["Windows ju nepotrebuje. Spustí sa, až keď ju otvoríš.", "Windows does not need it. It starts when you open it."],
    optHeavy: ["Odporúčame vypnúť", "Better off"],
    optHeavyNote: ["Windows ju nepotrebuje a teraz výrazne zaberá pamäť alebo procesor. Spustí sa, až keď ju otvoríš.", "Windows does not need it, and it takes a lot of memory or processor now. It starts when you open it."],
    optMissing: ["Program už na disku nie je, takže sa nič nespúšťa.", "The program is no longer on the disk, so nothing starts."],
    optAlso: ["Beží aj v iné dni, nielen pri štarte. Vypnutie by zastavilo aj aktualizácie.", "It also runs at other times, not only at the start. Turning it off would stop updates too."],
    optTotal: ["Celý počítač", "Whole PC"],
    optEasy: ["Procesor je v pohode.", "The processor has plenty of room."],
    optSomeLoad: ["Procesor má čo robiť.", "The processor is busy."],
    optFull: ["Procesor je na hrane.", "The processor is at its limit."],
    optFree: ["Voľná pamäť:", "Free memory:"],
    optTight: ["Dochádza pamäť, zavri niečo veľké. Voľné:", "Memory is running out, close something big. Free:"],
    optCompressNote: ["Windows zmenšuje pamäť appiek, ktoré dlho nepoužívaš. Krátke skoky sú bežné. Ak je hore stále, počítaču chýba pamäť.", "Windows shrinks the memory of apps you have not used for a while. Short jumps are normal. If it stays high, the PC is short of memory."],
    optStartupNote: ["Vypnutá appka sa pri ďalšom štarte počítača sama nespustí, otvoriť ju môžeš kedykoľvek. Tú, čo beží teraz, to neukončí. Rovnaký stav ukazuje aj Správca úloh.", "An app that is off does not start by itself the next time the PC starts; you can still open it any time. It does not end the one running now. Task Manager shows the same state."],
    optLocked: ["Necháva sa zapnuté", "Kept on"],
    optLockedNote: ["Patrí Windowsu, ovládačom, antivírusu, ochrane hier alebo aktualizáciám.", "Belongs to Windows, drivers, antivirus, the protection of games or updates."],
    optNotRunning: ["nebeží", "not running"],
    optSleep: ["Uspávanie počítača", "Sleep"],
    optSleepNote: ["Windows prezradí len správcovi, čo počítač drží hore. Preto si vypýta povolenie. Nič sa pri tom nezmení.", "Windows tells only an administrator what keeps the PC awake, so it asks for permission. Nothing is changed."],
    optSleepNever: ["Vo Windowse je vypnuté", "Turned off in Windows"],
    optSleepNeverNote: ["Počítač sám nezaspí nikdy. Zapneš to v Nastaveniach Windowsu, Systém, Napájanie.", "The PC never sleeps by itself. Turn it on in Windows Settings, System, Power."],
    optSleepAfter: ["Po", "After"],
    optAwakeRun: ["Zistiť, čo ho drží hore", "Find what keeps it awake"],
    optAwakeNone: ["Teraz ho nič nedrží hore", "Nothing keeps it awake now"],
    optAwakeNoneNote: ["Skús to znova, keď nebude chcieť zaspať.", "Try again when it does not want to sleep."],
    optAwakeScreen: ["Drží obrazovku", "Keeps the screen on"],
    optAwakeSleep: ["Drží počítač", "Keeps the PC awake"],
    optAwakeBoth: ["Drží počítač aj obrazovku", "Keeps the PC and screen on"],
    optAwakeSound: ["Niečo prehráva zvuk alebo má otvorený mikrofón.", "Something plays sound or has the microphone open."],
    optAwakeKernel: ["Ovládač Windowsu", "A Windows driver"],
    optAwakeService: ["Služba Windowsu", "Windows service"],
    optimize_onedrive: ["Priečinky z OneDrivu", "Folders from OneDrive"],
    optOneHere: ["Na disku", "On the disk"],
    optOneThere: ["V OneDrive", "In OneDrive"],
    optOneFine: ["Tvoje priečinky sú na disku", "Your folders are on the disk"],
    optOneFineNote: ["Plocha, Dokumenty ani Obrázky neležia v OneDrive.", "Desktop, Documents and Pictures are not in OneDrive."],
    optOneList: ["Čo sa vráti na disk", "What comes back to the disk"],
    optOneListNote: ["Súbory sa skopírujú a Windows začne používať priečinky na disku. V OneDrive všetko ostane, nič sa nezmaže ani neprepíše.", "Files are copied and Windows starts using the folders on the disk. Everything stays in OneDrive; nothing is deleted or overwritten."],
    optOneRun: ["Vrátiť na disk", "Bring back"],
    optOneTotal: ["Treba miesta", "Space needed"],
    optOneFree: ["Voľné na disku:", "Free on the disk:"],
    optOneSpace: ["Na disku nie je dosť miesta. Windowsu treba nechať ešte 2 GB navyše.", "There is not enough room on the disk. Windows needs 2 GB more on top."],
    optOneManaged: ["Priečinky do OneDrivu presúva tvoja organizácia, preto sa odtiaľto vrátiť nedajú.", "Your organization puts the folders into OneDrive, so they cannot be brought back here."],
    optOneCloud: ["Najprv treba stiahnuť z internetu, súborov:", "To be downloaded first, files:"],
    optOneDown: ["Najprv sa stiahne z internetu", "Downloaded from the internet first"],
    optOneCloudHint: ["OneDrive musí byť spustený a prihlásený.", "OneDrive has to be running and signed in."],
    optOneRenamed: ["Na disku je iný súbor s rovnakým menom, preto dostane v názve OneDrive, súborov:", "A different file with the same name is on the disk, so OneDrive is added to the name, files:"],
    optOneLinks: ["Odkazy na iné miesta ostanú len v OneDrive, počet:", "Links to other places stay only in OneDrive, count:"],
    optOneFiles: ["Súborov:", "Files:"],
    optOneMoving: ["Kopírujem", "Copying"],
    optOneMovingNote: ["Toto okno nechaj otvorené. Keď sa kopírovanie preruší, nič sa nestratí a nabudúce bude pokračovať.", "Keep this window open. If copying is interrupted, nothing is lost and it goes on the next time."],
    optOneStop: ["Zastaviť", "Stop"],
    optOneStopped: ["Zastavené. Priečinky ostali v OneDrive.", "Stopped. The folders are still in OneDrive."],
    optOneChanging: ["Súbory sa počas kopírovania stále menia. Zavri programy, ktoré do nich píšu, a skús to znova.", "The files keep changing while they are copied. Close the programs that write to them and try again."],
    optOneDone: ["Priečinky sú späť na disku. Reštartuj počítač, aby to vedeli všetky appky.", "The folders are back on the disk. Restart the PC so that every app knows."],
    optOneFailed: ["Nepodarilo sa všetko: ", "Not everything worked: "],
    one_desktop: ["Plocha", "Desktop"], one_documents: ["Dokumenty", "Documents"], one_pictures: ["Obrázky", "Pictures"], one_music: ["Hudba", "Music"], one_videos: ["Videá", "Videos"], one_screenshots: ["Snímky obrazovky", "Screenshots"], one_camera: ["Fotky z fotoaparátu", "Camera Roll"],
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
    const extra = ["appai", "browserai", "speech", "errors", "location", "edgeads", "storeapps", "gamedvr", "calmindex", "indexing", "vendorapps", "sleepnetwork", "onedrivefolders"];
    const items = Object.keys(ITEMS).map(id => ({ id, group: GROUP[id], on: id === "extensions", broken: false, basic: GROUP[id] !== "comfort" && !extra.includes(id), admin: true, restart: true }));
    const apps = ["Copilot", "Clipchamp", "Solitaire & Casual Games", "Teams"].map(name => ({ name, package: name, installed: true }));
    const index = { status: "working", items: 412380, waiting: 18250 };
    const s = { items, apps, changed: 0, restore_point: null, load: { processes: 212, memory_mb: 8120 }, load_before: null };
    // As on a real PC: [place:key, name, file, on, percent, MB, group, more].
    const entries = [
      ["user:Discord", "Discord", "Update.exe", 1, .9, 604], ["user:Steam", "Steam", "steam.exe", 1, 0, 203], ["user:Medal", "Medal", "Medal.exe", 1, 0, 317], ["user:Overwolf", "Overwolf Launcher", "OverwolfLauncher.exe", 1, .3, 98],
      ...[["Home", 1], ["Drive", 1], ["Photos", 0], ["PhotoStreams", 0], ["CKKS", 0]].map(([n, on]) => [`store:AppleInc.iCloud_nz\\iCloud${n}StartupTask`, "iCloud " + n, `iCloud${n}.exe`, on, 0, on ? 47 : 0, "iCloud"]),
      ["user:Opera GX Stable", "Opera GX Internet Browser", "opera.exe", 1, 0, 610, "Opera"], ["user:Opera GX Browser Assistant", "Opera GX Browser Assistant", "browser_assistant.exe", 1, 0, 0, "Opera"],
      ["task:\\Opera GX scheduled Autoupdate 1692119414", "Opera GX auto-updater", "opera_autoupdate.exe", 1, 0, 0, "Opera", { also: true, locked: true }],
      ["task:\\ASUS\\P508PowerAgent_sdk", "P508PowerAgent_sdk", "P508PowerAgent.exe", 1, 0, 0, "ASUS", { missing: true }], ["task:\\ASUS\\Framework Service", "ASUS NodeJS Web Framework", "asus_framework.exe", 1, .1, 39, "ASUS"],
      ["user:Something", "Unknown program", "unknown.exe", 1, .1, 20], ["store:SpotifyAB.SpotifyMusic_zp\\Spotify", "Spotify", "*", 1, .9, 453], ["user:Docker Desktop", "Docker Desktop Launcher", "Docker Desktop.exe", 0, 0, 0],
      ["machine:egui", "ESET command line interface", "ecmds.exe", 1, 0, 0, null, { locked: true }],
    ].map(([id, name, file, on, cpu, memory_mb, group = null, more]) => ({ id, key: id.slice(id.indexOf(":") + 1), name, file, group, on: !!on, locked: false, missing: false, also: false, admin: false, running: memory_mb > 0, cpu, memory_mb, ...more }));
    const put = (ids, on) => { for (const i of items) if (ids.includes(i.id)) i.on = on; s.changed = items.filter(i => i.on).length; };
    // Desktop and Documents in OneDrive, as many people have them.
    const one = { free: 212e9, need: 9.4e9, managed: false, progress: null, folders: [
      { id: "desktop", from: "C:\\Users\\ja\\OneDrive\\Desktop", to: "C:\\Users\\ja\\Desktop", files: 214, bytes: 1.2e9, cloud: 0, cloud_bytes: 0, renamed: 2, links: 0 },
      { id: "documents", from: "C:\\Users\\ja\\OneDrive\\Documents", to: "C:\\Users\\ja\\Documents", files: 3860, bytes: 5.1e9, cloud: 640, cloud_bytes: 3.1e9, renamed: 0, links: 0 }] };
    const sample = {
      optimize_sleep: () => ({ screen_after: 600, sleep_after: 1800 }),
      optimize_awake: () => [{ kind: "process", name: "chrome.exe", why: "Video Wake Lock", screen: true, sleep: true }, { kind: "driver", name: "Realtek High Definition Audio", why: "An audio stream is currently in use.", screen: false, sleep: true }],
      optimize_onedrive: () => structuredClone(one),
      optimize_onedrive_stop: () => { one.stop = true; },
      optimize_onedrive_back: async () => {
        one.stop = false;
        for (let n = 0; n <= 20; n++) { one.progress = { done: 6.3e9 * n / 20, bytes: 6.3e9 }; await new Promise(r => setTimeout(r, 150)); if (one.stop) break; }
        one.progress = null;
        if (one.stop) throw "stopped";
        one.folders = [];
      },
      optimize_startup: () => structuredClone({ entries, cpu: 22.8, memory_mb: 32681, memory_free_mb: 16835, busy: [["Memory Compression", 5.2, 760], ["audiodg.exe", 2.1, 65], ["Discord.exe", .9, 1075], ["UltraAccessories.exe", 1.9, 320], ["SearchIndexer.exe", 0.8, 60]].map(([name, cpu, memory_mb]) => ({ name, cpu, memory_mb })) }),
      optimize_set_startup: a => { for (const e of entries) if (a.ids.includes(e.id)) e.on = a.on; },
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
  // The last few answers, because one second alone jumps. Entries keep their section until the page is opened again.
  let answers = [], placed = null, stale = false;
  const unfolded = new Set(), before = new Map();
  async function askStartup() {
    startupAsked = Infinity;
    try {
      startup = await call("optimize_startup");
      answers = [...(stale ? [] : answers), startup].slice(-4);
      stale = false;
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
    if (!one) await askOne();
    // What failed here is asked again when its page opens.
    if (!page.startsWith("optimize")) { error = startupError = ""; if (!startup) startupAsked = 0; }
  }
  setTimeout(ahead, 600);
  /** Programs that people know under another name than their file. */
  const KNOWN = {
    system: ["Jadro Windowsu a ovládače", "Windows kernel and drivers"], audiodg: ["Zvuk Windowsu", "Windows audio"], dwm: ["Vykresľovanie okien", "Drawing of windows"], svchost: ["Služby Windowsu", "Windows services"], explorer: ["Prieskumník", "File Explorer"],
    searchindexer: ["Indexovanie súborov", "File indexing"], searchprotocolhost: ["Indexovanie súborov", "File indexing"], searchfilterhost: ["Indexovanie súborov", "File indexing"], msmpeng: ["Antivírus Defender", "Defender antivirus"], ekrn: ["Antivírus ESET", "ESET antivirus"],
    tiworker: ["Aktualizácie Windowsu", "Windows updates"], trustedinstaller: ["Aktualizácie Windowsu", "Windows updates"], wmiprvse: ["Správa Windowsu (WMI)", "Windows management (WMI)"], ultraaccessories: ["Ultra Accessories", "Ultra Accessories"],
    taskmgr: ["Správca úloh", "Task Manager"], "memory compression": ["Zmenšovanie pamäte", "Memory compression"], vmmem: ["Virtuálny počítač", "Virtual machine"], lightingservice: ["Svetlá ASUS", "ASUS lights"], asus_framework: ["ASUS Armoury Crate", "ASUS Armoury Crate"], robloxplayerbeta: ["Roblox", "Roblox"], steamwebhelper: ["Steam", "Steam"], chrome: ["Google Chrome", "Google Chrome"], msedge: ["Microsoft Edge", "Microsoft Edge"], opera: ["Opera", "Opera"], firefox: ["Firefox", "Firefox"],
  };
  const programName = file => { const n = file.replace(/\.exe$/i, ""), k = KNOWN[n.toLowerCase()]; return k ? k[sk() ? 0 : 1] : n; };
  const percent = n => n.toLocaleString(sk() ? "sk" : "en", { maximumFractionDigits: 1 }) + " %";
  const size = mb => mb >= 1000 ? gb(mb) : count(mb) + " MB";
  function startupPage() {
    const wait = waiting();
    if (wait) return wait;
    if (!busy && Date.now() - startupAsked > 4000) {
      // Opened again after a while.
      if (Date.now() - startupAsked > 15000) { stale = true; placed = null; }
      askStartup();
    }
    if (!startup) return [loading(page, startupError, () => { startupError = ""; startupAsked = 0; render(); })];
    placed ??= new Map(startup.entries.map(e => [e.id, e.on]));
    for (const e of startup.entries) if (!placed.has(e.id)) placed.set(e.id, e.on);
    const free = startup.entries.filter(e => !e.locked), locked = startup.entries.filter(e => e.locked);
    // Parts of one maker or app stand together, in the section of any part that is on.
    const packs = new Map();
    for (const e of free) {
      const id = e.group ?? e.id;
      packs.set(id, [...(packs.get(id) ?? []), e]);
    }
    const list = [...packs].map(([id, parts]) => ({ id, parts, name: parts.length > 1 ? (id === "Opera" ? "Opera GX" : id) : said(parts[0]).name, on: parts.some(e => placed.get(e.id)) }))
      .sort((a, b) => a.name.localeCompare(b.name, sk() ? "sk" : "en"));
    const section = (title, note, all) => all.length ? [head(title, note), card(...all.flatMap(pack))] : [];
    return [
      loadCard(),
      sleepCard(),
      ...section("optStartOn", "optStartupNote", list.filter(p => p.on)),
      ...section("optStartOff", null, list.filter(p => !p.on)),
      ...(locked.length ? [head("optLocked", "optLockedNote"), card(...locked.map(e => row("start_" + e.id, said(e).name, said(e).note, usage([e]))))] : []),
    ];
  }

  /** One app, or the parts of one under a row that opens. */
  function pack({ id, parts, name }) {
    if (parts.length === 1) return [entry(parts[0])];
    const on = parts.filter(e => e.on).length, open = unfolded.has(id);
    const rows = [row("pack_" + id, el("button", { class: "fold", "aria-expanded": String(open), onclick: () => { open ? unfolded.delete(id) : unfolded.add(id); render(); } },
      el("span", {}, name), el("span", { class: "v" }, `${on} ${tr("optOf")} ${parts.length}`), svg(10, '<path d="m2 3.5 3 3 3-3"/>')), null, badge(...parts), usage(parts),
      toggle(name, on > 0, to => flipStart(id, parts, to), busy))];
    if (open) rows.push(...parts.map(e => { const r = entry(e); r.classList.add("part"); return r; }));
    return rows;
  }
  function entry(e) {
    const { name, note } = said(e);
    return row("start_" + e.id, name, note, badge(e), usage([e]), toggle(name, e.on, to => flipStart(null, [e], to), busy));
  }
  /** Turning a whole app on again brings back only the parts that were on before. */
  function flipStart(id, parts, on) {
    let some = parts.filter(e => e.on !== on);
    if (id && !on) before.set(id, some.map(e => e.id));
    if (id && on) some = some.filter(e => !before.has(id) || before.get(id).includes(e.id));
    for (const e of some) e.on = on;
    // PowerToys has a switch of its own, which also keeps it from adding itself again. That one has to go first.
    const own = data.items.find(i => i.id === "powertoys");
    if (on && own?.on && some.length === 1 && /\\PowerToys\\/.test(some[0].key)) {
      act("optimize_set", { ids: [own.id], on: false }, null, async () => { await load(); await askStartup(); });
      return;
    }
    act("optimize_set_startup", { ids: some.map(e => e.id), on }, null, askStartup);
  }
  const usage = parts => {
    const run = parts.filter(e => e.running), sum = k => run.reduce((n, e) => n + e[k], 0);
    return el("span", { class: "v use" }, run.length ? `${percent(sum("cpu"))} · ${size(sum("memory_mb"))}` : tr("optNotRunning"));
  };
  /** Only for programs we know. Heavy: over 300 MB of memory or 1 % of the whole processor now. */
  function badge(...parts) {
    const on = parts.filter(e => e.on);
    if (!on.length || !on.every(e => e.missing || said(e).safe)) return null;
    // The mean, so that the badge does not flicker.
    const cpu = answers.reduce((n, a) => n + a.entries.reduce((m, e) => m + (on.some(o => o.id === e.id) ? e.cpu : 0), 0), 0) / answers.length;
    const heavy = on.some(e => e.running) && (on.reduce((n, e) => n + e.memory_mb, 0) >= 300 || cpu >= 1);
    const text = tr(heavy ? "optHeavy" : "optSafe"), tip = tr(on.every(e => e.missing) ? "optMissing" : heavy ? "optHeavyNote" : "optSafeNote");
    return el("button", { class: "tag " + (heavy ? "heavy" : "safe"), "aria-label": `${text}. ${tip}`, "data-tip": tip,
      onmouseenter: x => showTip(x.currentTarget), onmouseleave: hideTip, onfocus: x => showTip(x.currentTarget), onblur: hideTip, onclick: x => showTip(x.currentTarget) }, text);
  }

  /** The whole PC on top, apart from the programs that make it up. */
  function loadCard() {
    const mean = f => answers.reduce((n, a) => n + f(a), 0) / answers.length;
    const cpu = mean(a => a.cpu), names = new Set(answers.flatMap(a => a.busy.map(b => b.name)));
    const last = n => answers.findLast(a => a.busy.some(b => b.name === n)).busy.find(b => b.name === n);
    const busiest = [...names].map(n => ({ name: n, cpu: mean(a => a.busy.find(b => b.name === n)?.cpu ?? 0), memory_mb: last(n).memory_mb })).filter(b => b.cpu >= .3).sort((a, b) => b.cpu - a.cpu).slice(0, 5);
    const top = Math.max(1, ...busiest.map(b => b.cpu)), free = startup.memory_free_mb, all = startup.memory_mb, tight = free < all * .1;
    const ring = svg(64, `<circle cx="32" cy="32" r="27"/><circle class="arc" cx="32" cy="32" r="27" pathLength="100" stroke-dasharray="${Math.max(.01, Math.min(100, cpu))} 100" transform="rotate(-90 32 32)"/>`);
    return card(
      el("div", { class: "row total", "data-id": "optTotal" },
        el("div", { class: "ring", role: "img", "aria-label": `${tr("optTotal")} ${percent(cpu)}` }, ring, el("strong", {}, Math.round(cpu) + " %")),
        el("div", { class: "l" }, el("strong", {}, tr("optTotal")), el("p", {}, tr(cpu < 40 ? "optEasy" : cpu < 80 ? "optSomeLoad" : "optFull")),
          el("p", { class: tight ? "tight" : "" }, tr(tight ? "optTight" : "optFree") + " " + `${gb(free)} ${tr("optOf")} ${gb(all)}`))),
      ...busiest.map(b => el("div", { class: "row busy", "data-id": "busy_" + b.name },
        el("div", { class: "l" }, el("span", {}, programName(b.name)), /^memory compression$/i.test(b.name) ? info(programName(b.name), tr("optCompressNote")) : null, el("i", {}, el("b", { style: `width:${b.cpu / top * 100}%` }))),
        el("span", { class: "v" }, b.memory_mb ? size(b.memory_mb) : ""), el("span", { class: "n" }, percent(b.cpu)))));
  }

  // What keeps the PC awake. Asked only on a click, because Windows wants permission for it.
  let sleep = null, awake = null;
  function sleepCard() {
    if (!sleep) { sleep = {}; call("optimize_sleep").then(s => { sleep = s; if (page === "optimize_startup") render(); }).catch(() => {}); }
    const never = sleep.sleep_after === 0, minutes = Math.round(sleep.sleep_after / 60);
    const after = sleep.sleep_after ? `${tr("optSleepAfter")} ${minutes >= 60 ? (minutes / 60).toLocaleString(sk() ? "sk" : "en", { maximumFractionDigits: 1 }) + " h" : Math.max(1, minutes) + " min"}` : never ? tr("optSleepNever") : "";
    const ask = el("button", { class: "btn", disabled: busy, onclick: () => act("optimize_awake", {}, found => { awake = found; }, async () => {}) }, tr("optAwakeRun"));
    return card(
      row("optSleep", tr("optSleep"), [never ? tr("optSleepNeverNote") : "", tr("optSleepNote")].join(" ").trim(), el("span", { class: "v" }, after), ask),
      ...(!awake ? [] : !awake.length ? [row("optAwakeNone", tr("optAwakeNone"), tr("optAwakeNoneNote"))] : awake.map(a => {
        const sound = a.kind === "driver" && /audio/i.test(a.name + a.why), kernel = a.name === "Legacy Kernel Caller";
        const note = sound ? tr("optAwakeSound") : [a.kind === "service" ? tr("optAwakeService") : "", a.why].filter(Boolean).join(". ");
        return row(`awake_${a.kind}_${a.name}`, kernel ? tr("optAwakeKernel") : a.kind === "process" ? programName(a.name) : a.name, note || null, el("span", { class: "v" }, tr(a.screen && a.sleep ? "optAwakeBoth" : a.screen ? "optAwakeScreen" : "optAwakeSleep")));
      })));
  }

  // Folders that OneDrive has taken. Copying goes on outside `act`, so that the rest of the window can be used.
  let one = null, oneError = "", oneAsked = 0, oneBusy = false, oneMoving = false;
  async function askOne() {
    if (oneBusy) return;
    oneBusy = true;
    try {
      one = await call("optimize_onedrive");
      oneError = "";
    } catch (e) {
      oneError = String(e);
    }
    oneBusy = false;
    oneAsked = Date.now();
    if (state && page.startsWith("optimize")) render();
    // Also when the window was opened again while the copying went on.
    if (one?.progress) setTimeout(askOne, 700);
  }
  async function bringBack() {
    oneMoving = true;
    one.progress = { done: 0, bytes: one.folders.reduce((n, f) => n + f.bytes, 0) };
    render();
    setTimeout(askOne, 300);
    let failed = null;
    try {
      await call("optimize_onedrive_back");
    } catch (e) {
      failed = String(e);
    }
    // An answer that was on its way still says that it is copying.
    while (oneBusy) await new Promise(r => setTimeout(r, 50));
    one.progress = null;
    await askOne();
    oneMoving = false;
    render();
    if (failed) return toast({ stopped: tr("optOneStopped"), space: tr("optOneSpace"), managed: tr("optOneManaged"), files: tr("optOneChanging") }[failed] ?? tr("optOneFailed") + failed);
    restart = true;
    toast(tr("optOneDone"));
    // Otherwise OneDrive would offer to take them again.
    const own = data?.items.find(i => i.id === "onedrivefolders");
    if (own && !own.on) flip(own, true);
  }
  // As Windows counts them.
  const bytes = n => { const mb = n / 1048576; return mb >= 1000 ? gb(mb) : mb >= 1 || !n ? count(Math.round(mb)) + " MB" : "< 1 MB"; };
  function onePage() {
    const wait = waiting();
    if (wait) return wait;
    const opened = $("page").firstElementChild?.dataset.id !== page;
    if (!oneBusy && !oneMoving && !one?.progress && Date.now() - oneAsked > (opened ? 3000 : 60000)) askOne();
    if (!one) return [loading(page, oneError, () => { oneError = ""; oneAsked = 0; render(); })];
    const own = data.items.find(i => i.id === "onedrivefolders"), keep = own ? [card(item(own))] : [];
    if (!one.folders.length) return [card(row("optOneFine", tr("optOneFine"), null, el("span", { class: "v" }, tr("optOneHere")))), ...keep];
    const p = one.progress, tight = one.free < one.need + 2 * 1024 ** 3;
    const files = one.folders.map(f => {
      const notes = [`${f.from} → ${f.to}`, f.cloud ? `${tr("optOneCloud")} ${count(f.cloud)}.` : "", f.renamed ? `${tr("optOneRenamed")} ${count(f.renamed)}.` : "", f.links ? `${tr("optOneLinks")} ${count(f.links)}.` : ""];
      return row("one_" + f.id, tr("one_" + f.id), notes.filter(Boolean).join(" "), el("span", { class: "v" }, `${tr("optOneFiles")} ${count(f.files)} · ${bytes(f.bytes)}`));
    });
    const sum = k => one.folders.reduce((n, f) => n + f[k], 0);
    const down = sum("cloud") && !p ? row("optOneDown", tr("optOneDown"), tr("optOneCloudHint"), el("span", { class: "v" }, `${tr("optOneFiles")} ${count(sum("cloud"))} · ${bytes(sum("cloud_bytes"))}`)) : null;
    const last = p ? el("div", { class: "row busy", "data-id": "optOneMoving" },
      el("div", { class: "l" }, el("span", { role: "status" }, tr("optOneMoving")), info(tr("optOneMoving"), tr("optOneMovingNote")), el("i", {}, el("b", { style: `width:${p.bytes ? p.done / p.bytes * 100 : 100}%` }))),
      el("span", { class: "v" }, `${bytes(p.done)} ${tr("optOf")} ${bytes(p.bytes)}`), el("button", { class: "btn", onclick: () => call("optimize_onedrive_stop") }, tr("optOneStop")))
      : row("optOneTotal", tr("optOneTotal"), null, el("span", { class: "v" }, `${bytes(one.need)} · ${tr("optOneFree")} ${bytes(one.free)}`),
        el("button", { class: "btn main", disabled: busy || tight || one.managed, onclick: () => { if (sure === "one") { sure = ""; bringBack(); } else { sure = "one"; render(); } }, onblur: () => { if (sure === "one") { sure = ""; render(); } } }, tr(sure === "one" ? "optSure" : "optOneRun")));
    const problem = one.managed ? "optOneManaged" : tight && !p ? "optOneSpace" : null;
    return [head("optOneList", "optOneListNote"), card(...files, down, last, problem ? row("optOneProblem", el("span", { class: "v" }, tr(problem))) : null), ...keep];
  }

  // What we know about programs: [part of the key or file, Slovak name, English name, Slovak note, English note, whether it can be off without trouble].
  // `null` keeps the name that the program gives itself.
  const ABOUT = [
    [/iCloudHomeStartupTask/, "iCloud, hlavná appka", "iCloud, main app", "Prihlásenie a nastavenia iCloudu.", "Sign-in and settings of iCloud."],
    [/iCloudDriveStartupTask/, "iCloud Drive", "iCloud Drive", "Synchronizuje súbory. Vypnutý sa nezosynchronizuje, kým iCloud neotvoríš.", "Syncs files. When off, nothing syncs until you open iCloud."],
    [/iCloudPhotosStartupTask/, "iCloud Fotky", "iCloud Photos", "Sťahuje a nahráva tvoje fotky.", "Downloads and uploads your photos."],
    [/iCloudPhotoStreamsStartupTask/, "iCloud Zdieľané albumy", "iCloud Shared Albums", "Fotky v albumoch, ktoré zdieľaš s inými.", "Photos in albums you share with others."],
    [/iCloudCKKSStartupTask/, "iCloud Kľúčenka", "iCloud Keychain", "Heslá uložené v iCloude.", "Passwords kept in iCloud."],
    [/Opera GX scheduled assistant/, "Opera GX: aktualizácie asistenta", "Opera GX: assistant updates"],
    [/Opera GX scheduled Autoupdate/, "Opera GX: aktualizácie prehliadača", "Opera GX: browser updates"],
    [/browser_assistant/, "Opera GX Browser Assistant", null, "Doplnok Opery, ktorý beží, aj keď je prehliadač zatvorený. Opera funguje aj bez neho.", "An add-on that runs even when the browser is closed. Opera works without it.", true],
    [/opera\.exe/, "Opera GX", "Opera GX", "Prehliadač sa otvorí, až keď ho spustíš.", "The browser opens only when you start it.", true],
    [/^RazerAppEngine$/, "Razer Synapse a Chroma", "Razer Synapse and Chroma", "Nastavenia a podsvietenie zariadení Razer.", "Settings and lighting of Razer devices."],
    [/^RzAppEngine$/, "Razer 7.1 Surround Sound", "Razer 7.1 Surround Sound", "Priestorový zvuk slúchadiel.", "Surround sound of headsets."],
    [/RZSurroundHelper/, "Razer Surround, pomocník", "Razer Surround helper"],
    [/RazerCortex/, "Razer Cortex", "Razer Cortex", "Zrýchľovač hier. Hry idú aj bez neho.", "Game booster. Games run without it.", true],
    [/^RazerAxon$/, "Razer Axon", "Razer Axon", "Živé tapety.", "Live wallpapers.", true],
    [/P508PowerAgent/, "ASUS ROG Strix Carry (myš)", "ASUS ROG Strix Carry (mouse)", "Časť Armoury Crate pre túto myš.", "Part of Armoury Crate for this mouse."],
    [/AcPowerNotification/, "ASUS AcPowerNotification", null, "Časť Armoury Crate.", "Part of Armoury Crate."],
    [/ArmourySocketServer/, "ASUS ArmourySocketServer", null, "Časť Armoury Crate.", "Part of Armoury Crate."],
    [/NoiseCancelingEngine/, "ASUS NoiseCancelingEngine", null, "Časť Armoury Crate.", "Part of Armoury Crate."],
    [/asus_framework/, "ASUS Armoury Crate", "ASUS Armoury Crate", "Základ appky Armoury Crate, ktorá ovláda ventilátory a svetlá od ASUSu.", "The base of Armoury Crate, which controls fans and lights from ASUS."],
    [/Wondershare|WSHelper/, "Wondershare Helper", "Wondershare Helper", "Pomocník programov Wondershare. Idú aj bez neho.", "Helper of Wondershare programs. They work without it.", true],
    [/^Discord$/, "Discord", "Discord", "Kým ho neotvoríš, neprídu správy ani hovory.", "No messages or calls until you open it.", true],
    [/steam\.exe/, "Steam", "Steam", "Hry spustíš ako doteraz, Steam sa otvorí s nimi.", "Games start as before; Steam opens with them.", true],
    [/^RiotClient$/, "Riot Client", "Riot Client", "Otvorí sa sám, keď spustíš hru. Vanguard je zvlášť a ostáva zapnutý.", "Opens by itself when you start a game. Vanguard is separate and stays on.", true],
    [/EpicGames/, "Epic Games", "Epic Games", null, null, true],
    [/RobloxPlayer/, "Roblox", "Roblox", "Čaká na pozadí, aby sa hry otvorili rýchlejšie.", "Waits in the background so that games open faster.", true],
    [/^Medal$/, "Medal", "Medal", "Kým ho neotvoríš, nenahráva klipy.", "Records no clips until you open it.", true],
    [/^Overwolf$/, "Overwolf", "Overwolf", "Doplnky do hier potom nenabehnú samy.", "Game add-ons then do not start by themselves.", true],
    [/blitz/i, "Blitz", "Blitz", "Štatistiky do hier, kým ho neotvoríš, sa neukážu.", "Game statistics do not show until you open it.", true],
    [/CurseForge/, "CurseForge", "CurseForge", null, null, true],
    [/Docker Desktop/, "Docker Desktop", "Docker Desktop", "Kontajnery nepôjdu, kým ho neotvoríš.", "Containers do not run until you open it.", true],
    [/Figma Agent/, "Figma Agent", "Figma Agent", "Sprístupňuje Figme v prehliadači písma z počítača.", "Gives Figma in the browser the fonts of this PC.", true],
    [/^SpotifyAB/, "Spotify", "Spotify", null, null, true],
    [/WhatsApp/, "WhatsApp", "WhatsApp", "Kým ho neotvoríš, neprídu správy.", "No messages until you open it.", true],
    [/^OpenAI\./, null, null, null, null, true],
    [/^Claude_/, "Claude", "Claude", "Kým ho neotvoríš, Claude nevie pracovať na tomto počítači.", "Until you open it, Claude cannot work on this PC."],
    [/NVIDIA Broadcast/, "NVIDIA Broadcast", "NVIDIA Broadcast", "Čistí zvuk mikrofónu. Kým ho neotvoríš, mikrofón cez Broadcast nepôjde.", "Cleans the sound of the microphone. Until you open it, the Broadcast microphone does not work."],
    [/^Universal Control$/, "PreSonus Universal Control", "PreSonus Universal Control", "Ovláda zvukovú kartu PreSonus.", "Controls the PreSonus audio interface."],
    [/PowerToys/, "PowerToys", "PowerToys", "Nástroje od Microsoftu, napríklad Command Palette. Skratky nepôjdu, kým ich neotvoríš.", "Tools by Microsoft, such as Command Palette. Their shortcuts do not work until you open them.", true],
    [/CommandPalette/, "Command Palette", "Command Palette"],
    [/^Microsoft\.Todos/, null, null, null, null, true],
    [/^Microsoft\.GamingApp/, "Xbox", "Xbox", null, null, true],
    [/^Microsoft\.WindowsTerminal/, null, null, null, null, true],
    [/^Microsoft\.StartExperiencesApp/, "Widgety a správy", "Widgets and news", "Obsah panela s widgetmi.", "Content of the widgets panel.", true],
    [/^Microsoft\.YourPhone/, "Prepojenie s telefónom", "Phone Link", "Kým ho neotvoríš, neprídu oznámenia z telefónu.", "No notifications from the phone until you open it.", true],
    [/CrossDevice/, "Mobilné zariadenia", "Mobile devices", "Časť Windowsu, cez ktorú vidí telefón.", "The part of Windows that sees your phone."],
    [/^SecurityHealth$/, "Zabezpečenie Windows", "Windows Security"],
    [/^egui$/, "ESET", "ESET"],
    [/^Riot Vanguard$/, "Riot Vanguard", "Riot Vanguard"],
  ];
  /** Name, note and whether it is safe to turn off. */
  function said(e) {
    const a = ABOUT.find(a => a[0].test(e.key.replace(/^\\.*\\/, "")) || a[0].test(e.file)), pick = i => a && (sk() ? a[i] : a[i + 1] ?? (i === 1 ? a[1] : null));
    const note = [pick(3), e.missing ? tr("optMissing") : "", e.also ? tr("optAlso") : ""].filter(Boolean).join(" ");
    return { name: pick(1) || e.name, note: note || null, safe: !!a?.[5] };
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
      }), link("optimize_startup"), link("optimize_onedrive", one ? tr(one.progress ? "optOneMoving" : one.folders.length ? "optOneThere" : "optOneHere") : null), data.apps.length ? link("optimize_apps") : null),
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

  PAGES.optimize_startup = { parent: "optimize", color: "#ff3b30", icon: '<path d="M8 2.4v5.4"/><path d="M11.4 4.6a5 5 0 1 1-6.8 0"/>', finds: ["optStartup", "optTotal", "optSleep"], body: startupPage };
  PAGES.optimize_onedrive = { parent: "optimize", color: "#0a84ff", icon: '<path d="M4.6 12h6.6a2.6 2.6 0 0 0 .5-5.1 3.9 3.9 0 0 0-7.4-.7A2.9 2.9 0 0 0 4.6 12z"/>', finds: ["optOneList"], body: onePage };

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
    .total { gap: 16px; padding-block: 14px; }
    .ring { position: relative; flex: none; width: 64px; height: 64px; display: grid; place-items: center; }
    .ring svg { position: absolute; inset: 0; fill: none; stroke: var(--line); stroke-width: 6; }
    .ring .arc { stroke: var(--accent); stroke-linecap: round; transition: stroke-dasharray .5s; }
    .ring strong { font-size: 15px; font-weight: 660; font-variant-numeric: tabular-nums; }
    .total .l strong { font-size: 15px; font-weight: 620; }
    .total p { margin: 2px 0 0; color: var(--dim); }
    .total p.tight { color: var(--text); font-weight: 560; }
    .total + .busy::before { left: 0; right: 0; }
    .busy + .busy::before { display: none; }
    .busy { min-height: 36px; padding-block: 5px; }
    .total + .busy { padding-top: 12px; }
    .busy:last-child { padding-bottom: 12px; }
    .busy .l i { display: block; height: 4px; margin-top: 5px; border-radius: 2px; background: var(--line); }
    .busy .l b { display: block; height: 100%; min-width: 4px; border-radius: 2px; background: var(--accent); transition: width .5s; }
    .busy .v, .busy .n { font-variant-numeric: tabular-nums; text-align: right; }
    .busy .v { min-width: 58px; font-size: 12px; }
    .busy .n { min-width: 48px; font-weight: 560; }
    .use { flex: none; font-variant-numeric: tabular-nums; }
    .fold { display: flex; align-items: center; gap: 8px; max-width: 100%; }
    .fold svg { width: 10px; height: 10px; fill: none; stroke: var(--dim); stroke-width: 1.5; stroke-linecap: round; stroke-linejoin: round; transition: transform .2s; }
    .fold[aria-expanded=true] svg { transform: rotate(180deg); }
    .row.part { padding-left: 28px; }
    .row.part::before { left: 28px; }
    .tag { flex: none; padding: 2px 8px; border-radius: 9px; font-size: 11.5px; font-weight: 560; color: var(--text); }
    .tag::before { content: ""; display: inline-block; width: 6px; height: 6px; margin-right: 5px; border-radius: 3px; vertical-align: 1px; background: #30d158; }
    .tag { background: color-mix(in srgb, #30d158 16%, transparent); }
    .tag.heavy { background: color-mix(in srgb, #ff9f0a 20%, transparent); }
    .tag.heavy::before { border-radius: 1px; rotate: 45deg; background: #ff9f0a; }
    .info.basic { color: var(--accent); opacity: 1; }
    .info.basic svg { width: 13px; height: 13px; fill: currentColor; stroke-linejoin: round; }`));
}
