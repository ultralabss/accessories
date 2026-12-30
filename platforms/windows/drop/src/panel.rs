//! The window and what happens in it. One process waits hidden for others who want to send
//! something; the window is there only while there is something to see.
use crate::{
    capture, controls::Feels,
    draw::{self, Spring, View},
    account::{self, Own},
    device,
    engine::{collect, pair, Engine, Kind, Pairing, Stage},
    net, pointer,
    surface::{height, width, Surface},
    system::*,
    view::{self, Button, Card, Code, Motion, Page, Peer, Try, MARGIN, MOST, W},
    web::Web,
};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet, VecDeque},
    hash::{DefaultHasher, Hash, Hasher},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering::SeqCst},
        mpsc::{channel, Receiver, TryRecvError},
        Arc,
    },
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{Com::*, DataExchange::COPYDATASTRUCT, LibraryLoader::GetModuleHandleW, Power::*, Threading::*},
        UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};

const CLASS: PCWSTR = w!("UltraDrop");
const WM_BACKGROUND: u32 = WM_APP + 1;
/// Something happened on the network or on a thread of ours.
const WM_NEWS: u32 = WM_APP + 2;
/// From another start of this program: open, with the files that came before.
const WM_OPEN: u32 = WM_APP + 3;
const FILES: usize = 0x44726f70;
const PATIENCE: Duration = Duration::from_millis(90);
/// A key pressed in another program must not answer a question that has just come up.
const CARE: Duration = Duration::from_millis(700);
/// How long a finished transfer stays to be read.
const READ: Duration = Duration::from_secs(8);
const LATE: Duration = Duration::from_secs(8);

struct Event {
    m: u32,
    w: WPARAM,
    l: LPARAM,
}
thread_local! {
    static EVENTS: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) };
    static PATHS: RefCell<Vec<PathBuf>> = const { RefCell::new(vec![]) };
}
/// News is on its way already.
static NEWS: AtomicBool = AtomicBool::new(false);

extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_KEYDOWN | WM_MOUSEMOVE | WM_MOUSELEAVE | WM_MOUSEWHEEL | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_CAPTURECHANGED | WM_CLOSE | WM_DISPLAYCHANGE | WM_DROPFILES | WM_BACKGROUND | WM_NEWS | WM_OPEN => {
            EVENTS.with_borrow_mut(|q| q.push_back(Event { m, w, l }));
            LRESULT(0)
        }
        WM_COPYDATA => {
            // Valid only until this returns.
            if let Some(c) = unsafe { (l.0 as *const COPYDATASTRUCT).as_ref() }.filter(|c| c.dwData == FILES && !c.lpData.is_null()) {
                let b = unsafe { std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize) };
                let list = String::from_utf8_lossy(b).split('\0').filter(|p| !p.is_empty()).map(PathBuf::from).collect();
                PATHS.set(list);
            }
            LRESULT(1)
        }
        WM_SETCURSOR if l.0 as u32 & 0xffff == HTCLIENT => pointer::answer(),
        WM_QUERYENDSESSION => LRESULT(1),
        _ if m == changed() || m == WM_SETTINGCHANGE => {
            EVENTS.with_borrow_mut(|q| q.push_back(Event { m: changed(), w, l }));
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(h, m, w, l) },
    }
}
/// Wakes the window from any thread, once for many news.
fn waker(h: HWND) -> impl Fn() + Send + Sync + Clone + 'static {
    let h = h.0 as isize;
    move || {
        if !NEWS.swap(true, SeqCst) {
            let _ = unsafe { PostMessageW(Some(HWND(h as _)), WM_NEWS, WPARAM(0), LPARAM(0)) };
        }
    }
}
fn short(id: &str) -> u64 {
    let mut h = DefaultHasher::new();
    id.hash(&mut h);
    h.finish()
}

/// What the page shows, apart from its contents.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Near,
    Phone,
    Card(u64),
    /// Adding devices: the menu, writing a code, showing ours, and how it ended.
    Add,
    Enter,
    Mine,
    Added,
}
enum Making {
    No,
    Wait(Receiver<Option<Arc<Web>>>),
    Done(Arc<Web>, Code),
    Failed,
}

struct App {
    hwnd: HWND,
    set: Settings,
    me: String,
    account: Follow,
    engine: Option<Arc<Engine>>,
    surf: Surface,
    monitor: RECT,

    place: Place,
    page: Page,
    /// Where a card goes back to; `None` when it came up by itself.
    back: Option<Place>,
    files: Vec<PathBuf>,
    /// Devices by the short name buttons have.
    ids: HashMap<u64, String>,
    /// The last transfer to each device, and when it was over.
    sent: HashMap<u64, (u64, Option<Instant>)>,
    /// Transfers the user put away, and those they ended themselves.
    hidden: HashSet<u64>,
    mine: HashSet<u64>,
    picking: Option<(Receiver<Vec<PathBuf>>, Option<u64>)>,
    web: Making,
    /// Bytes at a time, for the speed of the shown transfer.
    seen: Option<(u64, Instant, u64, f32)>,
    /// The code that is being written.
    digits: [char; 6],
    count: usize,
    added: Option<Own>,
    looks: Instant,
    scanned: bool,

    open: bool,
    opened: Instant,
    /// Until the first picture of the desktop is here.
    waiting: Option<Instant>,
    reduced: bool,
    show: Spring,
    tall: Spring,
    fresh: Spring,
    bar: Spring,
    row: Spring,
    at: Spring,
    shake: Spring,
    blink: bool,
    feels: Feels<Button>,
    over: Option<Button>,
    held: Option<Button>,
    inside: bool,
    /// Where the pointer took hold of the window.
    drag: Option<(POINT, RECT)>,
    region: i32,
    until: Option<Instant>,
    quit: bool,
}

impl App {
    fn t(&self, s: &'static str, e: &'static str) -> &'static str {
        if self.set.sk { s } else { e }
    }

    // Being seen

    fn switch_on(&mut self) {
        self.account.start();
        if self.engine.is_some() {
            return;
        }
        match Engine::start(&data_dir(), downloads(), crate::wire::PORT, Box::new(waker(self.hwnd))) {
            Ok(e) => {
                self.engine = Some(e);
                self.who();
            }
            Err(e) => log(&format!("network: {e}")),
        }
        self.search();
    }
    /// The name of this device and which others are the user's own.
    fn who(&mut self) {
        let me = device::look().name;
        if let Some(e) = &self.engine {
            *e.own.lock().unwrap() = account::state().map(|a| a.ids()).unwrap_or_default();
            if me != self.me {
                e.rename(me.clone());
                self.account.ask();
            }
        }
        self.me = me;
    }
    fn switch_off(&mut self) {
        self.drop_web();
        if let Some(e) = self.engine.take() {
            for j in e.jobs().iter().filter(|j| !j.stage.over()) {
                if j.stage == Stage::Ask { e.answer(j.id, false) } else { e.cancel(j.id) }
            }
            e.stop();
        }
        self.sent.clear();
        self.hidden.clear();
    }
    fn search(&mut self) {
        (self.looks, self.scanned) = (Instant::now(), false);
        if let Some(e) = &self.engine {
            e.looking.store(self.open, SeqCst);
        }
    }

    // The code for phones

    fn drop_web(&mut self) {
        if let Making::Done(w, _) = std::mem::replace(&mut self.web, Making::No) {
            w.stop();
        }
    }
    fn make_web(&mut self) {
        self.drop_web();
        let Some(e) = self.engine.clone() else { return };
        let (tx, rx) = channel();
        let (files, wake) = (self.files.clone(), waker(self.hwnd));
        std::thread::spawn(move || {
            // An answer comes also when no files are chosen, as phones can send as well.
            let list = if files.is_empty() { vec![] } else { collect(&files).unwrap_or_default() };
            let web = net::address().and_then(|ip| Web::start(e, ip, list).inspect_err(|e| log(&format!("page: {e}"))).ok());
            let _ = tx.send(web);
            wake();
        });
        self.web = Making::Wait(rx);
    }

    // Pages

    fn phone_page(&self) -> Page {
        let code = match &self.web {
            Making::Done(_, c) => c.clone(),
            Making::Failed => Code::NoNetwork,
            _ => Code::Making,
        };
        let state = match (&self.web, &self.engine) {
            (Making::Done(w, _), Some(e)) => {
                let jobs = e.jobs();
                let last = jobs.iter().rev().find(|j| j.kind == Kind::Browser && !j.incoming || j.incoming && w.busy());
                match last.map(|j| (j, Card::from(j).share())) {
                    Some((j, s)) if j.stage == Stage::Moving => Some(format!("{} {} %", if j.incoming { self.t("Prijímam:", "Receiving:") } else { self.t("Telefón sťahuje:", "The phone is downloading:") }, (s * 100.0).floor())),
                    Some((j, _)) if j.stage == Stage::Done && !j.incoming => Some(self.t("Stiahnuté", "Downloaded").into()),
                    _ => w.opened().then(|| self.t("Telefón je pripojený", "The phone is connected").into()),
                }
            }
            _ => None,
        };
        let files = if let Making::Done(w, _) = &self.web { w.files() } else { self.files.len() };
        Page::Phone { code, files, state }
    }
    fn near_page(&mut self) -> Page {
        let mut peers = vec![];
        if let Some(e) = &self.engine {
            let jobs = e.jobs();
            self.ids.clear();
            for d in e.devices() {
                let id = short(&d.id);
                let job = self.sent.get(&id).and_then(|s| jobs.iter().find(|j| j.id == s.0));
                peers.push(Peer { id, name: d.name.clone(), kind: d.kind, own: e.is_own(&d.id), stage: job.map(|j| j.stage.clone()), share: job.map_or(0.0, |j| Card::from(j).share()) });
                self.ids.insert(id, d.id);
            }
            peers.sort_by_key(|p| !p.own);
        }
        let files = self.files.first().map(|f| (f.file_name().unwrap_or(f.as_os_str()).to_string_lossy().into_owned(), self.files.len()));
        Page::Near { on: self.engine.is_some(), me: self.me.clone(), files, late: peers.is_empty() && self.looks.elapsed() > LATE, peers }
    }
    fn card_page(&mut self, id: u64) -> Option<Page> {
        let j = self.engine.as_ref()?.jobs().into_iter().find(|j| j.id == id)?;
        let mut rate = 0;
        if j.stage == Stage::Moving {
            let s = *self.seen.get_or_insert((id, Instant::now(), j.done, 0.0));
            let s = if s.0 == id { s } else { (id, Instant::now(), j.done, 0.0) };
            let past = s.1.elapsed().as_secs_f32();
            self.seen = Some(if past < 0.6 {
                s
            } else {
                let now = j.done.saturating_sub(s.2) as f32 / past;
                (id, Instant::now(), j.done, if s.3 == 0.0 { now } else { s.3 * 0.6 + now * 0.4 })
            });
            // Two digits are enough to read, and more would only flicker.
            rate = self.seen.map_or(0, |s| s.3 as u64);
            let round = 10u64.pow(rate.max(1).ilog10().saturating_sub(1));
            rate = rate / round * round;
        }
        Some(Page::Card { job: Card::from(&j), rate })
    }

    // Adding devices

    fn pair_page(&mut self) -> Page {
        let Some(e) = &self.engine else { return self.near_page() };
        match self.place {
            Place::Add => {
                let mut trusted = vec![];
                for t in e.trusted() {
                    let id = short(&t.id);
                    trusted.push((id, t.name, t.kind));
                    self.ids.insert(id, t.id);
                }
                Page::Add { trusted }
            }
            Place::Enter => {
                let state = match e.pairing() {
                    Pairing::Trying => Try::Look,
                    Pairing::Wrong => Try::Wrong,
                    Pairing::Nobody => Try::Nobody,
                    _ => Try::Write,
                };
                Page::Enter { digits: self.digits, count: self.count, state }
            }
            Place::Mine => match e.code() {
                Some((code, left)) => {
                    let mut c = code.chars();
                    Page::Mine { digits: std::array::from_fn(|_| c.next().unwrap_or('0')), left: left.map(|l| l.as_secs()) }
                }
                None => self.page.clone(),
            },
            _ => {
                let o = self.added.clone();
                Page::Added { name: o.as_ref().map(|o| o.name.clone()).unwrap_or_default(), kind: o.map_or(Kind::Desktop, |o| o.kind) }
            }
        }
    }
    /// How adding goes on, and its end when the user went elsewhere.
    fn pairing(&mut self) {
        let Some(e) = self.engine.clone() else {
            if matches!(self.place, Place::Add | Place::Enter | Place::Mine | Place::Added) {
                self.place = Place::Near;
            }
            return;
        };
        let at = if let Place::Card(_) = self.place { self.back.unwrap_or(self.place) } else { self.place };
        if !self.open || !matches!(at, Place::Enter | Place::Mine) {
            if e.code().is_some() || e.pairing() != Pairing::No {
                e.end_pairing();
            }
            return;
        }
        match e.pairing() {
            Pairing::Added(o) if self.place == at => {
                self.added = Some(o);
                self.go(Place::Added);
            }
            Pairing::Wrong if self.count == pair::DIGITS => {
                self.count = 0;
                if !self.reduced {
                    self.shake.v = 620.0;
                }
            }
            _ => {}
        }
    }
    /// Keys while a code is written. The upper row gives letters without Shift on a Slovak
    /// keyboard, so the key counts and not its sign.
    fn write(&mut self, k: VIRTUAL_KEY) {
        let Some(e) = self.engine.clone().filter(|e| e.pairing() != Pairing::Trying) else { return };
        let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
        let new = match k.0 {
            0x30..=0x39 if !ctrl => vec![(k.0 as u8) as char],
            0x60..=0x69 => vec![(k.0 as u8 - 0x30) as char],
            0x56 if ctrl => paste(self.hwnd).chars().filter(char::is_ascii_digit).collect(),
            _ if k == VK_BACK => {
                self.count = self.count.saturating_sub(1);
                e.end_pairing();
                return self.refresh();
            }
            _ if k == VK_RETURN && self.count == pair::DIGITS => vec![],
            _ => return,
        };
        // A pasted code takes the place of what is there.
        if new.len() > 1 || self.count == pair::DIGITS && !new.is_empty() {
            self.count = 0;
        }
        for d in new {
            if self.count < pair::DIGITS {
                self.digits[self.count] = d;
                self.count += 1;
            }
        }
        if self.count == pair::DIGITS {
            e.enter_code(self.digits.iter().collect());
        } else {
            e.end_pairing();
        }
        self.refresh();
    }

    /// Goes to a page, or only takes in what is new on it.
    fn refresh(&mut self) {
        // On its way out it stays as it was.
        if !self.open && self.show.x > 0.0 {
            return;
        }
        let p = match self.place {
            Place::Near => self.near_page(),
            Place::Phone => self.phone_page(),
            Place::Add | Place::Enter | Place::Mine | Place::Added => self.pair_page(),
            Place::Card(id) => match self.card_page(id) {
                Some(p) => p,
                // Forgotten meanwhile.
                None => return self.leave(),
            },
        };
        if p == self.page {
            return;
        }
        let like = p.like(&self.page);
        self.page = p;
        self.tall.to = self.page.height();
        self.row.to = self.row.to.min(view::last_row(&self.page) as f32);
        if let Page::Card { job, .. } = &self.page {
            self.bar.to = job.share();
        }
        if let Page::Mine { left: Some(l), .. } = &self.page {
            self.bar.to = *l as f32 / pair::VALID.as_secs() as f32;
        }
        self.at.to = self.count as f32;
        if !like {
            self.fresh = Spring { x: 0.0, v: 0.0, to: 1.0 };
            (self.over, self.held, self.row) = (None, None, Spring::at(0.0));
            self.until = None;
            match &self.page {
                Page::Added { .. } => self.until = Some(Instant::now() + READ),
                Page::Mine { .. } => self.bar.x = 1.0,
                Page::Enter { .. } => (self.at, self.shake) = (Spring::at(self.at.to), Spring::at(0.0)),
                Page::Card { job, .. } if job.stage.over() => self.until = Some(Instant::now() + READ),
                Page::Card { job, .. } if job.stage == Stage::Moving => self.bar.x = job.share(),
                _ => {}
            }
        }
        self.surf.dirty = true;
    }
    fn go(&mut self, p: Place) {
        self.place = p;
        self.refresh();
    }
    /// Leaves a card: back to where it came from, or away.
    fn leave(&mut self) {
        if self.place == Place::Added {
            return self.go(Place::Near);
        }
        if let (Place::Card(id), Some(e)) = (self.place, &self.engine) {
            e.forget(id);
        }
        match self.back.take() {
            Some(p) => self.go(p),
            None => {
                self.place = Place::Near;
                self.vanish();
            }
        }
    }

    /// Takes in what the network and the threads have done.
    fn news(&mut self) -> Result<()> {
        self.pairing();
        if let Making::Wait(r) = &self.web {
            match r.try_recv() {
                Err(TryRecvError::Empty) => {}
                r => {
                    self.web = match r.ok().flatten() {
                        Some(w) => match qrcodegen::QrCode::encode_text(&w.url, qrcodegen::QrCodeEcc::Medium) {
                            Ok(q) => {
                                let n = q.size();
                                Making::Done(w, Code::Ready(n as usize, (0..n * n).map(|i| q.get_module(i % n, i / n)).collect()))
                            }
                            Err(_) => Making::Failed,
                        },
                        None => Making::Failed,
                    }
                }
            }
        }
        if let Some((r, to)) = &self.picking {
            match r.try_recv() {
                Err(TryRecvError::Empty) => {}
                r => {
                    let (to, list) = (*to, r.unwrap_or_default());
                    self.picking = None;
                    if !list.is_empty() {
                        self.choose(list, to);
                    }
                }
            }
        }
        let Some(e) = self.engine.clone() else {
            self.refresh();
            return Ok(());
        };
        if let Making::Done(w, _) = &self.web {
            w.tidy();
            // The page lives on while a phone still sends or takes something.
            if self.place == Place::Near && !w.busy() {
                self.drop_web();
            }
        }
        // What was sent and is over is shown for a while under its device.
        let jobs = e.jobs();
        for (id, over) in self.sent.values_mut() {
            if over.is_none() && jobs.iter().any(|j| j.id == *id && j.stage.over()) {
                *over = Some(Instant::now());
            }
        }
        let near = self.open && self.place == Place::Near;
        let mut lost = None;
        self.sent.retain(|_, (id, over)| {
            let Some(j) = jobs.iter().find(|j| j.id == *id) else { return false };
            let Some(t) = over else { return true };
            if near && t.elapsed() < READ {
                return true;
            }
            // Nobody saw that it went wrong.
            if !near && !matches!(j.stage, Stage::Done | Stage::Stopped) {
                lost = Some(*id);
            } else {
                e.forget(*id);
            }
            false
        });
        for j in &jobs {
            if j.stage.over() {
                self.hidden.remove(&j.id);
                // Phones that took something by the page, and questions that were answered.
                let quiet = !j.incoming && j.kind == Kind::Browser && self.place != Place::Phone;
                if (quiet || j.stage == Stage::Refused && j.incoming || self.mine.contains(&j.id)) && self.place != Place::Card(j.id) {
                    e.forget(j.id);
                }
            }
        }
        // The next one that wants to be seen.
        let shown = if let Place::Card(id) = self.place { Some(id) } else { None };
        let next = lost.or_else(|| jobs.iter().find(|j| j.incoming && !self.hidden.contains(&j.id) && !self.mine.contains(&j.id) && j.stage != Stage::Refused).map(|j| j.id));
        if let Some(id) = next.filter(|_| shown.is_none()) {
            if self.open {
                self.back = Some(self.place);
                self.go(Place::Card(id));
            } else if !full_screen() {
                self.back = None;
                self.go(Place::Card(id));
                self.appear(false)?;
            }
        }
        if let Some(j) = shown.and_then(|id| jobs.iter().find(|j| j.id == id)) {
            if j.stage == Stage::Refused && j.incoming || self.mine.contains(&j.id) && j.stage.over() {
                self.leave();
            }
        }
        self.refresh();
        Ok(())
    }

    /// Files to send; at once where a device is given too.
    fn choose(&mut self, list: Vec<PathBuf>, to: Option<u64>) {
        self.files = list;
        match to {
            Some(d) => self.send(d),
            None if self.place == Place::Phone => self.make_web(),
            None => {}
        }
        self.refresh();
    }
    fn send(&mut self, device: u64) {
        let (Some(e), Some(id)) = (&self.engine, self.ids.get(&device)) else { return };
        if let Some((old, _)) = self.sent.remove(&device) {
            e.forget(old);
        }
        if let Some(j) = e.send(id, self.files.clone()) {
            self.sent.insert(device, (j, None));
        }
    }
    fn pick(&mut self, to: Option<u64>) {
        if self.picking.is_none() {
            self.picking = Some((pick(self.hwnd, self.t("Čo chceš poslať?", "What do you want to send?"), waker(self.hwnd)), to));
        }
    }

    fn act(&mut self, b: Button) -> Result<()> {
        let card = if let Place::Card(id) = self.place { id } else { 0 };
        let e = self.engine.clone();
        match b {
            Button::Visible => {
                let on = self.engine.is_none();
                set_on(on);
                self.set.on = Some(on);
                if on { self.switch_on() } else { self.switch_off() }
            }
            Button::Close => {
                self.vanish();
                self.place = Place::Near;
            }
            Button::Clear => self.files.clear(),
            Button::Pick => self.pick(None),
            Button::Code => {
                self.make_web();
                self.place = Place::Phone;
            }
            Button::Back => self.place = if matches!(self.place, Place::Enter | Place::Mine) { Place::Add } else { Place::Near },
            Button::Add => self.place = Place::Add,
            Button::Enter => (self.place, self.count) = (Place::Enter, 0),
            Button::Mine | Button::Fresh => {
                if let Some(e) = e {
                    e.show_code();
                }
                self.place = Place::Mine;
            }
            Button::Again => {
                if let Some(e) = e {
                    e.enter_code(self.digits.iter().collect());
                }
            }
            Button::Forget(d) => {
                if let (Some(e), Some(id)) = (e, self.ids.get(&d)) {
                    e.untrust(id);
                }
            }
            Button::Digit(_) => {}
            Button::Device(d) => {
                let live = self.sent.get(&d).filter(|s| s.1.is_none()).map(|s| s.0);
                match (live, &e) {
                    (Some(j), Some(e)) => e.cancel(j),
                    _ if self.files.is_empty() => self.pick(Some(d)),
                    _ => self.send(d),
                }
            }
            Button::No => {
                if let Some(e) = e {
                    e.answer(card, false);
                }
                self.leave();
            }
            Button::Yes => {
                if let Some(e) = e {
                    e.answer(card, true);
                }
            }
            Button::Enough | Button::Done => self.leave(),
            Button::Cancel => {
                self.mine.insert(card);
                if let Some(e) = e {
                    e.cancel(card);
                }
                self.leave();
            }
            Button::Hide => {
                self.hidden.insert(card);
                self.leave();
            }
            Button::Show => {
                let place = e.and_then(|e| e.jobs().into_iter().find(|j| j.id == card)).and_then(|j| j.places.into_iter().next());
                if let Some(p) = place {
                    show(&p, self.set.files);
                }
                self.back = None;
                self.leave();
            }
        }
        self.pairing();
        self.refresh();
        Ok(())
    }

    // The window

    /// `asked` by the user: in the middle and in front. Otherwise at the top, without taking the keys.
    fn appear(&mut self, asked: bool) -> Result<()> {
        unsafe {
            if !self.open {
                self.show = Spring::at(0.0);
                self.refresh();
                let mut p = POINT::default();
                let _ = GetCursorPos(&mut p);
                let mon = MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY);
                let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
                let _ = GetMonitorInfoW(mon, &mut m);
                let (mut dx, mut dy) = (96, 96);
                let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
                let r = m.rcMonitor;
                self.monitor = r;
                let s = dx as f32 / 96.0;
                // Tall enough for every page, so that the window itself never changes.
                let (w, h) = (((W + 2.0 * MARGIN) * s) as i32, ((MOST + 2.0 * MARGIN) * s) as i32);
                let x = r.left + (width(r) - w) / 2;
                // Below the island.
                let y = if asked { r.top + (height(r) - h) * 2 / 5 } else { r.top + ((58.0 - MARGIN + 6.0) * s) as i32 };
                self.surf.place(RECT { left: x, top: y.max(r.top), right: x + w, bottom: y.max(r.top) + h }, s)?;
                (self.open, self.opened, self.waiting) = (true, Instant::now(), Some(Instant::now()));
                self.reduced = !animations();
                self.tall = Spring::at(self.page.height());
                self.fresh = Spring::at(1.0);
                self.surf.plain();
                self.fit();
                self.draw(false)?;
                let _ = ShowWindow(self.hwnd, if asked { SW_SHOW } else { SW_SHOWNOACTIVATE });
                self.watch_background();
                self.search();
            }
            let still = if asked { Default::default() } else { SWP_NOACTIVATE };
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW | still);
            if asked {
                let _ = SetForegroundWindow(self.hwnd);
                let _ = SetFocus(Some(self.hwnd));
            }
        }
        Ok(())
    }
    fn watch_background(&mut self) {
        let seen = self.set.glass && (unsafe { SetWindowDisplayAffinity(self.hwnd, capture::affinity(true)) }.is_ok() || !capture::hides());
        if seen {
            capture::start(self.hwnd, WM_BACKGROUND, vec![(self.surf.area, self.surf.slot.clone())]);
            capture::set_active(1);
        } else {
            self.waiting = self.waiting.map(|t| t - PATIENCE);
        }
    }
    fn vanish(&mut self) {
        if !self.open {
            return;
        }
        (self.open, self.waiting, self.until, self.drag) = (false, None, None, None);
        self.show.to = 0.0;
        self.pairing();
        self.files.clear();
        self.search();
        capture::stop();
        capture::set_active(0);
    }
    /// What lies under the empty part of the window can be clicked.
    fn fit(&mut self) {
        let h = ((self.tall.x.max(self.tall.to) + 2.0 * MARGIN) * self.surf.s).ceil() as i32;
        if h != self.region {
            self.region = h;
            // Windows takes the region over.
            unsafe { SetWindowRgn(self.hwnd, Some(CreateRectRgn(0, 0, width(self.surf.area), h)), false) };
        }
    }

    fn event(&mut self, e: Event) -> Result<()> {
        let at = |s: f32| ((e.l.0 as i16) as f32 / s - MARGIN, ((e.l.0 >> 16) as i16) as f32 / s - MARGIN);
        let p = at(self.surf.s);
        let hit = |a: &App| a.page.at(p, a.row.x);
        match e.m {
            WM_NEWS => {
                NEWS.store(false, SeqCst);
                self.news()?;
            }
            WM_OPEN => {
                let list = PATHS.take();
                if self.set.on.is_none() {
                    // Whoever opens it wants to use it.
                    self.set.on = Some(true);
                    set_on(true);
                }
                if self.set.on == Some(true) {
                    self.switch_on();
                }
                if !list.is_empty() {
                    self.files = list;
                }
                if !matches!(self.place, Place::Card(_)) {
                    self.place = Place::Near;
                } else if self.back.is_none() {
                    self.back = Some(Place::Near);
                }
                self.refresh();
                self.account.ask();
                self.appear(true)?;
            }
            WM_CLOSE => self.quit = true,
            m if m == changed() => {
                let old = std::mem::replace(&mut self.set, settings());
                if let Some(c) = accent_color() {
                    draw::set_accent(c);
                }
                self.surf.dirty = true;
                self.who();
                if self.set.on == Some(true) {
                    self.switch_on();
                } else if self.engine.is_some() && self.set.on == Some(false) {
                    self.switch_off();
                }
                if self.open && old.glass != self.set.glass {
                    self.surf.plain();
                    self.watch_background();
                }
                self.refresh();
            }
            WM_BACKGROUND if self.open => {
                self.surf.take_background([MARGIN, MARGIN, W, self.tall.to]);
                if self.waiting.take().is_some() {
                    self.surf.light.x = self.surf.light.to;
                    self.show.aim(1.0, 0.0);
                }
            }
            WM_DROPFILES => {
                let (list, p) = dropped(HDROP(e.w.0 as _));
                if self.open && !list.is_empty() && self.engine.is_some() && !matches!(self.place, Place::Card(_)) {
                    let p = (p.x as f32 / self.surf.s - MARGIN, p.y as f32 / self.surf.s - MARGIN);
                    let to = match self.page.at(p, self.row.x) {
                        Some(Button::Device(d)) => Some(d),
                        _ => None,
                    };
                    self.choose(list, to);
                }
            }
            _ if !self.open => {}
            WM_DISPLAYCHANGE => {
                let files = std::mem::take(&mut self.files);
                self.vanish();
                self.files = files;
                self.appear(false)?;
            }
            WM_MOUSEMOVE => {
                if let Some((from, was)) = self.drag {
                    let mut now = POINT::default();
                    let _ = unsafe { GetCursorPos(&mut now) };
                    // The glass can look at one monitor only.
                    let (m, w, h) = (self.monitor, width(was), height(was));
                    let x = (was.left + now.x - from.x).clamp(m.left, (m.right - w).max(m.left));
                    let y = (was.top + now.y - from.y).clamp(m.top, (m.bottom - h).max(m.top));
                    let _ = self.surf.place(RECT { left: x, top: y, right: x + w, bottom: y + h }, self.surf.s);
                    capture::move_area(0, self.surf.area);
                    return Ok(());
                }
                if !self.inside {
                    self.inside = true;
                    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.hwnd, dwHoverTime: 0 };
                    let _ = unsafe { TrackMouseEvent(&mut t) };
                }
                self.point(hit(self));
            }
            WM_MOUSELEAVE => {
                self.inside = false;
                self.point(None);
                // Time to read it begins again.
                self.until = self.until.map(|t| t.max(Instant::now() + Duration::from_secs(2)));
            }
            WM_MOUSEWHEEL => {
                let step = if (e.w.0 >> 16) as i16 > 0 { -1.0 } else { 1.0 };
                self.row.to = (self.row.to + step).clamp(0.0, view::last_row(&self.page) as f32);
                self.surf.dirty = true;
            }
            WM_LBUTTONDOWN => {
                self.held = hit(self);
                match self.held {
                    Some(b) => self.feels.down(b),
                    None => {
                        let mut now = POINT::default();
                        let _ = unsafe { GetCursorPos(&mut now) };
                        self.drag = Some((now, self.surf.area));
                    }
                }
                unsafe { SetCapture(self.hwnd) };
                self.surf.dirty = true;
            }
            WM_LBUTTONUP => {
                let b = hit(self);
                self.feels.up();
                let held = self.held.take();
                self.drag = None;
                let _ = unsafe { ReleaseCapture() };
                self.surf.dirty = true;
                if let Some(b) = held.filter(|h| Some(*h) == b) {
                    self.act(b)?;
                }
                let o = self.page.at(p, self.row.x);
                self.point(o.filter(|_| self.open));
            }
            WM_CAPTURECHANGED => {
                self.feels.up();
                (self.held, self.drag) = (None, None);
                self.surf.dirty = true;
            }
            WM_KEYDOWN if e.l.0 >> 30 & 1 == 0 && self.opened.elapsed() > CARE => {
                let over = |s: &Stage| s.over();
                match (VIRTUAL_KEY(e.w.0 as u16), &self.page) {
                    (VK_ESCAPE, Page::Add { .. } | Page::Enter { .. } | Page::Mine { .. }) => self.act(Button::Back)?,
                    (VK_RETURN | VK_ESCAPE, Page::Added { .. }) => self.act(Button::Done)?,
                    (k, Page::Enter { .. }) => self.write(k),
                    (VK_RETURN, Page::Card { job, .. }) if job.stage == Stage::Ask => self.act(Button::Yes)?,
                    (VK_RETURN | VK_ESCAPE, Page::Card { job, .. }) if over(&job.stage) => self.act(Button::Enough)?,
                    // A question stays until it is answered.
                    (VK_ESCAPE, Page::Card { job, .. }) if job.stage != Stage::Ask => self.act(Button::Hide)?,
                    (VK_ESCAPE, Page::Phone { .. }) => self.act(Button::Back)?,
                    (VK_ESCAPE, Page::Near { .. }) => self.act(Button::Close)?,
                    _ => {}
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn point(&mut self, o: Option<Button>) {
        if o != self.over {
            (self.over, self.surf.dirty) = (o, true);
        }
        pointer::shape(if o.is_some() { IDC_HAND } else { IDC_ARROW });
    }

    fn step(&mut self, dt: f32) -> bool {
        if self.waiting.is_some_and(|t| t.elapsed() >= PATIENCE) {
            self.waiting = None;
            self.show.aim(1.0, 0.0);
        }
        if self.until.is_some_and(|t| Instant::now() > t) && !self.inside && self.open {
            self.leave();
        }
        if self.reduced {
            for s in [&mut self.tall, &mut self.fresh, &mut self.row, &mut self.bar, &mut self.at] {
                *s = Spring::at(s.to);
            }
        }
        let mut busy = if self.open { self.show.step(dt, 420.0, 27.0, 0.002) } else { self.show.step(dt, 700.0, 53.0, 0.01) };
        busy |= self.tall.step(dt, 380.0, 31.0, 0.2);
        busy |= self.fresh.step(dt, 240.0, 31.0, 0.004);
        busy |= self.bar.step(dt, 60.0, 16.0, 0.001);
        busy |= self.at.step(dt, 420.0, 34.0, 0.003);
        busy |= self.shake.step(dt, 900.0, 13.0, 0.05);
        let blink = matches!(self.page, Page::Enter { .. }) && (self.looks.elapsed().as_secs_f32() * 0.9).fract() < 0.55;
        self.surf.dirty |= std::mem::replace(&mut self.blink, blink) != blink;
        busy |= self.row.step(dt, 260.0, 30.0, 0.002);
        busy |= self.surf.light.step(dt, 120.0, 22.0, 0.01);
        // The rings of the search.
        busy |= self.open && !self.reduced && matches!(&self.page, Page::Near { on: true, peers, .. } if peers.is_empty());
        let on = self.engine.is_some();
        busy | self.feels.step(dt, self.reduced, self.page.buttons(0.0).into_iter().map(|b| (b.0, b.0 == Button::Visible && on)).chain(self.page.fields()), self.over)
    }
    fn draw(&mut self, sync: bool) -> Result<()> {
        self.surf.dirty = false;
        self.fit();
        let far = if self.open { 0.90 } else { 0.95 };
        let (k, a) = (far + (1.0 - far) * self.show.x, (self.show.x * if self.open { 1.6 } else { 1.0 }).clamp(0.0, 1.0));
        let h = self.tall.x;
        let at = View { k, x: MARGIN + W / 2.0 * (1.0 - k), y: MARGIN + h / 2.0 * (1.0 - k) };
        let m = Motion { time: self.looks.elapsed().as_secs_f32(), bar: self.bar.x, row: self.row.x, at: self.at.x, shake: self.shake.x };
        self.surf.frame(view::shape(k, h, a), self.set.glass as u8 as f32, sync, |i, light| {
            i.view(at);
            view::draw(i, &self.page, self.set.sk, light, m, &self.feels, at, self.fresh.x.clamp(0.0, 1.0));
        })
    }

    /// How long nothing has to be done, in milliseconds.
    fn rest(&self, busy: bool) -> u32 {
        if busy {
            return 0;
        }
        let jobs = self.engine.as_ref().map(|e| e.jobs()).unwrap_or_default();
        let live = jobs.iter().any(|j| matches!(j.stage, Stage::Moving));
        let mut n = u32::MAX;
        if self.waiting.is_some() {
            n = 8;
        } else if self.open && live {
            n = 100;
        } else if self.open && matches!(self.page, Page::Enter { .. } | Page::Mine { .. }) {
            n = 100;
        } else if self.open && (self.until.is_some() || !self.sent.is_empty() || matches!(self.page, Page::Near { .. } | Page::Phone { .. })) {
            n = 500;
        } else if !jobs.is_empty() || matches!(self.web, Making::Done(..)) {
            // A question that waits for the end of a game, or a page still in use.
            n = 1000;
        }
        n
    }
}

fn make() -> Result<App> {
    unsafe {
        let hi: HINSTANCE = GetModuleHandleW(None)?.into();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hi, hCursor: LoadCursorW(None, IDC_ARROW)?, lpszClassName: CLASS, ..Default::default() });
        let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP, CLASS, w!("uDrop"), WS_POPUP, 0, 0, 10, 10, None, None, Some(hi), None)?;
        DragAcceptFiles(hwnd, true);
        if let Some(c) = accent_color() {
            draw::set_accent(c);
        }
        let zero = Spring::at(0.0);
        let me = device::look().name;
        let page = Page::Near { on: false, me: me.clone(), files: None, peers: vec![], late: false };
        let now = Instant::now();
        Ok(App {
            hwnd,
            set: settings(),
            me,
            account: Follow::default(),
            engine: None,
            surf: Surface::new(hwnd),
            monitor: RECT::default(),
            place: Place::Near,
            tall: Spring::at(page.height()),
            page,
            back: None,
            files: vec![],
            ids: HashMap::new(),
            sent: HashMap::new(),
            hidden: HashSet::new(),
            mine: HashSet::new(),
            picking: None,
            web: Making::No,
            seen: None,
            digits: ['0'; 6],
            count: 0,
            added: None,
            looks: now,
            scanned: false,
            open: false,
            opened: now,
            waiting: None,
            reduced: false,
            show: zero,
            fresh: Spring::at(1.0),
            bar: zero,
            row: zero,
            at: zero,
            shake: zero,
            blink: false,
            feels: Default::default(),
            over: None,
            held: None,
            inside: false,
            drag: None,
            region: 0,
            until: None,
            quit: false,
        })
    }
}

fn run(a: &mut App) -> Result<()> {
    let (mut last, mut visible, mut lost, mut awake) = (Instant::now(), false, 0, false);
    let mut looked = Instant::now();
    while !a.quit {
        let mut m = MSG::default();
        unsafe {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        while let Some(e) = EVENTS.with_borrow_mut(|q| q.pop_front()) {
            a.event(e)?;
        }
        // Progress is counted without a word.
        if looked.elapsed() >= Duration::from_millis(100) {
            looked = Instant::now();
            a.news()?;
            if let Some(e) = &a.engine {
                if a.open && !a.scanned && a.looks.elapsed() > Duration::from_secs(3) {
                    a.scanned = true;
                    if e.devices().is_empty() {
                        e.scan();
                    }
                }
                // The computer must not fall asleep in the middle.
                let live = e.jobs().iter().any(|j| j.stage == Stage::Moving);
                if live != std::mem::replace(&mut awake, live) {
                    unsafe { SetThreadExecutionState(if live { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS }) };
                }
            }
        }
        let dt = last.elapsed().as_secs_f32().min(0.033);
        last = Instant::now();
        let busy = a.step(dt);
        let now = a.open || a.show.x > 0.0;
        if now && (busy || a.surf.dirty) {
            match a.draw(true) {
                Ok(()) => lost = 0,
                Err(e) => {
                    log(&format!("drawing: {e}"));
                    lost += 1;
                    if lost > 5 {
                        return Err(e);
                    }
                    std::thread::sleep(Duration::from_millis(200));
                    a.surf.build()?;
                    a.watch_background();
                }
            }
        }
        if visible && !now {
            unsafe {
                let _ = ShowWindow(a.hwnd, SW_HIDE);
                // Nothing of the picture stays in memory while it waits.
                if let Some(mut i) = a.surf.ink.take() {
                    i.g.release();
                }
                a.surf.plain();
                let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
            }
        }
        visible = now;
        // Without being seen by others there is nothing to wait for.
        if !now && a.engine.is_none() && a.picking.is_none() && EVENTS.with_borrow(|q| q.is_empty()) {
            return Ok(());
        }
        let rest = a.rest(now && busy);
        if rest > 0 && EVENTS.with_borrow(|q| q.is_empty()) {
            unsafe { MsgWaitForMultipleObjectsEx(None, rest, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
            last = Instant::now() - Duration::from_millis(8);
        }
    }
    Ok(())
}

/// Hands over to the one that runs already.
fn hand_over(files: &[PathBuf]) {
    let start = Instant::now();
    // It may be only starting.
    let h = loop {
        match unsafe { FindWindowW(CLASS, None) } {
            Ok(h) => break h,
            Err(_) if start.elapsed() < Duration::from_secs(3) => std::thread::sleep(Duration::from_millis(50)),
            Err(_) => return,
        }
    };
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let _ = AllowSetForegroundWindow(pid);
        if !files.is_empty() {
            let s = files.iter().map(|f| f.to_string_lossy()).collect::<Vec<_>>().join("\0");
            let c = COPYDATASTRUCT { dwData: FILES, cbData: s.len() as u32, lpData: s.as_ptr() as _ };
            SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&c as *const _ as _), SMTO_ABORTIFHUNG, 3000, None);
        }
        let _ = PostMessageW(Some(h), WM_OPEN, WPARAM(0), LPARAM(0));
    }
}

/// Keeps the devices of the account as the server has them, on a thread of its own.
#[derive(Default)]
struct Follow(Option<std::sync::mpsc::Sender<()>>);
impl Follow {
    fn start(&mut self) {
        if self.0.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.0 = Some(tx);
        std::thread::spawn(move || {
            loop {
                // Does nothing while nobody is signed in; what changed comes as a message of the settings.
                let _ = account::refresh();
                match rx.recv_timeout(std::time::Duration::from_secs(30 * 60)) {
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                    _ => while rx.try_recv().is_ok() {},
                }
            }
        });
    }
    /// Sooner than in half an hour.
    fn ask(&self) {
        if let Some(tx) = &self.0 {
            let _ = tx.send(());
        }
    }
}

/// `--background` waits hidden for others, and only where it was used before. Anything else is a file to send.
pub fn main(args: &[String]) {
    #[cfg(feature = "shots")]
    if let ["--shots", dir] = args.iter().map(|a| a.as_str()).collect::<Vec<_>>()[..] {
        return crate::shots::run(dir).unwrap();
    }
    std::panic::set_hook(Box::new(|p| log(&format!("crash: {p}"))));
    let quiet = args.iter().any(|a| a == "--background");
    let files: Vec<PathBuf> = args.iter().filter(|a| !a.starts_with("--")).filter_map(|a| std::path::absolute(a).ok()).filter(|p| p.exists()).collect();
    if quiet && settings().on != Some(true) {
        return;
    }
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let Ok(_one) = CreateMutexW(None, false, w!("Local\\UltraDrop")) else { return };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if !quiet {
                hand_over(&files);
            }
            return;
        }
        let mut a = match make() {
            Ok(a) => a,
            Err(e) => return log(&format!("no window: {e}")),
        };
        if quiet {
            a.switch_on();
        } else {
            PATHS.set(files);
            let _ = PostMessageW(Some(a.hwnd), WM_OPEN, WPARAM(0), LPARAM(0));
            // Waits for it, as without anything to do this would end.
            let _ = MsgWaitForMultipleObjectsEx(None, 1000, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        }
        if let Err(e) = run(&mut a) {
            log(&format!("stopped: {e}"));
        }
        a.switch_off();
        capture::stop();
        // Others hear about the end of a transfer.
        std::thread::sleep(Duration::from_millis(150));
    }
}
