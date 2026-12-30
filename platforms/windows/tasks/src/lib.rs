//! Ultra Tasks: our own Task Manager. Asks for administrator rights at the start and works without them too. See README.md.

#[path = "../../ui/accent.rs"]
mod accent;
mod act;
#[allow(dead_code)]
#[path = "../../island/src/capture.rs"]
mod capture;
#[allow(dead_code)]
#[path = "../../ui/controls.rs"]
mod controls;
#[allow(dead_code)]
#[path = "../../bar/src/draw.rs"]
mod draw;
#[allow(dead_code)]
#[path = "../../ui/field.rs"]
mod field;
#[allow(dead_code)]
#[path = "../../island/src/gfx.rs"]
mod gfx;
#[allow(dead_code)]
mod icons;
#[allow(dead_code)]
#[path = "../../bar/src/icons.rs"]
mod lucide;
mod model;
mod net;
#[path = "../../ui/pointer.rs"]
mod pointer;
mod sample;
#[cfg(feature = "shots")]
mod shots;
#[allow(dead_code)]
#[path = "../../island/src/slide.rs"]
mod slide;
#[allow(dead_code)]
#[path = "../../bar/src/surface.rs"]
mod surface;
#[allow(dead_code)]
#[path = "../../island/src/system.rs"]
mod system;
mod view;

use act::Trouble;
use draw::Spring;
use model::*;
use sample::{Ask, Watch};
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet, VecDeque},
    io::Write,
    path::PathBuf,
    sync::mpsc::*,
    time::{Duration, Instant},
};
use surface::Surface;
use view::{inside, Item, Key, Menu, Page, Ui, PAGES, PAST};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Globalization::GetUserDefaultLocaleName,
        Graphics::Gdi::*,
        System::{Com::*, LibraryLoader::GetModuleHandleW, Registry::*, Threading::*},
        UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

/// Inter, as in our settings and file manager.
const FONT: &[u8] = include_bytes!("../../settings/ui/font/InterVariable.woff2");
const CLASS: PCWSTR = w!("UltraTasks");
const WM_LOOK: u32 = WM_APP + 1;
/// From another start of this program: come to the front.
const WM_FRONT: u32 = WM_APP + 2;
const WM_LOAD: u32 = WM_APP + 3;
const WM_DONE: u32 = WM_APP + 4;

pub fn data_dir() -> PathBuf {
    let d = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Ultra Accessories");
    let _ = std::fs::create_dir_all(&d);
    d
}
/// Never with names of programs, which may be private.
pub fn log(s: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(data_dir().join("tasks.log")) {
        let _ = writeln!(f, "{s}");
    }
}

struct Event {
    m: u32,
    w: WPARAM,
    l: LPARAM,
    /// Ctrl and Shift.
    keys: (bool, bool),
}
thread_local! {
    static EVENTS: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) };
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    /// Pictures since the last look, to see that nothing is drawn in vain.
    #[cfg(feature = "shots")]
    static DRAWN: Cell<u32> = const { Cell::new(0) };
    static QUIT: Cell<bool> = const { Cell::new(false) };
}
fn changed() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("UltraAccessories.SettingsChanged")) })
}
fn xy(l: LPARAM) -> (i32, i32) {
    (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32)
}
fn push(m: u32, w: WPARAM, l: LPARAM) {
    let held = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
    EVENTS.with_borrow_mut(|q| q.push_back(Event { m, w, l, keys: (held(VK_CONTROL), held(VK_SHIFT)) }));
}
extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            // The whole window is ours, also where the title and the frame would be.
            WM_NCCALCSIZE if w.0 != 0 => {
                if IsZoomed(h).as_bool() {
                    // Windows puts the frame of a maximized window past the edges of the screen.
                    let p = &mut *(l.0 as *mut NCCALCSIZE_PARAMS);
                    let d = GetDpiForWindow(h);
                    let (x, y) = (GetSystemMetricsForDpi(SM_CXSIZEFRAME, d) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, d), GetSystemMetricsForDpi(SM_CYSIZEFRAME, d) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, d));
                    let r = &mut p.rgrc[0];
                    (r.left, r.top, r.right, r.bottom) = (r.left + x, r.top + y, r.right - x, r.bottom - y);
                }
                return LRESULT(0);
            }
            // Without this Windows would draw its own frame when the window loses the front.
            WM_NCACTIVATE => return DefWindowProcW(h, m, w, LPARAM(-1)),
            WM_NCHITTEST => {
                let mut r = RECT::default();
                let _ = GetWindowRect(h, &mut r);
                let ((x, y), b) = (xy(l), 6 * GetDpiForWindow(h) as i32 / 96);
                if !IsZoomed(h).as_bool() {
                    let (l, t, rt, u) = (x < r.left + b, y < r.top + b, x >= r.right - b, y >= r.bottom - b);
                    let hit = match (l, t, rt, u) {
                        (true, true, ..) => HTTOPLEFT,
                        (_, true, true, _) => HTTOPRIGHT,
                        (true, _, _, true) => HTBOTTOMLEFT,
                        (_, _, true, true) => HTBOTTOMRIGHT,
                        (true, ..) => HTLEFT,
                        (_, true, ..) => HTTOP,
                        (_, _, true, _) => HTRIGHT,
                        (.., true) => HTBOTTOM,
                        _ => 0,
                    };
                    if hit != 0 {
                        return LRESULT(hit as isize);
                    }
                }
                let mut p = POINT { x, y };
                let _ = ScreenToClient(h, &mut p);
                let moves = APP.with(|a| a.try_borrow().ok().and_then(|a| a.as_ref().map(|a| a.moves((p.x, p.y))))).unwrap_or(false);
                return LRESULT(if moves { HTCAPTION } else { HTCLIENT } as isize);
            }
            WM_GETMINMAXINFO => {
                let s = GetDpiForWindow(h) as f32 / 96.0;
                (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: (view::LEAST.0 * s) as i32, y: (view::LEAST.1 * s) as i32 };
                return LRESULT(0);
            }
            WM_DPICHANGED => {
                let r = *(l.0 as *const RECT);
                let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                push(m, w, LPARAM(0));
                return LRESULT(0);
            }
            WM_SETCURSOR if l.0 as u32 & 0xffff == HTCLIENT => return pointer::answer(),
            // While the window is dragged or sized Windows runs its own loop, so the pictures come from here.
            WM_ENTERSIZEMOVE => {
                SetTimer(Some(h), 1, 15, None);
                return LRESULT(0);
            }
            WM_EXITSIZEMOVE => {
                let _ = KillTimer(Some(h), 1);
                return LRESULT(0);
            }
            WM_TIMER => {
                turn(false);
                return LRESULT(0);
            }
            WM_SIZE => {
                push(m, w, l);
                turn(false);
                return LRESULT(0);
            }
            WM_PAINT => {
                let _ = ValidateRect(Some(h), None);
                push(m, w, l);
                return LRESULT(0);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_CLOSE => {
                QUIT.set(true);
                return LRESULT(0);
            }
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP | WM_MOUSEWHEEL | WM_MOUSELEAVE | WM_NCMOUSEMOVE | WM_CHAR | WM_KEYDOWN | WM_KILLFOCUS | WM_LOOK | WM_FRONT | WM_LOAD | WM_DONE | WM_SETTINGCHANGE | WM_DWMCOLORIZATIONCOLORCHANGED => {
                push(m, w, l);
                if m != WM_NCMOUSEMOVE {
                    return LRESULT(0);
                }
            }
            _ if m == changed() => push(WM_SETTINGCHANGE, w, LPARAM(0)),
            _ => {}
        }
        DefWindowProcW(h, m, w, l)
    }
}

/// What work beside the window came to.
enum Done {
    Icon(String, Option<act::Pixels>),
    Wall(Option<act::Pixels>),
    Start(std::result::Result<Vec<ultra_optimize::Entry>, String>),
    Toggled(String, bool, bool),
    Services(Vec<act::Service>),
    Switched(std::result::Result<(), Trouble>),
    Elevated(Result<bool>),
}
/// Work beside the window and the way back.
#[derive(Clone)]
struct Back(Sender<Done>, isize);
impl Back {
    fn send(&self, d: Done) {
        let _ = self.0.send(d);
        let _ = unsafe { PostMessageW(Some(HWND(self.1 as _)), WM_DONE, WPARAM(0), LPARAM(0)) };
    }
    fn run(&self, f: impl FnOnce() -> Done + Send + 'static) {
        let b = self.clone();
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
            b.send(f());
        });
    }
}

struct App {
    hwnd: HWND,
    ui: Ui,
    surf: Surface,
    watch: Watch,
    /// When and where the pointer last moved.
    pointer: (Instant, (f32, f32)),
    held: Option<Key>,
    dragging: bool,
    back: Back,
    done: Receiver<Done>,
    /// Icons to be read, and those that were.
    icons: Sender<String>,
    pics: HashMap<String, Option<act::Pixels>>,
    asked: RefCell<HashSet<String>>,
    wall: Option<act::Pixels>,
    solid: bool,
    /// Loads of the last looks: processor and graphics by program.
    before: VecDeque<HashMap<u64, (f32, f32)>>,
    until: Option<Instant>,
    /// Ends these after a yes.
    meant: Option<u64>,
    seen: bool,
    size: (u32, u32),
    dirty: bool,
    last: Instant,
    blink: Instant,
    elevating: bool,
    lost: u32,
}

impl App {
    fn at(&self, p: (i32, i32)) -> (f32, f32) {
        (p.0 as f32 / self.surf.s, p.1 as f32 / self.surf.s)
    }
    /// Whether the window is moved by this place.
    fn moves(&self, p: (i32, i32)) -> bool {
        let p = self.at(p);
        self.ui.menu.is_none() && self.ui.ask.is_none() && (p.1 < view::TOP || p.0 < view::SIDE) && self.ui.at(p).is_none()
    }

    // --- The size and the background

    fn fit(&mut self) -> Result<()> {
        let mut r = RECT::default();
        unsafe { GetClientRect(self.hwnd, &mut r)? };
        let (w, h) = (r.right.max(1) as u32, r.bottom.max(1) as u32);
        let s = unsafe { GetDpiForWindow(self.hwnd) }.max(96) as f32 / 96.0;
        if (w, h) == self.size && s == self.surf.s && self.surf.ink.is_some() {
            return Ok(());
        }
        (self.size, self.surf.area, self.surf.s) = ((w, h), r, s);
        match &mut self.surf.ink {
            Some(i) => {
                i.g.resize(w, h)?;
                i.s = s;
            }
            None => self.build()?,
        }
        (self.ui.w, self.ui.h) = (w as f32 / s, h as f32 / s);
        self.paper();
        Ok(())
    }
    fn build(&mut self) -> Result<()> {
        self.surf.build()?;
        if let Some(i) = &mut self.surf.ink {
            if let Err(e) = i.g.use_font(FONT) {
                log(&format!("font: {e}, one of Windows is used"));
            }
        }
        Ok(())
    }
    fn paper(&mut self) {
        let px = view::background(self.wall.as_ref().filter(|_| !self.solid), self.size.0, self.size.1, self.surf.light.to > 0.5);
        if let Some(i) = &mut self.surf.ink {
            i.g.set_background(&px);
        }
        self.dirty = true;
    }
    fn settings(&mut self) {
        let c = Config::read();
        (self.ui.sk, self.solid) = (c.sk, c.solid);
        self.surf.light.to = c.light as u8 as f32;
        if let Some(c) = accent_color() {
            draw::set_accent(c);
        }
        act::frame(self.hwnd, !c.light);
        self.paper();
        self.back.run(|| Done::Wall(act::wallpaper()));
    }

    // --- News

    fn look(&mut self) {
        let Some(m) = self.watch.last.lock().unwrap().take() else { return };
        self.ui.now = m;
        #[cfg(feature = "shots")]
        log(&format!("drawn {}", DRAWN.replace(0)));
        self.before.push_back(self.ui.now.groups.iter().map(|g| (g.id, (g.cpu, g.gpu))).collect());
        if self.before.len() > 10 {
            self.before.pop_front();
        }
        // The first few looks still settle.
        if self.before.len() >= 5 {
            let n = self.before.len() as f32;
            let mut usual: HashMap<u64, (f32, f32)> = HashMap::new();
            for (id, l) in self.before.iter().flatten() {
                let u = usual.entry(*id).or_default();
                (u.0, u.1) = (u.0 + l.0 / n, u.1 + l.1 / n);
            }
            let l = system::latest();
            let start = self.ui.start.iter().flatten().filter(|e| e.on && !e.locked).count();
            let slow = slow(Now { groups: &self.ui.now.groups, usual: &usual, ram: l.ram, disk: l.disk, free: l.disk_free, hot: l.cpu_temp, start });
            self.ui.slow = slow;
        }
        if self.ui.chosen.is_some_and(|c| self.ui.picked(c).is_none()) {
            self.choose(None);
        }
        // Nothing slips away from under the pointer that is on its way to a row.
        let list = self.ui.page == Page::Programs && inside(self.ui.body(), self.pointer.1) && self.pointer.0.elapsed() < Duration::from_secs(2);
        self.sort(list || self.ui.menu.is_some());
        let paths: HashSet<&str> = self.ui.now.groups.iter().map(|g| g.path.as_str()).chain(self.ui.start.iter().flatten().map(|e| e.file.as_str())).collect();
        self.pics.retain(|p, _| paths.contains(p.as_str()));
        self.asked.borrow_mut().retain(|p| paths.contains(p.as_str()));
        self.surf.keep(|p| paths.contains(p));
        self.dirty = true;
    }
    fn load(&mut self) {
        let u = &mut self.ui;
        u.load = system::latest();
        let net = u.load.down + u.load.up;
        let old = u.peak;
        let first = u.past[0].is_empty();
        // The top of the graph of traffic follows the highest in sight, in steps.
        let top = u.past[4].iter().map(|v| *v as f64 * old).fold(net, f64::max).max(100_000.0);
        u.peak = 2f64.powf(top.log2().ceil());
        u.past[4].iter_mut().for_each(|v| *v = (*v as f64 * old / u.peak) as f32);
        let now = [u.load.cpu, u.load.ram, u.load.gpu.unwrap_or(0.0), u.now.disk.busy, (net / u.peak) as f32];
        for (p, v) in u.past.iter_mut().zip(now) {
            p.push(v);
            if p.len() > PAST {
                p.remove(0);
            }
        }
        if !first {
            u.glide = Spring { x: 1.0, v: 0.0, to: 0.0 };
        }
        self.dirty = true;
    }
    /// `calm` keeps the rows where they are and only adds new ones.
    fn sort(&mut self, calm: bool) {
        let u = &mut self.ui;
        let q = u.field.string().trim().to_lowercase();
        let q = if u.page == Page::Programs { q } else { String::new() };
        let want = [None, Some(Kind::App), Some(Kind::Back), Some(Kind::Windows)][u.filter];
        let new = order(&u.now.groups, u.sort.0, u.sort.1, |g| want.is_none_or(|k| k == g.kind) && meant(g, &q));
        if calm {
            let have: HashSet<u64> = new.iter().copied().collect();
            u.order.retain(|g| have.contains(g));
            let old: HashSet<u64> = u.order.iter().copied().collect();
            u.order.extend(new.into_iter().filter(|g| !old.contains(g)));
        } else {
            u.order = new;
        }
        u.arrange();
        self.hold_scroll();
        self.dirty = true;
    }
    fn hold_scroll(&mut self) {
        let most = (self.ui.tall() - self.ui.body()[3]).max(0.0);
        self.ui.scroll.to = self.ui.scroll.to.clamp(0.0, most);
    }

    fn finished(&mut self) {
        while let Ok(d) = self.done.try_recv() {
            match d {
                Done::Icon(p, px) => _ = self.pics.insert(p, px),
                Done::Wall(px) => {
                    if self.wall != px {
                        self.wall = px;
                        self.paper();
                    }
                }
                Done::Start(Ok(mut v)) => {
                    v.iter_mut().for_each(|e| e.locked |= e.also);
                    v.sort_by_key(|e| (e.locked, !e.on, e.name.to_lowercase()));
                    self.ui.start = Some(v);
                }
                Done::Start(Err(e)) => {
                    log(&format!("start-up programs: {e}"));
                    self.ui.start.get_or_insert_default();
                }
                Done::Toggled(id, on, ok) => {
                    if !ok {
                        if let Some(e) = self.ui.start.iter_mut().flatten().find(|e| e.id == id) {
                            e.on = !on;
                        }
                        self.say(self.ui.t("Windows túto zmenu nedovolil", "Windows did not allow this change").into());
                    }
                }
                Done::Services(v) => self.ui.services = Some(v),
                Done::Switched(r) => {
                    self.tell(r);
                    self.read_services(400);
                }
                Done::Elevated(r) => {
                    self.elevating = false;
                    match r {
                        Ok(true) => QUIT.set(true),
                        Ok(false) => self.say(self.ui.t("Bez práv správcu zostáva obmedzená verzia", "Without administrator rights the limited version stays").into()),
                        Err(e) => {
                            log(&format!("rights: {e}"));
                            self.say(self.ui.t("Práva správcu sa nepodarilo získať", "Administrator rights could not be had").into());
                        }
                    }
                }
            }
        }
        self.dirty = true;
    }
    fn read_start(&self) {
        self.back.run(|| Done::Start(ultra_optimize::startup().map(|s| s.entries)));
    }
    fn read_services(&self, wait: u64) {
        self.back.run(move || {
            std::thread::sleep(Duration::from_millis(wait));
            Done::Services(act::services())
        });
    }

    fn say(&mut self, s: String) {
        self.ui.note = (s, self.ui.note.1);
        self.ui.note.1.to = 1.0;
        self.until = Some(Instant::now() + Duration::from_millis(3600));
        self.dirty = true;
    }
    fn tell(&mut self, r: std::result::Result<(), Trouble>) {
        let Err(t) = r else { return };
        let u = &self.ui;
        let s = match t {
            Trouble::Rights => u.t("Na toto treba práva správcu, zapneš ich vľavo dole", "This needs administrator rights, see the lower left").into(),
            Trouble::Guarded => u.t("Windows tento proces chráni aj pred správcom", "Windows guards this even from administrators").into(),
            Trouble::Vital => u.t("Bez tohto by sa počítač hneď zastavil", "The PC would stop at once without this").into(),
            Trouble::Gone => u.t("Tento proces už skončil", "This process has already ended").into(),
            Trouble::Other(c) => format!("{} (0x{c:08X})", u.t("Nepodarilo sa to", "That did not work")),
        };
        self.say(s);
    }

    // --- What the user does

    fn choose(&mut self, id: Option<u64>) {
        self.ui.chosen = id;
        self.ui.foot.to = id.is_some() as u8 as f32;
        self.dirty = true;
    }
    fn turn_to(&mut self, p: Page) {
        if self.ui.page == p {
            return;
        }
        let u = &mut self.ui;
        u.page = p;
        u.mark.aim(PAGES.iter().position(|x| *x == p).unwrap() as f32, 1.6);
        u.fresh = Spring { x: 0.0, v: 0.0, to: 1.0 };
        u.scroll = Spring::at(0.0);
        (u.field, u.focus) = (Default::default(), false);
        // A row in the middle of its way should not be seen again there.
        u.places.clear();
        self.choose(None);
        self.ui.foot = Spring::at(0.0);
        match p {
            Page::Start => self.read_start(),
            Page::Services => self.read_services(0),
            _ => {}
        }
        self.sort(false);
    }
    fn items(&self, id: u64) -> Vec<Item> {
        let Some((g, ps)) = self.ui.picked(id) else { return vec![] };
        let shell = g.file.eq_ignore_ascii_case("explorer.exe");
        let mut v = vec![];
        if shell {
            v.push(Item::Restart);
        }
        if ps.iter().any(|p| !p.wins.is_empty()) {
            v.push(Item::Close);
        }
        v.push(Item::End);
        if g.kind != Kind::Windows {
            v.push(Item::Hold(!ps.iter().all(|p| p.asleep)));
            // Looking at the first is enough; the switch is for all of them.
            v.push(Item::Calm(!ps.first().is_some_and(act::is_calm)));
        }
        if !g.path.is_empty() {
            v.extend([Item::Show, Item::Copy]);
        }
        v.push(Item::LookUp);
        v
    }
    fn open_menu(&mut self, at: (f32, f32), id: u64) {
        self.choose(Some(id));
        let items = self.items(id);
        if !items.is_empty() {
            self.ui.menu = Some(Menu { at, items, open: Spring { x: 0.0, v: 0.0, to: 1.0 } });
        }
    }
    fn close_menu(&mut self) {
        if let Some(m) = &mut self.ui.menu {
            m.open.to = 0.0;
        }
        self.dirty = true;
    }
    fn end(&mut self, id: u64, sure: bool) {
        let Some((g, ps)) = self.ui.picked(id) else { return };
        if g.kind == Kind::Windows && !sure {
            self.meant = Some(id);
            self.ui.ask = Some((g.name.clone(), Spring { x: 0.0, v: 0.0, to: 1.0 }));
            return;
        }
        let r = act::end(&ps, self.ui.admin);
        self.watch.tell(Ask::Now);
        self.tell(r);
    }
    fn item(&mut self, it: Item) {
        let Some(id) = self.ui.chosen else { return };
        let Some((g, ps)) = self.ui.picked(id).map(|(g, p)| (g.clone(), p)) else { return };
        let admin = self.ui.admin;
        match it {
            Item::End => return self.end(id, false),
            Item::Close => act::close(&Group { procs: ps, ..g }),
            Item::Restart => {
                let r = act::restart_explorer(&g, admin);
                self.tell(r);
            }
            Item::Hold(on) => {
                let r = act::hold(&ps, on, admin);
                self.tell(r);
            }
            Item::Calm(on) => {
                let r = act::calm(&ps, on, admin);
                if r.is_ok() {
                    self.say(if on { self.ui.t("Šetriaci režim je zapnutý", "Efficiency mode is on") } else { self.ui.t("Šetriaci režim je vypnutý", "Efficiency mode is off") }.into());
                }
                self.tell(r);
            }
            Item::Show => act::show(&g.path),
            Item::Copy => {
                if field::copy(self.hwnd, &g.path) {
                    self.say(self.ui.t("Cesta je skopírovaná", "The path is copied").into());
                }
            }
            Item::LookUp => act::look_up(&g.file),
        }
        self.watch.tell(Ask::Now);
    }
    fn elevate(&mut self) {
        if !std::mem::replace(&mut self.elevating, true) {
            let h = self.hwnd.0 as isize;
            self.back.run(move || Done::Elevated(act::elevate(Some(HWND(h as _)))));
        }
    }
    fn press(&mut self, k: Key) {
        let system = |c: u32| unsafe {
            let _ = PostMessageW(Some(self.hwnd), WM_SYSCOMMAND, WPARAM(c as usize), LPARAM(0));
        };
        match k {
            Key::Shut => QUIT.set(true),
            Key::Min => system(SC_MINIMIZE),
            Key::Max => system(if unsafe { IsZoomed(self.hwnd) }.as_bool() { SC_RESTORE } else { SC_MAXIMIZE }),
            Key::Page(p) => self.turn_to(p),
            Key::Elevate => self.elevate(),
            Key::Filter(n) => {
                self.ui.filter = n;
                self.ui.mark2.aim(n as f32, 1.6);
                self.ui.scroll.to = 0.0;
                self.sort(false);
            }
            Key::Search => self.ui.focus = true,
            Key::Clear => {
                (self.ui.field, self.ui.focus) = (Default::default(), false);
                self.sort(false);
            }
            Key::Sort(c) => {
                self.ui.sort = if self.ui.sort.0 == c { (c, !self.ui.sort.1) } else { (c, true) };
                self.sort(false);
            }
            Key::Row(id) => self.choose(Some(id)),
            Key::Open(id) => {
                match self.ui.opened.iter().position(|o| *o == id) {
                    Some(n) => _ = self.ui.opened.remove(n),
                    None => self.ui.opened.push(id),
                }
                self.ui.arrange();
                self.hold_scroll();
            }
            Key::End => {
                if let Some(id) = self.ui.chosen {
                    self.end(id, false);
                }
            }
            Key::More => {
                if let Some(id) = self.ui.chosen {
                    let n = self.items(id).len() as f32;
                    let at = (self.ui.w - 330.0, self.ui.h - view::TOP - 16.0 - n * 32.0);
                    self.open_menu(at, id);
                }
            }
            Key::Tile(n) => {
                if self.ui.tile != n {
                    self.ui.tile = n;
                    self.ui.tiled = Spring { x: 0.0, v: 0.0, to: 1.0 };
                }
            }
            Key::Fix(n) => match self.ui.slow.get(n).cloned() {
                Some(Slow::Hung(g)) => self.end(g, false),
                Some(Slow::Busy(g, _) | Slow::Graphics(g, _) | Slow::Memory(_, Some(g))) => {
                    self.ui.filter = 0;
                    self.ui.mark2 = Spring::at(0.0);
                    self.turn_to(Page::Programs);
                    self.choose(Some(g));
                    self.reveal();
                }
                Some(Slow::Start(_)) => self.turn_to(Page::Start),
                _ => {}
            },
            Key::Toggle(n) => {
                if let Some(e) = self.ui.start.as_mut().and_then(|s| s.get_mut(n)) {
                    e.on = !e.on;
                    let (id, on) = (e.id.clone(), e.on);
                    self.back.run(move || {
                        let r = ultra_optimize::set_startup(std::slice::from_ref(&id), on);
                        if let Err(e) = &r {
                            log(&format!("start-up switch: {e}"));
                        }
                        Done::Toggled(id, on, r.is_ok())
                    });
                }
            }
            Key::Service(n) => {
                let admin = self.ui.admin;
                if !admin {
                    return self.tell(Err(Trouble::Rights));
                }
                if let Some(s) = self.ui.services.as_mut().and_then(|s| s.get_mut(n)) {
                    s.busy = true;
                    let (key, on) = (s.key.clone(), !s.on);
                    self.back.run(move || Done::Switched(act::switch(&key, on, admin)));
                }
            }
            Key::Menu(n) => {
                let it = self.ui.menu.as_ref().and_then(|m| m.items.get(n).copied());
                self.close_menu();
                if let Some(it) = it {
                    self.item(it);
                }
            }
            Key::Yes | Key::No => {
                if let Some(a) = &mut self.ui.ask {
                    a.1.to = 0.0;
                }
                if let (Key::Yes, Some(id)) = (k, self.meant.take()) {
                    self.end(id, true);
                }
            }
        }
        self.dirty = true;
    }
    /// Scrolls to the chosen row.
    fn reveal(&mut self) {
        let Some(n) = self.ui.lines.iter().position(|l| Some(l.id) == self.ui.chosen) else { return };
        let (y, room) = (n as f32 * view::ROW, self.ui.body()[3] - 58.0 * (1.0 - self.ui.foot.x));
        let s = self.ui.scroll.to;
        self.ui.scroll.to = s.min(y).max(y + view::ROW + 12.0 - room).max(0.0);
        self.dirty = true;
    }
    fn typed(&mut self) {
        self.blink = Instant::now();
        self.ui.scroll.to = 0.0;
        self.sort(false);
    }
    fn searches(&self) -> bool {
        matches!(self.ui.page, Page::Programs | Page::Start | Page::Services)
    }
    fn key(&mut self, k: VIRTUAL_KEY, (ctrl, shift): (bool, bool)) {
        if self.ui.ask.is_some() {
            match k {
                VK_ESCAPE => self.press(Key::No),
                VK_RETURN => self.press(Key::Yes),
                _ => {}
            }
            return;
        }
        if self.ui.menu.is_some() {
            return if k == VK_ESCAPE { self.close_menu() };
        }
        if ctrl && (VK_1.0..=VK_5.0).contains(&k.0) {
            return self.turn_to(PAGES[(k.0 - VK_1.0) as usize]);
        }
        if ctrl && k == VK_F && self.searches() {
            self.ui.focus = true;
            self.ui.field.all();
            return self.dirty = true;
        }
        let field = self.ui.focus && !matches!(k, VK_UP | VK_DOWN | VK_RETURN | VK_ESCAPE);
        if field {
            if self.ui.field.key(self.hwnd, k, ctrl, shift) {
                self.typed();
            }
            return;
        }
        let list = self.ui.page == Page::Programs;
        match k {
            VK_ESCAPE if !self.ui.field.string().is_empty() || self.ui.focus => self.press(Key::Clear),
            VK_ESCAPE => self.choose(None),
            VK_F5 => self.watch.tell(Ask::Now),
            VK_UP | VK_DOWN if list && !self.ui.lines.is_empty() => {
                self.ui.focus = false;
                let at = self.ui.lines.iter().position(|l| Some(l.id) == self.ui.chosen);
                let to = match (at, k) {
                    (None, _) => 0,
                    (Some(n), VK_UP) => n.saturating_sub(1),
                    (Some(n), _) => (n + 1).min(self.ui.lines.len() - 1),
                };
                self.choose(Some(self.ui.lines[to].id));
                self.reveal();
            }
            VK_RETURN | VK_LEFT | VK_RIGHT if list => {
                if let Some(id) = self.ui.chosen.filter(|c| self.ui.group(*c).is_some_and(|g| g.procs.len() > 1)) {
                    let open = self.ui.opened.contains(&id);
                    if k == VK_RETURN || (k == VK_RIGHT) != open {
                        self.press(Key::Open(id));
                    }
                }
            }
            VK_DELETE if list => self.press(Key::End),
            VK_PRIOR | VK_NEXT => {
                self.ui.scroll.to += self.ui.body()[3] * 0.9 * if k == VK_NEXT { 1.0 } else { -1.0 };
                self.hold_scroll();
            }
            _ => {}
        }
        self.dirty = true;
    }

    fn hover(&mut self) {
        let p = self.pointer.1;
        let o = self.ui.at(p);
        if o != self.ui.over {
            (self.ui.over, self.dirty) = (o, true);
        }
        pointer::shape(match o {
            Some(Key::Search) => IDC_IBEAM,
            Some(_) => IDC_HAND,
            None => IDC_ARROW,
        });
    }
    fn event(&mut self, e: Event) -> Result<()> {
        match e.m {
            WM_LOOK => self.look(),
            WM_LOAD => self.load(),
            WM_DONE => self.finished(),
            WM_FRONT => unsafe {
                if IsIconic(self.hwnd).as_bool() {
                    let _ = ShowWindow(self.hwnd, SW_RESTORE);
                }
                let _ = SetForegroundWindow(self.hwnd);
            },
            WM_SETTINGCHANGE | WM_DWMCOLORIZATIONCOLORCHANGED => self.settings(),
            WM_PAINT => self.dirty = true,
            WM_SIZE | WM_DPICHANGED => {
                // Nobody looks at a minimized window, so nothing is measured for it.
                let seen = e.m != WM_SIZE || e.w.0 as u32 != SIZE_MINIMIZED;
                if seen != self.seen {
                    self.seen = seen;
                    self.watch.tell(Ask::Seen(seen));
                    system::watch(seen);
                }
                if seen {
                    self.close_menu();
                    self.ui.large = unsafe { IsZoomed(self.hwnd) }.as_bool();
                    self.fit()?;
                    self.hold_scroll();
                }
            }
            WM_MOUSEMOVE => {
                let p = self.at(xy(e.l));
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.hwnd, dwHoverTime: 0 };
                let _ = unsafe { TrackMouseEvent(&mut t) };
                self.pointer = (Instant::now(), p);
                if self.dragging {
                    self.caret(p, true);
                }
                self.hover();
            }
            WM_MOUSELEAVE | WM_NCMOUSEMOVE => {
                self.pointer.1 = (-1.0, -1.0);
                self.hover();
            }
            WM_KILLFOCUS => self.close_menu(),
            WM_LBUTTONDOWN => {
                let p = self.at(xy(e.l));
                self.pointer = (Instant::now(), p);
                let k = self.ui.at(p);
                if self.ui.menu.is_some() && !matches!(k, Some(Key::Menu(_))) {
                    self.close_menu();
                    return Ok(());
                }
                if k != Some(Key::Search) {
                    self.ui.focus = false;
                }
                self.held = k;
                match k {
                    Some(Key::Search) => {
                        self.ui.focus = true;
                        self.blink = Instant::now();
                        self.caret(p, e.keys.1);
                        self.dragging = true;
                    }
                    // A row answers at once, as in any list.
                    Some(Key::Row(_)) => self.press(k.unwrap()),
                    Some(k) => self.ui.feels.down(k),
                    None => {
                        if self.ui.ask.is_none() && inside(self.ui.body(), p) {
                            self.choose(None);
                        }
                    }
                }
                unsafe { SetCapture(self.hwnd) };
                self.dirty = true;
            }
            WM_LBUTTONUP => {
                let _ = unsafe { ReleaseCapture() };
                self.dragging = false;
                self.ui.feels.up();
                let k = self.ui.at(self.at(xy(e.l)));
                if let Some(h) = self.held.take().filter(|h| Some(*h) == k && !matches!(h, Key::Row(_) | Key::Search)) {
                    self.press(h);
                }
                self.dirty = true;
            }
            WM_RBUTTONUP => {
                let p = self.at(xy(e.l));
                self.ui.focus = false;
                if self.ui.ask.is_none() {
                    self.ui.menu = None;
                    if let Some(Key::Row(id) | Key::Open(id)) = self.ui.at(p) {
                        self.open_menu(p, id);
                    }
                    self.dirty = true;
                }
            }
            WM_MOUSEWHEEL if self.ui.ask.is_none() => {
                self.close_menu();
                self.ui.scroll.to -= (e.w.0 >> 16) as i16 as f32 / 120.0 * 96.0;
                self.hold_scroll();
                self.dirty = true;
            }
            WM_CHAR if self.searches() && self.ui.menu.is_none() && self.ui.ask.is_none() => {
                if let Some(c) = char::from_u32(e.w.0 as u32).filter(|c| !c.is_control() && !(e.keys.0 && c.is_ascii()) && !(*c == ' ' && !self.ui.focus)) {
                    self.ui.focus = true;
                    self.ui.field.insert(c.encode_utf8(&mut [0; 4]));
                    self.typed();
                }
            }
            WM_KEYDOWN => self.key(VIRTUAL_KEY(e.w.0 as u16), e.keys),
            _ => {}
        }
        Ok(())
    }
    fn caret(&mut self, p: (f32, f32), extend: bool) {
        let r = self.ui.search();
        if let Some(i) = &self.surf.ink {
            let n = self.ui.field.letter(i, p.0 - r[0], r[2]);
            self.ui.field.go(n, extend);
        }
        self.dirty = true;
    }

    // --- Pictures

    fn step(&mut self, dt: f32) -> bool {
        let u = &mut self.ui;
        if self.until.is_some_and(|t| Instant::now() > t) {
            (self.until, u.note.1.to) = (None, 0.0);
        }
        let mut busy = u.mark.step(dt, 380.0, 30.0, 0.004);
        busy |= u.mark2.step(dt, 380.0, 30.0, 0.004);
        busy |= u.fresh.step(dt, 210.0, 27.0, 0.004);
        busy |= u.tiled.step(dt, 210.0, 27.0, 0.004);
        busy |= u.foot.step(dt, 330.0, 31.0, 0.003);
        busy |= u.scroll.step(dt, 320.0, 34.0, 0.3);
        busy |= u.note.1.step(dt, 330.0, 29.0, 0.004);
        busy |= self.surf.light.step(dt, 120.0, 22.0, 0.01);
        // The graphs move on evenly rather than by a spring.
        if self.surf.ink.is_some() && u.glide.x > 0.0 && u.page == Page::Load {
            u.glide.x = (u.glide.x - dt).max(0.0);
            busy = true;
        }
        for p in u.places.values_mut() {
            busy |= p.y.step(dt, 210.0, 29.0, 0.2);
            busy |= p.a.step(dt, 150.0, 25.0, 0.01);
        }
        if let Some(m) = &mut u.menu {
            busy |= m.open.step(dt, if m.open.to > 0.0 { 480.0 } else { 700.0 }, if m.open.to > 0.0 { 30.0 } else { 53.0 }, 0.01);
            if m.open.to == 0.0 && m.open.x <= 0.02 {
                u.menu = None;
            }
        }
        if let Some((_, o)) = &mut u.ask {
            busy |= o.step(dt, if o.to > 0.0 { 420.0 } else { 700.0 }, if o.to > 0.0 { 28.0 } else { 53.0 }, 0.01);
            if o.to == 0.0 && o.x <= 0.02 {
                u.ask = None;
            }
        }
        let keys: Vec<(Key, bool)> = u.keys().into_iter().map(|k| (k.0, k.2)).collect();
        busy |= u.feels.step(dt, false, keys.into_iter(), u.over);
        let caret = !u.focus || self.blink.elapsed().as_millis() % 1060 < 530;
        if caret != u.caret {
            (u.caret, self.dirty) = (caret, true);
        }
        busy
    }
    fn draw(&mut self) -> Result<()> {
        self.dirty = false;
        #[cfg(feature = "shots")]
        DRAWN.set(DRAWN.get() + 1);
        self.ui.light = self.surf.light.x;
        let u = &self.ui;
        let icon = |p: &str| {
            if p.is_empty() {
                return None;
            }
            match self.pics.get(p) {
                Some(px) => self.surf.bitmap(p, 0, px.as_ref()?),
                None => {
                    if self.asked.borrow_mut().insert(p.into()) {
                        let _ = self.icons.send(p.into());
                    }
                    None
                }
            }
        };
        self.surf.frame(view::shape(u.w, u.h), 1.0, true, |i, _| u.draw(i, &icon))
    }

    /// One turn of the loop. True while something moves.
    fn turn(&mut self) -> Result<bool> {
        while let Some(e) = EVENTS.with_borrow_mut(|q| q.pop_front()) {
            self.event(e)?;
        }
        let dt = self.last.elapsed().as_secs_f32().min(0.033);
        self.last = Instant::now();
        let busy = self.step(dt);
        if !self.seen {
            return Ok(false);
        }
        if busy || self.dirty {
            // What is under a pointer that rests changes when rows move.
            self.hover();
            if let Err(e) = self.draw() {
                log(&format!("drawing: {e}"));
                self.lost += 1;
                if self.lost > 5 {
                    return Err(e);
                }
                std::thread::sleep(Duration::from_millis(200));
                self.build()?;
                self.paper();
            } else {
                self.lost = 0;
            }
        }
        Ok(busy || self.dirty)
    }
    /// How long nothing will happen by itself.
    fn rest(&self) -> u32 {
        if !self.seen {
            return INFINITE;
        }
        let note = self.until.map_or(1000, |t| t.saturating_duration_since(Instant::now()).as_millis() as u32 + 1);
        if self.ui.focus { note.min(120) } else { note }
    }
}

/// Also called by Windows' own loop while the window is dragged; then an inner call finds the app in use and leaves it.
fn turn(main: bool) -> Option<bool> {
    APP.with(|a| {
        let mut a = a.try_borrow_mut().ok()?;
        let a = a.as_mut()?;
        match a.turn() {
            Ok(b) => {
                if main && !b && !QUIT.get() && EVENTS.with_borrow(|q| q.is_empty()) {
                    return Some(true);
                }
                Some(false)
            }
            Err(e) => {
                log(&format!("stopped: {e}"));
                QUIT.set(true);
                None
            }
        }
    })
}

/// From the settings file that all parts share, and from Windows.
struct Config {
    sk: bool,
    solid: bool,
    light: bool,
}
impl Config {
    fn read() -> Config {
        let s = std::fs::read_to_string(data_dir().join("island.cfg")).unwrap_or_default();
        let get = |k: &str| s.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('=')).filter(|(n, _)| n.trim() == k).map(|(_, v)| v.trim()).last();
        let mut b = [0u16; 85];
        unsafe { GetUserDefaultLocaleName(&mut b) };
        let sk = match get("lang") {
            Some("sk") => true,
            Some("en") => false,
            _ => b[..2] == [b's' as u16, b'k' as u16],
        };
        let (mut v, mut n) = (0u32, 4);
        let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"), w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)) };
        Config { sk, solid: get("style") == Some("solid") || get("win_glass") == Some("0"), light: match get("settings_theme") {
            Some("light") => true,
            Some("dark") => false,
            _ => r.is_ok() && v != 0,
        } }
    }
}
/// The same shade as in the search.
fn accent_color() -> Option<[u8; 3]> {
    use windows::UI::ViewManagement::{UIColorType, UISettings};
    if let Some(c) = accent::chosen(&std::fs::read_to_string(data_dir().join("island.cfg")).unwrap_or_default()) {
        return Some(c);
    }
    let s = UISettings::new().ok()?;
    let get = |k| s.GetColorValue(k).ok().map(|c| [c.R, c.G, c.B]);
    let c = get(UIColorType::Accent)?;
    let bright = 0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32;
    if bright < 60.0 { get(UIColorType::AccentLight1) } else { Some(c) }
}
fn text(root: HKEY, key: PCWSTR, name: PCWSTR) -> String {
    let (mut b, mut n) = ([0u16; 256], 512);
    let r = unsafe { RegGetValueW(root, key, name, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)) };
    if r.is_ok() { String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]).trim().into() } else { String::new() }
}
fn graphics_card() -> String {
    use windows::Win32::Graphics::Dxgi::*;
    unsafe {
        let name = || -> Result<String> {
            let f: IDXGIFactory1 = CreateDXGIFactory1()?;
            // The one with the most memory of its own does the work.
            let best = (0..).map_while(|n| f.EnumAdapters1(n).ok()).filter_map(|a| a.GetDesc1().ok()).max_by_key(|d| d.DedicatedVideoMemory).ok_or_else(Error::empty)?;
            Ok(String::from_utf16_lossy(&best.Description).trim_end_matches('\0').into())
        };
        name().unwrap_or_default()
    }
}

fn make(admin: bool) -> Result<App> {
    unsafe {
        let hi: HINSTANCE = GetModuleHandleW(None)?.into();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hi, hCursor: LoadCursorW(None, IDC_ARROW)?, hIcon: LoadIconW(Some(hi), PCWSTR(1 as _)).unwrap_or_default(), lpszClassName: CLASS, ..Default::default() });
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let mon = MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY);
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(mon, &mut m);
        let (mut dx, mut dy) = (96, 96);
        let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let (s, work) = (dx as f32 / 96.0, m.rcWork);
        let (w, h) = (((view::FIRST.0 * s) as i32).min(work.right - work.left), ((view::FIRST.1 * s) as i32).min(work.bottom - work.top));
        let c = Config::read();
        let title = if c.sk { w!("Správca úloh") } else { w!("Task Manager") };
        let hwnd = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP, CLASS, title, WS_OVERLAPPEDWINDOW, work.left + (work.right - work.left - w) / 2, work.top + (work.bottom - work.top - h) / 2, w, h, None, None, Some(hi), None)?;
        // Started by hand it has more rights than who calls it, and Windows would keep these from it.
        for m in [WM_FRONT, changed()] {
            let _ = ChangeWindowMessageFilterEx(hwnd, m, MSGFLT_ALLOW, None);
        }
        let watch = sample::start(hwnd, WM_LOOK, admin);
        system::watch(true);
        system::start(hwnd, WM_LOAD);
        let (tx, done) = channel();
        let back = Back(tx, hwnd.0 as isize);
        let (icons, wanted) = channel::<String>();
        let b = back.clone();
        std::thread::spawn(move || {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
            for p in wanted {
                let px = act::icon(&p);
                b.send(Done::Icon(p, px));
            }
        });
        let cpu = text(HKEY_LOCAL_MACHINE, w!(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0"), w!("ProcessorNameString"));
        let mut a = App {
            hwnd,
            ui: Ui { cpu_name: cpu, gpu_name: graphics_card(), admin, ..Ui::new(c.sk) },
            surf: Surface::new(hwnd),
            watch,
            pointer: (Instant::now() - Duration::from_secs(9), (-1.0, -1.0)),
            held: None,
            dragging: false,
            back,
            done,
            icons,
            pics: HashMap::new(),
            asked: Default::default(),
            wall: act::wallpaper(),
            solid: c.solid,
            before: VecDeque::new(),
            until: None,
            meant: None,
            seen: true,
            size: (0, 0),
            dirty: true,
            last: Instant::now(),
            blink: Instant::now(),
            elevating: false,
            lost: 0,
        };
        a.surf.light = Spring::at(c.light as u8 as f32);
        if let Some(c) = accent_color() {
            draw::set_accent(c);
        }
        // Windows asks for the new frame only when told to.
        SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE)?;
        act::frame(hwnd, !c.light);
        a.fit()?;
        // The window opens with all processes in it; they take a few milliseconds.
        let wait = Instant::now();
        while a.watch.last.lock().unwrap().is_none() && wait.elapsed() < Duration::from_millis(250) {
            std::thread::sleep(Duration::from_millis(2));
        }
        a.look();
        a.draw()?;
        // The number of programs that start with Windows is one of the things that slow it down.
        a.read_start();
        Ok(a)
    }
}

/// Brings a window that already runs to the front.
fn there() -> bool {
    unsafe {
        let Ok(h) = FindWindowW(CLASS, None) else { return false };
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let _ = AllowSetForegroundWindow(pid);
        PostMessageW(Some(h), WM_FRONT, WPARAM(0), LPARAM(0)).is_ok()
    }
}

/// `--limited` never asks for administrator rights; `--admin` is what we give ourselves after a yes.
pub fn main(args: &[String]) {
    #[cfg(feature = "shots")]
    if let [a, dir] = args {
        if a == "--shots" {
            return shots::run(dir).unwrap();
        }
    }
    let has = |s: &str| args.iter().any(|a| a == s);
    std::panic::set_hook(Box::new(|p| log(&format!("crash: {p}"))));
    let began = Instant::now();
    let mut _one = Ok(HANDLE::default());
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        if !has("--admin") && there() {
            return;
        }
        let admin = sample::admin();
        if !admin && !has("--limited") && !has("--admin") {
            // A second click while Windows asks must not make it ask twice.
            _one = CreateMutexW(None, false, w!("Local\\UltraTasksAsks"));
            if _one.is_err() || GetLastError() == ERROR_ALREADY_EXISTS {
                return;
            }
            match act::elevate(None) {
                Ok(true) => return,
                Ok(false) => {}
                Err(e) => log(&format!("rights: {e}")),
            }
        }
        let opened = if admin || has("--limited") { began } else { Instant::now() };
        let a = match make(admin) {
            Ok(a) => a,
            Err(e) => {
                log(&format!("no window, Windows' own does it: {e}"));
                net::end();
                let _ = std::process::Command::new("taskmgr.exe").spawn();
                return;
            }
        };
        let h = a.hwnd;
        APP.set(Some(a));
        let _ = ShowWindow(h, SW_SHOW);
        let _ = SetForegroundWindow(h);
        log(&format!("open after {} ms, {}", opened.elapsed().as_millis(), if admin { "administrator" } else { "limited" }));
        let mut m = MSG::default();
        while !QUIT.get() {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            if turn(true) == Some(true) {
                let rest = APP.with_borrow(|a| a.as_ref().map_or(0, |a| a.rest()));
                MsgWaitForMultipleObjectsEx(None, rest, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                APP.with_borrow_mut(|a| if let Some(a) = a { a.last = Instant::now() - Duration::from_millis(8) });
            }
        }
        let _ = ShowWindow(h, SW_HIDE);
        if admin {
            net::end();
        }
        // Now rather than when the thread is torn down, where the graphics driver could wait for ever.
        drop(APP.take());
    }
}
