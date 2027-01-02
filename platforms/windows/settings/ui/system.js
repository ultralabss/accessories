"use strict";
// The pages "Windows": the settings of Windows that people really use, read and changed in platforms/windows/system.
// Loaded after optimize.js; it adds itself to PAGES and TEXT. What we do not have opens the page of Windows.
{
  Object.assign(TEXT, {
    sys_network: ["Sieť", "Network"],
    sys_bluetooth: ["Bluetooth", "Bluetooth"],
    sys_display: ["Obrazovky", "Displays"],
    sys_sound: ["Zvuk", "Sound"],
    sys_look: ["Tapeta a farby", "Wallpaper and colors"],
    sys_notify: ["Oznámenia", "Notifications"],
    sys_input: ["Myš a klávesnica", "Mouse and keyboard"],
    sys_power: ["Napájanie", "Power"],
    sys_storage: ["Úložisko", "Storage"],
    sys_apps: ["Appky", "Apps"],
    sys_privacy: ["Kamera a mikrofón", "Camera and mic"],
    sys_more: ["Ďalšie vo Windowse", "More in Windows"],
    sys_about: ["O počítači", "About this PC"],
    load_sys_network: ["Zisťujem, ako je počítač pripojený.", "Checking how this PC is connected."],
    load_sys_bluetooth: ["Hľadám spárované zariadenia.", "Looking for paired devices."],
    load_sys_display: ["Zisťujem, čo obrazovky vedia.", "Checking what the displays can do."],
    load_sys_sound: ["Hľadám reproduktory a mikrofóny.", "Looking for speakers and microphones."],
    load_sys_look: ["Pozerám na plochu.", "Looking at the desktop."],
    load_sys_notify: ["Zisťujem, kto ti posiela oznámenia.", "Checking who sends you notifications."],
    load_sys_input: ["Zisťujem, ako je nastavená myš.", "Checking how the mouse is set."],
    load_sys_power: ["Zisťujem, kedy počítač zaspí.", "Checking when this PC goes to sleep."],
    load_sys_storage: ["Pozerám, koľko je na diskoch miesta.", "Checking the space on the drives."],
    load_sys_privacy: ["Zisťujem, kto smie ku kamere a mikrofónu.", "Checking who may use the camera and microphone."],
    load_sys_about: ["Zisťujem, čo je to za počítač.", "Checking what this PC is."],

    sysChanged: ["Nepodarilo sa zmeniť: ", "Could not change: "],
    sysOnlyWindows: ["Otvorí stránku Windowsu", "Opens a page of Windows"],
    sysOffline: ["Bez internetu", "No internet"],
    sysCable: ["Kábel", "Cable"],
    sysWifi: ["Wi-Fi", "Wi-Fi"],
    sysNets: ["Siete v okolí", "Networks nearby"],
    sysNetsNote: ["Heslo k novej sieti sa zadáva vo Windowse. Ak zoznam chýba, Windows nemá povolenú polohu.", "The password of a new network is entered in Windows. If the list is missing, location is not allowed in Windows."],
    sysJoin: ["Pripojiť", "Connect"],
    sysOnNow: ["Pripojené", "Connected"],
    sysPassword: ["Zadať heslo", "Enter password"],
    sysIp: ["IP adresa", "IP address"],
    sysGateway: ["Router", "Router"],
    sysDns: ["DNS", "DNS"],
    sysMac: ["MAC adresa", "MAC address"],
    sysSpeed: ["Rýchlosť linky", "Link speed"],
    sysAdapter: ["Sieťová karta", "Network adapter"],
    sysVpn: ["VPN", "VPN"],
    sysIpSet: ["Ručná IP a DNS", "Manual IP and DNS"],
    sysProxy: ["Proxy", "Proxy"],

    sysBt: ["Bluetooth", "Bluetooth"],
    sysBtNone: ["Tento počítač nemá Bluetooth, alebo je vypnutý v BIOSe.", "This PC has no Bluetooth, or it is turned off in the BIOS."],
    sysBtEmpty: ["Zatiaľ nie je nič spárované.", "Nothing is paired yet."],
    sysDevices: ["Zariadenia", "Devices"],
    sysForget: ["Odstrániť", "Remove"],
    sysPair: ["Pridať zariadenie", "Add a device"],

    sysScreen: ["Obrazovka", "Display"],
    sysMain: ["hlavná", "main"],
    sysSize: ["Rozlíšenie", "Resolution"],
    sysHz: ["Obnovovacia frekvencia", "Refresh rate"],
    sysScale: ["Veľkosť textu a okien", "Size of text and windows"],
    sysTurn: ["Otočenie", "Rotation"],
    sysTurn0: ["Na šírku", "Landscape"],
    sysTurn1: ["Na výšku", "Portrait"],
    sysTurn2: ["Na šírku, naopak", "Landscape, flipped"],
    sysTurn3: ["Na výšku, naopak", "Portrait, flipped"],
    sysHdr: ["HDR", "HDR"],
    sysKeep: ["Nechať to takto?", "Keep it like this?"],
    sysKeepIn: ["Inak sa to samo vráti o", "Otherwise it goes back in"],
    sysKeepYes: ["Nechať", "Keep"],
    sysKeepNo: ["Vrátiť", "Go back"],
    sysNight: ["Nočné osvetlenie", "Night light"],
    sysArrange: ["Rozmiestnenie a hlavná obrazovka", "Arrangement and main display"],

    sysOut: ["Reproduktory", "Speakers"],
    sysIn: ["Mikrofón", "Microphone"],
    sysOutDevice: ["Kam ide zvuk", "Where sound goes"],
    sysInDevice: ["Čo ťa počuje", "What hears you"],
    sysVolume: ["Hlasitosť", "Volume"],
    sysInVolume: ["Citlivosť", "Input level"],
    sysMute: ["Stlmiť", "Mute"],
    sysInMute: ["Vypnúť mikrofón", "Mute the microphone"],
    sysNoOut: ["Žiadne reproduktory ani slúchadlá", "No speakers or headphones"],
    sysNoIn: ["Žiadny mikrofón", "No microphone"],
    sysMixer: ["Hlasitosť jednotlivých appiek", "Volume of each app"],
    sysMoreSound: ["Podrobnosti zariadení", "Device details"],

    sysTheme: ["Vzhľad Windowsu", "Windows theme"],
    sysLight: ["Svetlý", "Light"],
    sysDark: ["Tmavý", "Dark"],
    sysSystemDark: ["Tmavá lišta a Štart", "Dark taskbar and Start"],
    sysGlass: ["Priehľadnosť", "Transparency"],
    sysGlassNote: ["Okná a ponuky Windowsu. Od toho závisí aj sklenený bočný panel tohto okna.", "Windows and menus of Windows. The glass sidebar of this window depends on it too."],
    sysWallpaper: ["Tapeta", "Wallpaper"],
    sysChange: ["Vybrať obrázok", "Choose a picture"],
    sysFit: ["Umiestnenie", "Fit"],
    sysFit_fill: ["Vyplniť", "Fill"],
    sysFit_fit: ["Prispôsobiť", "Fit"],
    sysFit_stretch: ["Roztiahnuť", "Stretch"],
    sysFit_center: ["Na stred", "Center"],
    sysFit_tile: ["Vedľa seba", "Tile"],
    sysFit_span: ["Cez všetky obrazovky", "Span"],
    sysColors: ["Hlavná farba", "Accent color"],
    sysLock: ["Zamknutá obrazovka", "Lock screen"],

    sysToasts: ["Oznámenia", "Notifications"],
    sysToastSound: ["Zvuk oznámení", "Notification sound"],
    sysToastLock: ["Aj na zamknutej obrazovke", "Also on the lock screen"],
    sysToastApps: ["Kto smie posielať", "Who may send them"],
    sysToastAppsNote: ["Sú tu appky, ktoré už niekedy oznámenie poslali. Otvorenú appku niekedy treba spustiť znova.", "Apps that have sent a notification before. An open app sometimes has to be started again."],
    sysNobody: ["Zatiaľ žiadna appka.", "No apps yet."],

    sysMouse: ["Myš", "Mouse"],
    sysPointer: ["Rýchlosť kurzora", "Pointer speed"],
    sysAccel: ["Zrýchlenie pohybu", "Pointer acceleration"],
    sysAccelNote: ["Rýchly pohyb rukou posunie kurzor ďalej. Do hier sa hodí vypnuté.", "A fast move of the hand takes the pointer further. For games it is better off."],
    sysButton: ["Hlavné tlačidlo", "Main button"],
    sysLeft: ["Ľavé", "Left"],
    sysRight: ["Pravé", "Right"],
    sysLines: ["Riadky na jedno otočenie kolieska", "Lines per turn of the wheel"],
    sysDouble: ["Rýchlosť dvojkliku", "Double-click speed"],
    sysKeyboard: ["Klávesnica", "Keyboard"],
    sysDelay: ["Kedy sa podržaný kláves začne opakovať", "When a held key starts to repeat"],
    sysDelay0: ["Hneď", "At once"],
    sysDelay1: ["Skoro", "Soon"],
    sysDelay2: ["Neskôr", "Later"],
    sysDelay3: ["Najneskôr", "Latest"],
    sysRate: ["Ako rýchlo sa opakuje", "How fast it repeats"],
    sysTouchpad: ["Touchpad", "Touchpad"],
    sysLanguage: ["Jazyk a rozloženie klávesnice", "Language and keyboard layout"],

    sysMode: ["Režim", "Mode"],
    sysModeNote: ["Výkon zrýchli procesor, ale počítač viac hreje a hučí.", "Performance makes the processor faster, but the PC gets warmer and louder."],
    sysMode_saver: ["Úsporný", "Efficient"],
    sysMode_balanced: ["Vyvážený", "Balanced"],
    sysMode_fast: ["Výkon", "Performance"],
    sysScreenOff: ["Zhasnúť obrazovku po", "Turn the display off after"],
    sysSleep: ["Uspať počítač po", "Put the PC to sleep after"],
    sysPlugged: ["V zásuvke", "Plugged in"],
    sysOnBattery: ["Na batériu", "On battery"],
    sysBattery: ["Batéria", "Battery"],
    sysNever: ["Nikdy", "Never"],

    sysFree: ["voľných", "free"],
    sysOf: ["z", "of"],
    sysDrive: ["Disk", "Drive"],
    sysBin: ["Kôš", "Recycle Bin"],
    sysBinEmpty: ["Prázdny", "Empty"],
    sysEmpty: ["Vysypať", "Empty"],
    sysClean: ["Vyčistiť nepotrebné súbory", "Clean up unneeded files"],

    sysUninstall: ["Všetky appky a odinštalovanie", "All apps and uninstalling"],
    sysDefaults: ["Predvolené appky", "Default apps"],
    sysFeatures: ["Voliteľné časti Windowsu", "Optional features"],

    sysCamera: ["Kamera", "Camera"],
    sysMic: ["Mikrofón", "Microphone"],
    sysCameraOn: ["Appky smú používať kameru", "Apps may use the camera"],
    sysMicOn: ["Appky smú používať mikrofón", "Apps may use the microphone"],
    sysClassic: ["Programy mimo Obchodu", "Programs from outside the Store"],
    sysClassicNote: ["Windows ich vie povoliť len všetky naraz. Naposledy ich použili:", "Windows can only allow all of them together. Last used by:"],
    sysLocked: ["Zakázal to správca počítača.", "Turned off by the administrator."],
    sysUsing: ["Práve používa", "In use now"],
    sysPrivacyMore: ["Ostatné povolenia", "Other permissions"],

    sysUpdate: ["Aktualizácie Windowsu", "Windows Update"],
    sysSecurity: ["Zabezpečenie", "Security"],
    sysSignIn: ["Heslo, PIN a prihlásenie", "Password, PIN and sign-in"],
    sysYou: ["Účet Windowsu", "Windows account"],
    sysTime: ["Dátum a čas", "Date and time"],
    sysPrinters: ["Tlačiarne a skenery", "Printers and scanners"],
    sysEase: ["Zjednodušenie ovládania", "Accessibility"],
    sysGame: ["Herný režim", "Game Mode"],
    sysRecovery: ["Obnovenie počítača", "Recovery"],
    sysAll: ["Všetky Nastavenia Windowsu", "All Windows Settings"],

    sysName: ["Názov počítača", "PC name"],
    sysEdition: ["Windows", "Windows"],
    sysCpu: ["Procesor", "Processor"],
    sysGpu: ["Grafika", "Graphics"],
    sysMemory: ["Pamäť", "Memory"],
    sysUp: ["Beží bez reštartu", "Running since restart"],
    sysCopy: ["Kopírovať", "Copy"],
    sysRename: ["Premenovať", "Rename"],
  });

  const calls = backend.sample && sample();
  const call = calls ? async (n, a) => calls[n](a) : backend.call;

  /** What each page shows, by its name without `sys_`; when it was read; how often it changed here. */
  const data = {}, read = {}, errors = {}, turns = {};
  let wall, wallAsked = 0, screenAt = null, sure = "", keepUntil = 0;
  const own = p => p.startsWith("sys_") && LIVE[p.slice(4)] !== undefined;
  /** How often a page that is open is read again, in seconds. Looking for networks slows the Wi-Fi down, so that one rests longer. */
  const LIVE = { network: 15, bluetooth: 6, display: 5, sound: 3, look: 6, notify: 10, input: 10, power: 10, storage: 10, privacy: 4, about: 30 };

  const running = {};
  /** Reads a page. One reading at a time; one that began before a change is out of date and is not shown. */
  function ask(p) {
    return running[p] ??= (async () => {
      const turn = turns[p] ?? 0;
      try {
        const d = await call("system_read", { page: p });
        errors[p] = "";
        if (turn === (turns[p] ?? 0)) {
          const same = JSON.stringify(d) === JSON.stringify(data[p]);
          data[p] = d;
          if (d.tried && !keepUntil) keepUntil = Date.now() + d.wait * 1000;
          if (!d.tried) keepUntil = 0;
          if (same) return;
        }
      } catch (e) {
        errors[p] = String(e);
        if (data[p]) return;
      } finally {
        read[p] = Date.now();
        running[p] = null;
      }
      if (page === "sys_" + p && state && !held()) render();
    })();
  }
  async function askWall() {
    wallAsked = Date.now();
    try {
      const w = await call("system_read", { page: "wallpaper" });
      if (w === wall) return;
      wall = w;
    } catch { wall = null; }
    if (page === "sys_look") render();
  }
  /** While a slider is held or a list is open, the page stays as it is. */
  const held = () => !!document.querySelector("#page select:open, #page input[type=range]:active");

  /** Changes one thing in Windows. `now` shows it at once; then the page is read again. */
  async function put(p, what, value, now) {
    turns[p] = (turns[p] ?? 0) + 1;
    $("toast").classList.remove("on");
    if (now) { now(data[p]); render(); }
    let failed;
    try {
      await call("system_set", { what: `${p}.${what}`, value });
    } catch (e) { failed = String(e); }
    if (failed) toast(tr("sysChanged") + failed);
    turns[p]++;
    await running[p];
    await ask(p);
    render();
    return !failed;
  }
  /** Of a slider on the move only the last place is sent, one at a time. */
  const queue = {};
  function follow(p, what, value) {
    const k = p + what;
    turns[p] = (turns[p] ?? 0) + 1;
    if (queue[k]) return void (queue[k].next = value);
    const q = queue[k] = {};
    (async () => {
      for (let v = value; v !== undefined; v = q.next, q.next = undefined) {
        try {
          await call("system_set", { what: `${p}.${what}`, value: v });
        } catch (e) { toast(tr("sysChanged") + e); break; }
        if (q.next === undefined) break;
      }
      delete queue[k];
    })();
  }

  // Rows

  /** A list of choices that is not one of our own settings. */
  const pop = (label, options, now, pick, disabled) => el("select", { "aria-label": label, disabled, onchange: e => pick(e.currentTarget.value) }, el("button", {}, document.createElement("selectedcontent")), ...options.map(([v, text]) => el("option", { value: v, selected: String(v) === String(now) }, text)));
  const flip = (p, what, id, on, now, note, disabled) => row(id, tr(id), note, toggle(tr(id), on, v => put(p, what, v, d => now(d, v)), disabled));
  function slide_(id, label, min, max, now, move, end) {
    const fill = v => `--fill:${(v - min) / (max - min) * 100}%`;
    return el("input", { type: "range", min, max, step: 1, value: now, style: fill(now), "aria-label": label, oninput: e => { const t = e.currentTarget; t.style = fill(t.value); move?.(+t.value, t); }, onchange: e => end(+e.currentTarget.value) });
  }
  const pick = (id, options, now, f) => {
    const s = choice("seg", null, tr(id), null, options, now, f);
    s.prepend(el("span", { class: "thumb" }));
    return s;
  };
  const value = (id, text, note) => text ? row(id, tr(id), note, el("span", { class: "v sel" }, text)) : null;
  /** Opens a page of Windows; the arrow says that it leads out of this window. */
  const out = (id, link) => el("button", { class: "row link", "data-id": id, title: tr("sysOnlyWindows"), onclick: () => call("system_open", { link }).catch(e => toast(String(e))) }, el("span", { class: "l" }, tr(id)), svg(10, '<path d="M1.8 8.2 8 2M3.2 1.8h5v5"/>'));
  const inside = (id, f, like) => el("button", { class: "row link", "data-id": id, onclick: f }, like ? pageIcon(like) : null, el("span", { class: "l" }, tr(id)), svg(10, '<path d="m3.5 1.5 3.5 3.5-3.5 3.5"/>'));
  const plain = (id, text) => row(id, el("span", { class: "v" }, text));
  /** A button that must be pressed twice. */
  const twice = (id, label, f) => el("button", { class: "btn", onblur: () => { if (sure === id) { sure = ""; render(); } }, onclick: () => { if (sure !== id) { sure = id; render(); } else { sure = ""; f(); } } }, tr(sure === id ? "optSure" : label));
  const size_ = n => {
    const u = ["B", "KB", "MB", "GB", "TB"];
    let i = 0;
    while (n >= 1024 && i < 4) { n /= 1024; i++; }
    return n.toLocaleString(sk() ? "sk" : "en", { maximumFractionDigits: n < 10 && i > 2 ? 1 : 0 }) + " " + u[i];
  };

  // Pages

  function network(d) {
    const n = d.now;
    const speed = n?.speed ? n.speed >= 1e9 ? `${(n.speed / 1e9).toLocaleString(sk() ? "sk" : "en", { maximumFractionDigits: 1 })} Gb/s` : `${Math.round(n.speed / 1e6)} Mb/s` : "";
    const bars = s => el("span", { class: "bars", "aria-label": s + " %" }, ...[1, 30, 55, 80].map(m => el("i", { class: s >= m && "on" })));
    return [
      card(el("div", { class: "row big", "data-id": "sysNow" }, el("span", { class: "dot" + (n ? " on" : "") }), el("div", { class: "l" }, el("strong", {}, n ? n.name || tr("sysCable") : tr("sysOffline")), n ? el("small", {}, [tr(n.wifi ? "sysWifi" : "sysCable"), speed].filter(Boolean).join(" · ")) : null)),
        d.wifi == null ? null : flip("network", "wifi", "sysWifi", d.wifi, (d, v) => { d.wifi = v; if (!v) d.networks = []; })),
      ...(d.wifi ? [head("sysNets", "sysNetsNote"), card(...(d.networks.length ? d.networks.map(w => el("div", { class: "row", "data-id": "net-" + w.name }, bars(w.signal), el("div", { class: "l cut", title: w.name }, w.name),
        w.on ? el("span", { class: "v" }, tr("sysOnNow")) : el("button", { class: "btn", onclick: () => w.known ? put("network", "join", w.name) : call("system_open", { link: "ms-settings:network-wifi" }) }, tr(w.known ? "sysJoin" : "sysPassword")))) : [plain("sysNoNets", tr("nothing"))]))] : []),
      n ? card(value("sysIp", n.ip), value("sysGateway", n.gateway), value("sysDns", (n.dns ?? []).join(", ")), value("sysMac", n.mac), value("sysAdapter", n.adapter)) : null,
      card(PAGES.vpn ? inside("sysVpn", () => go("vpn")) : null, out("sysIpSet", n?.wifi ? "ms-settings:network-wifi" : "ms-settings:network-ethernet"), out("sysProxy", "ms-settings:network-proxy")),
    ];
  }

  function bluetooth(d) {
    if (d.on == null) return [card(plain("sysBtNone", tr("sysBtNone")))];
    return [
      card(flip("bluetooth", "on", "sysBt", d.on, (d, v) => { d.on = v; if (!v) d.devices = []; })),
      ...(d.on ? [head("sysDevices"), card(...(d.devices.length ? d.devices.map(b => el("div", { class: "row", "data-id": "bt-" + b.id }, el("span", { class: "dot" + (b.on ? " on" : "") }), el("div", { class: "l cut", title: b.name }, b.name), b.on ? el("span", { class: "v" }, tr("sysOnNow")) : null, twice("bt-" + b.id, "sysForget", () => put("bluetooth", "forget", b.id)))) : [plain("sysBtEmpty", tr("sysBtEmpty"))])),
      card(out("sysPair", "ms-settings:bluetooth"))] : []),
    ];
  }

  function display(d) {
    const s = d.screens.find(s => s.id === screenAt) ?? d.screens.find(s => s.main) ?? d.screens[0];
    if (!s) return [card(plain("sysNoScreen", tr("nothing")))];
    // The screens as they stand beside each other, as large as fits.
    const [x0, y0] = ["x", "y"].map(k => Math.min(...d.screens.map(s => s[k])));
    const w = Math.max(...d.screens.map(s => s.x + s.w)) - x0, h = Math.max(...d.screens.map(s => s.y + s.h)) - y0;
    const k = Math.min(400 / w, 112 / h);
    const name = s => s.name || `${tr("sysScreen")} ${d.screens.indexOf(s) + 1}`;
    const map = el("div", { class: "hero screens", "data-id": "screens" }, el("div", { style: `width:${w * k}px;height:${h * k}px` }, ...d.screens.map((o, i) => el("button", {
      "data-id": o.id, "aria-label": name(o), "aria-pressed": String(o === s), style: `left:${(o.x - x0) * k}px;top:${(o.y - y0) * k}px;width:${o.w * k}px;height:${o.h * k}px`, onclick: () => { screenAt = o.id; render(); } }, el("span", {}, String(i + 1))))));
    const wait = !!d.tried;
    const at = s.modes.find(m => m[0] === s.w && m[1] === s.h);
    const to = (what, v, now) => put("display", what, { id: s.id, to: v }, d => now(d.screens.find(o => o.id === s.id)));
    const res = m => `${m[0]} × ${m[1]}`;
    return [
      wait ? el("div", { class: "card keep", "data-id": "keep", role: "alertdialog", "aria-label": tr("sysKeep") }, el("div", { class: "row", "data-id": "keepRow" }, el("div", { class: "l" }, el("strong", {}, tr("sysKeep")), el("small", {}, tr("sysKeepIn") + " ", el("b", { class: "left" }, left()))),
        el("button", { class: "btn", onclick: () => keep(false) }, tr("sysKeepNo")), el("button", { class: "btn", onclick: () => keep(true) }, tr("sysKeepYes")))) : null,
      card(map, el("div", { class: "row", "data-id": "screenName" }, el("div", { class: "l" }, el("strong", {}, name(s))), s.main && d.screens.length > 1 ? el("span", { class: "v" }, tr("sysMain")) : null),
        row("sysSize", tr("sysSize"), null, pop(tr("sysSize"), s.modes.map(m => [res(m), res(m)]), res([s.w, s.h]), v => to("size", v.split(" × ").map(Number), o => { [o.w, o.h] = v.split(" × ").map(Number); }), wait)),
        at ? row("sysHz", tr("sysHz"), null, pop(tr("sysHz"), at[2].map(z => [z, z + " Hz"]), s.hz, v => to("hz", +v, o => { o.hz = +v; }), wait)) : null,
        s.scales ? row("sysScale", tr("sysScale"), null, pop(tr("sysScale"), s.scales.map(z => [z, z + " %"]), s.scale, v => to("scale", +v, o => { o.scale = +v; }), wait)) : null,
        row("sysTurn", tr("sysTurn"), null, pop(tr("sysTurn"), [0, 1, 2, 3].map(t => [t, tr("sysTurn" + t)]), s.turn, v => to("turn", +v, () => {}), wait)),
        s.hdr == null ? null : row("sysHdr", tr("sysHdr"), null, toggle(tr("sysHdr"), s.hdr, v => to("hdr", v, o => { o.hdr = v; }), wait))),
      card(out("sysNight", "ms-settings:nightlight"), out("sysArrange", "ms-settings:display")),
    ];
  }
  const left = () => Math.max(0, Math.ceil((keepUntil - Date.now()) / 1000)) + " s";
  function keep(on) {
    keepUntil = 0;
    put("display", "keep", on, d => { d.tried = null; });
  }

  function sound(d) {
    const part = (way, title, name, volume, mute, none) => {
      const s = d[way];
      if (!s.devices.length) return [head(title), card(plain(none, tr(none)))];
      return [head(title), card(
        row(name, tr(name), null, pop(tr(name), s.devices.map(o => [o.id, o.name]), s.now, v => put("sound", "device_" + way, v, d => { d[way].now = v; }))),
        s.volume == null ? null : row(volume, tr(volume), null, slide_(volume, tr(volume), 0, 100, s.volume, (v, t) => { t.nextElementSibling.textContent = v + " %"; follow("sound", "volume_" + way, v); }, v => put("sound", "volume_" + way, v, d => { d[way].volume = v; })), el("span", { class: "v num" }, s.volume + " %")),
        s.volume == null ? null : flip("sound", "mute_" + way, mute, s.mute, (d, v) => { d[way].mute = v; }))];
    };
    return [
      ...part("out", "sysOut", "sysOutDevice", "sysVolume", "sysMute", "sysNoOut"),
      ...part("in", "sysIn", "sysInDevice", "sysInVolume", "sysInMute", "sysNoIn"),
      card(out("sysMixer", "ms-settings:apps-volume"), out("sysMoreSound", "ms-settings:sound")),
    ];
  }

  function wallLook(d) {
    if (Date.now() - wallAsked > 8000) askWall();
    const dark = d.apps_dark;
    return [
      card(el("div", { class: "hero wall" + (wall ? " own" : ""), "data-id": "wall", role: "img", "aria-label": tr("sysWallpaper"), style: wall ? `background-image:url("${wall}")` : null }),
        row("sysWallpaper", tr("sysWallpaper"), null, el("button", { class: "btn", onclick: async () => { await put("look", "wallpaper", true); setTimeout(askWall, 900); } }, tr("sysChange"))),
        d.fit ? row("sysFit", tr("sysFit"), null, pop(tr("sysFit"), ["fill", "fit", "stretch", "center", "tile", "span"].map(f => [f, tr("sysFit_" + f)]), d.fit, v => put("look", "fit", v, d => { d.fit = v; }))) : null),
      card(el("div", { class: "row top", "data-id": "sysTheme" }, el("div", { class: "l" }, tr("sysTheme")), choice("tiles", "tile", tr("sysTheme"), null, [["light", desktop("light"), tr("sysLight")], ["dark", desktop("dark"), tr("sysDark")]], dark ? "dark" : "light", v => put("look", "dark", v === "dark", d => { d.apps_dark = d.system_dark = v === "dark"; }))),
        flip("look", "system_dark", "sysSystemDark", d.system_dark, (d, v) => { d.system_dark = v; }),
        flip("look", "glass", "sysGlass", d.glass, (d, v) => { d.glass = v; }, tr("sysGlassNote"))),
      card(out("sysColors", "ms-settings:colors"), out("sysLock", "ms-settings:lockscreen")),
    ];
  }

  const appRow = (p, what, a, find) => el("div", { class: "row", "data-id": "app-" + what + a.id }, el("div", { class: "l cut", title: a.name }, a.name), a.using ? el("span", { class: "v" }, tr("sysUsing")) : null, toggle(a.name, a.on, on => put(p, what, { id: a.id, on }, d => { find(d).find(x => x.id === a.id).on = on; })));

  function notify(d) {
    return [
      card(flip("notify", "on", "sysToasts", d.on, (d, v) => { d.on = v; }),
        ...under(d.on ? flip("notify", "sound", "sysToastSound", d.sound, (d, v) => { d.sound = v; }) : null,
        d.on ? flip("notify", "locked", "sysToastLock", d.locked, (d, v) => { d.locked = v; }) : null)),
      ...(d.on ? [head("sysToastApps", "sysToastAppsNote"), card(...(d.apps.length ? d.apps.map(a => appRow("notify", "app", a, d => d.apps)) : [plain("sysNobody", tr("sysNobody"))]))] : []),
    ];
  }

  function input(d) {
    return [
      head("sysMouse"),
      card(
        d.speed == null ? null : row("sysPointer", tr("sysPointer"), null, slide_("sysPointer", tr("sysPointer"), 1, 20, d.speed, v => follow("input", "speed", v), v => put("input", "speed", v, d => { d.speed = v; }))),
        d.acceleration == null ? null : flip("input", "acceleration", "sysAccel", d.acceleration, (d, v) => { d.acceleration = v; }, tr("sysAccelNote")),
        row("sysButton", tr("sysButton"), null, pick("sysButton", [["left", tr("sysLeft")], ["right", tr("sysRight")]], d.left ? "left" : "right", v => put("input", "left", v === "left", d => { d.left = v === "left"; }))),
        d.lines == null || d.lines > 100 ? null : row("sysLines", tr("sysLines"), null, pop(tr("sysLines"), [...new Set([1, 2, 3, 4, 5, 6, 8, 10, 15, d.lines])].sort((a, b) => a - b).map(n => [n, String(n)]), d.lines, v => put("input", "lines", +v, d => { d.lines = +v; }))),
        // Shorter is faster, so the slider runs the other way.
        row("sysDouble", tr("sysDouble"), null, slide_("sysDouble", tr("sysDouble"), 0, 14, Math.round((900 - Math.min(900, Math.max(200, d.double))) / 50), null, v => put("input", "double", 900 - v * 50, d => { d.double = 900 - v * 50; })))),
      head("sysKeyboard"),
      card(
        d.delay == null ? null : row("sysDelay", tr("sysDelay"), null, pop(tr("sysDelay"), [0, 1, 2, 3].map(n => [n, tr("sysDelay" + n)]), d.delay, v => put("input", "delay", +v, d => { d.delay = +v; }))),
        d.rate == null ? null : row("sysRate", tr("sysRate"), null, slide_("sysRate", tr("sysRate"), 0, 31, d.rate, null, v => put("input", "rate", v, d => { d.rate = v; })))),
      card(d.touchpad ? out("sysTouchpad", "ms-settings:devices-touchpad") : null, out("sysLanguage", "ms-settings:regionlanguage")),
    ];
  }

  const TIMES = [1, 2, 3, 5, 10, 15, 20, 25, 30, 45, 60, 120, 180, 240, 300, 0];
  const time_ = n => !n ? tr("sysNever") : n < 60 || n % 60 ? n + " min" : n / 60 + " h";
  function power(d) {
    const part = (way, title) => {
      const s = d[way];
      const list = now => [...new Set([...TIMES, now])].sort((a, b) => (a || 1e9) - (b || 1e9)).map(n => [n, time_(n)]);
      const after = (what, id) => s[what] == null ? null : row(id + (way === "dc" ? "Dc" : ""), tr(id), null, pop(tr(id), list(s[what]), s[what], v => put("power", `${what}_${way}`, +v, d => { d[way][what] = +v; })));
      return [d.dc ? head(title) : null, card(
        s.mode ? row("sysMode" + (way === "dc" ? "Dc" : ""), tr("sysMode"), tr("sysModeNote"), pick("sysMode", ["saver", "balanced", "fast"].map(m => [m, tr("sysMode_" + m)]), s.mode, v => put("power", "mode_" + way, v, d => { d[way].mode = v; }))) : null,
        after("screen", "sysScreenOff"), after("sleep", "sysSleep"))];
    };
    return [
      d.battery != null ? card(row("sysBattery", tr("sysBattery"), null, el("span", { class: "battery" + (d.plugged ? " charging" : d.battery <= 20 ? " low" : "") }, `${d.battery} %`, el("i", {}, el("b", { style: `width:${d.battery}%` }))))) : null,
      ...part("ac", "sysPlugged"),
      ...(d.dc ? part("dc", "sysOnBattery") : []),
    ];
  }

  function storage(d) {
    return [
      card(...d.drives.map(v => {
        const used = v.total ? (v.total - v.free) / v.total : 0;
        const c = svg(64, `<circle cx="32" cy="32" r="27"/><circle class="use" cx="32" cy="32" r="27" pathLength="100" stroke-dasharray="${used * 100} 100"/>`);
        c.setAttribute("class", "gauge" + (used > .95 ? " full" : used > .88 ? " nearly" : ""));
        return el("div", { class: "row drive", "data-id": "drive-" + v.letter }, el("span", { class: "gaugebox" }, c, el("b", {}, Math.round(used * 100) + " %")),
          el("div", { class: "l" }, el("strong", {}, v.name ? `${v.name} (${v.letter})` : `${tr("sysDrive")} ${v.letter}`), el("small", {}, `${size_(v.free)} ${tr("sysFree")} ${tr("sysOf")} ${size_(v.total)}`)));
      })),
      card(d.bin ? row("sysBin", tr("sysBin"), null, el("span", { class: "v" }, d.bin.items ? size_(d.bin.size) : tr("sysBinEmpty")), d.bin.items ? el("button", { class: "btn", onclick: () => call("empty_bin").catch(e => toast(String(e))) }, tr("sysEmpty")) : null) : null,
        out("sysClean", "ms-settings:storagerecommendations")),
    ];
  }

  function privacy(d) {
    const part = (k, title, on) => {
      const s = d[k];
      if (!s) return [];
      const seen = s.seen.slice(0, 8).map(a => a.name).join(", ");
      const using = s.seen.filter(a => a.using).map(a => a.name).join(", ");
      return [head(title), card(
        s.locked ? row(on, tr(on), tr("sysLocked"), toggle(tr(on), false, () => {}, true)) : flip("privacy", k + "_on", on, s.on, (d, v) => { d[k].on = v; }),
        ...under(s.on ? row("sysClassic-" + k, tr("sysClassic"), seen ? `${tr("sysClassicNote")} ${seen}.` : null, using ? el("span", { class: "v cut" }, `${tr("sysUsing")}: ${using}`) : null, toggle(tr("sysClassic"), s.classic, v => put("privacy", k + "_classic", v, d => { d[k].classic = v; }))) : null,
        ...(s.on ? s.apps.map(a => appRow("privacy", k + "_app", a, d => d[k].apps)) : [])))];
    };
    return [...part("camera", "sysCamera", "sysCameraOn"), ...part("mic", "sysMic", "sysMicOn"), card(out("sysPrivacyMore", "ms-settings:privacy"))];
  }

  function about_(d) {
    const h = Math.floor(d.up / 3600), days = Math.floor(h / 24);
    const up = days ? `${days} d ${h % 24} h` : h ? `${h} h` : `${Math.floor(d.up / 60)} min`;
    const facts = [["sysEdition", `${d.windows} ${d.version} (${d.build})`], ["sysCpu", d.cpu], ["sysGpu", d.gpus.join(", ")], ["sysMemory", size_(d.memory)]];
    const ICONS = {
      sysCpu: '<rect x="4" y="4" width="8" height="8" rx="1.8"/><path d="M6.4 1.8V4M9.6 1.8V4M6.4 12v2.2M9.6 12v2.2M1.8 6.4H4M1.8 9.6H4M12 6.4h2.2M12 9.6h2.2"/>',
      sysGpu: '<rect x="1.8" y="4" width="12.4" height="7.6" rx="1.8"/><circle cx="8" cy="7.8" r="1.9"/><path d="M4 14v-2.4"/>',
      sysMemory: '<path d="M2 5h12v5.4H2zM4.2 12.6v-2.2M6.7 12.6v-2.2M9.3 12.6v-2.2M11.8 12.6v-2.2M5 7.2v1M8 7.2v1M11 7.2v1"/>',
      sysUp: '<circle cx="8" cy="8" r="5.8"/><path d="M8 4.8V8l2.2 1.3"/>',
    };
    // Processors carry words that say nothing: "8-Core Processor", "(R)".
    const short = s => s.replace(/\((R|TM|C)\)/gi, "").replace(/\s+(\d+-Core Processor|CPU\s*@.*)$/i, "").replace(/\s+/g, " ").trim();
    return [
      card(el("div", { class: "pc", "data-id": "sysName" },
        el("span", { class: "monitor", "aria-hidden": "true" }, el("i")),
        el("div", { class: "l" }, el("strong", {}, d.name), el("span", {}, [d.maker, d.model].filter(Boolean).join(" ") || d.windows), el("small", {}, facts[0][1])),
        el("button", { class: "btn", onclick: async () => {
          try { await navigator.clipboard.writeText([d.name, ...facts.map(f => `${tr(f[0])}: ${f[1]}`)].join("\n")); toast(tr("copied")); } catch (e) { toast(String(e)); }
        } }, tr("sysCopy")),
        el("div", { class: "facts" }, ...[...facts.slice(1), ["sysUp", up]].map(([k, v]) => el("div", { class: "fact", "data-id": k }, svg(16, ICONS[k]), el("span", {}, el("small", {}, tr(k)), el("b", { title: v }, short(v)))))))),
      card(out("sysRename", "ms-settings:about")),
    ];
  }

  /** A page that shows what Windows says. */
  const live = (p, body) => () => {
    const id = "sys_" + p;
    if (Date.now() - (read[p] ?? 0) > (($("page").firstElementChild?.dataset.id !== id) ? 1500 : LIVE[p] * 1000) && !errors[p]) ask(p);
    if (!data[p]) return [loading(id, errors[p], () => { errors[p] = ""; read[p] = 0; ask(p); render(); })];
    return body(data[p]).filter(Boolean);
  };
  /** Pages that ask Windows are read by `live`; the others only lead elsewhere. */
  const add = (p, color, icon, finds, body, more) => { PAGES["sys_" + p] = { group: "windows", color, icon, finds, body: LIVE[p] ? live(p, body) : body, ...more }; };

  add("network", "#0a84ff", '<path d="M2.2 6.6a8.4 8.4 0 0 1 11.6 0M4.4 9a5.2 5.2 0 0 1 7.2 0"/><circle class="f" cx="8" cy="11.7" r="1.2"/>', ["sysWifi", "sysIp", "sysDns", "sysMac", "sysProxy"], network);
  add("bluetooth", "#0a6cff", '<path d="m4.6 5.2 6.4 5.4L8 13.4V2.6l3 2.8-6.4 5.4"/>', ["sysDevices", "sysPair"], bluetooth);
  add("display", "#32ade6", '<rect x="1.8" y="2.8" width="12.4" height="8.2" rx="1.8"/><path d="M8 11v2.2M5.6 13.4h4.8"/>', ["sysSize", "sysHz", "sysScale", "sysTurn", "sysHdr", "sysNight", "sysArrange"], display, { gap: true });
  add("sound", "#ff375f", '<path d="M2.4 6.4h2L7.4 4v8l-3-2.4h-2z"/><path d="M9.8 6.2a2.6 2.6 0 0 1 0 3.6M11.8 4.4a5.2 5.2 0 0 1 0 7.2"/>', ["sysOutDevice", "sysInDevice", "sysVolume", "sysInVolume", "sysMixer"], sound);
  add("look", "#af52de", '<rect x="2" y="3" width="12" height="10" rx="2.2"/><circle class="f" cx="5.4" cy="6.2" r="1.1"/><path d="m2.6 11.4 3.2-2.8 2.2 1.8 2.8-3 3 3"/>', ["sysWallpaper", "sysTheme", "sysGlass", "sysColors", "sysLock"], wallLook);
  add("notify", "#ff3b30", '<path d="M4.2 11V7.2a3.8 3.8 0 0 1 7.6 0V11l1 1H3.2zM6.8 13.6h2.4"/>', ["sysToasts", "sysToastSound", "sysToastLock", "sysToastApps"], notify);
  add("input", "#8e8e93", '<rect x="4.6" y="2" width="6.8" height="12" rx="3.4"/><path d="M8 4.6v2"/>', ["sysPointer", "sysAccel", "sysButton", "sysLines", "sysDouble", "sysDelay", "sysRate", "sysLanguage"], input, { gap: true });
  add("power", "#34c759", '<path d="M8.8 1.8 4 8.8h3.6l-.6 5.4 5-7.2H8.4z"/>', ["sysMode", "sysScreenOff", "sysSleep"], power);
  add("storage", "#8e8e93", '<rect x="2" y="4" width="12" height="8" rx="2.2"/><path d="M2.4 9h11.2M11.4 10.6h.1"/>', ["sysBin", "sysClean"], storage);
  add("apps", "#5e5ce6", '<rect x="2.6" y="2.6" width="4.4" height="4.4" rx="1.3"/><rect x="9" y="2.6" width="4.4" height="4.4" rx="1.3"/><rect x="2.6" y="9" width="4.4" height="4.4" rx="1.3"/><circle cx="11.2" cy="11.2" r="2.2"/>', ["sysUninstall", "sysDefaults", "sysFeatures"], () => [
    card(inside("sysUninstall", () => call("open_files", { place: "apps" }).catch(e => toast(String(e))), "sys_apps"), PAGES.optimize_startup ? link("optimize_startup") : null, PAGES.optimize_apps ? link("optimize_apps") : null),
    card(out("sysDefaults", "ms-settings:defaultapps"), out("sysFeatures", "ms-settings:optionalfeatures")),
  ], { gap: true });
  add("privacy", "#30b0c7", '<rect x="1.8" y="4.4" width="8.4" height="7.2" rx="1.9"/><path d="m10.2 7.4 3.8-2v5.2l-3.8-2z"/>', ["sysCameraOn", "sysMicOn", "sysClassic", "sysPrivacyMore"], privacy);
  add("more", "#48484a", '<circle class="f" cx="4" cy="8" r="1.2"/><circle class="f" cx="8" cy="8" r="1.2"/><circle class="f" cx="12" cy="8" r="1.2"/>', ["sysUpdate", "sysSecurity", "sysSignIn", "sysYou", "sysTime", "sysPrinters", "sysEase", "sysGame", "sysRecovery", "sysAll"], () => [
    card(out("sysUpdate", "ms-settings:windowsupdate"), out("sysSecurity", "windowsdefender:"), out("sysRecovery", "ms-settings:recovery")),
    card(out("sysYou", "ms-settings:yourinfo"), out("sysSignIn", "ms-settings:signinoptions")),
    card(out("sysTime", "ms-settings:dateandtime"), out("sysPrinters", "ms-settings:printers"), out("sysGame", "ms-settings:gaming-gamemode"), out("sysEase", "ms-settings:easeofaccess")),
    card(out("sysAll", "ms-settings:")),
  ], { gap: true });
  add("about", "#8e8e93", '<rect x="2.4" y="3" width="11.2" height="7.4" rx="1.6"/><path d="M1.6 12.8h12.8"/>', ["sysName", "sysEdition", "sysCpu", "sysGpu", "sysMemory", "sysUp"], about_);

  /** Which page of ours takes the place of one of Windows. */
  const FROM = { "": "network", about: "about", bluetooth: "bluetooth", connecteddevices: "bluetooth", network: "network", "network-status": "network", "network-wifi": "network", "network-ethernet": "network", display: "display", "display-advanced": "display", sound: "sound", personalization: "look", "personalization-background": "look", colors: "look", notifications: "notify", mousetouchpad: "input", powersleep: "power", batterysaver: "power", storagesense: "storage", appsfeatures: "apps", startupapps: "optimize_startup", "privacy-webcam": "privacy", "privacy-microphone": "privacy" };
  /** Opens a page asked for from outside: its own name, or an address of Windows' Settings. */
  function visit(to) {
    // Both sides have a page `look` and `about`; an address of Windows means Windows.
    if (to === "uninstall" && state) return askUninstall();
    const p = to?.startsWith("ms-settings:") ? ["sys_", ""].map(s => s + FROM[to.slice(12).toLowerCase()]).find(p => Object.hasOwn(PAGES, p)) : [to, "sys_" + to].find(p => Object.hasOwn(PAGES, p));
    if (p && state) go(p);
  }
  if (!calls) {
    __TAURI__.event.listen("visit", e => visit(e.payload));
    // The first page can only open once the settings are known.
    const first = async () => { while (!state) await new Promise(r => setTimeout(r, 30)); visit(await call("visit")); };
    first().catch(() => {});
  } else {
    const to = new URLSearchParams(location.search).get("page");
    if (to) setTimeout(() => visit(to), 50);
  }

  // An open page follows what changes elsewhere, such as the volume keys.
  setInterval(() => {
    if (document.hidden || !own(page)) return;
    const p = page.slice(4);
    if (keepUntil && p === "display") {
      const b = document.querySelector(".left");
      if (b) b.textContent = left();
      if (Date.now() > keepUntil + 400) { keepUntil = 0; read[p] = 0; }
    }
    if (!held() && !errors[p] && Object.keys(queue).length === 0 && Date.now() - (read[p] ?? 0) > LIVE[p] * 1000) ask(p);
  }, 500);
  backend.onChange(() => { if (own(page) && !held()) ask(page.slice(4)); });
  // Each page is read once ahead, one after another, so it has something to show at once.
  setTimeout(async () => { for (const p of Object.keys(LIVE)) if (!data[p]) await ask(p); }, 900);

  /** The page on sample data, in a plain browser. */
  function sample() {
    const has = new URLSearchParams(location.search);
    const m = [[2560, 1440, [165, 144, 120, 60]], [1920, 1080, [165, 120, 60]], [1600, 900, [60]], [1280, 720, [60]]];
    const w = {
      network: { now: { name: "Domov", wifi: true, adapter: "Intel(R) Wi-Fi 6E AX211 160MHz", ip: "192.168.1.24", gateway: "192.168.1.1", dns: ["1.1.1.1", "1.0.0.1"], mac: "00:00:5E:00:53:01", speed: 1201e6 }, wifi: true, networks: [{ name: "Domov", signal: 88, on: true, known: true }, { name: "Kancelária", signal: 61, on: false, known: true }, { name: "Kaviareň", signal: 34, on: false, known: false }] },
      bluetooth: { on: true, devices: [{ id: "a", name: "Slúchadlá", on: true }, { id: "b", name: "Klávesnica", on: false }] },
      display: { screens: [{ id: "1", main: true, name: "LG ULTRAGEAR", x: 0, y: 0, w: 2560, h: 1440, hz: 165, turn: 0, modes: m, scale: 125, scales: [100, 125, 150, 175, 200], hdr: false }, { id: "2", main: false, name: "DELL U2419H", x: 2560, y: 200, w: 1920, h: 1080, hz: 60, turn: 0, modes: [[1920, 1080, [60]], [1280, 720, [60]]], scale: 100, scales: [100, 125, 150], hdr: null }], tried: null, wait: 15 },
      sound: { out: { devices: [{ id: "a", name: "Slúchadlá (USB)" }, { id: "b", name: "Reproduktory (Realtek)" }], now: "a", volume: 42, mute: false }, in: { devices: [{ id: "c", name: "Mikrofón (USB)" }], now: "c", volume: 80, mute: false } },
      look: { apps_dark: true, system_dark: true, glass: true, fit: "fill" },
      wallpaper: null,
      notify: { on: true, sound: true, locked: false, apps: [{ id: "d", name: "Discord", on: true }, { id: "s", name: "Spotify", on: false }, { id: "w", name: "WhatsApp", on: true }] },
      input: { speed: 10, left: true, lines: 3, acceleration: true, double: 500, delay: 1, rate: 31, touchpad: false },
      power: { plugged: true, battery: has.has("laptop") ? 76 : null, ac: { screen: 15, sleep: 0, mode: "balanced" }, dc: has.has("laptop") ? { screen: 5, sleep: 10, mode: "saver" } : null },
      storage: { drives: [{ letter: "C:", name: "Windows", total: 1e12, free: 312e9, system: true, removable: false }, { letter: "D:", name: "Hry", total: 2e12, free: 96e9, system: false, removable: false }], bin: { size: 3.4e9, items: 128 } },
      privacy: { camera: { on: true, locked: false, classic: true, seen: [{ name: "Discord", using: false }, { name: "opera", using: false }], apps: [{ id: "k", name: "Kamera", on: true, using: false }] }, mic: { on: true, locked: false, classic: true, seen: [{ name: "Discord", using: true }], apps: [{ id: "x", name: "Xbox Game Bar", on: true, using: false }, { id: "n", name: "Nahrávanie zvuku", on: false, using: false }] } },
      about: { name: "SAMPLE-PC", windows: "Windows 11 Pro", version: "25H2", build: "26200.1000", maker: "ASUS", model: "ROG STRIX", cpu: "AMD Ryzen 7 7800X3D 8-Core Processor", memory: 32 * 1024 ** 3, gpus: ["NVIDIA GeForce RTX 4070"], up: 93000 },
    };
    const log = window.systemLog = [];
    let old;
    const put = (what, v) => {
      const [p, n] = what.split("."), [a, way] = n.split("_"), d = w[p];
      const s = d.screens?.find(s => s.id === v?.id);
      const trying = f => { old = structuredClone(d.screens); f(); d.tried = s.id; setTimeout(() => { if (d.tried) { d.screens = old; d.tried = null; } }, d.wait * 1000); };
      if (p === "display") {
        if (n === "keep") { if (!v && d.tried) d.screens = old; d.tried = null; }
        else if (n === "size") trying(() => { [s.w, s.h] = v.to; });
        else if (n === "turn") trying(() => { if ((s.turn + v.to) % 2) [s.w, s.h] = [s.h, s.w]; s.turn = v.to; });
        else if (n === "hz") trying(() => { s.hz = v.to; });
        else s[n] = v.to;
      } else if (n === "forget") d.devices = d.devices.filter(b => b.id !== v);
      else if (n === "join") { for (const o of d.networks) o.on = o.name === v; d.now.name = v; }
      else if (n === "app") d.apps.find(x => x.id === v.id).on = v.on;
      else if (way === "app") d[a].apps.find(x => x.id === v.id).on = v.on;
      else if (n === "dark") d.apps_dark = d.system_dark = v;
      else if (way && d[a] && typeof d[a] === "object") d[a][way] = v;
      else if (way && d[way]) d[way][a === "device" ? "now" : a] = v;
      else if (n !== "wallpaper") d[n] = v;
    };
    const nap = () => new Promise(r => setTimeout(r, 30));
    return {
      system_read: async a => { await nap(); if (has.get("fail") === a.page) throw "sample"; return structuredClone(w[a.page]); },
      system_set: async a => { await nap(); log.push([a.what, a.value]); if (has.has("refuse")) throw "sample"; put(a.what, a.value); },
      system_open: async a => { log.push(["open", a.link]); },
      open_files: async a => { log.push(["files", a.place]); },
      empty_bin: async () => { log.push(["bin"]); },
    };
  }

  document.head.append(el("style", {}, `
    #page h2:first-child { margin-top: 6px; }
    .cut { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    .row .l.cut { flex: 1 1 0; }
    .v.cut { max-width: 190px; }
    .v.sel { user-select: text; cursor: text; text-align: right; }
    .v.num { min-width: 42px; text-align: right; font-variant-numeric: tabular-nums; }
    .row select { max-width: 300px; }
    .row.big { gap: 12px; padding-block: 13px; }
    .row.big strong { display: block; font-size: 15px; font-weight: 640; user-select: text; }
    .row small { color: var(--dim); font-size: 12px; }
    .row.big > .ico { width: 44px; height: 44px; border-radius: 14px; }
    .row.big > .ico svg { width: 24px; height: 24px; }
    .dot { flex: none; width: 8px; height: 8px; margin: 0 2px; border-radius: 4px; background: var(--track); transition: background .3s; }
    .dot.on { background: #30d158; }
    .bars { flex: none; display: flex; align-items: flex-end; gap: 1.5px; height: 12px; }
    .bars i { width: 3px; border-radius: 1px; background: var(--track); }
    .bars i.on { background: var(--text); }
    .bars i:nth-child(1) { height: 4px; } .bars i:nth-child(2) { height: 6.5px; } .bars i:nth-child(3) { height: 9px; } .bars i:nth-child(4) { height: 12px; }
    .hero.screens { height: 144px; display: grid; place-items: center; }
    .screens > div { position: relative; z-index: 1; transition: width .4s, height .4s; }
    .screens button { position: absolute; padding: 2px; transition: left .4s, top .4s, width .4s, height .4s; }
    .screens button span { display: grid; place-items: center; height: 100%; border-radius: 7px; background: rgba(20,20,28,.42); color: #fff; font-size: 17px; font-weight: 640; box-shadow: inset 0 0 0 1px rgba(255,255,255,.35); backdrop-filter: blur(8px); transition: background .2s, box-shadow .2s; }
    .screens button[aria-pressed=true] span { background: var(--accent); color: var(--on); box-shadow: inset 0 0 0 1.5px rgba(255,255,255,.7); }
    .keep strong, .keep small { display: block; }
    .keep .left { font-weight: 600; font-variant-numeric: tabular-nums; }
    .hero.wall { height: 176px; background-size: cover; background-position: center; }
    .hero.wall.own::before { display: none; }
.drive { gap: 15px; padding: 13px 15px; }
    .drive strong { display: block; font-size: 14px; font-weight: 640; }
    .drive small { display: block; margin-top: 2px; }
    .gaugebox { flex: none; position: relative; width: 56px; height: 56px; display: grid; place-items: center; }
    .gauge { position: absolute; inset: 0; transform: rotate(-90deg); fill: none; stroke: var(--field); stroke-width: 7; }
    .gauge .use { stroke: var(--accent); stroke-linecap: round; transition: stroke-dasharray .5s; }
    .gauge.nearly .use { stroke: #ff9f0a; }
    .gauge.full .use { stroke: var(--red); }
    .gaugebox b { font-size: 12px; font-weight: 640; font-variant-numeric: tabular-nums; letter-spacing: -.02em; }
    .card:has(> .pc) { border-radius: 22px; }
    .pc { display: grid; grid-template-columns: auto 1fr auto; align-items: center; gap: 18px 20px; padding: 20px 20px 19px; }
    .pc strong { display: block; font-size: 22px; font-weight: 700; letter-spacing: -.02em; line-height: 1.25; overflow-wrap: anywhere; user-select: text; }
    .pc .l span, .pc small { display: block; color: var(--dim); }
    .pc small { font-size: 11.5px; }
    .monitor { position: relative; width: 104px; height: 66px; margin-bottom: 13px; border-radius: 9px; background: #101013; padding: 3px; box-shadow: 0 4px 14px rgba(0,0,0,.24), inset 0 0 0 .5px rgba(255,255,255,.3); }
    .monitor i { display: block; height: 100%; border-radius: 6px; background: radial-gradient(90% 120% at 20% 110%, color-mix(in srgb, var(--accent) 70%, #fff), transparent 60%), radial-gradient(80% 110% at 95% 0, #c86bff, transparent 60%), var(--accent); }
    .monitor::before { content: ""; position: absolute; left: 44px; top: 66px; width: 16px; height: 9px; background: linear-gradient(#8a8a90, #b6b6bc); }
    .monitor::after { content: ""; position: absolute; left: 32px; top: 74px; width: 40px; height: 3px; border-radius: 2px; background: #b6b6bc; }
    .facts { grid-column: 1 / -1; display: grid; grid-template-columns: 1fr 1fr; gap: 14px 20px; }
    .fact { display: flex; align-items: center; gap: 11px; min-width: 0; }
    .fact svg { flex: none; width: 20px; height: 20px; fill: none; stroke: var(--dim); stroke-width: 1.1; stroke-linecap: round; stroke-linejoin: round; }
    .fact > span { min-width: 0; }
    .fact b { display: block; font-weight: 580; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; user-select: text; }`));
  if (state) render();
}
