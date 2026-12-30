//! What a program is recognised by, which ones are never locked, and when one locks again.
//! Without Windows, so that all of it can be tested.
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

/// `C:\X\app-1.0.9\Discord.exe` and `C:\X\Discord.exe` are the same program: folders named after
/// a version are left out, as they change with every update.
fn home(exe: &str) -> String {
    let versioned = |p: &str| {
        let v = p.strip_prefix("app-").or(p.strip_prefix('v')).unwrap_or(p);
        v.starts_with(|c: char| c.is_ascii_digit()) && v.contains('.') && v.chars().all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c))
    };
    let exe = exe.trim_start_matches(r"\\?\").to_lowercase();
    let (dir, file) = exe.rsplit_once('\\').unwrap_or(("", &exe));
    dir.split('\\').filter(|p| !versioned(p)).chain([file]).collect::<Vec<_>>().join("\\")
}
/// The name a program is kept under. Store apps have an application id with `!`; any other id can
/// be chosen freely by the program, so its file counts.
pub fn key(aumid: Option<&str>, exe: &str) -> Option<String> {
    match aumid {
        Some(a) if a.contains('!') => Some(format!("app:{}", a.to_lowercase())),
        _ if exe.to_lowercase().ends_with(".exe") => Some(format!("exe:{}", home(exe))),
        _ => None,
    }
}
/// What a shortcut really starts: `Update.exe --processStart Discord.exe` runs a program beside it.
pub fn target(exe: &str, args: &str) -> String {
    let mut a = args.split_whitespace();
    let (Some((dir, file)), Some("--processstart")) = (exe.rsplit_once('\\'), a.next().map(|s| s.to_lowercase()).as_deref()) else { return exe.into() };
    match a.next().map(|s| s.trim_matches('"')) {
        Some(run) if file.eq_ignore_ascii_case("update.exe") && run.to_lowercase().ends_with(".exe") && !run.contains(['\\', '/']) => format!("{dir}\\{run}"),
        _ => exe.into(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Never {
    /// Part of Windows, or what protects it.
    System,
    /// An anticheat could take our hands on its window for a cheat.
    Game,
    /// The lock itself and the other parts of this program.
    Ours,
}
/// `there` tells whether a path exists; `me` is the path of this program.
pub fn never(key: &str, exe: &str, windir: &str, me: &str, there: impl Fn(&str) -> bool) -> Option<Never> {
    let e = exe.trim_start_matches(r"\\?\").to_lowercase();
    if let Some(a) = key.strip_prefix("app:") {
        let system = ["windows.", "microsoft.windows.", "microsoftwindows.", "microsoft.sechealthui", "microsoft.lockapp", "microsoft.accountscontrol", "microsoft.aad.", "microsoft.credential", "microsoft.bioenrollment"];
        // An ordinary app with such a name.
        let photos = a.starts_with("microsoft.windows.photos_");
        if !photos && system.iter().any(|s| a.starts_with(s)) {
            return Some(Never::System);
        }
    }
    let file = e.rsplit('\\').next().unwrap_or("");
    if file == "ultraaccessories.exe" || !e.is_empty() && e == me.trim_start_matches(r"\\?\").to_lowercase() {
        return Some(Never::Ours);
    }
    if !windir.is_empty() && e.starts_with(&format!("{}\\", windir.to_lowercase().trim_end_matches('\\'))) || e.contains(r"\windows defender") {
        return Some(Never::System);
    }
    let stores = [r"\steamapps\common\", r"\riot games\", r"\xboxgames\", r"\battlestate games\", r"\ea games\", r"\origin games\", r"\rockstar games\", r"\ubisoft game launcher\games\", r"\gog galaxy\games\", r"\gog games\", r"\faceit", r"\easyanticheat", r"\battleye"];
    // Many games share javaw.exe, which says nothing about them.
    if stores.iter().any(|s| e.contains(s)) || ["vgtray.exe", "javaw.exe"].contains(&file) {
        return Some(Never::Game);
    }
    // Games elsewhere have their anticheat with them, in the folder of the program or up to three above it.
    let mut dir = e.rsplit_once('\\').map(|p| p.0);
    for _ in 0..4 {
        // Not in folders that many programs share.
        let Some(d) = dir.filter(|d| d.matches('\\').count() >= 2) else { break };
        if ["easyanticheat", "easyanticheat_eos", "battleye", "start_protected_game.exe"].iter().any(|n| there(&format!("{d}\\{n}"))) {
            return Some(Never::Game);
        }
        dir = d.rsplit_once('\\').map(|p| p.0);
    }
    None
}

/// When an unlocked program locks again. It always does when Windows itself is locked.
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Again {
    Close,
    /// Minutes after the last window was minimized or closed.
    #[default]
    One,
    Five,
    Fifteen,
}
/// A program may close one window before it opens the next, as when a splash screen ends.
const CLOSING: Duration = Duration::from_secs(10);
impl Again {
    /// Whether a program in this state is on its way to be locked, and for how long it has to stay so.
    fn waits(self, s: Seen) -> Option<Duration> {
        match (self, s) {
            (_, Seen::Open) | (Again::Close, Seen::Minimized) => None,
            (Again::Close, Seen::Closed) => Some(CLOSING),
            (Again::One, _) => Some(Duration::from_secs(60)),
            (Again::Five, _) => Some(Duration::from_secs(300)),
            (Again::Fifteen, _) => Some(Duration::from_secs(900)),
        }
    }
}
/// The windows of a program: at least one can be seen, all are minimized, or there are none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seen {
    Open,
    Minimized,
    Closed,
}

/// Which programs are locked right now.
#[derive(Default)]
pub struct Guard {
    pub again: Again,
    /// Key, and for an unlocked one since when it has been out of use.
    apps: Vec<(String, Option<Option<Instant>>)>,
}
impl Guard {
    /// New ones start locked, the others stay as they are. Returns the new ones.
    pub fn set(&mut self, keys: impl Iterator<Item = String>, again: Again) -> Vec<String> {
        let old = std::mem::take(&mut self.apps);
        self.again = again;
        let mut new = vec![];
        for k in keys {
            let was = old.iter().find(|a| a.0 == k);
            if was.is_none() {
                new.push(k.clone());
            }
            self.apps.push((k, was.and_then(|a| a.1)));
        }
        new
    }
    pub fn has(&self, key: &str) -> bool {
        self.apps.iter().any(|a| a.0 == key)
    }
    pub fn locked(&self, key: &str) -> bool {
        self.apps.iter().any(|a| a.0 == key && a.1.is_none())
    }
    pub fn unlock(&mut self, key: &str) {
        self.apps.iter_mut().filter(|a| a.0 == key).for_each(|a| a.1 = Some(None));
    }
    pub fn lock_all(&mut self) {
        self.apps.iter_mut().for_each(|a| a.1 = None);
    }
    pub fn unlocked(&self) -> bool {
        self.apps.iter().any(|a| a.1.is_some())
    }
    /// Locks what has been out of use long enough and returns it.
    pub fn look(&mut self, now: Instant, seen: impl Fn(&str) -> Seen) -> Vec<String> {
        let mut out = vec![];
        for (k, open) in &mut self.apps {
            let Some(since) = open else { continue };
            match self.again.waits(seen(k)) {
                None => *since = None,
                Some(long) => {
                    let from = *since.get_or_insert(now);
                    if now.duration_since(from) >= long {
                        *open = None;
                        out.push(k.clone());
                    }
                }
            }
        }
        out
    }
}

pub const LEAST: usize = 4;
pub const MOST: usize = 12;
pub fn good_pin(s: &str) -> bool {
    (LEAST..=MOST).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
}
/// Seconds to wait after this many wrong PINs in a row.
pub fn pause(fails: u32) -> u64 {
    match fails {
        0..=4 => 0,
        n => (30 << (n - 5).min(4)).min(300),
    }
}
/// How long there is to wait until `until`. A clock that was set back never makes it longer than `most`.
pub fn left(until: u64, now: u64, most: u64) -> u64 {
    until.saturating_sub(now).min(most)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_keeps_its_key_over_updates() {
        let k = |e: &str| key(None, e).unwrap();
        assert_eq!(k(r"C:\U\Local\Discord\app-1.0.9200\Discord.exe"), k(r"C:\U\Local\Discord\app-1.0.9311\Discord.exe"));
        assert_eq!(k(r"C:\U\Local\Discord\app-1.0.9200\Discord.exe"), k(&target(r"C:\U\Local\Discord\Update.exe", "--processStart Discord.exe")));
        assert_eq!(k(r"C:\P\Edge\Application\131.0.2903.5\msedge.exe"), r"exe:c:\p\edge\application\msedge.exe");
        assert_ne!(k(r"C:\P\Python\3\a.exe"), k(r"C:\P\Python\a.exe"));
        assert_eq!(target(r"C:\a\Update.exe", r"--processStart ..\x.exe"), r"C:\a\Update.exe");
        assert_eq!(target(r"C:\a\b.exe", "--processStart c.exe"), r"C:\a\b.exe");
        assert_eq!(key(Some("5319275A.WhatsApp_cv1g1gvanyjgm!App"), "").as_deref(), Some("app:5319275a.whatsapp_cv1g1gvanyjgm!app"));
        // An id a program gives itself is not to be trusted.
        assert_eq!(key(Some("Chrome"), r"C:\c\chrome.exe").as_deref(), Some(r"exe:c:\c\chrome.exe"));
        assert!(key(None, r"C:\readme.txt").is_none() && key(Some("x"), "").is_none());
    }

    #[test]
    fn windows_games_and_we_stay_open() {
        let n = |exe: &str| never(&key(None, exe).unwrap(), exe, r"C:\Windows", r"C:\D\v35\UltraAccessories.exe", |p| p == r"c:\hry\hra\easyanticheat");
        for e in [r"C:\Windows\explorer.exe", r"C:\WINDOWS\System32\Taskmgr.exe", r"C:\Program Files\Windows Defender\MSASCui.exe"] {
            assert_eq!(n(e), Some(Never::System), "{e}");
        }
        for e in [r"D:\SteamLibrary\steamapps\common\Rust\RustClient.exe", r"C:\Riot Games\VALORANT\live\VALORANT.exe", r"C:\Hry\Hra\Bin\Win64\hra.exe", r"C:\Program Files\Riot Vanguard\vgtray.exe"] {
            assert_eq!(n(e), Some(Never::Game), "{e}");
        }
        assert_eq!(n(r"C:\D\v1\UltraAccessories.exe"), Some(Never::Ours));
        for e in [r"C:\WindowsApps2\a.exe", r"C:\U\Local\Discord\app-1.0.9\Discord.exe", r"C:\Program Files (x86)\Steam\steam.exe"] {
            assert_eq!(n(e), None, "{e}");
        }
        let app = |a: &str| never(&key(Some(a), "").unwrap(), "", "", "", |_| false);
        assert_eq!(app("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel"), Some(Never::System));
        assert_eq!(app("Microsoft.SecHealthUI_8wekyb3d8bbwe!SecHealthUI"), Some(Never::System));
        assert_eq!(app("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App"), None);
        assert_eq!(app("Microsoft.Windows.Photos_8wekyb3d8bbwe!App"), None);
    }

    #[test]
    fn locks_again_in_time() {
        let t = Instant::now();
        let s = Duration::from_secs;
        let mut g = Guard::default();
        assert_eq!(g.set(["a", "b"].map(String::from).into_iter(), Again::Close), ["a", "b"]);
        assert!(g.locked("a") && !g.locked("x") && !g.unlocked());
        g.unlock("a");
        assert!(!g.locked("a") && g.unlocked());
        assert!(g.look(t, |_| Seen::Closed).is_empty());
        // The next window came in time.
        assert!(g.look(t + s(9), |_| Seen::Minimized).is_empty());
        assert!(g.look(t + s(11), |_| Seen::Closed).is_empty());
        assert_eq!(g.look(t + s(21), |_| Seen::Closed), ["a"]);
        assert!(g.locked("a"));
        g.unlock("a");
        // Adding another one leaves it open.
        assert_eq!(g.set(["a", "b", "c"].map(String::from).into_iter(), Again::Five), ["c"]);
        assert!(!g.locked("a"));
        assert!(g.look(t, |_| Seen::Minimized).is_empty() && g.look(t + s(299), |_| Seen::Minimized).is_empty());
        assert_eq!(g.look(t + s(300), |_| Seen::Minimized), ["a"]);
        g.unlock("b");
        g.lock_all();
        assert!(g.locked("b"));
        g.set(std::iter::empty(), Again::Five);
        assert!(!g.has("b") && !g.locked("b"));
    }

    #[test]
    fn pins_and_pauses() {
        assert!(good_pin("0000") && good_pin("123456789012"));
        assert!(!good_pin("123") && !good_pin("1234567890123") && !good_pin("12a4") && !good_pin("١٢٣٤"));
        assert_eq!([0, 4, 5, 6, 7, 8, 9, 60].map(pause), [0, 0, 30, 60, 120, 240, 300, 300]);
        assert_eq!((left(100, 40, 300), left(100, 200, 300), left(10_000, 0, 300)), (60, 0, 300));
    }
}
