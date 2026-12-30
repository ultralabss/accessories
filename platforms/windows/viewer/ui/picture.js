"use strict";
// How a picture or a video lies in the window: its size, place and turn, always moving there smoothly.

/** `el` gets its true size `w` by `h` and is only moved, so nothing is laid out again. */
function lay(el, w, h, told) {
  const view = $("view");
  const now = { z: 1, x: 0, y: 0, a: 0 }, to = { z: 1, x: 0, y: 0, a: 0 };
  let fitted = true, frame = 0, last = 0;
  Object.assign(el.style, { width: w + "px", height: h + "px", marginLeft: -w / 2 + "px", marginTop: -h / 2 + "px" });
  const across = () => to.a % 180 ? [h, w] : [w, h];
  /** One pixel of the picture on one of the monitor. */
  const real = () => 1 / devicePixelRatio;
  const least = () => { const [aw, ah] = across(); return Math.min(view.clientWidth / aw, view.clientHeight / ah, me.video ? Infinity : real()); };
  const most = () => Math.max(real() * 32, least() * 4);
  const paint = () => {
    el.style.transform = `translate(${now.x}px, ${now.y}px) rotate(${now.a}deg) scale(${now.z})`;
    // Seen from close up, pixels are pixels.
    el.toggleAttribute("data-near", now.z * devicePixelRatio > 5);
  };
  const hold = () => {
    const [aw, ah] = across(), room = (a, v) => Math.max(0, (a * to.z - v) / 2);
    const rx = room(aw, view.clientWidth), ry = room(ah, view.clientHeight);
    to.x = Math.max(-rx, Math.min(rx, to.x));
    to.y = Math.max(-ry, Math.min(ry, to.y));
  };
  function step(t) {
    const k = 1 - Math.exp(-Math.min(50, t - last || 16) / 62);
    last = t;
    now.z *= (to.z / now.z) ** k;
    let far = Math.abs(Math.log(to.z / now.z)) > 2e-4;
    for (const i of ["x", "y", "a"]) { now[i] += (to[i] - now[i]) * k; far ||= Math.abs(to[i] - now[i]) > .06; }
    if (!far) Object.assign(now, to);
    paint();
    frame = far ? requestAnimationFrame(step) : 0;
  }
  function go(at_once) {
    hold();
    told?.();
    // In a hidden window there are no frames.
    if (at_once || calm.matches || document.hidden) { cancelAnimationFrame(frame); frame = 0; Object.assign(now, to); paint(); }
    else if (!frame) { last = performance.now(); frame = requestAnimationFrame(step); }
  }
  const me = {
    video: el.tagName === "VIDEO",
    fit(at_once) { fitted = true; to.z = least(); to.x = to.y = 0; go(at_once); },
    /** Zooms so that what is under the point `x`, `y` of the window stays there. */
    zoom(z, x = view.clientWidth / 2, y = view.clientHeight / 2) {
      z = Math.max(Math.min(least(), real()), Math.min(most(), z));
      if (Math.abs(z / least() - 1) < .015) return me.fit();
      const px = x - view.clientWidth / 2, py = y - view.clientHeight / 2, k = z / to.z;
      to.x = px - (px - to.x) * k;
      to.y = py - (py - to.y) * k;
      to.z = z;
      fitted = false;
      go();
    },
    by(k, x, y) { me.zoom(to.z * k, x, y); },
    swap(x, y) { if (fitted && Math.abs(to.z / real() - 1) > .01) me.zoom(real(), x, y); else if (fitted) me.zoom(real() * 2, x, y); else me.fit(); },
    turn(d) { to.a += d; if (fitted) to.z = least(); go(); },
    pan(dx, dy) { to.x += dx; to.y += dy; go(true); },
    glide(dx, dy) { to.x += dx; to.y += dy; go(); },
    resized() { fitted ? me.fit(true) : go(true); },
    end() { cancelAnimationFrame(frame); },
    /** Larger than the window, so it can be pushed around. */
    get loose() { const [aw, ah] = across(); return aw * to.z > view.clientWidth + 1 || ah * to.z > view.clientHeight + 1; },
    get percent() { return Math.round(to.z * devicePixelRatio * 100); },
    get real() { return real(); }, get fitted() { return fitted; },
    /** Quarters turned to the right, 0 to 3. */
    get quarters() { return ((to.a / 90) % 4 + 4) % 4; },
    settle() { now.a = to.a = 0; },
  };
  return me;
}
