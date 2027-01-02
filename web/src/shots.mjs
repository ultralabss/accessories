// The scenes of the page: where the camera stands, what the monitor shows and what colour the room has.
// az, el: degrees round the monitor; d: distance in metres; side: where the words stand;
// top: how high the upper edge of the monitor is (0 top of the page, 1 bottom), or low: the same for its lower edge;
// focus: the part of the monitor (-1..1) a narrow screen looks at, near: how close it goes. led: the strip behind the monitor.
export const shots = [
  { id: "hero", behind: 1, clip: "desk", led: "#7a4dff", az: 0, el: 6, d: 1.86, side: "mid", top: .24, scr: 1, amb: .16 },
  { id: "island", clip: "tour", led: "#a23dff", az: -14, el: -6, d: .96, side: "left", top: .27, near: 1.75, scr: 1, amb: .06 },
  { id: "pages", clip: "tour", led: "#a23dff", az: 10, el: 16, d: 2.1, side: "mid", top: .31, scr: .5, amb: .04, bare: 1 },
  { id: "dock", clip: "dock", led: "#2f7bff", az: 17, el: -8, d: .95, side: "right", low: .8, near: 1.5, scr: 1, amb: .08, bare: 1 },
  { id: "glass", clip: "glass", led: "#ff3d8b", az: 24, el: 4, d: 1, side: "right", top: .24, near: 1.9, focus: .5, scr: 1, amb: .07 },
  { id: "looks", clip: "setup", led: "#8a5cff", az: -15, el: 7, d: 1.12, side: "left", top: .25, scr: 1, amb: .12 },
  { id: "search", clip: "search", led: "#18b6c9", az: 16, el: 19, d: 1.08, side: "right", top: .25, near: 1.25, scr: 1, amb: .14 },
  { id: "switch", clip: "switch", led: "#4d6bff", az: -20, el: 11, d: 1.04, side: "left", top: .25, near: 1.2, scr: 1, amb: .1 },
  { id: "files", clip: "files", led: "#2f7bff", az: 21, el: 3, d: 1.06, side: "right", top: .25, scr: 1, amb: .1 },
  { id: "widgets", clip: "widgets", led: "#26b58a", az: -22, el: 8, d: .96, side: "left", top: .25, near: 1.3, focus: -.35, scr: 1, amb: .1 },
  { id: "shots", clip: "shots", led: "#ff5a3d", az: 13, el: -4, d: 1.04, side: "right", top: .26, scr: 1, amb: .1 },
  { id: "drop", clip: "drop", led: "#2aa7ff", az: -27, el: 13, d: 1.16, side: "left", top: .25, scr: 1, amb: .16 },
  { id: "tidy", clip: "optimize", led: "#5b6cff", az: 18, el: 9, d: 1.06, side: "right", top: .25, scr: 1, amb: .1 },
  { id: "play", clip: "saver", led: "#9d7bff", az: 0, el: 2, d: 1.22, side: "mid", top: .13, scr: 1.5, amb: 0, bare: 1 },
  { id: "off", still: "plain", led: "#ffffff", dark: 1, az: -14, el: 12, d: 1.34, side: "left", top: .24, scr: .6, amb: 4.4, bare: 1 },
];
