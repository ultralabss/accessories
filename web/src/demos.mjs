// The small looping pictures of the ideas, drawn in HTML and moved by demos.css.
const mouse = `<svg class="mouse" viewBox="0 0 20 24"><path d="M3 2v17l4.4-4 2.9 6.6 3-1.3-2.9-6.4H17z" fill="#fff" stroke="#1a1430" stroke-width="1.6" stroke-linejoin="round"/></svg>`;
const win = (c = "", inner = "") => `<i class="win ${c}"><s></s>${inner}</i>`;
export const demo = (id, n) => {
  const L = (en, sk) => n ? sk : en;
  return {
    alt: `<kbd>Alt</kbd><i class="pill">${[0, 1, 2, 3].map(() => "<b></b>").join("")}</i>${mouse}`,
    later: `<i class="pill"><em></em><span class="clock">${["4:59", "4:58", "4:57", "9:56", "9:55", "9:54"].map(x => `<u>${x}</u>`).join("")}</span><b>+5 min</b></i>${mouse}`,
    corner: `${win("a")}${win("b")}${win("c")}${mouse}<em></em>`,
    iban: `<i class="field"><span class="short">iban</span></i><i class="long"><span>SK00 0000 0000 0000 0000 0000</span></i>`,
    hold: `<i class="doc"></i><i class="ask"><strong>${L("Invoice.pdf is open in", "Faktúra.pdf je otvorená v")}</strong><span>Reader</span><b>${L("Close it", "Zavrieť")}</b></i>${mouse}`,
    map: Array.from({ length: 9 }, (_, i) => `<b class="m${i}"></b>`).join(""),
    type: `${win("w", `<span class="typed">${L("and then the whole team", "a potom sa celý tím")}</span>`)}${win("pop")}`,
    back: `<i class="scr">${win("a")}${win("b")}${win("c")}</i>`,
  }[id];
};
