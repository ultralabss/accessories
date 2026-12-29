//! Which windows are concerned, and where their own buttons are.
//!
//! Windows asks every window what lies at a point (`WM_NCHITTEST`), also the ones that draw their
//! title bar themselves, because the snap menu depends on it. The same question finds the buttons
//! here. Programs that do not answer it keep what they have.
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{LibraryLoader::*, Threading::*},
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
};

pub const CLOSE: usize = 0;
pub const MIN: usize = 1;
pub const MAX: usize = 2;

/// Where the old buttons are; pixels, measured from the upper right corner of the window.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    /// A title bar drawn by Windows, with nothing in it but the icon and the title.
    pub plain: bool,
    pub left: i32,
    pub right: i32,
    pub height: i32,
    /// Close, minimize, maximize.
    pub has: [bool; 3],
}

pub fn class(h: HWND) -> String {
    let mut b = [0u16; 128];
    let n = unsafe { GetClassNameW(h, &mut b) }.max(0) as usize;
    String::from_utf16_lossy(&b[..n])
}
pub fn title(h: HWND) -> String {
    let mut b = [0u16; 256];
    let n = unsafe { GetWindowTextW(h, &mut b) }.max(0) as usize;
    String::from_utf16_lossy(&b[..n])
}
pub fn style(h: HWND) -> u32 {
    unsafe { GetWindowLongW(h, GWL_STYLE) as u32 }
}

/// The visible part of a window, without its invisible resize borders and what hangs over the screen.
pub fn frame(h: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe {
        if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).is_err() || r == RECT::default() {
            let _ = GetWindowRect(h, &mut r);
        }
        if IsZoomed(h).as_bool() {
            let w = monitor(h).rcWork;
            r = RECT { left: r.left.max(w.left), top: r.top.max(w.top), right: r.right.min(w.right), bottom: r.bottom.min(w.bottom) };
        }
    }
    r
}
pub fn monitor(h: HWND) -> MONITORINFO {
    let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m) };
    m
}
pub fn scale(h: HWND) -> f32 {
    let (mut x, mut y) = (96, 96);
    let _ = unsafe { GetDpiForMonitor(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), MDT_EFFECTIVE_DPI, &mut x, &mut y) };
    x as f32 / 96.0
}

/// Snapped to a half or a corner of the screen. Not every version has the question.
pub fn arranged(h: HWND) -> bool {
    type F = unsafe extern "system" fn(HWND) -> BOOL;
    static ASK: std::sync::OnceLock<Option<F>> = std::sync::OnceLock::new();
    let f = ASK.get_or_init(|| unsafe { GetProcAddress(GetModuleHandleW(w!("user32.dll")).ok()?, s!("IsWindowArranged")).map(|p| std::mem::transmute::<_, F>(p)) });
    f.is_some_and(|f| unsafe { f(h) }.as_bool())
}

/// Fills its monitor and is not merely maximized: a game, a video, a presentation.
pub fn fills(h: HWND) -> bool {
    unsafe {
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r).is_err() || IsIconic(h).as_bool() || matches!(class(h).as_str(), "Progman" | "WorkerW") {
            return false;
        }
        let m = monitor(h).rcMonitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom && !(style(h) & WS_CAPTION.0 == WS_CAPTION.0 && IsZoomed(h).as_bool())
    }
}

/// Cheap test for an ordinary window of a program.
pub fn concerned(h: HWND) -> bool {
    unsafe {
        let (s, ex) = (style(h), GetWindowLongW(h, GWL_EXSTYLE) as u32);
        if s & WS_VISIBLE.0 == 0 || s & (WS_CHILD | WS_MINIMIZE).0 != 0 || ex & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT).0 != 0 {
            return false;
        }
        if s & WS_CAPTION.0 != WS_CAPTION.0 && (s & WS_THICKFRAME.0 == 0 || GetWindowTextLengthW(h) == 0) {
            return false;
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
        let r = frame(h);
        cloaked == 0 && r.right - r.left > 120 && r.bottom - r.top > 60 && !fills(h)
    }
}

/// Games stay untouched even in a window: no message is ever sent to them.
pub fn game(h: HWND) -> bool {
    if matches!(class(h).as_str(), "UnrealWindow" | "UnityWndClass" | "SDL_app" | "GLFW30" | "Valve001" | "RiotWindowClass") {
        return true;
    }
    unsafe {
        let (mut pid, mut b, mut n) = (0, [0u16; 512], 512);
        GetWindowThreadProcessId(h, Some(&mut pid));
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(p);
        ok && game_path(&String::from_utf16_lossy(&b[..n as usize]))
    }
}
fn game_path(p: &str) -> bool {
    let p = p.to_lowercase();
    ["\\riot games\\", "\\riot vanguard\\", "\\steamapps\\common\\"].iter().any(|d| p.contains(d))
}

/// Asks one window what is at a point of the screen.
fn hit(h: HWND, x: i32, y: i32) -> Option<u32> {
    let l = LPARAM(((y as u16 as u32) << 16 | x as u16 as u32) as isize);
    let mut r = 0usize;
    // An answer takes microseconds; a program that is busy is asked again later.
    let ok = unsafe { SendMessageTimeoutW(h, WM_NCHITTEST, WPARAM(0), l, SMTO_ABORTIFHUNG, 40, Some(&mut r)) };
    (ok.0 != 0).then_some(r as u32)
}
fn button(code: u32) -> Option<usize> {
    match code {
        HTCLOSE => Some(CLOSE),
        HTMINBUTTON => Some(MIN),
        HTMAXBUTTON => Some(MAX),
        _ => None,
    }
}

unsafe extern "system" fn child(h: HWND, l: LPARAM) -> BOOL {
    let list = unsafe { &mut *(l.0 as *mut Vec<HWND>) };
    list.push(h);
    (list.len() < 400).into()
}

/// Finds the buttons; `None` when the window does not tell or is busy.
pub fn look(h: HWND, s: f32) -> Option<Look> {
    if unsafe { GetWindowLongW(h, GWL_EXSTYLE) } as u32 & WS_EX_LAYOUTRTL.0 != 0 {
        return None;
    }
    let r = frame(h);
    hit(h, r.right - 1, r.top + 1)?;
    let direct = |p: POINT| p;
    // Older programs that Windows enlarges may expect their own, smaller coordinates.
    let own = |mut p: POINT| {
        let _ = unsafe { PhysicalToLogicalPointForPerMonitorDPI(Some(h), &mut p) };
        p
    };
    let enlarged = (unsafe { GetDpiForWindow(h) } as f32 / 96.0 - s).abs() > 0.01;
    find(h, r, s, &direct).or_else(|| enlarged.then(|| find(h, r, s, &own)).flatten()).or_else(|| {
        // The title bar may be a window of its own inside.
        let (x, y) = (r.right - (20.0 * s) as i32, r.top + (12.0 * s) as i32);
        let mut list: Vec<HWND> = vec![];
        let _ = unsafe { EnumChildWindows(Some(h), Some(child), LPARAM(&mut list as *mut _ as _)) };
        list.retain(|c| unsafe {
            let mut q = RECT::default();
            IsWindowVisible(*c).as_bool() && GetWindowRect(*c, &mut q).is_ok() && q.left <= x && x < q.right && q.top <= y && y < q.bottom
        });
        list.into_iter().take(12).find_map(|c| find(c, r, s, &direct)).map(|l| Look { plain: false, ..l })
    })
}

fn find(h: HWND, r: RECT, s: f32, at: &dyn Fn(POINT) -> POINT) -> Option<Look> {
    let ask = |x: i32, y: i32| {
        let p = at(POINT { x, y });
        hit(h, p.x, p.y)
    };
    let client = unsafe {
        let mut p = POINT::default();
        let _ = ClientToScreen(h, &mut p);
        p.y - r.top
    };
    search(r, s, client, &ask)
}

fn search(r: RECT, s: f32, client: i32, ask: &dyn Fn(i32, i32) -> Option<u32>) -> Option<Look> {
    let (y, step) = (r.top + (12.0 * s) as i32, (5.0 * s) as i32);
    let (mut has, mut left, mut right, mut close) = ([false; 3], 0, 0, 0);
    let mut x = r.right - 1;
    while x > r.left && x > r.right - (260.0 * s) as i32 {
        match button(ask(x, y)?) {
            Some(b) => {
                if right == 0 {
                    right = x + 1;
                }
                if b == CLOSE {
                    close = x;
                }
                (has[b], left) = (true, x);
            }
            // A thin gap between buttons is not the end.
            None if right != 0 && left - x > (12.0 * s) as i32 => break,
            None if right == 0 && r.right - x > (40.0 * s) as i32 => return None,
            None => {}
        }
        x -= step;
    }
    if !has[CLOSE] {
        return None;
    }
    while left > r.left && button(ask(left - 1, y)?).is_some() {
        left -= 1;
    }
    // In a dialog the button is small; everything else reaches the side.
    while right < r.right && button(ask(right, y)?).is_some() {
        right += 1;
    }
    let mut bottom = y;
    while bottom < r.top + (64.0 * s) as i32 && ask(close, bottom + 1)? == HTCLOSE {
        bottom += 1;
    }
    let mut height = bottom + 1 - r.top;
    if height < (14.0 * s) as i32 {
        return None;
    }
    // The title bar belongs to Windows when the program's own area begins below it and nothing
    // in it is anything but a handle to drag.
    let mut plain = client >= (20.0 * s) as i32;
    for i in 1..8 {
        let x = r.left + (left - r.left) * i / 8;
        plain = plain && matches!(ask(x, y)?, HTCAPTION | HTSYSMENU);
    }
    plain = plain && left - r.left > (90.0 * s) as i32;
    if plain {
        let x = left - 2;
        let mut b = y;
        while b < r.top + (64.0 * s) as i32 && ask(x, b + 1)? == HTCAPTION {
            b += 1;
        }
        height = height.max(b + 1 - r.top);
    }
    Some(Look { plain, left: r.right - left, right: r.right - right, height, has })
}

#[cfg(test)]
mod tests {
    use super::*;
    const R: RECT = RECT { left: 100, top: 50, right: 1100, bottom: 800 };

    /// Buttons of 46 × 30 at the right, as Windows draws them.
    fn bar(x: i32, y: i32, rest: u32) -> u32 {
        match (R.right - 1 - x) / 46 {
            _ if y >= R.top + 30 => HTCLIENT,
            0 => HTCLOSE,
            1 => HTMAXBUTTON,
            2 => HTMINBUTTON,
            _ => rest,
        }
    }

    #[test]
    fn windows_title_bar() {
        let l = search(R, 1.0, 31, &|x, y| Some(bar(x, y, HTCAPTION)));
        assert_eq!(l, Some(Look { plain: true, left: 138, right: 0, height: 30, has: [true; 3] }));
    }
    #[test]
    fn own_title_bar_with_tabs() {
        let l = search(R, 1.0, 0, &|x, y| Some(bar(x, y, if x < 500 { HTCLIENT } else { HTCAPTION }))).unwrap();
        assert!(!l.plain && l.left == 138);
    }
    #[test]
    fn silent_or_busy() {
        assert_eq!(search(R, 1.0, 0, &|_, _| Some(HTCLIENT)), None);
        assert_eq!(search(R, 1.0, 0, &|_, _| None), None);
        // A program that Windows enlarges, asked with the wrong coordinates.
        assert_eq!(search(R, 1.0, 31, &|x, y| Some(bar(x + 100, y, HTCAPTION))), None);
    }
    #[test]
    fn games() {
        assert!(game_path(r"C:\Riot Games\VALORANT\live\VALORANT.exe") && !game_path(r"C:\Windows\explorer.exe"));
    }
}
