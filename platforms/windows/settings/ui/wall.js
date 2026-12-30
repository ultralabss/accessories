"use strict";
/** Glass without the help of Windows, as in the file manager: its wallpaper, blurred once and then only moved, stays in place while the window moves. */
const wall = (() => {
  const root = document.documentElement, box = $("wall").firstElementChild;
  let turn = 0, drawn, screen, own = false, asked = 0, leaving;
  function move([x, y]) {
    const [l, t, w, h] = screen, d = devicePixelRatio;
    box.style.width = w / d + "px";
    box.style.height = h / d + "px";
    box.style.transform = `translate(${(l - x) / d}px, ${(t - y) / d}px)`;
  }
  async function draw() {
    const me = ++turn;
    asked = Date.now();
    try {
      const w = await backend.call("wall"), key = JSON.stringify([w.path, w.colour, w.how, w.screen]);
      if (me !== turn) return;
      if (drawn !== key) {
        const img = w.path && await backend.call("wall_picture", { path: w.path }).then(b => createImageBitmap(new Blob([b]))).catch(() => null);
        if (me !== turn) return;
        const g = box.getContext("2d");
        box.height = Math.round(w.screen[3] * box.width / w.screen[2]);
        g.fillStyle = w.colour;
        g.fillRect(0, 0, box.width, box.height);
        if (img) {
          const x = box.width / img.width, y = box.height / img.height, z = w.how === "fit" ? Math.min(x, y) : Math.max(x, y);
          const [iw, ih] = w.how === "stretch" ? [box.width, box.height] : [img.width * z, img.height * z];
          g.filter = "blur(5px) saturate(1.6)";
          // A little over the edge, where the blur would mix in nothing.
          g.drawImage(img, (box.width - iw) / 2 - 8, (box.height - ih) / 2 - 8, iw + 16, ih + 16);
          g.filter = "none";
        }
        drawn = key;
      }
      screen = w.screen;
      move(w.at);
      root.setAttribute("data-wall", "");
      root.setAttribute("data-glass", "");
    } catch {
      if (me !== turn) return;
      root.removeAttribute("data-wall");
      root.removeAttribute("data-glass");
    }
  }
  return {
    /** `glass`: Windows blurs by itself. `on`: the user wants glass at all. */
    dress(glass, on) {
      const now = !glass && on;
      // Every redraw of the page comes here, so the wallpaper is asked for only now and then.
      if (now && (!own || Date.now() - asked > 3000)) draw();
      if (!now) { turn++; root.removeAttribute("data-wall"); }
      own = now;
      root.toggleAttribute("data-glass", glass || now && root.hasAttribute("data-wall"));
    },
    moved(at) {
      // A window that is put away lies at -32000.
      if (!root.hasAttribute("data-wall") || at[0] < -30000) return;
      move(at);
      // Perhaps onto another monitor
      clearTimeout(leaving);
      leaving = setTimeout(draw, 250);
    },
  };
})();
