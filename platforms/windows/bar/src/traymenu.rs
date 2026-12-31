//! Menus of other programs' tray icons, shown in our own glass.
//!
//! A program answers a right click with a menu of its own. It is read from outside, closed again
//! at once and shown by us. A choice opens it once more, out of sight, and makes the same choice
//! there: with the keyboard in ordinary Windows menus, through UI Automation, the interface
//! screen readers use, in home-made ones. Nothing is loaded into the program.
//!
//! Some menus stay closed to us: Windows lets nobody look into a program that runs with
//! administrator rights, and a few are only a picture. For those the bar shows a short menu of
//! its own, which opens the program or its original menu.
use crate::{pop::Item, tray};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{
        mpsc::{channel, Receiver, Sender},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Security::*,
        System::{Com::*, Diagnostics::ToolHelp::*, Threading::*},
        UI::{Accessibility::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

pub enum Cmd {
    /// Right click on an icon.
    Open(tray::Icon),
    /// A left click, already made. Should a menu come of it, ours takes its place too; anything
    /// else it opens is none of our business.
    Clicked(tray::Icon, Look),
    /// The icon, whether a left click brings the menu, the menu as shown, and the places of the chosen item and of the submenus it
    /// lies in, outermost first.
    Choose(tray::Icon, bool, Vec<Item>, Vec<usize>),
}
/// The icon, whether it was a left click, and the menu; none when it cannot be read and a short one has to do.
pub type Slot = Arc<Mutex<Option<(tray::Icon, bool, Option<Vec<Item>>)>>>;

/// Windows of a program and where they are, as they were before a click.
pub struct Look(Vec<(isize, RECT)>);
impl Look {
    fn at(pid: u32) -> Look {
        Look(windows_of(&family(pid)).into_iter().map(|w| (w, place(w))).collect())
    }
    /// Some keep their menu open beyond the edge of the screen and only bring it in.
    fn knows(&self, w: isize) -> bool {
        self.0.iter().any(|(b, r)| *b == w && (r.left > -10000 || *r == place(w)))
    }
    fn had(&self) -> Vec<isize> {
        self.0.iter().map(|w| w.0).collect()
    }
}
fn place(h: isize) -> RECT {
    let mut r = RECT::default();
    let _ = unsafe { GetWindowRect(HWND(h as _), &mut r) };
    r
}
fn owner(icon: &tray::Icon) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(HWND(icon.hwnd as _), Some(&mut pid)) };
    pid
}
/// A left click. It is made at once, whatever else is being waited for.
pub fn click(icon: tray::Icon, tx: &Sender<Cmd>) {
    if crate::steam::ready(&icon) {
        // Either button brings Steam's own menu, so it does not hear of the click at all.
        let _ = tx.send(Cmd::Open(icon));
        return;
    }
    let look = Look::at(owner(&icon));
    tray::click(&icon, false, false);
    let _ = tx.send(Cmd::Clicked(icon, look));
}

fn same(a: &tray::Icon, b: &tray::Icon) -> bool {
    (a.hwnd, a.uid) == (b.hwnd, b.uid)
}

/// A program may take a second to answer, and nobody waits for the answer to a click before
/// last. So only the latest click counts, and whatever an earlier one still brings up is closed.
struct Queue {
    rx: Receiver<Cmd>,
    list: VecDeque<Cmd>,
    /// Programs that were clicked and given up on: their windows at that time, and until when
    /// a menu of theirs is unwanted.
    late: Vec<(u32, Vec<isize>, Instant)>,
    /// A menu that stayed as the program made it.
    left: Option<Open>,
    /// A menu that was read but would not close. It waits out of sight for the choice.
    kept: Option<(tray::Icon, bool, Vec<Item>, Open)>,
    /// How often the menu of a program could not be read. After the second time nobody waits
    /// for it any more.
    failed: HashMap<String, u8>,
    /// Programs whose left click brings a home-made menu, so the next one need not be seen.
    lefts: HashSet<String>,
}
/// How long a program may take.
const PATIENCE: Duration = Duration::from_millis(2500);

impl Queue {
    /// A click replaces one not yet looked at. A choice was made in a menu on screen and always counts.
    fn add(list: &mut VecDeque<Cmd>, c: Cmd) {
        if let Cmd::Choose(..) = c {
            list.retain(|c| matches!(c, Cmd::Choose(..)));
        } else if let Some(Cmd::Open(_) | Cmd::Clicked(..)) = list.back() {
            list.pop_back();
        }
        list.push_back(c);
    }
    fn fetch(&mut self) {
        while let Ok(c) = self.rx.try_recv() {
            Self::add(&mut self.list, c);
        }
    }
    /// Whether another icon was clicked meanwhile. More clicks on the same one ask for the menu
    /// that is on its way already.
    fn overtaken(&mut self, icon: &tray::Icon) -> bool {
        self.fetch();
        if matches!(self.list.back(), Some(Cmd::Open(i) | Cmd::Clicked(i, _)) if same(i, icon)) {
            self.list.pop_back();
        }
        !self.list.is_empty()
    }
    fn next(&mut self) -> Option<Cmd> {
        loop {
            self.fetch();
            if let Some(c) = self.list.pop_front() {
                return Some(c);
            }
            if self.late.is_empty() {
                let c = self.rx.recv().ok()?;
                self.list.push_back(c);
            } else {
                self.sweep();
                std::thread::sleep(Duration::from_millis(8));
            }
        }
    }
    /// Closes ordinary menus that came too late.
    fn sweep(&mut self) {
        let now = Instant::now();
        self.late.retain(|(pid, before, until)| {
            let menu = windows_of(&[*pid]).into_iter().filter(|w| !before.contains(w)).map(|w| HWND(w as _)).find(|h| native(*h));
            if let Some(h) = menu {
                dismiss(h);
            }
            menu.is_none() && now < *until
        });
    }
}
/// Closes an ordinary menu without a trace.
fn dismiss(h: HWND) -> bool {
    hide(h).is_some_and(|at| cancel(&Open { h, pid: 0, at, kind: Kind::Native }))
}

/// Asks a menu window for its menu; stable since Windows 95 and used by screen readers.
const MN_GETHMENU: u32 = 0x1E1;
/// Most rows our panel has room for.
const MOST: usize = 15;

enum Kind {
    Native,
    Automation(Vec<IUIAutomationElement>),
}
struct Open {
    h: HWND,
    pid: u32,
    /// Where the program had put it.
    at: RECT,
    kind: Kind,
}

/// The program of an icon and those it has started from its own folder: some leave their menus to
/// another process, such as a browser they carry with them. Games of a launcher are not among them.
fn family(pid: u32) -> Vec<u32> {
    let mut list = vec![pid];
    let folder = |pid| file_of(pid).rsplit_once('\\').map(|f| f.0.to_string());
    let Some(home) = folder(pid).filter(|f| !f.contains(r"\windows")) else { return list };
    let mut all: Vec<(u32, u32)> = vec![];
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return list };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(s, &mut e).is_ok();
        while more {
            all.push((e.th32ProcessID, e.th32ParentProcessID));
            more = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
    }
    let mut n = 0;
    while n < list.len() {
        let parent = list[n];
        for (p, _) in all.iter().filter(|a| a.1 == parent) {
            if !list.contains(p) && folder(*p).is_some_and(|f| f.starts_with(&home) && !f.contains(r"\steamapps\common")) {
                list.push(*p);
            }
        }
        n += 1;
    }
    list
}

pub(crate) fn windows_of(pids: &[u32]) -> Vec<isize> {
    extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let v = unsafe { &mut *(l.0 as *mut (&[u32], Vec<isize>)) };
        let mut p = 0;
        unsafe { GetWindowThreadProcessId(h, Some(&mut p)) };
        if v.0.contains(&p) && unsafe { IsWindowVisible(h) }.as_bool() {
            v.1.push(h.0 as isize);
        }
        true.into()
    }
    let mut v = (pids, vec![]);
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut v as *mut _ as isize)) };
    v.1
}

/// Without the underline mark and the shortcut behind the tab.
pub(crate) fn clean(s: &str) -> String {
    let s = s.split('\t').next().unwrap_or("");
    let mut out = String::new();
    let mut c = s.chars();
    while let Some(x) = c.next() {
        if x == '&' {
            out.extend(c.next());
        } else {
            out.push(x);
        }
    }
    out.trim().into()
}

/// The items of a menu; `None` when one of them has no text we could show.
fn read(m: HMENU, deep: usize) -> Option<Vec<Item>> {
    unsafe {
        let n = GetMenuItemCount(Some(m));
        if n <= 0 || deep > 3 {
            return None;
        }
        let mut v = vec![];
        for i in 0..n as u32 {
            let mut b = [0u16; 256];
            let mut x = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_FTYPE | MIIM_STATE | MIIM_SUBMENU | MIIM_STRING, dwTypeData: PWSTR(b.as_mut_ptr()), cch: b.len() as u32, ..Default::default() };
            GetMenuItemInfoW(m, i, true, &mut x).ok()?;
            if x.fType.0 & MFT_SEPARATOR.0 != 0 {
                v.push(Item::default());
                continue;
            }
            let text = clean(&String::from_utf16_lossy(&b[..(x.cch as usize).min(b.len())]));
            if text.is_empty() {
                // A heading that is only a picture is a gap to us; anything to choose needs a name.
                if x.fState.0 & MFS_DISABLED.0 == 0 {
                    return None;
                }
                v.push(Item::default());
                continue;
            }
            let sub = if x.hSubMenu.is_invalid() { vec![] } else { read(x.hSubMenu, deep + 1)? };
            v.push(Item { id: i, text, on: x.fState.0 & MFS_CHECKED.0 != 0, off: x.fState.0 & MFS_DISABLED.0 != 0, sub, ..Default::default() });
        }
        Some(v)
    }
}
pub(crate) fn handle(h: HWND) -> Option<HMENU> {
    let mut r = 0;
    unsafe { SendMessageTimeoutW(h, MN_GETHMENU, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 200, Some(&mut r)) };
    (r != 0).then_some(HMENU(r as _))
}

/// Menus open with a corner or an edge at the pointer, other windows seldom do.
fn at_pointer(h: HWND) -> bool {
    let (mut p, r) = (POINT::default(), place(h.0 as _));
    let _ = unsafe { GetCursorPos(&mut p) };
    let near = |a: i32, b: i32| (a - b).abs() <= 48;
    let within = |a: i32, from: i32, to: i32| a >= from - 48 && a <= to + 48;
    (near(p.y, r.top) || near(p.y, r.bottom)) && within(p.x, r.left, r.right) || (near(p.x, r.left) || near(p.x, r.right)) && within(p.y, r.top, r.bottom)
}
/// Rows below each other that fill the menu; loose buttons of a small window are something else.
fn stacked(rows: &[RECT], menu: &RECT) -> bool {
    let wide = (menu.right - menu.left) / 2;
    rows.len() >= 2 && rows.iter().all(|r| r.right - r.left >= wide) && rows.windows(2).all(|w| w[1].top >= w[0].bottom - 2 && (w[1].left - w[0].left).abs() < 40)
}

/// Reads a home-made menu. Many are lists or buttons that only look like a menu; `strict` takes those only at the pointer.
fn automation(h: HWND, strict: bool) -> Option<(Vec<Item>, Vec<IUIAutomationElement>)> {
    // Wine has no accessibility interface to read.
    #[cfg(test)]
    if crate::class(h) == "StubbornMenu" {
        return Some((vec![Item::new(0, "One", false), Item::new(1, "Two", false)], vec![]));
    }
    unsafe {
        let a: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let root = a.ElementFromHandle(h).ok()?;
        let all = root.FindAll(TreeScope_Descendants, &a.ControlViewCondition().ok()?).ok()?;
        let all: Vec<IUIAutomationElement> = (0..all.Length().ok()?.min(160)).filter_map(|i| all.GetElement(i).ok()).collect();
        let kind = |e: &IUIAutomationElement| e.CurrentControlType().unwrap_or_default();
        let proper = all.iter().filter(|e| kind(e) == UIA_MenuItemControlTypeId).count() >= 2;
        if strict && !proper && (!at_pointer(h) || all.iter().any(|e| [UIA_SliderControlTypeId, UIA_EditControlTypeId, UIA_TabControlTypeId, UIA_ProgressBarControlTypeId].contains(&kind(e)))) {
            return None;
        }
        let (mut items, mut parts, mut places) = (vec![], vec![], vec![]);
        for e in all {
            let k = kind(&e);
            if k == UIA_SeparatorControlTypeId {
                items.push(Item::default());
                parts.push(e);
                continue;
            }
            let fits = if proper { k == UIA_MenuItemControlTypeId } else { [UIA_ButtonControlTypeId, UIA_ListItemControlTypeId, UIA_CheckBoxControlTypeId, UIA_HyperlinkControlTypeId, UIA_CustomControlTypeId, UIA_DataItemControlTypeId].contains(&k) && acts(&e) };
            if !fits {
                continue;
            }
            let text = clean(&e.CurrentName().unwrap_or_default().to_string());
            let r = e.CurrentBoundingRectangle().unwrap_or_default();
            // A button inside a line that is already there.
            if !proper && places.last().is_some_and(|p: &RECT| r.top >= p.top && r.bottom <= p.bottom) {
                continue;
            }
            if text.is_empty() {
                return None;
            }
            // Its submenu comes in the program's own look, which the dots announce.
            let sub = expands(&e).is_some();
            let on = e.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId).and_then(|p| p.CurrentToggleState()).is_ok_and(|s| s == ToggleState_On);
            items.push(Item { id: items.len() as u32, text: if sub { format!("{text} \u{2026}") } else { text }, on, off: !e.CurrentIsEnabled().ok()?.as_bool(), ..Default::default() });
            parts.push(e);
            places.push(r);
        }
        let mut at = RECT::default();
        let _ = GetWindowRect(h, &mut at);
        (places.len() >= 2 && (proper || stacked(&places, &at))).then_some((items, parts))
    }
}
pub(crate) fn expands(e: &IUIAutomationElement) -> Option<IUIAutomationExpandCollapsePattern> {
    unsafe {
        let p = e.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId).ok()?;
        (p.CurrentExpandCollapseState().ok()? != ExpandCollapseState_LeafNode).then_some(p)
    }
}
/// Whether the element does something when it is chosen.
fn acts(e: &IUIAutomationElement) -> bool {
    unsafe {
        e.GetCurrentPattern(UIA_InvokePatternId).is_ok()
            || e.GetCurrentPattern(UIA_TogglePatternId).is_ok()
            || e.GetCurrentPattern(UIA_SelectionItemPatternId).is_ok()
            || e.GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(UIA_LegacyIAccessiblePatternId).and_then(|p| p.CurrentDefaultAction()).is_ok_and(|s| !s.is_empty())
    }
}
pub(crate) fn act(e: &IUIAutomationElement) -> Result<()> {
    unsafe {
        if let Ok(p) = e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
            return p.Invoke();
        }
        if let Ok(p) = e.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) {
            return p.Toggle();
        }
        if let Ok(p) = e.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId) {
            return p.Select();
        }
        e.GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(UIA_LegacyIAccessiblePatternId)?.DoDefaultAction()
    }
}

/// Out of sight; gives the place it had.
pub(crate) fn hide(h: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    unsafe {
        GetWindowRect(h, &mut r).ok()?;
        SetWindowPos(h, None, -32000, -32000, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE).ok()?;
    }
    Some(r)
}
/// Leaves the program's own menu to the user after all.
fn show(o: &Open) {
    let _ = unsafe { SetWindowPos(o.h, None, o.at.left, o.at.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
}
/// Small and without a title bar, so not one of the program's real windows.
pub(crate) fn like_menu(h: HWND) -> bool {
    let mut r = RECT::default();
    unsafe { GetWindowRect(h, &mut r).is_ok() && GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION.0 != WS_CAPTION.0 && (24..900).contains(&(r.right - r.left)) && (24..1300).contains(&(r.bottom - r.top)) }
}
pub(crate) fn native(h: HWND) -> bool {
    crate::class(h) == "#32768"
}

/// How far we may go with a program.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Reach {
    /// The anticheat's icon is left alone completely.
    Never,
    /// It has administrator rights and we have none, so Windows keeps us out.
    Above,
    /// A game: only the ordinary question for its menu, no accessibility interface.
    Game,
    Free,
}

/// Name of a program's file, also of those that may not be opened.
pub fn name_of(pid: u32) -> String {
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return String::new() };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(s, &mut e).is_ok();
        while more && e.th32ProcessID != pid {
            more = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
        let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
        if more { String::from_utf16_lossy(&e.szExeFile[..n]).to_lowercase() } else { String::new() }
    }
}
/// Path of a program's file in small letters, only its name where Windows does not tell more.
pub fn file_of(pid: u32) -> String {
    let Ok(p) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else { return name_of(pid) };
    let path = path_of(p);
    let _ = unsafe { CloseHandle(p) };
    if path.is_empty() { name_of(pid) } else { path }
}
fn path_of(p: HANDLE) -> String {
    let (mut b, mut n) = ([0u16; 1024], 1024);
    let r = unsafe { QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n) };
    if r.is_ok() { String::from_utf16_lossy(&b[..n as usize]).to_lowercase() } else { String::new() }
}
/// Integrity level; programs of an administrator have a higher one than ours.
fn level(p: HANDLE) -> Option<u32> {
    unsafe {
        let mut t = HANDLE::default();
        OpenProcessToken(p, TOKEN_QUERY, &mut t).ok()?;
        let mut b = [0u64; 16];
        let mut n = 0;
        let r = GetTokenInformation(t, TokenIntegrityLevel, Some(b.as_mut_ptr() as _), size_of_val(&b) as u32, &mut n);
        let _ = CloseHandle(t);
        r.ok()?;
        let sid = (*(b.as_ptr() as *const TOKEN_MANDATORY_LABEL)).Label.Sid;
        Some(*GetSidSubAuthority(sid, *GetSidSubAuthorityCount(sid) as u32 - 1))
    }
}
fn sort(name: &str, path: &str, above: bool) -> Reach {
    if crate::peek::hands_off(path) || ["vgtray", "vgc", "riot"].iter().any(|s| name.starts_with(s)) {
        Reach::Never
    } else if above {
        Reach::Above
    } else if name.starts_with("wallpaper") {
        // Lives among Steam's games without being one.
        Reach::Free
    } else if name.starts_with("overwatch") || path.contains(r"\steamapps\common\") {
        Reach::Game
    } else {
        Reach::Free
    }
}
pub(crate) fn reach(pid: u32, name: &str) -> Reach {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return sort(name, "", true) };
        let (path, level_) = (path_of(p), level(p));
        let _ = CloseHandle(p);
        // Its token is closed to us as well when it stands above.
        let above = level(GetCurrentProcess()).is_some_and(|us| level_.is_none_or(|l| l > us));
        sort(name, &path, above)
    }
}

enum Answer {
    Menu(Vec<Item>, Open),
    /// It cannot be read.
    Closed,
    /// No longer wanted, or the program showed no menu.
    Nothing,
}

/// How a menu is asked for.
enum Ask {
    /// By a click of ours; `dear` ones are waited for whatever else is clicked.
    Click { left: bool, dear: bool },
    /// The user's left click, which may just as well open something else.
    Clicked(Look),
}

fn open_of(w: isize, at: RECT, kind: Kind) -> Open {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(HWND(w as _), Some(&mut pid)) };
    Open { h: HWND(w as _), pid, at, kind }
}

/// Clicks if need be and waits for the menu.
fn open(icon: &tray::Icon, q: &mut Queue, ask: Ask) -> Answer {
    let pid = owner(icon);
    let (left, dear, guest) = match ask {
        Ask::Click { left, dear } => (left, dear, false),
        Ask::Clicked(_) => (true, false, true),
    };
    let name = name_of(pid);
    let reach = reach(pid, &name);
    let kin = if matches!(reach, Reach::Never | Reach::Above) { vec![pid] } else { family(pid) };
    if let Some((i, l, _, o)) = q.kept.take().filter(|k| unsafe { IsWindowVisible(k.3.h) }.as_bool()) {
        // Still there: nothing to click, only to look at again.
        if same(&i, icon) && l == left {
            if let Some((items, parts)) = automation(o.h, false).filter(|a| a.0.len() <= MOST) {
                return Answer::Menu(items, Open { kind: Kind::Automation(parts), ..o });
            }
        }
        cancel(&o);
    }
    if let Some(o) = q.left.take().filter(|o| !(guest && kin.contains(&o.pid)) && unsafe { IsWindowVisible(o.h) }.as_bool()) {
        cancel(&o);
    }
    match reach {
        Reach::Never | Reach::Above if guest => return Answer::Nothing,
        Reach::Never => {
            tray::click(icon, !left, false);
            return Answer::Nothing;
        }
        // Its own menu could neither be hidden nor closed again, so it is not opened at all.
        Reach::Above => {
            crate::log(&format!("tray menu of {name}: it runs as administrator"));
            return Answer::Closed;
        }
        _ if !dear && !guest && q.failed.get(&name).is_some_and(|n| *n > 1) => return Answer::Closed,
        _ => {}
    }
    // Clicked again before its last menu came: that one would be taken for the new one.
    q.late.retain(|l| l.0 != pid);
    let before = match ask {
        Ask::Clicked(look) => look,
        _ => {
            for w in windows_of(&kin) {
                if native(HWND(w as _)) {
                    dismiss(HWND(w as _));
                }
            }
            let look = Look::at(pid);
            tray::click(icon, !left, false);
            look
        }
    };
    // Some wait for a second click before they answer the first.
    let patience = if guest { Duration::from_millis(2000) } else { PATIENCE };
    // What a left click opens stays in sight until it has proved to be a menu.
    let out = |w: isize, q: &Queue| if guest && !q.lefts.contains(&name) { place(w) } else { hide(HWND(w as _)).unwrap_or_default() };
    let start = Instant::now();
    // Window, when it was first seen and where it was then.
    let mut tried: Vec<(isize, Instant, RECT)> = vec![];
    let mut lost: Option<Open> = None;
    while start.elapsed() < patience && lost.is_none() {
        q.sweep();
        if q.overtaken(icon) && !dear {
            // Another icon was clicked, so nobody wants these any more. What may still be a window
            // of another kind was left in sight anyway.
            tried.iter().filter(|t| !native(HWND(t.0 as _)) && place(t.0).left < -10000).for_each(|t| _ = cancel(&open_of(t.0, t.2, Kind::Automation(vec![]))));
            q.late.push((pid, before.had(), Instant::now() + PATIENCE));
            return Answer::Nothing;
        }
        for w in windows_of(&kin).into_iter().filter(|w| !before.knows(*w)) {
            let h = HWND(w as _);
            let ours = native(h);
            let known = tried.iter().find(|t| t.0 == w).map(|t| (t.1, t.2));
            if known.is_none() && !ours && (!like_menu(h) || reach == Reach::Game) {
                continue;
            }
            // Either kind may need a moment until it is filled; until then nobody has to see it.
            let (first, at) = match known {
                Some(k) => k,
                None => {
                    let at = if ours { place(w) } else { out(w, q) };
                    tried.push((w, Instant::now(), at));
                    (Instant::now(), at)
                }
            };
            if ours {
                if let Some(items) = handle(h).and_then(|m| read(m, 0)).filter(|i| i.len() <= MOST) {
                    let Some(at) = hide(h) else { return Answer::Nothing };
                    return Answer::Menu(items, open_of(w, at, Kind::Native));
                }
                if first.elapsed() > Duration::from_millis(120) {
                    // Painted by the program; its names may still be there for screen readers.
                    if let Some((items, parts)) = (reach == Reach::Free).then(|| automation(h, false)).flatten().filter(|a| a.0.len() <= MOST) {
                        let Some(at) = hide(h) else { return Answer::Nothing };
                        return Answer::Menu(items, open_of(w, at, Kind::Automation(parts)));
                    }
                    lost = Some(open_of(w, at, Kind::Native));
                }
            } else {
                if let Some((items, parts)) = automation(h, guest).filter(|a| a.0.len() <= MOST) {
                    if guest && q.lefts.insert(name.clone()) {
                        hide(h);
                    }
                    return Answer::Menu(items, open_of(w, at, Kind::Automation(parts)));
                }
                // Browsers build their interface for screen readers only when somebody asks.
                if first.elapsed() > Duration::from_millis(if guest { 500 } else { 1100 }) {
                    lost = Some(open_of(w, at, Kind::Automation(vec![])));
                }
            }
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    if guest {
        if let Some(o) = &lost {
            crate::log(&format!("tray click on {name}: a window of class {} stays as it is, {:?}", crate::class(o.h), o.at));
        }
        // Not a menu we can show, so it stays what the program made of it.
        if let Some(o) = lost.filter(|o| place(o.h.0 as _).left < -10000) {
            show(&o);
            q.lefts.remove(&name);
        }
        return Answer::Nothing;
    }
    let Some(o) = lost else {
        crate::log(&format!("tray menu of {name}: none came, new windows: {}", windows_of(&kin).iter().filter(|w| !before.had().contains(w)).map(|w| format!("{} {:?}", crate::class(HWND(*w as _)), place(*w))).collect::<Vec<_>>().join(", ")));
        // As the program made it, such as a small window of its own.
        return if q.failed.contains_key(&name) { Answer::Closed } else { Answer::Nothing };
    };
    crate::log(&format!("tray menu of {name}: cannot be read, class {}", crate::class(o.h)));
    *q.failed.entry(name).or_default() += 1;
    if dear {
        show(&o);
        q.left = Some(o);
        return Answer::Nothing;
    }
    if !cancel(&o) {
        show(&o);
        q.left = Some(o);
        return Answer::Nothing;
    }
    Answer::Closed
}

pub(crate) fn press(h: HWND, k: VIRTUAL_KEY) -> Result<()> {
    unsafe { PostMessageW(Some(h), WM_KEYDOWN, WPARAM(k.0 as usize), LPARAM(1)) }
}

/// Walks to the item by keyboard and looks after every step where the mark is, because the
/// pointer may have marked one already. Nothing is chosen unless the mark is on the right item.
fn walk(h: HWND, items: &[Item], path: &[usize]) -> Result<()> {
    let marked = |m: HMENU| (0..unsafe { GetMenuItemCount(Some(m)) }).find(|i| unsafe { GetMenuState(m, *i as u32, MF_BYPOSITION) } & MF_HILITE.0 != 0);
    let (mut m, mut list) = (handle(h).ok_or(Error::from(E_FAIL))?, items);
    for i in path {
        let item = list.get(*i).ok_or(Error::from(E_INVALIDARG))?;
        for _ in 0..list.len() + 2 {
            let was = marked(m);
            if was == Some(*i as i32) {
                break;
            }
            press(h, VK_DOWN)?;
            let start = Instant::now();
            while marked(m) == was && start.elapsed() < Duration::from_millis(150) {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        if marked(m) != Some(*i as i32) {
            return Err(E_FAIL.into());
        }
        if !item.sub.is_empty() {
            press(h, VK_RIGHT)?;
            (m, list) = (unsafe { GetSubMenu(m, *i as i32) }, &item.sub);
            // Its first item is marked once it is open.
            let start = Instant::now();
            while marked(m).is_none() && start.elapsed() < Duration::from_millis(400) {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }
    press(h, VK_RETURN)
}

fn choose(o: &Open, items: &[Item], path: &[usize]) -> Result<()> {
    match &o.kind {
        Kind::Automation(parts) => unsafe {
            let e = path.last().and_then(|i| parts.get(*i)).ok_or(Error::from(E_INVALIDARG))?;
            match expands(e) {
                Some(p) => {
                    show(o);
                    p.Expand()
                }
                None => act(e),
            }
        },
        // The keys go to the menu itself, so nothing else can get them.
        Kind::Native => walk(o.h, items, path),
    }
}

/// Closes a menu; false if it did not obey.
fn cancel(o: &Open) -> bool {
    let start = Instant::now();
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
    // The keyboard only while it is the program's, or something else would get the key.
    if matches!(o.kind, Kind::Automation(_)) && pid == o.pid {
        tray::keys(&[VK_ESCAPE]);
    } else {
        let _ = press(o.h, VK_ESCAPE);
    }
    let mut asked = false;
    while unsafe { IsWindowVisible(o.h) }.as_bool() {
        if start.elapsed() > Duration::from_millis(400) {
            return false;
        }
        // Without the keyboard, one that holds the mouse goes when it has to let go of it.
        if !asked && start.elapsed() > Duration::from_millis(150) && matches!(o.kind, Kind::Automation(_)) {
            asked = true;
            unsafe { SendMessageTimeoutW(o.h, WM_CANCELMODE, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 100, None) };
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    true
}

/// The same choice in a menu that has changed since it was shown, such as by a clock or a count
/// in one of its lines.
fn find(items: &[Item], shown: &[Item], path: &[usize]) -> Option<Vec<usize>> {
    let (n, rest) = path.split_first()?;
    let want = shown.get(*n)?;
    let plain = |s: &str| s.chars().filter(|c| !c.is_ascii_digit()).collect::<String>();
    let alike = |i: &Item| i.text == want.text || plain(&i.text) == plain(&want.text) && plain(&i.text).trim().chars().count() > 2;
    let exact = |i: &&usize| items[**i].text == want.text;
    let fits: Vec<usize> = (0..items.len()).filter(|i| alike(&items[*i]) && !items[*i].off).collect();
    let at = *fits.iter().find(exact).or(if fits.len() == 1 { fits.first() } else { None })?;
    let mut out = vec![at];
    if !rest.is_empty() {
        out.extend(find(&items[at].sub, &want.sub, rest)?);
    }
    Some(out)
}

/// Returns the menu as it is now if what was chosen is no longer in it.
fn choose_again(q: &mut Queue, icon: &tray::Icon, left: bool, shown: Vec<Item>, path: Vec<usize>) -> Option<Vec<Item>> {
    if crate::steam::owns(icon) {
        path.first().and_then(|i| shown.get(*i)).into_iter().for_each(|i| crate::steam::choose(i.id));
        return None;
    }
    // The menu may still be waiting.
    if let Some((_, _, items, o)) = q.kept.take_if(|k| same(&k.0, icon) && k.1 == left && k.2 == shown && unsafe { IsWindowVisible(k.3.h) }.as_bool()) {
        match choose(&o, &items, &path) {
            Ok(()) => return None,
            Err(e) => {
                crate::log(&format!("tray menu: {e}"));
                cancel(&o);
            }
        }
    }
    // One that cannot be read again stays open for the user.
    let Answer::Menu(items, o) = open(icon, q, Ask::Click { left, dear: true }) else { return None };
    let now = if items == shown { Some(path) } else { find(&items, &shown, &path) };
    let Some(path) = now else {
        crate::log(&format!("tray menu of {}: it has changed, shown again", name_of(o.pid)));
        cancel(&o);
        return Some(items);
    };
    if let Err(e) = choose(&o, &items, &path) {
        crate::log(&format!("tray menu of {}: {e}", name_of(o.pid)));
        show(&o);
        q.left = Some(o);
    }
    None
}

pub fn start(owner: HWND, msg: u32, slot: Slot) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let owner = owner.0 as isize;
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut q = Queue { rx, list: Default::default(), late: vec![], left: None, kept: None, failed: Default::default(), lefts: Default::default() };
        let tell = |icon, left, items| {
            *slot.lock().unwrap() = Some((icon, left, items));
            let _ = unsafe { PostMessageW(Some(HWND(owner as _)), msg, WPARAM(0), LPARAM(0)) };
        };
        while let Some(c) = q.next() {
            let (icon, left, ask) = match c {
                Cmd::Open(i) => (i, false, Ask::Click { left: false, dear: false }),
                Cmd::Clicked(i, look) => (i, true, Ask::Clicked(look)),
                Cmd::Choose(icon, left, shown, path) => {
                    if let Some(items) = choose_again(&mut q, &icon, left, shown, path) {
                        tell(icon, left, Some(items));
                    }
                    continue;
                }
            };
            let own = if crate::steam::owns(&icon) { crate::steam::menu() } else { None };
            if own.is_some() {
                if !q.overtaken(&icon) {
                    tell(icon, left, own);
                }
                continue;
            }
            let items = match open(&icon, &mut q, ask) {
                Answer::Menu(items, o) => {
                    let closed = cancel(&o);
                    if q.overtaken(&icon) {
                        continue;
                    }
                    if !closed {
                        crate::log(&format!("tray menu of {}: read, but it does not close, class {}", name_of(o.pid), crate::class(o.h)));
                        if let Kind::Native = o.kind {
                            show(&o);
                            q.left = Some(o);
                            continue;
                        }
                        // Nobody sees it, so ours takes its place all the same.
                        q.kept = Some((icon.clone(), left, items.clone(), o));
                    }
                    Some(items)
                }
                Answer::Closed => None,
                Answer::Nothing => continue,
            };
            tell(icon, left, items);
        }
    });
    tx
}

/// Tests with real menus take the foreground from each other.
#[cfg(test)]
pub(crate) static SCREEN: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_latest_click_counts() {
        let icon = |uid| tray::Icon { uid, ..Default::default() };
        let mut l = VecDeque::new();
        let ids = |l: &VecDeque<Cmd>| l.iter().map(|c| match c { Cmd::Open(i) | Cmd::Clicked(i, _) => i.uid as i32, Cmd::Choose(i, ..) => -(i.uid as i32) }).collect::<Vec<_>>();
        for n in 1..6 {
            Queue::add(&mut l, Cmd::Open(icon(n)));
        }
        assert_eq!(ids(&l), [5]);
        Queue::add(&mut l, Cmd::Choose(icon(7), false, vec![], vec![]));
        Queue::add(&mut l, Cmd::Open(icon(8)));
        Queue::add(&mut l, Cmd::Open(icon(9)));
        assert_eq!(ids(&l), [-7, 9]);
        let (tx, rx) = channel();
        let mut q = Queue { rx, list: Default::default(), late: vec![], left: None, kept: None, failed: Default::default(), lefts: Default::default() };
        tx.send(Cmd::Open(icon(1))).unwrap();
        assert!(!q.overtaken(&icon(1)), "the same icon again");
        tx.send(Cmd::Open(icon(2))).unwrap();
        assert!(q.overtaken(&icon(1)));
    }

    #[test]
    fn knows_how_far_to_go() {
        let of = |n: &str, p: &str, above| sort(n, p, above);
        assert_eq!(of("vgtray.exe", "", true), Reach::Never);
        assert_eq!(of("valorant.exe", r"c:\riot games\valorant\valorant.exe", false), Reach::Never);
        assert_eq!(of("wireguard.exe", r"c:\program files\wireguard\wireguard.exe", true), Reach::Above);
        assert_eq!(of("overwatch.exe", r"d:\overwatch\_retail_\overwatch.exe", false), Reach::Game);
        assert_eq!(of("razerappengine.exe", r"c:\program files\razer\razerappengine.exe", false), Reach::Free);
        let me = std::process::id();
        assert!(name_of(me).ends_with(".exe"));
        assert_eq!(reach(me, "test.exe"), Reach::Free);
        let row = |l, t, r| RECT { left: l, top: t, right: r, bottom: t + 30 };
        let menu = RECT { left: 0, top: 0, right: 200, bottom: 100 };
        assert!(stacked(&[row(4, 4, 196), row(4, 34, 196)], &menu));
        assert!(!stacked(&[row(4, 4, 90), row(100, 4, 196)], &menu), "side by side");
        assert!(!stacked(&[row(4, 4, 196)], &menu));
    }

    #[test]
    fn reads_an_ordinary_menu() {
        let _one = SCREEN.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!((clean("E&xit\tAlt+F4"), clean("Save && close")), ("Exit".into(), "Save & close".into()));
        unsafe {
            let (m, s) = (CreatePopupMenu().unwrap(), CreatePopupMenu().unwrap());
            AppendMenuW(s, MF_STRING, 7, w!("Inner")).unwrap();
            AppendMenuW(m, MF_STRING | MF_CHECKED, 1, w!("&One")).unwrap();
            AppendMenuW(m, MF_SEPARATOR, 0, None).unwrap();
            AppendMenuW(m, MF_STRING | MF_GRAYED, 2, w!("Two")).unwrap();
            AppendMenuW(m, MF_POPUP, s.0 as usize, w!("More")).unwrap();
            let v = read(m, 0).unwrap();
            assert_eq!(v.iter().map(|i| (i.text.as_str(), i.on, i.off, i.sub.len())).collect::<Vec<_>>(), [("One", true, false, 0), ("", false, false, 0), ("Two", false, true, 0), ("More", false, false, 1)]);
            // A picture as a heading is left out.
            AppendMenuW(m, MF_OWNERDRAW | MF_GRAYED, 9, None).unwrap();
            assert_eq!(read(m, 0).unwrap().len(), 5);
            // One to choose without text, and the menu is not read.
            AppendMenuW(m, MF_OWNERDRAW, 3, None).unwrap();
            assert!(read(m, 0).is_none());
        }
    }

    #[test]
    fn finds_the_choice_in_a_menu_that_has_changed() {
        let of = |l: &[&str]| l.iter().enumerate().map(|(n, t)| Item::new(n as u32, t, false)).collect::<Vec<_>>();
        let shown = of(&["Battery 80 %", "", "Mute", "Exit"]);
        assert_eq!(find(&of(&["Update ready", "Battery 79 %", "", "Mute", "Exit"]), &shown, &[3]), Some(vec![4]));
        assert_eq!(find(&of(&["Update ready", "Battery 79 %", "", "Mute", "Exit"]), &shown, &[0]), Some(vec![1]));
        assert_eq!(find(&of(&["Battery 79 %", "Unmute", "Exit"]), &shown, &[2]), None);
        let deep = |v| vec![Item { sub: of(v), ..Item::new(0, "Device", false) }];
        assert_eq!(find(&deep(&["New", "Two"]), &deep(&["One", "Two"]), &[0, 1]), Some(vec![0, 1]));
        // Two that differ only in a number could be mixed up.
        assert_eq!(find(&of(&["Item 3", "Item 4"]), &of(&["Item 1"]), &[0]), None);
    }

    /// A program with an icon, here in our own process: Wine shares no menus between two.
    #[test]
    fn stands_in_for_a_menu() {
        let _one = SCREEN.lock().unwrap_or_else(|e| e.into_inner());
        extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            unsafe {
                if m == WM_APP && l.0 as u32 & 0xffff == WM_RBUTTONUP {
                    let (m, s) = (CreatePopupMenu().unwrap(), CreatePopupMenu().unwrap());
                    AppendMenuW(s, MF_STRING, 21, w!("Fast")).unwrap();
                    AppendMenuW(s, MF_SEPARATOR, 0, None).unwrap();
                    AppendMenuW(s, MF_STRING, 22, w!("Slow")).unwrap();
                    AppendMenuW(m, MF_STRING, 1, w!("Open")).unwrap();
                    AppendMenuW(m, MF_SEPARATOR, 0, None).unwrap();
                    AppendMenuW(m, MF_STRING | MF_GRAYED, 2, w!("Update")).unwrap();
                    AppendMenuW(m, MF_POPUP, s.0 as usize, w!("Speed")).unwrap();
                    AppendMenuW(m, MF_STRING, 4, w!("Exit")).unwrap();
                    let _ = SetForegroundWindow(h);
                    let id = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, 50, 50, None, h, None).0;
                    SetWindowLongPtrW(h, GWLP_USERDATA, id as isize + 1000);
                    return LRESULT(0);
                }
                // One on a left click, and a window of another kind.
                if m == WM_APP + 3 && l.0 as u32 & 0xffff == WM_LBUTTONUP {
                    let m = CreatePopupMenu().unwrap();
                    AppendMenuW(m, MF_STRING, 31, w!("Left")).unwrap();
                    AppendMenuW(m, MF_STRING, 32, w!("Right")).unwrap();
                    let _ = SetForegroundWindow(h);
                    let id = TrackPopupMenu(m, TPM_RETURNCMD, 50, 50, None, h, None).0;
                    SetWindowLongPtrW(h, GWLP_USERDATA, id as isize + 1000);
                    return LRESULT(0);
                }
                if m == WM_APP + 4 && l.0 as u32 & 0xffff == WM_LBUTTONUP {
                    CreateWindowExW(WS_EX_TOPMOST, w!("TrayTest"), w!("Flyout"), WS_POPUP | WS_VISIBLE, 60, 60, 200, 90, None, None, None, None).unwrap();
                    return LRESULT(0);
                }
                // One whose only entry has no name.
                if m == WM_APP + 1 && l.0 as u32 & 0xffff == WM_RBUTTONUP {
                    let m = CreatePopupMenu().unwrap();
                    AppendMenuW(m, MF_OWNERDRAW, 1, None).unwrap();
                    let _ = SetForegroundWindow(h);
                    let _ = TrackPopupMenu(m, TPM_RETURNCMD, 50, 50, None, h, None);
                    return LRESULT(0);
                }
                // One of its own making that takes no notice of any key.
                if m == WM_APP + 2 && l.0 as u32 & 0xffff == WM_RBUTTONUP {
                    let at = FindWindowW(w!("StubbornMenu"), None).unwrap_or_else(|_| CreateWindowExW(WS_EX_TOPMOST, w!("StubbornMenu"), None, WS_POPUP | WS_VISIBLE, 60, 60, 200, 90, None, None, None, None).unwrap());
                    let _ = SetWindowPos(at, None, 60, 60, 200, 90, SWP_NOACTIVATE);
                    return LRESULT(0);
                }
                DefWindowProcW(h, m, w, l)
            }
        }
        unsafe {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: w!("StubbornMenu"), ..Default::default() });
            let (tx, rx) = channel();
            std::thread::spawn(move || {
                RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: w!("TrayTest"), ..Default::default() });
                let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("TrayTest"), None, WS_POPUP, 0, 0, 9, 9, None, None, None, None).unwrap();
                tx.send(h.0 as isize).unwrap();
                let mut m = MSG::default();
                while GetMessageW(&mut m, None, 0, 0).as_bool() {
                    DispatchMessageW(&m);
                }
            });
            let hwnd = rx.recv().unwrap();
            let icon = tray::Icon { hwnd, uid: 1, callback: WM_APP, ..Default::default() };
            let slot = Slot::default();
            let tx = start(HWND(hwnd as _), WM_NULL, slot.clone());
            let result = || {
                let start = Instant::now();
                loop {
                    let r = SetWindowLongPtrW(HWND(hwnd as _), GWLP_USERDATA, 0);
                    if r != 0 || start.elapsed() > Duration::from_secs(5) {
                        break r - 1000;
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
            };
            for (path, id) in [(vec![0], 1), (vec![4], 4), (vec![3, 2], 22), (vec![3, 0], 21)] {
                tx.send(Cmd::Open(icon.clone())).unwrap();
                assert_eq!(result(), 0, "closed without a choice");
                std::thread::sleep(Duration::from_millis(50));
                let items = slot.lock().unwrap().take().unwrap().2.unwrap();
                assert_eq!(items.len(), 5);
                tx.send(Cmd::Choose(icon.clone(), false, items, path)).unwrap();
                assert_eq!(result(), id);
            }
            // Clicked like mad, the menu comes once and nothing is left to open afterwards.
            for _ in 0..12 {
                tx.send(Cmd::Open(icon.clone())).unwrap();
            }
            std::thread::sleep(Duration::from_millis(1500));
            assert!(slot.lock().unwrap().take().is_some());
            SetWindowLongPtrW(HWND(hwnd as _), GWLP_USERDATA, 0);
            std::thread::sleep(Duration::from_millis(700));
            assert_eq!(GetWindowLongPtrW(HWND(hwnd as _), GWLP_USERDATA), 0, "opened again later");
            assert!(!windows_of(&[std::process::id()]).into_iter().any(|h| native(HWND(h as _))));
            // A menu on a left click is ours too, and the choice is made with a left click.
            let left = tray::Icon { callback: WM_APP + 3, uid: 3, ..icon.clone() };
            click(left.clone(), &tx);
            assert_eq!(result(), 0);
            std::thread::sleep(Duration::from_millis(50));
            let (_, by_left, items) = slot.lock().unwrap().take().unwrap();
            assert!(by_left);
            tx.send(Cmd::Choose(left, true, items.unwrap(), vec![1])).unwrap();
            assert_eq!(result(), 32);
            // Anything else it opens stays where it is.
            click(tray::Icon { callback: WM_APP + 4, uid: 4, ..icon.clone() }, &tx);
            std::thread::sleep(Duration::from_millis(1500));
            assert!(slot.lock().unwrap().take().is_none());
            assert_eq!(place(FindWindowW(None, w!("Flyout")).unwrap().0 as isize).left, 60);
            // Read, but it does not close: out of sight it is good enough, also the next time.
            for _ in 0..2 {
                tx.send(Cmd::Open(tray::Icon { callback: WM_APP + 2, uid: 2, ..icon.clone() })).unwrap();
                let start = Instant::now();
                let read = loop {
                    if let Some(r) = slot.lock().unwrap().take() {
                        break r.2;
                    }
                    assert!(start.elapsed() < Duration::from_secs(4));
                    std::thread::sleep(Duration::from_millis(5));
                };
                assert_eq!(read.unwrap().len(), 2);
                let mut r = RECT::default();
                GetWindowRect(FindWindowW(w!("StubbornMenu"), None).unwrap(), &mut r).unwrap();
                assert!(r.left < -10000);
            }
            // Cannot be read: closed again, and the short menu is asked for.
            for _ in 0..3 {
                tx.send(Cmd::Open(tray::Icon { callback: WM_APP + 1, ..icon.clone() })).unwrap();
                std::thread::sleep(Duration::from_millis(900));
                assert!(matches!(slot.lock().unwrap().take(), Some((_, _, None))));
                assert!(!windows_of(&[std::process::id()]).into_iter().any(|h| native(HWND(h as _))));
            }
        }
    }
}
