//! Finds devices, asks, sends and receives. Knows nothing about windows: whoever shows it calls
//! `jobs` and `devices` after each `wake`.
use crate::{
    http::Wire,
    names, tls,
    wire::{self, *},
};
use socket2::{Domain, Protocol, SockAddr, SockRef, Socket, Type};
use std::{
    collections::HashMap,
    fs, io,
    io::{Read, Write},
    net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream, UdpSocket},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
        Arc, Condvar, Mutex, MutexGuard,
    },
    time::{Duration, Instant},
};

const SECOND: Duration = Duration::from_secs(1);
/// How long a question waits for its answer.
const PATIENCE: Duration = Duration::from_secs(300);
/// A device that has not been heard for this long is gone.
const GONE: Duration = Duration::from_secs(35);
/// A transfer in which nothing comes any more.
const IDLE: Duration = Duration::from_secs(45);
/// After a no, the same address cannot ask again at once.
const QUIET: Duration = Duration::from_secs(6);
const MOST_FILES: usize = 20_000;
const CHUNK: usize = 256 << 10;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Phone,
    Mac,
    Windows,
    Computer,
    Browser,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    /// The fingerprint of its certificate.
    pub id: String,
    pub name: String,
    pub kind: Kind,
    addr: SocketAddr,
    seen: Instant,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Stage {
    /// Someone wants to send something here.
    Ask,
    /// The other side is being asked.
    Waiting,
    Moving,
    Done,
    Refused,
    Stopped,
    /// `gone`, `busy`, `pin`, `changed`, `empty`, `many`, `write` or `read`
    Failed(&'static str),
}
impl Stage {
    pub fn over(&self) -> bool {
        !matches!(self, Stage::Ask | Stage::Waiting | Stage::Moving)
    }
}
/// One transfer, either way.
#[derive(Clone, Debug)]
pub struct Job {
    pub id: u64,
    pub incoming: bool,
    pub peer: String,
    pub kind: Kind,
    /// Name of the first file, and how many there are.
    pub first: String,
    pub count: usize,
    pub total: u64,
    pub done: u64,
    pub stage: Stage,
    /// A message instead of files.
    pub text: Option<String>,
    /// What was received.
    pub places: Vec<PathBuf>,
}

struct Wanted {
    file: File,
    token: String,
    busy: bool,
    done: bool,
}
/// What the network side knows about the transfer that comes in.
struct Session {
    job: u64,
    id: String,
    who: (IpAddr, Option<String>),
    back: u16,
    files: HashMap<String, Wanted>,
    touched: Instant,
    inbox: Inbox,
}
/// Folders of one transfer: a new one for each at the top, so nothing old is mixed in.
#[derive(Clone, Default)]
pub(crate) struct Inbox(Arc<Mutex<HashMap<String, PathBuf>>>);

#[derive(Default)]
struct State {
    devices: Vec<Device>,
    jobs: Vec<Job>,
    session: Option<Session>,
    /// Connections of transfers, cut to stop them.
    wires: HashMap<u64, TcpStream>,
    quiet: HashMap<IpAddr, Instant>,
    next: u64,
    /// How the last ones ended, for those who ask after they were forgotten.
    ended: Vec<(u64, Stage)>,
}

pub struct Engine {
    me: tls::Me,
    pub name: Mutex<String>,
    kind: &'static str,
    port: u16,
    pub inbox: Mutex<PathBuf>,
    state: Mutex<State>,
    turn: Condvar,
    wake: Box<dyn Fn() + Send + Sync>,
    udp: Option<UdpSocket>,
    end: AtomicBool,
    /// Someone looks at the list of devices.
    pub looking: AtomicBool,
    calls: AtomicUsize,
    scanning: AtomicBool,
}

/// Counts what runs at once; `None` when it is too much.
struct Turn<'a>(&'a AtomicUsize);
impl<'a> Turn<'a> {
    fn take(n: &'a AtomicUsize, most: usize) -> Option<Self> {
        let t = Turn(n);
        (n.fetch_add(1, SeqCst) < most).then_some(t)
    }
}
impl Drop for Turn<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, SeqCst);
    }
}

fn kind(i: &Info) -> Kind {
    let model = i.device_model.as_deref().unwrap_or("").to_lowercase();
    match i.device_type.as_deref() {
        Some("mobile") => Kind::Phone,
        Some("web") => Kind::Browser,
        _ if model.contains("mac") => Kind::Mac,
        _ if model.contains("windows") || model == MODEL.to_lowercase() => Kind::Windows,
        _ => Kind::Computer,
    }
}

/// IPv4 addresses of this computer, without those that lead nowhere.
pub fn addresses() -> Vec<Ipv4Addr> {
    let mut v: Vec<_> = if_addrs::get_if_addrs().unwrap_or_default().into_iter().filter_map(|i| if let IpAddr::V4(a) = i.ip() { (!a.is_loopback() && !a.is_link_local()).then_some(a) } else { None }).collect();
    v.sort();
    v
}

impl Engine {
    /// `dir` keeps our certificate, `inbox` gets the files. `port` 0 takes any.
    pub fn start(dir: &Path, inbox: PathBuf, name: String, port: u16, wake: Box<dyn Fn() + Send + Sync>) -> Result<Arc<Engine>, String> {
        let me = tls::Me::load(&dir.join("drop.pem"))?;
        let conf = me.server()?;
        let any = |p| TcpListener::bind((Ipv4Addr::UNSPECIFIED, p));
        // LocalSend itself may run here and hold the usual port; others learn ours when we call.
        let listener = any(port).or_else(|_| any(0)).map_err(|e| e.to_string())?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let e = Arc::new(Engine {
            me,
            name: Mutex::new(name),
            kind: if cfg!(windows) { "desktop" } else { "headless" },
            port,
            inbox: Mutex::new(inbox),
            state: Default::default(),
            turn: Condvar::new(),
            wake,
            udp: multicast().ok(),
            end: AtomicBool::new(false),
            looking: AtomicBool::new(false),
            calls: AtomicUsize::new(0),
            scanning: AtomicBool::new(false),
        });
        let s = e.clone();
        std::thread::spawn(move || {
            let open = AtomicUsize::new(0);
            std::thread::scope(|t| {
                for tcp in listener.incoming() {
                    if s.end.load(SeqCst) {
                        break;
                    }
                    let Ok(tcp) = tcp else {
                        std::thread::sleep(Duration::from_millis(50));
                        continue;
                    };
                    let (s, conf, open) = (&s, conf.clone(), &open);
                    let Some(turn) = Turn::take(open, 48) else { continue };
                    t.spawn(move || {
                        let _turn = turn;
                        let _ = s.serve(tcp, conf);
                    });
                }
            });
        });
        let s = e.clone();
        std::thread::spawn(move || s.hear());
        let s = e.clone();
        std::thread::spawn(move || s.keep());
        Ok(e)
    }
    pub fn stop(&self) {
        self.end.store(true, SeqCst);
        // Wakes the listener.
        let _ = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, self.port).into(), SECOND);
    }
    fn st(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn info(&self) -> Info {
        Info {
            alias: self.name.lock().unwrap().clone(),
            version: "2.1".into(),
            device_model: Some(MODEL.into()),
            device_type: Some(self.kind.into()),
            fingerprint: self.me.fingerprint.clone(),
            port: self.port,
            protocol: "https".into(),
            ..Default::default()
        }
    }

    pub fn devices(&self) -> Vec<Device> {
        self.st().devices.clone()
    }
    pub fn jobs(&self) -> Vec<Job> {
        self.st().jobs.clone()
    }
    /// Forgets a transfer that is over.
    pub fn forget(&self, id: u64) {
        self.st().jobs.retain(|j| j.id != id || !j.stage.over());
    }

    // Transfers in general

    pub(crate) fn begin(&self, j: Job) -> u64 {
        let mut s = self.st();
        s.next += 1;
        let id = s.next;
        s.jobs.push(Job { id, ..j });
        // Only what is still of interest.
        while s.jobs.len() > 20 {
            let Some(n) = s.jobs.iter().position(|j| j.stage.over()) else { break };
            s.jobs.remove(n);
        }
        drop(s);
        (self.wake)();
        id
    }
    pub(crate) fn stage(&self, id: u64) -> Stage {
        let s = self.st();
        let ended = || s.ended.iter().find(|e| e.0 == id).map(|e| e.1.clone());
        s.jobs.iter().find(|j| j.id == id).map(|j| j.stage.clone()).or_else(ended).unwrap_or(Stage::Stopped)
    }
    /// Moves on, unless it is over already.
    pub(crate) fn turn(&self, id: u64, to: Stage) {
        let mut s = self.st();
        if let Some(j) = s.jobs.iter_mut().find(|j| j.id == id && !j.stage.over()) {
            j.stage = to.clone();
        }
        if to.over() {
            s.wires.remove(&id);
            if !s.ended.iter().any(|e| e.0 == id) {
                s.ended.push((id, to));
                let n = s.ended.len().saturating_sub(100);
                s.ended.drain(..n);
            }
        }
        drop(s);
        self.turn.notify_all();
        (self.wake)();
    }
    /// Counts bytes; false when it was stopped.
    pub(crate) fn moved(&self, id: u64, n: i64) -> bool {
        let mut s = self.st();
        if let Some(x) = s.session.as_mut().filter(|x| x.job == id) {
            x.touched = Instant::now();
        }
        match s.jobs.iter_mut().find(|j| j.id == id) {
            Some(j) => {
                j.done = j.done.saturating_add_signed(n);
                j.stage == Stage::Moving
            }
            None => false,
        }
    }
    pub(crate) fn landed(&self, id: u64, p: PathBuf) {
        if let Some(j) = self.st().jobs.iter_mut().find(|j| j.id == id) {
            j.places.push(p);
        }
    }
    /// The user's answer to a question.
    pub fn answer(&self, id: u64, yes: bool) {
        if self.stage(id) == Stage::Ask {
            let text = self.st().jobs.iter().any(|j| j.id == id && j.text.is_some());
            self.turn(id, if !yes { Stage::Refused } else if text { Stage::Done } else { Stage::Moving });
        }
    }
    /// The user stops a transfer, whichever way it goes.
    pub fn cancel(self: &Arc<Self>, id: u64) {
        let (wire, back) = {
            let mut s = self.st();
            let back = s.session.as_ref().filter(|x| x.job == id).map(|x| (SocketAddr::new(x.who.0, x.back), x.who.1.clone(), x.id.clone()));
            (s.wires.remove(&id), back)
        };
        self.turn(id, Stage::Stopped);
        if let Some(w) = wire {
            let _ = w.shutdown(Shutdown::Both);
        }
        if let Some((addr, Some(who), session)) = back {
            let e = self.clone();
            std::thread::spawn(move || e.say_stop(addr, &who, &session));
        }
    }
    fn say_stop(&self, addr: SocketAddr, who: &str, session: &str) {
        let _ = self.call(addr, Some(who)).and_then(|(mut w, _)| {
            w.ask(&addr.to_string(), &format!("{API}cancel?sessionId={}", encode(session)), "application/json", 0)?;
            w.out().flush()?;
            w.answer()
        });
    }

    // Finding each other

    fn call(&self, addr: SocketAddr, want: Option<&str>) -> io::Result<(Wire<impl Read + Write + use<>>, String)> {
        let tcp = TcpStream::connect_timeout(&addr, 3 * SECOND)?;
        ready(&tcp, 8 * SECOND)?;
        let (s, who) = self.me.connect(tcp, want)?;
        Ok((Wire::new(s), who))
    }
    /// Tells a device about us and learns about it. True when it answered.
    fn greet(&self, addr: SocketAddr, want: Option<&str>) -> bool {
        let r = self.call(addr, want).and_then(|(mut w, who)| {
            let body = serde_json::to_vec(&self.info())?;
            w.ask(&addr.to_string(), &format!("{API}register"), "application/json", body.len() as u64)?;
            w.out().write_all(&body)?;
            w.out().flush()?;
            let h = w.answer()?;
            let b = w.whole(64 << 10)?;
            if h.status != 200 {
                return Err(io::ErrorKind::InvalidData.into());
            }
            Ok((serde_json::from_slice::<Info>(&b)?, who))
        });
        r.map(|(i, who)| self.met(addr, i, who)).is_ok()
    }
    /// `who` is proven, the rest is only what the device says.
    fn met(&self, addr: SocketAddr, i: Info, who: String) {
        if who == self.me.fingerprint || addr.port() == 0 {
            return;
        }
        let name = shown(&i.alias, 60);
        let d = Device { name: if name.is_empty() { "?".into() } else { name }, kind: kind(&i), id: who, addr, seen: Instant::now() };
        let mut s = self.st();
        let many = s.devices.len() >= 200;
        let new = match s.devices.iter_mut().find(|o| o.id == d.id) {
            Some(o) => {
                let same = (&o.name, o.kind) == (&d.name, d.kind);
                *o = d;
                !same
            }
            None if !many => {
                s.devices.push(d);
                true
            }
            None => false,
        };
        drop(s);
        if new {
            (self.wake)();
        }
    }
    /// Says hello on every network of this computer.
    pub fn announce(&self) {
        let Some(u) = &self.udp else { return };
        let m = serde_json::to_vec(&Info { announce: Some(true), ..self.info() }).unwrap_or_default();
        for a in addresses() {
            // Fails where it is joined already.
            let _ = u.join_multicast_v4(&GROUP, &a);
            if SockRef::from(u).set_multicast_if_v4(&a).is_ok() {
                let _ = u.send_to(&m, (GROUP, PORT));
            }
        }
    }
    fn hear(self: Arc<Self>) {
        let Some(u) = &self.udp else { return };
        let _ = u.set_read_timeout(Some(SECOND));
        let mut b = [0; 4096];
        let mut last: HashMap<IpAddr, Instant> = HashMap::new();
        while !self.end.load(SeqCst) {
            let Ok((n, from)) = u.recv_from(&mut b) else {
                // Windows reports here that an earlier message did not arrive.
                std::thread::sleep(Duration::from_millis(5));
                continue;
            };
            let Ok(i) = serde_json::from_slice::<Info>(&b[..n]) else { continue };
            // What is not encrypted is left out.
            if i.fingerprint == self.me.fingerprint || i.protocol != "https" || i.port == 0 {
                continue;
            }
            // Bursts and floods need one answer.
            last.retain(|_, t| t.elapsed() < SECOND);
            if last.len() > 300 || last.contains_key(&from.ip()) {
                continue;
            }
            last.insert(from.ip(), Instant::now());
            let e = self.clone();
            std::thread::spawn(move || {
                let Some(_turn) = Turn::take(&e.calls, 24) else { return };
                e.greet(SocketAddr::new(from.ip(), i.port), Some(&i.fingerprint));
            });
        }
    }
    /// Asks every address nearby, for networks that do not pass hellos on.
    pub fn scan(self: &Arc<Self>) {
        if self.scanning.swap(true, SeqCst) {
            return;
        }
        let e = self.clone();
        std::thread::spawn(move || {
            let own = addresses();
            let private = own.iter().filter(|a| a.is_private()).take(3);
            let all: Vec<Ipv4Addr> = private.flat_map(|a| { let o = a.octets(); (1..255).map(move |n| Ipv4Addr::new(o[0], o[1], o[2], n)) }).filter(|a| !own.contains(a)).collect();
            let next = AtomicUsize::new(0);
            std::thread::scope(|t| {
                for _ in 0..32 {
                    t.spawn(|| {
                        while let Some(a) = all.get(next.fetch_add(1, SeqCst)).filter(|_| e.looking.load(SeqCst) && !e.end.load(SeqCst)) {
                            let addr = SocketAddr::from((*a, PORT));
                            if TcpStream::connect_timeout(&addr, Duration::from_millis(400)).is_ok() {
                                e.greet(addr, None);
                            }
                        }
                    });
                }
            });
            e.scanning.store(false, SeqCst);
        });
    }
    /// Once a second: hellos, devices that left, transfers that died.
    fn keep(self: Arc<Self>) {
        let (mut said, mut nets, mut looked) = (None::<Instant>, vec![], false);
        let mut n = 0u32;
        while !self.end.load(SeqCst) {
            let looking = self.looking.load(SeqCst);
            // Networks come and go; looking costs little.
            if n % 5 == 0 {
                let now = addresses();
                if now != nets {
                    (nets, said) = (now, None);
                }
            }
            n = n.wrapping_add(1);
            let due = looking && (!looked || said.is_some_and(|t| t.elapsed() > 8 * SECOND));
            if said.is_none() || due {
                self.announce();
                said = Some(Instant::now());
            }
            looked = looking;
            let mut s = self.st();
            s.quiet.retain(|_, t| t.elapsed() < QUIET);
            let before = s.devices.len();
            s.devices.retain(|d| !looking || d.seen.elapsed() < GONE);
            let gone = s.devices.len() != before;
            let dead = s.session.as_ref().filter(|x| x.touched.elapsed() > IDLE).map(|x| x.job);
            let dead = dead.filter(|id| s.jobs.iter().any(|j| j.id == *id && j.stage == Stage::Moving));
            drop(s);
            if gone {
                (self.wake)();
            }
            if let Some(id) = dead {
                self.turn(id, Stage::Failed("gone"));
            }
            // The place is free again once its transfer is over.
            let mut s = self.st();
            if let Some(id) = s.session.as_ref().map(|x| x.job) {
                if !s.jobs.iter().any(|j| j.id == id && !j.stage.over()) {
                    s.session = None;
                }
            }
            drop(s);
            std::thread::sleep(SECOND);
        }
    }

    // Receiving

    fn serve(self: &Arc<Self>, tcp: TcpStream, conf: Arc<rustls::ServerConfig>) -> io::Result<()> {
        ready(&tcp, 10 * SECOND)?;
        let from = tcp.peer_addr()?;
        let ip = match from.ip() {
            IpAddr::V6(a) => a.to_ipv4_mapped().map_or(from.ip(), IpAddr::V4),
            a => a,
        };
        let (s, who) = tls::accept(conf, tcp)?;
        let mut w = Wire::new(s);
        while let Some(h) = w.request()? {
            let Some(what) = h.path.strip_prefix(API) else {
                return w.respond(404, "text/plain", "Connection: close\r\n", b"");
            };
            let q = query(&h.query);
            let word = |k: &str| q.get(k).map_or("", |s| s.as_str());
            match (h.method.as_str(), what) {
                ("GET", "info") => w.json(200, &self.info())?,
                ("POST", "register") => {
                    let i: Info = serde_json::from_slice(&w.whole(64 << 10)?)?;
                    if let Some(f) = who.as_ref().filter(|f| i.fingerprint.eq_ignore_ascii_case(f) && i.protocol == "https") {
                        self.met(SocketAddr::new(ip, i.port), i.clone(), f.clone());
                    }
                    w.json(200, &self.info())?;
                }
                ("POST", "prepare-upload") => {
                    let o: Offer = serde_json::from_slice(&w.whole(16 << 20)?)?;
                    // Nobody may ask in the name of another.
                    if who.as_ref().is_some_and(|f| !o.info.fingerprint.eq_ignore_ascii_case(f)) || o.files.is_empty() {
                        return w.respond(403, "text/plain", "Connection: close\r\n", b"");
                    }
                    let tcp = w.raw().sock.try_clone()?;
                    match self.offered(ip, who.clone(), o, || quiet(&tcp)) {
                        Ok(Some(a)) => w.json(200, &a)?,
                        Ok(None) => w.respond(204, "", "", b"")?,
                        Err(status) => w.respond(status, "application/json", "", br#"{"message":"Rejected"}"#)?,
                    }
                }
                ("POST", "upload") => {
                    let status = self.upload(&mut w, (ip, who.clone()), word("sessionId"), word("fileId"), word("token"));
                    if !w.clear() {
                        return w.respond(status, "text/plain", "Connection: close\r\n", b"");
                    }
                    w.respond(status, "text/plain", "", b"")?;
                }
                ("POST", "cancel") => {
                    self.told_stop(ip, word("sessionId"));
                    w.respond(200, "text/plain", "", b"")?;
                }
                _ => w.respond(404, "text/plain", "", b"")?,
            }
            if h.closes() || self.end.load(SeqCst) || !w.clear() {
                break;
            }
        }
        Ok(())
    }

    /// Whether this address may ask now.
    pub(crate) fn may_ask(&self, ip: IpAddr) -> bool {
        self.st().quiet.get(&ip).is_none_or(|t| t.elapsed() >= QUIET)
    }
    /// Waits for the user. `there` says whether the other side still waits too.
    pub(crate) fn decided(&self, id: u64, ip: IpAddr, there: impl Fn() -> bool) -> bool {
        let begin = Instant::now();
        let mut s = self.st();
        loop {
            match s.jobs.iter().find(|j| j.id == id).map(|j| &j.stage) {
                Some(Stage::Ask) => {}
                Some(Stage::Moving | Stage::Done) => return true,
                r => {
                    if r == Some(&Stage::Refused) {
                        s.quiet.insert(ip, Instant::now());
                    }
                    return false;
                }
            }
            drop(s);
            if begin.elapsed() > PATIENCE || !there() || self.end.load(SeqCst) {
                self.turn(id, Stage::Stopped);
                return false;
            }
            s = self.turn.wait_timeout(self.st(), Duration::from_millis(250)).unwrap_or_else(|e| e.into_inner()).0;
        }
    }

    /// Asks the user. The error is the status for the other side.
    fn offered(&self, ip: IpAddr, who: Option<String>, o: Offer, there: impl Fn() -> bool) -> Result<Option<Accepted>, u16> {
        if !self.may_ask(ip) || o.files.len() > MOST_FILES {
            return Err(403);
        }
        let total = o.files.values().try_fold(0u64, |n, f| n.checked_add(f.size)).ok_or(400u16)?;
        // One text alone is a message.
        let text = o.files.values().next().filter(|f| o.files.len() == 1 && f.file_type.starts_with("text/")).and_then(|f| f.preview.clone()).filter(|t| t.len() < 1 << 20);
        let mut names: Vec<&String> = o.files.values().map(|f| &f.file_name).collect();
        names.sort();
        let first = names::clean(names[0]).pop().unwrap_or_default();
        let peer = shown(&o.info.alias, 60);
        let job = Job { id: 0, incoming: true, peer, kind: kind(&o.info), first, count: o.files.len(), total, done: 0, stage: Stage::Ask, text: text.clone(), places: vec![] };
        let session = tls::secret();
        let files = o.files.iter().map(|(k, f)| (k.clone(), Wanted { file: f.clone(), token: tls::secret(), busy: false, done: false })).collect();
        let id = {
            // One at a time, or their questions would lie on top of each other.
            let mut s = self.st();
            if s.session.as_ref().is_some_and(|x| s.jobs.iter().any(|j| j.id == x.job && !j.stage.over())) {
                return Err(409);
            }
            let id = s.next + 1;
            s.session = Some(Session { job: id, id: session.clone(), who: (ip, who), back: o.info.port, files, touched: Instant::now(), inbox: Default::default() });
            s.next = id;
            s.jobs.push(Job { id, ..job });
            id
        };
        (self.wake)();
        if !self.decided(id, ip, there) {
            return Err(403);
        }
        if text.is_some() {
            return Ok(None);
        }
        let mut s = self.st();
        let x = s.session.as_mut().filter(|x| x.job == id).ok_or(403u16)?;
        x.touched = Instant::now();
        Ok(Some(Accepted { session_id: session, files: x.files.iter().map(|(k, w)| (k.clone(), w.token.clone())).collect() }))
    }

    fn upload(&self, body: &mut impl Read, who: (IpAddr, Option<String>), session: &str, file: &str, token: &str) -> u16 {
        let (job, f, inbox) = {
            let mut s = self.st();
            let Some(x) = s.session.as_mut().filter(|x| x.id == session && x.who == who) else { return 403 };
            let (job, inbox) = (x.job, x.inbox.clone());
            let Some(w) = x.files.get_mut(file).filter(|w| w.token == token && !w.busy && !w.done) else { return 403 };
            w.busy = true;
            let f = w.file.clone();
            if !s.jobs.iter().any(|j| j.id == job && j.stage == Stage::Moving) {
                return 403;
            }
            (job, f, inbox)
        };
        let mut got = 0;
        let r = self.take(job, &f, &inbox, body, &mut got);
        let mut s = self.st();
        let mut all = false;
        if let Some(x) = s.session.as_mut().filter(|x| x.job == job) {
            x.touched = Instant::now();
            if let Some(w) = x.files.get_mut(file) {
                (w.busy, w.done) = (false, r.is_ok());
            }
            all = x.files.values().all(|w| w.done);
        }
        drop(s);
        match r {
            Ok(p) => {
                self.landed(job, p);
                if all {
                    self.turn(job, Stage::Done);
                }
                200
            }
            Err(e) => {
                self.moved(job, -(got as i64));
                // Nothing more can be written, so the rest makes no sense. A broken line may come back.
                if e == Trouble::Write {
                    self.turn(job, Stage::Failed("write"));
                }
                if e == Trouble::Sum { 422 } else { 500 }
            }
        }
    }
    fn take(&self, job: u64, f: &File, inbox: &Inbox, body: &mut impl Read, got: &mut u64) -> Result<PathBuf, Trouble> {
        let mut p = self.part(f.size)?;
        let mut sum = f.sha256.as_ref().map(|_| ring::digest::Context::new(&ring::digest::SHA256));
        let mut b = vec![0; CHUNK];
        loop {
            let n = body.read(&mut b).map_err(|_| Trouble::Line)?;
            if n == 0 {
                break;
            }
            p.write(&b[..n])?;
            if let Some(s) = &mut sum {
                s.update(&b[..n]);
            }
            *got += n as u64;
            if !self.moved(job, n as i64) {
                return Err(Trouble::Line);
            }
        }
        if let (Some(s), Some(want)) = (sum, &f.sha256) {
            if !tls::hex(s.finish().as_ref()).eq_ignore_ascii_case(want) {
                return Err(Trouble::Sum);
            }
        }
        p.finish(&f.file_name, &self.inbox.lock().unwrap().clone(), inbox)
    }
    pub(crate) fn part(&self, size: u64) -> Result<Part, Trouble> {
        let dir = self.inbox.lock().unwrap().clone();
        fs::create_dir_all(&dir).map_err(|_| Trouble::Write)?;
        let path = dir.join(format!("{}.part", tls::secret()));
        let f = fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(|_| Trouble::Write)?;
        Ok(Part { f: Some(f), path, left: size })
    }
    fn told_stop(&self, ip: IpAddr, session: &str) {
        let s = self.st();
        // While we still ask, the other side does not know the name of the session.
        let id = s.session.as_ref().filter(|x| x.who.0 == ip && (x.id == session || session.is_empty())).map(|x| x.job);
        drop(s);
        if let Some(id) = id {
            self.turn(id, Stage::Stopped);
        }
    }

    // Sending

    /// Starts to send files and folders to a device.
    pub fn send(self: &Arc<Self>, device: &str, paths: Vec<PathBuf>) -> Option<u64> {
        let d = self.st().devices.iter().find(|d| d.id == device).cloned()?;
        let e = self.clone();
        let job = Job { id: 0, incoming: false, peer: d.name.clone(), kind: d.kind, first: name(&paths[..]), count: paths.len(), total: 0, done: 0, stage: Stage::Waiting, text: None, places: vec![] };
        let id = self.begin(job);
        std::thread::spawn(move || {
            let r = e.send_all(id, &d, paths);
            e.turn(id, r.err().unwrap_or(Stage::Done));
        });
        Some(id)
    }
    fn send_all(&self, id: u64, d: &Device, paths: Vec<PathBuf>) -> Result<(), Stage> {
        let list = collect(&paths)?;
        if let Some(j) = self.st().jobs.iter_mut().find(|j| j.id == id) {
            (j.count, j.total) = (list.len(), list.iter().map(|f| f.2).sum());
        }
        (self.wake)();
        let gone = |_| Stage::Failed("gone");
        let files = list.iter().enumerate().map(|(n, (_, name, size))| (n.to_string(), File { id: n.to_string(), file_name: name.clone(), size: *size, file_type: wire::kind(name).into(), ..Default::default() }));
        let body = serde_json::to_vec(&Offer { info: self.info(), files: files.collect() }).unwrap_or_default();
        let host = d.addr.to_string();
        let mut w = self.line(id, d).map_err(gone)?;
        let ask = |w: &mut Wire<_>| {
            w.ask(&host, &format!("{API}prepare-upload"), "application/json", body.len() as u64)?;
            Write::write_all(w.out(), &body)?;
            Write::flush(w.out())?;
            w.answer()
        };
        let h = ask(&mut w).map_err(gone)?;
        let a = match h.status {
            200 => serde_json::from_slice::<Accepted>(&w.whole(16 << 20).map_err(gone)?).map_err(|_| Stage::Failed("gone"))?,
            204 => return Ok(()),
            401 => return Err(Stage::Failed("pin")),
            403 => return Err(Stage::Refused),
            409 | 429 => return Err(Stage::Failed("busy")),
            _ => return Err(Stage::Failed("gone")),
        };
        self.turn(id, Stage::Moving);
        let r = self.send_files(id, d, &host, w, h.closes(), &list, &a);
        if r.is_err() {
            self.say_stop(d.addr, &d.id, &a.session_id);
        }
        r
    }
    /// A connection that `cancel` can cut.
    fn line(&self, id: u64, d: &Device) -> io::Result<Wire<rustls::StreamOwned<rustls::ClientConnection, TcpStream>>> {
        let tcp = TcpStream::connect_timeout(&d.addr, 4 * SECOND)?;
        ready(&tcp, 10 * SECOND)?;
        let cut = tcp.try_clone()?;
        let (s, _) = self.me.connect(tcp, Some(&d.id))?;
        // People take their time to answer.
        cut.set_read_timeout(Some(PATIENCE + 20 * SECOND))?;
        cut.set_write_timeout(Some(IDLE))?;
        let mut st = self.st();
        if !st.jobs.iter().any(|j| j.id == id && !j.stage.over()) {
            return Err(io::ErrorKind::ConnectionAborted.into());
        }
        st.wires.insert(id, cut);
        drop(st);
        Ok(Wire::new(s))
    }
    #[allow(clippy::too_many_arguments)]
    fn send_files(&self, id: u64, d: &Device, host: &str, mut w: Wire<rustls::StreamOwned<rustls::ClientConnection, TcpStream>>, mut closed: bool, list: &[(PathBuf, String, u64)], a: &Accepted) -> Result<(), Stage> {
        let gone = |_| Stage::Failed("gone");
        let mut b = vec![0; CHUNK];
        for (n, (path, _, size)) in list.iter().enumerate() {
            let key = n.to_string();
            // The other side may take only some.
            let Some(token) = a.files.get(&key) else {
                self.moved(id, *size as i64);
                continue;
            };
            let target = format!("{API}upload?sessionId={}&fileId={key}&token={}", encode(&a.session_id), encode(token));
            let mut f = fs::File::open(path).map_err(|_| Stage::Failed("read"))?;
            for again in [false, true] {
                if closed {
                    w = self.line(id, d).map_err(gone)?;
                }
                // A connection left open may have been closed meanwhile; that shows only now.
                match w.ask(host, &target, "application/octet-stream", *size).and_then(|_| if *size == 0 { w.out().flush() } else { Ok(()) }) {
                    Err(_) if !again => closed = true,
                    r => {
                        r.map_err(gone)?;
                        break;
                    }
                }
            }
            let mut left = *size;
            while left > 0 {
                let most = b.len().min(left as usize);
                let n = f.read(&mut b[..most]).map_err(|_| Stage::Failed("read"))?;
                if n == 0 {
                    return Err(Stage::Failed("changed"));
                }
                w.out().write_all(&b[..n]).map_err(gone)?;
                left -= n as u64;
                if !self.moved(id, n as i64) {
                    return Err(Stage::Stopped);
                }
            }
            w.out().flush().map_err(gone)?;
            let h = w.answer().map_err(gone)?;
            match h.status {
                200 | 204 => {}
                403 => return Err(Stage::Stopped),
                _ => return Err(Stage::Failed("gone")),
            }
            closed = h.closes() || !w.clear();
        }
        Ok(())
    }
}

#[derive(PartialEq, Debug)]
pub(crate) enum Trouble {
    Line,
    Write,
    Sum,
}
/// A file on its way; it goes away unless it is finished.
pub(crate) struct Part {
    f: Option<fs::File>,
    path: PathBuf,
    left: u64,
}
impl Part {
    /// Never more than was agreed on.
    pub fn write(&mut self, b: &[u8]) -> Result<(), Trouble> {
        self.left = self.left.checked_sub(b.len() as u64).ok_or(Trouble::Line)?;
        self.f.as_mut().ok_or(Trouble::Write)?.write_all(b).map_err(|_| Trouble::Write)
    }
    pub fn finish(mut self, name: &str, dir: &Path, inbox: &Inbox) -> Result<PathBuf, Trouble> {
        if self.left > 0 {
            return Err(Trouble::Line);
        }
        self.f = None;
        let mut parts = names::clean(name);
        let last = parts.pop().ok_or(Trouble::Write)?;
        let mut to = dir.to_path_buf();
        if !parts.is_empty() {
            let top = parts.remove(0);
            let mut m = inbox.0.lock().unwrap();
            to = match m.get(&top) {
                Some(p) => p.clone(),
                None => {
                    let p = names::folder(dir, &top).map_err(|_| Trouble::Write)?;
                    m.insert(top, p.clone());
                    p
                }
            };
            drop(m);
            to.extend(parts);
            fs::create_dir_all(&to).map_err(|_| Trouble::Write)?;
        }
        names::settle(&self.path, &to, &last).map_err(|_| Trouble::Write)
    }
}
impl Drop for Part {
    fn drop(&mut self) {
        self.f = None;
        let _ = fs::remove_file(&self.path);
    }
}

fn ready(tcp: &TcpStream, wait: Duration) -> io::Result<()> {
    tcp.set_nodelay(true)?;
    tcp.set_read_timeout(Some(wait))?;
    tcp.set_write_timeout(Some(wait))
}
/// Whether the other side is still there and says nothing, as it should while it waits.
fn quiet(tcp: &TcpStream) -> bool {
    if tcp.set_nonblocking(true).is_err() {
        return false;
    }
    let r = tcp.peek(&mut [0]);
    tcp.set_nonblocking(false).is_ok() && r.is_err_and(|e| e.kind() == io::ErrorKind::WouldBlock)
}
fn multicast() -> io::Result<UdpSocket> {
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    // LocalSend may listen here as well.
    s.set_reuse_address(true)?;
    #[cfg(unix)]
    s.set_reuse_port(true)?;
    s.bind(&SockAddr::from(SocketAddr::from((Ipv4Addr::UNSPECIFIED, PORT))))?;
    s.set_multicast_ttl_v4(1)?;
    Ok(s.into())
}

pub fn name(paths: &[PathBuf]) -> String {
    paths.first().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}
/// All files with the names they get on the other side and their sizes. Links are not followed.
pub fn collect(paths: &[PathBuf]) -> Result<Vec<(PathBuf, String, u64)>, Stage> {
    let mut out = vec![];
    let mut todo: Vec<(PathBuf, String)> = paths.iter().rev().map(|p| (p.clone(), name(std::slice::from_ref(p)))).collect();
    while let Some((p, n)) = todo.pop() {
        let m = fs::symlink_metadata(&p).map_err(|_| Stage::Failed("read"))?;
        if m.is_dir() {
            for e in fs::read_dir(&p).map_err(|_| Stage::Failed("read"))?.flatten() {
                todo.push((e.path(), format!("{n}/{}", e.file_name().to_string_lossy())));
            }
        } else if m.is_file() {
            out.push((p, n, m.len()));
        }
        if out.len() > MOST_FILES {
            return Err(Stage::Failed("many"));
        }
    }
    if out.is_empty() { Err(Stage::Failed("empty")) } else { Ok(out) }
}

#[cfg(test)]
pub(crate) mod tests;
