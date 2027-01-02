//! When the keys we take belong to Windows again: while a program fills the screen, and as long as
//! a game with an anticheat in the kernel runs. Shared with `../../helpers`.
use crate::fullscreen;
use std::time::{Duration, Instant};
use windows::Win32::{Foundation::*, Graphics::Gdi::*, System::Diagnostics::ToolHelp::*, UI::WindowsAndMessaging::*};

/// Finds out whether the keys belong to Windows now. What is known of a window is kept, so that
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
                crate::log(if now { "a game with an anticheat runs, its keys go back to Windows" } else { "the game has ended" });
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
}
