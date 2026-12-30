//! A page for devices without any program, such as an iPhone: it opens from a QR code, sends files
//! here and takes those that were chosen for it.
//!
//! Browsers accept no certificate of a home computer, so the page comes over plain HTTP and
//! encrypts everything itself. The key is in the part of the address after `#`, which a browser
//! never sends: only who saw the code has it. This keeps out who listens. It cannot keep out
//! someone who already controls the network and changes the page on its way.
use crate::{
    engine::{Engine, Inbox, Job, Kind, Part, Stage, Trouble},
    http::Wire,
    names, tls,
};
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, CHACHA20_POLY1305};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    fs, io,
    io::{Read, Seek, SeekFrom},
    net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

const PAGE: &str = include_str!("../web/page.html");
/// Bytes of a file in one message.
pub const PIECE: usize = 1 << 20;

struct Coming {
    job: u64,
    files: Vec<(String, u64)>,
    now: Option<(usize, Part, u64)>,
    done: Vec<bool>,
    inbox: Inbox,
    touched: Instant,
}
pub struct Web {
    pub url: String,
    addr: SocketAddr,
    engine: Arc<Engine>,
    key: LessSafeKey,
    /// Path, name and size of what waits for the other side.
    files: Vec<(PathBuf, String, u64)>,
    /// Transfers by the name the page gave them.
    coming: Mutex<HashMap<String, Coming>>,
    /// The one job of what is taken from here, and how far each file is.
    going: Mutex<(u64, Vec<u64>)>,
    end: AtomicBool,
    seen: AtomicBool,
}

#[derive(Deserialize)]
struct Asked {
    id: String,
    files: Vec<(String, u64)>,
}
#[derive(Deserialize)]
struct Piece {
    id: String,
    file: usize,
    at: u64,
}

impl Web {
    /// Serves until `stop`. `ip` is the address others reach us at.
    pub fn start(engine: Arc<Engine>, ip: Ipv4Addr, files: Vec<(PathBuf, String, u64)>) -> io::Result<Arc<Web>> {
        let l = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0))?;
        let addr = SocketAddr::from((ip, l.local_addr()?.port()));
        let key: [u8; 32] = tls::random();
        let n = files.len();
        let w = Arc::new(Web {
            url: format!("http://{addr}/#{}", tls::hex(&key).to_lowercase()),
            addr,
            engine,
            key: LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, &key).map_err(|_| io::ErrorKind::Other)?),
            files,
            coming: Default::default(),
            going: Mutex::new((0, vec![0; n])),
            end: AtomicBool::new(false),
            seen: AtomicBool::new(false),
        });
        let s = w.clone();
        std::thread::spawn(move || {
            let open = AtomicUsize::new(0);
            std::thread::scope(|t| {
                for tcp in l.incoming() {
                    if s.end.load(SeqCst) {
                        break;
                    }
                    let Ok(tcp) = tcp else {
                        std::thread::sleep(Duration::from_millis(50));
                        continue;
                    };
                    let (s, open) = (&s, &open);
                    if open.fetch_add(1, SeqCst) >= 24 {
                        open.fetch_sub(1, SeqCst);
                        continue;
                    }
                    t.spawn(move || {
                        let _ = s.serve(tcp);
                        open.fetch_sub(1, SeqCst);
                    });
                }
            });
        });
        Ok(w)
    }
    /// How many files a phone can take.
    pub fn files(&self) -> usize {
        self.files.len()
    }
    /// True once somebody with the key has opened the page.
    pub fn opened(&self) -> bool {
        self.seen.load(SeqCst)
    }
    /// Whether something of it is still on its way.
    pub fn busy(&self) -> bool {
        let live = |id: u64| id != 0 && !self.engine.stage(id).over();
        live(self.going.lock().unwrap().0) || self.coming.lock().unwrap().values().any(|c| live(c.job))
    }
    /// Ends what came to a stop, as nobody says goodbye when a phone goes to sleep. Call now and then.
    pub fn tidy(&self) {
        let mut c = self.coming.lock().unwrap();
        for x in c.values_mut() {
            let s = self.engine.stage(x.job);
            if s == Stage::Moving && x.touched.elapsed() > Duration::from_secs(45) {
                self.engine.turn(x.job, Stage::Failed("gone"));
            }
            if s.over() {
                x.now = None;
            }
        }
    }
    pub fn stop(&self) {
        if !self.end.swap(true, SeqCst) {
            let _ = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, self.addr.port()).into(), Duration::from_secs(1));
            self.engine.turn(self.going.lock().unwrap().0, Stage::Stopped);
            for c in self.coming.lock().unwrap().values_mut() {
                self.engine.turn(c.job, Stage::Stopped);
                c.now = None;
            }
        }
    }

    fn open<'a>(&self, path: &str, b: &'a mut [u8]) -> Option<&'a mut [u8]> {
        let (n, rest) = b.split_at_mut_checked(12)?;
        let n = Nonce::try_assume_unique_for_key(n).ok()?;
        self.key.open_in_place(n, Aad::from(format!("c{path}")), rest).ok()
    }
    fn seal(&self, path: &str, mut b: Vec<u8>) -> Vec<u8> {
        let n: [u8; 12] = tls::random();
        let t = self.key.seal_in_place_separate_tag(Nonce::assume_unique_for_key(n), Aad::from(format!("s{path}")), &mut b).expect("short enough");
        [&n[..], &b, t.as_ref()].concat()
    }

    fn serve(&self, tcp: TcpStream) -> io::Result<()> {
        tcp.set_nodelay(true)?;
        tcp.set_read_timeout(Some(Duration::from_secs(30)))?;
        tcp.set_write_timeout(Some(Duration::from_secs(30)))?;
        let ip = tcp.peer_addr()?.ip();
        let mut w = Wire::new(tcp);
        while let Some(h) = w.request()? {
            // A page of another name that points here gets nothing.
            let ours = h.get("host") == Some(&self.addr.to_string()) && !self.end.load(SeqCst);
            match (h.method.as_str(), h.path.as_str()) {
                ("GET", "/") if ours => {
                    let nonce = tls::secret();
                    let more = format!("Content-Security-Policy: default-src 'none'; connect-src 'self'; img-src data: blob:; style-src 'nonce-{nonce}'; script-src 'nonce-{nonce}'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nCache-Control: no-store\r\n");
                    w.respond(200, "text/html; charset=utf-8", &more, PAGE.replace("NONCE", &nonce).as_bytes())?;
                }
                ("POST", path) if ours => {
                    let mut b = w.whole(PIECE + (8 << 10))?;
                    let r = self.open(path, &mut b).and_then(|m| {
                        self.seen.store(true, SeqCst);
                        self.said(ip, path, m, h.get("user-agent").unwrap_or(""))
                    });
                    match r {
                        Some(b) => w.respond(200, "application/octet-stream", "Cache-Control: no-store\r\n", &self.seal(path, b))?,
                        None => return w.respond(403, "text/plain", "Connection: close\r\n", b""),
                    }
                }
                _ => return w.respond(404, "text/plain", "Connection: close\r\n", b""),
            }
            if h.closes() || !w.clear() {
                break;
            }
        }
        Ok(())
    }

    /// A message from the page and the answer to it.
    fn said(&self, ip: IpAddr, path: &str, m: &[u8], agent: &str) -> Option<Vec<u8>> {
        let v: Value = match path {
            "/hello" => json!({
                "name": *self.engine.name.lock().unwrap(),
                "files": self.files.iter().map(|f| (&f.1, f.2)).collect::<Vec<_>>(),
                "piece": PIECE,
            }),
            "/ask" => json!(self.ask(ip, serde_json::from_slice(m).ok()?, agent)),
            "/state" => {
                let id: String = serde_json::from_slice(m).ok()?;
                let mut c = self.coming.lock().unwrap();
                let c = c.get_mut(&id)?;
                c.touched = Instant::now();
                json!(word(&self.engine.stage(c.job)))
            }
            "/put" => {
                let n = u32::from_le_bytes(m.get(..4)?.try_into().ok()?) as usize;
                let p: Piece = serde_json::from_slice(m.get(4..n.checked_add(4)?)?).ok()?;
                json!(self.put(p, &m[4 + n..]))
            }
            "/get" => {
                let (file, at): (usize, u64) = serde_json::from_slice(m).ok()?;
                return self.get(file, at, agent);
            }
            "/stop" => {
                let id: String = serde_json::from_slice(m).ok()?;
                self.engine.turn(self.coming.lock().unwrap().get(&id)?.job, Stage::Stopped);
                json!("stopped")
            }
            _ => return None,
        };
        serde_json::to_vec(&v).ok()
    }
    fn ask(&self, ip: IpAddr, a: Asked, agent: &str) -> &'static str {
        let total = a.files.iter().try_fold(0u64, |n, f| n.checked_add(f.1));
        let mut c = self.coming.lock().unwrap();
        // A message that was sent twice asks once.
        if c.contains_key(&a.id) {
            return "ask";
        }
        let waits = c.values().any(|c| !self.engine.stage(c.job).over());
        let Some(total) = total.filter(|_| !waits && c.len() < 500 && !a.files.is_empty() && a.files.len() <= 5000 && self.engine.may_ask(&[ip.to_string()])) else { return "refused" };
        let (peer, kind) = who(agent);
        let first = names::clean(&a.files[0].0).pop().unwrap_or_default();
        let job = self.engine.begin(Job { id: 0, incoming: true, peer: peer.into(), kind, own: false, first, count: a.files.len(), total, done: 0, stage: Stage::Ask, places: vec![] });
        let done = vec![false; a.files.len()];
        c.insert(a.id, Coming { job, files: a.files, now: None, done, inbox: Default::default(), touched: Instant::now() });
        drop(c);
        // Remembers a no, and ends a question nobody answers.
        let e = self.engine.clone();
        std::thread::spawn(move || e.decided(job, &[ip.to_string()], || true));
        "ask"
    }
    fn put(&self, p: Piece, b: &[u8]) -> &'static str {
        let mut c = self.coming.lock().unwrap();
        let Some(c) = c.get_mut(&p.id) else { return "stopped" };
        let s = self.engine.stage(c.job);
        if s != Stage::Moving {
            return word(&s);
        }
        c.touched = Instant::now();
        let Some((name, size)) = c.files.get(p.file).cloned().filter(|_| !c.done[p.file]) else {
            // Its answer was lost on the way.
            return if c.done.get(p.file) == Some(&true) { "moving" } else { "failed" };
        };
        let r = (|| {
            if c.now.as_ref().is_none_or(|n| n.0 != p.file) {
                c.now = Some((p.file, self.engine.part(size)?, 0));
            }
            let (_, part, at) = c.now.as_mut().ok_or(Trouble::Write)?;
            // The same piece again, after an answer that got lost.
            if p.at + b.len() as u64 == *at && !b.is_empty() {
                return Ok(());
            }
            if p.at != *at {
                return Err(Trouble::Line);
            }
            part.write(b)?;
            *at += b.len() as u64;
            self.engine.moved(c.job, b.len() as i64);
            if *at == size {
                let (_, part, _) = c.now.take().ok_or(Trouble::Write)?;
                let dir = self.engine.inbox.lock().unwrap().clone();
                self.engine.landed(c.job, part.finish(&name, &dir, &c.inbox)?);
                c.done[p.file] = true;
            }
            Ok(())
        })();
        if let Err(e) = r {
            c.now = None;
            self.engine.turn(c.job, Stage::Failed(if e == Trouble::Write { "write" } else { "gone" }));
            return "failed";
        }
        if c.done.iter().all(|d| *d) {
            self.engine.turn(c.job, Stage::Done);
        }
        "moving"
    }
    /// Only files that were chosen here, and only by their number.
    fn get(&self, file: usize, at: u64, agent: &str) -> Option<Vec<u8>> {
        let (path, _, size) = self.files.get(file)?;
        let mut f = fs::File::open(path).ok()?;
        f.seek(SeekFrom::Start(at)).ok()?;
        let mut b = vec![];
        f.take((PIECE as u64).min(size.checked_sub(at)?)).read_to_end(&mut b).ok()?;
        let mut g = self.going.lock().unwrap();
        // Stopped here: nothing more goes out.
        if g.0 != 0 && self.engine.stage(g.0) == Stage::Stopped {
            return None;
        }
        if g.0 == 0 {
            let (peer, kind) = who(agent);
            let total = self.files.iter().map(|f| f.2).sum();
            let j = Job { id: 0, incoming: false, peer: peer.into(), kind, own: false, first: self.files[0].1.clone(), count: self.files.len(), total, done: 0, stage: Stage::Moving, places: vec![] };
            g.0 = self.engine.begin(j);
        }
        let to = at + b.len() as u64;
        if to > g.1[file] {
            self.engine.moved(g.0, (to - g.1[file]) as i64);
            g.1[file] = to;
        }
        if g.1.iter().zip(&self.files).all(|(n, f)| *n == f.2) {
            self.engine.turn(g.0, Stage::Done);
        }
        Some(b)
    }
}

fn word(s: &Stage) -> &'static str {
    match s {
        Stage::Ask | Stage::Waiting => "ask",
        Stage::Moving => "moving",
        Stage::Done => "done",
        Stage::Refused => "refused",
        Stage::Stopped => "stopped",
        Stage::Failed(_) => "failed",
    }
}
/// What a browser says it runs on. Never shown as a name the user gave.
fn who(agent: &str) -> (&'static str, Kind) {
    let has = |s| agent.contains(s);
    match () {
        _ if has("iPhone") => ("iPhone", Kind::Phone),
        _ if has("iPad") => ("iPad", Kind::Phone),
        _ if has("Android") => ("Android", Kind::Phone),
        _ if has("Macintosh") => ("Mac", Kind::Mac),
        _ if has("Windows") => ("Windows", Kind::Desktop),
        _ if has("Linux") => ("Linux", Kind::Desktop),
        _ => ("Web", Kind::Browser),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn talk(w: &Web, key: &LessSafeKey, path: &str, m: &[u8]) -> (u16, Vec<u8>) {
        let n: [u8; 12] = tls::random();
        let mut b = m.to_vec();
        let t = key.seal_in_place_separate_tag(Nonce::assume_unique_for_key(n), Aad::from(format!("c{path}")), &mut b).unwrap();
        let b = [&n[..], &b, t.as_ref()].concat();
        let mut c = Wire::new(TcpStream::connect(w.addr).unwrap());
        c.ask(&w.addr.to_string(), path, "application/octet-stream", b.len() as u64).unwrap();
        c.out().write_all(&b).unwrap();
        let s = c.answer().unwrap().status;
        let mut r = c.whole(2 * PIECE).unwrap();
        if s != 200 {
            return (s, r);
        }
        let (n, rest) = r.split_at_mut(12);
        (s, key.open_in_place(Nonce::try_assume_unique_for_key(n).unwrap(), Aad::from(format!("s{path}")), rest).unwrap().to_vec())
    }
    #[test]
    fn the_page_sends_and_takes() {
        let d = std::env::temp_dir().join(format!("ultra-drop-web-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let big: Vec<u8> = (0..PIECE + 5).map(|n| n as u8).collect();
        fs::write(d.join("give.bin"), &big).unwrap();
        let e = Engine::start(&d, d.join("in"), 0, Box::new(|| {})).unwrap();
        let w = Web::start(e.clone(), Ipv4Addr::LOCALHOST, crate::engine::collect(&[d.join("give.bin")]).unwrap()).unwrap();
        let bytes: Vec<u8> = w.url.split_once('#').unwrap().1.as_bytes().chunks(2).map(|c| u8::from_str_radix(std::str::from_utf8(c).unwrap(), 16).unwrap()).collect();
        let key = |b: &[u8]| LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, b).unwrap());
        let k = key(&bytes);
        assert_eq!(talk(&w, &key(&[7; 32]), "/hello", b"{}").0, 403);
        assert!(!w.opened());
        let v: Value = serde_json::from_slice(&talk(&w, &k, "/hello", b"{}").1).unwrap();
        assert!(v["files"][0][0] == "give.bin" && w.opened());
        // Taking
        let got = [talk(&w, &k, "/get", b"[0,0]").1, talk(&w, &k, "/get", format!("[0,{PIECE}]").as_bytes()).1].concat();
        assert!(got == big && e.jobs()[0].stage == Stage::Done);
        assert_eq!(talk(&w, &k, "/get", b"[1,0]").0, 403);
        // Giving: nothing before the yes, and never more than was said
        let say = |p: &str, m: &[u8]| serde_json::from_slice::<String>(&talk(&w, &k, p, m).1).unwrap();
        let put = |id: &str, file: usize, at: u64, b: &[u8]| {
            let h = json!({"id": id, "file": file, "at": at}).to_string();
            say("/put", &[&(h.len() as u32).to_le_bytes()[..], h.as_bytes(), b].concat())
        };
        let ask = |id: &str| say("/ask", json!({"id": id, "files": [["../a.txt", 3], ["b.txt", 0]]}).to_string().as_bytes());
        assert_eq!((ask("x").as_str(), ask("x").as_str(), ask("y").as_str()), ("ask", "ask", "refused"));
        assert_eq!(put("x", 0, 0, b"abc"), "ask");
        assert!(!d.join("in").exists());
        let id = e.jobs().iter().find(|j| j.stage == Stage::Ask).unwrap().id;
        e.answer(id, true);
        assert_eq!(say("/state", b"\"x\""), "moving");
        assert_eq!((put("x", 0, 0, b"ab"), put("x", 0, 0, b"ab"), put("x", 0, 2, b"c"), put("x", 1, 0, b"")), ("moving".into(), "moving".into(), "moving".into(), "moving".into()));
        assert_eq!(say("/state", b"\"x\""), "done");
        assert_eq!(fs::read_to_string(d.join("in/a.txt")).unwrap(), "abc");
        assert_eq!(ask("z"), "ask");
        let id = e.jobs().iter().find(|j| j.stage == Stage::Ask).unwrap().id;
        e.answer(id, true);
        assert_eq!(put("z", 0, 0, b"abcd"), "failed");
        assert_eq!(crate::engine::tests::count(&d.join("in")), 2);
        w.stop();
        e.stop();
        fs::remove_dir_all(d).unwrap();
    }
}
