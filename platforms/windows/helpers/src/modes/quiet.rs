//! Quiets the notifications of Windows, program by program.
//!
//! Each program has a key with the switches of Windows' own settings, and there we turn off its bubble and its sound. Windows
//! follows at once, and the notification still waits in the list. "Do not disturb" itself is left alone: its only switch for
//! others, the undocumented `QuietHoursSettings`, crashed the notification service with every order (Windows 26100, measured
//! on GitHub). What was there before is noted in a file first, so that it comes back even after a crash.
use super::file;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use windows::core::*;
use windows_registry::{Key, CURRENT_USER};

/// Programs that have ever sent a notification, by the name Windows gives them. A name may hold `\`, so keys lie in keys.
const SENDERS: &str = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings";
const NOTE: &str = "modes.banners.json";
/// An alarm the user has set rings in every mode.
const ALWAYS: &str = "microsoft.windowsalarms_";

/// Who comes through.
#[derive(Clone, PartialEq, Debug)]
pub enum Who {
    Only(Vec<String>),
    /// All but these.
    Except(Vec<String>),
}
impl Who {
    fn quiet(&self, app: &str) -> bool {
        let app = app.to_lowercase();
        let has = |v: &[String]| v.iter().any(|a| a.to_lowercase() == app);
        !app.starts_with(ALWAYS)
            && match self {
                Who::Only(v) => !has(v),
                Who::Except(v) => has(v),
            }
    }
}

/// How a program was before us.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
struct Before {
    banner: Option<u32>,
    sound: Option<String>,
    /// The key is ours, made before the program sent its first notification.
    made: bool,
}

/// Names of all programs below `k`.
fn senders(k: &Key, at: &str, out: &mut Vec<String>) {
    let Ok(keys) = k.keys() else { return };
    for n in keys {
        let Ok(sub) = k.open(&n) else { continue };
        let name = if at.is_empty() { n } else { format!("{at}\\{n}") };
        let leaf = sub.keys().is_ok_and(|mut k| k.next().is_none());
        if leaf || sub.values().is_ok_and(|mut v| v.next().is_some()) {
            out.push(name.clone());
        }
        if !leaf {
            senders(&sub, &name, out);
        }
    }
}

pub struct Quiet {
    root: String,
    note: &'static str,
    who: Option<Who>,
    /// What we have changed, as in the file.
    before: BTreeMap<String, Before>,
    works: bool,
}
impl Quiet {
    /// Puts right what a crash has left.
    pub fn start() -> Quiet {
        // Version 60 had its note there.
        file::remove("modes.quiet.json");
        Quiet::at(SENDERS, NOTE)
    }
    fn at(root: &str, note: &'static str) -> Quiet {
        let before = file::read(note).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let mut q = Quiet { root: root.into(), note, who: None, before, works: true };
        q.look();
        q
    }
    pub fn set(&mut self, who: Option<Who>) {
        self.who = who;
        self.look();
    }
    /// False when Windows refused the last time.
    pub fn works(&self) -> bool {
        self.works
    }
    pub fn stop(mut self) {
        self.set(None);
    }

    /// Brings Windows to what is wanted. Called now and then while a mode is on, as new programs may have come.
    pub fn look(&mut self) {
        if self.who.is_none() && self.before.is_empty() {
            self.works = true;
            return;
        }
        let r = self.change();
        if let Err(e) = &r {
            if self.works {
                crate::log(&format!("modes: notifications: {e}"));
            }
        }
        self.works = r.is_ok();
    }
    fn change(&mut self) -> Result<()> {
        let root = CURRENT_USER.create(&self.root)?;
        let mut all = vec![];
        senders(&root, "", &mut all);
        if let Some(Who::Except(v)) = &self.who {
            // Also those that have not sent anything yet.
            all.extend(v.iter().filter(|a| !all.iter().any(|b| a.eq_ignore_ascii_case(b))).cloned().collect::<Vec<_>>());
        }
        let quiet = |a: &str| self.who.as_ref().is_some_and(|w| w.quiet(a));
        let new: Vec<String> = all.into_iter().filter(|a| quiet(a) && !self.before.contains_key(a)).collect();
        let back: Vec<String> = self.before.keys().filter(|a| !quiet(a)).cloned().collect();
        if !new.is_empty() {
            for a in &new {
                let k = root.open(a);
                let b = k.as_ref().map_or(Before { made: true, ..Default::default() }, |k| Before { banner: k.get_u32("ShowBanner").ok(), sound: k.get_string("SoundFile").ok(), made: false });
                self.before.insert(a.clone(), b);
            }
            // First the note, then the change.
            self.save()?;
            for a in &new {
                let k = root.create(a)?;
                k.set_u32("ShowBanner", 0)?;
                k.set_string("SoundFile", "")?;
            }
        }
        for a in &back {
            give(&root, a, &self.before[a]);
            self.before.remove(a);
        }
        if !back.is_empty() {
            self.save()?;
        }
        Ok(())
    }
    fn save(&self) -> Result<()> {
        if self.before.is_empty() {
            file::remove(self.note);
            return Ok(());
        }
        let s = serde_json::to_string(&self.before).unwrap_or_default();
        file::write(self.note, &s).map_err(|e| Error::new(e.raw_os_error().map_or(HRESULT(-1), |c| HRESULT::from_win32(c as u32)), e.to_string()))
    }
}
/// As it was, except for what the user has changed meanwhile.
fn give(root: &Key, a: &str, b: &Before) {
    let Ok(k) = root.options().read().write().open(a) else { return };
    if k.get_u32("ShowBanner") == Ok(0) {
        let _ = match b.banner {
            Some(v) => k.set_u32("ShowBanner", v),
            None => k.remove_value("ShowBanner"),
        };
    }
    if k.get_string("SoundFile").is_ok_and(|s| s.is_empty()) {
        let _ = match &b.sound {
            Some(v) => k.set_string("SoundFile", v),
            None => k.remove_value("SoundFile"),
        };
    }
    if b.made && k.keys().is_ok_and(|mut k| k.next().is_none()) && k.values().is_ok_and(|mut v| v.next().is_none()) {
        let _ = root.remove_tree(a);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_and_gives_back() {
        const AT: &str = r"Software\Ultra Accessories Test\Quiet";
        const NOTE: &str = "modes.test.json";
        let _ = std::fs::create_dir_all(crate::data_dir());
        let _ = CURRENT_USER.remove_tree(AT);
        file::remove(NOTE);
        let root = CURRENT_USER.create(AT).unwrap();
        // A name in several keys, one quiet already, one with a sound of its own.
        root.create(r"{1AC14E77}\PowerShell\powershell.exe").unwrap();
        root.create("Mail").unwrap().set_u32("ShowBanner", 0).unwrap();
        root.create("Chat").unwrap().set_string("SoundFile", "ms-winsoundevent:Notification.Mail").unwrap();
        root.create("Microsoft.WindowsAlarms_8wekyb3d8bbwe!App").unwrap();
        let see = || {
            let mut v = vec![];
            senders(&root, "", &mut v);
            v.sort();
            v.into_iter().map(|a| { let k = root.open(&a).unwrap(); (k.get_u32("ShowBanner").ok(), k.get_string("SoundFile").ok(), a) }).collect::<Vec<_>>()
        };
        let quiet = || see().into_iter().filter(|a| a.0 == Some(0) && a.1.as_deref() == Some("")).map(|a| a.2).collect::<Vec<_>>();
        let before = see();
        let mut q = Quiet::at(AT, NOTE);
        q.set(Some(Who::Only(vec![])));
        assert_eq!(quiet(), ["Chat", "Mail", r"{1AC14E77}\PowerShell\powershell.exe"]);
        // One that comes later, and another mode.
        root.create("New").unwrap();
        q.look();
        assert_eq!(quiet().len(), 4);
        q.set(Some(Who::Only(vec!["chat".into()])));
        assert_eq!(quiet(), ["Mail", "New", r"{1AC14E77}\PowerShell\powershell.exe"]);
        root.remove_tree("New").unwrap();
        // It ends without a goodbye.
        drop(q);
        let mut q = Quiet::at(AT, NOTE);
        assert_eq!(see(), before);
        // One that has never sent anything, and a change by the user.
        q.set(Some(Who::Except(vec!["Mail".into(), r"Game\one".into()])));
        assert_eq!(quiet(), [r"Game\one", "Mail"]);
        root.create("Mail").unwrap().set_u32("ShowBanner", 1).unwrap();
        q.stop();
        root.create("Mail").unwrap().set_u32("ShowBanner", 0).unwrap();
        assert_eq!(see().into_iter().filter(|a| a.2 != "Game").collect::<Vec<_>>(), before);
        assert!(file::read(NOTE).is_none());
        CURRENT_USER.remove_tree(AT).unwrap();
    }

    /// For `tests/toast.ps1`: a fresh Windows keeps itself quiet for an hour, and then nothing could be seen. This is the order that
    /// crashes the notification service, so never for users.
    #[test]
    #[ignore]
    fn wake() {
        use windows::Win32::System::Com::*;
        #[interface("6bff4732-81ec-4ffb-ae67-b6c1bc29631f")]
        unsafe trait ISettings: IUnknown {
            unsafe fn get_UserSelectedProfile(&self, id: *mut PWSTR) -> HRESULT;
            unsafe fn put_UserSelectedProfile(&self, id: PCWSTR) -> HRESULT;
        }
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let s: ISettings = CoCreateInstance(&GUID::from_u128(0xf53321fa_34f8_4b7f_b9a3_361877cb94cf), None, CLSCTX_LOCAL_SERVER).unwrap();
            s.put_UserSelectedProfile(w!("Microsoft.QuietHoursProfile.Unrestricted")).unwrap();
        }
    }
    /// For `tests/toast.ps1`: all are quiet for some seconds.
    #[test]
    #[ignore]
    fn hold() {
        let _ = std::fs::create_dir_all(crate::data_dir());
        let mut q = Quiet::start();
        q.set(Some(Who::Only(vec![])));
        println!("QUIET {} {}", q.works(), q.before.len());
        std::thread::sleep(std::time::Duration::from_secs(14));
        q.stop();
        println!("LOUD");
    }
}
