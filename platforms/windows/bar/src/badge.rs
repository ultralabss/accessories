//! What is new in a program, for the badge on its icon in the dock.
//!
//! Told by the program itself first: the little picture it puts on its taskbar button
//! (`ITaskbarList3::SetOverlayIcon`). Programs hand that to the window named by the property
//! `TaskbandHWND` of the taskbar, and find the look-alike of `tray.rs` before the real one. The
//! numbers of the messages are those ManagedShell (Apache-2.0) has found out. Then a number in
//! front of the title, notifications nobody has looked at yet, and a window that asks for
//! attention by flashing.
use crate::{agenda::Note, apps::App, apps::Pixels};
use std::{
    collections::{HashMap, HashSet},
    sync::{
        atomic::{AtomicIsize, AtomicU32, Ordering},
        Mutex,
    },
};
use windows::{
    core::*,
    Win32::{Foundation::*, System::LibraryLoader::GetModuleHandleW, UI::{Shell::*, WindowsAndMessaging::*}},
};

#[derive(Clone, PartialEq, Debug)]
pub enum Badge {
    Count(u32),
    /// Something, nobody says how much.
    Dot,
    /// The program's own picture, and what tells it from others.
    Picture(u32, std::sync::Arc<Pixels>),
}

#[derive(Clone)]
struct Overlay {
    hwnd: isize,
    /// None when it could not be read.
    px: Option<std::sync::Arc<Pixels>>,
    rev: u32,
    says: String,
}
static OVERLAYS: Mutex<Vec<Overlay>> = Mutex::new(vec![]);
static OWNER: AtomicIsize = AtomicIsize::new(0);
static NOTE: AtomicU32 = AtomicU32::new(0);
static BAND: AtomicIsize = AtomicIsize::new(0);
const PROP: PCWSTR = w!("TaskbandHWND");

const OVERLAY: u32 = WM_USER + 79;
const OVERLAY_TEXT: u32 = WM_USER + 85;
/// Messages without pointers, which the real taskbar gets as well: tabs, full screen, progress.
const PLAIN: [u32; 9] = [50, 60, 64, 65, 67, 68, 71, 72, 75];

fn real() -> Option<HWND> {
    crate::taskbar::real().map(|t| HWND(unsafe { GetPropW(t, PROP) }.0)).filter(|h| !h.is_invalid())
}

extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let tell = || {
        let _ = unsafe { PostMessageW(Some(HWND(OWNER.load(Ordering::Relaxed) as _)), NOTE.load(Ordering::Relaxed), WPARAM(0), LPARAM(0)) };
    };
    let win = w.0 as isize;
    match m {
        OVERLAY => {
            static REV: AtomicU32 = AtomicU32::new(1);
            let px = (l.0 != 0).then(|| crate::tray::icon_pixels(HICON(l.0 as _)).map_err(|e| crate::log(&format!("badge: {e}"))).ok());
            {
                let mut all = OVERLAYS.lock().unwrap();
                all.retain(|o| o.hwnd != win && unsafe { IsWindow(Some(HWND(o.hwnd as _))) }.as_bool());
                all.extend(px.map(|p| Overlay { hwnd: win, px: p.map(Into::into), rev: REV.fetch_add(1, Ordering::Relaxed), says: String::new() }));
            }
            tell();
            if let Some(t) = real() {
                // While the icon still exists. An Explorer that hangs is not waited for.
                unsafe { SendMessageTimeoutW(t, m, w, l, SMTO_ABORTIFHUNG, 300, None) };
            }
            LRESULT(0)
        }
        OVERLAY_TEXT => {
            let mut pid = 0;
            unsafe {
                GetWindowThreadProcessId(HWND(win as _), Some(&mut pid));
                // Shared memory that belongs to the sender.
                let p = if l.0 != 0 { SHLockShared(HANDLE(l.0 as _), pid) } else { std::ptr::null_mut() };
                if !p.is_null() {
                    let text = p as *const u16;
                    let says = String::from_utf16_lossy(&(0..200).map(|i| text.add(i).read_unaligned()).take_while(|c| *c != 0).collect::<Vec<_>>());
                    let _ = SHUnlockShared(p);
                    if let Some(o) = OVERLAYS.lock().unwrap().iter_mut().find(|o| o.hwnd == win) {
                        o.says = says;
                    }
                    tell();
                }
            }
            LRESULT(0)
        }
        _ if m > WM_USER && PLAIN.contains(&(m - WM_USER)) => {
            if let Some(t) = real() {
                let _ = unsafe { PostMessageW(Some(t), m, w, l) };
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(h, m, w, l) },
    }
}

/// On the thread of the look-alike taskbar: the window the programs talk to.
pub fn listen(owner: isize, note: u32) {
    OWNER.store(owner, Ordering::Relaxed);
    NOTE.store(note, Ordering::Relaxed);
    unsafe {
        let inst = GetModuleHandleW(None).unwrap_or_default();
        let class = w!("UltraTaskband");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: class, ..Default::default() });
        if let Ok(h) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class, None, WS_POPUP, 0, 0, 0, 0, None, None, Some(inst.into()), None) {
            BAND.store(h.0 as isize, Ordering::Relaxed);
        }
    }
}
/// Whether programs find it, which they need not while Windows' own taskbar is in sight.
pub fn offer(tray: HWND, on: bool) {
    unsafe {
        let here = !GetPropW(tray, PROP).is_invalid();
        if on && !here {
            let _ = SetPropW(tray, PROP, Some(HANDLE(BAND.load(Ordering::Relaxed) as _)));
        } else if !on && here {
            let _ = RemovePropW(tray, PROP);
        }
    }
}
pub fn close() {
    let h = BAND.swap(0, Ordering::Relaxed);
    if h != 0 {
        let _ = unsafe { DestroyWindow(HWND(h as _)) };
    }
}

/// The only number in what a program says about its picture.
fn number(s: &str) -> Option<u32> {
    let mut all = s.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty());
    let n = all.next()?.parse().ok()?;
    (all.next().is_none() && !s.contains('%') && n > 0).then_some(n)
}
/// `(3) Discord`, `Telegram (12)`.
fn titled(s: &str) -> Option<u32> {
    let s = s.trim();
    let inside = match s.strip_prefix('(') {
        Some(r) => r.split_once(')')?.0,
        None => s.strip_suffix(')')?.rsplit_once('(')?.1,
    };
    inside.trim_end_matches('+').parse().ok().filter(|n| (1..10_000).contains(n))
}
/// Only programs for messages count in their title, elsewhere the number may mean anything.
fn counts_in_title(exe: &str) -> bool {
    let f = exe.rsplit('\\').next().unwrap_or("").to_lowercase();
    ["discord", "discordptb", "discordcanary", "telegram", "whatsapp", "whatsapp.root", "slack", "signal", "messenger", "teams", "ms-teams", "element", "viber", "skype", "beeper", "franz", "ferdium", "rambox"].contains(&f.trim_end_matches(".exe"))
}

#[derive(Default)]
pub struct Badges {
    /// Notifications that were there when their program was last in front.
    old: HashSet<u32>,
    notes: Vec<Note>,
    first: bool,
    /// Windows that flash.
    flash: HashSet<isize>,
}
impl Badges {
    pub fn flash(&mut self, h: isize) {
        self.flash.insert(h);
    }
    pub fn notes(&mut self, notes: Vec<Note>) {
        if !self.first {
            // Left over from before us; nobody knows which of them have been read.
            self.first = true;
            self.old.extend(notes.iter().map(|n| n.id));
        }
        self.old.retain(|o| notes.iter().any(|n| n.id == *o));
        self.notes = notes;
    }
    /// The badges by the place of the program in the list. `front` is the window in front.
    pub fn look(&mut self, apps: &[App], front: isize) -> HashMap<usize, Badge> {
        let overlays = OVERLAYS.lock().unwrap().clone();
        let mut all = HashMap::new();
        self.flash.retain(|h| *h != front && apps.iter().any(|a| a.windows.contains(h)));
        for (i, a) in apps.iter().enumerate() {
            let of = |n: &Note| a.id.aumid.as_deref().is_some_and(|x| x.eq_ignore_ascii_case(&n.aumid)) || !a.name.is_empty() && a.name.eq_ignore_ascii_case(&n.app);
            if a.windows.contains(&front) {
                self.old.extend(self.notes.iter().filter(|n| of(n)).map(|n| n.id));
            }
            let own: Vec<&Overlay> = overlays.iter().filter(|o| a.windows.contains(&o.hwnd)).collect();
            let b = if let Some(o) = own.first() {
                Some(match own.iter().filter_map(|o| number(&o.says)).max() {
                    Some(n) => Badge::Count(n),
                    None => o.px.clone().map_or(Badge::Dot, |p| Badge::Picture(o.rev, p)),
                })
            } else {
                let title = || a.windows.iter().filter_map(|h| titled(&crate::apps::title(*h))).max();
                let n = counts_in_title(&a.id.exe).then(title).flatten().unwrap_or_else(|| self.notes.iter().filter(|n| of(n) && !self.old.contains(&n.id)).count() as u32);
                if n > 0 { Some(Badge::Count(n)) } else { a.windows.iter().any(|h| self.flash.contains(h)).then_some(Badge::Dot) }
            };
            all.extend(b.map(|b| (i, b)));
        }
        all
    }
}

/// For the widget of unread messages: number (0 for a badge without one), name and what opens the
/// program, divided by tabs. Without any badges the file says so with a single `-`.
pub fn note(apps: &[App], all: Option<&HashMap<usize, Badge>>) -> String {
    let Some(all) = all else { return "-\n".into() };
    let mut list: Vec<_> = all.iter().filter_map(|(i, b)| Some((*i, apps.get(*i)?, if let Badge::Count(n) = b { *n } else { 0 }))).collect();
    list.sort_by_key(|l| l.0);
    let clean = |s: &str| s.replace(['\t', '\r', '\n'], " ");
    list.iter().map(|(_, a, n)| format!("{n}\t{}\t{}\n", clean(&a.name), clean(&a.open))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        assert_eq!(["3 unread messages", "Unread: 12", "", "45% done", "2 of 7", "0 new"].map(number), [Some(3), Some(12), None, None, None, None]);
        assert_eq!(["(3) Discord | #general", "Telegram (12)", "(99+) Chat", "Notes (draft)", "Discord", "(0) x"].map(titled), [Some(3), Some(12), Some(99), None, None, None]);
        assert!(counts_in_title(r"C:\x\app-1.0\Discord.exe") && !counts_in_title(r"C:\x\opera.exe"));
    }

    #[test]
    fn a_line_for_each_badge() {
        let app = |n: &str| App { name: n.into(), open: format!("C:\\{n}.exe"), ..Default::default() };
        let apps = [app("Mail"), app("Chat\tone"), app("Quiet")];
        let all = HashMap::from([(1, Badge::Count(3)), (0, Badge::Dot)]);
        assert_eq!(note(&apps, Some(&all)), "0\tMail\tC:\\Mail.exe\n3\tChat one\tC:\\Chat one.exe\n");
        assert_eq!((note(&apps, None).as_str(), note(&apps, Some(&HashMap::new())).as_str()), ("-\n", ""));
    }

    #[test]
    fn unread_until_it_was_in_front() {
        let app = |name: &str, id: &str, w: isize| App { name: name.into(), id: crate::apps::Ident { aumid: Some(id.into()), ..Default::default() }, windows: vec![w], ..Default::default() };
        let apps = [app("Discord", "com.discord", 11), app("Mail", "mail", 12)];
        let n = |id: u32, app: &str, aumid: &str| Note { id, app: app.into(), aumid: aumid.into(), ..Default::default() };
        let mut b = Badges::default();
        b.notes(vec![n(1, "", "com.discord")]);
        assert!(b.look(&apps, 0).is_empty());
        let now = || vec![n(1, "", "com.discord"), n(2, "", "COM.discord"), n(3, "discord", ""), n(4, "mail", "")];
        b.notes(now());
        assert_eq!(b.look(&apps, 0), HashMap::from([(0, Badge::Count(2)), (1, Badge::Count(1))]));
        assert_eq!(b.look(&apps, 11), HashMap::from([(1, Badge::Count(1))]));
        b.flash(11);
        assert_eq!(b.look(&apps, 0)[&0], Badge::Dot);
        b.notes([now(), vec![n(5, "Discord", "")]].concat());
        assert_eq!(b.look(&apps, 12), HashMap::from([(0, Badge::Count(1))]));
        assert!(b.look(&apps, 11).is_empty() && b.look(&apps, 0).is_empty());
    }
}
