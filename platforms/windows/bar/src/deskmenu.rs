//! The menu of the desktop, shown in our own glass.
//!
//! Explorer opens its ordinary menu. Windows tells us from outside (`SetWinEventHook`, out of context,
//! only for the thread of the desktop), the menu goes out of sight and we show its rows. It stays open
//! meanwhile: a submenu is opened there and read when the pointer comes to its row, a choice is made there
//! by keyboard, and whatever closes it closes ours. Nothing is loaded into Explorer.
//!
//! An open menu takes the mouse of the whole screen, so a click on ours closes it too. The desktop is then
//! asked for the same menu again, which stays out of sight, and the choice is made there.
//!
//! Only the menu with our `Sort By` is touched, so menus of files stay as they are.
use crate::{
    peek::Pixels,
    traymenu::{clean, handle, hide, native, press, windows_of},
};
use std::{
    cell::RefCell,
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
        Graphics::Gdi::*,
        Storage::Xps::*,
        System::{Com::*, Threading::*},
        UI::{Accessibility::*, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

/// Our entry, see `menu.rs` in `../desktop`.
const OURS: &str = "Sort By";

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Row {
    /// Its place in the menu of Windows.
    pub pos: u32,
    /// Empty for a dividing line.
    pub text: String,
    pub on: bool,
    pub off: bool,
    /// Opens a submenu; ask for it with `Ask::Open`.
    pub more: bool,
    pub icon: Option<Pixels>,
}
pub enum Say {
    /// Where it was opened, in pixels of the screen.
    Menu(POINT, Vec<Row>),
    /// The rows of the submenu at this path of `pos`.
    Sub(Vec<u32>, Vec<Row>),
    /// The arrow keys, which go to the menu of Windows, went to the row at this path.
    Mark(Vec<u32>),
    Closed,
}
pub enum Ask {
    Open(Vec<u32>),
    /// The text is compared, as the menu may be a new one by then.
    Choose(Vec<u32>, String),
    Close,
    /// Brings the menu of Windows back into sight.
    Leave,
    /// Off leaves the menu to Windows.
    On(bool),
    /// Explorer has started anew.
    Explorer,
}
pub type Slot = Arc<Mutex<Vec<Say>>>;
pub struct Desk {
    tx: Sender<Ask>,
    thread: u32,
}
impl Desk {
    pub fn ask(&self, a: Ask) {
        let _ = self.tx.send(a);
        // Wakes the thread, which waits for events of Windows.
        let _ = unsafe { PostThreadMessageW(self.thread, WM_NULL, WPARAM(0), LPARAM(0)) };
    }
}

/// Asks the desktop for its menu, as a right click at this point does.
fn call(at: POINT) -> bool {
    let shell = shell();
    let place = LPARAM((at.y as u16 as isize) << 16 | at.x as u16 as isize);
    unsafe {
        #[cfg(feature = "shots")]
        if std::env::var_os("ULTRA_TEST_SHELL").is_some() {
            return PostMessageW(Some(shell), WM_CONTEXTMENU, WPARAM(shell.0 as _), place).is_ok();
        }
        // The icons may have moved from their old place to a window of their own.
        let mut tops = vec![shell];
        let mut w = HWND::default();
        while let Ok(h) = FindWindowExW(None, Some(w).filter(|w| !w.is_invalid()), w!("WorkerW"), None) {
            tops.push(h);
            w = h;
        }
        let Some(view) = tops.into_iter().find_map(|t| FindWindowExW(Some(t), None, w!("SHELLDLL_DefView"), None).ok()) else { return false };
        let icons = FindWindowExW(Some(view), None, w!("SysListView32"), None).unwrap_or(view);
        PostMessageW(Some(view), WM_CONTEXTMENU, WPARAM(icons.0 as _), place).is_ok()
    }
}
fn shell() -> HWND {
    #[cfg(feature = "shots")]
    if let Some(h) = std::env::var("ULTRA_TEST_SHELL").ok().and_then(|c| unsafe { FindWindowW(&HSTRING::from(c), None) }.ok()) {
        return h;
    }
    unsafe { GetShellWindow() }
}

fn wait(ms: u64, done: impl Fn() -> bool) -> bool {
    let start = Instant::now();
    while !done() {
        if start.elapsed() > Duration::from_millis(ms) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    true
}
fn count(m: HMENU) -> i32 {
    unsafe { GetMenuItemCount(Some(m)) }.max(0)
}
fn marked(m: HMENU) -> Option<i32> {
    (0..count(m)).find(|i| unsafe { GetMenuState(m, *i as u32, MF_BYPOSITION) } & MF_HILITE.0 != 0)
}
/// The names screen readers get. Explorer paints its rows itself and may keep the text from the menu.
fn spoken(h: HWND) -> Vec<String> {
    let read = || unsafe {
        let a: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let c = a.CreatePropertyCondition(UIA_ControlTypePropertyId, &UIA_MenuItemControlTypeId.0.into())?;
        let all = a.ElementFromHandle(h)?.FindAll(TreeScope_Descendants, &c)?;
        (0..all.Length()?).map(|i| Ok(clean(&all.GetElement(i)?.CurrentName()?.to_string()))).collect::<Result<Vec<_>>>()
    };
    read().unwrap_or_default()
}

/// A picture of a menu window. It is asked to paint itself, so it may lie anywhere.
struct Shot {
    w: i32,
    h: i32,
    px: Vec<u8>,
}
impl Shot {
    fn take(h: HWND) -> Option<Shot> {
        let mut r = RECT::default();
        unsafe { GetWindowRect(h, &mut r).ok()? };
        let (w, hh) = (r.right - r.left, r.bottom - r.top);
        if !(1..4000).contains(&w) || !(1..4000).contains(&hh) {
            return None;
        }
        // The second way is for windows that only the compositor can see.
        [0, 2].into_iter().find_map(|flags| unsafe {
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -hh, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0);
            let mut px = vec![];
            if let Ok(b) = &bmp {
                let old = SelectObject(dc, (*b).into());
                if PrintWindow(h, dc, PRINT_WINDOW_FLAGS(flags)).as_bool() {
                    let _ = GdiFlush();
                    px = std::slice::from_raw_parts(bits as *const u8, (w * hh * 4) as usize).to_vec();
                }
                SelectObject(dc, old);
                let _ = DeleteObject((*b).into());
            }
            let _ = DeleteDC(dc);
            ReleaseDC(None, screen);
            let first = px.get(..3)?.to_vec();
            px.chunks(4).any(|p| p[..3] != first[..]).then_some(Shot { w, h: hh, px })
        })
    }
    /// The picture in front of the text of a row, cut out of its background.
    fn icon(&self, row: RECT) -> Option<Pixels> {
        let tall = row.bottom - row.top;
        // Clear of the edge of the mark, which lies a little inside of the row.
        let (x0, x1) = (row.left + tall / 5, row.left + tall * 27 / 20);
        let (y0, y1) = (row.top + tall / 8, row.bottom - tall / 8);
        if x0 < 0 || y0 < 0 || x1 > self.w || y1 > self.h || x1 <= x0 || y1 <= y0 {
            return None;
        }
        let at = |x: i32, y: i32| -> [u8; 3] { self.px[((y * self.w + x) * 4) as usize..][..3].try_into().unwrap() };
        let mut colours = std::collections::HashMap::new();
        for (x, y) in (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))) {
            *colours.entry(at(x, y)).or_insert(0) += 1;
        }
        // An icon may well have more of one colour than its background, but not along the edge.
        let ground = (x0..x1).flat_map(|x| [at(x, y0), at(x, y1 - 1)]).max_by_key(|c| colours[c])?;
        let off = |x, y| at(x, y).iter().zip(ground).map(|(a, b)| a.abs_diff(b)).max().unwrap_or(0);
        let mut b: Option<[i32; 4]> = None;
        for (x, y) in (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|(x, y)| off(*x, *y) > 16) {
            let o = b.unwrap_or([x, y, x, y]);
            b = Some([o[0].min(x), o[1].min(y), o[2].max(x), o[3].max(y)]);
        }
        let [l, t, r, d] = b?;
        let (w, h) = (r - l + 1, d - t + 1);
        // A stray dot, or a letter of the text that reaches in.
        if w < tall / 6 || h < tall / 6 {
            return None;
        }
        // The first letter of the text, where Windows leaves less room in front: the next one follows at once.
        let next = (r + 1..(r + 1 + tall / 6).min(self.w)).flat_map(|x| (y0..y1).map(move |y| (x, y))).any(|(x, y)| off(x, y) > 16);
        if next && w * 5 < tall * 3 {
            return None;
        }
        let px = (t..=d).flat_map(|y| (l..=r).map(move |x| (x, y))).flat_map(|(x, y)| {
            let (c, a) = (at(x, y), (off(x, y) as u32 * 6).min(255));
            // Premultiplied, blue first.
            [(c[0] as u32 * a / 255) as u8, (c[1] as u32 * a / 255) as u8, (c[2] as u32 * a / 255) as u8, a as u8]
        });
        Some((w as u32, h as u32, px.collect()))
    }
}

fn read(h: HWND, m: HMENU) -> Option<Vec<Row>> {
    let mut frame = RECT::default();
    unsafe { GetWindowRect(h, &mut frame).ok()? };
    let shot = Shot::take(h);
    let mut rows = vec![];
    let mut names: Option<std::vec::IntoIter<String>> = None;
    for i in 0..count(m) as u32 {
        let mut b = [0u16; 256];
        let mut x = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_FTYPE | MIIM_STATE | MIIM_SUBMENU | MIIM_STRING, dwTypeData: PWSTR(b.as_mut_ptr()), cch: b.len() as u32, ..Default::default() };
        unsafe { GetMenuItemInfoW(m, i, true, &mut x).ok()? };
        if x.fType.0 & MFT_SEPARATOR.0 != 0 {
            rows.push(Row { pos: i, ..Default::default() });
            continue;
        }
        let mut text = clean(&String::from_utf16_lossy(&b[..(x.cch as usize).min(b.len())]));
        if text.is_empty() || names.is_some() {
            let n = names.get_or_insert_with(|| {
                let mut n = spoken(h).into_iter();
                rows.iter().filter(|r| !r.text.is_empty()).for_each(|_| drop(n.next()));
                n
            });
            let said = n.next().unwrap_or_default();
            if text.is_empty() {
                text = said;
            }
        }
        if text.is_empty() {
            return None;
        }
        let on = x.fState.0 & MFS_CHECKED.0 != 0;
        let mut r = RECT::default();
        let icon = shot.as_ref().filter(|_| !on && unsafe { GetMenuItemRect(None, m, i, &mut r) }.is_ok()).and_then(|s| s.icon(RECT { left: r.left - frame.left, top: r.top - frame.top, right: r.right - frame.left, bottom: r.bottom - frame.top }));
        rows.push(Row { pos: i, text, on, off: x.fState.0 & MFS_DISABLED.0 != 0, more: !x.hSubMenu.is_invalid(), icon });
    }
    Some(rows)
}

/// Leaves out Windows' own sorting, in any language: the last submenu in the group of ours, after View.
fn without_twin(mut rows: Vec<Row>) -> Vec<Row> {
    if let Some(us) = rows.iter().position(|r| r.text == OURS) {
        let start = rows[..us].iter().rposition(|r| r.text.is_empty()).map_or(0, |i| i + 1);
        let end = rows[us..].iter().position(|r| r.text.is_empty()).map_or(rows.len(), |i| i + us);
        let others: Vec<usize> = (start..end).filter(|i| *i != us && rows[*i].more).collect();
        if others.len() >= 2 {
            rows.remove(*others.last().unwrap());
        }
    }
    rows
}

/// The menu of Windows while ours is shown.
struct Session {
    pid: u32,
    /// Window, menu and the place of the row it belongs to, outermost first.
    open: Vec<(HWND, HMENU, u32)>,
    at: RECT,
}
/// The corner of a menu that lies at the pointer, if one does: opened by the mouse.
pub fn corner(r: RECT, p: POINT) -> bool {
    let near = |a: i32, b: i32| (a - b).abs() <= 6;
    (near(r.left, p.x) || near(r.right, p.x)) && (near(r.top, p.y) || near(r.bottom, p.y))
}
/// Where it was opened, by mouse or keyboard.
pub fn origin(r: RECT) -> POINT {
    let mut p = POINT::default();
    if unsafe { GetCursorPos(&mut p) }.is_ok() && corner(r, p) { p } else { POINT { x: r.left, y: r.top } }
}
impl Session {
    /// `None` when it is another menu; it stays as it is then.
    fn begin(h: HWND) -> Option<(Session, Vec<Row>)> {
        if !native(h) {
            return None;
        }
        let m = handle(h)?;
        // A look at the names first, so that other menus do not wait for a picture.
        let texts = (0..count(m)).map(|i| {
            let mut b = [0; 64];
            let n = unsafe { GetMenuStringW(m, i as u32, Some(&mut b), MF_BYPOSITION) } as usize;
            clean(&String::from_utf16_lossy(&b[..n]))
        });
        let texts: Vec<_> = texts.collect();
        if !texts.iter().any(|t| t == OURS) && !(texts.iter().all(|t| t.is_empty()) && spoken(h).iter().any(|t| t == OURS)) {
            return None;
        }
        // Its picture of the desktop is wanted as soon as the rows are read.
        crate::capture::EAGER.store(true, std::sync::atomic::Ordering::Relaxed);
        let at = hide(h)?;
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
        let s = Session { pid, open: vec![(h, m, 0)], at };
        match read(h, m) {
            Some(rows) => Some((s, without_twin(rows))),
            None => {
                crate::log("desktop menu: cannot be read");
                s.show();
                None
            }
        }
    }
    fn show(&self) {
        let _ = unsafe { SetWindowPos(self.open[0].0, None, self.at.left, self.at.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
    }
    fn alive(&self) -> bool {
        unsafe { IsWindowVisible(self.open[0].0) }.as_bool()
    }
    /// Keys go to the outermost window; Windows passes them on to the innermost menu.
    fn key(&self, k: VIRTUAL_KEY) -> Option<()> {
        press(self.open[0].0, k).ok()
    }
    /// Brings the mark to a row, the shorter way round, and looks after every step.
    fn mark(&self, pos: u32) -> Option<()> {
        let m = self.open.last()?.1;
        let n = count(m);
        for _ in 0..n + 2 {
            let was = marked(m);
            if was == Some(pos as i32) {
                return Some(());
            }
            let down = (pos as i32 - was.unwrap_or(-1)).rem_euclid(n);
            self.key(if down * 2 <= n { VK_DOWN } else { VK_UP })?;
            wait(150, || marked(m) != was);
        }
        None
    }
    /// Path of the marked row.
    fn marked(&self) -> Option<Vec<u32>> {
        let row = marked(self.open.last()?.1)?;
        Some(self.open[1..].iter().map(|o| o.2).chain([row as u32]).collect())
    }
    /// The submenus that have been closed there by keyboard.
    fn prune(&mut self) {
        while self.open.len() > 1 && !unsafe { IsWindowVisible(self.open[self.open.len() - 1].0) }.as_bool() {
            self.open.pop();
        }
    }
    /// A submenu opened there by keyboard. False if it is none of this menu.
    fn opened(&mut self, h: HWND) -> bool {
        if !native(h) || self.open.iter().any(|o| o.0 == h) {
            return false;
        }
        self.prune();
        let (_, m, _) = self.open[self.open.len() - 1];
        let Some(pos) = marked(m).filter(|p| handle(h) == Some(unsafe { GetSubMenu(m, *p) })) else { return false };
        hide(h);
        self.open.push((h, unsafe { GetSubMenu(m, pos) }, pos as u32));
        true
    }
    /// Makes the submenu at `path` the innermost open one. The pointer, which is outside of the menu,
    /// may take the mark away in between, so it is tried again.
    fn go(&mut self, path: &[u32]) -> Option<()> {
        (0..5).find_map(|_| if self.alive() { self.walk(path) } else { None })
    }
    fn walk(&mut self, path: &[u32]) -> Option<()> {
        self.prune();
        let same = self.open[1..].iter().zip(path).take_while(|(o, p)| o.2 == **p).count();
        while self.open.len() > same + 1 {
            let (h, ..) = *self.open.last()?;
            self.key(VK_LEFT)?;
            if !wait(300, || !unsafe { IsWindowVisible(h) }.as_bool()) {
                return None;
            }
            self.open.pop();
        }
        for pos in &path[same..] {
            self.mark(*pos)?;
            let m = unsafe { GetSubMenu(self.open.last()?.1, *pos as i32) };
            if m.is_invalid() {
                return None;
            }
            self.key(VK_RIGHT)?;
            let start = Instant::now();
            let h = loop {
                let new = windows_of(&[self.pid]).into_iter().map(|w| HWND(w as _)).find(|h| native(*h) && !self.open.iter().any(|o| o.0 == *h) && handle(*h) == Some(m));
                if let Some(h) = new {
                    break h;
                }
                // Without the mark it will not open; with it, Explorer may still be looking for the rows.
                let lost = start.elapsed() > Duration::from_millis(60) && marked(self.open.last()?.1) != Some(*pos as i32);
                if lost || start.elapsed() > Duration::from_millis(1500) {
                    return None;
                }
                std::thread::sleep(Duration::from_millis(1));
            };
            hide(h);
            self.open.push((h, m, *pos));
        }
        Some(())
    }
    fn sub(&mut self, path: &[u32]) -> Option<Vec<Row>> {
        self.go(path)?;
        let (h, m, _) = *self.open.last()?;
        read(h, m)
    }
    fn choose(&mut self, path: &[u32], text: &str) -> Option<()> {
        let (last, way) = path.split_last()?;
        self.go(way)?;
        let (h, m, _) = *self.open.last()?;
        read(h, m)?.iter().find(|r| r.pos == *last && r.text == text && !r.off)?;
        for _ in 0..5 {
            self.mark(*last)?;
            // Only once the mark has stayed; Windows takes the key for the marked row.
            if !wait(12, || marked(m) != Some(*last as i32)) {
                return self.key(VK_RETURN);
            }
        }
        None
    }
    fn close(&self) {
        // One for each level.
        for _ in 0..self.open.len() + 1 {
            if !self.alive() || self.key(VK_ESCAPE).is_none() || wait(100, || !self.alive()) {
                return;
            }
        }
    }
}

thread_local!(static EVENTS: RefCell<Vec<(u32, isize)>> = const { RefCell::new(vec![]) });
unsafe extern "system" fn event(_: HWINEVENTHOOK, e: u32, h: HWND, _: i32, _: i32, _: u32, _: u32) {
    EVENTS.with_borrow_mut(|v| v.push((e, h.0 as isize)));
}
fn listen(old: Option<HWINEVENTHOOK>) -> Option<HWINEVENTHOOK> {
    unsafe {
        if let Some(h) = old {
            let _ = UnhookWinEvent(h);
        }
        let mut pid = 0;
        let thread = GetWindowThreadProcessId(shell(), Some(&mut pid));
        if thread == 0 {
            return None;
        }
        let h = SetWinEventHook(EVENT_SYSTEM_MENUPOPUPSTART, EVENT_SYSTEM_MENUPOPUPEND, None, Some(event), pid, thread, WINEVENT_OUTOFCONTEXT);
        (!h.is_invalid()).then_some(h)
    }
}

/// Posts `msg` to `owner` whenever something new lies in `slot`.
pub fn start(owner: HWND, msg: u32, slot: Slot) -> Desk {
    let (tx, rx) = channel();
    let (id_tx, id_rx) = channel();
    let owner = owner.0 as isize;
    std::thread::spawn(move || unsafe {
        let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        // Makes the message queue, so that nothing sent to this thread is lost.
        let _ = PeekMessageW(&mut MSG::default(), None, WM_USER, WM_USER, PM_NOREMOVE);
        let _ = id_tx.send(GetCurrentThreadId());
        run(rx, |s| {
            slot.lock().unwrap().push(s);
            let _ = PostMessageW(Some(HWND(owner as _)), msg, WPARAM(0), LPARAM(0));
        });
    });
    Desk { tx, thread: id_rx.recv().unwrap_or(0) }
}

fn run(rx: Receiver<Ask>, say: impl Fn(Say)) {
    let mut hook = listen(None);
    let mut on = true;
    let mut now: Option<Session> = None;
    // The marked row, as far as it is known to ours.
    let mut known = None;
    // Where the last menu was opened, and what waits for it to come again.
    let mut origin_at = POINT::default();
    let mut again: Option<(Instant, Ask)> = None;
    loop {
        // Without an open menu this sleeps until Windows reports one, or looks for Explorer again.
        let rest = if now.is_some() || again.is_some() || cfg!(feature = "shots") { 40 } else if hook.is_none() { 3000 } else { INFINITE };
        unsafe {
            MsgWaitForMultipleObjectsEx(None, rest, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
        }
        if hook.is_none() {
            hook = listen(None);
        }
        #[cfg(feature = "shots")]
        if std::env::var_os("ULTRA_TEST_SHELL").is_some() {
            // Wine does not report menus, so look for them.
            thread_local!(static SEEN: RefCell<Vec<isize>> = const { RefCell::new(vec![]) });
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(shell(), Some(&mut pid)) };
            let open: Vec<isize> = windows_of(&[pid]).into_iter().filter(|w| native(HWND(*w as _))).collect();
            let old = SEEN.replace(open.clone());
            open.into_iter().filter(|h| !old.contains(h)).for_each(|h| EVENTS.with_borrow_mut(|v| v.push((EVENT_SYSTEM_MENUPOPUPSTART, h))));
        }
        for (e, h) in EVENTS.take() {
            if e != EVENT_SYSTEM_MENUPOPUPSTART {
                continue;
            }
            if let Some(s) = now.as_mut().filter(|s| s.alive()) {
                if s.opened(HWND(h as _)) {
                    let (h, m, _) = s.open[s.open.len() - 1];
                    if let Some(rows) = read(h, m) {
                        say(Say::Sub(s.open[1..].iter().map(|o| o.2).collect(), rows));
                    }
                }
                continue;
            }
            if on || again.is_some() {
                let t = Instant::now();
                if let Some((s, rows)) = Session::begin(HWND(h as _)) {
                    crate::log(&format!("desktop menu: {} rows, {} pictures, {} ms", rows.len(), rows.iter().filter(|r| r.icon.is_some()).count(), t.elapsed().as_millis()));
                    known = s.marked();
                    if again.is_none() {
                        origin_at = origin(s.at);
                        say(Say::Menu(origin_at, rows));
                    }
                    now = Some(s);
                }
            }
        }
        if let Some(s) = now.as_mut().filter(|s| s.alive()) {
            s.prune();
            let mark = s.marked();
            if mark != known {
                known = mark.clone();
                mark.into_iter().for_each(|p| say(Say::Mark(p)));
            }
        }
        // Only the row the pointer is on now matters.
        let mut asks: Vec<Ask> = rx.try_iter().collect();
        let last = asks.iter().rposition(|a| matches!(a, Ask::Open(_)));
        let mut n = 0;
        asks.retain(|a| {
            n += 1;
            !matches!(a, Ask::Open(_)) || Some(n - 1) == last
        });
        if again.as_ref().is_some_and(|a| a.0.elapsed() > Duration::from_secs(2)) {
            crate::log("desktop menu: did not come again");
            again = None;
            say(Say::Closed);
        }
        if now.is_some() {
            asks.splice(0..0, again.take().map(|a| a.1));
        }
        for a in asks {
            let alive = now.as_ref().is_some_and(|s| s.alive());
            if !alive && matches!(a, Ask::Open(_) | Ask::Choose(..)) {
                now = None;
                if call(origin_at) {
                    again = Some((Instant::now(), a));
                } else {
                    say(Say::Closed);
                }
                continue;
            }
            // Closed on purpose: nothing may open any more.
            if matches!(a, Ask::Close | Ask::Leave | Ask::On(false)) {
                again = None;
            }
            match (a, &mut now) {
                (Ask::On(x), _) => on = x,
                (Ask::Explorer, _) => hook = listen(hook),
                (Ask::Open(p), Some(s)) => match s.sub(&p) {
                    Some(rows) => say(Say::Sub(p, rows)),
                    None if s.alive() => crate::log(&format!("desktop menu: submenu {p:?} did not open")),
                    None => {}
                },
                (Ask::Choose(p, text), Some(s)) => {
                    if s.choose(&p, &text).is_none() {
                        // Better the menu of Windows than a click without an effect.
                        crate::log(&format!("desktop menu: row {p:?} not reached"));
                        s.show();
                        say(Say::Closed);
                        now = None;
                    }
                }
                (Ask::Close, Some(s)) => s.close(),
                (Ask::Leave, Some(s)) => {
                    s.go(&[]);
                    s.show();
                    now = None;
                }
                _ => {}
            }
            known = now.as_ref().and_then(|s| s.marked());
        }
        if again.is_none() && now.as_ref().is_some_and(|s| !s.alive()) {
            now = None;
            say(Say::Closed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(text: &str, more: bool) -> Row {
        Row { text: text.into(), more, ..Default::default() }
    }
    #[test]
    fn only_one_sorting() {
        let names = |v: Vec<Row>| v.into_iter().map(|r| r.text).collect::<Vec<_>>().join("|");
        let v = vec![row("Sort By", true), row("Zobraziť", true), row("Zoradiť podľa", true), row("Obnoviť", false), row("", false), row("Nové", true)];
        assert_eq!(names(without_twin(v.clone())), "Sort By|Zobraziť|Obnoviť||Nové");
        assert_eq!(names(without_twin(v[1..].to_vec())), "Zobraziť|Zoradiť podľa|Obnoviť||Nové");
        assert_eq!(names(without_twin(vec![v[0].clone(), v[1].clone()])), "Sort By|Zobraziť");
    }

    #[test]
    fn cuts_out_a_picture() {
        // One row of 30 pixels, a red square of 10 in front of the text.
        let mut s = Shot { w: 100, h: 34, px: [40, 40, 40, 0].repeat(3400) };
        let red = |s: &mut Shot, x: i32, y: i32| s.px[((y * 100 + x) * 4) as usize..][..3].copy_from_slice(&[0, 0, 255]);
        let r = RECT { left: 2, top: 2, right: 98, bottom: 32 };
        assert!(s.icon(r).is_none());
        for (x, y) in (0..10).flat_map(|y| (0..10).map(move |x| (x + 14, y + 12))) {
            red(&mut s, x, y);
        }
        let (w, h, px) = s.icon(r).unwrap();
        assert_eq!((w, h, &px[..4]), (10, 10, &[0, 0, 255, 255][..]));
        // A text that reaches in goes on right behind.
        s.px = [40, 40, 40, 0].repeat(3400);
        (0..10).flat_map(|y| (32..60).map(move |x| (x, y + 12))).for_each(|(x, y)| red(&mut s, x, y));
        assert!(s.icon(r).is_none());
    }

    static CHOSEN: Mutex<Vec<u32>> = Mutex::new(vec![]);
    /// Stands in for Explorer: fills its submenu only when it opens.
    unsafe extern "system" fn explorer(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        unsafe {
            if m == WM_INITMENUPOPUP && GetMenuItemCount(Some(HMENU(w.0 as _))) == 1 && GetMenuItemID(HMENU(w.0 as _), 0) == 20 {
                let s = HMENU(w.0 as _);
                let _ = AppendMenuW(s, MF_STRING, 21, w!("&Folder"));
                let _ = AppendMenuW(s, MF_STRING, 22, w!("Text"));
            }
            if m == WM_APP {
                let (menu, sub, other) = (CreatePopupMenu().unwrap(), CreatePopupMenu().unwrap(), CreatePopupMenu().unwrap());
                AppendMenuW(sub, MF_STRING | MF_GRAYED, 20, w!("Loading")).unwrap();
                AppendMenuW(other, MF_STRING, 30, w!("x")).unwrap();
                AppendMenuW(menu, MF_POPUP, other.0 as usize, w!("Sort By")).unwrap();
                AppendMenuW(menu, MF_STRING | MF_GRAYED, 2, w!("Paste")).unwrap();
                AppendMenuW(menu, MF_SEPARATOR, 0, None).unwrap();
                AppendMenuW(menu, MF_POPUP, sub.0 as usize, w!("New")).unwrap();
                AppendMenuW(menu, MF_STRING, 5, w!("Personalize")).unwrap();
                let dc = GetDC(None);
                let (mem, bmp) = (CreateCompatibleDC(Some(dc)), CreateCompatibleBitmap(dc, 16, 16));
                let old = SelectObject(mem, bmp.into());
                FillRect(mem, &RECT { left: 0, top: 0, right: 16, bottom: 16 }, CreateSolidBrush(COLORREF(0xff)));
                SelectObject(mem, old);
                SetMenuItemInfoW(menu, 4, true, &MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_BITMAP, hbmpItem: bmp, ..Default::default() }).unwrap();
                let n = TrackPopupMenu(menu, TPM_RETURNCMD, 100, 100, None, h, None);
                CHOSEN.lock().unwrap().push(n.0 as u32);
                return LRESULT(0);
            }
            DefWindowProcW(h, m, w, l)
        }
    }

    /// Needs a screen, so it runs only with `ULTRA_MENU_REAL=1`.
    #[test]
    fn reads_and_chooses() {
        let _one = crate::traymenu::SCREEN.lock().unwrap_or_else(|e| e.into_inner());
        if std::env::var_os("ULTRA_MENU_REAL").is_none() {
            return;
        }
        let (tx, rx) = channel();
        std::thread::spawn(move || unsafe {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(explorer), lpszClassName: w!("FakeExplorer"), ..Default::default() });
            let h = CreateWindowExW(Default::default(), w!("FakeExplorer"), None, WS_POPUP | WS_VISIBLE, 0, 0, 400, 400, None, None, None, None).unwrap();
            let _ = SetForegroundWindow(h);
            tx.send(h.0 as isize).unwrap();
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).0 > 0 {
                DispatchMessageW(&m);
            }
        });
        let h = HWND(rx.recv().unwrap() as _);
        let open = || {
            unsafe { PostMessageW(Some(h), WM_APP, WPARAM(0), LPARAM(0)) }.unwrap();
            for _ in 0..500 {
                if let Some(w) = windows_of(&[std::process::id()]).into_iter().map(|w| HWND(w as _)).find(|w| native(*w)) {
                    return Session::begin(w).unwrap();
                }
                std::thread::sleep(Duration::from_millis(4));
            }
            panic!("no menu");
        };
        let results = |n: usize| {
            wait(2000, || CHOSEN.lock().unwrap().len() >= n);
            CHOSEN.lock().unwrap().clone()
        };
        let (mut s, rows) = open();
        println!("{:?}", rows.iter().map(|r| (&r.text, r.more, r.off, r.icon.as_ref().map(|i| (i.0, i.1, i.2[..4].to_vec())))).collect::<Vec<_>>());
        assert_eq!(rows.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(), ["Sort By", "Paste", "", "New", "Personalize"]);
        // Wine leaves so little room that a picture and the text run together, see `cuts_out_a_picture`.
        assert!(rows[3].icon.is_none() && rows[3].more && rows[1].off);
        assert_eq!((s.at.left, s.at.top), (100, 100));
        let sub = s.sub(&[3]).unwrap();
        assert_eq!(sub.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(), ["Loading", "Folder", "Text"]);
        // The pointer goes to the other submenu and back.
        assert_eq!(s.sub(&[0]).unwrap().len(), 1);
        s.choose(&[3, 2], "Text").unwrap();
        assert_eq!(results(1), [22]);
        assert!(wait(500, || !s.alive()));
        let (mut s, _) = open();
        s.choose(&[4], "Personalize").unwrap();
        assert_eq!(results(2), [22, 5]);
        let (mut s, _) = open();
        s.sub(&[3]).unwrap();
        s.close();
        assert_eq!(results(3), [22, 5, 0]);
    }
}
