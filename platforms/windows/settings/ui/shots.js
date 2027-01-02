"use strict";
// The page of the screenshots. What takes and marks them up is in platforms/windows/shots, the shortcuts in helpers.
// Loaded after app.js; it adds itself to PAGES, TEXT and DEFAULTS.
{
  Object.assign(DEFAULTS, { shot: "1", shot_win: "1", shot_hotkey: "Win+Shift+A", shot_print: "0", shot_save: "1", shot_after: "island", video_sound: "1", video_mic: "0", video_fps: "60" });
  Object.assign(TEXT, {
    shots: ["Snímky obrazovky", "Screenshots"],
    shotsIntro: ["Odfoť alebo nahraj obrazovku, dokresli šípku a skopíruj z nej text.", "Capture or record the screen, draw an arrow and copy its text."],
    shot_on: ["Používať naše snímky", "Use our screenshots"],
    shot_onNote: ["Platí pre skratky aj pre dlaždicu v ovládacom centre.", "Applies to the shortcuts and to the tile in the control center."],
    shot_win: ["Win + Shift + S otvorí naše snímky", "Win + Shift + S opens our screenshots"],
    shot_winNote: ["Na celej obrazovke a kým beží Valorant alebo League of Legends, ostáva táto skratka Windowsu. Po vypnutí sa mu hneď vráti.", "Over a full-screen app and while Valorant or League of Legends runs, this shortcut stays with Windows. It gets it back at once when you turn this off."],
    shot_hotkey: ["Ďalšia skratka", "Another shortcut"],
    shot_hotkeyNote: ["Klikni na skratku a stlač novú, Esc zruší zmenu. Pri výbere prepneš medzi oblasťou, oknom, celou obrazovkou a textom.", "Click the shortcut and press a new one, Esc cancels. While choosing you can switch between an area, a window, the whole screen and text."],
    shot_print: ["Aj kláves Print Screen", "Print Screen too"],
    shot_printNote: ["Kým je to zapnuté, Print Screen neotvorí nástroj Windowsu. Po vypnutí sa vráti.", "While this is on, Print Screen does not open the tool of Windows. It comes back when you turn this off."],
    shot_after: ["Hotová snímka", "Finished screenshot"],
    shot_afterNote: ["Do schránky ide vždy. Z islandu ju potiahneš do inej appky, upravíš, pripneš alebo pošleš.", "It always goes to the clipboard. From the island you can drag it into another app, edit it, pin it or send it."],
    shot_island: ["V islande", "In the island"],
    shot_editor: ["Otvoriť úpravy", "Open the editor"],
    shot_quiet: ["Neukazovať", "Do not show"],
    shot_save: ["Ukladať do Obrázkov", "Save to Pictures"],
    shot_saveNote: ["Do priečinka Snímky obrazovky. Keď je to vypnuté, snímka ostane len v schránke a po dni sa zmaže.", "Into the Screenshots folder. When off, a screenshot stays only on the clipboard and is deleted after a day."],
    shot_read: ["Čítať slovenské znaky", "Read Slovak letters"],
    shot_readNote: ["Text zo snímky číta Windows priamo v tomto počítači. Slovenčinu treba raz stiahnuť od Microsoftu a Windows si vypýta povolenie.", "Windows reads the text on this computer. Slovak has to be downloaded once from Microsoft, and Windows asks for permission."],
    shot_add: ["Pridať", "Add"],
    shot_adding: ["Pridáva sa…", "Adding…"],
    shot_added: ["Windows už číta aj slovenské znaky", "Windows now reads Slovak letters"],
    shot_try: ["Vyskúšať", "Try it"],
    shot_tryNote: ["Obrazovka stmavne a vyberieš, čo chceš odfotiť. Esc to zruší.", "The screen dims and you choose what to capture. Esc cancels."],
    shot_go: ["Odfotiť", "Capture"],
    video_sound: ["Video so zvukom počítača", "Video with the sound of the computer"],
    video_soundNote: ["Pod islandom si pri výbere prepneš na video. Island potom ukazuje čas, pauzu a stop. Video sa uloží do Videí a ide aj do schránky.", "While choosing, switch to a video under the island. The island then shows the time, pause and stop. The video is saved to Videos and goes to the clipboard too."],
    video_mic: ["Video s mikrofónom", "Video with the microphone"],
    video_micNote: ["Zvuk aj mikrofón prepneš tiež priamo pri výbere, appka si to zapamätá.", "You can also switch sound and microphone while choosing, and the app remembers it."],
    video_fps: ["Plynulosť videa", "Smoothness of the video"],
    video_fpsNote: ["60 snímok za sekundu je plynulejších, 30 robí menší súbor.", "60 frames a second are smoother, 30 make a smaller file."],
  });

  /** Whether Windows reads Slovak letters; unknown until it answers. */
  let reads = null, adding = false;
  const ask = () => backend.call("shot_slovak").then(r => {
    if (r === reads) return;
    reads = r;
    if (page === "shots") render();
  }, () => {});
  async function add() {
    adding = true;
    render();
    try {
      if (await backend.call("shot_add_slovak")) toast(tr("shot_added"));
      reads = await backend.call("shot_slovak");
    } catch (e) {
      toast(String(e));
    }
    adding = false;
    render();
  }

  PAGES.shots = {
    color: "#ff375f",
    icon: '<path d="M2.6 5.6V4.2c0-.9.7-1.6 1.6-1.6h1.4M10.4 2.6h1.4c.9 0 1.6.7 1.6 1.6v1.4M13.4 10.4v1.4c0 .9-.7 1.6-1.6 1.6h-1.4M5.6 13.4H4.2c-.9 0-1.6-.7-1.6-1.6v-1.4"/><circle cx="8" cy="8" r="2.2"/>',
    finds: ["shot_on", "shot_win", "shot_hotkey", "shot_print", "shot_after", "shot_save", "video_sound", "video_mic", "video_fps", "shot_read"],
    intro: true,
    body: () => {
      if (val("shot") !== "1") return [card(flag("shot", "shot_on", "shot_onNote"))];
      if (reads === null) ask();
      return [
        card(flag("shot", "shot_on", "shot_onNote"), ...under(row("shot_try", tr("shot_try"), tr("shot_tryNote"), el("button", { class: "btn", onclick: () => change("shot_take") }, tr("shot_go"))))),
        card(flag("shot_win", "shot_win", "shot_winNote"), hotkeyRow("shot_hotkey", "shot_hotkey", "shot_hotkeyNote"), flag("shot_print", "shot_print", "shot_printNote")),
        card(
          row("shot_after", tr("shot_after"), tr("shot_afterNote"), segments("shot_after", tr("shot_after"), [["island", tr("shot_island")], ["editor", tr("shot_editor")], ["none", tr("shot_quiet")]])),
          flag("shot_save", "shot_save", "shot_saveNote"),
        ),
        card(
          flag("video_sound", "video_sound", "video_soundNote"),
          flag("video_mic", "video_mic", "video_micNote"),
          row("video_fps", tr("video_fps"), tr("video_fpsNote"), segments("video_fps", tr("video_fps"), [["60", "60"], ["30", "30"]])),
        ),
        reads === false ? card(row("shot_read", tr("shot_read"), tr("shot_readNote"), el("button", { class: "btn", disabled: adding, onclick: add }, tr(adding ? "shot_adding" : "shot_add")))) : null,
      ].filter(Boolean);
    },
  };
}
