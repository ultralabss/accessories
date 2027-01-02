//! The modes, which the helpers look after: what is on, and the list to choose from. See `../helpers/README.md`.
use windows::{
    core::*,
    Win32::{Foundation::*, UI::WindowsAndMessaging::*},
};

/// Told by the helpers after every change, and the way to ask them for one.
pub fn message() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("UltraAccessories.Mode")) })
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Mode {
    pub id: String,
    pub icon: String,
    pub name: String,
}
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Modes {
    pub list: Vec<Mode>,
    /// The one that is on, in `list`.
    pub on: Option<usize>,
    /// The one the switch turns on.
    pub last: usize,
    /// End in seconds of Unix time, and the minutes until then.
    pub until: i64,
    pub left: Option<u32>,
    /// The user chose it, not a time or a program.
    pub by_hand: bool,
    pub badges_off: bool,
    /// Windows let us quiet its notifications.
    pub refused: bool,
    /// Chosen in `FOR`, and whether the day ends soon, so the last one means the morning.
    pub time: usize,
    pub late: bool,
}
/// How long: until it is turned off, an hour, until evening or morning.
pub const FOR: usize = 3;

fn unix() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
impl Modes {
    fn parse(s: &str) -> Modes {
        let get = |k: &str| s.lines().filter_map(|l| l.split_once('=')).find(|l| l.0 == k).map_or("", |l| l.1);
        let list: Vec<Mode> = s.lines().filter_map(|l| l.strip_prefix("mode=")).filter_map(|l| {
            let mut p = l.splitn(3, '\t').map(String::from);
            Some(Mode { id: p.next()?, icon: p.next()?, name: p.next()? })
        }).collect();
        let at = |id: &str| list.iter().position(|m| m.id == id);
        Modes { on: at(get("id")), last: at(get("last")).unwrap_or(0), until: get("until").parse().unwrap_or(0), by_hand: get("by") == "hand", badges_off: get("badges") == "0", refused: get("quiet") == "failed", list, ..Default::default() }
    }
    /// Reads what the helpers wrote; nothing is on without them.
    pub fn read(&mut self) {
        let there = unsafe { FindWindowW(w!("UltraHelpers"), None) }.is_ok();
        let new = std::fs::read_to_string(crate::data_dir().join("mode.txt")).ok().filter(|_| there).map_or(Modes::default(), |s| Modes::parse(&s));
        let time = if new.on.is_some() && new.by_hand { self.time } else { 0 };
        *self = Modes { time, late: self.late, ..new };
        self.count();
    }
    /// Counts the minutes that are left. True when they have changed.
    pub fn count(&mut self) -> bool {
        let left = (self.on.is_some() && self.until > 0).then(|| ((self.until - unix()).max(0) + 59) as u32 / 60);
        std::mem::replace(&mut self.left, left) != left
    }
    pub fn now(&self) -> Option<&Mode> {
        self.list.get(self.on?)
    }
    /// Shows it at once; the helpers say soon how it really is.
    pub fn turn(&mut self, to: Option<usize>) {
        let (w, l) = match to {
            Some(n) => (2, n | (minutes(self.time, clock()) as usize) << 16),
            None => (1, 0),
        };
        let sent = unsafe { FindWindowW(w!("UltraHelpers"), None).and_then(|h| PostMessageW(Some(h), message(), WPARAM(w), LPARAM(l as _))) };
        match sent {
            Ok(()) => {
                let min = (l >> 16) as i64;
                (self.on, self.until, self.by_hand) = (to, if min > 0 { unix() + min * 60 } else { 0 }, true);
                if to.is_none() {
                    self.time = 0;
                }
                self.count();
            }
            Err(e) => crate::log(&format!("modes: {e}")),
        }
    }
    /// Before the choice of how long is shown.
    pub fn look(&mut self) {
        self.late = !(5 * 60..17 * 60).contains(&clock());
    }
}
/// Minutes since midnight.
fn clock() -> u32 {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    t.wHour as u32 * 60 + t.wMinute as u32
}
/// What a choice in `FOR` means now: until 19:00, or 7:00 once it is late.
fn minutes(choice: usize, now: u32) -> u32 {
    match choice {
        0 => 0,
        1 => 60,
        _ if (5 * 60..17 * 60).contains(&now) => 19 * 60 - now,
        _ => (31 * 60 - now) % (24 * 60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn how_long() {
        assert_eq!([minutes(0, 600), minutes(1, 600), minutes(2, 600), minutes(2, 17 * 60), minutes(2, 60)], [0, 60, 540, 840, 360]);
    }
    #[test]
    fn what_the_helpers_say() {
        let m = Modes::parse("id=work\nname=Práca\nuntil=5\nby=time\nbadges=0\nquiet=ok\nlast=work\nmode=dnd\tmoon\tNerušiť\nmode=work\tbriefcase\tA=B\tc\n");
        assert_eq!((m.on, m.last, m.until, m.by_hand, m.badges_off, m.refused, m.list.len()), (Some(1), 1, 5, false, true, false, 2));
        assert_eq!(m.now().unwrap().name, "A=B\tc");
        assert_eq!(Modes::parse("id=\nuntil=0\nmode=dnd\tmoon\tx\n").on, None);
    }
}
