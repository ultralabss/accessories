//! The search in the animations of the README, see `../ui/film.rs`. It moves as in `App::step` and `App::fill`.
use crate::{draw::*, field::Field, film_kit::*, gfx::*, icons, lucide, start, surface::*, view, view::*};
use std::collections::HashMap;
use windows::{core::Result, Win32::Foundation::*};

const APPS: [(&str, &str); 7] = [("files", "Files"), ("view", "Ultra View"), ("shot", "Screenshots"), ("tasks", "Tasks"), ("drop", "uDrop"), ("settings", "Settings"), ("setup", "Setup")];

struct Play {
    film: Film,
    surf: Surface,
    pics: HashMap<String, (u32, u32, Vec<u8>)>,
    /// The look of Windows.
    start: bool,
    show: Spring,
    open: bool,
    l: Layout,
    tall: Spring,
    morph: Morph,
    fresh: Spring,
    field: Field,
    sel: Option<usize>,
    mark: [Spring; 4],
    marked: Spring,
    tools: crate::controls::Feels<usize>,
    tool: Option<usize>,
    pane: Option<Pane>,
}

fn app(n: usize) -> Item {
    Item { name: APPS[n].1.into(), detail: "App".into(), pic: Pic::Shell(APPS[n].0.into()), act: Do::Program(APPS[n].0.into()) }
}
fn file(pic: &str, name: &str, place: &str) -> Item {
    Item { name: name.into(), detail: place.into(), pic: Pic::Shell(pic.into()), act: Do::File(name.into()) }
}
fn line(i: &'static str, name: &str, detail: &str, act: Do) -> Item {
    Item { name: name.into(), detail: detail.into(), pic: Pic::Line(i), act }
}
fn powers() -> Vec<Item> {
    [(icons::LOCK, "Lock", Power::Lock), (lucide::MOON, "Sleep", Power::Sleep), (icons::RESTART, "Restart", Power::Restart), (icons::POWER, "Shut down", Power::Off)].map(|(i, n, p)| line(i, n, "", Do::Power(p))).into()
}
fn home() -> Layout {
    let mut right = vec![line(icons::SETTINGS, "Windows Settings", "", Do::Page("ms-settings:".into()))];
    right.extend(powers());
    Layout::home(false, [0, 1, 2, 3, 4, 5].map(app).into(), vec![file("pdf", "Invoice 118.pdf", "Documents › Invoices"), file("slides", "Slides.pptx", "Desktop"), file("wall", "Aurora.jpg", "Pictures")], (line(lucide::LAYOUT_GRID, "All apps", "", Do::All), 118.0), right)
}
fn found(q: &str) -> Layout {
    match q {
        "s" => Layout::list(vec![("", vec![app(5)]), ("Apps", vec![app(2), app(6)]), ("Settings", vec![line(lucide::VOLUME_2, "Sound", "Settings", Do::Page("a".into())), line(lucide::BLUETOOTH, "Bluetooth and devices", "Settings", Do::Page("b".into()))]), ("Files", vec![file("slides", "Slides.pptx", "Desktop")])]),
        "sl" => Layout::list(vec![("", vec![file("slides", "Slides.pptx", "Desktop")]), ("Settings", vec![line(crate::icons::BATTERY, "Power and sleep", "Settings", Do::Page("c".into()))]), ("Files", vec![file("folder", "Slides 2026", "Documents"), file("wall", "Slope at dusk.jpg", "Pictures")])]),
        _ => Layout::list(vec![("", vec![file("slides", "Slides.pptx", "Desktop")]), ("Files", vec![file("folder", "Slides 2026", "Documents")])]),
    }
}
fn clips() -> Layout {
    let clip = |n: u64, pic, s: &str, d: &str| Item { name: s.into(), detail: d.into(), pic, act: Do::Clip(n) };
    Layout::list(vec![(
        "Clipboard history · 128 · 14 MB",
        vec![
            clip(1, Pic::Line(icons::FILE), "See you at seven, the train leaves at 7:20", "Text · 42 characters · just now"),
            clip(2, Pic::Shell("photo:wall".into()), "Picture", "1920 × 1080 · 4 min ago"),
            clip(3, Pic::Line(icons::LINK), "https://github.com/ultralabss/accessories", "Link · 12 min ago"),
            clip(4, Pic::Line(icons::FOLDER), "Invoice 118.pdf + 2", "Files · 1 h ago"),
        ],
    )])
    .footer((line(icons::TRASH, "Clear all", "", Do::ClearClips), 110.0), vec![])
}
/// The page of the Windows look, and what it finds.
fn pinned() -> Layout {
    let all = Layout::start((0..7).map(app).collect(), "All apps", (line("", "View: Category", "", Do::Sort), 150.0), ["Tools", "Pictures", "Ultra Accessories"].iter().enumerate().map(|(n, s)| (s.to_string(), (0..4).map(|k| app((n * 3 + k) % 7)).collect())).collect(), vec![]);
    let me = Item { name: "You".into(), detail: String::new(), pic: Pic::Shell("cover".into()), act: Do::Go(crate::Page::Home) };
    all.footer((me, 90.0), vec![line(icons::SETTINGS, "Windows Settings", "", Do::Page("ms-settings:".into())), line(icons::POWER, "Power", "", Do::Unfold)]).still()
}
fn split() -> Layout {
    Layout::split(
        ("Best match", vec![app(2)]),
        vec![
            ("Apps", "2".into(), Some(1), vec![app(5), app(6)]),
            ("Settings", "2".into(), Some(4), vec![line(lucide::VOLUME_2, "Sound", "Settings", Do::Page("a".into())), line(crate::icons::BATTERY, "Power and sleep", "Settings", Do::Page("c".into()))]),
            ("Documents", "3".into(), Some(2), vec![file("slides", "Slides.pptx", "Desktop"), file("folder", "Slides 2026", "Documents")]),
        ],
    )
    .filters(&["All", "Apps", "Documents", "Web", "Settings", "Folders", "Photos"], |s| s.chars().count() as f32 * 7.2)
    .still()
}

impl Play {
    fn new(dir: &str, scene: &str, s: f32) -> Result<Play> {
        let film = Film::new(dir, scene, scene, s);
        let (w, h) = film.dips();
        let [l, t, pw, ph] = film.area([(w - W) / 2.0 - MARGIN, if h > 600.0 { h - 862.0 } else { 26.0 }, W + MARGIN * 2.0, if h > 600.0 { 862.0 } else { 700.0 }]);
        let mut g = Gfx::new(Target::Offscreen, pw as u32, ph as u32)?;
        g.set_background(&film.behind([l, t, pw, ph]));
        let mut surf = Surface::new(HWND::default());
        (surf.area, surf.s, surf.ink) = (RECT { left: l, top: t, right: l + pw, bottom: t + ph }, s, Some(Ink::new(g, s)));
        let pics = APPS.iter().map(|a| a.0).chain(["pdf", "slides", "folder", "wall", "cover"]).map(|n| (n.to_string(), decode_pixels(&std::fs::read(format!("{dir}/{n}.png")).unwrap(), Some(192)).unwrap())).collect();
        Ok(Play { film, surf, pics, start: false, show: Spring::at(0.0), open: false, l: home(), tall: Spring::at(0.0), morph: Morph::default(), fresh: Spring::at(1.0), field: Field::default(), sel: None, mark: [Spring::at(0.0); 4], marked: Spring::at(0.0), tools: Default::default(), tool: None, pane: None })
    }
    fn begin(&mut self, start: bool) {
        (self.start, self.open, self.tool, self.sel, self.pane) = (start, true, None, None, None);
        (self.l, self.field, self.morph, self.fresh) = (if start { pinned() } else { home() }, Field::default(), Morph::default(), Spring::at(1.0));
        (self.show, self.marked) = (Spring::at(0.0), Spring::at(0.0));
        self.tall = Spring::at(self.l.height(TALL));
        self.show.aim(1.0, 0.0);
    }
    fn fill(&mut self, l: Layout, dir: f32) {
        let old = std::mem::replace(&mut self.l, l);
        self.morph = Morph::new(&self.morph, self.fresh.x.clamp(0.0, 1.0), &old, 0.0, &self.l, 0.0, dir);
        self.fresh = Spring { x: 0.0, v: 0.0, to: 1.0 };
        self.tall.aim(self.l.height(TALL), 1.5);
        self.sel = Some(0);
        self.mark.iter_mut().zip(self.l.cells[0].rect).for_each(|(m, r)| *m = Spring::at(r));
        self.marked.to = 1.0;
    }
    fn pick(&mut self, n: usize) {
        self.sel = Some(n);
        self.mark.iter_mut().zip(self.l.cells[n].rect).for_each(|(m, r)| m.to = r);
    }
    fn frame(&mut self) -> Result<()> {
        if self.open { self.show.step(DT, 420.0, 27.0, 0.002) } else { self.show.step(DT, 700.0, 53.0, 0.01) };
        self.tall.step(DT, 380.0, 31.0, 0.2);
        self.mark.iter_mut().for_each(|m| { m.step(DT, 700.0, 46.0, 0.2); });
        self.marked.step(DT, 500.0, 45.0, 0.01);
        self.fresh.step(DT, 240.0, 31.0, 0.004);
        let on = self.tool;
        self.tools.step(DT, false, (0..TOOLS).map(|n| (n, on == Some(n))), None);
        let (k, a, down) = if self.start { start::pose(self.show.x, self.open) } else { let (k, a) = crate::pose(self.show.x, self.open); (k, a, 0.0) };
        let at = View { k, x: MARGIN + W / 2.0 * (1.0 - k), y: MARGIN + down + self.tall.x / 2.0 * (1.0 - k) };
        let hint = if self.tool == Some(3) { "Search the clipboard" } else { "Search apps, files…" };
        let look = Look { sk: false, field: &self.field, hint, caret: self.film.n / 16 % 2 == 0, l: &self.l, scroll: 0.0, sel: self.sel, mark: (self.mark.map(|m| m.x), self.marked.x), side: false, armed: false, h: self.tall.x, most: TALL, morph: &self.morph, fresh: self.fresh.x.clamp(0.0, 1.0), empty: None, tools: &self.tools, over: None, view: at, start: self.start, tab: 0, tab_over: None, hot: None, pane: self.pane.as_ref(), part: Some(0), shown: 1.0 };
        if self.show.x > 0.0 {
            self.surf.frame(view::shape(k, self.tall.x, a, down), 1.0, true, |i, li| {
                i.view(at);
                view::draw(i, &look, li, &|p| self.surf.bitmap(p, 0, self.pics.get(p.strip_prefix("photo:").unwrap_or(p))?))
            })?;
            self.film.put(&self.surf.ink.as_ref().unwrap().g.read_back()?, width(self.surf.area) as usize, (self.surf.area.left, self.surf.area.top));
        }
        self.film.next();
        Ok(())
    }
}

pub fn run(dir: &str, scene: &str) -> Result<()> {
    unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED).ok()? };
    let start = match scene { "search" => false, "start" => true, _ => return Ok(eprintln!("no such scene: {scene}")) };
    let mut p = Play::new(dir, scene, if start { 0.9 } else { 1.4 })?;
    let at = |t: f32| (t * FPS as f32).round() as u32;
    while p.film.n < at(if start { 5.6 } else { 8.2 }) {
        let n = p.film.n;
        if n == at(0.4) {
            p.begin(start);
        }
        if start {
            for (t, c) in [(2.2, "s"), (2.35, "c")] {
                if n == at(t) {
                    p.field.insert(c);
                }
            }
            if n == at(2.2) {
                p.fill(split(), 0.0);
                p.pane = Some(Pane { item: app(2), parts: vec![(line(icons::OPEN, "Open", "", Do::Copy("a".into())), false), (line(icons::SHIELD, "Run as administrator", "", Do::Copy("b".into())), false), (line(icons::FOLDER, "Show in folder", "", Do::Copy("c".into())), false)], facts: vec![], photo: false });
            }
            if n == at(4.7) {
                p.open = false;
                p.show.aim(0.0, 0.0);
            }
        } else {
            for (t, c, q) in [(1.7, "s", "s"), (2.1, "l", "sl"), (2.4, "i", "sli")] {
                if n == at(t) {
                    p.field.insert(c);
                    p.fill(found(q), 0.0);
                }
            }
            if n == at(3.4) {
                p.pick(1);
            }
            if n == at(4.3) {
                p.field = Field::default();
                p.tool = Some(3);
                p.fill(clips(), 1.0);
            }
            for (t, c) in [(5.4, 1), (5.9, 2)] {
                if n == at(t) {
                    p.pick(c);
                }
            }
            if n == at(7.2) {
                p.open = false;
                p.show.aim(0.0, 0.0);
            }
        }
        p.frame()?;
    }
    Ok(())
}
