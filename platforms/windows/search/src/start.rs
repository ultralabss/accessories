//! The Windows look: a first page like Start's, results with filters and details beside them.
use super::*;
use crate::{files::Kind, view::Pane};
use pages::line;

/// Between the box and the dock, or the edge of the screen.
pub const GAP: f32 = 12.0;
/// What a group shows before the rest of it.
const FEW: usize = 4;
const TABS: [(&str, &str); 7] = [("Všetko", "All"), ("Aplikácie", "Apps"), ("Dokumenty", "Documents"), ("Web", "Web"), ("Nastavenia", "Settings"), ("Priečinky", "Folders"), ("Fotky", "Photos")];

pub struct State {
    /// All programs by name instead of in groups.
    pub list: bool,
    /// The power button shows all it has.
    pub unfolded: bool,
    pub tab: usize,
    pub tab_over: Option<usize>,
    /// The row under the pointer; the selected one is the one with details.
    pub hot: Option<usize>,
    pub pane: Option<Pane>,
    pub part: Option<usize>,
    pub shown: Spring,
    user: (String, String),
}
impl State {
    fn file() -> PathBuf {
        data_dir().join("search-view.txt")
    }
    pub fn load() -> State {
        let list = std::fs::read_to_string(Self::file()).is_ok_and(|s| s.trim() == "list");
        State { list, unfolded: false, tab: 0, tab_over: None, hot: None, pane: None, part: None, shown: Spring::at(1.0), user: user() }
    }
    pub fn resort(&mut self) {
        self.list ^= true;
        if let Err(e) = std::fs::write(Self::file(), if self.list { "list" } else { "groups" }) {
            log(&format!("search-view: {e}"));
        }
    }
}

/// The user's name as Windows shows it, and the file with their picture.
fn user() -> (String, String) {
    use windows::Win32::Security::Authentication::Identity::*;
    let mut b = [0u16; 128];
    let mut n = b.len() as u32;
    let long = unsafe { GetUserNameExW(NameDisplay, Some(PWSTR(b.as_mut_ptr())), &mut n) };
    let name = if long && n > 0 { String::from_utf16_lossy(&b[..n as usize]) } else { std::env::var("USERNAME").unwrap_or_default() };
    let dir = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Windows\AccountPictures");
    let from = sid().and_then(|s| windows_registry::LOCAL_MACHINE.open(format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\AccountPicture\Users\{s}")).ok()).and_then(|k| ["Image96", "Image192", "Image64"].iter().find_map(|n| k.get_string(n).ok()));
    let any = || std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "jpg" || e == "png" || e == "bmp")).map(|p| p.to_string_lossy().to_string());
    (name.trim_matches('\0').into(), from.or_else(any).unwrap_or_default())
}
fn sid() -> Option<String> {
    use windows::Win32::Security::{Authorization::ConvertSidToStringSidW, *};
    unsafe {
        let mut t = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).ok()?;
        // Aligned as the structure in it wants.
        let mut b = [0u64; 32];
        let mut n = 0;
        let r = GetTokenInformation(t, TokenUser, Some(b.as_mut_ptr() as _), size_of_val(&b) as u32, &mut n);
        let _ = CloseHandle(t);
        r.ok()?;
        let mut s = PWSTR::null();
        ConvertSidToStringSidW((*(b.as_ptr() as *const TOKEN_USER)).User.Sid, &mut s).ok()?;
        let out = s.to_string().ok();
        let _ = LocalFree(Some(HLOCAL(s.0 as _)));
        out
    }
}

/// The part of the monitor above the dock.
pub fn above_dock(m: RECT, work: RECT) -> RECT {
    let mut r = RECT { left: m.left, right: m.right, ..work };
    unsafe {
        let mut d = RECT::default();
        if let Ok(h) = FindWindowW(w!("UltraBar"), w!("Ultra Dock Row")) {
            if IsWindowVisible(h).as_bool() && GetWindowRect(h, &mut d).is_ok() && width(d) > height(d) && d.left < m.right && d.right > m.left && d.top > m.top + height(m) / 2 && d.bottom <= m.bottom + 2 {
                r.bottom = r.bottom.min(d.top);
            }
        }
    }
    r
}
/// Size, visibility and how far below its place the box is on its way.
pub fn pose(x: f32, open: bool) -> (f32, f32, f32) {
    let far = if open { MARGIN - 6.0 } else { 20.0 };
    (1.0, (x * if open { 1.8 } else { 1.0 }).clamp(0.0, 1.0), far * (1.0 - x))
}
/// Reads a picture file, unless it is a giant one.
pub fn decode(file: &str, key: String, slot: apps::IconSlot, owner: HWND) {
    let (file, owner) = (file.to_string(), owner.0 as isize);
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let small = std::fs::metadata(&file).is_ok_and(|m| m.len() < 60 << 20);
        if let Some(px) = small.then(|| std::fs::read(&file).ok()).flatten().and_then(|b| gfx::decode_pixels(&b, Some(320)).ok()) {
            slot.lock().unwrap().push((key, px));
            let _ = PostMessageW(Some(HWND(owner as _)), WM_ICON, WPARAM(0), LPARAM(0));
        }
        CoUninitialize();
    });
}

/// Programs by group, the ones in front as they come. Empty groups are left out.
fn grouped<'a>(l: &[&'a Program]) -> Vec<(usize, Vec<&'a Program>)> {
    let mut g: Vec<(usize, Vec<&Program>)> = (0..=groups::OTHER).map(|n| (n, vec![])).collect();
    for p in l {
        g[groups::of(p)].1.push(p);
    }
    g.retain(|g| !g.1.is_empty());
    g
}
/// The letter under which a name stands in the list.
fn letter(folded: &str) -> String {
    folded.chars().next().filter(|c| c.is_alphabetic()).map_or("#".into(), |c| c.to_uppercase().to_string())
}

impl App {
    fn bottom(&self, l: Layout) -> Layout {
        let left = Item { name: self.win.user.0.clone(), detail: String::new(), pic: Pic::Shell(format!("photo:{}", self.win.user.1)), act: Do::Page("ms-settings:yourinfo".into()) };
        let mut right = vec![Item { name: t("Nastavenia Windowsu", "Windows Settings").into(), detail: String::new(), pic: Pic::Line(icons::SETTINGS), act: Do::Page("ms-settings:".into()) }];
        if self.win.unfolded {
            right.extend(power_items()[..5].iter().map(power_item));
        }
        right.push(Item { name: if self.win.unfolded { t("Zavrieť", "Close") } else { t("Napájanie", "Power") }.into(), detail: String::new(), pic: Pic::Line(if self.win.unfolded { icons::CROSS } else { icons::POWER }), act: Do::Unfold });
        self.foot(l, left, right)
    }
    pub fn start_page(&self) -> Layout {
        let sort = Item { name: if self.win.list { t("Zobraziť: Zoznam", "View: List") } else { t("Zobraziť: Kategórie", "View: Category") }.into(), detail: String::new(), pic: Pic::Line(""), act: Do::Sort };
        let w = self.surf.ink.as_ref().map_or(130.0, |i| i.g.text_width(&sort.name, 12.5, 500)) + 46.0;
        let (mut some, mut all) = (vec![], vec![]);
        if self.win.list {
            for p in self.programs.iter().filter(|p| !p.minor()) {
                let l = letter(&p.folded);
                if all.last().is_none_or(|a: &(String, Vec<Item>)| a.0 != l) {
                    all.push((l, vec![]));
                }
                all.last_mut().unwrap().1.push(self.program_item(p));
            }
        } else {
            for (n, l) in grouped(&self.ranked()) {
                let name = groups::name(n);
                // One place left over would be a waste for a button.
                let first = if l.len() > FEW { FEW - 1 } else { FEW };
                let mut items: Vec<Item> = l.iter().take(first).map(|p| self.program_item(p)).collect();
                if l.len() > FEW {
                    items.push(Item { name: t(name.0, name.1).into(), detail: String::new(), pic: Pic::Many(l[first..].iter().take(4).map(|p| p.open()).collect()), act: Do::Group(n) });
                }
                some.push((t(name.0, name.1).to_string(), items));
            }
        }
        self.bottom(Layout::start(self.favourites(), t("Všetky aplikácie", "All apps"), (sort, w), some, all))
    }
    pub fn group_page(&self, n: usize) -> Layout {
        let name = groups::name(n);
        let l = self.ranked().into_iter().filter(|p| groups::of(p) == n).map(|p| self.program_item(p)).collect();
        self.bottom(Layout::default().panel(t(name.0, name.1), l))
    }

    /// Which files the chosen filter wants.
    pub fn kind(&self) -> Kind {
        match self.win.tab {
            2 => Kind::Docs,
            5 => Kind::Folders,
            6 => Kind::Photos,
            _ => Kind::All,
        }
    }
    pub fn filter(&mut self, n: usize) {
        if n != self.win.tab {
            self.dir = if n < self.win.tab { -1.0 } else { 1.0 };
            self.win.tab = n;
            self.win.part = None;
            self.inquire();
            self.fill(false);
        }
    }
    #[allow(clippy::type_complexity)]
    pub fn split_results(&self, first: Vec<Item>, mut snips: Vec<(i32, Item)>, mut list: Vec<(i32, Item)>, mut wins: Vec<(i32, Item)>, mut pages: Vec<(i32, Item)>, mut others: Vec<(i32, Item)>, docs: Vec<(i32, Item)>, mut web: Vec<Item>) -> Layout {
        let tab = self.win.tab;
        let mut files: [Vec<(i32, Item)>; 3] = Default::default();
        for d in docs {
            let Do::File(p) = &d.1.act else { continue };
            // Folders share one picture.
            let dir = matches!(&d.1.pic, Pic::Shell(k) if self.endings.get("\\") == Some(k));
            files[if dir { 1 } else if files::photo(&p.to_string_lossy().to_lowercase()) { 2 } else { 0 }].push(d);
        }
        let [mut docs, mut dirs, mut photos] = files;
        for (n, l) in [(1, &mut list), (0, &mut wins), (4, &mut pages), (0, &mut others), (0, &mut snips), (2, &mut docs), (5, &mut dirs), (6, &mut photos)] {
            if tab != 0 && tab != n {
                l.clear();
            }
        }
        if tab != 0 && tab != 3 {
            web.clear();
        }
        let mut first = if tab == 0 || tab == 3 { first } else { vec![] };
        if tab == 3 {
            first.retain(|i| matches!(i.act, Do::Link(_)));
        }
        let mut top = None;
        if let Some(l) = [&mut list, &mut wins, &mut pages, &mut others, &mut snips, &mut docs, &mut dirs, &mut photos].into_iter().filter(|l| !l.is_empty()).max_by_key(|l| l[0].0) {
            top = Some(l.remove(0).1);
        }
        first.extend(top);
        if first.is_empty() {
            first.append(&mut web);
        }
        let rest = if first.is_empty() { vec![] } else { first.split_off(1) };
        let part = |name: (&'static str, &'static str), to: usize, few: usize, l: Vec<(i32, Item)>, most: usize| {
            let count = if l.len() >= most { format!("{}+", l.len()) } else { l.len().to_string() };
            // On its own filter a heading has nowhere to lead.
            let to = (tab == 0 && to > 0).then_some(to);
            (t(name.0, name.1), count, to, l.into_iter().map(|i| i.1).take(if tab == 0 { few } else { 60 }).collect::<Vec<_>>())
        };
        let parts = vec![
            ("", String::new(), None, rest),
            part(TABS[1], 1, 4, list, 999),
            part(("Textové skratky", "Text shortcuts"), 0, 3, snips, 999),
            part(("Okná", "Windows"), 0, 3, wins, 999),
            part(TABS[4], 4, 3, pages, 999),
            part(("Pripojenia", "Connections"), 0, 3, others, 999),
            part(TABS[2], 2, 4, docs, 25),
            part(TABS[5], 5, 3, dirs, 25),
            part(TABS[6], 6, 3, photos, 25),
            ("Web", String::new(), None, web),
        ];
        let names = TABS.map(|n| t(n.0, n.1));
        let width = |s: &str| self.surf.ink.as_ref().map_or(60.0, |i| i.g.text_width(s, 12.5, 600));
        Layout::split((t("Najlepšia zhoda", "Best match"), first), parts).filters(&names, width)
    }

    /// Details of the selected result.
    pub fn detail(&mut self) {
        let item = self.sel.filter(|_| self.l.split_up()).and_then(|s| self.l.cells.get(s)).filter(|c| c.form != view::Form::Section).map(|c| c.item.clone());
        if item.is_none() {
            (self.win.pane, self.win.part) = (None, None);
            return;
        }
        let item = item.unwrap();
        if self.win.pane.as_ref().is_some_and(|p| p.item.act == item.act) {
            return;
        }
        // Pictures of files are large, only one is kept.
        let own = format!("photo:{}", self.win.user.1);
        let keep = |k: &str| !k.starts_with("photo:") || k == own;
        self.pics.retain(|k, _| keep(k));
        self.wanted.borrow_mut().retain(|k| keep(k));
        self.surf.keep(keep);
        self.win.pane = Some(self.describe(item));
        self.win.part = None;
        self.win.shown = Spring { x: 0.0, v: 0.0, to: 1.0 };
    }
    fn describe(&mut self, mut item: Item) -> Pane {
        use std::os::windows::fs::MetadataExt;
        let mut facts = vec![];
        let mut fact = |a: &'static str, b: &'static str, v: String| facts.push((t(a, b).to_string(), v));
        let again = |name: &str, icon, side: bool| (Item { name: name.into(), detail: String::new(), pic: Pic::Line(icon), act: item.act.clone() }, side);
        let mut photo = false;
        let mut parts = match &item.act {
            Do::Program(_) | Do::Run(..) => vec![again(t("Otvoriť", "Open"), icons::OPEN, false), again(t("Spustiť ako správca", "Run as administrator"), icons::SHIELD, true)],
            Do::File(p) => {
                let name = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
                let mut parts = vec![again(t("Otvoriť", "Open"), icons::OPEN, false)];
                if let Ok(m) = p.metadata() {
                    if m.is_dir() {
                        parts.push((line(t("Prezrieť tu", "Browse here"), "", lucide::SEARCH, Do::Dir(p.clone())), false));
                    } else {
                        fact("Veľkosť", "Size", pages::size(m.len()));
                        photo = ["jpg", "jpeg", "png", "bmp", "gif", "webp"].iter().any(|e| name.ends_with(&format!(".{e}")));
                    }
                    fact("Zmenené", "Modified", pages::date(m.last_write_time()));
                }
                fact("Umiestnenie", "Location", item.detail.clone());
                parts.push(again(t("Ukázať v priečinku", "Show in folder"), icons::FOLDER, true));
                parts.push((line(t("Kopírovať cestu", "Copy path"), "", icons::COPY, Do::Copy(p.to_string_lossy().into())), false));
                parts
            }
            Do::Window(_) => vec![again(t("Prejsť do okna", "Switch to it"), icons::OPEN, false), again(t("Zavrieť okno", "Close it"), icons::CROSS, true)],
            Do::Web(_) => vec![again(t("Hľadať v prehliadači", "Search in the browser"), icons::OPEN, false)],
            Do::Snip(_) => vec![again(t("Vložiť", "Paste"), icons::OPEN, false), again(t("Upraviť", "Edit"), lucide::PENCIL, true)],
            Do::Copy(_) => vec![again(t("Kopírovať", "Copy"), icons::COPY, false)],
            Do::Power(_) | Do::Service(..) | Do::EmptyBin => vec![again(&item.name, icons::OPEN, false)],
            _ => vec![again(t("Otvoriť", "Open"), icons::OPEN, false)],
        };
        if matches!(&item.act, Do::Program(p) if p.ends_with("Microsoft.Windows.Explorer")) {
            for f in self.places.folders.clone() {
                let i = self.folder_item(&f);
                parts.push((Item { pic: Pic::Line(icons::FOLDER), ..i }, false));
            }
        }
        if let (true, Do::File(p)) = (photo, &item.act) {
            item.pic = Pic::Shell(format!("photo:{}", p.display()));
        }
        Pane { item, parts, facts, photo }
    }
    fn part(&mut self, n: usize) {
        let Some((item, side)) = self.win.pane.as_ref().and_then(|p| p.parts.get(n)).cloned() else { return };
        if self.win.part != Some(n) {
            (self.win.part, self.armed) = (Some(n), None);
        }
        self.act(item, side);
    }

    /// Keys that mean something else among results with details. True if it was one.
    pub fn split_key(&mut self, k: VIRTUAL_KEY, ctrl: bool, shift: bool) -> bool {
        if !self.l.split_up() {
            return false;
        }
        let n = self.win.pane.as_ref().map_or(0, |p| p.parts.len());
        let at = self.win.part;
        let to = match (k, at) {
            (VK_TAB, _) if ctrl => {
                self.filter((self.win.tab + if shift { TABS.len() - 1 } else { 1 }) % TABS.len());
                return true;
            }
            (VK_RIGHT, None) if !shift && !ctrl && n > 0 && self.field.caret == self.field.text.len() && self.field.caret == self.field.anchor => Some(0),
            (VK_RIGHT, Some(p)) => Some(p),
            (VK_LEFT | VK_ESCAPE, Some(_)) => None,
            (VK_DOWN, Some(p)) => Some((p + 1).min(n - 1)),
            (VK_UP, Some(p)) => Some(p.saturating_sub(1)),
            (VK_RETURN, Some(p)) => {
                self.part(p);
                return true;
            }
            _ => return false,
        };
        (self.win.part, self.armed) = (to, None);
        true
    }
    /// What the pointer is over, beside cells that get selected by it.
    pub fn hover(&mut self, p: (f32, f32)) {
        let tab = self.l.tab_at(p);
        let (mut hot, mut part) = (None, self.win.part);
        if self.l.split_up() {
            hot = self.l.at(p, self.scroll.x, self.most()).map(|h| h.0);
            part = self.win.pane.as_ref().and_then(|q| q.at(p));
            // The keys may have chosen one while the pointer rests elsewhere.
            if part.is_none() && p.0 < W / 2.0 {
                part = self.win.part;
            }
        }
        if part != self.win.part {
            self.armed = None;
        }
        if (tab, hot, part) != (self.win.tab_over, self.win.hot, self.win.part) {
            (self.win.tab_over, self.win.hot, self.win.part) = (tab, hot, part);
            self.surf.dirty = true;
        }
    }
    /// A hand over what can be clicked, a text cursor over the field.
    pub fn shape(&self, p: (f32, f32)) {
        let tool = view::tool_at(p);
        let hand = tool.is_some_and(|n| n != view::LATER) || self.win.tab_over.is_some() || self.l.at(p, self.scroll.x, self.most()).is_some() || self.win.pane.as_ref().is_some_and(|q| self.l.split_up() && q.at(p).is_some());
        let field = tool.is_none() && p.0 >= 0.0 && p.0 < W && p.1 >= 0.0 && p.1 < view::FIELD;
        pointer::shape(if hand { IDC_HAND } else if field { IDC_IBEAM } else { IDC_ARROW });
    }
    /// A click in the Windows look's own parts. True if it was one.
    pub fn split_click(&mut self, p: (f32, f32), right: bool) -> bool {
        if let Some(n) = self.l.tab_at(p) {
            if n == 0 { self.turn(Page::Home, true) } else { self.filter(n - 1) }
            return true;
        }
        if !self.l.split_up() {
            return false;
        }
        if let Some(n) = self.win.pane.as_ref().and_then(|q| q.at(p)) {
            self.part(n);
        } else if let Some((i, side)) = self.l.at(p, self.scroll.x, self.most()) {
            // The arrow at the end of a row and the right button only show its details.
            let only = (side || right) && self.l.cells[i].form != view::Form::Section;
            self.select(i, false);
            if !only {
                self.go(i, false);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(n: usize) -> Item {
        line(&n.to_string(), "", icons::FILE, Do::Copy(n.to_string()))
    }

    #[test]
    fn points_find_filters_rows_and_details() {
        let l = Layout::split(("Best", vec![row(0)]), vec![("Apps", "9".into(), Some(1), vec![row(1), row(2)])]).filters(&["All", "Apps"], |_| 30.0).still();
        assert_eq!(l.height(2000.0), view::FIELD + view::TALL);
        assert_eq!((l.tab_at((20.0, view::FIELD + 10.0)), l.tab_at((60.0, view::FIELD + 10.0)), l.tab_at((60.0, view::FIELD + 60.0))), (Some(0), Some(1), None));
        let kinds: Vec<_> = l.cells.iter().map(|c| l.at((c.rect[0] + 20.0, view::FIELD + l.top + c.rect[1] + 10.0), 0.0, 2000.0).unwrap()).collect();
        assert_eq!(kinds, [(0, false), (1, false), (2, false), (3, false)]);
        let c = &l.cells[2];
        assert_eq!(l.at((c.rect[0] + c.rect[2] - 10.0, view::FIELD + l.top + c.rect[1] + 10.0), 0.0, 2000.0), Some((2, true)));
        // Beside the list there is no row.
        assert_eq!(l.at((500.0, view::FIELD + l.top + c.rect[1]), 0.0, 2000.0), None);
        let p = Pane { item: row(0), parts: vec![(row(1), false), (row(2), true)], facts: vec![], photo: false };
        let hits: Vec<_> = (0..700).filter_map(|y| p.at((500.0, y as f32))).collect();
        assert_eq!((hits.iter().filter(|h| **h == 0).count(), hits.iter().filter(|h| **h == 1).count()), (36, 36));
        assert_eq!(p.at((100.0, 300.0)), None);
    }

    #[test]
    fn the_first_page_fits_every_group() {
        let many = |n: usize| (0..n).map(row).collect::<Vec<_>>();
        let l = Layout::start(many(14), "All", (row(99), 150.0), (0..10).map(|n| (n.to_string(), many(4))).collect(), vec![]).still();
        for (i, c) in l.cells.iter().enumerate() {
            assert!(c.rect[0] >= 0.0 && c.rect[0] + c.rect[2] <= W && c.rect[1] + c.rect[3] <= l.body, "{i}");
            for d in &l.cells[..i] {
                let (a, b) = (c.rect, d.rect);
                assert!(a[0] + 0.01 >= b[0] + b[2] || b[0] + 0.01 >= a[0] + a[2] || a[1] + 0.01 >= b[1] + b[3] || b[1] + 0.01 >= a[1] + a[3], "{i}");
            }
        }
        assert_eq!((letter("ableton"), letter("7-zip")), ("A".to_string(), "#".to_string()));
    }

    #[test]
    fn the_box_stays_above_the_dock() {
        let m = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        let r = above_dock(m, RECT { left: 80, top: 44, right: 1920, bottom: 1000 });
        assert_eq!((r.left, r.top, r.right, r.bottom), (0, 44, 1920, 1000));
    }
}
