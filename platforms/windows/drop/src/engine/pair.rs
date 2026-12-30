//! Two devices get to trust each other: one shows a code, the user writes it on the other.
//!
//! Six digits are few, so they are never sent, nor anything they could be guessed from: both sides run
//! SPAKE2 with them, which gives whoever listens or pretends one guess for each attempt. The names in it
//! are the fingerprints of both certificates, so nobody can stand in between.
use super::*;
use crate::account::Own;
use ring::hmac;
use spake2::{Ed25519Group, Identity, Password, Spake2};

pub const DIGITS: usize = 6;
/// How long a code can be used.
pub const VALID: Duration = Duration::from_secs(120);
/// Wrong attempts before the code is thrown away.
const GUESSES: u8 = 5;
/// How long the device that shows the code is looked for.
const LOOK: Duration = Duration::from_secs(5);

/// The code on the screen.
pub(super) struct Shown {
    digits: String,
    since: Instant,
    left: u8,
    /// Who began, and the key each has to prove.
    runs: HashMap<String, (hmac::Key, Own)>,
}
impl Shown {
    fn good(&self) -> bool {
        self.since.elapsed() < VALID && self.left > 0
    }
}
/// How adding a device goes, on either side.
#[derive(Clone, Default, Debug, PartialEq)]
pub enum Pairing {
    #[default]
    No,
    /// The written code is being tried.
    Trying,
    Wrong,
    /// Nobody on the network shows a code.
    Nobody,
    Added(Own),
}

#[derive(Serialize, Deserialize)]
struct Hail {
    from: Info,
    msg: String,
}
#[derive(Serialize, Deserialize)]
struct Reply {
    msg: String,
    proof: String,
}
#[derive(Serialize, Deserialize)]
struct Proven {
    proof: String,
}

fn names(shows: &str, writes: &str) -> (Identity, Identity) {
    (Identity::new(shows.as_bytes()), Identity::new(writes.as_bytes()))
}
fn key(k: &[u8]) -> hmac::Key {
    hmac::Key::new(hmac::HMAC_SHA256, k)
}
fn proof(k: &hmac::Key, side: &str) -> String {
    tls::hex(hmac::sign(k, side.as_bytes()).as_ref())
}
fn holds(k: &hmac::Key, side: &str, p: &str) -> bool {
    tls::unhex(p).is_some_and(|p| hmac::verify(k, side.as_bytes(), &p).is_ok())
}

pub(super) fn read(dir: &Path) -> Vec<Own> {
    fs::read(dir.join("trusted.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

impl Engine {
    // The side that shows a code

    /// A new code for the screen.
    pub fn show_code(&self) {
        let n = u64::from_le_bytes(tls::random()) % 10u64.pow(DIGITS as u32);
        let mut s = self.st();
        s.pairing = Pairing::No;
        s.code = Some(Shown { digits: format!("{n:0DIGITS$}"), since: Instant::now(), left: GUESSES, runs: HashMap::new() });
        drop(s);
        self.announce();
    }
    /// The code and how much of its time is left; `None` for the time when it is no longer good.
    pub fn code(&self) -> Option<(String, Option<Duration>)> {
        let s = self.st();
        s.code.as_ref().map(|c| (c.digits.clone(), c.good().then(|| VALID.saturating_sub(c.since.elapsed()))))
    }
    /// Neither shows a code nor tries one any more.
    pub fn end_pairing(&self) {
        let mut s = self.st();
        s.pairing = Pairing::No;
        s.attempt += 1;
        let shown = s.code.take().is_some();
        drop(s);
        if shown {
            self.announce();
        }
    }
    pub fn pairing(&self) -> Pairing {
        self.st().pairing.clone()
    }
    pub(super) fn shows_code(&self) -> bool {
        self.st().code.as_ref().is_some_and(Shown::good)
    }
    /// Somebody wrote a code. Each time costs a guess, right or wrong.
    pub(super) fn hailed(&self, who: &str, body: &[u8]) -> Option<Vec<u8>> {
        let h: Hail = serde_json::from_slice(body).ok()?;
        let msg = tls::unhex(&h.msg)?;
        let mut s = self.st();
        let c = s.code.as_mut().filter(|c| c.good())?;
        c.left -= 1;
        let (a, b) = names(&self.me.fingerprint, who);
        let (state, mine) = Spake2::<Ed25519Group>::start_a(&Password::new(&c.digits), &a, &b);
        let k = key(&state.finish(&msg).ok()?);
        let r = Reply { msg: tls::hex(&mine), proof: proof(&k, "shows") };
        c.runs.insert(who.into(), (k, Own { id: who.into(), name: named(&h.from.name), kind: h.from.kind }));
        drop(s);
        (self.wake)();
        serde_json::to_vec(&r).ok()
    }
    pub(super) fn proven(&self, who: &str, body: &[u8]) -> bool {
        let Ok(p) = serde_json::from_slice::<Proven>(body) else { return false };
        let mut s = self.st();
        // The guess that took the last attempt may still be the right one.
        let Some(c) = s.code.as_mut().filter(|c| c.since.elapsed() < VALID) else { return false };
        let Some((_, o)) = c.runs.remove(who).filter(|(k, _)| holds(k, "writes", &p.proof)) else { return false };
        // Good for one device only.
        s.code = None;
        drop(s);
        self.trust(o);
        self.announce();
        true
    }

    // The side where it is written

    /// Tries a code on whoever shows one; how it went is in `pairing`.
    pub fn enter_code(self: &Arc<Self>, digits: String) {
        let mut s = self.st();
        s.attempt += 1;
        s.pairing = Pairing::Trying;
        let n = s.attempt;
        drop(s);
        let e = self.clone();
        std::thread::spawn(move || {
            let r = e.look_for(&digits, n);
            let mut s = e.st();
            if s.attempt == n && s.pairing == Pairing::Trying {
                s.pairing = r;
            }
            drop(s);
            (e.wake)();
        });
    }
    fn look_for(&self, digits: &str, n: u64) -> Pairing {
        let begin = Instant::now();
        self.announce();
        // Where hellos do not get through, those known already are asked.
        std::thread::scope(|t| {
            for d in self.devices().into_iter().take(32) {
                t.spawn(move || self.greet(d.addr, Some(&d.id)));
            }
        });
        let (mut asked, mut wrong) = (HashSet::new(), false);
        while begin.elapsed() < LOOK && self.st().attempt == n {
            if let Some(d) = self.devices().into_iter().find(|d| d.code && !asked.contains(&d.id)) {
                asked.insert(d.id.clone());
                match self.try_code(&d, digits, n) {
                    Ok(true) => {
                        let o = Own { id: d.id, name: d.name, kind: d.kind };
                        self.trust(o.clone());
                        return Pairing::Added(o);
                    }
                    Ok(false) => wrong = true,
                    Err(_) => {}
                }
            } else if wrong {
                return Pairing::Wrong;
            } else {
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        if wrong { Pairing::Wrong } else { Pairing::Nobody }
    }
    /// False when the other side shows another code.
    pub(super) fn try_code(&self, d: &Device, digits: &str, n: u64) -> io::Result<bool> {
        let bad = || io::Error::from(io::ErrorKind::InvalidData);
        let (a, b) = names(&d.id, &self.me.fingerprint);
        let (state, mine) = Spake2::<Ed25519Group>::start_b(&Password::new(digits), &a, &b);
        let (status, r) = self.post(d, "pair", &Hail { from: self.info(), msg: tls::hex(&mine) })?;
        if status != 200 {
            return Err(bad());
        }
        let r: Reply = serde_json::from_slice(&r)?;
        let k = key(&state.finish(&tls::unhex(&r.msg).ok_or_else(bad)?).map_err(|_| bad())?);
        if !holds(&k, "shows", &r.proof) {
            return Ok(false);
        }
        if self.st().attempt != n {
            return Err(bad());
        }
        Ok(self.post(d, "paired", &Proven { proof: proof(&k, "writes") })?.0 == 200)
    }
    fn post(&self, d: &Device, what: &str, body: &impl Serialize) -> io::Result<(u16, Vec<u8>)> {
        let (mut w, _) = self.call(d.addr, Some(&d.id))?;
        let body = serde_json::to_vec(body)?;
        w.ask(&d.addr.to_string(), &format!("{API}{what}"), "application/json", body.len() as u64)?;
        w.out().write_all(&body)?;
        w.out().flush()?;
        let status = w.answer()?.status;
        Ok((status, w.whole(64 << 10)?))
    }

    // Those that are trusted

    pub fn trusted(&self) -> Vec<Own> {
        self.trusted.lock().unwrap().clone()
    }
    fn trust(&self, o: Own) {
        self.change(|v| {
            v.retain(|t| t.id != o.id);
            v.push(o.clone());
            true
        });
        self.st().pairing = Pairing::Added(o);
        (self.wake)();
    }
    /// The user takes the trust back; the other side forgets it too if it is here.
    pub fn untrust(self: &Arc<Self>, id: &str) {
        self.forgotten(id);
        if let Some(d) = self.devices().into_iter().find(|d| d.id == id) {
            let e = self.clone();
            std::thread::spawn(move || e.post(&d, "forget", &()));
        }
    }
    pub(super) fn forgotten(&self, id: &str) {
        self.change(|v| {
            let n = v.len();
            v.retain(|t| t.id != id);
            v.len() != n
        });
        (self.wake)();
    }
    /// A trusted device has another name now.
    pub(super) fn called(&self, id: &str, name: &str) {
        self.change(|v| match v.iter_mut().find(|t| t.id == id && t.name != name) {
            Some(t) => {
                t.name = name.into();
                true
            }
            None => false,
        });
    }
    fn change(&self, f: impl FnOnce(&mut Vec<Own>) -> bool) {
        let mut v = self.trusted.lock().unwrap();
        if f(&mut v) {
            let _ = serde_json::to_vec(&*v).map(|b| device::write(&self.dir.join("trusted.json"), &b));
        }
    }
}
