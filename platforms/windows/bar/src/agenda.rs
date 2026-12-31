//! What the panel of the clock shows: notifications of Windows, and calendars the user has added by
//! their link. Nothing is asked while the panel is closed.
use crate::{
    ics::{Calendar, Event, DAY},
    links::{address, download, host, load, path, save, Source},
};
pub use crate::links::{local, minutes, today};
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
        System::Com::*,
        UI::WindowsAndMessaging::PostMessageW,
    },
    UI::Notifications::{Management::*, *},
};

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
