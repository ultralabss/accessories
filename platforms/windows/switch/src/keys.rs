//! Whose Alt+Tab it is. `RegisterHotKey` is asked for it first; where Windows has it already, as
//! in Windows 11, `tap.rs` takes it. As long as a program fills the screen, or a game with an
//! anticheat in the kernel runs, everything is given back, so there Alt+Tab is that of Windows, as
//! if this program did not run.
use crate::{fullscreen, tap};
use std::time::{Duration, Instant};
use windows::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::Diagnostics::ToolHelp::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

const NEXT: i32 = 1;
const BACK: i32 = 2;
const WINDOW: i32 = 3;
const WINDOW_BACK: i32 = 4;
const CANCEL: i32 = 5;
const CANCEL_BACK: i32 = 6;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key {
    App { back: bool },
    Window { back: bool },
    Cancel,
}
pub fn read(id: usize) -> Option<Key> {
    Some(match id as i32 {
        NEXT | BACK => Key::App { back: id as i32 == BACK },
        WINDOW | WINDOW_BACK => Key::Window { back: id as i32 == WINDOW_BACK },
        CANCEL | CANCEL_BACK => Key::Cancel,
        _ => return None,
    })
}

/// How often the hook is put in place anew.
const RENEW: Duration = Duration::from_secs(30);

#[derive(Default)]
pub struct Keys {
    tab: bool,
    /// Where Windows did not give the hotkey away.
    tap: Option<(tap::Tap, Instant)>,
    /// The key above Tab, which differs between keyboard layouts.
    above: Option<u32>,
    esc: bool,
    /// What was last written to the log.
    said: &'static str,
}
impl Keys {
    /// Takes or gives back Alt+Tab, and Alt with the key above Tab.
    pub fn want(&mut self, h: HWND, tab: bool, above: bool) {
        if tab != self.tab {
            // The hook goes first, and nothing else is done before it is gone.
            self.tap = None;
            give(h, &[NEXT, BACK]);
            self.tab = tab && self.take_tab(h);
        }
        if let Some((t, since)) = self.tap.as_mut().filter(|t| t.1.elapsed() > RENEW) {
            t.renew();
            *since = Instant::now();
        }
        let key = (above && self.tab).then(key_above_tab).flatten();
        if key != self.above {
            give(h, &[WINDOW, WINDOW_BACK]);
            self.above = key.filter(|k| take(h, WINDOW, *k, MOD_ALT) && take(h, WINDOW_BACK, *k, MOD_ALT | MOD_SHIFT));
        }
    }
    fn take_tab(&mut self, h: HWND) -> bool {
        let both = |k: VIRTUAL_KEY| {
            let ok = take(h, NEXT, k.0 as u32, MOD_ALT) && take(h, BACK, k.0 as u32, MOD_ALT | MOD_SHIFT);
            if !ok {
                give(h, &[NEXT, BACK]);
            }
            ok
        };
        // For trying the hook where the hotkey is free, as under Wine.
        if std::env::var_os("ULTRA_TEST_TAP").is_none() && both(VK_TAB) {
            self.say("Alt+Tab is ours as a hotkey");
            return true;
        }
        if !both(tap::SIGNAL) {
            self.say("Alt+Tab is taken, and so is our own key");
            return false;
        }
        match tap::Tap::start() {
            Ok(t) => {
                self.tap = Some((t, Instant::now()));
                self.say("Windows keeps Alt+Tab, it is taken by the hook");
                true
            }
            Err(e) => {
                give(h, &[NEXT, BACK]);
                crate::log(&format!("no Alt+Tab, not even by the hook: {e}"));
                false
            }
        }
    }
    fn say(&mut self, s: &'static str) {
        if std::mem::replace(&mut self.said, s) != s {
            crate::log(s);
        }
    }
    /// Alt+Esc of Windows would send the window in front to the back; while the box is open it
    /// only closes it.
    pub fn open(&mut self, h: HWND, open: bool) {
        if open != self.esc {
            self.esc = open;
            if open {
                take(h, CANCEL, VK_ESCAPE.0 as u32, MOD_ALT);
                take(h, CANCEL_BACK, VK_ESCAPE.0 as u32, MOD_ALT | MOD_SHIFT);
            } else {
                give(h, &[CANCEL, CANCEL_BACK]);
            }
        }
    }
    pub fn end(&mut self, h: HWND) {
        self.tap = None;
        give(h, &[NEXT, BACK, WINDOW, WINDOW_BACK, CANCEL, CANCEL_BACK]);
        *self = Keys::default();
    }
}
fn take(h: HWND, id: i32, k: u32, m: HOT_KEY_MODIFIERS) -> bool {
    unsafe { RegisterHotKey(Some(h), id, m, k) }.is_ok()
}
fn give(h: HWND, ids: &[i32]) {
    for id in ids {
        let _ = unsafe { UnregisterHotKey(Some(h), *id) };
    }
}
/// In the layout of the program in front.
fn key_above_tab() -> Option<u32> {
    let k = unsafe { MapVirtualKeyExW(0x29, MAPVK_VSC_TO_VK, Some(GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None)))) };
    (k != 0).then_some(k)
}

pub fn alt_held() -> bool {
    unsafe { GetAsyncKeyState(VK_MENU.0 as i32) < 0 }
}

/// Finds out whether Alt+Tab belongs to Windows now. What is known of a window is kept, so that
/// asking again costs nothing and its program is opened only once.
#[derive(Default)]
pub struct Judge {
    watch: fullscreen::Watch,
    guarded: Option<(isize, bool)>,
    game: Option<(Instant, bool)>,
}
/// How often to look whether a game with an anticheat runs.
const LOOK: Duration = Duration::from_millis(1900);
impl Judge {
    pub fn leave_alone(&mut self) -> bool {
        unsafe {
            let front = GetForegroundWindow();
            if !front.is_invalid() && self.guarded.is_none_or(|g| g.0 != front.0 as isize) {
                self.guarded = Some((front.0 as isize, fullscreen::guarded_window(front)));
            }
            let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromWindow(front, MONITOR_DEFAULTTOPRIMARY), &mut m);
            self.watch.check(m.rcMonitor, RECT::default(), false);
            self.watch.program().is_some() || self.guarded.is_some_and(|g| g.1 && IsWindow(Some(HWND(g.0 as _))).as_bool()) || self.game_runs()
        }
    }
    /// Also in a window or in the background.
    fn game_runs(&mut self) -> bool {
        if self.game.is_none_or(|g| g.0.elapsed() > LOOK) {
            let now = running().iter().any(|n| anticheat(n));
            if self.game.is_some_and(|g| g.1) != now {
                crate::log(if now { "a game with an anticheat runs, Alt+Tab is that of Windows" } else { "the game has ended" });
            }
            self.game = Some((Instant::now(), now));
        }
        self.game.is_some_and(|g| g.1)
    }
}
/// The games of Riot. Their launcher and the anticheat itself run all the time and do not count.
fn anticheat(name: &str) -> bool {
    let n = name.to_lowercase();
    ["valorant", "league of legends", "leagueclient"].iter().any(|s| n.starts_with(s))
}
/// Names of all programs, without opening any of them.
fn running() -> Vec<String> {
    let mut v = vec![];
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return v };
        let mut p = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(s, &mut p).is_ok();
        while more {
            let n = p.szExeFile.iter().position(|c| *c == 0).unwrap_or(p.szExeFile.len());
            v.push(String::from_utf16_lossy(&p.szExeFile[..n]));
            more = Process32NextW(s, &mut p).is_ok();
        }
        let _ = CloseHandle(s);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn games_are_known_by_name() {
        for n in ["VALORANT.exe", "VALORANT-Win64-Shipping.exe", "League of Legends.exe", "LeagueClientUx.exe"] {
            assert!(anticheat(n), "{n}");
        }
        for n in ["RiotClientServices.exe", "vgtray.exe", "vgc.exe", "explorer.exe"] {
            assert!(!anticheat(n), "{n}");
        }
        assert!(!running().is_empty());
    }
    #[test]
    fn every_key_is_known() {
        assert_eq!(read(1), Some(Key::App { back: false }));
        assert_eq!(read(4), Some(Key::Window { back: true }));
        assert_eq!((read(5), read(6), read(7)), (Some(Key::Cancel), Some(Key::Cancel), None));
    }
}
