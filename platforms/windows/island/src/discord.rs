//! The call in Discord, through the interface the Discord program offers on this computer (its RPC
//! over a named pipe). Discord asks the user once whether we may. It lets in only an app it has
//! approved, or the owner of an app and the people invited to test it; so the user gives the number
//! of an app of their own. No secret is needed, as the app is a public client (PKCE).
//!
//! Nothing that is said is heard here, only who is there and who speaks. Names stay in memory.
use crate::{gfx, lyrics::web_text, web};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    io::{Error, Result},
    sync::{
        mpsc::{channel, Receiver, Sender},
        Arc, Mutex,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows::{
    core::{HSTRING, PWSTR},
    Win32::{
        Foundation::*,
        Security::Cryptography::*,
        Storage::FileSystem::*,
        System::{Com::*, Pipes::*, Threading::*, IO::*},
        UI::WindowsAndMessaging::PostMessageW,
    },
};

/// Has to be entered in the settings of that app at Discord, as its page asks for one.
const REDIRECT: &str = "http://127.0.0.1/callback";
const SCOPES: [&str; 3] = ["rpc", "rpc.voice.read", "rpc.voice.write"];

pub type Picture = Arc<(u32, u32, Vec<u8>)>;
#[derive(Clone, Default, PartialEq)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub avatar: String,
    pub speaks: bool,
    pub mute: bool,
    pub deaf: bool,
}
#[derive(Clone, Default, PartialEq)]
pub struct Voice {
    /// The channel with a call, or none.
    pub channel: Option<String>,
    pub name: String,
    pub people: Vec<Person>,
    pub mute: bool,
    pub deaf: bool,
    /// Who we are.
    pub me: String,
}
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum State {
    #[default]
    Off,
    /// No number of an app yet.
    NoApp,
    /// Discord is not running.
    Closed,
    Ask,
    Waiting,
    Ok,
    Denied,
    Error,
}
impl State {
    pub fn name(self) -> &'static str {
        match self {
            State::Off => "off",
            State::NoApp => "noapp",
            State::Closed => "closed",
            State::Ask => "ask",
            State::Waiting => "waiting",
            State::Ok => "ok",
            State::Denied => "denied",
            State::Error => "error",
        }
    }
}

static NOW: Mutex<(State, Option<Voice>)> = Mutex::new((State::Off, None));
/// Small pictures of people, by person and picture; `None` while it is being fetched.
static FACES: Mutex<Option<HashMap<(String, String), Option<Picture>>>> = Mutex::new(None);

pub fn now() -> (State, Option<Voice>) {
    NOW.lock().unwrap().clone()
}
pub fn face(id: &str, avatar: &str) -> Option<Picture> {
    FACES.lock().unwrap().as_ref()?.get(&(id.to_string(), avatar.to_string()))?.clone()
}

pub enum Cmd {
    /// Number of the app; `None` while the call is turned off in the settings.
    App(Option<String>),
    /// The user wants to be asked by Discord.
    Connect,
    Forget,
    Mute(bool),
    Deaf(bool),
    Leave,
}
pub struct Control {
    tx: Sender<Cmd>,
    bell: isize,
}
impl Control {
    pub fn send(&self, c: Cmd) {
        let _ = self.tx.send(c);
        let _ = unsafe { SetEvent(HANDLE(self.bell as _)) };
    }
}

#[derive(Clone, Copy)]
struct Tell(isize, u32);
impl Tell {
    fn post(self) {
        let _ = unsafe { PostMessageW(Some(HWND(self.0 as _)), self.1, WPARAM(0), LPARAM(0)) };
    }
    fn state(self, s: State) {
        let mut n = NOW.lock().unwrap();
        if n.0 != s {
            n.0 = s;
            // For the settings window.
            let _ = std::fs::write(crate::data_dir().join("discord.txt"), format!("state={}\n", s.name()));
        }
        if s != State::Ok {
            n.1 = None;
        }
        drop(n);
        self.post();
    }
    fn voice(self, v: &Voice) {
        NOW.lock().unwrap().1 = Some(v.clone());
        self.post();
    }
}

pub fn start(hwnd: HWND, msg: u32, app: Option<String>) -> Control {
    let (tx, rx) = channel();
    // What the last run has left there is not true any more.
    let _ = std::fs::remove_file(crate::data_dir().join("discord.txt"));
    let bell = unsafe { CreateEventW(None, false, false, None) }.unwrap_or_default().0 as isize;
    let tell = Tell(hwnd.0 as isize, msg);
    std::thread::spawn(move || run(rx, bell, tell, app));
    Control { tx, bell }
}

fn run(rx: Receiver<Cmd>, bell: isize, tell: Tell, mut app: Option<String>) {
    // Pictures are fetched one after another.
    let (want, wanted) = channel::<(String, String)>();
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        for (id, hash) in wanted {
            let url = format!("https://cdn.discordapp.com/avatars/{id}/{hash}.png?size=64");
            let px = web::send(&web::Request { method: "GET", url: &url, headers: vec![], body: vec![] }).ok().filter(|a| a.status == 200).and_then(|a| gfx::decode_pixels(&a.body, Some(64)).ok());
            if let Some(px) = px {
                FACES.lock().unwrap().get_or_insert_default().insert((id, hash), Some(Arc::new(px)));
                tell.post();
            }
        }
    });
    let (mut asked, mut after) = (false, State::Ask);
    loop {
        // What to do before anything else, and how long to wait for the next wish.
        let id = app.clone().unwrap_or_default();
        let wait = match &app {
            None => Some((State::Off, None)),
            Some(a) if a.is_empty() => Some((State::NoApp, None)),
            Some(a) if !asked && Token::load(a).is_none() => Some((after, None)),
            Some(_) => match Pipe::open() {
                None => Some((State::Closed, Some(Duration::from_secs(10)))),
                Some(p) => {
                    let end = talk(p, &id, &rx, bell, tell, &want, std::mem::take(&mut asked));
                    match end {
                        End::Wish(c) => {
                            apply(c, &mut app, &mut asked, &mut after);
                            continue;
                        }
                        End::Closed => Some((State::Closed, Some(Duration::from_secs(5)))),
                        End::Denied => {
                            after = State::Denied;
                            continue;
                        }
                        End::Again => {
                            after = State::Ask;
                            continue;
                        }
                        End::Failed(e) => {
                            crate::log(&format!("discord: {e}"));
                            after = State::Error;
                            Some((State::Error, Some(Duration::from_secs(60))))
                        }
                    }
                }
            },
        };
        let Some((state, time)) = wait else { continue };
        tell.state(state);
        let got = match time {
            Some(t) => rx.recv_timeout(t).map_err(|e| e == std::sync::mpsc::RecvTimeoutError::Disconnected),
            None => rx.recv().map_err(|_| true),
        };
        match got {
            Ok(c) => apply(c, &mut app, &mut asked, &mut after),
            Err(true) => return,
            Err(false) => {}
        }
    }
}
fn apply(c: Cmd, app: &mut Option<String>, asked: &mut bool, after: &mut State) {
    match c {
        Cmd::App(a) => {
            if *app != a {
                (*app, *asked, *after) = (a, false, State::Ask);
            }
        }
        Cmd::Connect => *asked = true,
        Cmd::Forget => {
            if let Some(t) = app.as_ref().and_then(|a| Token::load(a)) {
                let _ = form("token/revoke", &[("client_id", &t.app), ("token", &t.refresh), ("token_type_hint", "refresh_token")]);
            }
            let _ = std::fs::remove_file(Token::path());
            (*asked, *after) = (false, State::Ask);
        }
        // There is no call to change.
        Cmd::Mute(_) | Cmd::Deaf(_) | Cmd::Leave => {}
    }
}

enum End {
    /// Something that ends the connection.
    Wish(Cmd),
    Closed,
    Denied,
    /// The permission is not valid any more.
    Again,
    Failed(Error),
}
impl From<Error> for End {
    fn from(e: Error) -> End {
        if matches!(e.raw_os_error(), Some(109 | 232 | 233)) || e.kind() == std::io::ErrorKind::UnexpectedEof { End::Closed } else { End::Failed(e) }
    }
}

/// One connection, from the greeting to its end.
fn talk(mut p: Pipe, app: &str, rx: &Receiver<Cmd>, bell: isize, tell: Tell, want: &Sender<(String, String)>, asked: bool) -> End {
    let mut inner = || -> std::result::Result<std::convert::Infallible, End> {
        p.send(0, &json!({ "v": 1, "client_id": app }))?;
        p.until(20, |v| v["evt"] == "READY")?;
        let mut token = match Token::load(app) {
            Some(t) if t.until > seconds() + 86_400 => t,
            Some(t) => t.renew()?,
            None if asked => {
                tell.state(State::Waiting);
                let secret = random();
                let args = json!({ "client_id": app, "scopes": SCOPES, "response_type": "code", "code_challenge": hash(&secret), "code_challenge_method": "S256" });
                p.command("AUTHORIZE", None, args)?;
                let v = p.until(180, |v| v["cmd"] == "AUTHORIZE")?;
                if v["evt"] == "ERROR" {
                    // 5000: the user has closed the question.
                    crate::log(&format!("discord: not allowed, {}", v["data"]["code"]));
                    return Err(End::Denied);
                }
                let code = v["data"]["code"].as_str().unwrap_or("");
                Token::get(app, &[("grant_type", "authorization_code"), ("code", code), ("redirect_uri", REDIRECT), ("code_verifier", &secret)])?
            }
            None => return Err(End::Again),
        };
        let mut voice = Voice::default();
        for again in [true, false] {
            p.command("AUTHENTICATE", None, json!({ "access_token": token.access }))?;
            let v = p.until(20, |v| v["cmd"] == "AUTHENTICATE")?;
            if v["evt"] != "ERROR" {
                voice.me = v["data"]["user"]["id"].as_str().unwrap_or("").into();
                break;
            }
            if !again {
                let _ = std::fs::remove_file(Token::path());
                return Err(End::Again);
            }
            token = token.renew()?;
        }
        tell.state(State::Ok);
        for e in ["VOICE_CHANNEL_SELECT", "VOICE_SETTINGS_UPDATE"] {
            p.command("SUBSCRIBE", Some(e), json!({}))?;
        }
        p.command("GET_VOICE_SETTINGS", None, json!({}))?;
        p.command("GET_SELECTED_VOICE_CHANNEL", None, json!({}))?;
        loop {
            for c in rx.try_iter() {
                match c {
                    Cmd::Mute(on) => p.command("SET_VOICE_SETTINGS", None, json!({ "mute": on }))?,
                    Cmd::Deaf(on) => p.command("SET_VOICE_SETTINGS", None, json!({ "deaf": on }))?,
                    Cmd::Leave => p.command("SELECT_VOICE_CHANNEL", None, json!({ "channel_id": null }))?,
                    Cmd::Connect => {}
                    Cmd::App(a) if a.as_deref() == Some(app) => {}
                    c => return Err(End::Wish(c)),
                }
            }
            let Some(v) = p.next(Some(bell), None)? else { continue };
            let old = voice.clone();
            for (cmd, evt, args) in voice.take(&v) {
                p.command(cmd, evt, args)?;
            }
            if voice != old {
                for q in voice.people.iter().filter(|q| !q.avatar.is_empty()) {
                    let key = (q.id.clone(), q.avatar.clone());
                    let mut all = FACES.lock().unwrap();
                    let all = all.get_or_insert_default();
                    if !all.contains_key(&key) {
                        all.insert(key.clone(), None);
                        let _ = want.send(key);
                    }
                }
                tell.voice(&voice);
            }
        }
    };
    let Err(e) = inner();
    e
}

type Ask = (&'static str, Option<&'static str>, Value);
const HEARD: [&str; 5] = ["VOICE_STATE_CREATE", "VOICE_STATE_UPDATE", "VOICE_STATE_DELETE", "SPEAKING_START", "SPEAKING_STOP"];
impl Voice {
    /// Takes in what Discord says; returns what to ask next.
    fn take(&mut self, v: &Value) -> Vec<Ask> {
        let (d, mut ask) = (&v["data"], vec![]);
        if v["evt"] == "ERROR" {
            return ask;
        }
        match (v["cmd"].as_str().unwrap_or(""), v["evt"].as_str().unwrap_or("")) {
            ("GET_SELECTED_VOICE_CHANNEL", _) => {
                let id = digits(&d["id"]);
                if id != self.channel {
                    if let Some(old) = &self.channel {
                        ask.extend(HEARD.map(|e| ("UNSUBSCRIBE", Some(e), json!({ "channel_id": old }))));
                    }
                    if let Some(new) = &id {
                        ask.extend(HEARD.map(|e| ("SUBSCRIBE", Some(e), json!({ "channel_id": new }))));
                    }
                }
                self.people = if id.is_some() { d["voice_states"].as_array().into_iter().flatten().filter_map(person).take(100).collect() } else { vec![] };
                self.name = if id.is_some() { d["name"].as_str().unwrap_or("").into() } else { String::new() };
                self.channel = id;
            }
            ("DISPATCH", "VOICE_CHANNEL_SELECT") => ask.push(("GET_SELECTED_VOICE_CHANNEL", None, json!({}))),
            ("GET_VOICE_SETTINGS" | "SET_VOICE_SETTINGS", _) | ("DISPATCH", "VOICE_SETTINGS_UPDATE") => {
                if let (Some(m), Some(f)) = (d["mute"].as_bool(), d["deaf"].as_bool()) {
                    (self.mute, self.deaf) = (m, f);
                }
            }
            ("DISPATCH", "VOICE_STATE_CREATE" | "VOICE_STATE_UPDATE") if self.channel.is_some() => {
                if let Some(mut p) = person(d) {
                    match self.people.iter_mut().find(|q| q.id == p.id) {
                        Some(q) => {
                            p.speaks = q.speaks;
                            *q = p;
                        }
                        None => self.people.push(p),
                    }
                }
            }
            ("DISPATCH", "VOICE_STATE_DELETE") => {
                let id = digits(&d["user"]["id"]);
                self.people.retain(|q| Some(&q.id) != id.as_ref());
            }
            ("DISPATCH", e @ ("SPEAKING_START" | "SPEAKING_STOP")) => {
                let id = digits(&d["user_id"]);
                if let Some(q) = self.people.iter_mut().find(|q| Some(&q.id) == id.as_ref()) {
                    q.speaks = e == "SPEAKING_START";
                }
            }
            _ => {}
        }
        ask
    }
}
/// Only digits, as it becomes a part of an address.
fn digits(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty() && s.len() < 30 && s.bytes().all(|b| b.is_ascii_digit())).map(Into::into)
}
fn person(v: &Value) -> Option<Person> {
    let (u, s) = (&v["user"], &v["voice_state"]);
    let on = |k: &str| s[k].as_bool().unwrap_or(false);
    let name = [&v["nick"], &u["global_name"], &u["username"]].into_iter().filter_map(|n| n.as_str()).find(|n| !n.trim().is_empty()).unwrap_or("?");
    Some(Person {
        id: digits(&u["id"])?,
        name: name.trim().into(),
        avatar: u["avatar"].as_str().filter(|a| a.len() < 80 && a.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')).unwrap_or("").into(),
        speaks: false,
        mute: on("mute") || on("self_mute") || on("suppress"),
        deaf: on("deaf") || on("self_deaf"),
    })
}

fn seconds() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The permission, kept encrypted for this account of Windows.
struct Token {
    app: String,
    access: String,
    refresh: String,
    until: u64,
}
impl Token {
    fn path() -> std::path::PathBuf {
        crate::data_dir().join("discord.dat")
    }
    fn load(app: &str) -> Option<Token> {
        let v: Value = serde_json::from_slice(&sealed(&std::fs::read(Self::path()).ok()?, false)?).ok()?;
        let s = |k: &str| v[k].as_str().map(String::from);
        Some(Token { app: s("app")?, access: s("access")?, refresh: s("refresh")?, until: v["until"].as_u64()? }).filter(|t| t.app == app)
    }
    fn get(app: &str, with: &[(&str, &str)]) -> std::result::Result<Token, End> {
        let mut all = vec![("client_id", app)];
        all.extend_from_slice(with);
        let a = form("token", &all)?;
        let v: Value = serde_json::from_slice(&a.body).unwrap_or_default();
        if a.status != 200 {
            // Only the kind of the error; never what was sent.
            crate::log(&format!("discord: {} {}", a.status, v["error"].as_str().unwrap_or("")));
            return Err(if v["error"] == "invalid_grant" {
                let _ = std::fs::remove_file(Self::path());
                End::Again
            } else {
                End::Failed(Error::other("no permission from the server"))
            });
        }
        let s = |k: &str| v[k].as_str().map(String::from).ok_or_else(|| Error::other("an answer without a token"));
        let t = Token { app: app.into(), access: s("access_token")?, refresh: s("refresh_token")?, until: seconds() + v["expires_in"].as_u64().unwrap_or(0) };
        let b = json!({ "app": t.app, "access": t.access, "refresh": t.refresh, "until": t.until }).to_string();
        if let Some(b) = sealed(b.as_bytes(), true) {
            std::fs::write(Self::path(), b)?;
        }
        Ok(t)
    }
    fn renew(&self) -> std::result::Result<Token, End> {
        Token::get(&self.app, &[("grant_type", "refresh_token"), ("refresh_token", &self.refresh)])
    }
}
fn form(what: &str, all: &[(&str, &str)]) -> Result<web::Answer> {
    let body = all.iter().map(|(k, v)| format!("{k}={}", web_text(v))).collect::<Vec<_>>().join("&");
    web::send(&web::Request { method: "POST", url: &format!("https://discord.com/api/v10/oauth2/{what}"), headers: vec!["Content-Type: application/x-www-form-urlencoded".into()], body: body.into() })
}
fn sealed(b: &[u8], lock: bool) -> Option<Vec<u8>> {
    let from = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 };
    let mut to = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if lock { CryptProtectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to) } else { CryptUnprotectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to) }.ok()?;
        let v = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(to.pbData as _)));
        Some(v)
    }
}
fn random() -> String {
    let mut b = [0u8; 32];
    let _ = unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    base64(&b)
}
fn hash(s: &str) -> String {
    let mut b = [0u8; 32];
    let _ = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, s.as_bytes(), &mut b) };
    base64(&b)
}
/// The kind for addresses, without padding.
fn base64(b: &[u8]) -> String {
    let set = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    b.chunks(3).flat_map(|c| {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        (0..=c.len()).map(move |i| set[(n >> (18 - 6 * i)) as usize & 63] as char)
    }).collect()
}

/// The pipe of Discord: each message is a kind, a length and JSON. Reading waits without polling.
struct Pipe {
    h: HANDLE,
    read: HANDLE,
    write: HANDLE,
    over: Box<OVERLAPPED>,
    buf: Box<[u8; 32768]>,
    got: Vec<u8>,
    reading: bool,
}
impl Drop for Pipe {
    fn drop(&mut self) {
        unsafe {
            if self.reading {
                let _ = CancelIoEx(self.h, Some(&*self.over));
                // The buffer must not go before Windows is done with it.
                let _ = GetOverlappedResult(self.h, &*self.over, &mut 0, true);
            }
            for h in [self.h, self.read, self.write] {
                let _ = CloseHandle(h);
            }
        }
    }
}
/// Any program could make a pipe of this name and would be given our permission.
fn discord(h: HANDLE) -> bool {
    unsafe {
        let (mut pid, mut b, mut n) = (0, [0u16; 512], 512);
        let Ok(()) = GetNamedPipeServerProcessId(h, &mut pid) else { return false };
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(p);
        let path = String::from_utf16_lossy(&b[..n as usize]).to_lowercase();
        ok && matches!(path.rsplit('\\').next(), Some("discord.exe" | "discordptb.exe" | "discordcanary.exe"))
    }
}
impl Pipe {
    fn open() -> Option<Pipe> {
        (0..10).find_map(|i| unsafe {
            let name = HSTRING::from(format!(r"\\.\pipe\discord-ipc-{i}"));
            let h = CreateFileW(&name, GENERIC_READ.0 | GENERIC_WRITE.0, FILE_SHARE_NONE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION, None).ok()?;
            if !discord(h) {
                let _ = CloseHandle(h);
                return None;
            }
            let (read, write) = (CreateEventW(None, true, false, None).ok()?, CreateEventW(None, true, false, None).ok()?);
            Some(Pipe { h, read, write, over: Default::default(), buf: Box::new([0; 32768]), got: vec![], reading: false })
        })
    }

    fn send(&mut self, kind: u32, v: &Value) -> Result<()> {
        let body = v.to_string();
        let mut b = kind.to_le_bytes().to_vec();
        b.extend((body.len() as u32).to_le_bytes());
        b.extend(body.as_bytes());
        unsafe {
            let mut o = OVERLAPPED { hEvent: self.write, ..Default::default() };
            if let Err(e) = WriteFile(self.h, Some(&b), None, Some(&mut o)) {
                if e.code() != ERROR_IO_PENDING.to_hresult() {
                    return Err(os(e));
                }
            }
            if WaitForSingleObject(self.write, 5000) != WAIT_OBJECT_0 {
                let _ = CancelIoEx(self.h, Some(&o));
            }
            let mut n = 0;
            GetOverlappedResult(self.h, &o, &mut n, true).map_err(os)
        }
    }
    fn command(&mut self, cmd: &str, evt: Option<&str>, args: Value) -> Result<()> {
        let mut v = json!({ "cmd": cmd, "args": args, "nonce": random() });
        if let Some(e) = evt {
            v["evt"] = e.into();
        }
        self.send(1, &v)
    }

    /// The next message; `None` when the bell rang first or the time is over.
    fn next(&mut self, bell: Option<isize>, until: Option<Instant>) -> Result<Option<Value>> {
        loop {
            while let Some((kind, b)) = frame(&mut self.got)? {
                let v: Value = serde_json::from_slice(&b).unwrap_or_default();
                match kind {
                    1 => return Ok(Some(v)),
                    2 => return Err(Error::other(format!("closed by Discord, {}", v["code"]))),
                    3 => self.send(4, &v)?,
                    _ => {}
                }
            }
            unsafe {
                if !self.reading {
                    *self.over = OVERLAPPED { hEvent: self.read, ..Default::default() };
                    if let Err(e) = ReadFile(self.h, Some(&mut self.buf[..]), None, Some(&mut *self.over)) {
                        if e.code() != ERROR_IO_PENDING.to_hresult() {
                            return Err(os(e));
                        }
                    }
                    self.reading = true;
                }
                let all = [self.read, HANDLE(bell.unwrap_or(0) as _)];
                let ms = until.map_or(INFINITE, |t| t.saturating_duration_since(Instant::now()).as_millis() as u32);
                if WaitForMultipleObjects(&all[..1 + bell.is_some() as usize], false, ms) != WAIT_OBJECT_0 {
                    return Ok(None);
                }
                self.reading = false;
                let mut n = 0;
                GetOverlappedResult(self.h, &*self.over, &mut n, true).map_err(os)?;
                if n == 0 {
                    return Err(std::io::ErrorKind::UnexpectedEof.into());
                }
                self.got.extend_from_slice(&self.buf[..n as usize]);
            }
        }
    }
    /// Waits for one certain message, for so many seconds.
    fn until(&mut self, secs: u64, what: impl Fn(&Value) -> bool) -> Result<Value> {
        let end = Instant::now() + Duration::from_secs(secs);
        loop {
            match self.next(None, Some(end))? {
                Some(v) if what(&v) => return Ok(v),
                Some(_) => {}
                None => return Err(std::io::ErrorKind::TimedOut.into()),
            }
        }
    }
}
fn os(e: windows::core::Error) -> Error {
    Error::from_raw_os_error(e.code().0 & 0xffff)
}
/// Cuts one whole message off the front.
fn frame(got: &mut Vec<u8>) -> Result<Option<(u32, Vec<u8>)>> {
    let word = |i: usize| got.get(i..i + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let (Some(kind), Some(n)) = (word(0), word(4)) else { return Ok(None) };
    if n > 8 << 20 {
        return Err(Error::other("a message that is too long"));
    }
    if got.len() < 8 + n as usize {
        return Ok(None);
    }
    let rest = got.split_off(8 + n as usize);
    Ok(Some((kind, std::mem::replace(got, rest).split_off(8))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(id: &str, nick: Option<&str>, mute: bool) -> Value {
        json!({ "nick": nick, "user": { "id": id, "username": "plain", "avatar": "abc" }, "voice_state": { "self_mute": mute } })
    }

    #[test]
    fn follows_a_call() {
        let mut v = Voice::default();
        let ask = v.take(&json!({ "cmd": "GET_SELECTED_VOICE_CHANNEL", "data": { "id": "7", "name": "General", "voice_states": [state("1", Some("Ann"), false), state("2", None, true)] } }));
        assert_eq!((ask.len(), v.people.len(), v.people[1].name.as_str(), v.people[1].mute), (5, 2, "plain", true));
        assert_eq!(ask[3].2["channel_id"], "7");
        v.take(&json!({ "cmd": "DISPATCH", "evt": "SPEAKING_START", "data": { "user_id": "1" } }));
        let mut s = state("1", Some("Ann"), true);
        s["user"]["avatar"] = "../x".into();
        v.take(&json!({ "cmd": "DISPATCH", "evt": "VOICE_STATE_UPDATE", "data": s }));
        assert!(v.people[0].speaks && v.people[0].mute && v.people[0].avatar.is_empty());
        v.take(&json!({ "cmd": "DISPATCH", "evt": "SPEAKING_STOP", "data": { "user_id": "1" } }));
        v.take(&json!({ "cmd": "DISPATCH", "evt": "VOICE_STATE_DELETE", "data": state("2", None, false) }));
        assert!(!v.people[0].speaks && v.people.len() == 1);
        v.take(&json!({ "cmd": "DISPATCH", "evt": "VOICE_SETTINGS_UPDATE", "data": { "mute": true, "deaf": false } }));
        assert!(v.mute);
        // Left: nothing is listened to any more.
        let ask = v.take(&json!({ "cmd": "GET_SELECTED_VOICE_CHANNEL", "data": null }));
        assert!(ask.len() == 5 && ask[0].0 == "UNSUBSCRIBE" && v.channel.is_none() && v.people.is_empty());
    }

    #[test]
    fn messages_in_pieces() {
        let mut b = vec![1, 0, 0, 0, 2, 0, 0, 0, b'{'];
        assert!(frame(&mut b).unwrap().is_none());
        b.extend([b'}', 3]);
        assert_eq!(frame(&mut b).unwrap(), Some((1, b"{}".to_vec())));
        assert_eq!(b, [3]);
        assert!(frame(&mut vec![1, 0, 0, 0, 255, 255, 255, 255]).is_err());
    }

    #[test]
    fn challenge() {
        // The example of RFC 7636.
        assert_eq!(hash("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        assert_eq!(random().len(), 43);
    }
}
