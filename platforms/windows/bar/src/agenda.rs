//! What the panel of the clock shows: notifications of Windows, and calendars the user has added by
//! their link. Nothing is asked while the panel is closed.
use crate::ics::{date_of, day_of, Calendar, Event, DAY};
use std::{
    sync::{
        mpsc::{channel, RecvTimeoutError, Sender},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Networking::WinHttp::*,
        Security::Cryptography::*,
        System::{Com::*, SystemInformation::GetLocalTime, Time::*},
        UI::WindowsAndMessaging::PostMessageW,
    },
    UI::Notifications::{Management::*, *},
};

/// UTC to our own clock, both in minutes since 1970.
pub fn local(at: i64) -> i64 {
    let (y, m, d) = date_of(at.div_euclid(DAY));
    let t = at.rem_euclid(DAY);
    let utc = SYSTEMTIME { wYear: y as u16, wMonth: m as u16, wDay: d as u16, wHour: (t / 60) as u16, wMinute: (t % 60) as u16, ..Default::default() };
    let mut l = SYSTEMTIME::default();
    match unsafe { SystemTimeToTzSpecificLocalTime(None, &utc, &mut l) } {
        Ok(_) => minutes(&l),
        Err(_) => at,
    }
}
pub fn minutes(t: &SYSTEMTIME) -> i64 {
    day_of(t.wYear as i64, t.wMonth as i64, t.wDay as i64) * DAY + t.wHour as i64 * 60 + t.wMinute as i64
}
pub fn today() -> i64 {
    minutes(&unsafe { GetLocalTime() }).div_euclid(DAY)
}

// --- notifications

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Note {
    pub id: u32,
    pub app: String,
    /// What Windows knows the program by.
    pub aumid: String,
    pub title: String,
    pub body: String,
    /// On our clock.
    pub at: i64,
}
#[derive(Clone, Default, PartialEq, Debug)]
pub enum Notes {
    #[default]
    Waiting,
    /// Windows does not let us read them.
    Denied,
    Failed,
    Ready(Vec<Note>),
}
pub type NoteSlot = Arc<Mutex<Notes>>;
pub enum Tell {
    /// The panel is open, or no longer.
    Watch(bool),
    /// The dock shows how many there are, which may take a little longer.
    Count(bool),
    Remove(u32),
    Clear,
    /// Ask the user for the permission.
    Ask,
}

fn read(l: &UserNotificationListener) -> Result<Vec<Note>> {
    let mut v = vec![];
    for n in l.GetNotificationsAsync(NotificationKinds::Toast)?.join()? {
        // One that cannot be read must not hide the others.
        let Ok(id) = n.Id() else { continue };
        let mut texts: Vec<String> = vec![];
        if let Ok(b) = n.Notification().and_then(|n| n.Visual()).and_then(|v| v.GetBinding(&KnownNotificationBindings::ToastGeneric()?)).and_then(|b| b.GetTextElements()) {
            texts = b.into_iter().filter_map(|t| t.Text().ok()).map(|t| t.to_string().split_whitespace().collect::<Vec<_>>().join(" ")).filter(|t| !t.is_empty()).collect();
        }
        let info = n.AppInfo().ok();
        let aumid = info.as_ref().and_then(|a| a.AppUserModelId().ok()).map_or(String::new(), |s| s.to_string());
        let app = info.and_then(|a| a.DisplayInfo().ok()?.DisplayName().ok()).map_or(String::new(), |s| s.to_string());
        let app = if !app.is_empty() { app } else if !aumid.is_empty() { crate::player_name(&aumid) } else { "Windows".into() };
        let at = n.CreationTime().map_or(0, |t| local(t.UniversalTime / 600_000_000 - 194_074_560));
        let title = if texts.is_empty() { app.clone() } else { texts.remove(0) };
        v.push(Note { id, app, aumid, title, body: texts.join(" "), at });
    }
    v.sort_by_key(|n| std::cmp::Reverse((n.at, n.id)));
    Ok(v)
}

pub fn notes(owner: HWND, msg: u32, slot: NoteSlot) -> Sender<Tell> {
    let (tx, rx) = channel::<Tell>();
    let owner = owner.0 as isize;
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let (mut watched, mut counted) = (false, false);
        let mut said = String::new();
        loop {
            // The event of new ones is refused to programs without a package, so they are looked for.
            match rx.recv_timeout(Duration::from_millis(if watched { 1200 } else if counted { 4000 } else { 86_400_000 })) {
                Err(RecvTimeoutError::Disconnected) => return,
                Err(_) => {}
                Ok(c) => {
                    let l = UserNotificationListener::Current();
                    let r = match (c, l) {
                        (Tell::Watch(on), _) => {
                            watched = on;
                            Ok(())
                        }
                        (Tell::Count(on), _) => {
                            counted = on;
                            Ok(())
                        }
                        (Tell::Remove(id), Ok(l)) => l.RemoveNotification(id),
                        (Tell::Clear, Ok(l)) => l.ClearNotifications(),
                        (Tell::Ask, Ok(l)) => l.RequestAccessAsync().and_then(|a| a.join()).map(|_| ()),
                        (_, Err(e)) => Err(e),
                    };
                    if let Err(e) = r {
                        crate::log(&format!("notifications: {e}"));
                    }
                }
            }
            if !watched && !counted {
                continue;
            }
            let new = match UserNotificationListener::Current().and_then(|l| Ok((l.GetAccessStatus()?, l))) {
                Ok((UserNotificationListenerAccessStatus::Allowed, l)) => read(&l).map_or_else(|e| (Notes::Failed, e.to_string()), |v| (Notes::Ready(v), "read".into())),
                Ok((s, _)) => (Notes::Denied, format!("access {}", s.0)),
                Err(e) => (Notes::Failed, e.to_string()),
            };
            if new.1 != said {
                crate::log(&format!("notifications: {}", new.1));
                said = new.1;
            }
            let mut s = slot.lock().unwrap();
            if *s != new.0 {
                *s = new.0;
                drop(s);
                let _ = unsafe { PostMessageW(Some(HWND(owner as _)), msg, WPARAM(0), LPARAM(0)) };
            }
        }
    });
    tx
}

// --- calendars

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Wrong {
    Link,
    Twice,
    NoAnswer,
    NoCalendar,
}
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Days {
    pub names: Vec<String>,
    pub events: Vec<Event>,
    /// One is being added.
    pub busy: bool,
    pub wrong: Option<Wrong>,
    /// Counts those added, so that the page knows when it worked.
    pub added: u32,
}
pub type DaySlot = Arc<Mutex<Days>>;
pub enum Order {
    /// The panel shows the month of this day.
    Look(i64),
    Add(String),
    Remove(usize),
    /// A download has ended.
    Got { url: String, new: bool, text: Option<String> },
}

struct Source {
    url: String,
    text: String,
    cal: Calendar,
}

/// The address to download from. The link is as good as a password to the calendar, so it never
/// goes over an open connection.
pub fn address(s: &str) -> Option<String> {
    let s = s.trim();
    let (kind, rest) = s.split_once("://")?;
    let ok = ["https", "webcal", "webcals"].iter().any(|k| kind.eq_ignore_ascii_case(k));
    let host = rest.split(['/', '?', '#']).next()?;
    (ok && host.contains('.') && !host.contains('@') && !s.contains(char::is_whitespace)).then(|| format!("https://{rest}"))
}

fn download(url: &str) -> Result<Vec<u8>> {
    struct Handle(*mut core::ffi::c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            let _ = unsafe { WinHttpCloseHandle(self.0) };
        }
    }
    let open = |h: *mut core::ffi::c_void| if h.is_null() { Err(Error::from_thread()) } else { Ok(Handle(h)) };
    let rest = url.strip_prefix("https://").ok_or(E_INVALIDARG)?;
    let cut = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, path) = rest.split_at(cut);
    let path = path.split('#').next().unwrap_or("");
    let path = if path.starts_with('/') { path.to_string() } else { format!("/{path}") };
    let (host, port) = host.split_once(':').map_or((host, 443), |(h, p)| (h, p.parse().unwrap_or(443)));
    unsafe {
        let s = open(WinHttpOpen(w!("UltraAccessories/0.1"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        WinHttpSetTimeouts(s.0, 10_000, 10_000, 20_000, 30_000)?;
        let c = open(WinHttpConnect(s.0, &HSTRING::from(host), port, 0))?;
        let r = open(WinHttpOpenRequest(c.0, w!("GET"), &HSTRING::from(path), None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        WinHttpSendRequest(r.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut())?;
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut())?;
        if code != 200 {
            crate::log(&format!("calendar: HTTP {code}"));
            return Err(E_FAIL.into());
        }
        let mut out = vec![];
        loop {
            let (mut b, mut n) = ([0u8; 16384], 0);
            WinHttpReadData(r.0, b.as_mut_ptr() as _, b.len() as u32, &mut n)?;
            if n == 0 {
                return Ok(out);
            }
            out.extend_from_slice(&b[..n as usize]);
            if out.len() > 32 << 20 {
                return Err(E_OUTOFMEMORY.into());
            }
        }
    }
}

/// Locks or unlocks for this account of Windows.
fn dpapi(b: &[u8], lock: bool) -> Result<Vec<u8>> {
    let from = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 };
    let mut to = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if lock { CryptProtectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to)? } else { CryptUnprotectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to)? }
        let v = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(to.pbData as _)));
        Ok(v)
    }
}
fn path() -> std::path::PathBuf {
    crate::data_dir().join("calendars.dat")
}
/// `None` if there is a file that cannot be read.
fn load() -> Option<Vec<Source>> {
    let b = match std::fs::read(path()) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(vec![]),
        r => r.ok()?,
    };
    let v: Vec<(String, String)> = serde_json::from_slice(&dpapi(&b, false).ok()?).ok()?;
    Some(v.into_iter().filter_map(|(url, text)| Some(Source { cal: Calendar::parse(&text)?, url, text })).collect())
}
fn save(all: &[Source]) {
    let v: Vec<(&str, &str)> = all.iter().map(|s| (s.url.as_str(), s.text.as_str())).collect();
    let write = || -> std::result::Result<(), Box<dyn std::error::Error>> {
        let tmp = path().with_extension("new");
        std::fs::write(&tmp, dpapi(&serde_json::to_vec(&v)?, true)?)?;
        Ok(std::fs::rename(&tmp, path())?)
    };
    if let Err(e) = write() {
        crate::log(&format!("calendars: not saved, {e}"));
    }
}

/// Read on both sides of the month that is shown.
const AROUND: i64 = 400;
/// A look after this long downloads them again.
const FRESH: Duration = Duration::from_secs(300);

pub fn days(owner: HWND, msg: u32, slot: DaySlot) -> Sender<Order> {
    let (tx, rx) = channel::<Order>();
    let (owner, back) = (owner.0 as isize, tx.clone());
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let fetch = |url: String, new: bool| {
            let back = back.clone();
            std::thread::spawn(move || {
                let text = match download(&url) {
                    Ok(b) => Some(String::from_utf8_lossy(&b).into_owned()),
                    Err(e) => {
                        // The link itself stays out of the log.
                        crate::log(&format!("calendar: {e}"));
                        None
                    }
                };
                let _ = back.send(Order::Got { url, new, text });
            });
        };
        let known = load();
        if known.is_none() {
            crate::log("calendars: the file cannot be read, put aside");
            let _ = std::fs::rename(path(), path().with_extension("old"));
        }
        let mut all = known.unwrap_or_default();
        let mut out = Days::default();
        let (mut mid, mut last): (i64, Option<Instant>) = (today(), None);
        // What the events in `out` were read around.
        let mut read: Option<i64> = None;
        for o in rx {
            match o {
                Order::Look(day) => {
                    if last.is_none_or(|t| t.elapsed() > FRESH) {
                        last = Some(Instant::now());
                        all.iter().for_each(|s| fetch(s.url.clone(), false));
                    }
                    mid = day;
                    if read.is_some_and(|r| (r - mid).abs() < AROUND - 100) {
                        continue;
                    }
                    read = None;
                }
                Order::Add(s) => {
                    out.wrong = match address(&s) {
                        None => Some(Wrong::Link),
                        Some(u) if all.iter().any(|a| a.url == u) => Some(Wrong::Twice),
                        Some(u) => {
                            fetch(u, true);
                            None
                        }
                    };
                    out.busy = out.wrong.is_none();
                }
                Order::Remove(n) => {
                    if n < all.len() {
                        all.remove(n);
                        save(&all);
                        read = None;
                    }
                }
                Order::Got { url, new, text } => {
                    let cal = text.as_deref().and_then(Calendar::parse);
                    let at = all.iter().position(|a| a.url == url);
                    if new {
                        out.busy = false;
                        out.wrong = match (&text, &cal) {
                            (None, _) => Some(Wrong::NoAnswer),
                            (_, None) => Some(Wrong::NoCalendar),
                            _ => None,
                        };
                    }
                    let (Some(text), Some(cal)) = (text, cal) else {
                        if !new {
                            continue;
                        }
                        post(owner, msg, &slot, &out);
                        continue;
                    };
                    match at {
                        // Some servers put the present time into every answer.
                        Some(n) if all[n].text == text => continue,
                        Some(n) => all[n] = Source { url, text, cal },
                        None if new => {
                            all.push(Source { url, text, cal });
                            out.added += 1;
                        }
                        // Removed meanwhile.
                        None => continue,
                    }
                    save(&all);
                    read = None;
                }
            }
            if read.is_none() {
                read = Some(mid);
                out.names = all.iter().map(|s| if s.cal.name.is_empty() { host(&s.url) } else { s.cal.name.clone() }).collect();
                out.events = all.iter().enumerate().flat_map(|(n, s)| s.cal.between((mid - AROUND) * DAY, (mid + AROUND) * DAY, local).into_iter().map(move |e| Event { from: n, ..e })).collect();
                out.events.sort_by_key(|e| (e.start, !e.whole));
            }
            post(owner, msg, &slot, &out);
        }
    });
    tx
}
fn post(owner: isize, msg: u32, slot: &DaySlot, new: &Days) {
    let mut s = slot.lock().unwrap();
    if *s != *new {
        *s = new.clone();
        let _ = unsafe { PostMessageW(Some(HWND(owner as _)), msg, WPARAM(0), LPARAM(0)) };
    }
}
fn host(url: &str) -> String {
    url.trim_start_matches("https://").split(['/', ':', '?']).next().unwrap_or("").into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links() {
        assert_eq!(address(" webcal://p01.icloud.com/x?a=1 ").as_deref(), Some("https://p01.icloud.com/x?a=1"));
        assert_eq!(address("HTTPS://calendar.google.com/a.ics").as_deref(), Some("https://calendar.google.com/a.ics"));
        for bad in ["http://a.sk/x", "a.sk/x", "https://localhost/", "https://me@a.sk/", "https://a.sk/x y", ""] {
            assert_eq!(address(bad), None, "{bad}");
        }
        assert_eq!(host("https://a.sk:8/x"), "a.sk");
    }

    #[test]
    fn locked_file() {
        let b = dpapi(b"link", true).unwrap();
        assert!(b != b"link" && dpapi(&b, false).unwrap() == b"link");
    }
}
