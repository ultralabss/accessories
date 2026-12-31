//! The way to the server: signing in through the user's browser (OAuth 2.0 with PKCE, RFC 8252) and
//! the devices of the account. The contract is in README.md.
//!
//! `session.key` holds the refresh token, tied to the Windows account. The server gives a new one each
//! time, so all of our processes take turns with a lock: a token used twice would look stolen.
use super::{
    web::{self, Answer, Request},
    Account, Own,
};
use crate::{
    device::{self, Kind},
    http::Wire,
    tls::{self, base64},
    wire::{encode, query, shown},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs, io,
    net::{TcpListener, TcpStream},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering::SeqCst},
        mpsc::channel,
        Mutex,
    },
    time::{Duration, Instant},
};

const CLIENT: &str = "accessories";
const SCOPES: &str = "openid profile email offline_access devices:manage";
const CALLBACK: &str = "/accessories/callback";
/// How long the browser is waited for.
const PATIENCE: Duration = Duration::from_secs(300);

/// Why something with the account did not work.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Fail {
    Offline,
    /// The user said no in the browser, or the account may not sign in here.
    Denied,
    /// Nobody finished signing in.
    Time,
    Cancelled,
    /// This device belongs to another account.
    Taken,
    /// The account has as many devices as it can.
    Full,
    /// The server ended it; signing in again helps.
    SignedOut,
    Server,
}
type Result<T> = std::result::Result<T, Fail>;

/// Goes to the log: what was asked and what came, never any contents.
fn odd(what: &str, e: impl std::fmt::Display) -> Fail {
    crate::log(&format!("account: {what}: {e}"));
    Fail::Server
}

#[derive(Clone, Serialize, Deserialize)]
struct Session {
    /// Names this session, so that a token kept in memory is not used for another.
    id: String,
    refresh: String,
    /// This device as the server knows it.
    device: String,
    name: String,
    #[serde(default)]
    etag: Option<String>,
    /// Where the picture came from.
    #[serde(default)]
    picture: Option<String>,
}
#[derive(Deserialize)]
struct Endpoints {
    issuer: String,
    authorization_endpoint: String,
    token_endpoint: String,
    #[serde(default)]
    revocation_endpoint: Option<String>,
    #[serde(default)]
    prompt_values_supported: Option<Vec<String>>,
}
impl Endpoints {
    /// The browser may still be signed in with another account, so the server is asked to let the user
    /// choose. If it lists the words it knows, only by one of them; ours lists none and knows both.
    fn choice(&self) -> Option<&'static str> {
        let known = |w: &&str| self.prompt_values_supported.as_ref().is_none_or(|l| l.iter().any(|p| p == w));
        ["select_account", "login"].into_iter().find(known)
    }
}
#[derive(Deserialize)]
struct Tokens {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    expires_in: Option<u64>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    id: String,
    name: String,
    #[serde(default)]
    kind: Kind,
    #[serde(default)]
    last_seen_at: Option<Value>,
}
#[derive(Deserialize)]
struct List {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    picture: Option<String>,
    devices: Vec<Listed>,
}

/// Session, token, and how long it is good.
static TOKEN: Mutex<Option<(String, String, Instant)>> = Mutex::new(None);

pub struct Link {
    pub dir: PathBuf,
    /// Who signs in, and where the devices of accounts are.
    pub issuer: String,
    pub api: String,
}
impl Link {
    // What is kept

    fn alone(&self) -> Result<fs::File> {
        device::lock(&self.dir, "session.lock").map_err(|e| odd("lock", e))
    }
    fn session(&self) -> Option<Session> {
        let b = fs::read(self.dir.join("session.key")).ok()?;
        serde_json::from_slice(&device::tied(&b, false).ok()?).ok()
    }
    fn keep(&self, s: &Session) -> Result<()> {
        let b = serde_json::to_vec(s).map_err(|e| e.to_string());
        b.and_then(|b| device::tied(&b, true)).and_then(|b| device::write(&self.dir.join("session.key"), &b)).map_err(|e| odd("session", e))
    }
    /// Signed out here, whatever the server thinks. Devices of the account are no longer trusted.
    fn drop_all(&self) {
        *TOKEN.lock().unwrap() = None;
        for f in ["session.key", "account.json"] {
            let _ = fs::remove_file(self.dir.join(f));
        }
    }

    // Requests

    fn endpoints(&self) -> Result<Endpoints> {
        let a = self.send("GET", &format!("{}/.well-known/openid-configuration", self.issuer.trim_end_matches('/')), vec![], vec![])?;
        let e: Endpoints = self.json("discovery", a)?;
        // Nobody else may speak for this server, and none of it may be weaker than what was configured.
        let same = e.issuer.trim_end_matches('/') == self.issuer.trim_end_matches('/');
        let secure = |u: &str| web::parse(u).is_some_and(|u| u.secure);
        let good = |u: &str| web::parse(u).is_some() && (secure(u) || !secure(&self.issuer));
        if same && good(&e.authorization_endpoint) && good(&e.token_endpoint) { Ok(e) } else { Err(odd("discovery", "other addresses than expected")) }
    }
    fn send(&self, method: &str, url: &str, headers: Vec<String>, body: Vec<u8>) -> Result<Answer> {
        web::send(&Request { method, url, headers, body }).map_err(|e| {
            crate::log(&format!("account: no answer: {e}"));
            Fail::Offline
        })
    }
    fn json<T: serde::de::DeserializeOwned>(&self, what: &str, a: Answer) -> Result<T> {
        match a.status {
            200 | 201 => serde_json::from_slice(&a.body).map_err(|e| odd(what, format!("not understood in column {}", e.column()))),
            500.. | 429 => {
                odd(what, a.status);
                Err(Fail::Offline)
            }
            s => Err(odd(what, s)),
        }
    }
    /// The devices' server wraps what it says: `{"s": "ok", "d": what we want, "t"}`.
    fn inside<T: serde::de::DeserializeOwned>(&self, what: &str, a: Answer) -> Result<T> {
        #[derive(Deserialize)]
        struct Wrapped<T> {
            d: T,
        }
        self.json::<Wrapped<T>>(what, a).map(|w| w.d)
    }
    fn tokens(&self, e: &Endpoints, form: &[(&str, &str)]) -> Result<Tokens> {
        let body = form.iter().map(|(k, v)| format!("{k}={}", encode(v))).collect::<Vec<_>>().join("&");
        let a = self.send("POST", &e.token_endpoint, vec!["Content-Type: application/x-www-form-urlencoded".into(), "Accept: application/json".into()], body.into_bytes())?;
        if matches!(a.status, 400 | 401) {
            let v: Value = serde_json::from_slice(&a.body).unwrap_or_default();
            let code = v["error"].as_str().unwrap_or_default();
            odd("token", shown(code, 40));
            return Err(if code == "invalid_grant" { Fail::SignedOut } else { Fail::Server });
        }
        self.json("token", a)
    }
    /// A token for the devices; `s` gets the new refresh token. To be called with the lock held.
    fn token(&self, e: &Endpoints, s: &mut Session, fresh: bool) -> Result<String> {
        if let Some((_, t, _)) = TOKEN.lock().unwrap().as_ref().filter(|t| !fresh && t.0 == s.id && t.2 > Instant::now()) {
            return Ok(t.clone());
        }
        let t = self.tokens(e, &[("grant_type", "refresh_token"), ("refresh_token", &s.refresh), ("client_id", CLIENT)]).inspect_err(|f| {
            if *f == Fail::SignedOut {
                self.drop_all();
            }
        })?;
        if let Some(r) = &t.refresh_token {
            s.refresh = r.clone();
            // Before anything else, as the old one is worth nothing now.
            self.keep(s)?;
        }
        self.remember(s, &t);
        Ok(t.access_token)
    }
    fn remember(&self, s: &Session, t: &Tokens) {
        let good = t.expires_in.unwrap_or(0).saturating_sub(60).min(3600);
        *TOKEN.lock().unwrap() = Some((s.id.clone(), t.access_token.clone(), Instant::now() + Duration::from_secs(good)));
    }
    /// A request about devices, at a server of their own. Tried again with a new token once.
    fn devices(&self, e: &Endpoints, s: &mut Session, method: &str, path: &str, more: Vec<String>, body: Option<Value>) -> Result<Answer> {
        let url = format!("{}/me/computers{path}", self.api.trim_end_matches('/'));
        for fresh in [false, true] {
            let mut h = more.clone();
            h.push(format!("Authorization: Bearer {}", self.token(e, s, fresh)?));
            h.push("Accept: application/json".into());
            if body.is_some() {
                h.push("Content-Type: application/json".into());
            }
            let a = self.send(method, &url, h, body.as_ref().map(|b| b.to_string().into_bytes()).unwrap_or_default())?;
            if a.status != 401 {
                return Ok(a);
            }
        }
        Err(odd("devices", 401))
    }

    // Signing in and out

    /// Through the browser, which `open` shows an address. Blocks until it is done, `stop` is set or five minutes pass.
    pub fn sign_in(&self, open: &dyn Fn(&str) -> bool, stop: &AtomicBool, sk: bool) -> Result<Account> {
        let e = self.endpoints()?;
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| odd("listen", e))?;
        let port = listener.local_addr().map_err(|e| odd("listen", e))?.port();
        let back = format!("http://127.0.0.1:{port}{CALLBACK}");
        let (state, verifier) = (base64(&tls::random::<32>(), true), base64(&tls::random::<32>(), true));
        let challenge = base64(ring::digest::digest(&ring::digest::SHA256, verifier.as_bytes()).as_ref(), true);
        let mut ask = vec![("response_type", "code"), ("client_id", CLIENT), ("redirect_uri", &back), ("scope", SCOPES), ("state", &state), ("code_challenge", &challenge), ("code_challenge_method", "S256")];
        ask.extend(e.choice().map(|p| ("prompt", p)));
        let ask = ask.iter().map(|(k, v)| format!("{k}={}", encode(v))).collect::<Vec<_>>().join("&");
        let join = if e.authorization_endpoint.contains('?') { '&' } else { '?' };
        if !open(&format!("{}{join}{ask}", e.authorization_endpoint)) {
            return Err(odd("browser", "does not open"));
        }
        let code = wait(listener, &state, &e.issuer, stop, sk)?;
        let t = self.tokens(&e, &[("grant_type", "authorization_code"), ("code", &code), ("redirect_uri", &back), ("client_id", CLIENT), ("code_verifier", &verifier)]).map_err(|f| if f == Fail::SignedOut { Fail::Server } else { f })?;
        let _one = self.alone()?;
        let refresh = t.refresh_token.clone().ok_or_else(|| odd("token", "none to stay signed in"))?;
        let mut s = Session { id: tls::secret(), refresh, device: String::new(), name: String::new(), etag: None, picture: None };
        self.remember(&s, &t);
        // Kept only once this device is in the account, so there is no half of it.
        let old = self.session();
        let r = self.register(&e, &mut s).and_then(|_| self.list(&e, &mut s));
        if r.is_err() {
            // Nobody would use this one again.
            self.revoke(&e, &s);
            match old {
                Some(o) => self.keep(&o)?,
                None => self.drop_all(),
            }
        }
        r?.ok_or(Fail::Server)
    }
    /// Ends a sign-in on the server, if it can be reached.
    fn revoke(&self, e: &Endpoints, s: &Session) {
        if let Some(u) = e.revocation_endpoint.as_ref().filter(|u| web::origin(u) == web::origin(&e.token_endpoint)) {
            let _ = self.send("POST", u, vec!["Content-Type: application/x-www-form-urlencoded".into()], format!("token={}&token_type_hint=refresh_token&client_id={CLIENT}", encode(&s.refresh)).into_bytes());
        }
    }
    fn register(&self, e: &Endpoints, s: &mut Session) -> Result<()> {
        let (d, me) = device::open(&self.dir).map_err(|e| odd("device", e))?;
        #[derive(Deserialize)]
        struct Challenge {
            challenge: String,
        }
        let a = self.devices(e, s, "POST", "/challenge", vec![], Some(json!({})))?;
        let c: Challenge = self.inside("challenge", a)?;
        let p = raw(&c.challenge).ok_or("a challenge of another form".into()).and_then(|b| me.prove(&b)).map_err(|e| odd("proof", e))?;
        let a = self.devices(e, s, "POST", "", vec![], Some(json!({ "certificate": p.certificate, "signature": p.signature, "challenge": c.challenge, "name": fit(&d.name), "kind": if d.kind == Kind::Laptop { Kind::Laptop } else { Kind::Desktop } })))?;
        match a.status {
            200 | 201 => {
                (s.device, s.name, s.etag) = (d.id, d.name, None);
                Ok(())
            }
            409 => {
                let v: Value = serde_json::from_slice(&a.body).unwrap_or_default();
                Err(if v["d"] == "device_conflict" { Fail::Taken } else { Fail::Full })
            }
            500.. | 429 => Err(Fail::Offline),
            n => Err(odd("register", n)),
        }
    }
    /// Takes this device off the account and forgets it here, also without a connection.
    pub fn sign_out(&self) -> Result<()> {
        let _one = self.alone()?;
        if let Some(mut s) = self.session() {
            let path = format!("/{}", s.device);
            let r = self.endpoints().and_then(|e| self.devices(&e, &mut s, "DELETE", &path, vec![], None));
            if !matches!(&r, Ok(a) if matches!(a.status, 200 | 204 | 404)) && !matches!(r, Err(Fail::SignedOut)) {
                crate::log("account: this computer stays in the account's list");
                // The sign-in itself can end even when the devices' server does not answer.
                if let Ok(e) = self.endpoints() {
                    self.revoke(&e, &s);
                }
            }
        }
        self.drop_all();
        Ok(())
    }

    // The devices

    /// Brings here what changed there, and this device's name there. Nothing when nobody is signed in.
    pub fn refresh(&self) -> Result<Option<Account>> {
        let _one = self.alone()?;
        let Some(mut s) = self.session() else { return Ok(None) };
        let e = self.endpoints()?;
        let d = device::open(&self.dir).map_err(|e| odd("device", e))?.0;
        if !d.id.eq_ignore_ascii_case(&s.device) {
            // The key was lost and this is a new device.
            self.register(&e, &mut s)?;
        } else if d.name != s.name {
            let a = self.devices(&e, &mut s, "PATCH", &format!("/{}", d.id), vec![], Some(json!({ "name": fit(&d.name) })))?;
            if a.status < 300 {
                (s.name, s.etag) = (d.name, None);
            }
        }
        self.list(&e, &mut s)
    }
    fn list(&self, e: &Endpoints, s: &mut Session) -> Result<Option<Account>> {
        let old = super::read(&self.dir);
        let known = s.etag.iter().filter(|_| old.is_some()).map(|t| format!("If-None-Match: {t}")).collect();
        let a = self.devices(e, s, "GET", "", known, None)?;
        if a.status == 304 {
            self.keep(s)?;
            return Ok(old);
        }
        // Goes back into a header.
        let etag = a.etag.clone().filter(|t| t.bytes().all(|b| b.is_ascii_graphic() || b == b' '));
        let l: List = self.inside("list", a)?;
        let Some(me) = l.devices.iter().find(|d| d.id.eq_ignore_ascii_case(&s.device)) else {
            // Somebody took this computer off.
            self.drop_all();
            return Err(Fail::SignedOut);
        };
        // Renamed on another computer.
        let name = shown(&me.name, 40);
        if name != s.name && !name.is_empty() {
            device::rename_in(&self.dir, &name).map_err(|e| odd("name", e))?;
            s.name = name;
        }
        let mut picture = old.and_then(|o| o.picture).filter(|_| s.picture == l.picture);
        if picture.is_none() {
            picture = l.picture.as_deref().and_then(|u| self.picture(u));
        }
        (s.etag, s.picture) = (etag, l.picture.filter(|_| picture.is_some()));
        let own = |d: Listed| Own { current: d.id.eq_ignore_ascii_case(&s.device), id: d.id, name: shown(&d.name, 60), kind: d.kind, seen: d.last_seen_at };
        let account = Account { name: shown(&l.name.unwrap_or_default(), 80), picture, devices: l.devices.into_iter().map(own).collect() };
        self.keep(s)?;
        super::write(&self.dir, &account).map_err(|e| odd("account", e))?;
        Ok(Some(account))
    }
    /// As part of the page, so that showing it calls nobody.
    fn picture(&self, url: &str) -> Option<String> {
        // Without our token: it may lie anywhere.
        web::parse(url).filter(|u| u.secure || !self.issuer.starts_with("https:"))?;
        let a = web::send(&Request { method: "GET", url, headers: vec![], body: vec![] }).ok().filter(|a| a.status == 200)?;
        let kind = a.kind.split(';').next().unwrap_or("").trim();
        ["image/png", "image/jpeg", "image/webp", "image/gif"].contains(&kind).then(|| format!("data:{kind};base64,{}", base64(&a.body, false)))
    }
    /// Another name for a device of the account, this one included.
    pub fn rename(&self, id: &str, name: &str) -> Result<Option<Account>> {
        let name = fit(name);
        if self.session().is_some_and(|s| s.device.eq_ignore_ascii_case(id)) {
            device::rename_in(&self.dir, &name).map_err(|e| odd("name", e))?;
            return self.refresh();
        }
        self.change("PATCH", id, Some(json!({ "name": name })))
    }
    /// Takes another device off the account, which signs it out there.
    pub fn remove(&self, id: &str) -> Result<Option<Account>> {
        if self.session().is_some_and(|s| s.device.eq_ignore_ascii_case(id)) {
            return self.sign_out().map(|_| None);
        }
        self.change("DELETE", id, None)
    }
    fn change(&self, method: &str, id: &str, body: Option<Value>) -> Result<Option<Account>> {
        let _one = self.alone()?;
        let mut s = self.session().ok_or(Fail::SignedOut)?;
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(odd("device", "not an id"));
        }
        let e = self.endpoints()?;
        let a = self.devices(&e, &mut s, method, &format!("/{id}"), vec![], body)?;
        match a.status {
            // Gone already is as good; the list tells.
            200..300 | 404 => {}
            500.. | 429 => return Err(Fail::Offline),
            n => return Err(odd("change", n)),
        }
        s.etag = None;
        self.list(&e, &mut s)
    }
}

/// A name that the server takes: 1 to 40 characters, no angle brackets.
fn fit(name: &str) -> String {
    let n = shown(&name.replace(['<', '>'], ""), 40);
    if n.is_empty() { "PC".into() } else { n }
}
/// The 32 bytes of a challenge, which are what is signed.
fn raw(s: &str) -> Option<Vec<u8>> {
    tls::unbase64(s).filter(|b| b.len() == 32)
}
/// The code that the browser brings back. Anything else that calls here is sent away.
fn wait(listener: TcpListener, state: &str, issuer: &str, stop: &AtomicBool, sk: bool) -> Result<String> {
    listener.set_nonblocking(true).map_err(|e| odd("listen", e))?;
    let begin = Instant::now();
    let (tx, rx) = channel();
    loop {
        if let Ok(r) = rx.try_recv() {
            return r;
        }
        if stop.load(SeqCst) {
            return Err(Fail::Cancelled);
        }
        if begin.elapsed() > PATIENCE {
            return Err(Fail::Time);
        }
        let Ok((tcp, _)) = listener.accept() else {
            std::thread::sleep(Duration::from_millis(40));
            continue;
        };
        // Browsers open connections ahead and say nothing on them, so each has its own thread.
        let (tx, state, issuer) = (tx.clone(), state.to_string(), issuer.to_string());
        std::thread::spawn(move || {
            if let Ok(Some(r)) = visit(tcp, &state, &issuer, sk) {
                let _ = tx.send(r);
            }
        });
    }
}
fn visit(tcp: TcpStream, state: &str, issuer: &str, sk: bool) -> io::Result<Option<Result<String>>> {
    tcp.set_nonblocking(false)?;
    tcp.set_read_timeout(Some(Duration::from_secs(10)))?;
    tcp.set_write_timeout(Some(Duration::from_secs(10)))?;
    let mut w = Wire::new(tcp);
    let Some(h) = w.request()? else { return Ok(None) };
    let q = query(&h.query);
    let get = |k: &str| q.get(k).map_or("", String::as_str);
    let other = !get("iss").is_empty() && get("iss").trim_end_matches('/') != issuer.trim_end_matches('/');
    if h.method != "GET" || h.path != CALLBACK || get("state") != state || other {
        w.respond(404, "text/plain", "Connection: close\r\n", b"")?;
        return Ok(None);
    }
    let r = match (get("error"), get("code")) {
        ("", c) if !c.is_empty() => Ok(c.to_string()),
        ("access_denied", _) => Err(Fail::Denied),
        (e, _) => Err(odd("browser", shown(e, 40))),
    };
    let (title, text) = match (r.is_ok(), sk) {
        (true, true) => ("Hotovo", "Túto kartu môžeš zavrieť a vrátiť sa do Ultra Accessories."),
        (true, false) => ("Done", "You can close this tab and go back to Ultra Accessories."),
        (false, true) => ("Neprihlásené", "Skús to znova z Ultra Accessories."),
        (false, false) => ("Not signed in", "Try again from Ultra Accessories."),
    };
    let page = format!("<!doctype html><html lang=\"{}\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>{title}</title><style>:root{{color-scheme:light dark}}body{{margin:0;min-height:100vh;display:grid;place-content:center;text-align:center;font:16px/1.5 system-ui}}h1{{font-size:26px;margin:0 0 6px}}p{{margin:0;opacity:.65}}</style><h1>{title}</h1><p>{text}</p>", if sk { "sk" } else { "en" });
    // The address with the code goes nowhere further.
    w.respond(200, "text/html; charset=utf-8", "Connection: close\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'\r\n", page.as_bytes())?;
    Ok(Some(r))
}

#[cfg(test)]
mod tests;
