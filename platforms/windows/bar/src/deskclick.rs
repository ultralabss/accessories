//! Clicks on the empty desktop, without a hook: while the desktop has the keyboard, a thread looks
//! at the mouse button fifty times a second. At any other time it sleeps. A click on a window
//! ends that, and the click that brings the desktop to the front is still held down by then.
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        OnceLock,
    },
    thread::Thread,
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

static ON: AtomicBool = AtomicBool::new(false);

/// `on` while the desktop is in front. Posts `msg` with the place of a click as LPARAM.
pub fn watch(on: bool, owner: HWND, msg: u32) {
    static WHO: OnceLock<Thread> = OnceLock::new();
    if ON.swap(on, Ordering::Relaxed) == on || !on {
        return;
    }
    let owner = owner.0 as isize;
    WHO.get_or_init(|| std::thread::spawn(move || look(HWND(owner as _), msg)).thread().clone()).unpark();
}
pub fn is_desktop(class: &str) -> bool {
    matches!(class, "Progman" | "WorkerW")
}

fn here() -> POINT {
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    p
}
/// The list of icons, or what lies in its place, if nothing else is at that point.
fn desktop_at(p: POINT) -> Option<HWND> {
    unsafe {
        let h = WindowFromPoint(p);
        // Our widgets are a part of the desktop and do something else when clicked.
        (!h.is_invalid() && is_desktop(&crate::class(GetAncestor(h, GA_ROOT))) && crate::class(h) != "UltraWidget").then_some(h)
    }
}
/// Whether the click was meant for an icon: one is chosen, or lies under the pointer.
fn on_icon(h: HWND) -> bool {
    const LVM_GETSELECTEDCOUNT: u32 = 0x1000 + 50;
    const LVM_GETHOTITEM: u32 = 0x1000 + 61;
    if crate::class(h) != "SysListView32" {
        return false;
    }
    let ask = |m| {
        let mut r = 0;
        (unsafe { SendMessageTimeoutW(h, m, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 250, Some(&mut r)) }.0 != 0).then_some(r as i32)
    };
    // Without an answer nothing happens.
    ask(LVM_GETSELECTEDCOUNT) != Some(0) || ask(LVM_GETHOTITEM).is_none_or(|i| i >= 0)
}

/// The same, and the clear window on which others fly (`fly.rs`).
fn open_at(p: POINT) -> Option<HWND> {
    let h = unsafe { WindowFromPoint(p) };
    if crate::fly::clear_at(h, p) { Some(h) } else { desktop_at(p) }
}

fn look(owner: HWND, msg: u32) {
    let key = |k: VIRTUAL_KEY| unsafe { GetAsyncKeyState(k.0 as i32) };
    let mut last: Option<Instant> = None;
    loop {
        while !ON.load(Ordering::Relaxed) {
            std::thread::park();
        }
        // Forgets a press from before; one still held is the click that brought the desktop here.
        let mut press: Option<POINT> = None;
        let mut held = key(VK_LBUTTON) < 0;
        if held {
            press = Some(here()).filter(|p| open_at(*p).is_some());
        }
        while ON.load(Ordering::Relaxed) || press.is_some() {
            std::thread::sleep(Duration::from_millis(20));
            let k = key(VK_LBUTTON);
            let (down, was) = (k < 0, k & 1 != 0);
            if !held && (down || was) {
                press = Some(here()).filter(|p| open_at(*p).is_some());
            }
            held = down;
            if down {
                continue;
            }
            let Some(from) = press.take() else { continue };
            let p = here();
            let far = |a: i32, b: i32, k| (a - b).abs() > unsafe { GetSystemMetrics(k) }.max(4);
            let with = [VK_CONTROL, VK_SHIFT, VK_MENU, VK_RBUTTON].iter().any(|k| key(*k) < 0);
            // The second half of a double click is none of its own.
            let again = last.is_some_and(|t| t.elapsed() < Duration::from_millis(250));
            if with || again || far(p.x, from.x, SM_CXDRAG) || far(p.y, from.y, SM_CYDRAG) {
                continue;
            }
            // The list lets go of its icons only after the click.
            std::thread::sleep(Duration::from_millis(80));
            if open_at(from).is_some_and(|h| !on_icon(h)) {
                last = Some(Instant::now());
                let at = (from.x as u16 as u32 | (from.y as u16 as u32) << 16) as isize;
                let _ = unsafe { PostMessageW(Some(owner), msg, WPARAM(0), LPARAM(at)) };
            }
        }
    }
}
