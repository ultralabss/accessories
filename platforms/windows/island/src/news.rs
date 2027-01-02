//! What other parts tell the island: a new screenshot, text that was copied from one, that there was
//! none, or a title with a line, such as an archive that was taken out. They send it with `WM_COPYDATA`, see `../../shots/src/output.rs`.
use crate::{config, gfx, view::Shot, WM_SHOT};
use std::{
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
};
use windows::Win32::{
    Foundation::*,
    System::{Com::*, DataExchange::COPYDATASTRUCT},
    UI::WindowsAndMessaging::*,
};

pub enum News {
    Picture(Shot),
    /// Empty when no text was found; a title and a line below it when there is a line break.
    Text(String),
}
static LAST: Mutex<Option<News>> = Mutex::new(None);
/// A game or a film fills the screen; nothing is shown then.
pub static HIDDEN: AtomicBool = AtomicBool::new(false);

pub fn next() -> Option<News> {
    LAST.lock().unwrap().take()
}
/// One line of a longer text.
fn short(s: &str) -> String {
    let one = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() > 80 { one.chars().take(80).collect::<String>() + "…" } else { one }
}
fn tell(h: isize, n: News) {
    *LAST.lock().unwrap() = Some(n);
    let _ = unsafe { PostMessageW(Some(HWND(h as _)), WM_SHOT, WPARAM(0), LPARAM(0)) };
}
/// Answers 1 when it will be shown, 2 when it must not be, 0 to anything else.
pub fn take(h: HWND, l: LPARAM) -> isize {
    let d = unsafe { &*(l.0 as *const COPYDATASTRUCT) };
    if l.0 == 0 || !(0x5501..=0x5505).contains(&d.dwData) || d.cbData > 1 << 22 || d.lpData.is_null() && d.cbData > 0 {
        return 0;
    }
    if HIDDEN.load(Ordering::Relaxed) {
        return 2;
    }
    let s = if d.cbData == 0 { String::new() } else { String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(d.lpData as *const u16, d.cbData as usize / 2) }) };
    let h = h.0 as isize;
    // Any other part of ours: a title and a line.
    if d.dwData == 0x5504 {
        let (a, b) = s.split_once('\n').unwrap_or((&s, ""));
        tell(h, News::Text(format!("{}\n{}", short(a), short(b))));
        return 1;
    }
    // A recorded video: its path and how many seconds it is long.
    if d.dwData == 0x5505 {
        let (path, secs) = s.split_once('\n').unwrap_or((&s, ""));
        let (path, secs) = (std::path::PathBuf::from(path), secs.trim().parse::<f32>().unwrap_or(0.0));
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
            // Without a preview it is a dark box with the sign for a video.
            let px = crate::files::thumbnail(&path, 224).unwrap_or_else(|_| (16, 9, [30, 30, 34, 255].repeat(144)));
            let size = format!("{} · {}", crate::view::clock(secs), crate::shelf::human(bytes));
            tell(h, News::Picture(Shot { path, size, px, bmp: None, send: config::on("drop"), film: true }));
        });
        return 1;
    }
    if d.dwData != 0x5501 {
        tell(h, News::Text(if d.dwData == 0x5502 { short(&s) } else { String::new() }));
        return 1;
    }
    // Reading a picture takes longer than others should wait.
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        match std::fs::read(&s).map_err(windows::core::Error::from).and_then(|b| Ok((gfx::decode_pixels(&b, Some(160))?, dims(&b)))) {
            Ok((px, (w, h_))) => {
                let n = |v: u32| if v >= 1000 { format!("{} {:03}", v / 1000, v % 1000) } else { v.to_string() };
                let send = config::on("drop");
                tell(h, News::Picture(Shot { path: s.into(), size: format!("{} × {}", n(w), n(h_)), px, bmp: None, send, film: false }));
            }
            Err(e) => crate::log(&format!("screenshot: {e}")),
        }
    });
    1
}
/// Width and height from the head of a PNG, which is what screenshots are.
fn dims(b: &[u8]) -> (u32, u32) {
    let at = |i: usize| b.get(i..i + 4).map_or(0, |b| u32::from_be_bytes(b.try_into().unwrap()));
    (at(16), at(20))
}
/// Starts another part of the exe with this file, and lets it come to the front.
pub fn start(what: &[&str], file: Option<&Path>) {
    let go = || std::process::Command::new(std::env::current_exe()?).args(what).args(file).spawn();
    match go() {
        Ok(c) => drop(unsafe { AllowSetForegroundWindow(c.id()) }),
        Err(e) => crate::log(&format!("start: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_it_knows_is_taken() {
        let mut d = COPYDATASTRUCT { dwData: 1, cbData: 0, lpData: std::ptr::null_mut() };
        let ask = |d: &COPYDATASTRUCT| take(HWND::default(), LPARAM(d as *const _ as isize));
        assert_eq!(ask(&d), 0);
        let s: Vec<u16> = "Dobrý\r\n deň".encode_utf16().collect();
        (d.dwData, d.cbData, d.lpData) = (0x5502, s.len() as u32 * 2, s.as_ptr() as _);
        assert_eq!(ask(&d), 1);
        assert!(matches!(next(), Some(News::Text(t)) if t == "Dobrý deň"));
        let s: Vec<u16> = "Rozbalené\nfotky  2026".encode_utf16().collect();
        (d.dwData, d.cbData, d.lpData) = (0x5504, s.len() as u32 * 2, s.as_ptr() as _);
        assert_eq!(ask(&d), 1);
        assert!(matches!(next(), Some(News::Text(t)) if t == "Rozbalené\nfotky 2026"));
        HIDDEN.store(true, Ordering::Relaxed);
        assert_eq!(ask(&d), 2);
        HIDDEN.store(false, Ordering::Relaxed);
        assert!(next().is_none());
        assert_eq!(short(&"a ".repeat(99)).chars().count(), 81);
        assert_eq!(dims(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x05\0\0\0\x02\xd0"), (1280, 720));
    }
}
