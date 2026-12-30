//! What the window looks like: where everything is and how it is drawn. Knows nothing of Windows' processes.
use crate::{act, controls::*, draw::*, field::*, icons, lucide, model::*, sample::Moment, surface::Shape, system::Load};
use std::collections::HashMap;
use windows::Win32::Graphics::Direct2D::{Common::*, *};
use windows_numerics::Vector2;

/// Least size of the window, and the one it starts with.
pub const LEAST: (f32, f32) = (860.0, 520.0);
pub const FIRST: (f32, f32) = (1080.0, 720.0);
pub const SIDE: f32 = 214.0;
/// Height of the bar over the pages; the window is moved by it.
pub const TOP: f32 = 54.0;
const HEAD: f32 = 30.0;
pub const ROW: f32 = 34.0;
const FOOT: f32 = 58.0;
/// Between the edge of a page and its contents.
const PAD: f32 = 16.0;
pub const RED: [f32; 3] = [1.0, 0.30, 0.26];
const AMBER: [f32; 3] = [1.0, 0.624, 0.039];
const GREEN: [f32; 3] = [0.188, 0.82, 0.345];
/// How many looks back a graph goes.
pub const PAST: usize = 61;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Page {
    Programs,
    Load,
    Slow,
    Start,
    Services,
}
pub const PAGES: [Page; 5] = [Page::Programs, Page::Load, Page::Slow, Page::Start, Page::Services];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Item {
    End,
    Close,
    Restart,
    Hold(bool),
    Calm(bool),
    Show,
    Copy,
    LookUp,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key {
    Shut,
    Min,
    Max,
    Page(Page),
    Elevate,
    Filter(usize),
    Search,
    Clear,
    Sort(Col),
    Row(u64),
    Open(u64),
    End,
    More,
    Tile(usize),
    Fix(usize),
    Toggle(usize),
    Service(usize),
    Menu(usize),
    Yes,
    No,
}

/// One line of the list: a program, or one of its processes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Line {
    pub id: u64,
    pub group: usize,
    pub proc: Option<usize>,
}
/// Where a row is on its way to, and how visible it is.
#[derive(Clone, Copy)]
pub struct Place {
    pub y: Spring,
    pub a: Spring,
}

pub struct Menu {
    pub at: (f32, f32),
    pub items: Vec<Item>,
    pub open: Spring,
}

pub struct Ui {
    pub sk: bool,
    pub light: f32,
    pub w: f32,
    pub h: f32,
    pub large: bool,
    /// The look without glass.
    pub plain: bool,
    pub admin: bool,
    pub page: Page,
    /// The mark in the sidebar and under the filters glide.
    pub mark: Spring,
    pub mark2: Spring,
    /// The page comes in.
    pub fresh: Spring,
    pub feels: Feels<Key>,
    pub over: Option<Key>,
    pub now: Moment,
    pub load: Load,
    pub past: [Vec<f32>; 5],
    /// Highest traffic in sight, for the scale of its graph.
    pub peak: f64,
    /// Graphs glide on after each look, 1 to 0.
    pub glide: Spring,
    pub tile: usize,
    pub tiled: Spring,
    pub cpu_name: String,
    pub gpu_name: String,
    pub filter: usize,
    pub sort: (Col, bool),
    pub order: Vec<u64>,
    pub opened: Vec<u64>,
    pub lines: Vec<Line>,
    pub places: HashMap<u64, Place>,
    pub chosen: Option<u64>,
    pub foot: Spring,
    pub scroll: Spring,
    pub field: Field,
    pub focus: bool,
    pub caret: bool,
    pub slow: Vec<Slow>,
    pub start: Option<Vec<ultra_optimize::Entry>>,
    pub services: Option<Vec<act::Service>>,
    pub menu: Option<Menu>,
    /// Ends this after a question.
    pub ask: Option<(String, Spring)>,
    pub note: (String, Spring),
}

type Rect = [f32; 4];
/// Where the rows of the sidebar are; between two while the mark glides. The last two have a title of their own.
fn row_at(n: f32) -> f32 {
    46.0 + 31.0 * n + 31.0 * (n - 2.0).clamp(0.0, 1.0)
}
pub fn inside(r: Rect, (x, y): (f32, f32)) -> bool {
    x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3]
}

impl Ui {
    pub fn new(sk: bool) -> Ui {
        let zero = Spring::at(0.0);
        Ui {
            sk,
            light: 0.0,
            w: FIRST.0,
            h: FIRST.1,
            large: false,
            plain: false,
            admin: false,
            page: Page::Programs,
            mark: zero,
            mark2: zero,
            fresh: Spring::at(1.0),
            feels: Default::default(),
            over: None,
            now: Default::default(),
            load: Default::default(),
            past: Default::default(),
            peak: 1e5,
            glide: zero,
            tile: 0,
            tiled: Spring::at(1.0),
            cpu_name: String::new(),
            gpu_name: String::new(),
            filter: 0,
            sort: (Col::Cpu, true),
            order: vec![],
            opened: vec![],
            lines: vec![],
            places: HashMap::new(),
            chosen: None,
            foot: zero,
            scroll: zero,
            field: Default::default(),
            focus: false,
            caret: true,
            slow: vec![],
            start: None,
            services: None,
            menu: None,
            ask: None,
            note: (String::new(), zero),
        }
    }
    pub fn t(&self, sk: &'static str, en: &'static str) -> &'static str {
        if self.sk { sk } else { en }
    }
    fn page_name(&self, p: Page) -> &'static str {
        match p {
            Page::Programs => self.t("Procesy", "Processes"),
            Page::Load => self.t("Výkon", "Performance"),
            Page::Slow => self.t("Čo spomaľuje", "What's slow"),
            Page::Start => self.t("Spúšťanie", "Startup"),
            Page::Services => self.t("Služby", "Services"),
        }
    }
    pub fn item_name(&self, i: Item) -> &'static str {
        match i {
            Item::End => self.t("Ukončiť", "End"),
            Item::Close => self.t("Zavrieť okná", "Close windows"),
            Item::Restart => self.t("Reštartovať", "Restart"),
            Item::Hold(true) => self.t("Pozastaviť", "Suspend"),
            Item::Hold(false) => self.t("Pokračovať", "Resume"),
            Item::Calm(true) => self.t("Šetriaci režim", "Efficiency mode"),
            Item::Calm(false) => self.t("Vypnúť šetriaci režim", "Leave efficiency mode"),
            Item::Show => self.t("Ukázať súbor", "Show the file"),
            Item::Copy => self.t("Kopírovať cestu", "Copy the path"),
            Item::LookUp => self.t("Vyhľadať na webe", "Search the web"),
        }
    }
    fn item_icon(i: Item) -> &'static str {
        match i {
            Item::End => icons::CIRCLE_X,
            Item::Close => icons::APP_WINDOW,
            Item::Restart => icons::REFRESH_CW,
            Item::Hold(true) => icons::PAUSE,
            Item::Hold(false) => icons::PLAY,
            Item::Calm(_) => icons::LEAF,
            Item::Show => icons::FOLDER_OPEN,
            Item::Copy => icons::COPY,
            Item::LookUp => icons::GLOBE,
        }
    }

    pub fn group(&self, id: u64) -> Option<&Group> {
        self.now.groups.iter().find(|g| g.id == id)
    }
    /// The program and the processes that a row stands for.
    pub fn picked(&self, id: u64) -> Option<(&Group, Vec<Proc>)> {
        if let Some(g) = self.group(id) {
            return Some((g, g.procs.clone()));
        }
        self.now.groups.iter().find_map(|g| Some((g, vec![g.procs.iter().find(|p| p.pid as u64 == id)?.clone()])))
    }

    /// The rows by the present order; those of an open program follow it.
    pub fn arrange(&mut self) {
        let at: HashMap<u64, usize> = self.now.groups.iter().enumerate().map(|(n, g)| (g.id, n)).collect();
        self.lines.clear();
        for id in &self.order {
            let Some(n) = at.get(id).copied() else { continue };
            self.lines.push(Line { id: *id, group: n, proc: None });
            if self.opened.contains(id) && self.now.groups[n].procs.len() > 1 {
                self.lines.extend(self.now.groups[n].procs.iter().enumerate().map(|(k, p)| Line { id: p.pid as u64, group: n, proc: Some(k) }));
            }
        }
        let mut places = HashMap::new();
        let first = self.places.is_empty();
        let mut parent = 0.0;
        for (n, l) in self.lines.iter().enumerate() {
            let to = n as f32 * ROW;
            let mut p = self.places.get(&l.id).copied().unwrap_or_else(|| {
                // Processes unfold from under their program.
                let y = if l.proc.is_some() { parent } else { to };
                Place { y: Spring::at(y), a: Spring::at(first as u8 as f32) }
            });
            (p.y.to, p.a.to) = (to, 1.0);
            if l.proc.is_none() {
                parent = p.y.x;
            }
            places.insert(l.id, p);
        }
        self.places = places;
    }

    // --- Where everything is

    /// The part of the window that the present page fills under its bar.
    pub fn body(&self) -> Rect {
        let top = match self.page {
            Page::Programs => TOP + HEAD,
            _ => TOP,
        };
        [SIDE, top, self.w - SIDE, (self.h - top - FOOT * self.foot.x.clamp(0.0, 1.0)).max(1.0)]
    }
    /// How high the contents are.
    pub fn tall(&self) -> f32 {
        match self.page {
            Page::Programs => self.lines.len() as f32 * ROW + 12.0,
            Page::Load => 0.0,
            Page::Slow => 170.0 + self.slow.len() as f32 * 74.0,
            Page::Start => self.starts().len() as f32 * 50.0 + 20.0,
            Page::Services => self.shown_services().len() as f32 * 46.0 + 20.0,
        }
    }
    fn query(&self) -> String {
        self.field.string().trim().to_lowercase()
    }
    pub fn starts(&self) -> Vec<usize> {
        let q = self.query();
        self.start.iter().flatten().enumerate().filter(|(_, e)| q.is_empty() || e.name.to_lowercase().contains(&q) || e.file.to_lowercase().contains(&q)).map(|e| e.0).collect()
    }
    pub fn shown_services(&self) -> Vec<usize> {
        let q = self.query();
        self.services.iter().flatten().enumerate().filter(|(_, s)| q.is_empty() || s.name.to_lowercase().contains(&q) || s.key.to_lowercase().contains(&q)).map(|s| s.0).collect()
    }
    /// Columns from the right: what, and its left end and width.
    fn cols(&self) -> Vec<(Col, f32, f32)> {
        let mut x = self.w - PAD - 8.0;
        let mut v = vec![];
        let narrow = self.w < 940.0;
        for (c, w) in [(Col::Gpu, 76.0), (Col::Net, 88.0), (Col::Io, 92.0), (Col::Mem, 88.0), (Col::Cpu, 82.0)] {
            if c == Col::Net && !self.now.nets || c == Col::Io && narrow && self.now.nets {
                continue;
            }
            x -= w;
            v.push((c, x, w));
        }
        v.reverse();
        v
    }
    pub fn search(&self) -> Rect {
        [self.w - PAD - 190.0, 11.0, 190.0, 32.0]
    }
    fn searches(&self) -> bool {
        matches!(self.page, Page::Programs | Page::Start | Page::Services)
    }
    fn filters(&self) -> [Rect; 4] {
        let end = self.search()[0] - 12.0;
        let w = [54.0, 78.0, 78.0, 74.0];
        let mut x = end - w.iter().sum::<f32>();
        std::array::from_fn(|n| {
            x += w[n];
            [x - w[n], 11.0, w[n], 32.0]
        })
    }
    fn tiles(&self) -> [Rect; 5] {
        let w = (self.w - SIDE - 2.0 * PAD - 4.0 * GAP) / 5.0;
        std::array::from_fn(|n| [SIDE + PAD + n as f32 * (w + GAP), self.h - PAD - 104.0, w, 104.0])
    }
    fn card(&self, n: usize) -> Rect {
        [SIDE + PAD, TOP + 150.0 + n as f32 * 74.0 - self.scroll.x, self.w - SIDE - 2.0 * PAD, 66.0]
    }
    fn fix(&self, s: &Slow) -> Option<&'static str> {
        match s {
            Slow::Hung(_) => Some(self.t("Ukončiť", "End")),
            Slow::Busy(..) | Slow::Graphics(..) | Slow::Memory(_, Some(_)) => Some(self.t("Ukázať", "Show")),
            Slow::Start(_) => Some(self.t("Otvoriť", "Open")),
            _ => None,
        }
    }
    pub fn menu_rect(&self) -> Rect {
        let Some(m) = &self.menu else { return [0.0; 4] };
        let (w, h) = (212.0, m.items.len() as f32 * 32.0 + 12.0);
        [m.at.0.min(self.w - w - 8.0), m.at.1.min(self.h - h - 8.0), w, h]
    }
    fn sheet(&self) -> Rect {
        [(self.w - 420.0) / 2.0, (self.h - 168.0) / 2.0, 420.0, 168.0]
    }

    /// Everything that can be clicked, the uppermost first, and whether it is switched on.
    pub fn keys(&self) -> Vec<(Key, Rect, bool)> {
        let mut v = vec![];
        if self.ask.is_some() {
            let s = self.sheet();
            let w = (s[2] - 40.0 - GAP) / 2.0;
            v.push((Key::No, [s[0] + 20.0, s[1] + s[3] - 52.0, w, 34.0], false));
            v.push((Key::Yes, [s[0] + 20.0 + w + GAP, s[1] + s[3] - 52.0, w, 34.0], true));
            return v;
        }
        if let Some(m) = &self.menu {
            let r = self.menu_rect();
            v.extend((0..m.items.len()).map(|n| (Key::Menu(n), [r[0] + 6.0, r[1] + 6.0 + n as f32 * 32.0, r[2] - 12.0, 32.0], false)));
        }
        for (n, k) in [Key::Shut, Key::Min, Key::Max].into_iter().enumerate() {
            v.push((k, [12.0 + 20.0 * n as f32, 12.0, 16.0, 16.0], false));
        }
        for (n, p) in PAGES.into_iter().enumerate() {
            v.push((Key::Page(p), [10.0, row_at(n as f32), SIDE - 20.0, 30.0], self.page == p));
        }
        if !self.admin {
            v.push((Key::Elevate, [20.0, self.h - 56.0, SIDE - 40.0, 32.0], false));
        }
        if self.searches() {
            let s = self.search();
            if !self.field.string().is_empty() {
                v.push((Key::Clear, [s[0] + s[2] - 28.0, s[1] + 4.0, 24.0, 24.0], false));
            }
            v.push((Key::Search, s, self.focus));
        }
        let b = self.body();
        let clip = |r: Rect| (r[1] < b[1] + b[3] && r[1] + r[3] > b[1]).then(|| [r[0], r[1].max(b[1]), r[2], (r[1] + r[3]).min(b[1] + b[3]) - r[1].max(b[1])]);
        match self.page {
            Page::Programs => {
                v.extend(self.filters().into_iter().enumerate().map(|(n, r)| (Key::Filter(n), r, self.filter == n)));
                v.push((Key::Sort(Col::Name), [SIDE + PAD, TOP, 160.0, HEAD], self.sort.0 == Col::Name));
                v.extend(self.cols().into_iter().map(|(c, x, w)| (Key::Sort(c), [x, TOP, w, HEAD], self.sort.0 == c)));
                if self.chosen.is_some() {
                    let y = self.h - FOOT * self.foot.x + 13.0;
                    v.push((Key::End, [self.w - PAD - 104.0, y, 104.0, 32.0], true));
                    v.push((Key::More, [self.w - PAD - 104.0 - GAP - 40.0, y, 40.0, 32.0], false));
                }
                let from = (self.scroll.x / ROW).floor().max(0.0) as usize;
                for l in self.lines.iter().skip(from).take((b[3] / ROW) as usize + 2) {
                    let y = b[1] + 4.0 + self.places[&l.id].y.x - self.scroll.x;
                    if l.proc.is_none() && self.now.groups[l.group].procs.len() > 1 {
                        v.extend(clip([SIDE + PAD, y, 28.0, ROW]).map(|r| (Key::Open(l.id), r, self.opened.contains(&l.id))));
                    }
                    v.extend(clip([SIDE + 10.0, y, self.w - SIDE - 20.0, ROW]).map(|r| (Key::Row(l.id), r, self.chosen == Some(l.id))));
                }
            }
            Page::Load => v.extend(self.tiles().into_iter().enumerate().map(|(n, r)| (Key::Tile(n), r, self.tile == n))),
            Page::Slow => {
                for (n, s) in self.slow.iter().enumerate() {
                    if self.fix(s).is_some() {
                        let c = self.card(n);
                        v.extend(clip([c[0] + c[2] - 112.0, c[1] + 17.0, 98.0, 32.0]).map(|r| (Key::Fix(n), r, false)));
                    }
                }
            }
            Page::Start => {
                for (n, e) in self.starts().into_iter().enumerate() {
                    let it = &self.start.as_ref().unwrap()[e];
                    let y = b[1] + 6.0 + n as f32 * 50.0 - self.scroll.x;
                    if !it.locked {
                        v.extend(clip([self.w - PAD - 58.0, y + 12.0, SWITCH.0, SWITCH.1]).map(|r| (Key::Toggle(e), r, it.on)));
                    }
                }
            }
            Page::Services => {
                for (n, s) in self.shown_services().into_iter().enumerate() {
                    let it = &self.services.as_ref().unwrap()[s];
                    let y = b[1] + 6.0 + n as f32 * 46.0 - self.scroll.x;
                    if !it.busy && (!it.on || it.stoppable) {
                        v.extend(clip([self.w - PAD - 104.0, y + 8.0, 90.0, 30.0]).map(|r| (Key::Service(s), r, false)));
                    }
                }
            }
        }
        v
    }
    pub fn at(&self, p: (f32, f32)) -> Option<Key> {
        if self.menu.is_some() && inside(self.menu_rect(), p) || self.ask.is_some() {
            return self.keys().into_iter().find(|k| matches!(k.0, Key::Menu(_) | Key::Yes | Key::No) && inside(k.1, p)).map(|k| k.0);
        }
        self.keys().into_iter().find(|k| inside(k.1, p)).map(|k| k.0)
    }

    // --- Drawing

    fn ink(&self) -> [f32; 3] {
        [1.0 - self.light; 3]
    }
    /// The colour under menus and questions, which lie over writing.
    fn solid(&self) -> [f32; 3] {
        mix([0.165, 0.16, 0.20], [0.98, 0.98, 0.99], self.light)
    }

    pub fn draw(&self, i: &Ink, icon: &dyn Fn(&str) -> Option<ID2D1Bitmap1>) {
        let k = Kit { i, view: View { k: 1.0, x: 0.0, y: 0.0 }, c: self.ink(), a: 1.0 };
        i.view(k.view);
        // The same two halves as in our file manager: the sidebar is the clearer one.
        let l = self.light;
        i.g.rrect([0.0, 0.0, SIDE, self.h], 0.0, mix([0.0; 3], [0.08, 0.08, 0.14], l), 0.12 - 0.02 * l);
        i.g.rrect([0.0, 0.0, SIDE, self.h], 0.0, WHITE, 0.045 * (1.0 - l));
        i.g.rrect([SIDE, 0.0, self.w - SIDE, self.h], 0.0, mix([0.094, 0.094, 0.106], [0.955, 0.955, 0.97], l), 0.62 + 0.08 * l);
        i.g.rrect([SIDE - 1.0, 0.0, 1.0, self.h], 0.0, [0.0; 3], 0.35 - 0.26 * l);
        i.g.rrect([SIDE - 2.0, 0.0, 1.0, self.h], 0.0, WHITE, 0.07 + 0.23 * l);
        self.sidebar(&k);

        // The new page comes in from below, softly.
        let f = self.fresh.x.clamp(0.0, 1.0);
        let k = Kit { i, view: View { k: 1.0, x: 0.0, y: 14.0 * (1.0 - self.fresh.x) }, c: k.c, a: f };
        i.view(k.view);
        i.g.text(self.page_name(self.page), [SIDE + PAD + 4.0, 11.0, 240.0, 32.0], 15.0, 650, -1, k.c, 0.96 * f);
        match self.page {
            Page::Programs => self.programs(&k, icon),
            Page::Load => self.performance(&k),
            Page::Slow => self.slowness(&k, icon),
            Page::Start => self.startup(&k, icon),
            Page::Services => self.service_list(&k),
        }
        if self.searches() {
            self.find(&k);
        }
        i.view(View { k: 1.0, x: 0.0, y: 0.0 });
        self.over_all(i);
        // The light along the rim of the pane, on top of everything as in the file manager.
        if !self.plain && !self.large {
            i.g.rrect_line([0.35, 0.35, self.w - 0.7, self.h - 0.7], 7.65, 0.7, WHITE, 0.17 + 0.53 * l);
            i.g.rrect([8.0, 0.7, self.w - 16.0, 1.0], 0.5, WHITE, 0.16 + 0.44 * l);
        }
    }

    /// A flat card or field with a fine rim, lit from above.
    fn sheet_of(&self, i: &Ink, r: Rect, rad: f32, fill: f32, a: f32) {
        // In light colours cards are white on grey, but fields are darker than what they lie on.
        let white = self.light > 0.5 && fill < 0.08;
        i.g.rrect(r, rad, if white { WHITE } else { self.ink() }, if white { fill.min(0.065) * 9.0 } else { fill } * a);
        i.g.rrect_line([r[0] + 0.5, r[1] + 0.5, r[2] - 1.0, r[3] - 1.0], rad - 0.5, 1.0, self.ink(), 0.11 * a);
    }
    fn sidebar(&self, k: &Kit) {
        let (i, c) = (k.i, k.c);
        let near = [Key::Shut, Key::Min, Key::Max].iter().map(|b| self.feels.get(*b).hover.x).fold(0.0, f32::max);
        for (n, (key, rgb, sign)) in [(Key::Shut, [1.0, 0.37, 0.34], lucide::X), (Key::Min, [1.0, 0.74, 0.18], "M6 12h12"), (Key::Max, [0.16, 0.78, 0.25], lucide::PLUS)].into_iter().enumerate() {
            let (x, y) = (20.0 + 20.0 * n as f32, 20.0);
            let p = 1.0 - 0.12 * self.feels.get(key).press.x;
            i.g.rrect([x - 6.0 * p, y - 6.0 * p, 12.0 * p, 12.0 * p], 6.0 * p, rgb, 1.0);
            i.icon(sign, (x, y), 9.0, 1.3, [0.0; 3], 0.6 * near.clamp(0.0, 1.0));
        }
        i.g.text(self.t("Systém", "System"), [19.0, row_at(3.0) - 24.0, 120.0, 18.0], 11.5, 600, -1, c, 0.55);
        raised(i, [10.0, row_at(self.mark.x), SIDE - 20.0, 30.0], 9.0);
        for (n, p) in PAGES.into_iter().enumerate() {
            let y = row_at(n as f32);
            // The writing changes its colour as the mark glides under it.
            let on = (1.0 - (self.mark.x - n as f32).abs()).clamp(0.0, 1.0);
            let ink = mix(c, on_active(), on);
            let pic = match p {
                Page::Programs => icons::LAYERS,
                Page::Load => icons::ACTIVITY,
                Page::Slow => icons::GAUGE,
                Page::Start => icons::ROCKET,
                Page::Services => icons::COG,
            };
            i.icon(pic, (27.0, y + 15.0), 16.0, 1.8, ink, 0.92);
            i.g.text(self.page_name(p), [44.0, y, 118.0, 30.0], 13.0, if on > 0.5 { 600 } else { 400 }, -1, ink, 0.96);
            let note = match p {
                Page::Programs => self.now.processes.to_string(),
                Page::Slow if !self.slow.is_empty() => self.slow.len().to_string(),
                _ => String::new(),
            };
            i.g.text(&note, [SIDE - 70.0, y, 51.0, 30.0], 10.5, 500, 1, ink, 0.55);
        }
        // Small meters, so that the load is in sight from every page.
        let y = self.h - if self.admin { 116.0 } else { 172.0 };
        for (n, (name, v)) in [(self.t("Procesor", "Processor"), self.load.cpu), (self.t("Pamäť", "Memory"), self.load.ram), (self.t("Grafika", "Graphics"), self.load.gpu.unwrap_or(0.0))].into_iter().enumerate() {
            let y = y + 25.0 * n as f32;
            i.g.text(name, [20.0, y, 90.0, 14.0], 11.0, 400, -1, c, 0.62);
            i.g.text(&format!("{:.0} %", v * 100.0), [SIDE - 80.0, y, 60.0, 14.0], 11.0, 600, 1, c, 0.85);
            i.g.rrect([20.0, y + 16.0, SIDE - 40.0, 3.0], 1.5, c, 0.13);
            i.g.rrect([20.0, y + 16.0, ((SIDE - 40.0) * v).max(3.0), 3.0], 1.5, heat(v), 1.0);
        }
        if self.admin {
            i.icon(icons::SHIELD_CHECK, (27.0, self.h - 24.0), 14.0, 1.6, c, 0.6);
            i.g.text(self.t("S právami správcu", "Administrator"), [40.0, self.h - 34.0, 160.0, 20.0], 11.0, 400, -1, c, 0.6);
        } else {
            i.g.text(self.t("Obmedzená verzia", "Limited version"), [20.0, self.h - 82.0, SIDE - 40.0, 18.0], 11.0, 600, -1, c, 0.8);
            k.button([20.0, self.h - 56.0, SIDE - 40.0, 32.0], self.t("Zapnúť práva správcu", "Use administrator rights"), &self.feels.get(Key::Elevate));
        }
    }

    fn find(&self, k: &Kit) {
        let r = self.search();
        let text = !self.field.string().is_empty();
        self.sheet_of(k.i, r, 16.0, 0.0, k.a);
        // The magnifier is a part of the field, so the text begins behind it.
        self.field.draw(k.i, r, "", Look { ink: k.c, tint: active(), a: k.a, focus: self.focus, wrong: false, caret: self.caret });
        if !text {
            k.i.icon(lucide::SEARCH, (r[0] + 19.0, r[1] + 16.0), 14.0, 1.7, k.c, if self.focus { 0.0 } else { 0.5 } * k.a);
            k.i.g.text(self.t("Hľadať", "Search"), [r[0] + if self.focus { 12.0 } else { 33.0 }, r[1], 120.0, r[3]], SIZE, 400, -1, k.c, 0.42 * k.a);
        } else {
            k.bare([r[0] + r[2] - 28.0, r[1] + 4.0, 24.0, 24.0], lucide::X, 13.0, 1.8, &self.feels.get(Key::Clear));
        }
    }

    fn clipped(&self, k: &Kit, draw: impl FnOnce()) {
        let b = self.body();
        unsafe { k.i.g.d2d.PushAxisAlignedClip(&D2D_RECT_F { left: b[0], top: b[1], right: b[0] + b[2], bottom: b[1] + b[3] }, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
        draw();
        unsafe { k.i.g.d2d.PopAxisAlignedClip() };
        // Where in the list it is.
        let tall = self.tall();
        if tall > b[3] {
            let len = (b[3] * b[3] / tall).max(28.0);
            let y = b[1] + (b[3] - len) * (self.scroll.x / (tall - b[3])).clamp(0.0, 1.0);
            k.i.g.rrect([self.w - 7.0, y, 4.0, len], 2.0, k.c, 0.20 * k.a);
        }
    }

    fn programs(&self, k: &Kit, icon: &dyn Fn(&str) -> Option<ID2D1Bitmap1>) {
        let (i, c, a) = (k.i, k.c, k.a);
        let names = [self.t("Všetko", "All"), self.t("Aplikácie", "Apps"), self.t("Na pozadí", "Background"), "Windows"];
        let f = self.filters();
        let all = [f[0][0], f[0][1], f[3][0] + f[3][2] - f[0][0], 32.0];
        self.sheet_of(i, all, 16.0, 0.08, a);
        let (n, t) = (self.mark2.x.clamp(0.0, 2.999) as usize, self.mark2.x.clamp(0.0, 3.0));
        let t = t - n as f32;
        let (l, w) = (f[n][0] + (f[n + 1][0] - f[n][0]) * t, f[n][2] + (f[n + 1][2] - f[n][2]) * t);
        i.g.rrect([l + 2.0, 13.0, w - 4.0, 28.0], 14.0, mix([0.39, 0.39, 0.41], WHITE, self.light), a);
        i.g.rrect_line([l + 2.0, 13.0, w - 4.0, 28.0], 14.0, 0.6, c, 0.10 * a);
        for (n, r) in f.into_iter().enumerate() {
            let x = self.feels.get(Key::Filter(n));
            i.g.text(names[n], r, 11.5, if self.filter == n { 600 } else { 500 }, 0, c, (0.62 + 0.34 * x.on.x.max(x.hover.x)).min(0.96) * a);
        }

        let head = |col: Col, name: &str, r: Rect, side: i32| {
            let on = self.sort.0 == col;
            let h = self.feels.get(Key::Sort(col)).hover.x;
            i.g.text(name, r, 11.0, 600, side, c, (if on { 0.95 } else { 0.55 } + 0.3 * h).min(0.96) * a);
            if on {
                let w = i.g.text_width(name, 11.0, 600);
                let x = if side < 0 { r[0] + w + 9.0 } else { r[0] + r[2] - w - 9.0 };
                i.icon(if self.sort.1 { lucide::CHEVRON_DOWN } else { lucide::CHEVRON_UP }, (x, r[1] + r[3] / 2.0), 11.0, 2.0, c, 0.8 * a);
            }
        };
        head(Col::Name, self.t("Názov", "Name"), [SIDE + PAD + 30.0, TOP, 180.0, HEAD], -1);
        let cols = self.cols();
        for (col, x, w) in &cols {
            let name = match col {
                Col::Cpu => self.t("Procesor", "CPU"),
                Col::Mem => self.t("Pamäť", "Memory"),
                Col::Io => self.t("Disk", "Disk"),
                Col::Net => self.t("Sieť", "Network"),
                _ => self.t("Grafika", "GPU"),
            };
            head(*col, name, [*x, TOP, *w - 10.0, HEAD], 1);
        }
        i.g.rrect([SIDE, TOP + HEAD - 0.5, self.w - SIDE, 1.0], 0.0, c, 0.09 * a);

        let b = self.body();
        self.clipped(k, || {
            if self.lines.is_empty() && self.now.processes > 0 {
                i.g.text(self.t("Nič také nebeží", "Nothing like that is running"), [b[0], b[1] + 80.0, b[2], 24.0], 13.0, 500, 0, c, 0.5 * a);
            }
            let all = self.now.total.max(1) as f32;
            // Rows on their way past others are drawn first, so that they go under them.
            for (n, l) in self.lines.iter().enumerate() {
                let p = self.places[&l.id];
                let y = b[1] + 4.0 + p.y.x - self.scroll.x;
                if y > b[1] + b[3] || y + ROW < b[1] {
                    continue;
                }
                let g = &self.now.groups[l.group];
                let one = l.proc.map(|n| &g.procs[n]);
                let a = a * p.a.x.clamp(0.0, 1.0);
                let r = [SIDE + 10.0, y, self.w - SIDE - 20.0, ROW];
                let feel = self.feels.get(Key::Row(l.id));
                let chosen = self.chosen == Some(l.id);
                if n % 2 == 1 {
                    i.g.rrect(r, 8.0, c, 0.026 * a);
                }
                i.g.rrect(r, 8.0, c, 0.06 * feel.hover.x * a);
                let on = if chosen { feel.on.x.clamp(0.0, 1.0) } else { 0.0 };
                i.g.rrect(r, 8.0, active(), on * a);
                let c = mix(c, on_active(), on);
                let mid = y + ROW / 2.0;
                let left = SIDE + PAD;
                let room = cols[0].1 - left - 64.0;
                if let Some(p) = one {
                    let title = if p.wins.is_empty() { self.t("Proces", "Process") } else { self.t("Okno", "Window") };
                    i.g.rrect([left + 41.0, y - 2.0, 1.0, ROW + 4.0], 0.0, c, 0.12 * a);
                    i.g.text(&format!("{title} {}", p.pid), [left + 60.0, y, room, ROW], 12.0, 400, -1, c, 0.72 * a);
                } else {
                    if g.procs.len() > 1 {
                        let f = self.feels.get(Key::Open(l.id));
                        turned(i, k.view, (left + 14.0, mid), f.on.x * 90.0, c, (0.45 + 0.4 * f.hover.x) * a);
                    }
                    let box_ = [left + 30.0, mid - 11.0, 22.0, 22.0];
                    match icon(&g.path) {
                        Some(b) => i.picture(&b, box_, if g.asleep { 0.45 } else { 1.0 } * a),
                        None => i.icon(if g.kind == Kind::Windows { icons::COG } else { icons::APP_WINDOW }, (left + 41.0, mid), 17.0, 1.5, c, 0.5 * a),
                    }
                    let w = i.g.text_width(&g.name, 12.5, 500).min(room);
                    i.g.text(&g.name, [left + 62.0, y, room, ROW], 12.5, 500, -1, c, if g.asleep { 0.5 } else { 0.95 } * a);
                    let mut x = left + 62.0 + w + 8.0;
                    let end = cols[0].1 + 6.0;
                    if g.hung {
                        badge(i, &mut x, mid, end, self.t("neodpovedá", "not responding"), RED, a);
                    } else if g.asleep && g.kind != Kind::Windows {
                        badge(i, &mut x, mid, end, self.t("pozastavené", "suspended"), c, 0.6 * a);
                    }
                    if g.procs.len() > 1 {
                        badge(i, &mut x, mid, end, &g.procs.len().to_string(), c, 0.55 * a);
                    }
                }
                let (cpu, mem, io, net, gpu) = one.map_or((g.cpu, g.mem, g.io, g.net, g.gpu), |p| (p.cpu, p.mem, p.io, p.net, p.gpu));
                for (col, x, w) in &cols {
                    let (s, share) = match col {
                        Col::Cpu => (format!("{} %", number(cpu as f64, self.sk)), (cpu / 40.0).sqrt()),
                        Col::Mem => (bytes(mem as f64, self.sk), (mem as f32 / all * 5.0).sqrt()),
                        Col::Io => (format!("{}/s", bytes(io, self.sk)), (io as f32 / 1e8).sqrt()),
                        Col::Net => (format!("{}/s", bytes(net, self.sk)), (net as f32 / 1.2e7).sqrt()),
                        _ => (format!("{} %", number(gpu as f64, self.sk)), (gpu / 80.0).sqrt()),
                    };
                    let nothing = match col {
                        Col::Cpu => cpu < 0.05,
                        Col::Mem => mem == 0,
                        Col::Io => io < 1024.0,
                        Col::Net => net < 1.0,
                        _ => gpu < 0.05,
                    };
                    let cell = [*x + 4.0, y + 5.0, w - 8.0, ROW - 10.0];
                    if nothing {
                        i.g.text("–", [*x, y, w - 10.0, ROW], 12.0, 400, 1, c, 0.26 * a);
                    } else {
                        // The more it takes, the stronger its cell.
                        let s1 = share.clamp(0.0, 1.0);
                        i.g.rrect(cell, 7.0, mix(heat(s1), on_active(), on), (0.05 + 0.38 * s1 * s1 * (1.0 - 0.45 * on)) * a);
                        i.g.text(&s, [*x, y, w - 10.0, ROW], 12.0, if s1 > 0.6 { 600 } else { 400 }, 1, c, 0.92 * a);
                    }
                }
            }
        });
        // What can be done with the chosen one.
        if self.foot.x > 0.01 {
            let y = self.h - FOOT * self.foot.x;
            i.g.rrect([SIDE, y, self.w - SIDE, 1.0], 0.0, c, 0.09 * a);
            if let Some((g, ps)) = self.chosen.and_then(|id| self.picked(id)) {
                let one = ps.len() == 1;
                let name = if one { format!("{}  ·  {}", g.name, ps[0].pid) } else { g.name.clone() };
                i.g.text(&name, [SIDE + PAD + 6.0, y + 11.0, self.w - SIDE - 220.0, 18.0], 12.5, 600, -1, c, 0.95 * a);
                let what = if g.path.is_empty() { self.t("Súčasť Windowsu", "Part of Windows").to_string() } else { g.path.clone() };
                i.g.text(&what, [SIDE + PAD + 6.0, y + 29.0, self.w - SIDE - 220.0, 16.0], 11.0, 400, -1, c, 0.55 * a);
                let y = y + 13.0;
                let f = self.feels.get(Key::End);
                let r = [self.w - PAD - 104.0, y, 104.0, 32.0];
                i.view(pressed(r, &f).within(k.view));
                i.g.rrect(r, 16.0, mix(RED, WHITE, 0.10 * f.hover.x), 0.92 * a);
                i.g.rrect_line([r[0] + 0.5, r[1] + 0.5, r[2] - 1.0, r[3] - 1.0], 15.5, 1.0, WHITE, 0.22 * a);
                i.g.text(self.t("Ukončiť", "End"), r, 12.0, 600, 0, WHITE, a);
                let f = self.feels.get(Key::More);
                let r = [self.w - PAD - 104.0 - GAP - 40.0, y, 40.0, 32.0];
                i.view(pressed(r, &f).within(k.view));
                self.sheet_of(i, r, 16.0, 0.08 + 0.07 * f.hover.x, a);
                i.icon(icons::ELLIPSIS, (r[0] + 20.0, r[1] + 16.0), 16.0, 1.8, c, 0.9 * a);
                i.view(k.view);
            }
        }
    }

    fn performance(&self, k: &Kit) {
        let (i, c, a) = (k.i, k.c, k.a);
        let tiles = self.tiles();
        let (l, sk) = (&self.load, self.sk);
        let pc = |v: f32| format!("{:.0} %", v * 100.0);
        let rate = |v: f64| format!("{}/s", bytes(v, sk));
        let names = [self.t("Procesor", "Processor"), self.t("Pamäť", "Memory"), self.t("Grafika", "Graphics"), self.t("Disk", "Disk"), self.t("Sieť", "Network")];
        let pics = [icons::CPU, icons::MEMORY_STICK, icons::MONITOR, icons::HARD_DRIVE, icons::GLOBE];
        let values = [pc(l.cpu), pc(l.ram), l.gpu.map_or("–".into(), pc), pc(self.now.disk.busy), rate(l.down + l.up)];
        for (n, r) in tiles.into_iter().enumerate() {
            let f = self.feels.get(Key::Tile(n));
            let at = pressed(r, &f).within(k.view);
            i.view(at);
            self.sheet_of(i, r, 14.0, 0.065 + 0.04 * f.hover.x, a);
            i.g.rrect(r, 14.0, active(), 0.30 * f.on.x.clamp(0.0, 1.0) * a);
            i.g.rrect_line([r[0] + 0.75, r[1] + 0.75, r[2] - 1.5, r[3] - 1.5], 13.25, 1.5, active(), f.on.x * a);
            i.icon(pics[n], (r[0] + 20.0, r[1] + 20.0), 15.0, 1.6, c, 0.85 * a);
            i.g.text(names[n], [r[0] + 34.0, r[1] + 11.0, r[2] - 40.0, 18.0], 11.5, 500, -1, c, 0.7 * a);
            i.g.text(&values[n], [r[0] + 12.0, r[1] + 31.0, r[2] - 20.0, 24.0], 17.0, 600, -1, c, 0.96 * a);
            plot(i, [r[0] + 10.0, r[1] + 60.0, r[2] - 20.0, 34.0], &self.past[n], self.glide.x, active(), a, 1.4);
            i.view(k.view);
        }

        let n = self.tile;
        let r = [SIDE + PAD, TOP + 2.0, self.w - SIDE - 2.0 * PAD, tiles[0][1] - TOP - GAP - 2.0];
        self.sheet_of(i, r, 16.0, 0.065, a);
        let b = a * self.tiled.x.clamp(0.0, 1.0);
        let y = r[1] + 10.0 * (1.0 - self.tiled.x);
        i.g.text(names[n], [r[0] + 20.0, y + 14.0, 300.0, 22.0], 15.0, 600, -1, c, 0.95 * b);
        let sub = match n {
            0 => self.cpu_name.clone(),
            1 => bytes(self.now.total as f64, sk),
            2 => self.gpu_name.clone(),
            3 => format!("{} {}", self.t("Voľných", "Free"), bytes(l.disk_free as f64, sk)),
            _ => String::new(),
        };
        i.g.text(&sub, [r[0] + 20.0, y + 35.0, r[2] - 200.0, 18.0], 11.5, 400, -1, c, 0.58 * b);
        i.g.text(&values[n], [r[0] + r[2] - 240.0, y + 12.0, 220.0, 38.0], 28.0, 600, 1, c, 0.97 * b);

        let time = span(self.now.up, sk);
        let deg = |t: Option<f32>| t.map_or("–".to_string(), |t| format!("{t:.0} °C"));
        let facts: Vec<(&str, String)> = match n {
            0 => vec![
                (self.t("Takt", "Speed"), l.ghz.map_or("–".into(), |g| format!("{} GHz", number(g as f64, sk)))),
                (self.t("Teplota", "Temperature"), deg(l.cpu_temp)),
                (self.t("Procesy", "Processes"), self.now.processes.to_string()),
                (self.t("Vlákna", "Threads"), self.now.threads.to_string()),
                (self.t("Popisovače", "Handles"), self.now.handles.to_string()),
                (self.t("Zapnutý", "Up"), time),
            ],
            1 => vec![
                (self.t("Používa sa", "In use"), bytes(l.ram_used as f64, sk)),
                (self.t("Voľná", "Available"), bytes(self.now.total.saturating_sub(l.ram_used) as f64, sk)),
                (self.t("Vyrovnávacia", "Cached"), bytes(self.now.cached as f64, sk)),
                (self.t("Pridelená", "Committed"), format!("{} / {}", bytes(self.now.committed as f64, sk), bytes(self.now.limit as f64, sk))),
            ],
            2 => vec![(self.t("Teplota", "Temperature"), deg(l.gpu_temp)), (self.t("Vlastná pamäť", "Dedicated memory"), bytes(self.now.vram as f64, sk))],
            3 => vec![(self.t("Číta", "Reads"), rate(self.now.disk.read)), (self.t("Zapisuje", "Writes"), rate(self.now.disk.write)), (self.t("Zaplnený", "Full"), pc(l.disk))],
            _ => vec![(self.t("Sťahuje", "Down"), rate(l.down)), (self.t("Odosiela", "Up"), rate(l.up)), (self.t("Vrchol grafu", "Top of the graph"), rate(self.peak))],
        };
        let low = r[1] + r[3] - 54.0;
        let w = (r[2] - 40.0) / facts.len().max(4) as f32;
        for (m, (name, v)) in facts.iter().enumerate() {
            let x = r[0] + 20.0 + m as f32 * w;
            i.g.text(name, [x, low, w - 8.0, 16.0], 11.0, 400, -1, c, 0.55 * b);
            i.g.text(v, [x, low + 16.0, w - 8.0, 20.0], 13.0, 600, -1, c, 0.92 * b);
        }
        // Each core as a small column beside the graph of all of them.
        let cores = if n == 0 { self.now.cores.len().min(64) } else { 0 };
        let side = if cores > 0 { (cores as f32 * 9.0).clamp(60.0, 220.0) + 20.0 } else { 0.0 };
        let g = [r[0] + 20.0, r[1] + 70.0, r[2] - 40.0 - side, low - r[1] - 88.0];
        if g[3] > 30.0 {
            for q in 0..=4 {
                i.g.rrect([g[0], g[1] + g[3] * q as f32 / 4.0, g[2], 1.0], 0.0, c, 0.07 * a);
            }
            plot(i, g, &self.past[n], self.glide.x, active(), b, 2.0);
            let step = (side - 20.0) / cores.max(1) as f32;
            for (m, v) in self.now.cores.iter().take(cores).enumerate() {
                let (x, w) = (g[0] + g[2] + 20.0 + m as f32 * step, (step - 3.0).max(2.0));
                i.g.rrect([x, g[1], w, g[3]], w.min(6.0) / 2.0, c, 0.07 * b);
                let h = (g[3] * v).max(2.0);
                i.g.rrect([x, g[1] + g[3] - h, w, h], w.min(6.0) / 2.0, heat(*v), 0.95 * b);
            }
        }
    }

    fn slowness(&self, k: &Kit, icon: &dyn Fn(&str) -> Option<ID2D1Bitmap1>) {
        let (i, c, a) = (k.i, k.c, k.a);
        self.clipped(k, || {
            let y = TOP - self.scroll.x;
            let bad = self.slow.iter().any(|s| matches!(s, Slow::Hung(_) | Slow::Memory(..) | Slow::Hot(_)));
            let (tone, pic) = if self.slow.is_empty() { (GREEN, icons::CIRCLE_CHECK) } else if bad { (RED, icons::TRIANGLE_ALERT) } else { (AMBER, icons::GAUGE) };
            let r = [SIDE + PAD, y + 8.0, self.w - SIDE - 2.0 * PAD, 124.0];
            self.sheet_of(i, r, 16.0, 0.065, a);
            i.g.rrect(r, 16.0, tone, 0.10 * a);
            i.g.rrect([SIDE + PAD + 26.0, y + 42.0, 56.0, 56.0], 28.0, tone, 0.22 * a);
            i.icon(pic, (SIDE + PAD + 54.0, y + 70.0), 27.0, 1.7, tone, a);
            let title = match self.slow.len() {
                0 => self.t("Počítač nič nespomaľuje", "Nothing slows the PC down").to_string(),
                1 => self.t("Našla sa jedna vec", "One thing was found").to_string(),
                n if self.sk && n < 5 => format!("Našli sa {n} veci"),
                n if self.sk => format!("Našlo sa {n} vecí"),
                n => format!("{n} things were found"),
            };
            i.g.text(&title, [SIDE + PAD + 104.0, y + 45.0, 500.0, 26.0], 18.0, 600, -1, c, 0.96 * a);
            i.g.text(self.t("Sleduje sa posledných 10 sekúnd, kým je okno otvorené.", "Watches the last 10 seconds while the window is open."), [SIDE + PAD + 104.0, y + 72.0, 560.0, 20.0], 12.0, 400, -1, c, 0.6 * a);
            for (n, s) in self.slow.iter().enumerate() {
                let r = self.card(n);
                self.sheet_of(i, r, 14.0, 0.065, a);
                let name = |g: &u64| self.group(*g).map_or(String::new(), |g| g.name.clone());
                let (pic, title, note, who) = match s {
                    Slow::Hung(g) => (icons::CIRCLE_X, format!("{} {}", name(g), self.t("neodpovedá", "is not responding")), self.t("Môže sa ešte spamätať. Neuložená práca sa ukončením stratí.", "It may still recover. Ending it loses unsaved work.").into(), Some(*g)),
                    Slow::Busy(g, v) => (icons::CPU, format!("{} {}", name(g), self.t("zaťažuje procesor", "loads the processor")), format!("{} {v:.0} %", self.t("V priemere", "On average")), Some(*g)),
                    Slow::Graphics(g, v) => (icons::MONITOR, format!("{} {}", name(g), self.t("zaťažuje grafiku", "loads the graphics card")), format!("{} {v:.0} %", self.t("V priemere", "On average")), Some(*g)),
                    Slow::Memory(v, g) => (icons::MEMORY_STICK, format!("{} {v:.0} %", self.t("Pamäť je plná na", "Memory is full to")), g.as_ref().map_or(String::new(), |g| format!("{} {}, {}", self.t("Najviac má", "Most is used by"), name(g), bytes(self.group(*g).map_or(0, |g| g.mem) as f64, self.sk))), *g),
                    Slow::Room(b) => (icons::HARD_DRIVE, self.t("Na disku s Windowsom je málo miesta", "The Windows drive is nearly full").into(), format!("{} {}", self.t("Voľných ostáva", "Left:"), bytes(*b as f64, self.sk)), None),
                    Slow::Hot(t) => (icons::THERMOMETER, format!("{} {t:.0} °C", self.t("Procesor má", "The processor is at")), self.t("Pri vysokej teplote sa sám spomaľuje.", "It slows itself down when hot.").into(), None),
                    Slow::Start(n) => (icons::ROCKET, format!("{} {n}", self.t("Programy, ktoré sa spúšťajú s Windowsom:", "Programs that start with Windows:")), self.t("Predlžujú zapnutie počítača.", "They make the PC take longer to start.").into(), None),
                };
                let at = (r[0] + 33.0, r[1] + 33.0);
                match who.and_then(|g| icon(&self.group(g)?.path)) {
                    Some(b) => i.picture(&b, [at.0 - 15.0, at.1 - 15.0, 30.0, 30.0], a),
                    None => i.icon(pic, at, 21.0, 1.6, c, 0.85 * a),
                }
                i.g.text(&title, [r[0] + 64.0, r[1] + 13.0, r[2] - 190.0, 20.0], 13.0, 600, -1, c, 0.95 * a);
                i.g.text(&note, [r[0] + 64.0, r[1] + 33.0, r[2] - 190.0, 18.0], 11.5, 400, -1, c, 0.6 * a);
                if let Some(t) = self.fix(s) {
                    self.plain(k, [r[0] + r[2] - 112.0, r[1] + 17.0, 98.0, 32.0], t, Key::Fix(n), a);
                }
            }
        });
    }
    /// A grey button in a list that scrolls; there can be more of them than pieces of glass.
    fn plain(&self, k: &Kit, r: Rect, name: &str, key: Key, a: f32) {
        let f = self.feels.get(key);
        k.i.view(pressed(r, &f).within(k.view));
        k.i.g.rrect(r, r[3] / 2.0, k.c, (0.11 + 0.08 * f.hover.x) * a);
        k.i.g.text(name, r, 12.0, 600, 0, k.c, 0.92 * a);
        k.i.view(k.view);
    }

    fn waiting(&self, k: &Kit) {
        let b = self.body();
        k.i.g.text(self.t("Načítava sa…", "Reading…"), [b[0], b[1] + 80.0, b[2], 24.0], 13.0, 500, 0, k.c, 0.5 * k.a);
    }
    fn startup(&self, k: &Kit, icon: &dyn Fn(&str) -> Option<ID2D1Bitmap1>) {
        let (i, c, a) = (k.i, k.c, k.a);
        let Some(all) = &self.start else { return self.waiting(k) };
        let b = self.body();
        self.clipped(k, || {
            if all.is_empty() {
                i.g.text(self.t("S Windowsom sa nič nespúšťa", "Nothing starts with Windows"), [b[0], b[1] + 80.0, b[2], 24.0], 13.0, 500, 0, c, 0.5 * a);
            }
            for (n, e) in self.starts().into_iter().enumerate() {
                let it = &all[e];
                let y = b[1] + 6.0 + n as f32 * 50.0 - self.scroll.x;
                if y > b[1] + b[3] || y + 50.0 < b[1] {
                    continue;
                }
                let r = [SIDE + 10.0, y, self.w - SIDE - 20.0, 46.0];
                i.g.rrect(r, 11.0, c, 0.045 * a);
                let on = if it.on { 1.0 } else { 0.55 };
                match icon(&it.file) {
                    Some(b) => i.picture(&b, [r[0] + 14.0, y + 10.0, 26.0, 26.0], on * a),
                    None => i.icon(icons::APP_WINDOW, (r[0] + 27.0, y + 23.0), 19.0, 1.5, c, 0.5 * a),
                }
                let room = r[2] - 250.0;
                i.g.text(&it.name, [r[0] + 54.0, y + 6.0, room, 18.0], 12.5, 500, -1, c, 0.95 * on * a);
                let mut x = r[0] + 54.0 + i.g.text_width(&it.name, 12.5, 500).min(room) + 8.0;
                if it.missing {
                    badge(i, &mut x, y + 15.0, r[0] + r[2] - 90.0, self.t("už neexistuje", "no longer exists"), AMBER, a);
                }
                i.g.text(&it.file, [r[0] + 54.0, y + 23.0, room, 16.0], 10.5, 400, -1, c, 0.45 * a);
                if it.running && (it.cpu >= 0.1 || it.memory_mb > 0) {
                    i.g.text(&bytes(it.memory_mb as f64 * 1048576.0, self.sk), [r[0] + r[2] - 170.0, y, 90.0, 46.0], 11.5, 400, 1, c, 0.6 * a);
                }
                if it.locked {
                    i.icon(lucide::LOCK, (self.w - PAD - 36.0, y + 23.0), 15.0, 1.6, c, 0.4 * a);
                } else {
                    // Without the bubble of glass, which would stay in place while the list scrolls out of sight.
                    k.switch([self.w - PAD - 58.0, y + 10.0, SWITCH.0, SWITCH.1], &self.feels.get(Key::Toggle(e)));
                }
            }
        });
    }
    fn service_list(&self, k: &Kit) {
        let (i, c, a) = (k.i, k.c, k.a);
        let Some(all) = &self.services else { return self.waiting(k) };
        let b = self.body();
        self.clipped(k, || {
            for (n, s) in self.shown_services().into_iter().enumerate() {
                let it = &all[s];
                let y = b[1] + 6.0 + n as f32 * 46.0 - self.scroll.x;
                if y > b[1] + b[3] || y + 46.0 < b[1] {
                    continue;
                }
                let r = [SIDE + 10.0, y, self.w - SIDE - 20.0, 42.0];
                i.g.rrect(r, 11.0, c, 0.045 * a);
                i.g.rrect([r[0] + 16.0, y + 17.0, 8.0, 8.0], 4.0, if it.busy { AMBER } else if it.on { GREEN } else { c }, if it.on || it.busy { 1.0 } else { 0.25 } * a);
                let w = r[2] - 220.0;
                i.g.text(&it.name, [r[0] + 38.0, y + 4.0, w, 18.0], 12.5, 500, -1, c, if it.on { 0.95 } else { 0.62 } * a);
                let note = if it.pid != 0 { format!("{}  ·  {}", it.key, it.pid) } else { it.key.clone() };
                i.g.text(&note, [r[0] + 38.0, y + 21.0, w, 16.0], 10.5, 400, -1, c, 0.45 * a);
                if !it.busy && (!it.on || it.stoppable) {
                    self.plain(k, [self.w - PAD - 104.0, y + 6.0, 90.0, 30.0], if it.on { self.t("Zastaviť", "Stop") } else { self.t("Spustiť", "Start") }, Key::Service(s), a);
                }
            }
        });
    }

    /// Menus, questions and notes.
    fn over_all(&self, i: &Ink) {
        let (c, solid) = (self.ink(), self.solid());
        if let Some(m) = &self.menu {
            let r = self.menu_rect();
            let a = (m.open.x * 1.5).clamp(0.0, 1.0);
            i.view(View::around(0.92 + 0.08 * m.open.x, (r[0] + 10.0, r[1] + 10.0)));
            shadow(i, r, 13.0, a);
            i.g.rrect(r, 13.0, solid, 0.985 * a);
            i.g.rrect_line([r[0] + 0.5, r[1] + 0.5, r[2] - 1.0, r[3] - 1.0], 12.5, 1.0, c, 0.13 * a);
            for (n, it) in m.items.iter().enumerate() {
                let q = [r[0] + 6.0, r[1] + 6.0 + n as f32 * 32.0, r[2] - 12.0, 32.0];
                let h = self.feels.get(Key::Menu(n)).hover.x;
                i.g.rrect(q, 8.0, active(), 0.95 * h * a);
                let ink = mix(if matches!(it, Item::End) { RED } else { c }, on_active(), h);
                i.icon(Ui::item_icon(*it), (q[0] + 18.0, q[1] + 16.0), 15.0, 1.6, ink, 0.9 * a);
                i.g.text(self.item_name(*it), [q[0] + 36.0, q[1], q[2] - 44.0, 32.0], 12.5, 500, -1, ink, 0.96 * a);
            }
            i.view(View { k: 1.0, x: 0.0, y: 0.0 });
        }
        if let Some((name, open)) = &self.ask {
            let (r, a) = (self.sheet(), open.x.clamp(0.0, 1.0));
            i.g.rrect([-40.0, -40.0, self.w + 80.0, self.h + 80.0], 0.0, [0.0; 3], 0.38 * a);
            i.view(View::around(0.92 + 0.08 * open.x, (self.w / 2.0, self.h / 2.0)));
            shadow(i, r, 20.0, a);
            i.g.rrect(r, 20.0, solid, a);
            i.g.rrect_line([r[0] + 0.5, r[1] + 0.5, r[2] - 1.0, r[3] - 1.0], 19.5, 1.0, c, 0.13 * a);
            i.g.text(&format!("{} {name}?", self.t("Ukončiť proces", "End")), [r[0] + 20.0, r[1] + 22.0, r[2] - 40.0, 24.0], 15.0, 600, 0, c, 0.96 * a);
            i.g.text(self.t("Je to súčasť Windowsu.", "It is a part of Windows."), [r[0] + 20.0, r[1] + 52.0, r[2] - 40.0, 18.0], 12.0, 400, 0, c, 0.65 * a);
            i.g.text(self.t("Niečo môže prestať fungovať až do reštartu.", "Something may stop working until a restart."), [r[0] + 20.0, r[1] + 70.0, r[2] - 40.0, 18.0], 12.0, 400, 0, c, 0.65 * a);
            for (key, q, main) in self.keys() {
                let f = self.feels.get(key);
                i.g.rrect(q, 17.0, if main { RED } else { c }, if main { 0.9 + 0.1 * f.hover.x } else { 0.12 + 0.08 * f.hover.x } * a);
                i.g.text(if main { self.t("Ukončiť", "End") } else { self.t("Zrušiť", "Cancel") }, q, 12.5, 600, 0, if main { WHITE } else { c }, 0.96 * a);
            }
            i.view(View { k: 1.0, x: 0.0, y: 0.0 });
        }
        let (text, on) = &self.note;
        if on.x > 0.01 {
            let w = (i.g.text_width(text, 12.5, 500) + 36.0).min(self.w - SIDE - 40.0);
            let r = [SIDE + (self.w - SIDE - w) / 2.0, self.h - 52.0 - FOOT * self.foot.x + 24.0 * (1.0 - on.x), w, 36.0];
            let a = on.x.clamp(0.0, 1.0);
            shadow(i, r, 18.0, a);
            i.g.rrect(r, 18.0, solid, 0.985 * a);
            i.g.rrect_line([r[0] + 0.5, r[1] + 0.5, r[2] - 1.0, r[3] - 1.0], 17.5, 1.0, c, 0.13 * a);
            i.g.text(text, [r[0] + 14.0, r[1], r[2] - 28.0, 36.0], 12.5, 500, 0, c, 0.95 * a);
        }
    }
}

/// The mark of the chosen row in the sidebar: light on its upper half, a rim and a glow under it.
fn raised(i: &Ink, r: Rect, rad: f32) {
    for n in 1..=6 {
        let d = n as f32 * 1.6;
        i.g.rrect([r[0] - d, r[1] - d + 4.0, r[2] + 2.0 * d, r[3] + 2.0 * d], rad + d, active(), 0.055);
    }
    i.g.rrect(r, rad, active(), 1.0);
    // Laid over each other, narrow steps make a gradient.
    for n in 0..9 {
        i.g.rrect([r[0], r[1], r[2], r[3] * (0.66 - 0.05 * n as f32)], rad.min(r[3] * (0.33 - 0.025 * n as f32)), WHITE, 0.022);
    }
    i.g.rrect_line([r[0] + 0.5, r[1] + 0.5, r[2] - 1.0, r[3] - 1.0], rad - 0.5, 1.0, WHITE, 0.24);
}
/// From the accent colour to amber and red the closer it is to the whole.
fn heat(v: f32) -> [f32; 3] {
    if v < 0.9 { mix(active(), AMBER, (v - 0.84) * 25.0) } else { mix(AMBER, RED, (v - 0.92) * 33.0) }
}
fn shadow(i: &Ink, r: Rect, rad: f32, a: f32) {
    for n in 1..=8 {
        let d = n as f32 * 2.0;
        i.g.rrect([r[0] - d, r[1] - d + 4.0, r[2] + 2.0 * d, r[3] + 2.0 * d], rad + d, [0.0; 3], 0.032 * a);
    }
}
fn badge(i: &Ink, x: &mut f32, mid: f32, end: f32, s: &str, rgb: [f32; 3], a: f32) {
    let w = i.g.text_width(s, 10.0, 600) + 12.0;
    if *x + w > end {
        return;
    }
    i.g.rrect([*x, mid - 8.0, w, 16.0], 8.0, rgb, 0.18 * a);
    i.g.text(s, [*x, mid - 8.0, w, 16.0], 10.0, 600, 0, rgb, a);
    *x += w + 5.0;
}
/// The arrow of a program that opens, turned by so many degrees.
fn turned(i: &Ink, view: View, at: (f32, f32), deg: f32, c: [f32; 3], a: f32) {
    let (s, q) = (i.s, deg.to_radians());
    let p = |x: f32, y: f32| Vector2 { X: at.0 + x * q.cos() - y * q.sin(), Y: at.1 + x * q.sin() + y * q.cos() };
    i.view(view);
    unsafe {
        let _ = s;
        i.g.d2d.DrawLine(p(-2.0, -4.0), p(2.0, 0.0), i.g.paint(c, a), 1.6, None);
        i.g.d2d.DrawLine(p(2.0, 0.0), p(-2.0, 4.0), i.g.paint(c, a), 1.6, None);
    }
}

/// A line over a fading area. `v` is 0..1, the newest last; `glide` moves it by one step to the right.
fn plot(i: &Ink, r: Rect, v: &[f32], glide: f32, rgb: [f32; 3], a: f32, line: f32) {
    if v.len() < 2 || a <= 0.004 {
        return;
    }
    let step = r[2] / (PAST - 2) as f32;
    let at = |n: usize| Vector2 { X: r[0] + r[2] - (v.len() - 1 - n) as f32 * step + glide.clamp(0.0, 1.0) * step, Y: r[1] + r[3] * (1.0 - v[n].clamp(0.0, 1.0)) };
    let go = || -> windows::core::Result<()> {
        unsafe {
            let f = i.g.d2d.GetFactory()?;
            let path = |area: bool| -> windows::core::Result<ID2D1PathGeometry> {
                let g = f.CreatePathGeometry()?;
                let s = g.Open()?;
                let first = at(0);
                s.BeginFigure(if area { Vector2 { X: first.X, Y: r[1] + r[3] } } else { first }, if area { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
                if area {
                    s.AddLine(first);
                }
                for n in 1..v.len() {
                    let (p, q) = (at(n - 1), at(n));
                    let m = (p.X + q.X) / 2.0;
                    s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: Vector2 { X: m, Y: p.Y }, point2: Vector2 { X: m, Y: q.Y }, point3: q });
                }
                if area {
                    s.AddLine(Vector2 { X: at(v.len() - 1).X, Y: r[1] + r[3] });
                }
                s.EndFigure(if area { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
                s.Close()?;
                Ok(g)
            };
            let d = &i.g.d2d;
            d.PushAxisAlignedClip(&D2D_RECT_F { left: r[0], top: r[1] - 2.0, right: r[0] + r[2], bottom: r[1] + r[3] + 1.0 }, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            let c = |a: f32| D2D1_COLOR_F { r: rgb[0], g: rgb[1], b: rgb[2], a };
            let stops = d.CreateGradientStopCollection(&[D2D1_GRADIENT_STOP { position: 0.0, color: c(0.42 * a) }, D2D1_GRADIENT_STOP { position: 1.0, color: c(0.04 * a) }], D2D1_COLOR_SPACE_SRGB, D2D1_COLOR_SPACE_SRGB, D2D1_BUFFER_PRECISION_8BPC_UNORM, D2D1_EXTEND_MODE_CLAMP, D2D1_COLOR_INTERPOLATION_MODE_STRAIGHT);
            if let Ok(stops) = stops {
                let b = d.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { X: 0.0, Y: r[1] }, endPoint: Vector2 { X: 0.0, Y: r[1] + r[3] } }, None, &stops)?;
                d.FillGeometry(&path(true)?, &b, None);
            } else {
                d.FillGeometry(&path(true)?, i.g.paint(rgb, 0.2 * a), None);
            }
            d.DrawGeometry(&path(false)?, i.g.paint(rgb, a), line, None);
            d.PopAxisAlignedClip();
        }
        Ok(())
    };
    let _ = go();
}

/// Glass past every edge of the window, as Windows rounds and shades it.
pub fn shape(w: f32, h: f32) -> Shape {
    Shape { rect: [-40.0, -40.0, w + 80.0, h + 80.0], r: 0.0, attached: false, alpha: 1.0, tint: 0.0 }
}
/// What lies behind the glass: always the same blue and violet of our own, whatever the wallpaper is. The same gradients
/// as `#wall` in the file manager's `style.css` (`../ui/DESIGN.md`). `plain` is the look without glass. BGRA.
pub fn background(plain: bool, w: u32, h: u32, light: bool) -> Vec<u8> {
    let mut out = vec![255u8; (w * h * 4) as usize];
    if plain {
        let base = if light { [246, 244, 244] } else { [30, 27, 27] };
        out.chunks_exact_mut(4).for_each(|p| p[..3].copy_from_slice(&base));
        return out;
    }
    let rgb = |c: u32| [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32];
    let (corner, shine) = if light { (rgb(0xc3ddf4), (0.40, 0.24)) } else { (rgb(0x123b68), (0.055, 0.035)) };
    let base: &[(f32, [f32; 3])] = if light {
        &[(0.0, rgb(0xd5c8f3)), (0.60, rgb(0xccd3f6))]
    } else {
        &[(0.0, rgb(0x43248c)), (0.24, rgb(0x3b278e)), (0.70, rgb(0x1e328e))]
    };
    let (fw, fh) = (w as f32, h as f32);
    // Where a point lies along a CSS linear-gradient, from 0 to 1.
    let along = |deg: f32| {
        let (s, c) = deg.to_radians().sin_cos();
        let len = (fw * s).abs() + (fh * c).abs();
        move |x: f32, y: f32| ((x - fw / 2.0) * s - (y - fh / 2.0) * c) / len + 0.5
    };
    let (sheen, slope) = (along(118.0), along(100.0));
    let colour = |x: f32, y: f32| -> [u8; 3] {
        let t = slope(x, y);
        let mut c = base[base.len() - 1].1;
        if t <= base[0].0 {
            c = base[0].1;
        } else if let Some(s) = base.windows(2).find(|s| t < s[1].0) {
            c = mix(s[0].1, s[1].1, (t - s[0].0) / (s[1].0 - s[0].0));
        }
        if !light {
            c = mix(c, [10.0, 4.0, 20.0], 0.3 * ((y / fh - 0.45) / 0.55).max(0.0));
        }
        let far = ((x - fw) / (1.2 * fw)).hypot((y - fh) / (1.3 * fh));
        c = mix(c, corner, (1.0 - far / 0.70).max(0.0));
        let t = sheen(x, y);
        c = mix(c, [255.0; 3], shine.0 * (1.0 - t / 0.26).clamp(0.0, 1.0) + shine.1 * ((t - 0.72) / 0.28).clamp(0.0, 1.0));
        [(c[2] + 0.5) as u8, (c[1] + 0.5) as u8, (c[0] + 0.5) as u8]
    };
    // One colour for four by four pixels is enough for something this soft, and quick while the window is sized.
    let line = w as usize * 4;
    for (j, rows) in out.chunks_mut(line * 4).enumerate() {
        let (first, rest) = rows.split_at_mut(line);
        for (n, four) in first.chunks_mut(16).enumerate() {
            let c = colour(n as f32 * 4.0 + 2.0, j as f32 * 4.0 + 2.0);
            four.chunks_exact_mut(4).for_each(|p| p[..3].copy_from_slice(&c));
        }
        rest.chunks_exact_mut(line).for_each(|r| r.copy_from_slice(first));
    }
    out
}
