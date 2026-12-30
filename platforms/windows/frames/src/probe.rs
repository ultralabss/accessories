//! Which windows are concerned, and where their own buttons are.
//!
//! Windows asks every window what lies at a point (`WM_NCHITTEST`), also the ones that draw their
//! title bar themselves, because the snap menu depends on it. The same question finds the buttons
//! here. Programs that do not answer it keep what they have.
use crate::paint::{self, Rgb};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        Storage::Xps::*,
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
    /// Found by their looks, because the program does not tell.
    pub drawn: bool,
    /// In a title bar of the program's own: how much of its left side our buttons may take.
    pub room: Option<i32>,
    /// There is something on the left side that must not be covered.
    pub tabs: bool,
    /// What has to be painted over there: left, top, right, bottom.
    pub fill: Option<[i32; 4]>,
    /// An empty column there that shows the colour of the title bar.
    pub clear: Option<i32>,
    /// The icons there from first to last, when they can move aside for our buttons.
    pub icons: Option<(i32, i32)>,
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
            // One that was moved down for our title bar still has its invisible border at the top.
            let top = if r.top > w.top { r.top + (w.left - r.left).max(0) } else { w.top };
            r = RECT { left: r.left.max(w.left), top, right: r.right.min(w.right), bottom: r.bottom.min(w.bottom) };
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

/// Windows 11 rounds ordinary windows itself. In Windows 10 they are square and cannot be asked to change.
pub fn rounds() -> bool {
    windows_version::OsVersion::current().build >= 22000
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
    // Steam's own windows are made with a library for games.
    if matches!(program(h).to_lowercase().as_str(), "steam.exe" | "steamwebhelper.exe") {
        return false;
    }
    if matches!(class(h).as_str(), "UnrealWindow" | "UnityWndClass" | "SDL_app" | "GLFW30" | "Valve001" | "RiotWindowClass") {
        return true;
    }
    game_path(&path(h))
}
fn path(h: HWND) -> String {
    unsafe {
        let (mut pid, mut b, mut n) = (0, [0u16; 512], 512);
        GetWindowThreadProcessId(h, Some(&mut pid));
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(p);
        if ok { String::from_utf16_lossy(&b[..n as usize]) } else { String::new() }
    }
}
/// Our own settings window draws the same buttons itself.
pub fn ours(h: HWND) -> bool {
    std::env::current_exe().is_ok_and(|e| e.to_string_lossy().eq_ignore_ascii_case(&path(h)))
}
/// Name of the program's file, for the log.
pub fn program(h: HWND) -> String {
    path(h).rsplit('\\').next().unwrap_or_default().into()
}
fn game_path(p: &str) -> bool {
    let p = p.to_lowercase();
    ["\\riot games\\", "\\riot vanguard\\", "\\steamapps\\common\\"].iter().any(|d| p.contains(d))
}

/// The program did not answer in time; that says nothing about its buttons.
#[derive(Debug, PartialEq)]
pub struct Busy;
type Asked<T> = std::result::Result<T, Busy>;

/// Asks one window what is at a point of the screen.
pub fn hit(h: HWND, x: i32, y: i32) -> Asked<u32> {
    let l = LPARAM(((y as u16 as u32) << 16 | x as u16 as u32) as isize);
    let mut r = 0usize;
    // An answer takes microseconds; a program that is busy is asked again later.
    let ok = unsafe { SendMessageTimeoutW(h, WM_NCHITTEST, WPARAM(0), l, SMTO_ABORTIFHUNG, 40, Some(&mut r)) };
    if ok.0 != 0 { Ok(r as u32) } else { Err(Busy) }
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

/// Finds the buttons; `None` when the window does not tell.
pub fn look(h: HWND, s: f32) -> Asked<Option<Look>> {
    if unsafe { GetWindowLongW(h, GWL_EXSTYLE) } as u32 & WS_EX_LAYOUTRTL.0 != 0 {
        return Ok(None);
    }
    let r = frame(h);
    hit(h, r.right - 1, r.top + 1)?;
    let direct = |p: POINT| p;
    if let Some(l) = find(h, r, s, &direct)? {
        return Ok(Some(l));
    }
    if (unsafe { GetDpiForWindow(h) } as f32 / 96.0 - s).abs() > 0.01 {
        // Older programs that Windows enlarges may expect their own, smaller coordinates.
        let own = |mut p: POINT| {
            let _ = unsafe { PhysicalToLogicalPointForPerMonitorDPI(Some(h), &mut p) };
            p
        };
        if let Some(l) = find(h, r, s, &own)? {
            return Ok(Some(l));
        }
    }
    // The title bar may be a window of its own inside, as in File Explorer.
    let (x, y) = (r.right - (20.0 * s) as i32, r.top + (12.0 * s) as i32);
    let mut list: Vec<HWND> = vec![];
    let _ = unsafe { EnumChildWindows(Some(h), Some(child), LPARAM(&mut list as *mut _ as _)) };
    list.retain(|c| unsafe {
        let mut q = RECT::default();
        IsWindowVisible(*c).as_bool() && GetWindowRect(*c, &mut q).is_ok() && q.left <= x && x < q.right && q.top <= y && y < q.bottom
    });
    for c in list.into_iter().take(12) {
        if let Some(l) = find(c, r, s, &direct)? {
            return Ok(Some(Look { plain: false, ..l }));
        }
    }
    Ok(seen(h, r, s))
}

/// The left side of a program's own title bar.
#[derive(Clone, PartialEq, Debug)]
pub struct Side {
    /// How much of it may be covered.
    pub room: Option<i32>,
    pub fill: Option<[i32; 4]>,
    pub clear: Option<i32>,
    /// A few icons with enough empty space behind them to move right by `need`, each from left to right.
    pub icons: Vec<(i32, i32)>,
}

/// The upper left part of a window as it is under everything that lies on it. None if it gives no picture.
pub fn print(h: HWND, w: i32, n: i32) -> Option<paint::Pic> {
    unsafe {
        let (mut win, f) = (RECT::default(), frame(h));
        GetWindowRect(h, &mut win).ok()?;
        // Nobody answering would hold us up.
        if IsHungAppWindow(h).as_bool() || SendMessageTimeoutW(h, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 40, None).0 == 0 {
            return None;
        }
        let (dx, dy) = ((f.left - win.left).max(0), (f.top - win.top).max(0));
        let (bmp, bits) = paint::dib(w + dx, n + dy)?;
        let dc = CreateCompatibleDC(None);
        let old = SelectObject(dc, bmp.into());
        // With what the graphics card has drawn.
        let ok = PrintWindow(h, dc, PRINT_WINDOW_FLAGS(2)).as_bool();
        // Wine gives an empty one.
        #[cfg(feature = "poll")]
        let ok = {
            let from = GetWindowDC(Some(h));
            let done = BitBlt(dc, 0, 0, w + dx, n + dy, Some(from), 0, 0, SRCCOPY).is_ok();
            ReleaseDC(Some(h), from);
            ok || done
        };
        let _ = GdiFlush();
        let all = std::slice::from_raw_parts(bits, ((w + dx) * (n + dy)) as usize);
        let px: Vec<u32> = (0..n * w).map(|i| all[((i / w + dy) * (w + dx) + i % w + dx) as usize] | 0xff << 24).collect();
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bmp.into());
        (ok && px.iter().any(|p| *p != px[0])).then_some(paint::Pic { w, h: n, px })
    }
}

/// Looks at the left side of a title bar, where our buttons need `need` dips. Programs with a title bar of
/// their own have menus and tabs there, and covering those would take them away from the user. An empty
/// place or a mere icon and title may go. With `screen` nothing of ours lies there yet.
pub fn side(h: HWND, s: f32, height: i32, need: f32, screen: bool) -> Asked<Side> {
    let r = frame(h);
    let (w, cell) = (((r.right - r.left) / 2).min((300.0 * s) as i32), (8.0 * s) as i32);
    let uncovered = |x: i32, y: i32| unsafe { GetAncestor(WindowFromPoint(POINT { x: r.left + x, y: r.top + y }), GA_ROOT) == h };
    let zone = (need * s) as i32;
    let px = match print(h, w, height) {
        Some(p) => p.rgb(),
        None if screen && [(3, height / 2), (zone / 2, 4), (zone, height - 4)].iter().all(|(x, y)| uncovered(*x, *y)) => paint::screen(r.left, r.top, w, height).ok_or(Busy)?,
        None => return Err(Busy),
    };
    // Beside the rounded corner, the border and the line under the bar.
    let edge = (4.0 * s) as i32;
    let bg = paint::main_colour(&px[(edge * w) as usize..((height - edge).max(edge + 1) * w) as usize]).ok_or(Busy)?;
    let used = |x: i32, y: i32| px[(y * w + x) as usize].iter().zip(bg).any(|(a, b)| a.abs_diff(b) >= 24);
    let empty = |x: i32| (x.max(edge)..(x + cell).min(w)).all(|x| (edge..height - edge).all(|y| !used(x, y)));
    // The part that drags the window does nothing else.
    let handle = |x: i32| -> Asked<bool> {
        for y in [height / 3, height * 2 / 3] {
            if !matches!(hit(h, r.left + x + cell / 2, r.top + y)?, HTCAPTION | HTSYSMENU) {
                return Ok(false);
            }
        }
        Ok(true)
    };
    // A wide tab is a plain area too. Programs that tell where they can be dragged tell it apart from an empty place.
    let mut tells = false;
    for i in 1..12 {
        tells |= hit(h, r.left + (r.right - r.left) * i / 12, r.top + height / 2)? == HTCAPTION;
    }
    let looks = &empty;
    let empty = |x: i32| looks(x) && (!tells || matches!(handle(x), Ok(true)));
    let room = free(zone, w, cell, &empty, &handle)?;
    let columns: Vec<Option<(i32, i32)>> = (0..w).map(|x| {
        let mut rows = (edge..height - edge).filter(|y| x >= edge && used(x, *y));
        rows.next().map(|a| (a, rows.next_back().unwrap_or(a)))
    }).collect();
    let icons = if room.is_none() { icons(&columns, s, zone) } else { vec![] };
    let most = room.or(icons.last().map(|i| i.1 + 1)).unwrap_or(0);
    let seen = || columns[..most.clamp(0, w) as usize].iter().enumerate().filter_map(|(x, c)| c.map(|c| (x as i32, c)));
    let fill = seen().next().map(|(first, _)| {
        let rows = seen().fold((height, 0), |o, (_, c)| (o.0.min(c.0), o.1.max(c.1)));
        [first - 2, (rows.0 - 2).max(1), (seen().next_back().map_or(first, |l| l.0) + 3).min(most + 2), (rows.1 + 3).min(height)]
    });
    // Before the first or behind the last.
    let clear = match fill {
        None => Some(edge + 2),
        Some(f) if f[0] - 2 > edge => Some(f[0] - 2),
        Some(f) => (icons.is_empty() && f[2] + 2 < w && columns[f[2] as usize + 2].is_none()).then_some(f[2] + 2),
    };
    Ok(Side { room, fill, clear, icons })
}
/// Icons at the left end that can move behind `zone`: small ones, few, and nothing where they would lie then.
fn icons(columns: &[Option<(i32, i32)>], s: f32, zone: i32) -> Vec<(i32, i32)> {
    let d = |v: f32| (v * s) as i32;
    let mut list: Vec<(i32, i32)> = vec![];
    let gap = |first: i32| crate::app::aside(first, s, zone) + d(crate::shift::PAD) + d(3.0);
    for x in (0..columns.len() as i32).filter(|x| columns[*x as usize].is_some()) {
        let first = list.first().map_or(0, |i| i.0);
        match list.last_mut() {
            Some(l) if x - l.1 <= d(6.0) => l.1 = x,
            // Enough space for all of them.
            Some(l) if x - l.1 > gap(first) => break,
            _ => list.push((x, x)),
        }
    }
    let Some((first, last)) = list.first().zip(list.last()).map(|(a, b)| (a.0, b.1)) else { return vec![] };
    let small = |i: &(i32, i32)| {
        let rows = columns[i.0 as usize..=i.1 as usize].iter().flatten().fold((i32::MAX, 0), |o, c| (o.0.min(c.0), o.1.max(c.1)));
        i.1 - i.0 < d(30.0) && rows.1 - rows.0 < d(30.0)
    };
    let end = last + gap(first);
    if first >= d(8.0) && last <= d(200.0) && end < columns.len() as i32 && list.iter().all(small) { list } else { vec![] }
}
fn free(need: i32, most: i32, cell: i32, empty: &dyn Fn(i32) -> bool, handle: &dyn Fn(i32) -> Asked<bool>) -> Asked<Option<i32>> {
    let mut x = 0;
    while x < need {
        if !empty(x) && !handle(x)? {
            return Ok(None);
        }
        x += cell;
    }
    // A title is not cut in the middle.
    while x + cell <= most && !(empty(x - cell) && empty(x)) {
        if !empty(x) && !handle(x)? {
            break;
        }
        x += cell;
    }
    Ok((x <= most).then_some(x.max(need)))
}

/// Whether the corner with the buttons is in sight.
pub fn in_sight(h: HWND, s: f32) -> bool {
    let r = frame(h);
    unsafe { GetAncestor(WindowFromPoint(POINT { x: r.right - (20.0 * s) as i32, y: r.top + (12.0 * s) as i32 }), GA_ROOT) == h }
}

/// Programs such as Discord and Razer Synapse draw their buttons as part of a web page and tell
/// nobody. Theirs are found in the picture on the screen.
fn seen(h: HWND, r: RECT, s: f32) -> Option<Look> {
    let (w, n) = (((170.0 * s) as i32).min(r.right - r.left), (44.0 * s) as i32);
    let uncovered = |x: i32, y: i32| unsafe { GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT) == h };
    if ![(2, 2), (2, n - 1), (w / 2, n / 2), (w - 1, 2), (w - 1, n - 1)].iter().all(|(x, y)| uncovered(r.right - x, r.top + y)) {
        return None;
    }
    symbols(&paint::screen(r.right - w, r.top, w, n)?, w, n, s)
}

/// Looks for a cross, a square and a flat line, evenly spaced from the right side.
fn symbols(px: &[Rgb], w: i32, n: i32, s: f32) -> Option<Look> {
    // The border of the window and the line under a title bar are no symbols.
    let edge = (3.0 * s) as i32;
    let bg = paint::main_colour(&px[(edge * w) as usize..(n / 2 * w) as usize])?;
    let ink = |x: i32, y: i32| px[(y * w + x) as usize].iter().zip(bg).map(|(a, b)| a.abs_diff(b) as i32).sum::<i32>() > 60;
    let bottom = (32.0 * s) as i32;
    let filled = |x: i32| (edge..bottom).any(|y| ink(x, y));
    let mut found: Vec<[f32; 4]> = vec![];
    let mut x = w - 1 - edge;
    while x > 0 && found.len() < 3 {
        if !filled(x) {
            x -= 1;
            continue;
        }
        let right = x;
        let mut gap = 0;
        while x > 0 && gap <= (3.0 * s) as i32 {
            gap = if filled(x) { 0 } else { gap + 1 };
            x -= 1;
        }
        let left = x + 1 + gap;
        let rows: Vec<i32> = (edge..bottom).filter(|y| (left..=right).any(|x| ink(x, *y))).collect();
        found.push([(left + right) as f32 / 2.0 / s, (right - left + 1) as f32 / s, (rows[0] + rows[rows.len() - 1]) as f32 / 2.0 / s, (rows[rows.len() - 1] - rows[0] + 1) as f32 / s]);
    }
    let like = |a: f32, b: f32, by: f32| (a - b).abs() <= by;
    let boxy = |c: [f32; 4]| (6.0..=16.0).contains(&c[1]) && like(c[1], c[3], 2.5);
    let flat = |c: [f32; 4]| (6.0..=16.0).contains(&c[1]) && c[3] <= 3.0;
    let (cross, line, pitch, has) = match found[..] {
        [c, q, l] if boxy(c) && boxy(q) && flat(l) && like(q[0] - l[0], c[0] - q[0], 2.5) && like(c[2], q[2], 2.5) => (c, l, c[0] - q[0], [true; 3]),
        // Windows of a fixed size have no square.
        [c, l, ..] if boxy(c) && flat(l) && like(c[2], l[2], 6.0) => (c, l, c[0] - l[0], [true, true, false]),
        _ => return None,
    };
    if !(22.0..=52.0).contains(&pitch) || w as f32 / s - cross[0] > pitch * 0.75 + 4.0 {
        return None;
    }
    let left = (w - ((line[0] - pitch / 2.0) * s) as i32).min(w);
    Some(Look { plain: false, left, right: 0, height: (cross[2].min(22.0) * 2.0 * s) as i32, has, drawn: true, room: None, tabs: false, fill: None, clear: None, icons: None })
}

fn find(h: HWND, r: RECT, s: f32, at: &dyn Fn(POINT) -> POINT) -> Asked<Option<Look>> {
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

fn search(r: RECT, s: f32, client: i32, ask: &dyn Fn(i32, i32) -> Asked<u32>) -> Asked<Option<Look>> {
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
            None if right == 0 && r.right - x > (40.0 * s) as i32 => return Ok(None),
            None => {}
        }
        x -= step;
    }
    if !has[CLOSE] {
        return Ok(None);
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
        return Ok(None);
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
    Ok(Some(Look { plain, left: r.right - left, right: r.right - right, height, has, drawn: false, room: None, tabs: false, fill: None, clear: None, icons: None }))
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
        let l = search(R, 1.0, 31, &|x, y| Ok(bar(x, y, HTCAPTION)));
        assert_eq!(l, Ok(Some(Look { plain: true, left: 138, right: 0, height: 30, has: [true; 3], drawn: false, room: None, tabs: false, fill: None, clear: None, icons: None })));
    }
    #[test]
    fn own_title_bar_with_tabs() {
        let l = search(R, 1.0, 0, &|x, y| Ok(bar(x, y, if x < 500 { HTCLIENT } else { HTCAPTION }))).unwrap().unwrap();
        assert!(!l.plain && l.left == 138);
    }
    #[test]
    fn silent_or_busy() {
        assert_eq!(search(R, 1.0, 0, &|_, _| Ok(HTCLIENT)), Ok(None));
        assert_eq!(search(R, 1.0, 0, &|_, _| Err(Busy)), Err(Busy));
        // A program that Windows enlarges, asked with the wrong coordinates.
        assert_eq!(search(R, 1.0, 31, &|x, y| Ok(bar(x + 100, y, HTCAPTION))), Ok(None));
    }
    /// Buttons drawn into a page: 10 dips large in cells of `pitch`, beside another icon.
    fn page(s: f32, pitch: f32, flat: bool, square: bool) -> Option<Look> {
        let with = square;
        let last = if with { 2.0 } else { 1.0 };
        let (w, n) = ((170.0 * s) as i32, (44.0 * s) as i32);
        let px: Vec<Rgb> = (0..w * n).map(|i| {
            let (x, y) = (((w - i % w) as f32) / s, (i / w) as f32 / s - 16.0);
            let at = |k: f32| (x - pitch * (k + 0.5)).abs();
            let cross = at(0.0) <= 5.0 && (at(0.0) - y.abs()).abs() < 1.0;
            let square = with && at(1.0).max(y.abs()) <= 5.0 && at(1.0).max(y.abs()) > 3.8;
            let line = at(last) <= 5.0 && y.abs() < if flat { 0.8 } else { 5.0 };
            let other = at(last + 1.0).hypot(y) < 8.0;
            if cross || square || line || other { [180, 182, 190] } else { [30, 31, 34] }
        }).collect();
        symbols(&px, w, n, s)
    }
    #[test]
    fn buttons_in_a_page() {
        for (s, pitch) in [(1.0, 46.0), (1.25, 46.0), (1.25, 28.0), (2.0, 36.0)] {
            let l = page(s, pitch, true, true).unwrap();
            assert!((l.left as f32 / s - 3.0 * pitch).abs() < 2.0 && (l.height as f32 / s - 32.0).abs() < 2.0, "{s} {pitch} {l:?}");
        }
        // Three other icons are not mistaken for them.
        assert_eq!(page(1.25, 46.0, false, true), None);
        let l = page(1.25, 46.0, true, false).unwrap();
        assert_eq!(l.has, [true, true, false]);
        assert!((l.left as f32 / 1.25 - 92.0).abs() < 2.0);
    }
    #[test]
    fn room_on_the_left() {
        let ask = |empty: &dyn Fn(i32) -> bool, handle: bool| free(74, 300, 8, empty, &|_| Ok(handle)).unwrap();
        assert_eq!(ask(&|_| true, false), Some(80));
        // An icon and a title up to 160 go as a whole, a menu or tabs stay.
        let title = |x: i32| x < 8 || x >= 160;
        assert_eq!((ask(&title, true), ask(&title, false)), (Some(168), None));
        // A menu further right is not touched.
        assert_eq!(ask(&|x| x < 88, false), Some(80));
        assert_eq!(free(74, 300, 8, &|_| false, &|_| Err(Busy)), Err(Busy));
    }
    #[test]
    fn icons_that_can_move() {
        // The row of icons in Claude, at 125 %.
        let row = |at: &[(i32, i32)]| -> Vec<Option<(i32, i32)>> { (0..375).map(|x| at.iter().any(|a| a.0 <= x && x <= a.1).then_some((18, 37))).collect() };
        let claude = [(23, 42), (62, 83), (107, 116), (145, 154)];
        let find = |at: &[(i32, i32)]| icons(&row(at), 1.25, 92);
        assert_eq!(find(&[&claude[..], &[(253, 374)]].concat()), claude);
        // Not enough space behind them, a tab, or nothing at all.
        assert!(find(&[&claude[..], &[(215, 374)]].concat()).is_empty());
        assert!(find(&[(23, 42), (62, 200)]).is_empty() && find(&[]).is_empty());
    }
    #[test]
    fn games() {
        assert!(game_path(r"C:\Riot Games\VALORANT\live\VALORANT.exe") && !game_path(r"C:\Windows\explorer.exe"));
    }
}
