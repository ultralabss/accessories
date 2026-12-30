"use strict";
// What a video has beside a picture: a timeline with a small picture under the pointer, sound, speed, subtitles.

const clock = (s, long = s) => {
  s = Math.max(0, Math.floor(s || 0));
  const p = n => String(n).padStart(2, "0"), h = Math.floor(s / 3600);
  return long >= 3600 ? `${h}:${p(Math.floor(s / 60) % 60)}:${p(s % 60)}` : `${Math.floor(s / 60)}:${p(s % 60)}`;
};

/** A slider as in the control center: plain at rest, a bubble of glass while it is held. Values from 0 to 1. */
function slider(name, get, set, { step = .05, text = v => Math.round(v * 100) + " %", cls = "", hold, over } = {}) {
  const e = el("div", { class: "slide " + cls, role: "slider", tabindex: 0, "aria-label": name, "aria-valuemin": 0, "aria-valuemax": 100 }, el("i", { class: "track" }), el("i", { class: "part" }), el("i", { class: "full" }), el("b"));
  const at = x => { const r = e.getBoundingClientRect(); return Math.max(0, Math.min(1, (x - r.left) / r.width)); };
  e.draw = (v = get()) => {
    e.style.setProperty("--p", v);
    e.setAttribute("aria-valuenow", Math.round(v * 100));
    e.setAttribute("aria-valuetext", text(v));
  };
  let held = false;
  e.addEventListener("pointerdown", p => { if (p.button) return; held = true; e.setPointerCapture(p.pointerId); e.setAttribute("data-held", ""); hold?.(true); set(at(p.clientX)); e.draw(at(p.clientX)); });
  e.addEventListener("pointermove", p => { over?.(at(p.clientX), p.clientX); if (held) { set(at(p.clientX)); e.draw(at(p.clientX)); } });
  for (const n of ["pointerup", "pointercancel"]) e.addEventListener(n, () => { if (held) { held = false; e.removeAttribute("data-held"); hold?.(false); } });
  e.addEventListener("pointerleave", () => held || over?.(null));
  e.addEventListener("keydown", k => {
    const d = { ArrowRight: step, ArrowUp: step, ArrowLeft: -step, ArrowDown: -step }[k.key];
    if (!d || k.ctrlKey) return;
    k.preventDefault(); k.stopPropagation();
    set(Math.max(0, Math.min(1, get() + d))); e.draw();
  });
  e.draw();
  return e;
}

/** Subtitles of an .srt or .vtt file. Old ones are in the code page of their country. */
function readWords(buffer) {
  let s;
  try { s = new TextDecoder("utf-8", { fatal: true }).decode(buffer); }
  catch { const b = new Uint8Array(buffer); s = new TextDecoder(b[0] === 0xff && b[1] === 0xfe ? "utf-16le" : /^(sk|cs|pl|hu|sl|hr|ro)/.test(navigator.language) || sk() ? "windows-1250" : "windows-1252").decode(buffer); }
  const time = t => t.replace(",", ".").split(":").reduce((a, x) => a * 60 + parseFloat(x), 0);
  const out = [];
  for (const part of s.replace(/\r\n?/g, "\n").split(/\n{2,}/)) {
    const l = part.split("\n"), i = l.findIndex(x => x.includes("-->"));
    if (i < 0) continue;
    const [a, b] = l[i].split("-->").map(x => time(x.trim().split(/\s/)[0]));
    const text = l.slice(i + 1).join("\n").replace(/<[^>]*>|\{\\[^}]*\}/g, "").trim();
    if (text && b > a) out.push({ a, b, text });
  }
  return out.sort((x, y) => x.a - y.a);
}

/** The controls of a video and what it remembers. `bar` is filled by `controls()`. */
function player(v, it, src) {
  const words = el("div", { id: "words", "aria-live": "off" });
  $("view").after(words);
  let list = [], tracks = [], track = null, raf = 0, dead = false, stay, saved = 0, wasOn = false, late = null;
  v.volume = S.volume ** 2;
  v.muted = S.muted || !!window.QUIET;
  const long = () => Number.isFinite(v.duration) ? v.duration : 0;
  // A new place is asked for only when the last one is on show, or dragging would show nothing at all.
  const seek = t => { t = Math.max(0, Math.min(long() - .04, t)); if (v.seeking) late = t; else v.currentTime = t; };
  v.addEventListener("seeked", () => { if (late != null) { const t = late; late = null; v.currentTime = t; } draw(); });
  const toggle = () => { if (v.paused) v.play().catch(() => draw()); else v.pause(); };

  // Timeline
  const small = el("video", { muted: true, preload: "none", crossorigin: "anonymous", tabindex: -1 }), when = el("span");
  const look = el("div", { id: "look", class: "glass", "aria-hidden": "true" }, small, when);
  small.muted = true;
  let want = null;
  small.addEventListener("seeked", () => { look.setAttribute("data-on", ""); if (want != null && Math.abs(want - small.currentTime) > .2) small.currentTime = want; want = null; });
  const over = (p, x) => {
    if (p == null || !long()) return look.classList.remove("on");
    const t = p * long();
    if (!small.src) { small.src = src; small.preload = "auto"; const [w, h] = [v.videoWidth, v.videoHeight], k = Math.min(168 / w, 110 / h); small.style.width = w * k + "px"; small.style.height = h * k + "px"; }
    if (small.seeking || !small.readyState) { want = t; if (!small.readyState) small.addEventListener("loadedmetadata", () => { if (want != null) small.currentTime = want; }, { once: true }); } else small.currentTime = t;
    when.textContent = clock(t, long());
    look.classList.add("on");
    const half = look.offsetWidth / 2, r = $("low").getBoundingClientRect();
    look.style.left = Math.max(half + 10, Math.min(innerWidth - half - 10, x)) - r.left + "px";
  };
  const line = slider(tr("place"), () => long() ? (late ?? v.currentTime) / long() : 0, p => seek(p * long()), {
    cls: "time", step: 0, text: p => clock(p * long(), long()), over,
    hold: on => { if (on) { wasOn = !v.paused; v.pause(); } else { over(null); if (wasOn) v.play().catch(() => {}); } },
  });
  const passed = el("span", { class: "clock" }), rest = el("span", { class: "clock" });

  const button = (i, k, act, more = {}) => el("button", { class: "tool", title: tr(k), "aria-label": tr(k), onclick: act, ...more }, icon(i));
  const play = button("play", "play", toggle, { class: "tool main" });
  const mute = button("volume", "mute", () => sound(null));
  const loud = slider(tr("sound"), () => v.muted ? 0 : S.volume, p => sound(p), { cls: "loud" });
  const cc = button("captions", "subtitles", e => above(e.currentTarget, trackItems()), { hidden: true });
  const fast = el("button", { class: "tool word", title: tr("speed"), "aria-label": tr("speed"), onclick: e => above(e.currentTarget, speedItems()) }, "1×");
  const pip = button("pip", "onTop", () => floating(), { hidden: !document.pictureInPictureEnabled });

  function sound(p, tell) {
    if (p == null) v.muted = !v.muted; else { S.volume = p; v.muted = p === 0; v.volume = p ** 2; }
    if (!v.muted && S.volume === 0) { S.volume = .5; v.volume = .25; }
    S.muted = v.muted;
    loud.draw();
    swapIcon(mute, v.muted ? "muted" : S.volume < .45 ? "quiet" : "volume");
    mute.title = tr(v.muted ? "unmute" : "mute");
    if (tell) hint(v.muted ? "muted" : "volume", v.muted ? tr("off") : Math.round(S.volume * 100) + " %");
    clearTimeout(sound.wait);
    if (!window.QUIET) sound.wait = setTimeout(() => backend.call("keep", { volume: S.volume, muted: S.muted }).catch(() => {}), 500);
  }
  const speeds = [.5, .75, 1, 1.25, 1.5, 1.75, 2];
  const num = n => n.toLocaleString(lang()) + "×";
  function speed(n) { v.playbackRate = v.defaultPlaybackRate = n; fast.textContent = num(n); hint("gauge", num(n)); }
  const faster = d => { const i = speeds.findIndex(s => s >= v.playbackRate); speed(speeds[Math.max(0, Math.min(speeds.length - 1, i + d))]); };
  const speedItems = () => [...speeds.map(n => ({ text: n === 1 ? tr("normal") : num(n), on: v.playbackRate === n, act: () => speed(n) })), null, { icon: "repeat", text: tr("loop"), on: v.loop, act: () => { v.loop = !v.loop; } }];
  const trackName = p => { const l = /\.([a-z]{2,3}(?:-[a-z]+)?)(?:\.[a-z]+)?\.(?:srt|vtt)$/i.exec(p.slice(it.p.lastIndexOf(".")))?.[1]; try { return l ? new Intl.DisplayNames([lang()], { type: "language" }).of(l) : tr("subtitles"); } catch { return l; } };
  const trackItems = () => [{ text: tr("off"), on: track == null, act: () => choose(null) }, ...tracks.map(p => ({ text: trackName(p), on: track === p, act: () => choose(p) }))];
  async function choose(p) {
    track = p;
    list = [];
    cc.toggleAttribute("data-on", !!p);
    if (p) try { const l = readWords(await (await fetch(backend.media(p, Date.now()))).arrayBuffer()); if (track === p) list = l; } catch (e) { fail(e); }
    draw();
  }
  async function floating() { try { document.pictureInPictureElement ? await document.exitPictureInPicture() : await v.requestPictureInPicture(); } catch (e) { fail(e); } }

  let said = "";
  function draw() {
    if (dead) return;
    const t = late ?? v.currentTime;
    line.draw();
    passed.textContent = clock(t, long());
    rest.textContent = "-" + clock(long() - t, long());
    const s = list.filter(w => t >= w.a && t < w.b).map(w => w.text).join("\n");
    if (s !== said) { said = s; words.replaceChildren(...(s ? [el("span", {}, s)] : [])); }
  }
  const tick = () => { draw(); raf = v.paused || document.hidden ? 0 : requestAnimationFrame(tick); };
  const remember = () => { if (long() && !window.QUIET) backend.call("leave", { path: it.p, at: v.currentTime, long: long() }).catch(() => {}); };
  const state = () => {
    swapIcon(play, v.paused ? "play" : "pause");
    play.title = tr(v.paused ? "play" : "pause");
    play.setAttribute("aria-label", play.title);
    if (!v.paused && !raf) raf = requestAnimationFrame(tick);
    draw();
  };
  v.addEventListener("play", state);
  v.addEventListener("pause", () => { state(); awake(); if (!line.hasAttribute("data-held")) remember(); });
  v.addEventListener("timeupdate", () => { draw(); if (performance.now() - saved > 5000) { saved = performance.now(); remember(); } });
  v.addEventListener("progress", () => { const b = v.buffered; let e = 0; for (let i = 0; i < b.length; i++) if (b.start(i) <= v.currentTime + .1) e = Math.max(e, b.end(i)); line.style.setProperty("--b", long() ? e / long() : 0); });
  v.addEventListener("ended", () => { remember(); ended(); });
  const visible = () => { if (!document.hidden && !v.paused && !raf) raf = requestAnimationFrame(tick); };
  document.addEventListener("visibilitychange", visible);
  const leaving = () => remember();
  addEventListener("pagehide", leaving);

  return {
    controls() { quietly(); state(); return [play, passed, line, rest, el("span", { class: "sound" }, mute, loud), cc, fast, pip]; },
    look,
    toggle, sound, faster, floating, draw, remember,
    seek: d => { seek((late ?? v.currentTime) + d); hint(d < 0 ? "rewind" : "ahead", clock(Math.max(0, Math.min(long(), (late ?? v.currentTime) + (v.seeking && late == null ? 0 : d))), long())); },
    to: p => seek(p * long()),
    frame: d => { v.pause(); seek((late ?? v.currentTime) + d / 30); },
    words: () => tracks.length && choose(track ? null : tracks[0]),
    async begin(quiet) {
      const [at, l] = await Promise.all([backend.call("left", { path: it.p }).catch(() => null), backend.call("subtitles", { path: it.p }).catch(() => [])]);
      if (dead) return;
      tracks = l;
      cc.hidden = !l.length;
      if (l.length) choose(l.find(p => p.toLowerCase().includes("." + lang() + ".")) ?? l[0]);
      if (at && at < long() - 5) { seek(at); toast(tr("resumed", clock(at, long())), [tr("fromStart"), () => { seek(0); v.play().catch(() => {}); }]); }
      if (!quiet) await v.play().catch(() => {});
      state();
      // Sound that Windows has no decoder for is silence without any error.
      stay = setTimeout(async () => {
        if (dead || v.paused || v.webkitAudioDecodedByteCount !== 0 || v.currentTime < 1) return;
        const i = await backend.call("inside", { path: it.p }).catch(() => null);
        if (i?.sound && !dead) toast(tr("noSound"), [tr("openWith"), () => otherApps(it)]);
      }, 4000);
    },
    end() {
      if (dead) return;
      remember();
      dead = true;
      cancelAnimationFrame(raf);
      clearTimeout(stay);
      document.removeEventListener("visibilitychange", visible);
      removeEventListener("pagehide", leaving);
      if (document.pictureInPictureElement === v) document.exitPictureInPicture().catch(() => {});
      for (const e of [v, small]) { e.pause(); e.removeAttribute("src"); e.load(); }
      words.remove();
    },
  };
  function quietly() { loud.draw(); swapIcon(mute, v.muted ? "muted" : S.volume < .45 ? "quiet" : "volume"); }
}
