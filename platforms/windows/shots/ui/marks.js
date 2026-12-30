"use strict";
// What is drawn on a picture: plain data, its drawing and its places. Nothing here knows of the window.
// Places are pixels of the picture. A mark is { k, c, w } and, by its kind,
//   arrow, box, oval, blur: a, b (corners or ends)   pen, marker: p (points)   type: a, t   number: a, n

const COLOURS = { red: "#ff3b30", orange: "#ff9500", yellow: "#ffcc00", green: "#30d158", blue: "#0a84ff", black: "#1d1d1f", white: "#ffffff" };
const TWO = ["arrow", "box", "oval", "blur"];

/** Sizes for the thickness 0 to 2 on a screen with `k` pixels in a point. */
const size = {
  line: (w, k) => [2.5, 4, 7][w] * k,
  marker: (w, k) => [12, 20, 32][w] * k,
  type: (w, k) => [17, 25, 40][w] * k,
  number: (w, k) => [12, 16, 24][w] * k,
  cell: (w, k) => Math.round([14, 18, 28][w] * k),
};
const FONT = 'Inter, "Segoe UI", sans-serif';
const light = hex => { const [r, g, b] = [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16)); return r * .3 + g * .59 + b * .11 > 165; };
/** What is seen on a colour, and around letters of it. */
const against = c => light(COLOURS[c]) ? "#1d1d1f" : "#ffffff";

const meter = document.createElement("canvas").getContext("2d");
function measure(m, k) {
  const s = size.type(m.w, k), l = m.t.split("\n");
  meter.font = `700 ${s}px ${FONT}`;
  return { s, l, w: Math.max(...l.map(t => meter.measureText(t).width)), h: l.length * s * 1.25 };
}
/** Left, top, right, bottom of what is drawn. */
function bounds(m, k) {
  const of = (p, r) => [Math.min(...p.map(q => q[0])) - r, Math.min(...p.map(q => q[1])) - r, Math.max(...p.map(q => q[0])) + r, Math.max(...p.map(q => q[1])) + r];
  if (m.k === "type") { const q = measure(m, k); return [m.a[0], m.a[1], m.a[0] + q.w, m.a[1] + q.h]; }
  if (m.k === "number") return of([m.a], size.number(m.w, k));
  if (m.p) return of(m.p, (m.k === "marker" ? size.marker : size.line)(m.w, k) / 2);
  return of([m.a, m.b], m.k === "blur" ? 0 : size.line(m.w, k) / 2);
}
const away = (p, a, b) => {
  const [x, y] = [b[0] - a[0], b[1] - a[1]], n = x * x + y * y, t = n ? Math.max(0, Math.min(1, ((p[0] - a[0]) * x + (p[1] - a[1]) * y) / n)) : 0;
  return Math.hypot(p[0] - a[0] - t * x, p[1] - a[1] - t * y);
};
/** Whether a place is on a mark; frames are taken by their line, everything else also by its inside. */
function hits(m, p, k, near) {
  const [l, t, r, b] = bounds(m, k);
  if (p[0] < l - near || p[0] > r + near || p[1] < t - near || p[1] > b + near) return false;
  if (m.k === "arrow") return away(p, m.a, m.b) < size.line(m.w, k) * 1.5 + near;
  if (m.p) return m.p.some((q, i) => away(p, q, m.p[i + 1] ?? q) < (m.k === "marker" ? size.marker : size.line)(m.w, k) / 2 + near);
  if (m.k === "box") { const n = size.line(m.w, k) / 2 + near; return !(p[0] > l + 2 * n && p[0] < r - 2 * n && p[1] > t + 2 * n && p[1] < b - 2 * n); }
  if (m.k === "oval") { const [rx, ry] = [(r - l) / 2, (b - t) / 2], d = Math.hypot((p[0] - l - rx) / rx, (p[1] - t - ry) / ry); return Math.abs(d - 1) * Math.min(rx, ry) < size.line(m.w, k) + near; }
  return true;
}
const moved = (m, x, y) => { const go = p => [p[0] + x, p[1] + y]; return { ...m, ...(m.a && { a: go(m.a) }), ...(m.b && { b: go(m.b) }), ...(m.p && { p: m.p.map(go) }) }; };
/** Too small to have been meant. */
const nothing = (m, k) => TWO.includes(m.k) ? Math.hypot(m.b[0] - m.a[0], m.b[1] - m.a[1]) < 5 * k : m.k === "type" ? !m.t.trim() : false;
/** The other end with Shift held: squares, circles, and arrows in steps of 45 degrees. */
function straight(k, a, b) {
  const [x, y] = [b[0] - a[0], b[1] - a[1]];
  if (k === "arrow") { const t = Math.round(Math.atan2(y, x) / (Math.PI / 4)) * Math.PI / 4, n = Math.hypot(x, y); return [a[0] + Math.cos(t) * n, a[1] + Math.sin(t) * n]; }
  const n = Math.max(Math.abs(x), Math.abs(y));
  return [a[0] + (x < 0 ? -n : n), a[1] + (y < 0 ? -n : n)];
}

function path(g, p) {
  g.beginPath();
  g.moveTo(...p[0]);
  // Through the middles, bent by the points: a smooth line.
  for (let i = 1; i < p.length - 1; i++) g.quadraticCurveTo(...p[i], (p[i][0] + p[i + 1][0]) / 2, (p[i][1] + p[i + 1][1]) / 2);
  g.lineTo(...p.at(-1));
  if (p.length === 1) g.lineTo(p[0][0] + .01, p[0][1]);
}
/** Large squares of one colour, changed a little at random: what was there cannot be worked out from them. */
function mosaic(g, m, k) {
  const W = g.canvas.width, H = g.canvas.height, c = size.cell(m.w, k);
  const [l, t, r, b] = [Math.max(0, Math.round(Math.min(m.a[0], m.b[0]))), Math.max(0, Math.round(Math.min(m.a[1], m.b[1]))), Math.min(W, Math.round(Math.max(m.a[0], m.b[0]))), Math.min(H, Math.round(Math.max(m.a[1], m.b[1])))];
  const [w, h] = [r - l, b - t];
  if (w < 1 || h < 1) return;
  const [nx, ny] = [Math.max(1, Math.round(w / c)), Math.max(1, Math.round(h / c))];
  const s = document.createElement("canvas"), q = s.getContext("2d", { willReadFrequently: true });
  // Halved again and again, so that every pixel counts.
  let from = g.canvas, at = [l, t, w, h], [cw, ch] = [w, h];
  while (cw > nx * 2 || ch > ny * 2) {
    [cw, ch] = [Math.max(nx, Math.ceil(cw / 2)), Math.max(ny, Math.ceil(ch / 2))];
    const n = document.createElement("canvas");
    [n.width, n.height] = [cw, ch];
    n.getContext("2d").drawImage(from, ...at, 0, 0, cw, ch);
    [from, at] = [n, [0, 0, cw, ch]];
  }
  [s.width, s.height] = [nx, ny];
  q.drawImage(from, ...at, 0, 0, nx, ny);
  const d = q.getImageData(0, 0, nx, ny);
  let seed = (m.seed ?? 1) >>> 0;
  for (let i = 0; i < d.data.length; i += 4) {
    seed = Math.imul(seed ^ seed >>> 15, 0x2c1b3c6d) + 0x9e3779b9 >>> 0;
    const n = (seed >>> 24) / 255 * 26 - 13;
    for (let j = 0; j < 3; j++) d.data[i + j] += n;
  }
  q.putImageData(d, 0, 0);
  g.save();
  g.imageSmoothingEnabled = false;
  g.drawImage(s, l, t, w, h);
  g.restore();
}
/** `dark(points)` tells whether the picture is dark there. */
function mark(g, m, k, dark) {
  const c = COLOURS[m.c], w = size.line(m.w, k);
  g.save();
  g.lineJoin = g.lineCap = "round";
  g.strokeStyle = g.fillStyle = c;
  g.lineWidth = w;
  // Shapes lie a little above the picture, so they are seen on their own colour too.
  if (!["marker", "blur"].includes(m.k)) Object.assign(g, { shadowColor: "rgba(0,0,0,.35)", shadowBlur: 3 * k, shadowOffsetY: .8 * k });
  if (m.k === "blur") mosaic(g, m, k);
  else if (m.k === "box") { const [x, y] = [Math.min(m.a[0], m.b[0]), Math.min(m.a[1], m.b[1])], [bw, bh] = [Math.abs(m.b[0] - m.a[0]), Math.abs(m.b[1] - m.a[1])]; g.beginPath(); g.roundRect(x, y, bw, bh, Math.min(w * 1.5, bw / 2, bh / 2)); g.stroke(); }
  else if (m.k === "oval") { g.beginPath(); g.ellipse((m.a[0] + m.b[0]) / 2, (m.a[1] + m.b[1]) / 2, Math.abs(m.b[0] - m.a[0]) / 2, Math.abs(m.b[1] - m.a[1]) / 2, 0, 0, 7); g.stroke(); }
  else if (m.k === "arrow") {
    // One shape, narrow at its start, so its shadow is one too.
    const [x, y] = [m.b[0] - m.a[0], m.b[1] - m.a[1]], n = Math.hypot(x, y) || 1, head = Math.min(w * 4.6, n * .6), half = head * .56, thick = Math.min(w, half * .7);
    g.translate(...m.a);
    g.rotate(Math.atan2(y, x));
    g.lineWidth = Math.min(w * .5, 3 * k);
    g.beginPath();
    g.moveTo(0, -thick * .22);
    g.lineTo(n - head * .82, -thick * .55);
    g.lineTo(n - head, -half);
    g.lineTo(n, 0);
    g.lineTo(n - head, half);
    g.lineTo(n - head * .82, thick * .55);
    g.lineTo(0, thick * .22);
    g.closePath();
    g.fill();
    g.shadowColor = "transparent";
    g.stroke();
  } else if (m.k === "pen") { path(g, m.p); g.stroke(); }
  else if (m.k === "marker") {
    g.lineWidth = size.marker(m.w, k);
    // As ink on paper; on a dark picture it has to give light instead.
    const d = dark?.(m.p);
    g.globalCompositeOperation = d ? "screen" : "multiply";
    g.globalAlpha = d ? .42 : .6;
    path(g, m.p);
    g.stroke();
  } else if (m.k === "type") {
    const q = measure(m, k);
    g.font = `700 ${q.s}px ${FONT}`;
    g.textBaseline = "alphabetic";
    g.lineWidth = q.s * .17;
    g.strokeStyle = against(m.c);
    q.l.forEach((t, i) => g.strokeText(t, m.a[0], m.a[1] + q.s * (i * 1.25 + .98)));
    g.shadowColor = "transparent";
    q.l.forEach((t, i) => g.fillText(t, m.a[0], m.a[1] + q.s * (i * 1.25 + .98)));
  } else if (m.k === "number") {
    const r = size.number(m.w, k);
    g.beginPath();
    g.arc(...m.a, r, 0, 7);
    g.fill();
    g.shadowColor = "transparent";
    g.lineWidth = r * .13;
    g.strokeStyle = against(m.c);
    g.stroke();
    g.fillStyle = against(m.c);
    g.font = `700 ${r * (m.n > 9 ? .95 : 1.15)}px ${FONT}`;
    g.textAlign = "center";
    g.textBaseline = "alphabetic";
    const q = g.measureText(m.n);
    g.fillText(m.n, m.a[0], m.a[1] + (q.actualBoundingBoxAscent - q.actualBoundingBoxDescent) / 2);
  }
  g.restore();
}
/** A picture with everything on it. */
function paint(g, picture, marks, k, dark) {
  g.clearRect(0, 0, g.canvas.width, g.canvas.height);
  g.drawImage(picture, 0, 0);
  for (const m of marks) mark(g, m, k, dark);
}
/** Tells from a small copy of the picture whether it is dark at some places. */
function darkness(picture) {
  const n = 96, c = document.createElement("canvas"), [w, h] = [picture.width, picture.height];
  c.width = c.height = n;
  const g = c.getContext("2d", { willReadFrequently: true });
  g.fillStyle = "#fff"; g.fillRect(0, 0, n, n);
  g.drawImage(picture, 0, 0, n, n);
  const d = g.getImageData(0, 0, n, n).data;
  return p => {
    let s = 0;
    for (const [x, y] of p) { const i = (Math.max(0, Math.min(n - 1, y / h * n | 0)) * n + Math.max(0, Math.min(n - 1, x / w * n | 0))) * 4; s += d[i] * .3 + d[i + 1] * .59 + d[i + 2] * .11; }
    return s / p.length < 100;
  };
}
