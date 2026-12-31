//! A restart planned for later. This program holds the time and restarts; the island counts down
//! and may cancel it or put it off (`UltraAccessories.Leave`, see the README).
//!
//! `power-plan.txt` holds one line, so that a new version of us takes the plan over: what, when,
//! and when Windows was started, the times in milliseconds since 1970.
use std::{path::PathBuf, time::SystemTime};
use windows::{
    core::w,
    Win32::{
        Foundation::{LPARAM, WPARAM},
        System::SystemInformation::GetTickCount64,
        UI::WindowsAndMessaging::{FindWindowW, PostMessageW, RegisterWindowMessageW},
    },
};

/// How much later it may still happen, for a computer that was busy, but not for one that slept.
const LATE: u64 = 60_000;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Plan {
    /// Milliseconds since 1970.
    pub due: u64,
}
impl Plan {
    /// Milliseconds that are left.
    pub fn left(&self) -> u64 {
        self.due.saturating_sub(now())
    }
    #[cfg(feature = "shots")]
    pub fn sample() -> Plan {
        Plan { due: now() + 900_000 }
    }
    /// Its time was slept through.
    pub fn late(&self) -> bool {
        now() > self.due + LATE
    }
}
pub fn now() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}
fn boot() -> u64 {
    now().saturating_sub(unsafe { GetTickCount64() })
}
fn file() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Ultra Accessories\power-plan.txt")
}
/// Goes both ways between us and the island.
pub fn message() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("UltraAccessories.Leave")) })
}
/// Tells the island how many seconds are left, 0 for no plan.
pub fn tell(p: Option<Plan>) {
    const RESTART: isize = 1;
    if let Ok(h) = unsafe { FindWindowW(w!("UltraIslandInput"), None) } {
        let left = p.map_or(0, |p| p.left().div_ceil(1000).max(1));
        let _ = unsafe { PostMessageW(Some(h), message(), WPARAM(left as usize), LPARAM(RESTART)) };
    }
}
/// One from before the last start of Windows no longer counts, nor one whose time was slept through.
fn parse(s: &str, now: u64, boot: u64) -> Option<Plan> {
    let mut w = s.split_whitespace();
    let (what, due, was) = (w.next()?, w.next()?.parse::<u64>().ok()?, w.next()?.parse::<u64>().ok()?);
    (what == "restart" && was.abs_diff(boot) < 60_000 && due + LATE > now).then_some(Plan { due })
}
pub fn read() -> Option<Plan> {
    parse(&std::fs::read_to_string(file()).ok()?, now(), boot())
}
pub fn write(due: u64) -> std::io::Result<Plan> {
    std::fs::write(file(), format!("restart {due} {}", boot())).map(|_| Plan { due })
}
pub fn remove() {
    let _ = std::fs::remove_file(file());
}
/// Minutes in what was typed after a word for restarting: "restart 45", "restartovat o 2 h".
pub fn asked(folded: &str) -> Option<u32> {
    let mut w = folded.split_whitespace();
    if !["restart", "restartovat", "restartuj", "reboot"].contains(&w.next()?) {
        return None;
    }
    let rest: String = w.filter(|w| !["o", "za", "in"].contains(w)).collect();
    let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    let n: u32 = rest[..end].parse().ok()?;
    let n = match &rest[end..] {
        s if s.is_empty() || "minutes".starts_with(s) || "minuty".starts_with(s) || s == "minut" || s == "minutu" => n,
        s if "hours".starts_with(s) || "hodiny".starts_with(s) || s == "hodin" || s == "hodinu" => n.checked_mul(60)?,
        _ => return None,
    };
    // A day at most.
    (1..=1440).contains(&n).then_some(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_plans_do_not_count() {
        let (now, boot) = (10_000_000, 1_000_000);
        assert_eq!(parse("restart 10300000 1000500", now, boot), Some(Plan { due: 10_300_000 }));
        // Windows was started again, the computer slept, or it is something else.
        for s in ["restart 10300000 900000", "restart 9000000 1000000", "off 10300000 1000000", "restart", ""] {
            assert_eq!(parse(s, now, boot), None, "{s}");
        }
    }

    #[test]
    fn minutes_from_words() {
        for (s, n) in [("restart 45", Some(45)), ("restartovat o 2 h", Some(120)), ("restart 10min", Some(10)), ("restart o 1 hodinu", Some(60)), ("restart", None), ("restart 0", None), ("restart 9999", None), ("restart 5 x", None), ("start 5", None)] {
            assert_eq!(asked(s), n, "{s}");
        }
    }
}
