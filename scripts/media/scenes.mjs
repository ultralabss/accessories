/* The animations of the README, one entry each. How to add one: README.md in this folder.

   native   drawn by the program itself: [folder in platforms/windows, name of its scene in src/film.rs, name of the film]; later ones lie on top
   url      a page of ours in Chromium, in a window that stands `at` [x, y, width, height]; `play` moves the pointer, see Shoot in pages.mjs
   size     of the picture
   for      the look of the moment that stands for the whole, in seconds, where only one picture is wanted (`node media.mjs --stills`) */
const U = "C:\\Users\\sample";
const row = (s, name) => s.in.locator("#nav .row", { hasText: name }).first();
const cell = (s, name) => s.in.locator(".cell", { hasText: name }).first();

export const scenes = {
  desk: { size: [1280, 720], native: [["island", "desk", "desk-island"], ["bar", "desk", "desk-bar"]], for: 9.2 },
  glass: { size: [1280, 720], native: [["bar", "glass", "glass"]], for: 3.7 },
  looks: { size: [1280, 720], native: [["bar", "looks", "looks"]], for: 6.5 },
  island: { size: [1280, 440], native: [["island", "island", "island"]], for: 2.5 },
  search: { size: [1280, 720], native: [["search", "search", "search"]], for: 3 },
  start: { size: [1280, 800], native: [["search", "start", "start"]], for: 3.6 },
  widgets: { size: [1280, 720], native: [["widgets", "widgets", "widgets"]], for: 3 },
  switch: { size: [1280, 600], native: [["switch", "switch", "switch"]], for: 5 },
  files: {
    size: [1280, 800], url: "files/?glass", at: [47, 24, 820, 523], for: 5,
    async play(s) {
      await s.wait(.5);
      await s.click(row(s, "Downloads"));
      await s.wait(.7);
      await s.click(cell(s, "Aurora.png"));
      await s.key("Space");
      await s.wait(1.4);
      await s.key("Space");
      await s.wait(.4);
      await s.click(row(s, "Photos"));
      await s.wait(1);
      await s.click(row(s, "This PC"));
      await s.wait(1.2);
      await s.click(row(s, "Home"));
      await s.wait(.6);
    },
  },
  viewer: {
    size: [1280, 800], url: "viewer/", at: [47, 24, 820, 523], for: 2,
    async play(s) {
      await s.to([480, 300]);
      for (let i = 0; i < 3; i++) { await s.click("#next", { s: i ? .1 : .5 }); await s.wait(.9); }
      await s.to([480, 300]);
      await s.wait(.3);
    },
  },
  shots: {
    size: [1280, 800], url: "shots/?dark", at: [47, 24, 820, 523], for: 5,
    async play(s) {
      await s.wait(.5);
      await s.drag([430, 350], [245, 272]);
      await s.wait(.3);
      await s.click('[data-tool="oval"]');
      await s.drag([360, 170], [560, 245]);
      await s.wait(.3);
      await s.click('[data-tool="blur"]');
      await s.drag([146, 142], [270, 172]);
      await s.wait(.3);
      await s.click('[data-tool="number"]');
      await s.click([600, 330]);
      await s.click([640, 370], { s: .3 });
      await s.wait(1);
    },
  },
};
