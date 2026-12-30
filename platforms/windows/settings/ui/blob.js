"use strict";
/* The blob avatar of a person without a picture, the same as in Ultima: one seed gives one colour, shape and eyes everywhere.
   Ported from ultralabss/ultima, apps/desktop/src/ui/blob. The numbers must stay the same there and here; tests/blob.js holds them.

     el("ultra-blob", { class: "avatar", seed: blobSeed(state.account?.id), size: 34 })

   `state` is optional: idle, thinking (looks up, moves faster), waiting (amber ring), error (red ring), offline (grey, asleep).
   The class `avatar` only gives it the place of the picture: its grey circle is left out.
   All it draws is in its shadow, so `morph` only passes on the attributes and the blob goes on moving.
   Unlike in Ultima the free space for the ring is cut off, so that the blob fills its size; a ring reaches over it. */

/** The id of the account, or a value of this computer that is made once and kept. */
function blobSeed(account) {
  if (account) return String(account);
  let kept = localStorage.getItem("blob");
  if (!kept) localStorage.setItem("blob", kept = crypto.randomUUID());
  return kept;
}

{
  const HUES = [160, 182, 202, 222, 246, 268, 288, 312, 334, 20, 88, 128], R = 34, HALF = 39, BLINK = 0.16;
  const RINGS = { waiting: "#e0a545", error: "#ef6a5f" };
  const MOTION = {
    idle: { wobble: 0.035, freq: 1, breath: 0.025, scale: 1, eyeOpen: 1, eyeScale: 1, ring: 0 },
    thinking: { wobble: 0.08, freq: 2.3, breath: 0.01, scale: 1, eyeOpen: 0.8, eyeScale: 0.95, ring: 0 },
    waiting: { wobble: 0.03, freq: 0.9, breath: 0.025, scale: 1, eyeOpen: 1, eyeScale: 1, ring: 1 },
    error: { wobble: 0.02, freq: 0.7, breath: 0.01, scale: 0.97, eyeOpen: 0.45, eyeScale: 0.9, ring: 1 },
    offline: { wobble: 0, freq: 0, breath: 0, scale: 0.94, eyeOpen: 0.08, eyeScale: 0.9, ring: 0 },
  };

  /** FNV-1a, 32 bit. */
  function hash(id) {
    let h = 0x811c9dc5;
    for (let i = 0; i < id.length; i++) h = Math.imul(h ^ id.charCodeAt(i), 0x01000193);
    return h >>> 0;
  }
  /** mulberry32: numbers from 0 to 1. */
  const rng = a => () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = Math.imul(a ^ (a >>> 15), a | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  /** The order of the random numbers is a part of the look. */
  function genome(id) {
    const seed = hash(id || "agent"), r = rng(seed), between = (lo, hi) => lo + (hi - lo) * r();
    const hue = (HUES[Math.floor(r() * HUES.length)] + between(-6, 6) + 360) % 360;
    const points = Array.from({ length: 5 + Math.floor(r() * 3) }, () => ({ radius: between(0.87, 1), angle: between(-0.18, 0.18), phase: between(0, Math.PI * 2), speed: between(0.65, 1.35) }));
    return { seed, hue, points, sat: between(0.26, 0.38), light: between(0.58, 0.66), breathPhase: between(0, Math.PI * 2), eyeGap: between(0.3, 0.38), eyeY: between(-0.12, -0.02), eyeSize: between(0.12, 0.15) };
  }
  function colors(g, state) {
    const hsl = (h, s, l) => `hsl(${Math.round(h)} ${Math.round(s * 100)}% ${Math.round(l * 100)}%)`;
    const sat = state === "offline" ? 0.06 : state === "error" ? g.sat * 0.4 : g.sat, light = state === "offline" ? 0.44 : g.light;
    return [hsl(g.hue - 8, sat * 0.9, light + 0.16), hsl(g.hue, sat, light), hsl(g.hue + 10, sat * 1.05, light - 0.2)];
  }
  /** The outline: a smooth closed curve through the points. */
  function outline(g, m, phase, t) {
    const f = n => (Math.round(n * 100) / 100).toString(), n = g.points.length;
    const body = R * m.scale * (1 + m.breath * Math.sin(t * 1.4 + g.breathPhase));
    const at = g.points.map((p, i) => {
      const w = phase * p.speed, a = (i / n) * Math.PI * 2 + p.angle - Math.PI / 2;
      const r = body * p.radius * (1 + m.wobble * (0.65 * Math.sin(w * 1.9 + p.phase) + 0.35 * Math.sin(w * 3.3 + p.phase * 1.7)));
      return [Math.cos(a) * r, Math.sin(a) * r];
    });
    let d = `M${f(at[0][0])} ${f(at[0][1])}`;
    for (let i = 0; i < n; i++) {
      const [x0, y0] = at[(i - 1 + n) % n], [x1, y1] = at[i], [x2, y2] = at[(i + 1) % n], [x3, y3] = at[(i + 2) % n];
      d += `C${f(x1 + (x2 - x0) / 6)} ${f(y1 + (y2 - y0) / 6)} ${f(x2 - (x3 - x1) / 6)} ${f(y2 - (y3 - y1) / 6)} ${f(x2)} ${f(y2)}`;
    }
    return d + "Z";
  }
  /** Small ones have bigger eyes, fewer details and fewer frames. */
  const detail = size => size < 24 ? { fps: 20, eyes: 1.45 } : size < 56 ? { fps: 30, eyes: 1.2, pupils: true } : { fps: 60, eyes: 1, pupils: true, shine: true };

  // One loop for all of them. It runs only while a blob is in sight, the window is in use and motion is allowed.
  const calm = matchMedia("(prefers-reduced-motion: reduce)"), moving = new Set(), pointer = { x: 0, y: 0, at: -Infinity };
  let frame = 0, count = 0;
  const pace = () => {
    const run = moving.size && document.hasFocus() && !calm.matches;
    if (run && !frame) frame = requestAnimationFrame(tick);
    else if (!run && frame) frame = cancelAnimationFrame(frame) ?? 0;
  };
  function tick(now) {
    frame = requestAnimationFrame(tick);
    for (const b of moving) b.step(now);
  }
  addEventListener("focus", pace);
  addEventListener("blur", pace);
  calm.addEventListener("change", () => {
    pace();
    if (calm.matches) for (const b of moving) b.draw();
  });
  addEventListener("pointermove", e => Object.assign(pointer, { x: e.clientX, y: e.clientY, at: performance.now() }), { passive: true });

  customElements.define("ultra-blob", class extends HTMLElement {
    static observedAttributes = ["seed", "size", "state"];

    connectedCallback() {
      this.ariaHidden = "true";
      // Moved to another place in the page, it goes on as it was.
      if (this.drawn !== this.key()) this.draw();
      this.last = 0;
      this.sight = new IntersectionObserver(all => {
        moving[all.at(-1).isIntersecting && this.state !== "offline" ? "add" : "delete"](this);
        pace();
      });
      this.sight.observe(this);
    }
    disconnectedCallback() {
      this.sight.disconnect();
      moving.delete(this);
      pace();
    }
    attributeChangedCallback(name, was, is) {
      if (!this.isConnected || was === is || !this.sight) return;
      const from = this.state;
      this.state = this.wanted();
      // Between two states that move it changes smoothly.
      if (name === "state" && frame && moving.has(this) && this.state !== "offline" && from !== "offline") this.colour();
      else this.draw();
      // Asks again whether it is in sight: `offline` stands still.
      this.sight.unobserve(this);
      this.sight.observe(this);
    }

    wanted() {
      const s = this.getAttribute("state");
      return s in MOTION ? s : "idle";
    }
    key() {
      return ["seed", "size", "state"].map(n => this.getAttribute(n)).join("\n");
    }
    colour() {
      this.drawn = this.key();
      colors(this.g, this.state).forEach((c, i) => this.stops[i].setAttribute("stop-color", c));
      if (RINGS[this.state]) this.ring.setAttribute("stroke", RINGS[this.state]);
    }

    /** The whole blob, standing still. */
    draw() {
      const size = +this.getAttribute("size") || 34, g = this.g = genome(this.getAttribute("seed") ?? "");
      this.state = this.wanted();
      this.look = detail(size * 50 / HALF);
      this.m = { ...MOTION[this.state] };
      this.rand = rng((g.seed ^ (++count * 0x9e3779b1)) >>> 0);
      Object.assign(this, { phase: 0, gx: this.state === "thinking" ? 0.3 : 0, gy: this.state === "thinking" ? -0.6 : 0, last: 0, blinkAt: -1, again: false, nextBlink: performance.now() / 1000 + 1 + this.rand() * 3, wander: { x: 0, y: 0, until: 0 }, rectAt: -Infinity });
      const eye = '<g><ellipse fill="#f6f4fb"/><circle fill="#141a21"/></g>';
      const root = this.shadowRoot ?? this.attachShadow({ mode: "open" });
      root.innerHTML = `<style>:host { display: block; flex: none; width: ${size}px; height: ${size}px; background: none !important; border-radius: 0 !important; overflow: visible !important; } svg { display: block; width: 100%; height: 100%; overflow: visible; }</style>
        <svg viewBox="${-HALF} ${-HALF} ${2 * HALF} ${2 * HALF}"><defs><radialGradient id="skin" cx="38%" cy="30%" r="78%"><stop offset="0"/><stop offset=".55"/><stop offset="1"/></radialGradient></defs>
        <path class="ring" fill="none" stroke-width="${size < 32 ? 6 : 3.5}" stroke-opacity=".8" stroke-linejoin="round" transform="scale(1.13)"/>
        <path class="body" fill="url(#skin)" opacity="${this.state === "offline" ? 0.75 : 1}"/>
        ${this.look.shine ? '<ellipse cx="-11" cy="-17" rx="9" ry="5.5" fill="#fff" opacity=".16" transform="rotate(-24 -11 -17)"/>' : ""}${eye}${eye}</svg>`;
      this.body = root.querySelector(".body");
      this.ring = root.querySelector(".ring");
      this.stops = [...root.querySelectorAll("stop")];
      this.eyes = [...root.querySelectorAll("g")].map(e => [...e.children]);
      this.colour();
      this.paint(0, 1, 0.85);
    }

    paint(t, open, pulse) {
      const { g, m } = this, d = outline(g, m, this.phase, t);
      this.body.setAttribute("d", d);
      this.ring.setAttribute("d", d);
      this.ring.setAttribute("opacity", (m.ring * pulse).toFixed(2));
      const rx = g.eyeSize * R * m.eyeScale * this.look.eyes, ry = Math.max(0.35, rx * 1.25 * m.eyeOpen * open), pr = rx * 0.56;
      const y = g.eyeY * R + this.gy * R * 0.05;
      const set = (e, o) => { for (const k in o) e.setAttribute(k, o[k].toFixed(2)); };
      this.eyes.forEach(([white, pupil], i) => {
        const x = (i ? 1 : -1) * g.eyeGap * R + this.gx * R * 0.07;
        set(white, { cx: x, cy: y, rx, ry });
        set(pupil, { cx: x + this.gx * rx * 0.42, cy: y + this.gy * rx * 0.42 * m.eyeOpen * open, r: Math.min(pr, ry * 0.8), opacity: this.look.pupils && ry > pr * 0.9 ? 1 : 0 });
      });
    }

    step(now) {
      if (this.last && now - this.last < 1000 / this.look.fps - 2) return;
      const t = now / 1000, dt = this.last ? Math.min(0.1, (now - this.last) / 1000) : 1 / 60;
      this.last = now;
      const near = 1 - Math.exp(-dt / 0.14);
      for (const n in this.m) this.m[n] += (MOTION[this.state][n] - this.m[n]) * near;
      this.phase += dt * this.m.freq;
      const [x, y] = this.gaze(t, now), k = 1 - Math.exp(-dt / 0.09);
      this.gx += (x - this.gx) * k;
      this.gy += (y - this.gy) * k;
      this.paint(t, this.blink(t), this.state === "waiting" ? 0.55 + 0.45 * Math.sin(t * 3.2) : 0.85);
    }
    /** Follows the mouse for a while after it moved, otherwise looks around now and then. */
    gaze(t, now) {
      if (this.state === "thinking") return [0.45 * Math.sin(t * 0.7), -0.7];
      if (now - pointer.at < 4000) {
        if (now - this.rectAt > 300) {
          this.rect = this.getBoundingClientRect();
          this.rectAt = now;
        }
        const r = this.rect, dx = pointer.x - (r.left + r.width / 2), dy = pointer.y - (r.top + r.height / 2);
        const far = Math.max(Math.max(160, r.width * 3), Math.hypot(dx, dy));
        return [dx / far, dy / far];
      }
      if (t > this.wander.until) {
        const look = this.rand() < 0.45;
        this.wander = { x: look ? this.rand() * 1.4 - 0.7 : 0, y: look ? this.rand() * 0.8 - 0.4 : 0, until: t + 1.2 + this.rand() * 2.8 };
      }
      return [this.wander.x, this.wander.y];
    }
    /** How open the eyes are. */
    blink(t) {
      if (this.blinkAt < 0 && t >= this.nextBlink) this.blinkAt = t;
      if (this.blinkAt < 0) return 1;
      const u = (t - this.blinkAt) / BLINK;
      if (u < 1) return 1 - Math.sin(Math.PI * u);
      this.blinkAt = -1;
      this.again = !this.again && this.rand() < 0.18;
      this.nextBlink = t + (this.again ? 0.12 : (this.state === "thinking" ? 4.5 : 2.2) + this.rand() * 3.5);
      return 1;
    }
  });
}
