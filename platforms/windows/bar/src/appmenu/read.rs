//! Reads the menu bar of another program and makes a choice in it, from outside.
//!
//! Ordinary menus of Windows can be read by anybody and take their orders as messages, so nothing
//! opens in the program. Menu bars programs draw themselves (WinForms, WPF, Qt, WinUI) are asked
//! through UI Automation, the interface screen readers use; such a menu has to open in the
//! program to be read, which happens beyond the edge of the screen. Where that fails, the program
//! gets our own menus from then on, and never a mixture.
use super::built::{Do, Row};
use crate::traymenu;
use std::{
    collections::HashSet,
    sync::{
        mpsc::{channel, Sender},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        System::Com::*,
        UI::{Accessibility::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

/// A title: its text, its place in the menu bar and whether a menu opens under it.
pub type Title = (String, usize, bool);

pub enum Ask {
    /// The window, the file of its program, and whether UI Automation may be tried.
    Titles(isize, String, bool),
    Open(isize, usize),
    /// Places on the way to the row, and its text.
    Choose(isize, Vec<usize>, String),
}
pub enum Say {
    /// Empty when there is no menu bar we can read.
    Titles(isize, Vec<Title>),
    /// `None`: this menu cannot be read after all.
    Rows(isize, usize, Option<Vec<Row>>),
}
pub type Slot = Arc<Mutex<Vec<Say>>>;

/// A program that does not answer must not hold us up for long.
const ANSWER: u32 = 150;
const DEEP: usize = 4;

/// Text and shortcut of a row: `&Open...\tCtrl+O`.
fn parts(s: &str) -> (String, String) {
    (traymenu::clean(s), s.split_once('\t').map_or(String::new(), |p| p.1.trim().into()))
}

// --- ordinary menus

struct Entry {
    text: String,
    line: bool,
    on: bool,
    off: bool,
    sub: HMENU,
}
fn entry(m: HMENU, i: usize) -> Option<Entry> {
    let mut b = [0u16; 256];
    let mut x = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_FTYPE | MIIM_STATE | MIIM_SUBMENU | MIIM_STRING, dwTypeData: PWSTR(b.as_mut_ptr()), cch: b.len() as u32, ..Default::default() };
    unsafe { GetMenuItemInfoW(m, i as u32, true, &mut x) }.ok()?;
    let text = String::from_utf16_lossy(&b[..(x.cch as usize).min(b.len())]);
    Some(Entry { text, line: x.fType.0 & MFT_SEPARATOR.0 != 0, on: x.fState.0 & MFS_CHECKED.0 != 0, off: x.fState.0 & MFS_DISABLED.0 != 0, sub: x.hSubMenu })
}
fn count(m: HMENU) -> usize {
    unsafe { GetMenuItemCount(Some(m)) }.max(0) as usize
}
fn send(h: HWND, m: u32, w: usize, l: isize) -> bool {
    unsafe { SendMessageTimeoutW(h, m, WPARAM(w), LPARAM(l), SMTO_ABORTIFHUNG, ANSWER, None) }.0 != 0
}
/// Lets the program fill the menu and grey out what cannot be used now, as before opening it.
fn ready(h: HWND, m: HMENU, place: usize) -> bool {
    send(h, WM_INITMENUPOPUP, m.0 as usize, place as isize)
}
fn done(h: HWND, m: HMENU) {
    send(h, WM_UNINITMENUPOPUP, m.0 as usize, 0);
}
fn menu_of(h: HWND) -> Option<HMENU> {
    let m = unsafe { GetMenu(h) };
    (!m.is_invalid() && unsafe { IsMenu(m) }.as_bool() && count(m) > 0).then_some(m)
}
fn titles(m: HMENU) -> Vec<Title> {
    (0..count(m).min(40)).filter_map(|i| entry(m, i).map(|e| (parts(&e.text).0, i, !e.sub.is_invalid()))).filter(|t| !t.0.is_empty()).collect()
}
/// The rows of a menu with everything below; `None` if most of them are only pictures.
fn rows(h: HWND, m: HMENU, way: &[usize], until: Instant) -> Option<Vec<Row>> {
    let (mut v, mut dumb) = (vec![], 0);
    for i in 0..count(m).min(400) {
        let Some(e) = entry(m, i) else { continue };
        if e.line {
            // Not at the top and not twice, also where something between them was left out.
            if v.last().is_some_and(|r: &Row| !r.text.is_empty()) {
                v.push(Row::line());
            }
            continue;
        }
        let (text, note) = parts(&e.text);
        if text.is_empty() {
            dumb += 1;
            continue;
        }
        let way: Vec<usize> = way.iter().copied().chain([i]).collect();
        let sub = if e.sub.is_invalid() || e.off || way.len() > DEEP || Instant::now() > until {
            vec![]
        } else {
            ready(h, e.sub, i);
            let s = rows(h, e.sub, &way, until);
            done(h, e.sub);
            s.unwrap_or_default()
        };
        // A submenu that is empty cannot be chosen.
        let off = e.off || !e.sub.is_invalid() && sub.is_empty();
        v.push(Row { note, on: e.on, off, sub, ..Row::new(&text, Do::Theirs(way)) });
    }
    if v.last().is_some_and(|r| r.text.is_empty()) {
        v.pop();
    }
    let named = v.iter().filter(|r| !r.text.is_empty()).count();
    (named > 0 && dumb <= named).then_some(v)
}
fn open(h: HWND, i: usize) -> Option<Vec<Row>> {
    let m = menu_of(h)?;
    let sub = entry(m, i)?.sub;
    if sub.is_invalid() || !send(h, WM_INITMENU, m.0 as usize, 0) {
        return None;
    }
    ready(h, sub, i);
    let mut v = rows(h, sub, &[i], Instant::now() + Duration::from_millis(500));
    done(h, sub);
    if !unsafe { IsWindowEnabled(h) }.as_bool() {
        // A dialog is open and has to be answered first.
        v.iter_mut().flatten().for_each(|r| r.off = true);
    }
    v
}
/// Sends the order of a row, if the row is still the one that was shown and can be used.
fn choose(h: HWND, way: &[usize], text: &str) -> Result<()> {
    let gone = || Error::from(E_CHANGED_STATE);
    let bar = menu_of(h).ok_or_else(gone)?;
    if !unsafe { IsWindowEnabled(h) }.as_bool() {
        return Err(gone());
    }
    let (last, on_the_way) = way.split_last().ok_or_else(gone)?;
    send(h, WM_INITMENU, bar.0 as usize, 0);
    let (mut m, mut opened) = (bar, vec![]);
    for i in on_the_way {
        m = entry(m, *i).map(|e| e.sub).filter(|s| !s.is_invalid()).ok_or_else(gone)?;
        ready(h, m, *i);
        opened.push(m);
    }
    let e = entry(m, *last);
    let id = unsafe { GetMenuItemID(m, *last as i32) };
    let mut style = MENUINFO { cbSize: size_of::<MENUINFO>() as u32, fMask: MIM_STYLE, ..Default::default() };
    let _ = unsafe { GetMenuInfo(bar, &mut style) };
    opened.into_iter().rev().for_each(|m| done(h, m));
    if !e.is_some_and(|e| !e.off && e.sub.is_invalid() && parts(&e.text).0 == text) {
        return Err(gone());
    }
    unsafe {
        if style.dwStyle.0 & MNS_NOTIFYBYPOS.0 != 0 {
            PostMessageW(Some(h), WM_MENUCOMMAND, WPARAM(*last), LPARAM(m.0 as isize))
        } else {
            PostMessageW(Some(h), WM_COMMAND, WPARAM(id as usize & 0xffff), LPARAM(0))
        }
    }
}

// --- menu bars programs draw themselves

/// Where no menu bar is looked for: contents, which can be endless, and the title bar, whose menu
/// is the one of the window.
const CONTENTS: [UIA_CONTROLTYPE_ID; 13] = [UIA_TitleBarControlTypeId, UIA_DocumentControlTypeId, UIA_EditControlTypeId, UIA_ListControlTypeId, UIA_TreeControlTypeId, UIA_DataGridControlTypeId, UIA_TableControlTypeId, UIA_TabControlTypeId, UIA_ScrollBarControlTypeId, UIA_StatusBarControlTypeId, UIA_ButtonControlTypeId, UIA_TextControlTypeId, UIA_ComboBoxControlTypeId];

struct Auto {
    a: IUIAutomation,
    all: IUIAutomationCondition,
}
impl Auto {
    fn new() -> Result<Auto> {
        unsafe {
            let a: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            if let Ok(b) = a.cast::<IUIAutomation2>() {
                let _ = b.SetConnectionTimeout(600);
                let _ = b.SetTransactionTimeout(1500);
            }
            let all = a.ControlViewCondition()?;
            Ok(Auto { a, all })
        }
    }
    fn children(&self, e: &IUIAutomationElement) -> Vec<IUIAutomationElement> {
        unsafe {
            let Ok(l) = e.FindAll(TreeScope_Children, &self.all) else { return vec![] };
            (0..l.Length().unwrap_or(0).min(80)).filter_map(|i| l.GetElement(i).ok()).collect()
        }
    }
    /// The titles in the menu bar of a window, not deep down and not for long.
    fn bar(&self, h: HWND) -> Vec<(String, IUIAutomationElement)> {
        let start = Instant::now();
        let Ok(root) = (unsafe { self.a.ElementFromHandle(h) }) else { return vec![] };
        let (mut now, mut seen) = (vec![root], 0);
        for _ in 0..6 {
            let mut next = vec![];
            for e in &now {
                for c in self.children(e) {
                    seen += 1;
                    if seen > 160 || start.elapsed() > Duration::from_millis(500) {
                        return vec![];
                    }
                    let kind = unsafe { c.CurrentControlType() }.unwrap_or_default();
                    if kind == UIA_MenuBarControlTypeId {
                        let v = self.items(&c);
                        // A single one is a menu button.
                        if v.len() > 1 {
                            return v;
                        }
                    } else if !CONTENTS.contains(&kind) {
                        next.push(c);
                    }
                }
            }
            now = next;
        }
        vec![]
    }
    /// The named menu items right below an element.
    fn items(&self, e: &IUIAutomationElement) -> Vec<(String, IUIAutomationElement)> {
        self.children(e).into_iter().filter(|c| unsafe { c.CurrentControlType() } == Ok(UIA_MenuItemControlTypeId)).filter_map(|c| Some((traymenu::clean(&unsafe { c.CurrentName() }.ok()?.to_string()), c))).filter(|c| !c.0.is_empty()).collect()
    }

    /// Opens a menu out of sight and gives its rows and what they stand for.
    fn expand(&self, h: HWND, i: usize) -> Option<Shown> {
        let pid = super::front::pid_of(h.0 as isize);
        let title = self.bar(h).into_iter().nth(i)?.1;
        let p = traymenu::expands(&title)?;
        let before = traymenu::windows_of(&[pid]);
        unsafe { p.Expand() }.ok()?;
        let start = Instant::now();
        let mut s = Shown { p, pid, windows: vec![], rows: vec![] };
        while start.elapsed() < Duration::from_millis(900) {
            for w in traymenu::windows_of(&[pid]).into_iter().filter(|w| !before.contains(w) && !s.windows.contains(w)).collect::<Vec<_>>() {
                if traymenu::like_menu(HWND(w as _)) {
                    traymenu::hide(HWND(w as _));
                    s.windows.push(w);
                }
            }
            let mut found = self.lines(&title);
            if found.is_empty() {
                // The menu is a window of its own.
                found = s.windows.iter().filter_map(|w| unsafe { self.a.ElementFromHandle(HWND(*w as _)) }.ok()).map(|e| self.below(&e)).find(|f| !f.is_empty()).unwrap_or_default();
            }
            if !found.is_empty() {
                s.rows = found;
                return Some(s);
            }
            std::thread::sleep(Duration::from_millis(8));
        }
        s.close();
        None
    }
    /// Menu items and dividing lines right below an element.
    fn lines(&self, e: &IUIAutomationElement) -> Vec<(Row, Option<IUIAutomationElement>)> {
        let mut v: Vec<(Row, Option<IUIAutomationElement>)> = vec![];
        for c in self.children(e) {
            unsafe {
                match c.CurrentControlType().unwrap_or_default() {
                    k if k == UIA_SeparatorControlTypeId => {
                        if v.last().is_some_and(|r| !r.0.text.is_empty()) {
                            v.push((Row::line(), None));
                        }
                    }
                    k if k == UIA_MenuItemControlTypeId => {
                        let (text, mut note) = parts(&c.CurrentName().unwrap_or_default().to_string());
                        if text.is_empty() {
                            continue;
                        }
                        if note.is_empty() {
                            note = c.CurrentAcceleratorKey().unwrap_or_default().to_string();
                        }
                        // What lies below comes in the program's own look, which the dots announce.
                        let more = traymenu::expands(&c).is_some();
                        let on = c.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId).and_then(|p| p.CurrentToggleState()).is_ok_and(|s| s == ToggleState_On);
                        let off = !c.CurrentIsEnabled().is_ok_and(|b| b.as_bool());
                        v.push((Row { note, on, off, ..Row::new(&if more { format!("{text} \u{2026}") } else { text }, Do::None) }, Some(c)));
                    }
                    _ => {}
                }
            }
        }
        if v.last().is_some_and(|r| r.0.text.is_empty()) {
            v.pop();
        }
        v
    }
    /// The same a few levels down, where a window holds the menu.
    fn below(&self, e: &IUIAutomationElement) -> Vec<(Row, Option<IUIAutomationElement>)> {
        let mut now = vec![e.clone()];
        for _ in 0..5 {
            for e in &now {
                let v = self.lines(e);
                if !v.is_empty() {
                    return v;
                }
            }
            now = now.iter().flat_map(|e| self.children(e)).take(30).collect();
        }
        vec![]
    }
}
/// A menu that is open in the program, but beyond the edge of the screen.
struct Shown {
    p: IUIAutomationExpandCollapsePattern,
    pid: u32,
    windows: Vec<isize>,
    rows: Vec<(Row, Option<IUIAutomationElement>)>,
}
impl Shown {
    fn there(&self) -> bool {
        self.windows.iter().any(|w| unsafe { IsWindowVisible(HWND(*w as _)) }.as_bool())
    }
    /// False if it does not go.
    fn close(&self) -> bool {
        let _ = unsafe { self.p.Collapse() };
        let start = Instant::now();
        let mut asked = false;
        while self.there() {
            if start.elapsed() > Duration::from_millis(500) {
                return false;
            }
            // Only while the keyboard is the program's, or something else would get the key.
            if !asked && start.elapsed() > Duration::from_millis(180) && super::front::pid_of(unsafe { GetForegroundWindow() }.0 as isize) == self.pid {
                asked = true;
                crate::tray::keys(&[VK_ESCAPE]);
            }
            std::thread::sleep(Duration::from_millis(6));
        }
        true
    }
}

struct Reader {
    auto: Option<Auto>,
    /// Programs whose menus could not be read, or that have no menu bar: file and class of the window.
    dull: HashSet<(String, String)>,
    /// The program asked last, and whether it draws its menu bar itself.
    now: (isize, String, bool),
}
impl Reader {
    fn key(&self, h: isize, exe: &str) -> (String, String) {
        (exe.to_string(), crate::class(HWND(h as _)))
    }
    fn titles(&mut self, h: isize, exe: String, automation: bool) -> Vec<Title> {
        self.now = (h, exe.clone(), false);
        let file = exe.rsplit('\\').next().unwrap_or("").to_string();
        let key = self.key(h, &exe);
        if self.dull.contains(&key) {
            return vec![];
        }
        let v = menu_of(HWND(h as _)).map_or(vec![], titles);
        if !v.is_empty() {
            crate::log(&format!("menu of {file}: {} titles", v.len()));
            return v;
        }
        if automation {
            if self.auto.is_none() {
                self.auto = Auto::new().map_err(|e| crate::log(&format!("menu: no automation, {e}"))).ok();
            }
            let v: Vec<Title> = self.auto.as_ref().map_or(vec![], |a| a.bar(HWND(h as _))).into_iter().enumerate().map(|(i, (s, _))| (s, i, true)).collect();
            crate::log(&format!("menu of {file}: {} titles through automation, class {}", v.len(), key.1));
            if !v.is_empty() {
                self.now.2 = true;
                return v;
            }
        }
        // Looked for once is enough.
        self.dull.insert(key);
        vec![]
    }
    fn open(&mut self, h: isize, i: usize) -> Option<Vec<Row>> {
        let v = if self.now.0 == h && self.now.2 {
            self.auto.as_ref()?.expand(HWND(h as _), i).and_then(|s| {
                let v = s.rows.iter().enumerate().map(|(n, (r, _))| Row { act: Do::Theirs(vec![i, n]), ..r.clone() }).collect();
                s.close().then_some(v)
            })
        } else {
            open(HWND(h as _), i)
        };
        if v.is_none() && self.now.0 == h {
            let key = self.key(h, &self.now.1);
            crate::log(&format!("menu {i} of {}: cannot be read, class {}", key.0.rsplit('\\').next().unwrap_or(""), key.1));
            self.dull.insert(key);
        }
        v
    }
    fn choose(&mut self, h: isize, way: &[usize], text: &str) -> Result<()> {
        if !(self.now.0 == h && self.now.2) {
            return choose(HWND(h as _), way, text);
        }
        let gone = || Error::from(E_CHANGED_STATE);
        let (a, [i, n]) = (self.auto.as_ref().ok_or_else(gone)?, way) else { return Err(gone()) };
        let s = a.expand(HWND(h as _), *i).ok_or_else(gone)?;
        let Some((_, Some(e))) = s.rows.get(*n).filter(|r| r.0.text == text && !r.0.off) else {
            s.close();
            return Err(gone());
        };
        match traymenu::expands(e) {
            // Goes on in the program, where its title is.
            Some(p) => {
                let at = a.bar(HWND(h as _)).get(*i).and_then(|t| unsafe { t.1.CurrentBoundingRectangle() }.ok());
                if let (Some(r), Some(w)) = (at, s.windows.first()) {
                    let _ = unsafe { SetWindowPos(HWND(*w as _), None, r.left, r.bottom, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
                }
                unsafe { p.Expand() }
            }
            None => {
                let r = traymenu::act(e);
                // It closes by itself when something was chosen; one that stayed is sent away.
                std::thread::sleep(Duration::from_millis(60));
                if s.there() {
                    s.close();
                }
                r
            }
        }
    }
}

pub fn start(owner: HWND, msg: u32, slot: Slot) -> Sender<Ask> {
    let (tx, rx) = channel::<Ask>();
    let owner = owner.0 as isize;
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut r = Reader { auto: None, dull: Default::default(), now: (0, String::new(), false) };
        while let Ok(mut a) = rx.recv() {
            // Only the latest question counts, but every choice.
            while !matches!(a, Ask::Choose(..)) {
                match rx.try_recv() {
                    Ok(b) => a = b,
                    _ => break,
                }
            }
            let say = match a {
                Ask::Titles(h, exe, auto) => Say::Titles(h, r.titles(h, exe, auto)),
                Ask::Open(h, i) => Say::Rows(h, i, r.open(h, i)),
                Ask::Choose(h, way, text) => {
                    if let Err(e) = r.choose(h, &way, &text) {
                        crate::log(&format!("menu, a choice: {e}"));
                    }
                    continue;
                }
            };
            slot.lock().unwrap().push(say);
            let _ = unsafe { PostMessageW(Some(HWND(owner as _)), msg, WPARAM(0), LPARAM(0)) };
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static GOT: AtomicUsize = AtomicUsize::new(0);
    static OPENED: AtomicUsize = AtomicUsize::new(0);

    /// A program with a menu bar, in our own process: Wine shares no menus between two.
    extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        unsafe {
            match m {
                WM_INITMENUPOPUP => {
                    OPENED.fetch_add(1, Ordering::SeqCst);
                    // Filled only when it opens, as many programs do.
                    let s = HMENU(w.0 as _);
                    if GetMenuItemID(s, 0) == 90 && count(s) == 1 {
                        let _ = AppendMenuW(s, MF_STRING, 91, w!("letter.txt"));
                    }
                }
                WM_UNINITMENUPOPUP => _ = OPENED.fetch_sub(1, Ordering::SeqCst),
                WM_COMMAND => GOT.store(w.0, Ordering::SeqCst),
                WM_MENUCOMMAND => GOT.store(1000 + w.0, Ordering::SeqCst),
                _ => {}
            }
            DefWindowProcW(h, m, w, l)
        }
    }
    fn turn() {
        let mut m = MSG::default();
        while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe { DispatchMessageW(&m) };
        }
    }

    #[test]
    fn reads_and_chooses() {
        assert_eq!(parts("&Open...\tCtrl+O"), ("Open...".into(), "Ctrl+O".into()));
        unsafe {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: w!("MenuTest"), ..Default::default() });
            let (bar, file, recent) = (CreateMenu().unwrap(), CreatePopupMenu().unwrap(), CreatePopupMenu().unwrap());
            AppendMenuW(recent, MF_STRING | MF_GRAYED, 90, w!("Recent")).unwrap();
            AppendMenuW(file, MF_SEPARATOR, 0, None).unwrap();
            AppendMenuW(file, MF_STRING, 11, w!("&New\tCtrl+N")).unwrap();
            AppendMenuW(file, MF_SEPARATOR, 0, None).unwrap();
            AppendMenuW(file, MF_OWNERDRAW, 12, None).unwrap();
            AppendMenuW(file, MF_SEPARATOR, 0, None).unwrap();
            AppendMenuW(file, MF_STRING | MF_GRAYED | MF_CHECKED, 13, w!("Save")).unwrap();
            AppendMenuW(file, MF_POPUP, recent.0 as usize, w!("&Recent files")).unwrap();
            AppendMenuW(file, MF_SEPARATOR, 0, None).unwrap();
            AppendMenuW(bar, MF_POPUP, file.0 as usize, w!("&File")).unwrap();
            AppendMenuW(bar, MF_STRING, 20, w!("Help!")).unwrap();
            let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("MenuTest"), w!("menu"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 0, 0, 300, 200, None, Some(bar), None, None).unwrap();
            assert_eq!(titles(menu_of(h).unwrap()), [("File".into(), 0, true), ("Help!".into(), 1, false)]);
            let v = open(h, 0).unwrap();
            // The nameless one is left out, and one line of the two around it.
            assert_eq!(v.iter().map(|r| (r.text.as_str(), r.note.as_str(), r.on, r.off)).collect::<Vec<_>>(), [("New", "Ctrl+N", false, false), ("", "", false, false), ("Save", "", true, true), ("Recent files", "", false, false)]);
            assert_eq!(v[0].act, Do::Theirs(vec![0, 1]));
            assert_eq!(v[3].sub[1], Row::new("letter.txt", Do::Theirs(vec![0, 6, 1])));
            assert_eq!(OPENED.load(Ordering::SeqCst), 0, "every menu closed again");

            let got = |way: &[usize], text: &str| {
                GOT.store(0, Ordering::SeqCst);
                let r = choose(h, way, text).is_ok();
                turn();
                (r, GOT.load(Ordering::SeqCst))
            };
            assert_eq!(got(&[0, 1], "New"), (true, 11));
            assert_eq!(got(&[0, 6, 1], "letter.txt"), (true, 91));
            assert_eq!(got(&[1], "Help!"), (true, 20));
            assert_eq!(got(&[0, 5], "Save"), (false, 0), "greyed out");
            assert_eq!(got(&[0, 1], "Open"), (false, 0), "another row there now");
            let i = MENUINFO { cbSize: size_of::<MENUINFO>() as u32, fMask: MIM_STYLE, dwStyle: MNS_NOTIFYBYPOS, ..Default::default() };
            SetMenuInfo(bar, &i).unwrap();
            assert_eq!(got(&[0, 1], "New"), (true, 1001));
            // Behind a dialog nothing can be chosen.
            let _ = EnableWindow(h, false);
            assert_eq!(got(&[0, 1], "New"), (false, 0));
            assert!(open(h, 0).unwrap().iter().all(|r| r.off));
            let _ = DestroyWindow(h);
        }
    }
}
