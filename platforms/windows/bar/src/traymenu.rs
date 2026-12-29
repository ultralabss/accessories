//! Menus of other programs' tray icons, shown in our own glass.
//!
//! A program answers a right click with a menu of its own. It is read from outside, closed again
//! at once and shown by us. A choice opens it once more, out of sight, and makes the same choice
//! there: with the keyboard in ordinary Windows menus, through UI Automation, the interface
//! screen readers use, in home-made ones. Nothing is loaded into the program. Whatever cannot be
//! read completely, such as menus with pictures only, stays exactly as it was.
use crate::{pop::Item, tray};
use std::{
    collections::VecDeque,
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
        System::{Com::*, Threading::*},
        UI::{Accessibility::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

pub enum Cmd {
    /// Right click on an icon.
    Open(tray::Icon),
    /// The icon, its menu as shown, and the places of the chosen item and of the submenus it
    /// lies in, outermost first.
    Choose(tray::Icon, Vec<Item>, Vec<usize>),
}
/// The menu that was read and the icon it belongs to.
pub type Slot = Arc<Mutex<Option<(tray::Icon, Vec<Item>)>>>;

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
}
/// How long a program may take.
const PATIENCE: Duration = Duration::from_millis(2500);

impl Queue {
    /// A click replaces one not yet looked at. A choice was made in a menu on screen and always counts.
    fn add(list: &mut VecDeque<Cmd>, c: Cmd) {
        if let Cmd::Choose(..) = c {
            list.retain(|c| matches!(c, Cmd::Choose(..)));
        } else if let Some(Cmd::Open(_)) = list.back() {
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
        if matches!(self.list.back(), Some(Cmd::Open(i)) if same(i, icon)) {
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
            let menu = windows_of(*pid).into_iter().filter(|w| !before.contains(w)).map(|w| HWND(w as _)).find(|h| native(*h));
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

fn windows_of(pid: u32) -> Vec<isize> {
    extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let v = unsafe { &mut *(l.0 as *mut (u32, Vec<isize>)) };
        let mut p = 0;
        unsafe { GetWindowThreadProcessId(h, Some(&mut p)) };
        if p == v.0 && unsafe { IsWindowVisible(h) }.as_bool() {
            v.1.push(h.0 as isize);
        }
        true.into()
    }
    let mut v = (pid, vec![]);
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut v as *mut _ as isize)) };
    v.1
}

/// Without the underline mark and the shortcut behind the tab.
fn clean(s: &str) -> String {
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
                return None;
            }
            let sub = if x.hSubMenu.is_invalid() { vec![] } else { read(x.hSubMenu, deep + 1)? };
            v.push(Item { id: i, text, on: x.fState.0 & MFS_CHECKED.0 != 0, off: x.fState.0 & MFS_DISABLED.0 != 0, sub });
        }
        Some(v)
    }
}
fn handle(h: HWND) -> Option<HMENU> {
    let mut r = 0;
    unsafe { SendMessageTimeoutW(h, MN_GETHMENU, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 200, Some(&mut r)) };
    (r != 0).then_some(HMENU(r as _))
}

fn automation(h: HWND) -> Option<(Vec<Item>, Vec<IUIAutomationElement>)> {
    unsafe {
        let a: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let root = a.ElementFromHandle(h).ok()?;
        let all = root.FindAll(TreeScope_Descendants, &a.ControlViewCondition().ok()?).ok()?;
        let (mut items, mut parts) = (vec![], vec![]);
        for i in 0..all.Length().ok()?.min(120) {
            let e = all.GetElement(i).ok()?;
            let kind = e.CurrentControlType().ok()?;
            if kind == UIA_SeparatorControlTypeId {
                items.push(Item::default());
                parts.push(e);
            } else if kind == UIA_MenuItemControlTypeId {
                let text = clean(&e.CurrentName().ok()?.to_string());
                // Its submenu would come out in the program's own look.
                let sub = e.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId).and_then(|p| p.CurrentExpandCollapseState()).is_ok_and(|s| s != ExpandCollapseState_LeafNode);
                if text.is_empty() || sub {
                    return None;
                }
                let on = e.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId).and_then(|p| p.CurrentToggleState()).is_ok_and(|s| s == ToggleState_On);
                items.push(Item { id: i as u32, text, on, off: !e.CurrentIsEnabled().ok()?.as_bool(), sub: vec![] });
                parts.push(e);
            }
        }
        (items.iter().filter(|i| !i.text.is_empty()).count() >= 2).then_some((items, parts))
    }
}

/// Out of sight; gives the place it had.
fn hide(h: HWND) -> Option<RECT> {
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
fn like_menu(h: HWND) -> bool {
    let mut r = RECT::default();
    unsafe { GetWindowRect(h, &mut r).is_ok() && GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION.0 != WS_CAPTION.0 && r.right - r.left < 700 && r.bottom - r.top < 1000 }
}
fn native(h: HWND) -> bool {
    crate::class(h) == "#32768"
}

/// The anticheat's icon is left alone completely.
fn untouchable(pid: u32) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return true };
        let (mut b, mut n) = ([0u16; 1024], 1024);
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        let path = String::from_utf16_lossy(&b[..n as usize]).to_lowercase();
        r.is_err() || path.contains("vanguard") || path.ends_with("\\vgtray.exe")
    }
}

/// Clicks and waits for the menu; `dear` ones are waited for whatever else is clicked.
fn open(icon: &tray::Icon, q: &mut Queue, dear: bool) -> Option<(Vec<Item>, Open)> {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(HWND(icon.hwnd as _), Some(&mut pid)) };
    if let Some(o) = q.left.take().filter(|o| unsafe { IsWindowVisible(o.h) }.as_bool()) {
        cancel(&o);
    }
    if untouchable(pid) {
        tray::click(icon, true, false);
        return None;
    }
    // Clicked again before its last menu came: that one would be taken for the new one.
    q.late.retain(|l| l.0 != pid);
    for w in windows_of(pid) {
        if native(HWND(w as _)) {
            dismiss(HWND(w as _));
        }
    }
    let before = windows_of(pid);
    tray::click(icon, true, false);
    let start = Instant::now();
    let mut tried: Vec<(isize, Instant)> = vec![];
    while start.elapsed() < PATIENCE {
        q.sweep();
        if q.overtaken(icon) && !dear {
            q.late.push((pid, before, Instant::now() + PATIENCE));
            return None;
        }
        for w in windows_of(pid).into_iter().filter(|w| !before.contains(w)) {
            let h = HWND(w as _);
            let ours = native(h);
            if !ours && !like_menu(h) {
                continue;
            }
            // Either kind may need a moment until it is filled. A window that is no menu is not touched.
            let first = match tried.iter().find(|t| t.0 == w) {
                Some(t) => t.1,
                None => {
                    tried.push((w, Instant::now()));
                    Instant::now()
                }
            };
            if ours {
                if let Some(items) = handle(h).and_then(|m| read(m, 0)).filter(|i| i.len() <= MOST) {
                    return Some((items, Open { h, pid, at: hide(h)?, kind: Kind::Native }));
                }
                if first.elapsed() > Duration::from_millis(120) {
                    q.left = Some(Open { h, pid, at: RECT::default(), kind: Kind::Native });
                    return None;
                }
            } else if first.elapsed() < Duration::from_millis(300) {
                if let Some((items, parts)) = automation(h).filter(|a| a.0.len() <= MOST) {
                    return Some((items, Open { h, pid, at: hide(h)?, kind: Kind::Automation(parts) }));
                }
            }
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    None
}

fn press(h: HWND, k: VIRTUAL_KEY) -> Result<()> {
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
            match e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
                Ok(p) => p.Invoke(),
                Err(_) => e.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)?.Toggle(),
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
    while unsafe { IsWindowVisible(o.h) }.as_bool() {
        if start.elapsed() > Duration::from_millis(400) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    true
}

pub fn start(owner: HWND, msg: u32, slot: Slot) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let owner = owner.0 as isize;
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut q = Queue { rx, list: Default::default(), late: vec![], left: None };
        while let Some(c) = q.next() {
            match c {
                Cmd::Open(icon) => {
                    let Some((items, o)) = open(&icon, &mut q, false) else { continue };
                    let closed = cancel(&o);
                    if q.overtaken(&icon) {
                        continue;
                    }
                    if !closed {
                        show(&o);
                        q.left = Some(o);
                        continue;
                    }
                    *slot.lock().unwrap() = Some((icon, items));
                    let _ = unsafe { PostMessageW(Some(HWND(owner as _)), msg, WPARAM(0), LPARAM(0)) };
                }
                Cmd::Choose(icon, shown, path) => {
                    // One that has changed or cannot be read again stays open for the user.
                    let Some((items, o)) = open(&icon, &mut q, true) else { continue };
                    if items != shown {
                        show(&o);
                        q.left = Some(o);
                    } else if let Err(e) = choose(&o, &items, &path) {
                        crate::log(&format!("tray menu: {e}"));
                        show(&o);
                        q.left = Some(o);
                    }
                }
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_latest_click_counts() {
        let icon = |uid| tray::Icon { uid, ..Default::default() };
        let mut l = VecDeque::new();
        let ids = |l: &VecDeque<Cmd>| l.iter().map(|c| match c { Cmd::Open(i) => i.uid as i32, Cmd::Choose(i, ..) => -(i.uid as i32) }).collect::<Vec<_>>();
        for n in 1..6 {
            Queue::add(&mut l, Cmd::Open(icon(n)));
        }
        assert_eq!(ids(&l), [5]);
        Queue::add(&mut l, Cmd::Choose(icon(7), vec![], vec![]));
        Queue::add(&mut l, Cmd::Open(icon(8)));
        Queue::add(&mut l, Cmd::Open(icon(9)));
        assert_eq!(ids(&l), [-7, 9]);
        let (tx, rx) = channel();
        let mut q = Queue { rx, list: Default::default(), late: vec![], left: None };
        tx.send(Cmd::Open(icon(1))).unwrap();
        assert!(!q.overtaken(&icon(1)), "the same icon again");
        tx.send(Cmd::Open(icon(2))).unwrap();
        assert!(q.overtaken(&icon(1)));
    }

    #[test]
    fn reads_an_ordinary_menu() {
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
            // One without text, such as an owner-drawn picture, and the original stays.
            AppendMenuW(m, MF_OWNERDRAW, 3, None).unwrap();
            assert!(read(m, 0).is_none());
        }
    }

    /// A program with an icon, here in our own process: Wine shares no menus between two.
    #[test]
    fn stands_in_for_a_menu() {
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
                DefWindowProcW(h, m, w, l)
            }
        }
        unsafe {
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
                let (_, items) = slot.lock().unwrap().take().unwrap();
                assert_eq!(items.len(), 5);
                tx.send(Cmd::Choose(icon.clone(), items, path)).unwrap();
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
            assert!(!windows_of(std::process::id()).into_iter().any(|h| native(HWND(h as _))));
        }
    }
}
