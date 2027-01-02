// The desk. Its light is baked (see ../scene/README.md): one picture for each source, so the monitor, the strip behind it and
// the room can change colour and strength on their own without a single real light.
import { BufferAttribute, CanvasTexture, Color, LinearFilter, LinearSRGBColorSpace, Mesh, NoColorSpace, PerspectiveCamera, PlaneGeometry, Scene, ShaderMaterial, Texture, TextureLoader, Vector3, VideoTexture, WebGLRenderer, AdditiveBlending } from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { MeshoptDecoder } from "three/addons/libs/meshopt_decoder.module.js";
import { shots } from "./shots.mjs";

const SCALE = { big: [.1138, 1.1151, .4285], small: [.22, 1.4774, .318] };
const lerp = (a, b, k) => a + (b - a) * k, clamp = (x, a = 0, b = 1) => Math.min(b, Math.max(a, x)), smooth = k => k * k * (3 - 2 * k);

const TONE = `
  float noise(vec2 p) { return fract(52.9829189 * fract(dot(p, vec2(.06711056, .00583715)))); }
  vec3 show(vec3 c) {
    c = 1. - exp(-c * 1.35);
    c = mix(c * 12.92, 1.055 * pow(max(c, 0.), vec3(1. / 2.4)) - .055, step(.0031308, c));
    return c + (noise(gl_FragCoord.xy) - .5) / 128.;
  }`;
const ROOM = {
  vertexShader: `attribute vec3 tint; varying vec2 vUv; varying vec3 vCol; void main() { vUv = uv; vCol = tint; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.); }`,
  fragmentShader: `uniform sampler2D map; uniform vec3 top, scr, led, amb; varying vec2 vUv; varying vec3 vCol; ${TONE}
    float light(float n) { vec2 p = vec2((clamp(vUv.x, .0015, .9985) + n) / 3., vUv.y); float v = texture2D(map, p).r; return v * v; }
    void main() { gl_FragColor = vec4(show(vCol * (light(0.) * top.x * scr + light(1.) * top.y * led + light(2.) * top.z * amb)), 1.); }`,
};
const SCREEN = {
  vertexShader: `varying vec2 vUv; varying vec3 vEye; void main() { vUv = uv; vec4 p = modelViewMatrix * vec4(position, 1.); vEye = p.xyz; gl_Position = projectionMatrix * p; }`,
  fragmentShader: `uniform sampler2D a, b; uniform float k, on, bright; varying vec2 vUv; varying vec3 vEye; ${TONE}
    void main() {
      vec2 p = abs(vUv - .5) * vec2(.6, .3375), c = vec2(.3, .16875) - .004;
      if (length(max(p - c, 0.)) > .004) discard;
      // One picture wipes over the other along a soft slant.
      float w = smoothstep(0., .22, k * 1.5 - (vUv.x * .8 + (1. - vUv.y) * .2) * 1.22 - .03);
      vec3 col = mix(texture2D(a, vUv).rgb, texture2D(b, vUv).rgb, clamp(w, 0., 1.));
      col *= mix(1., bright, .5);
      // It wakes from the middle.
      col *= smoothstep(0., .35, on * 1.5 - abs(vUv.y - .5) * 2.);
      gl_FragColor = vec4(col + (noise(gl_FragCoord.xy) - .5) / 255., 1.);
    }`,
};

/** One clip or picture on the monitor, loaded when it is near. */
class Film {
  constructor(shot, small) { this.shot = shot; this.small = small; this.ready = false; }
  load() {
    if (this.tex) return;
    const s = this.shot;
    const still = new Image();
    still.decoding = "async";
    still.src = `/media/${s.still ?? s.clip}.webp`;
    this.tex = new Texture(still);
    this.tex.colorSpace = NoColorSpace; this.tex.generateMipmaps = false; this.tex.minFilter = LinearFilter;
    still.onload = () => { this.tex.needsUpdate = true; this.ready = true; };
    this.pic = still;
    if (s.still) return;
    const v = this.video = document.createElement("video");
    Object.assign(v, { muted: true, loop: true, playsInline: true, preload: "auto", src: `/media/${s.clip}${this.small ? "-s" : ""}.mp4` });
    v.setAttribute("playsinline", ""); v.setAttribute("muted", "");
  }
  play(on) {
    const v = this.video;
    if (!v) return;
    if (!on) { if (!v.paused) v.pause(); return; }
    if (v.paused) v.play().catch(() => {});
    // The video takes the place of the picture with its first frame.
    if (!this.live && v.readyState >= 2 && !v.paused) {
      const t = new VideoTexture(v);
      t.colorSpace = NoColorSpace; t.generateMipmaps = false; t.minFilter = LinearFilter;
      this.tex = t; this.live = true; this.ready = true; this.pic = v;
    }
  }
}

export async function makeStage(canvas, signs, calm) {
  const gl = new WebGLRenderer({ canvas, antialias: true, powerPreference: "high-performance" });
  gl.outputColorSpace = LinearSRGBColorSpace;
  gl.setClearColor("#07050f");
  const scene = new Scene(), cam = new PerspectiveCamera(30, 1, .05, 12);
  const small = innerWidth < 800;

  const light = { scr: { value: new Color(0, 0, 0) }, led: { value: new Color(0, 0, 0) }, amb: { value: new Color(0, 0, 0) } };
  const pic = n => new Promise((ok, no) => new TextureLoader().load(`/scene/${n}.webp`, t => { t.flipY = false; t.colorSpace = NoColorSpace; t.generateMipmaps = false; t.minFilter = LinearFilter; ok(t); }, undefined, no));
  const [glb, big, little] = await Promise.all([new GLTFLoader().setMeshoptDecoder(MeshoptDecoder).loadAsync("/scene/desk.glb"), pic("big"), pic("small")]);
  const room = (map, top) => new ShaderMaterial({ ...ROOM, uniforms: { map: { value: map }, top: { value: new Vector3(...top) }, ...light } });
  const mats = { big: room(big, SCALE.big), small: room(little, SCALE.small) };
  const parts = [];
  glb.scene.updateMatrixWorld(true);
  glb.scene.traverse(o => o.isMesh && parts.push(o));
  for (const o of parts) {
    const n = (o.name + " " + o.parent?.name).includes("big") ? "big" : o.name.includes("text") ? "text" : "small";
    const c = o.geometry.getAttribute("color");
    if (c) { const t = new Float32Array(c.count * 3); for (let i = 0; i < c.count; i++) { t[i * 3] = c.getX(i); t[i * 3 + 1] = c.getY(i); t[i * 3 + 2] = c.getZ(i); } o.geometry.setAttribute("tint", new BufferAttribute(t, 3)); }
    if (n === "text") {
      // The letters have no light of their own: they take that of a lit key.
      o.material = new ShaderMaterial({ vertexShader: `attribute vec3 tint; varying vec3 vCol; void main() { vCol = tint; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.); }`, fragmentShader: `uniform vec3 scr, led, amb; varying vec3 vCol; ${TONE} void main() { gl_FragColor = vec4(show(vCol * (scr * .05 + led * .03 + amb * .2)), 1.); }`, uniforms: light });
    } else o.material = mats[n];
    o.frustumCulled = false;
    scene.add(o);
    o.matrixWorld.decompose(o.position, o.quaternion, o.scale);
  }

  // The monitor's picture, and the word that glows on the wall behind it.
  const screen = new Mesh(new PlaneGeometry(.6, .3375), new ShaderMaterial({ ...SCREEN, uniforms: { a: { value: null }, b: { value: null }, k: { value: 0 }, on: { value: 0 }, bright: { value: 1 } } }));
  screen.position.set(0, .385, -.0928);
  scene.add(screen);
  const wall = [0, 1].map(() => {
    const m = new Mesh(new PlaneGeometry(1, 1), new ShaderMaterial({ transparent: true, depthWrite: false, uniforms: { map: { value: null }, tint: { value: new Color() }, a: { value: 0 }, ghost: { value: 0 } },
      vertexShader: `varying vec2 vUv; void main() { vUv = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.); }`,
      // ghost = 1: only the outline, faint and nearly white. Otherwise a soft fill and a firmer outline in the colour of the scene.
      fragmentShader: `uniform sampler2D map; uniform vec3 tint; uniform float a, ghost; varying vec2 vUv;
        void main() {
          vec2 t = texture2D(map, vUv).rg; vec3 c = pow(tint, vec3(1. / 2.2));
          float fill = t.r * .3, line = t.g * .62;
          vec3 col = mix(mix(c, vec3(1.), .28), mix(c, vec3(1.), .8), ghost);
          float al = mix(max(fill, line), t.g * .3, ghost);
          gl_FragColor = vec4(col, al * a);
        }` }));
    m.position.z = -.401;
    scene.add(m);
    return m;
  });
  const words = signs.map(w => w && sign(w));
  function sign(text) {
    // Red is the inside of the letters, green their outline. Nothing is blurred: the words do not glow.
    // More lines are separated by "\n" and stand centred, one under the other.
    const rows = text.split("\n"), c = document.createElement("canvas"), x = c.getContext("2d"), px = 190, lead = px * 1.02;
    const font = `700 ${px}px Fredoka`;
    x.font = font;
    const w = Math.max(...rows.map(s => x.measureText(s).width)), pad = 30;
    c.width = Math.ceil(w + pad * 2); c.height = Math.ceil(lead * rows.length - (lead - px) + pad * 2);
    x.fillStyle = "#000"; x.fillRect(0, 0, c.width, c.height);
    x.font = font; x.textBaseline = "middle"; x.textAlign = "center"; x.lineJoin = "round";
    const mid = c.width / 2, at = i => pad + px / 2 + i * lead;
    // The outline is only the outer half of a stroke, so lines where the letter's own shapes overlap do not show.
    x.lineWidth = px * .05; x.strokeStyle = "#0f0"; rows.forEach((s, i) => x.strokeText(s, mid, at(i)));
    x.globalCompositeOperation = "destination-out"; x.fillStyle = "#000"; rows.forEach((s, i) => x.fillText(s, mid, at(i)));
    x.globalCompositeOperation = "lighter"; x.fillStyle = "#f00"; rows.forEach((s, i) => x.fillText(s, mid, at(i)));
    const t = new CanvasTexture(c);
    t.colorSpace = NoColorSpace; t.anisotropy = 8;
    // size: the part of the picture the letters take; lines: how many rows
    return { t, r: c.width / c.height, size: (c.height - pad * 2) / c.height, lines: rows.length };
  }

  const films = shots.map(s => new Film(s, small));
  let less = 1;
  const size = { w: 1, h: 1, tall: false };
  function resize() {
    const w = canvas.clientWidth, h = canvas.clientHeight;
    gl.setPixelRatio(Math.min(devicePixelRatio, small ? 2 : 1.75) * less);
    gl.setSize(w, h, false);
    Object.assign(size, { w, h, tall: w / h < .95 });
  }
  addEventListener("resize", resize);
  resize();

  const colors = shots.map(s => new Color(s.led)), TAN = Math.tan(15 * Math.PI / 180), v3 = new Vector3();
  const stand = (az, el, d, at) => {
    az *= Math.PI / 180; el *= Math.PI / 180;
    cam.position.set(at[0] + Math.sin(az) * Math.cos(el) * d, Math.max(.05, at[1] + Math.sin(el) * d), at[2] + Math.cos(az) * Math.cos(el) * d);
    cam.lookAt(...at);
  };
  const frame = (x, y) => { cam.aspect = size.w / size.h; cam.setViewOffset(size.w, size.h, -x * size.w / 2, y * size.h / 2, size.w, size.h); cam.updateMatrixWorld(); };
  /** Where the camera stands for a scene in a window of this shape: the monitor clear of the words, the sign in the room above it. */
  function solve(s, n) {
    const { tall, w, h } = size, k = w / h, o = { az: s.az * (tall ? .6 : 1), el: s.el, at: [0, .385, -.094], shift: [0, 0] };
    o.d = tall ? 1.17 / k / (s.near ?? 1) : s.d * (s.side === "mid" ? Math.max(1, 1.5 / k) * Math.min(1.35, Math.max(1, 780 / h)) : Math.min(1.6, Math.max(1, (1.6 / k) ** 1.15)));
    if (tall) o.at[0] = (s.focus ?? 0) * .3;
    stand(o.az, o.el, o.d, o.at); frame(0, 0);
    const P = (x, y) => { v3.set(x * .309, .385 + y * .178, -.094).project(cam); return [v3.x, v3.y]; };
    const gap = s.side === "left" ? Math.max(.38, .06 + 33 / 100 + .03) : .39; // how much of the width the words take
    if (!tall && s.side === "left") o.shift[0] = gap * 2 - 1 - Math.min(P(-1, 1)[0], P(-1, -1)[0]);
    if (!tall && s.side === "right") o.shift[0] = 1 - gap * 2 - Math.max(P(1, 1)[0], P(1, -1)[0]);
    const top = tall ? (s.low ? .5 : s.bare ? .13 : .2) : s.low ?? s.top, edge = s.low ? -1 : 1, seen = s.side === "left" ? -1 : 1;
    o.shift[1] = 1 - 2 * top - (s.low || tall ? P(0, edge)[1] : Math.max(P(seen, edge)[1], P(0, edge)[1]));
    const word = words[n];
    if (word && !s.bare && !(s.behind && tall)) {
      frame(...o.shift);
      const at = (X, Y) => { v3.set(X, Y, .5).unproject(cam).sub(cam.position); return v3.multiplyScalar((-.401 - cam.position.z) / v3.z).add(cam.position).clone(); };
      const left = Math.max(-1, Math.min(P(-1, 1)[0], P(-1, -1)[0])), right = Math.min(1, Math.max(P(1, 1)[0], P(1, -1)[0]));
      const x = (left + right) / 2;
      // The upper edge of the monitor at a place across its width, in screen units.
      const top = X => P(clamp((X - P(-1, 1)[0]) / (P(1, 1)[0] - P(-1, 1)[0])) * 2 - 1, 1)[1];
      if (s.behind) {
        // Behind the monitor and far wider than the page: the screen hides the middle, the letters run off both sides.
        // Two rows are about three times as high as one for the same width, so the block is narrower (a row then is as tall as before).
        const wide = word.lines > 1 ? 2.7 : 4.6, up = word.lines > 1 ? .07 : 0; // the first row stands above the monitor, the second is half behind it
        const c = at(x, P(0, 0)[1] + .02 + up), a = at(x - wide / 2, 0), b = at(x + wide / 2, 0);
        o.sign = { x: c.x, y: c.y, w: b.x - a.x, ghost: 1 };
      } else {
        const roof = 1 - 2 * 74 / h; // the island of the page
        // Words stand clear of the monitor: above its highest edge under them, with a margin for the mouse moving the camera.
        let wide = Math.min((right - left) * .8, (roof - top(x)) * 1.1 / word.size * word.r / k * .72), high = wide * k / word.r * word.size;
        const edge = Math.max(top(x), top(x - wide / 2), top(x + wide / 2)), lift = high * .5 + .04 + high * .12;
        const c = at(x, edge + lift), a = at(x - wide / 2, edge + lift), b = at(x + wide / 2, edge + lift);
        o.sign = { x: c.x, y: c.y, w: b.x - a.x, ghost: 0 };
      }
    }
    return o;
  }
  let poses = [];
  const settle = () => { poses = shots.map(solve); };
  settle();
  addEventListener("resize", settle);
  const mouse = { x: 0, y: 0, tx: 0, ty: 0 }, probe = document.createElement("canvas").getContext("2d", { willReadFrequently: true });
  probe.canvas.width = 8; probe.canvas.height = 5;
  const seen = new Color(.2, .2, .5), want = new Color(.2, .2, .5);
  let slow = 0, frames = 0, p = 0, began = 0, probed = 0, last = 0, shown = [-1, -1];
  if (matchMedia("(pointer: fine)").matches) addEventListener("pointermove", e => { mouse.tx = e.clientX / innerWidth * 2 - 1; mouse.ty = e.clientY / innerHeight * 2 - 1; }, { passive: true });

  /** Draws the place `pos` of the way, 2.5 is half way from the third scene to the fourth. */
  function draw(now, pos) {
    // A slow graphics card gets fewer pixels, at most three times.
    if (last && now - last < 400 && began && now - began > 3000 && less > .45 && !document.hidden) { slow += now - last; if (++frames === 50) { if (slow / 50 > 27) { less *= .78; resize(); } slow = frames = 0; } }
    const dt = Math.min(.05, (now - last) / 1000); last = now;
    if (!began) { began = now; p = pos; }
    p += (pos - p) * (calm ? 1 : 1 - Math.exp(-dt * 14));
    if (Math.abs(pos - p) < .0004) p = pos;
    const i = clamp(Math.floor(p), 0, shots.length - 1), j = Math.min(i + 1, shots.length - 1), f = p - i, k = calm ? +(f > .5) : smooth(clamp(f));
    const A = shots[i], B = shots[j], a = poses[i], b = poses[j];
    const intro = calm ? 1 : clamp((now - began) / 2200), wake = 1 - (1 - intro) ** 3;

    mouse.x += (mouse.tx - mouse.x) * (1 - Math.exp(-dt * 4)); mouse.y += (mouse.ty - mouse.y) * (1 - Math.exp(-dt * 4));
    const t = now / 1000, drift = calm ? 0 : 1;
    if (calm) mouse.x = mouse.y = 0;
    // Between two scenes the camera moves back a little, so it flies rather than slides.
    const arc = Math.sin(Math.PI * k) * .16 * (i === j ? 0 : 1);
    const az = (lerp(a.az, b.az, k) + mouse.x * 2.2 + Math.sin(t * .31) * .5 * drift) , el = (lerp(a.el, b.el, k) - mouse.y * 1.2 + Math.sin(t * .23) * .3 * drift), d = lerp(a.d, b.d, k) + arc + (1 - wake) * .5;
    stand(az, el, d, [0, 1, 2].map(n => lerp(a.at[n], b.at[n], k)));
    frame(lerp(a.shift[0], b.shift[0], k), lerp(a.shift[1], b.shift[1], k));

    films.forEach((m, n) => { if (Math.abs(n - p) < 1.6 && (n === Math.round(p) || intro > .5)) m.load(); m.play(!calm && Math.abs(n - p) < .98); });
    const u = screen.material.uniforms, cut = clamp((f - .28) / .44);
    u.a.value = films[i].tex ?? null; u.b.value = (films[j].ready ? films[j] : films[i]).tex ?? null; u.k.value = calm ? +(f > .5) : cut; u.on.value = clamp((intro - .35) / .5); u.bright.value = lerp(A.scr, B.scr, k);

    // The monitor lights the desk with the colour it shows.
    if (now - probed > 110) {
      probed = now;
      const m = films[f > .5 ? j : i];
      if (m.ready && m.pic) try { probe.drawImage(m.pic, 0, 0, 8, 5); const q = probe.getImageData(0, 0, 8, 5).data; let r = 0, g = 0, h = 0; for (let n = 0; n < q.length; n += 4) { r += q[n]; g += q[n + 1]; h += q[n + 2]; } want.setRGB(...[r, g, h].map(v => (v / 40 / 255) ** 2.2)); } catch {}
    }
    seen.lerp(want, 1 - Math.exp(-dt * 7));
    light.scr.value.copy(seen).multiplyScalar(15 * lerp(A.scr, B.scr, k) * u.on.value);
    const led = lerp(A.dark ? 0 : 1, B.dark ? 0 : 1, k) * (clamp(intro * 3) * (intro < .12 ? .4 : 1));
    light.led.value.copy(colors[i]).lerp(colors[j], k).multiplyScalar(.95 * led);
    const amb = lerp(A.amb, B.amb, k ** 1.5);
    light.amb.value.setRGB(amb, amb * .97, amb * (amb > 1 ? .95 : 1.25));

    [i, j].forEach((n, slot) => {
      const m = wall[slot], w = words[n], s = shots[n];
      const o = poses[n].sign;
      m.visible = !!(w && o) && (slot === 0 || i !== j);
      if (!m.visible) return;
      const q = m.material.uniforms;
      m.scale.set(o.w, o.w / w.r, 1);
      m.position.x = o.x + (slot ? 1 - k : -k) * .12; m.position.y = o.y;
      q.map.value = w.t; q.tint.value.copy(colors[n]);
      q.ghost.value = o.ghost;
      q.a.value = clamp(slot ? (k - .45) / .5 : 1 - k / .5) * wake * (1 - s.amb * .3);
    });
    gl.render(scene, cam);
  }
  return { draw, still(on) { calm = on; }, rest() { films.forEach(f => f.play(false)); } };
}
