//! Ultra Lock: chosen programs open only after Windows Hello or a PIN. See README.md, above all for
//! what this protects against and what it does not.

#[allow(dead_code)]
#[path = "../../island/src/capture.rs"]
mod capture;
#[path = "../../ui/controls.rs"]
mod controls;
#[allow(dead_code)]
#[path = "../../bar/src/draw.rs"]
mod draw;
#[allow(dead_code)]
#[path = "../../ui/field.rs"]
mod field;
#[allow(dead_code)]
#[path = "../../island/src/gfx.rs"]
mod gfx;
mod hello;
mod icons;
#[allow(dead_code)]
#[path = "../../bar/src/icons.rs"]
mod lucide;
pub mod model;
mod panel;
#[path = "../../ui/pointer.rs"]
mod pointer;
mod programs;
#[cfg(feature = "shots")]
mod shots;
#[allow(dead_code)]
#[path = "../../island/src/slide.rs"]
mod slide;
mod store;
#[allow(dead_code)]
#[path = "../../bar/src/surface.rs"]
mod surface;
mod view;
mod watch;

use panel::{Event, Goal, Panel};
use std::{
    cell::RefCell,
    collections::VecDeque,
    io::Write,
    path::PathBuf,
    time::{Duration, Instant},
};
use view::What;
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Globalization::GetUserDefaultLocaleName,
        System::{Com::*, LibraryLoader::GetModuleHandleW, Threading::*},
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
};

pub use hello::ready as hello_ready;
pub use programs::{addresses, is_game, list, names, of_process, of_window, Program};
pub use store::{Locked, Store};

/// The hidden window of the lock; `WM_CLOSE` ends it.
const CLASS: PCWSTR = w!("UltraLock");
const PANEL: PCWSTR = w!("UltraLockPanel");

fn data_dir() -> PathBuf {
    let d = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Ultra Accessories");
    let _ = std::fs::create_dir_all(&d);
    d
}
/// Never with names of programs: which ones are locked is nobody else's business.
fn log(s: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(data_dir().join("lock.log")) {
        let _ = writeln!(f, "{} {s}", store::now());
    }
}
fn changed() -> u32 {
    unsafe { RegisterWindowMessageW(w!("UltraAccessories.SettingsChanged")) }
}

thread_local!(static EVENTS: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) });
extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_KEYDOWN | WM_CHAR | WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_CLOSE | WM_WTSSESSION_CHANGE | panel::WM_BACKGROUND => {
            EVENTS.with_borrow_mut(|q| q.push_back(Event { h, m, w, l }));
            LRESULT(0)
        }
        WM_SETCURSOR if l.0 as u32 & 0xffff == HTCLIENT => pointer::answer(),
        // Alt with a letter would only beep.
        WM_SYSCHAR => LRESULT(0),
        _ if m >= 0xC000 => {
            EVENTS.with_borrow_mut(|q| q.push_back(Event { h, m, w, l }));
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(h, m, w, l) },
    }
}

/// Language and style from the settings file that all parts share.
fn settings() -> (bool, bool) {
    let s = std::fs::read_to_string(data_dir().join("island.cfg")).unwrap_or_default();
    let get = |k: &str| s.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('=')).filter(|(n, _)| n.trim() == k).map(|(_, v)| v.trim()).last();
    let mut b = [0u16; 85];
    unsafe { GetUserDefaultLocaleName(&mut b) };
    let sk = match get("lang") {
        Some("sk") => true,
        Some("en") => false,
        _ => b[..2] == [b's' as u16, b'k' as u16],
    };
    (sk, get("style") != Some("solid"))
}
/// The same shade as in the search.
fn accent_color() -> Option<[u8; 3]> {
    use windows::UI::ViewManagement::{UIColorType, UISettings};
    let s = UISettings::new().ok()?;
    let get = |k| s.GetColorValue(k).ok().map(|c| [c.R, c.G, c.B]);
    let c = get(UIColorType::Accent)?;
    let bright = 0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32;
    if bright < 60.0 { get(UIColorType::AccentLight1) } else { Some(c) }
}

fn window(class: PCWSTR, ex: WINDOW_EX_STYLE) -> Result<HWND> {
    unsafe {
        let hi: HINSTANCE = GetModuleHandleW(None)?.into();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hi, hCursor: LoadCursorW(None, IDC_ARROW)?, lpszClassName: class, ..Default::default() });
        CreateWindowExW(ex, class, w!("Ultra Lock"), WS_POPUP, 0, 0, 10, 10, None, None, Some(hi), None)
    }
}
fn new_panel() -> Result<Panel> {
    Ok(Panel::new(window(PANEL, WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP)?))
}

/// Runs until `each` says stop. It gets what the panel did not take.
fn run(p: &mut Panel, mut each: impl FnMut(&mut Panel, Option<Event>) -> (bool, u32)) -> Result<()> {
    let mut last = Instant::now();
    loop {
        let mut m = MSG::default();
        unsafe {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        while let Some(e) = EVENTS.with_borrow_mut(|q| q.pop_front()) {
            if e.h == p.hwnd {
                p.event(e)?;
            } else if !each(p, Some(e)).0 {
                return Ok(());
            }
        }
        p.watch();
        let dt = last.elapsed().as_secs_f32().min(0.033);
        last = Instant::now();
        let busy = p.step(dt)?;
        let (on, rest) = each(p, None);
        if !on {
            return Ok(());
        }
        if !busy && EVENTS.with_borrow(|q| q.is_empty()) {
            unsafe { MsgWaitForMultipleObjectsEx(None, rest.min(p.rest()), QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
            last = Instant::now() - Duration::from_millis(8);
        }
    }
}

/// Watches until nothing is locked or it is told to end.
fn background() -> i32 {
    if !Store::load().active() {
        return 0;
    }
    let Ok(_one) = (unsafe { CreateMutexW(None, false, w!("Local\\UltraLock")) }) else { return 1 };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return 0;
    }
    let go = || -> Result<()> {
        let hwnd = window(CLASS, WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE)?;
        let mut w = watch::Watch::new(hwnd);
        let changed = changed();
        // Drawing can fail for good, for example when the driver of the graphics card is replaced.
        for _ in 0..5 {
            let mut p = new_panel()?;
            let r = run(&mut p, |p, e| match e.map(|e| (e.m, e.w.0 as u32)) {
                None => (w.step(p), w.rest()),
                Some((WM_CLOSE, _)) => (false, 0),
                Some((WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK | WTS_CONSOLE_DISCONNECT | WTS_REMOTE_DISCONNECT)) => {
                    p.end(false);
                    w.lock_all();
                    (true, 0)
                }
                Some((m, _)) if m == changed => (w.reload(), 0),
                _ => (true, 0),
            });
            capture::stop();
            unsafe { DestroyWindow(p.hwnd)? };
            match r {
                Ok(()) => return Ok(()),
                Err(e) => log(&format!("panel starts again: {e}")),
            }
        }
        Ok(())
    };
    match go() {
        Ok(()) => 0,
        Err(e) => {
            log(&format!("stopped, nothing is locked: {e}"));
            1
        }
    }
}

/// Asks once. 0: yes, 1: no, 2: it could not ask.
fn ask(goal: Goal) -> i32 {
    // One question at a time; the first one is still there.
    let Ok(_one) = (unsafe { CreateMutexW(None, false, w!("Local\\UltraLockAsk")) }) else { return 2 };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return 1;
    }
    let go = || -> Result<bool> {
        let near = unsafe { GetForegroundWindow() };
        let mut p = new_panel()?;
        let what = if Store::load().set_up() && goal != Goal::Hello { What::Change } else { What::Begin };
        p.begin(what, goal, "", near)?;
        let mut answer = false;
        run(&mut p, |p, _| {
            if let Some(a) = p.outcome.take() {
                answer = a;
            }
            (p.visible(), u32::MAX)
        })?;
        Ok(answer)
    };
    let r = go();
    capture::stop();
    // The lock reads the new PIN, or that it is to go away in an hour.
    let _ = unsafe { PostMessageW(Some(HWND_BROADCAST), changed(), WPARAM(0), LPARAM(0)) };
    match r {
        Ok(a) => !a as i32,
        Err(e) => {
            log(&format!("no panel: {e}"));
            2
        }
    }
}

/// No arguments: the lock itself, which ends at once when nothing is locked.
/// `--ask confirm|pin|hello`: one question for the settings, answered by the exit code.
pub fn main(args: &[String]) -> i32 {
    std::panic::set_hook(Box::new(|p| log(&format!("crash: {p}"))));
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
    }
    match args.iter().map(|a| a.as_str()).collect::<Vec<_>>()[..] {
        #[cfg(feature = "shots")]
        ["--shots", dir] => {
            shots::run(dir).unwrap();
            0
        }
        #[cfg(feature = "shots")]
        ["--try", exe] => shots::lock(exe),
        ["--ask", "confirm"] => ask(Goal::Confirm),
        ["--ask", "pin"] => ask(Goal::NewPin),
        ["--ask", "hello"] => ask(Goal::Hello),
        [] => background(),
        _ => 2,
    }
}
