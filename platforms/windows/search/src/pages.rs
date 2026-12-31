//! The contents of the box beside programs: Store, folders, clipboard, services, load; and what
//! else can be typed: commands, addresses, the registry, time.
use super::*;
use crate::{vault::Kind, tools::Place};

/// One thing in a folder.
#[derive(Clone, PartialEq)]
pub struct Thing {
    pub path: PathBuf,
    pub dir: bool,
    size: u64,
    time: u64,
}
/// Contents of a folder: folders by name, then files from the newest.
pub fn folder(p: &Path) -> Vec<Thing> {
    use std::os::windows::fs::MetadataExt;
    let mut l: Vec<Thing> = std::fs::read_dir(p)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            // Hidden and system ones.
            (m.file_attributes() & 0x6 == 0).then(|| Thing { path: e.path(), dir: m.is_dir(), size: m.len(), time: m.last_write_time() })
        })
        .collect();
    l.sort_by_cached_key(|t| (!t.dir, if t.dir { 0 } else { u64::MAX - t.time }, if t.dir { find::fold(&t.path.file_name().unwrap_or_default().to_string_lossy()) } else { String::new() }));
    l.truncate(500);
    l
}
/// Quick places with the user's files, and disks with free and whole size.
#[derive(Default, Clone, PartialEq)]
pub struct Places {
    pub folders: Vec<PathBuf>,
    disks: Vec<(String, u64, u64)>,
}
impl Places {
    pub fn has(&self, p: &Path) -> bool {
        self.folders.iter().any(|f| f == p)
    }
}
pub fn places() -> Places {
    use windows::Win32::Storage::FileSystem::*;
    let known = [FOLDERID_Desktop, FOLDERID_Downloads, FOLDERID_Documents, FOLDERID_Pictures, FOLDERID_Music, FOLDERID_Videos];
    let folders = known
        .iter()
        .filter_map(|id| unsafe {
            let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as _));
            s.map(PathBuf::from)
        })
        .collect();
    let disks = ('A'..='Z')
        .map(|c| format!("{c}:\\"))
        .filter_map(|d| {
            let h = HSTRING::from(&d);
            match unsafe { GetDriveTypeW(&h) } {
                // Fixed and removable; asking a network one for its size could take long.
                2 | 3 => {
                    let (mut free, mut all) = (0, 0);
                    // Fails for a card reader without a card.
                    unsafe { GetDiskFreeSpaceExW(&h, Some(&mut free), Some(&mut all), None) }.ok()?;
                    Some((d, free, all))
                }
                4 => Some((d, 0, 0)),
                _ => None,
            }
        })
        .collect();
    Places { folders, disks }
}

pub fn size(b: u64) -> String {
    let (mut v, mut n) = (b as f64, 0);
    while v >= 1000.0 && n < 4 {
        v /= 1024.0;
        n += 1;
    }
    let s = if n == 0 || v >= 10.0 { format!("{v:.0}") } else { format!("{v:.1}") };
    format!("{} {}", if slovak() { s.replace('.', ",") } else { s }, ["B", "kB", "MB", "GB", "TB"][n])
}
pub fn date(ticks: u64) -> String {
    use windows::Win32::{Storage::FileSystem::FileTimeToLocalFileTime, System::Time::FileTimeToSystemTime};
    let f = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let (mut l, mut s) = (FILETIME::default(), SYSTEMTIME::default());
    unsafe {
        let _ = FileTimeToLocalFileTime(&f, &mut l);
        let _ = FileTimeToSystemTime(&l, &mut s);
    }
    format!("{}. {}. {}", s.wDay, s.wMonth, s.wYear)
}
/// `ms` since 1970.
fn ago(ms: u64) -> String {
    match clips::now().saturating_sub(ms) / 1000 {
        0..60 => t_("pred chvíľou", "just now").into(),
        s @ 60..3600 => if slovak() { format!("pred {} min", s / 60) } else { format!("{} min ago", s / 60) },
        s @ 3600..43200 => if slovak() { format!("pred {} h", s / 3600) } else { format!("{} h ago", s / 3600) },
        _ => date((ms + 11_644_473_600_000) * 10_000),
    }
}
use super::t as t_;

pub fn letters(n: u32) -> String {
    format!("{n} {}", if slovak() { match n { 1 => "znak", 2..=4 => "znaky", _ => "znakov" } } else if n == 1 { "character" } else { "characters" })
}

/// Asks the Store's catalogue once typing has stopped; of several questions the last one counts.
pub fn shopper(owner: isize, rx: Receiver<String>, board: Board) {
    while let Ok(mut q) = rx.recv() {
        while let Ok(next) = rx.recv_timeout(Duration::from_millis(450)) {
            q = next;
        }
        let r = tools::winget(&q);
        if let Err(e) = &r {
            log(&format!("winget: {e}"));
        }
        board.lock().unwrap().store = Some((q, r.ok()));
        let _ = unsafe { PostMessageW(Some(HWND(owner as _)), WM_NEWS, WPARAM(0), LPARAM(0)) };
    }
}

pub fn line(name: &str, detail: &str, icon: &'static str, act: Do) -> Item {
    Item { name: name.into(), detail: detail.into(), pic: Pic::Line(icon), act }
}
/// Pages that can be found by typing.
fn doors() -> [(Page, &'static str, &'static str, &'static str, &'static str); 6] {
    [
        (Page::Clip, icons::CLIPBOARD, "História schránky", "Clipboard history", "clipboard kopirovane skopirovane"),
        (Page::Snips, icons::TEXT, "Textové skratky", "Text shortcuts", "snippets sablony skratka frazy nova skratka"),
        (Page::Store, icons::STORE, "Obchod", "Store", "microsoft store winget instalovat install"),
        (Page::Files(None), icons::FILES, "Súbory", "Files", "priecinky folders disky"),
        (Page::Services, icons::SERVER, "Služby Windowsu", "Windows services", "services"),
        (Page::Load, icons::CPU, "Výkon počítača", "Performance", "procesor pamat cpu ram disk monitor"),
    ]
}

/// What the first characters ask for, and the rest.
#[derive(PartialEq, Debug, Clone, Copy)]
pub enum Mode {
    All,
    Run,
    Web,
    Settings,
    Sum,
    Windows,
    Registry,
}
pub fn mode(s: &str) -> (Mode, &str) {
    let s = s.trim_start();
    let m = match s.chars().next() {
        Some('>') => Mode::Run,
        Some('?') => Mode::Web,
        Some('$') => Mode::Settings,
        Some('=') => Mode::Sum,
        Some('<') => Mode::Windows,
        Some('h' | 'H') if s.split_once('\\').is_some_and(|(r, _)| ["HKCU", "HKLM", "HKCR", "HKU", "HKEY_CURRENT_USER", "HKEY_LOCAL_MACHINE", "HKEY_CLASSES_ROOT", "HKEY_USERS"].iter().any(|k| r.eq_ignore_ascii_case(k))) => return (Mode::Registry, s),
        _ => return (Mode::All, s),
    };
    (m, s[1..].trim_start_matches('?').trim())
}
/// An address as people type it.
pub fn address(s: &str) -> Option<String> {
    if s.contains(char::is_whitespace) {
        return None;
    }
    if ["http://", "https://"].iter().any(|p| s.len() > p.len() && s.to_lowercase().starts_with(p)) {
        return Some(s.into());
    }
    let host = s.split(['/', '?', '#']).next()?.split(':').next()?;
    let (name, end) = host.rsplit_once('.')?;
    let ends = ["com", "sk", "cz", "eu", "net", "org", "io", "dev", "gg", "tv", "app", "ai", "co", "info", "de", "at", "pl", "hu", "uk", "us", "me", "xyz", "online", "shop"];
    let ok = !name.is_empty() && host.chars().all(|c| c.is_alphanumeric() || ".-".contains(c)) && (ends.contains(&end.to_lowercase().as_str()) || host.starts_with("www."));
    ok.then(|| format!("https://{s}"))
}

impl App {
    pub fn doors(&self, q: &str) -> Vec<(i32, Item)> {
        let mut l: Vec<(i32, Item)> = doors().into_iter().filter_map(|d| Some((by_name(q, d.2, d.3).max(find::score(q, d.4).map(|s| s - 100))? - 40, line(t(d.2, d.3), t("Otvoriť tu", "Open here"), d.1, Do::Go(d.0))))).collect();
        if let Some(s) = by_name(q, "Vyprázdniť Kôš", "Empty Recycle Bin").max(by_name(q, "Kôš", "Recycle Bin")) {
            l.push((s - 40, line(t("Kôš", "Recycle Bin"), t("Priečinok", "Folder"), icons::TRASH, Do::Link("shell:RecycleBinFolder".into()))));
            l.push((s - 45, line(t("Vyprázdniť Kôš", "Empty Recycle Bin"), t("Počítač", "Computer"), icons::TRASH, Do::EmptyBin)));
        }
        l
    }
    pub fn window_items(&self, q: &str) -> Vec<(i32, Item)> {
        self.windows
            .iter()
            .filter_map(|(h, title, exe)| {
                let stem = Path::new(exe).file_stem().unwrap_or_default().to_string_lossy();
                let s = if q.is_empty() { 0 } else { find::score(q, &find::fold(title)).max(find::score(q, &find::fold(&stem)))? };
                Some((s - 30, Item { name: title.clone(), detail: format!("{} · {}", t("Otvorené okno", "Open window"), stem), pic: Pic::Shell(exe.clone()), act: Do::Window(*h) }))
            })
            .collect()
    }
    pub fn time_items(&self, q: &str) -> Vec<Item> {
        let n = tools::now();
        let copy = |s: String, d: &str, i| line(&s.clone(), d, i, Do::Copy(s));
        let any = |l: &[&str]| q.len() > 1 && l.iter().any(|w| w.starts_with(q));
        let mut l = vec![];
        if any(&["cas", "time", "hodiny", "clock"]) {
            l.push(copy(format!("{}:{:02}", n[4], n[5]), t("Teraz · Enter skopíruje", "Now · Enter copies"), icons::CLOCK));
        }
        if any(&["datum", "date", "dnes", "today", "den"]) {
            l.push(copy(format!("{}. {}. {}", n[2], n[1], n[0]), t("Dnes · Enter skopíruje", "Today · Enter copies"), icons::CALENDAR));
            l.push(copy(format!("{}-{:02}-{:02}", n[0], n[1], n[2]), t("Dnes v tvare ISO · Enter skopíruje", "Today, ISO · Enter copies"), icons::CALENDAR));
        }
        if any(&["tyzden", "week"]) {
            let w = tools::week(n);
            l.push(copy(if slovak() { format!("{w}. týždeň") } else { format!("Week {w}") }, t("Tento týždeň · Enter skopíruje", "This week · Enter copies"), icons::CALENDAR));
        }
        l
    }
    /// Terminal profiles and computers connected to before.
    pub fn place_items(&self, q: &str) -> Vec<(i32, Item)> {
        let mut l: Vec<(i32, Item)> = vec![];
        for (name, id) in &self.terminals {
            if let Some(s) = find::score(q, &find::fold(name)) {
                l.push((s - 70, line(name, t("Profil Terminálu", "Terminal profile"), icons::TERMINAL, Do::Run("wt.exe".into(), format!("-p \"{id}\"")))));
            }
        }
        for h in &self.remotes {
            if let Some(s) = find::score(q, &find::fold(h)) {
                l.push((s - 70, line(h, t("Vzdialená plocha", "Remote Desktop"), icons::MONITOR, Do::Run("mstsc.exe".into(), format!("/v:{h}")))));
            }
        }
        if let Some(h) = self.field.string().trim().strip_prefix("rdp ").map(str::trim).filter(|h| tools::host(h)) {
            l.push((900, line(h, t("Vzdialená plocha", "Remote Desktop"), icons::MONITOR, Do::Run("mstsc.exe".into(), format!("/v:{h}")))));
        }
        l
    }
    pub fn run_items(&self, s: &str) -> Vec<Item> {
        if s.is_empty() {
            return vec![];
        }
        let (exe, args) = tools::command(s);
        vec![
            line(s, t("Spustiť príkaz", "Run command"), icons::PLAY, Do::Run(exe, args)),
            line(s, t("Spustiť v príkazovom riadku", "Run in a console"), icons::TERMINAL, Do::Run("cmd.exe".into(), format!("/k {s}"))),
        ]
    }
    pub fn registry_layout(&self, s: &str) -> Layout {
        let Some(Place { path, keys, values }) = tools::registry(s) else { return Layout::default() };
        let first = line(&path, t("Otvoriť v Editore registrov", "Open in Registry Editor"), icons::KEY, Do::Registry(path.clone()));
        let keys = keys.iter().map(|k| line(k, "", icons::FILES, Do::Type(format!("{path}\\{k}\\")))).collect();
        let values = values.into_iter().map(|(n, v)| line(if n.is_empty() { t("(predvolené)", "(default)") } else { &n }, &v, icons::FILE, Do::Copy(v.clone()))).collect();
        Layout::list(vec![("", vec![first]), (t("Kľúče", "Keys"), keys), (t("Hodnoty · Enter skopíruje", "Values · Enter copies"), values)])
    }

    pub fn width(&self, i: &Item) -> f32 {
        self.surf.ink.as_ref().map_or(140.0, |k| k.g.text_width(&i.name, 13.0, 500) + 48.0)
    }
    pub fn foot(&self, l: Layout, left: Item, right: Vec<Item>) -> Layout {
        let w = self.width(&left);
        l.footer((left, w), right)
    }
    pub fn folder_item(&mut self, p: &Path) -> Item {
        let mut i = self.file_item(p.into(), true);
        i.act = Do::Dir(p.into());
        // These have pictures of their own.
        i.pic = Pic::Shell(p.to_string_lossy().into());
        i
    }

    pub fn files_page(&mut self, at: Option<PathBuf>) -> Layout {
        let q = find::fold(self.field.string().trim());
        // The index's last answer stays until the new one comes, without what no longer fits.
        let same = self.found.0 == self.question();
        let mut hits = vec![];
        if !q.is_empty() {
            for f in self.found.1.clone() {
                let name = find::fold(&f.path.file_name().unwrap_or_default().to_string_lossy());
                let inside = at.as_ref().is_none_or(|a| f.path.starts_with(a) && f.path.parent() != Some(a));
                if inside && (same || find::score(&q, &name).is_some()) {
                    let mut i = self.file_item(f.path.clone(), f.dir);
                    if f.dir {
                        i.act = Do::Dir(f.path);
                    }
                    hits.push(i);
                }
            }
        }
        let Some(at) = at else {
            let p = self.places.clone();
            let folders: Vec<Item> = p.folders.iter().map(|f| Item { detail: String::new(), ..self.folder_item(f) }).collect();
            let disks = p.disks.iter().map(|(d, free, all)| {
                let detail = match (*all > 0, slovak()) {
                    (false, _) => t("Sieťový disk", "Network drive").into(),
                    (_, true) => format!("{} voľných z {}", size(*free), size(*all)),
                    _ => format!("{} free of {}", size(*free), size(*all)),
                };
                Item { name: format!("Disk {}", &d[..2]), detail, pic: Pic::Line(icons::DRIVE), act: Do::Dir(d.into()) }
            });
            let fits = |i: &Item| q.is_empty() || find::score(&q, &find::fold(&i.name)).is_some();
            let l = Layout::default().tiles(t("Miesta", "Places"), folders.into_iter().filter(fits).collect()).rows(t("Disky", "Disks"), disks.filter(fits).collect()).rows(t("Všade", "Everywhere"), hits).end();
            return self.foot(l, line(if self.cfg.own_files { t("Otvoriť správcu súborov", "Open the file manager") } else { t("Otvoriť Prieskumníka", "Open Explorer") }, "", icons::FOLDER, Do::Run("explorer.exe".into(), String::new())), vec![]);
        };
        let things = if self.folder.0 == at { self.folder.1.clone() } else { vec![] };
        let mut own: Vec<(i32, Item)> = vec![];
        for f in things {
            let s = if q.is_empty() { 0 } else { match find::score(&q, &find::fold(&f.path.file_name().unwrap_or_default().to_string_lossy())) { Some(s) => s, None => continue } };
            let mut i = self.file_item(f.path.clone(), f.dir);
            i.detail = if f.dir { date(f.time) } else { format!("{} · {}", date(f.time), size(f.size)) };
            if f.dir {
                i.act = Do::Dir(f.path);
            }
            own.push((s, i));
        }
        own.sort_by_key(|i| -i.0);
        let title = title(&at);
        let l = Layout::list(vec![(&title, own.into_iter().map(|i| i.1).collect()), (t("Hlbšie v priečinku", "Deeper inside"), hits)]);
        self.foot(l, line(t("Späť", "Back"), "", icons::BACK, Do::Up), vec![line(if self.cfg.own_files { t("Otvoriť v správcovi súborov", "Open in the file manager") } else { t("Otvoriť v Prieskumníkovi", "Open in Explorer") }, "", icons::FOLDER, Do::File(at))])
    }

    pub fn store_page(&self) -> Layout {
        let typed = self.field.string();
        let q = typed.trim();
        let store = |url: String, name: &str, detail: &str| line(name, detail, icons::STORE, Do::Link(url));
        let l = if q.is_empty() {
            Layout::list(vec![(
                t("Obchod", "Store"),
                vec![
                    store("ms-windows-store://home".into(), "Microsoft Store", t("Otvoriť obchod", "Open the store")),
                    line(t("Aktualizácie z obchodu", "Store updates"), "Microsoft Store", icons::REFRESH, Do::Link("ms-windows-store://downloadsandupdates".into())),
                    line(t("Čo sa dá aktualizovať", "What can be updated"), t("Zoznam z winget v príkazovom riadku", "winget's list in a console"), icons::TERMINAL, Do::Run("cmd.exe".into(), "/k winget upgrade".into())),
                ],
            )])
        } else {
            let found = self.store.1.as_deref().unwrap_or_default().iter().map(|p| line(&p.name, &format!("{} · {}", p.id, p.version), icons::DOWNLOAD, Do::Install(p.id.clone()))).collect();
            let more = store(format!("ms-windows-store://search/?query={}", encode(q)), q, t("Hľadať v Microsoft Store", "Search the Microsoft Store"));
            let off = self.store.0 == q && self.store.1.is_none();
            Layout::list(vec![(t("Na inštaláciu cez winget", "To install with winget"), found), (if off { t("Katalóg winget nie je dostupný", "The winget catalogue is not available") } else { "Microsoft Store" }, vec![more])])
        };
        if q.is_empty() || self.store.0 == q {
            return l;
        }
        // Typing goes on or the answer is on its way.
        self.foot(l, line(t("Hľadám v katalógu…", "Searching the catalogue…"), "", lucide::SEARCH, Do::Link(format!("ms-windows-store://search/?query={}&", encode(q)))), vec![])
    }

    pub fn clip_page(&mut self) -> Layout {
        let q = find::fold(self.field.string().trim());
        let shelf = self.clips.clone();
        let shelf = shelf.lock().unwrap();
        let picture = find::fold(t("Obrázok", "Picture"));
        let mut hits = shelf.list.iter().filter(|c| q.is_empty() || c.hay.contains(&q) || c.kind == Kind::Picture && picture.contains(&q));
        let items: Vec<Item> = hits
            .by_ref()
            .take(self.shown)
            .map(|c| {
                let (name, detail, pic) = match c.kind {
                    Kind::Text => {
                        let link = address(&c.first).is_some();
                        let n = c.n.0;
                        let what = if link { t("Odkaz", "Link").into() } else { format!("Text · {}", letters(n)) };
                        (c.first.clone(), what, Pic::Line(if link { icons::LINK } else { icons::FILE }))
                    }
                    Kind::Picture => (t("Obrázok", "Picture").into(), format!("{} × {}", c.n.0, c.n.1), Pic::Shell(format!("clip:{}", c.id))),
                    Kind::Files => (if c.n.0 > 1 { format!("{} + {}", c.first, c.n.0 - 1) } else { c.first.clone() }, t("Súbory", "Files").into(), Pic::Line(icons::FOLDER)),
                };
                Item { name, detail: format!("{detail} · {}", ago(c.time)), pic, act: Do::Clip(c.id) }
            })
            .collect();
        self.more = hits.next().is_some();
        let (whole, more) = self.snip_items(&q);
        let snips: Vec<Item> = whole.into_iter().chain(more.into_iter().map(|i| i.1)).take(5).collect();
        if items.is_empty() && snips.is_empty() {
            return Layout::default();
        }
        let head = format!("{} · {} · {}", t("História schránky", "Clipboard history"), shelf.list.len(), size(shelf.size));
        drop(shelf);
        let l = Layout::list(vec![(t("Textové skratky", "Text shortcuts"), snips), (&head, items)]);
        self.foot(l, line(t("Vymazať všetko", "Clear all"), "", icons::TRASH, Do::ClearClips), vec![line(t("Textové skratky", "Text shortcuts"), "", icons::TEXT, Do::Go(Page::Snips))])
    }

    pub fn services_page(&self) -> Layout {
        let q = find::fold(self.field.string().trim());
        let mut l: Vec<(i32, Item)> = self
            .services
            .iter()
            .filter_map(|s| {
                let k = if q.is_empty() { 0 } else { find::score(&q, &find::fold(&s.title)).max(find::score(&q, &find::fold(&s.name)))? };
                Some((k, line(&s.title, &format!("{} · {}", if s.running { t("Beží", "Running") } else { t("Zastavená", "Stopped") }, s.name), if s.running { icons::SERVER } else { icons::PLAY }, Do::Service(s.name.clone(), s.running))))
            })
            .collect();
        l.sort_by_key(|i| -i.0);
        if l.is_empty() {
            return Layout::default();
        }
        let l = Layout::list(vec![(t("Služby · Enter spustí alebo zastaví", "Services · Enter starts or stops"), l.into_iter().map(|i| i.1).collect())]);
        self.foot(l, line(t("Otvoriť Služby", "Open Services"), "", icons::SERVER, Do::Run("services.msc".into(), String::new())), vec![])
    }

    pub fn load_page(&self) -> Layout {
        let l = &self.load;
        let part = |a: u64, b: u64| (100 * a / b.max(1)) as u8;
        let of = |a: u64, b: u64, sk: &str, en: &str| if slovak() { format!("{} {sk} z {}", size(a), size(b)) } else { format!("{} {en} of {}", size(a), size(b)) };
        let ring = |name: &str, detail: String, i, k: u8, act| Item { name: name.into(), detail, pic: Pic::Ring(i, k.min(100)), act };
        let used = l.disk.1 - l.disk.0.min(l.disk.1);
        let up = match (l.up / 1440, l.up / 60 % 24, l.up % 60) {
            (0, h, m) => format!("{h} h {m} min"),
            (d, h, _) => format!("{d} d {h} h"),
        };
        let l = Layout::list(vec![(
            t("Výkon počítača", "Performance"),
            vec![
                ring(t("Procesor", "Processor"), format!("{} %", l.cpu), icons::CPU, l.cpu as u8, Do::Run("taskmgr.exe".into(), String::new())),
                ring(t("Pamäť", "Memory"), of(l.ram.0, l.ram.1, "použitých", "used"), icons::MEMORY, part(l.ram.0, l.ram.1), Do::Run("resmon.exe".into(), String::new())),
                ring("Disk C:", of(l.disk.0, l.disk.1, "voľných", "free"), icons::DRIVE, part(used, l.disk.1), Do::Page("ms-settings:storagesense".into())),
                line(t("Zapnutý", "Running for"), &up, icons::CLOCK, Do::Page("ms-settings:about".into())),
            ],
        )]);
        self.foot(l, line(t("Otvoriť Správcu úloh", "Open Task Manager"), "", icons::CPU, Do::Run("taskmgr.exe".into(), "/7".into())), vec![])
    }

    /// Text of the empty field.
    pub fn hint(&self) -> String {
        match &self.page {
            Page::Store => t("Hľadať aplikácie na inštaláciu", "Search apps to install").into(),
            Page::Clip => t("Hľadať v schránke", "Search the clipboard").into(),
            Page::Files(None) => t("Hľadať súbory a priečinky", "Search files and folders").into(),
            Page::Files(Some(p)) => format!("{} {}", t("Hľadať v", "Search in"), title(p)),
            Page::Snips => t("Hľadať skratku", "Search shortcuts").into(),
            Page::Snip(_) => t("Upraviť skratku", "Edit the shortcut").into(),
            Page::SnipText => t("Napíšte alebo prilepte text", "Type or paste the text").into(),
            Page::SnipName => t("Názov skratky, napríklad iban", "Its name, for example iban").into(),
            Page::Services => t("Hľadať službu", "Search services").into(),
            _ => t("Hľadať aplikácie, súbory…", "Search apps, files…").into(),
        }
    }
}
/// The name of a folder, or of a disk.
fn title(p: &Path) -> String {
    p.file_name().map_or_else(|| format!("Disk {}", p.to_string_lossy().trim_end_matches('\\')), |n| n.to_string_lossy().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beginnings_and_addresses() {
        assert_eq!(mode("> ping x"), (Mode::Run, "ping x"));
        assert_eq!(mode("??ako"), (Mode::Web, "ako"));
        assert_eq!((mode(" spotify").0, mode("hkcu\\Soft").0, mode("hk\\x").0), (Mode::All, Mode::Registry, Mode::All));
        assert_eq!(address("ultra.sk/a?b"), Some("https://ultra.sk/a?b".into()));
        assert_eq!(address("http://localhost:3000"), Some("http://localhost:3000".into()));
        for s in ["faktura.pdf", "1.5", "a b.com", ".com", "www"] {
            assert_eq!(address(s), None, "{s}");
        }
    }

    #[test]
    fn sizes() {
        assert_eq!((size(12).as_str(), size(1023 * 1024).as_str(), size(500 << 30).as_str()), ("12 B", "1.0 MB", "500 GB"));
    }
}
