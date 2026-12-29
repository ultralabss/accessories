//! Tray icons of other programs.
//!
//! Programs hand their icons to whichever window of the class `Shell_TrayWnd` is found first.
//! A hidden window of ours takes that place, reads every message and passes it on to the real
//! taskbar, which therefore stays complete. The method and layout follow the MIT licensed
//! `systray-util` crate.
use std::sync::{
    atomic::{AtomicIsize, AtomicU32, Ordering},
    Mutex,
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::Imaging::*,
        System::{Com::*, DataExchange::COPYDATASTRUCT, LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
        UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Icon {
    pub hwnd: isize,
    pub uid: u32,
    pub guid: Option<u128>,
    pub callback: u32,
    pub version: u32,
    pub tip: String,
    pub hidden: bool,
    /// Width, height and premultiplied BGRA pixels.
    pub px: Option<(u32, u32, Vec<u8>)>,
    /// Changes with every new picture.
    pub rev: u32,
    /// Further icons of the same program with the same picture; this one stands for them all.
    pub also: Vec<Icon>,
}

static ICONS: Mutex<Vec<Icon>> = Mutex::new(vec![]);
static OWNER: AtomicIsize = AtomicIsize::new(0);
static NOTE: AtomicU32 = AtomicU32::new(0);
/// Programs give the badges for their taskbar button to us.
pub static TASKS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static THREAD: AtomicU32 = AtomicU32::new(0);

/// Icons Explorer keeps for itself; the bar shows its own volume, network and power.
const OWN: [u128; 4] = [0x7820ae73_23e3_4229_82c1_e41cb67d5b9c, 0x7820ae74_23e3_4229_82c1_e41cb67d5b9c, 0x7820ae75_23e3_4229_82c1_e41cb67d5b9c, 0x7820ae83_23e3_4229_82c1_e41cb67d5b9c];

/// The message as it arrives, handles always 32 bits wide.
#[derive(Debug, PartialEq, Default)]
struct Packet {
    op: u32,
    hwnd: u32,
    uid: u32,
    flags: u32,
    callback: u32,
    icon: u32,
    tip: String,
    state: u32,
    mask: u32,
    version: u32,
    guid: u128,
}

fn parse(b: &[u8]) -> Option<Packet> {
    let n = |at: usize| Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?));
    if n(0)? != 0x3475_3423 {
        return None;
    }
    // The structure starts after the signature and the operation.
    let d = 8;
    let size = n(d)? as usize;
    let has = |upto: usize| size >= upto && b.len() >= d + upto;
    let flags = n(d + 12)?;
    let chars = if has(280) { 128 } else { 64 };
    let tip: Vec<u16> = b.get(d + 24..d + 24 + chars * 2).unwrap_or(&[]).chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    let g = |at: usize, len: usize| b[d + at..d + at + len].iter().rev().fold(0u128, |a, x| a << 8 | *x as u128);
    let guid = if has(952) && flags & NIF_GUID.0 != 0 {
        g(936, 4) << 96 | g(940, 2) << 80 | g(942, 2) << 64 | b[d + 944..d + 952].iter().fold(0u128, |a, x| a << 8 | *x as u128)
    } else {
        0
    };
    Some(Packet {
        op: n(4)?,
        hwnd: n(d + 4)?,
        uid: n(d + 8)?,
        flags,
        callback: n(d + 16)?,
        icon: n(d + 20)?,
        tip: String::from_utf16_lossy(&tip),
        state: if has(288) { n(d + 280)? } else { 0 },
        mask: if has(288) { n(d + 284)? } else { 0 },
        version: if has(804) { n(d + 800)? } else { 0 },
        guid,
    })
}

/// Applies one message to the list; true when something visible changed.
fn apply(list: &mut Vec<Icon>, p: Packet, px: Option<(u32, u32, Vec<u8>)>) -> bool {
    let guid = (p.guid != 0).then_some(p.guid);
    let hwnd = p.hwnd as i32 as isize;
    if guid.is_some_and(|g| OWN.contains(&g)) {
        return false;
    }
    let at = list.iter().position(|i| match guid {
        Some(g) => i.guid == Some(g),
        None => i.hwnd == hwnd && i.uid == p.uid,
    });
    let op = NOTIFY_ICON_MESSAGE(p.op);
    if op == NIM_DELETE {
        return at.map(|i| list.remove(i)).is_some();
    }
    if op == NIM_SETVERSION {
        if let Some(i) = at {
            list[i].version = p.version;
        }
        return false;
    }
    if op != NIM_ADD && op != NIM_MODIFY {
        return false;
    }
    let i = match at {
        Some(i) => i,
        None => {
            list.push(Icon { guid, ..Default::default() });
            list.len() - 1
        }
    };
    let e = &mut list[i];
    let before = (e.tip.clone(), e.hidden, e.rev);
    // An icon known by its GUID may come back from another window.
    if hwnd != 0 {
        (e.hwnd, e.uid) = (hwnd, p.uid);
    }
    if p.flags & NIF_MESSAGE.0 != 0 {
        e.callback = p.callback;
    }
    if p.flags & NIF_TIP.0 != 0 {
        e.tip = p.tip;
    }
    if p.flags & NIF_STATE.0 != 0 && p.mask & NIS_HIDDEN.0 != 0 {
        e.hidden = p.state & NIS_HIDDEN.0 != 0;
    }
    if p.flags & NIF_ICON.0 != 0 && px.is_some() && px != e.px {
        e.px = px;
        e.rev += 1;
    }
    at.is_none() || before != (e.tip.clone(), e.hidden, e.rev)
}

/// Copies the picture now, because its owner may destroy it right after the call.
pub fn icon_pixels(icon: HICON) -> Result<(u32, u32, Vec<u8>)> {
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let conv = wic.CreateFormatConverter()?;
        conv.Initialize(&wic.CreateBitmapFromHICON(icon)?, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let (mut w, mut h) = (0, 0);
        conv.GetSize(&mut w, &mut h)?;
        let mut px = vec![0; (w * h * 4) as usize];
        conv.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
        Ok((w, h, px))
    }
}

fn notify() {
    let _ = unsafe { PostMessageW(Some(HWND(OWNER.load(Ordering::Relaxed) as _)), NOTE.load(Ordering::Relaxed), WPARAM(0), LPARAM(0)) };
}

extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let pass = || match crate::taskbar::real() {
            // Never wait forever for an Explorer that hangs.
            Some(t) => {
                let mut r = 0usize;
                SendMessageTimeoutW(t, m, w, l, SMTO_ABORTIFHUNG, 4000, Some(&mut r));
                LRESULT(r as _)
            }
            None => LRESULT(0),
        };
        match m {
            WM_TIMER => {
                crate::badge::offer(h, TASKS.load(Ordering::Relaxed));
                if !BELOW.load(Ordering::Relaxed) {
                    raise(h);
                }
                // Programs that ended without removing their icon.
                let mut list = ICONS.lock().unwrap();
                let n = list.len();
                list.retain(|i| IsWindow(Some(HWND(i.hwnd as _))).as_bool());
                if list.len() != n {
                    drop(list);
                    notify();
                }
                LRESULT(0)
            }
            WM_COPYDATA => {
                let Some(c) = (l.0 as *const COPYDATASTRUCT).as_ref().filter(|c| !c.lpData.is_null()) else { return LRESULT(0) };
                let b = std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize);
                if c.dwData == 1 {
                    if let Some(p) = parse(b) {
                        let op = NOTIFY_ICON_MESSAGE(p.op);
                        let px = (p.flags & NIF_ICON.0 != 0 && p.icon != 0).then(|| icon_pixels(HICON(p.icon as i32 as isize as _)).map_err(|e| crate::log(&format!("tray icon {}: {e}", p.uid))).ok()).flatten();
                        // Wine cannot read icons of other programs; a grey square stands in for tests.
                        let px = px.or_else(|| cfg!(feature = "shots").then(|| (16, 16, vec![180; 16 * 16 * 4])));
                        if apply(&mut ICONS.lock().unwrap(), p, px) {
                            notify();
                        }
                        let r = pass();
                        // Explorer refuses an icon it already has; its owner has to hear that all is well.
                        return if op == NIM_ADD || op == NIM_MODIFY { LRESULT(1) } else { r };
                    }
                }
                pass()
            }
            _ if m >= WM_USER => match crate::taskbar::real() {
                Some(t) => {
                    let _ = PostMessageW(Some(t), m, w, l);
                    LRESULT(0)
                }
                None => LRESULT(0),
            },
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}

/// The look-alike, and whether it lies below the real one for a moment.
static OURS: AtomicIsize = AtomicIsize::new(0);
static BELOW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn raise(h: HWND) {
    let _ = unsafe { SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
}
/// Lets a call find Windows' own taskbar first. Passed on by us, Explorer forgets our strips and
/// does not take new ones. Only for the thread of `aside`, one after the other.
pub fn directly<T>(call: impl FnOnce() -> T) -> T {
    let h = HWND(OURS.load(Ordering::Relaxed) as _);
    let Some(real) = crate::taskbar::real().filter(|_| !h.is_invalid()) else { return call() };
    BELOW.store(true, Ordering::Relaxed);
    let _ = unsafe { SetWindowPos(h, Some(real), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
    let r = call();
    BELOW.store(false, Ordering::Relaxed);
    raise(h);
    r
}

/// Starts listening; `msg` is posted to `owner` after every visible change.
/// `badge` when a program has changed its badge.
pub fn start(owner: HWND, msg: u32, badge: u32) {
    OWNER.store(owner.0 as isize, Ordering::Relaxed);
    NOTE.store(msg, Ordering::Relaxed);
    if THREAD.load(Ordering::Relaxed) != 0 {
        return;
    }
    // Its own thread, so a busy dock never blocks a program that changes its icon.
    std::thread::spawn(move || {
        let run = || -> Result<()> {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                THREAD.store(GetCurrentThreadId(), Ordering::Relaxed);
                let inst = GetModuleHandleW(None)?;
                let class = w!("Shell_TrayWnd");
                RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst.into(), lpszClassName: class, ..Default::default() });
                let h = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class, None, WS_POPUP, 0, 0, 0, 0, None, None, Some(inst.into()), None)?;
                raise(h);
                OURS.store(h.0 as isize, Ordering::Relaxed);
                SetTimer(Some(h), 1, 250, None);
                crate::badge::listen(OWNER.load(Ordering::Relaxed), badge);
                crate::badge::offer(h, TASKS.load(Ordering::Relaxed));
                // Well-behaved programs add their icon again after this, as after an Explorer restart.
                SendNotifyMessageW(HWND_BROADCAST, crate::taskbar_created(), WPARAM(0), LPARAM(0))?;
                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    DispatchMessageW(&msg);
                }
                OURS.store(0, Ordering::Relaxed);
                crate::badge::offer(h, false);
                let _ = DestroyWindow(h);
                crate::badge::close();
                Ok(())
            }
        };
        if let Err(e) = run() {
            crate::log(&format!("tray: {e}"));
        }
        THREAD.store(0, Ordering::Relaxed);
    });
}

pub fn stop() {
    let t = THREAD.load(Ordering::Relaxed);
    if t != 0 {
        let _ = unsafe { PostThreadMessageW(t, WM_QUIT, WPARAM(0), LPARAM(0)) };
    }
}

/// Windows' own icon for a microphone in use.
const MICROPHONE: u128 = 0x7820ae82_23e3_4229_82c1_e41cb67d5b9c;
/// What the island shows in place of icons: 1 the microphone, 2 a call in Discord.
static ELSEWHERE: AtomicU32 = AtomicU32::new(0);

/// Asks the island what it shows; true when that has changed. Without it all icons are here.
pub fn look_elsewhere() -> bool {
    let now = unsafe { FindWindowW(w!("UltraIslandInput"), None) }.map_or(0, |h| unsafe { GetPropW(h, w!("UltraAccessories.Microphone")) }.0 as usize as u32);
    ELSEWHERE.swap(now, Ordering::Relaxed) != now
}
fn is_elsewhere(i: &Icon, now: u32, owner: impl Fn(&Icon) -> String) -> bool {
    (now & 1 != 0 && i.guid == Some(MICROPHONE)) || (now & 2 != 0 && owner(i).starts_with("discord"))
}
/// File name of the program an icon belongs to.
pub fn owner(i: &Icon) -> String {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(HWND(i.hwnd as _), Some(&mut pid)) };
    crate::traymenu::name_of(pid)
}

/// The icons for the bar; `one` makes a single one of those that cannot be told apart.
pub fn icons(one: bool) -> Vec<Icon> {
    let now = ELSEWHERE.load(Ordering::Relaxed);
    let list = all().into_iter().filter(|i| !is_elsewhere(i, now, owner));
    if one { merge(list, file) } else { list.collect() }
}
/// The program of an icon, looked up once for every window.
fn file(i: &Icon) -> String {
    static KNOWN: Mutex<Vec<(isize, u32, String)>> = Mutex::new(vec![]);
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(HWND(i.hwnd as _), Some(&mut pid)) };
    let mut known = KNOWN.lock().unwrap();
    if let Some(k) = known.iter().find(|k| (k.0, k.1) == (i.hwnd, pid)) {
        return k.2.clone();
    }
    known.retain(|k| k.0 != i.hwnd && unsafe { IsWindow(Some(HWND(k.0 as _))) }.as_bool());
    let f = crate::traymenu::file_of(pid);
    known.push((i.hwnd, pid, f.clone()));
    f
}
/// The same program, or another one that came with it in its folder. Those that run programs of
/// others say nothing about whose icon it is.
fn akin(a: &str, b: &str) -> bool {
    let (da, na) = a.rsplit_once('\\').unwrap_or(("", a));
    let (db, nb) = b.rsplit_once('\\').unwrap_or(("", b));
    let host = |n: &str| ["java", "python", "rundll32", "explorer", "svchost", "dllhost", "powershell", "wscript", "node."].iter().any(|h| n.starts_with(h));
    !host(na) && !host(nb) && !na.is_empty() && (na == nb || (da == db && !da.is_empty() && !da.contains(r"\windows\")))
}
/// Whether two pictures look the same, also in different sizes.
fn alike(a: &Icon, b: &Icon) -> bool {
    const N: u32 = 8;
    let small = |i: &Icon| -> Option<Vec<i32>> {
        let (w, h, px) = i.px.as_ref().filter(|p| p.0 >= N && p.1 >= N)?;
        let mut v = vec![];
        for (y, x) in (0..N).flat_map(|y| (0..N).map(move |x| (y, x))) {
            let (x0, x1, y0, y1) = (x * w / N, (x + 1) * w / N, y * h / N, (y + 1) * h / N);
            for c in 0..4 {
                let sum: u32 = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (y * w + x) * 4 + c)).map(|at| px[at as usize] as u32).sum();
                v.push((sum / ((x1 - x0) * (y1 - y0))) as i32);
            }
        }
        v.iter().any(|c| *c > 0).then_some(v)
    };
    if a.px == b.px {
        return a.px.as_ref().is_some_and(|p| p.2.iter().any(|c| *c > 0));
    }
    let (Some(x), Some(y)) = (small(a), small(b)) else { return false };
    let far = x.iter().zip(&y).map(|(a, b)| (a - b).abs());
    // A dot for something new is small but strong.
    far.clone().max().unwrap_or(0) < 80 && far.sum::<i32>() < 12 * x.len() as i32
}
fn merge(list: impl Iterator<Item = Icon>, file: impl Fn(&Icon) -> String) -> Vec<Icon> {
    let mut out: Vec<Icon> = vec![];
    for i in list {
        match out.iter_mut().find(|o| alike(o, &i) && akin(&file(o), &file(&i))) {
            Some(o) => o.also.push(i),
            None => out.push(i),
        }
    }
    out
}
/// Also those the island stands in for.
pub fn all() -> Vec<Icon> {
    ICONS.lock().unwrap().iter().filter(|i| !i.hidden && i.px.is_some()).cloned().collect()
}

/// Message parameters a program expects for a mouse event on its icon.
fn params(i: &Icon, event: u32, at: (i32, i32)) -> (WPARAM, LPARAM) {
    if i.version >= 4 {
        (WPARAM((at.0 as u16 as usize) | (at.1 as u16 as usize) << 16), LPARAM((event as isize & 0xffff) | (i.uid as u16 as isize) << 16))
    } else {
        (WPARAM(i.uid as usize), LPARAM(event as isize))
    }
}

pub fn click(i: &Icon, right: bool, double: bool) {
    unsafe {
        let h = HWND(i.hwnd as _);
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        // Lets the program bring its menu or window to the front.
        let _ = AllowSetForegroundWindow(pid);
        let mut at = POINT::default();
        let _ = GetCursorPos(&mut at);
        let events: &[u32] = match (right, double) {
            (true, _) if i.version >= 3 => &[WM_RBUTTONDOWN, WM_RBUTTONUP, WM_CONTEXTMENU],
            (true, _) => &[WM_RBUTTONDOWN, WM_RBUTTONUP],
            (_, true) => &[WM_LBUTTONDBLCLK, WM_LBUTTONUP],
            _ if i.version >= 3 => &[WM_LBUTTONDOWN, WM_LBUTTONUP, NIN_SELECT],
            _ => &[WM_LBUTTONDOWN, WM_LBUTTONUP],
        };
        for e in events {
            let (w, l) = params(i, *e, (at.x, at.y));
            let _ = SendNotifyMessageW(h, i.callback, w, l);
        }
    }
}

/// A whole double click: some programs open with one, some with two.
pub fn open(i: &Icon) {
    click(i, false, false);
    click(i, false, true);
}

/// Presses a key combination, for the parts of Windows that open only that way.
pub fn keys(combo: &[VIRTUAL_KEY]) {
    let key = |k: VIRTUAL_KEY, up: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, ..Default::default() } } };
    let all: Vec<INPUT> = combo.iter().map(|k| key(*k, false)).chain(combo.iter().rev().map(|k| key(*k, true))).collect();
    unsafe { SendInput(&all, size_of::<INPUT>() as i32) };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packet(op: u32, flags: u32, uid: u32, tip: &str, guid: Option<[u8; 16]>) -> Vec<u8> {
        let mut b = vec![0u8; 8 + 956];
        let mut put = |at: usize, v: u32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        put(0, 0x34753423);
        put(4, op);
        put(8, 956);
        put(12, 0x00A1_0204);
        put(16, uid);
        put(20, flags);
        put(24, 0x8001);
        put(8 + 800, 4);
        for (i, c) in tip.encode_utf16().enumerate() {
            b[32 + i * 2..34 + i * 2].copy_from_slice(&c.to_le_bytes());
        }
        if let Some(g) = guid {
            b[8 + 936..8 + 952].copy_from_slice(&g);
        }
        b
    }

    #[test]
    fn follows_an_icon_through_its_life() {
        let mut list = vec![];
        let px = |v| Some((1, 1, vec![v; 4]));
        let all = (NIF_MESSAGE | NIF_ICON | NIF_TIP).0;
        assert!(apply(&mut list, parse(&packet(NIM_ADD.0, all, 7, "Hlasitosť", None)).unwrap(), px(1)));
        assert_eq!((list[0].tip.as_str(), list[0].callback, list[0].hwnd), ("Hlasitosť", 0x8001, 0xA10204));
        // The same picture and text again are no change.
        assert!(!apply(&mut list, parse(&packet(NIM_MODIFY.0, all, 7, "Hlasitosť", None)).unwrap(), px(1)));
        apply(&mut list, parse(&packet(NIM_SETVERSION.0, 0, 7, "", None)).unwrap(), None);
        assert_eq!(list[0].version, 4);
        assert_eq!(params(&list[0], WM_RBUTTONUP, (300, 20)), (WPARAM(300 | 20 << 16), LPARAM(0x0205 | 7 << 16)));
        assert!(apply(&mut list, parse(&packet(NIM_DELETE.0, 0, 7, "", None)).unwrap(), None));
        assert!(list.is_empty());
    }

    #[test]
    fn the_island_stands_in_only_while_it_shows() {
        let mic = Icon { guid: Some(MICROPHONE), ..Default::default() };
        let of = |i: &Icon, now, name: &str| is_elsewhere(i, now, |_| name.into());
        assert!(!of(&mic, 0, "explorer.exe") && of(&mic, 1, "explorer.exe") && !of(&mic, 2, "explorer.exe"));
        let chat = Icon::default();
        assert!(!of(&chat, 1, "discord.exe") && of(&chat, 3, "discord.exe") && !of(&chat, 3, "steam.exe"));
    }

    #[test]
    fn makes_one_of_two_that_look_the_same() {
        let pic = |side: u32, f: &dyn Fn(u32, u32) -> u8| Some((side, side, (0..side * side).flat_map(|n| [f(n % side * 32 / side, n / side * 32 / side); 4]).collect::<Vec<_>>()));
        let ring = |x: u32, y: u32| if (x as i32 - 16).pow(2) + (y as i32 - 16).pow(2) < 150 { 230 } else { 0 };
        let dot = |x: u32, y: u32| if x > 22 && y > 22 { 255 } else { ring(x, y) };
        let icon = |uid, px| Icon { hwnd: uid as isize, uid, px, ..Default::default() };
        let list = [icon(1, pic(32, &ring)), icon(2, pic(16, &ring)), icon(3, pic(32, &dot)), icon(4, pic(32, &ring)), icon(5, pic(32, &ring)), icon(6, pic(32, &|_, _| 0)), icon(7, pic(32, &|_, _| 0))];
        let file = |i: &Icon| [r"c:\apps\chat\chat.exe", r"c:\apps\chat\chat.exe", r"c:\apps\chat\chat.exe", r"c:\apps\chat\helper.exe", r"c:\apps\other\other.exe", "blank.exe", "blank.exe"][i.uid as usize - 1].to_string();
        let out = merge(list.into_iter(), file);
        assert_eq!(out.iter().map(|i| (i.uid, i.also.iter().map(|a| a.uid).collect())).collect::<Vec<_>>(), [(1, vec![2, 4]), (3, vec![]), (5, vec![]), (6, vec![]), (7, vec![])]);
        assert!(!akin(r"c:\java\bin\javaw.exe", r"c:\java\bin\javaw.exe") && !akin("", ""));
        assert!(!akin(r"c:\windows\system32\a.exe", r"c:\windows\system32\b.exe"));
    }

    #[test]
    fn leaves_out_the_icons_of_explorer() {
        // {7820AE73-23E3-4229-82C1-E41CB67D5B9C} as it lies in memory.
        let volume = [0x73, 0xae, 0x20, 0x78, 0xe3, 0x23, 0x29, 0x42, 0x82, 0xc1, 0xe4, 0x1c, 0xb6, 0x7d, 0x5b, 0x9c];
        let p = parse(&packet(NIM_ADD.0, NIF_GUID.0, 0, "", Some(volume))).unwrap();
        assert_eq!(p.guid, OWN[0]);
        let mut list = vec![];
        assert!(!apply(&mut list, p, None) && list.is_empty());
        assert_eq!(parse(&[0; 40]), None);
        assert_eq!(parse(&[]), None);
    }
}
