"use strict";
// The page of the screen saver with the words of the song. What draws it is in platforms/windows/saver.
{
  Object.assign(DEFAULTS, { saver: "0", saver_after: "3", saver_awake: "0" });
  Object.assign(TEXT, {
    saver: ["Šetrič obrazovky", "Screen saver"],
    saverIntro: ["Keď hrá hudba a nikto nie je pri počítači, obrazovku zaplní text piesne.", "When music plays and nobody is at the PC, the words of the song fill the screen."],
    saver_on: ["Text piesne cez celú obrazovku", "Words of the song on the whole screen"],
    saver_onNote: ["Funguje so Spotify, prehliadačom a každým prehrávačom, ktorý vidí Windows. Pri filme, hovore s videom a hre na celú obrazovku sa nespustí. Zavrieš ho klávesom alebo kliknutím. Heslo nepýta, na to je zamknutie Windowsu cez Win+L.", "Works with Spotify, browsers and every player Windows sees. It does not start during a film, a video call or a full-screen game. A key or a click closes it. It asks for no password; for that lock Windows with Win+L."],
    saver_after: ["Spustiť po", "Start after"],
    saver_awake: ["Nechať obrazovku svietiť", "Keep the screen on"],
    saver_awakeNote: ["Kým šetrič beží a počítač je v zásuvke, Windows obrazovku nevypne, a teda ani sám nezamkne počítač.", "While it runs and the PC is plugged in, Windows does not turn the screen off, so it does not lock the PC by itself either."],
    saver_try: ["Vyskúšať", "Try it"],
    saver_tryNote: ["Ak nič nehrá, ukáže sa naša ukážka.", "If nothing plays, it shows a sample of ours."],
    saver_show: ["Spustiť", "Start"],
    lv_verse: ["ZOSTAŇ SO MNOU|AŽ|DO RÁNA", "STAY WITH|ME|TILL DAWN"],
  });
  const after = () => ["1", "2", "3", "5", "10", "15", "30"].map(n => [n, `${n} min`]);

  PAGES.saver = {
    color: "#af52de",
    icon: '<rect x="1.8" y="2.6" width="12.4" height="8.8" rx="2"/><path d="M5.6 13.8h4.8M5 5.6h6M5 8.2h3.6"/>',
    finds: ["saver_on", "saver_after", "saver_awake", "saver_try", "lyrics"],
    intro: true,
    body: () => [
      card(row("saver_on", tr("saver_on"), tr("saver_onNote"), toggle(tr("saver_on"), val("saver") === "1", async on => {
        await set("saver", on ? "1" : "0");
        // Off ends it by itself.
        if (on && val("saver") === "1") await change("open_saver", { now: false });
      })),
      ...(val("saver") === "1" ? under(row("saver_after", tr("saver_after"), null, menu("saver_after", tr("saver_after"), after())), flag("saver_awake", "saver_awake", "saver_awakeNote"), flag("lyrics", "lyrics", "lyricsNote")) : [])),
      card(row("saver_try", tr("saver_try"), tr("saver_tryNote"), el("button", { class: "btn", onclick: () => change("open_saver", { now: true }) }, tr("saver_show")))),
    ],
  };
}
