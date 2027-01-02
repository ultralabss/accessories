//! Being the default for some types of files, the way Windows allows it: we enter what we can open, the user
//! confirms it once in the settings of Windows. The choice itself is protected and never touched here.
//!
//! Shared by our apps that open files (`../viewer`, `../text`). What opened a type before us is noted. When the app is
//! switched off, types whose choice still points at us are handed on to that program, so nothing stops opening.
use crate::shell::{self, text, Res};
use windows::{
    core::{HSTRING, PCWSTR},
    Win32::{
        Foundation::*,
        System::Com::*,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};
use windows_registry::{CLASSES_ROOT, CURRENT_USER};

/// One of our apps as Windows knows it. No two may share a type, as the class is named by it.
pub struct App {
    pub name: &'static str,
    /// The argument of the exe that opens a file with it.
    pub part: &'static str,
    /// Where it keeps its notes in the registry of the user.
    pub home: &'static str,
    /// What it is for, in Slovak and English.
    pub about: [&'static str; 2],
    pub types: Vec<Kind>,
}
pub struct Kind {
    /// Without the dot, in small letters.
    pub ext: &'static str,
    /// What Windows calls such a file, in Slovak and English.
    pub label: [&'static str; 2],
}
const OURS: &str = "UltraAccessories.";
const CLASSES: &str = r"Software\Classes";
const APPS: &str = r"Software\RegisteredApplications";

fn class(ext: &str) -> String {
    format!("{OURS}{ext}")
}
/// What Windows opens a type with now.
fn now(ext: &str) -> Option<String> {
    let mut b = [0u16; 260];
    let mut n = b.len() as u32;
    let e = HSTRING::from(format!(".{ext}"));
    if unsafe { AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_PROGID, &e, None, Some(windows::core::PWSTR(b.as_mut_ptr())), &mut n) }.is_ok() {
        let s = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0)?]);
        return (!s.is_empty()).then_some(s);
    }
    // What the user chose, then what programs entered
    let choice = CURRENT_USER.open(format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.{ext}\UserChoice")).and_then(|k| k.get_string("ProgId"));
    choice.or_else(|_| CURRENT_USER.open(format!(r"{CLASSES}\.{ext}")).and_then(|k| k.get_string(""))).or_else(|_| CLASSES_ROOT.open(format!(".{ext}")).and_then(|k| k.get_string(""))).ok().filter(|s| !s.is_empty())
}
fn is_ours(class: &str) -> bool {
    class.to_lowercase().starts_with(&OURS.to_lowercase())
}
fn tell() {
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

impl App {
    /// Enters the app in Windows, or brings the entry up to date: each version has its own folder. Quick if nothing changed.
    pub fn enter(&self, sk: bool) -> windows::core::Result<()> {
        let exe = std::env::current_exe().map_err(|_| windows::core::Error::from(ERROR_FILE_NOT_FOUND))?.display().to_string();
        let stamp = format!("2|{sk}|{exe}");
        let home = CURRENT_USER.create(self.home)?;
        let before = CURRENT_USER.create(format!(r"{}\Before", self.home))?;
        for t in &self.types {
            if let Some(c) = now(t.ext).filter(|c| !is_ours(c)) {
                if before.get_string(t.ext).ok().as_ref() != Some(&c) {
                    before.set_string(t.ext, &c)?;
                }
            }
        }
        if home.get_string("Entered").is_ok_and(|s| s == stamp) && CURRENT_USER.open(APPS).and_then(|k| k.get_string(self.name)).is_ok() {
            return Ok(());
        }
        let icon = format!("\"{exe}\",0");
        for t in &self.types {
            let name = t.label[!sk as usize];
            let c = CURRENT_USER.create(format!(r"{CLASSES}\{}", class(t.ext)))?;
            c.set_string("", format!("{name} {}", t.ext.to_uppercase()))?;
            c.create("DefaultIcon")?.set_string("", &icon)?;
            c.create(r"shell\open\command")?.set_string("", format!("\"{exe}\" {} \"%1\"", self.part))?;
            let a = c.create("Application")?;
            a.set_string("ApplicationName", self.name)?;
            a.set_string("ApplicationIcon", &icon)?;
            CURRENT_USER.create(format!(r"{CLASSES}\.{}\OpenWithProgids", t.ext))?.set_string(class(t.ext), "")?;
        }
        let can = CURRENT_USER.create(format!(r"{}\Capabilities", self.home))?;
        can.set_string("ApplicationName", self.name)?;
        can.set_string("ApplicationDescription", self.about[!sk as usize])?;
        can.set_string("ApplicationIcon", &icon)?;
        let types = can.create("FileAssociations")?;
        for t in &self.types {
            types.set_string(format!(".{}", t.ext), class(t.ext))?;
        }
        CURRENT_USER.create(APPS)?.set_string(self.name, format!(r"{}\Capabilities", self.home))?;
        home.set_string("Entered", stamp)?;
        tell();
        Ok(())
    }

    /// Takes the entry out. Types the user has given to us keep their class, which then only hands files on, unless
    /// `all`: that is for uninstalling, when there will be no program to hand them on.
    pub fn leave(&self, all: bool) {
        let mine: Vec<_> = self.types.iter().filter(|t| all || !now(t.ext).is_some_and(|c| is_ours(&c))).collect();
        for t in &mine {
            if let Ok(k) = CURRENT_USER.options().read().write().open(format!(r"{CLASSES}\.{}\OpenWithProgids", t.ext)) {
                let _ = k.remove_value(class(t.ext));
            }
            let _ = CURRENT_USER.remove_tree(format!(r"{CLASSES}\{}", class(t.ext)));
        }
        if let Ok(k) = CURRENT_USER.options().read().write().open(APPS) {
            let _ = k.remove_value(self.name);
        }
        let _ = CURRENT_USER.remove_tree(format!(r"{}\Capabilities", self.home));
        if let Ok(k) = CURRENT_USER.create(self.home) {
            let _ = k.remove_value("Entered");
        }
        if all {
            let _ = CURRENT_USER.remove_tree(self.home);
        }
        tell();
    }

    /// Whether Windows opens a type with us.
    pub fn is(&self, ext: &str) -> bool {
        now(ext).is_some_and(|c| is_ours(&c))
    }
    /// Opens the page of the app in the settings of Windows. Only the user can choose there.
    pub fn ask(&self) -> Res<()> {
        let page = format!("ms-settings:defaultapps?registeredAppUser={}", self.name.replace(' ', "%20"));
        shell::sta(move || shell::execute(&page, "", "").map(|_| ()))
    }
    /// Opens a file with what opened its type before us, else with the first other program, else Windows asks.
    pub fn hand_on(&self, path: &str) -> Res<()> {
        let (path, home) = (path.to_string(), self.home);
        shell::sta(move || {
            let ext = path.rsplit(['\\', '/']).next().and_then(|n| n.rsplit_once('.')).map(|(_, e)| e.to_lowercase()).unwrap_or_default();
            let before = CURRENT_USER.open(format!(r"{home}\Before")).and_then(|k| k.get_string(ext)).ok().filter(|c| !is_ours(c));
            if let Some(c) = before {
                let (f, c) = (HSTRING::from(&path), HSTRING::from(c));
                let mut i = SHELLEXECUTEINFOW {
                    cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
                    fMask: SEE_MASK_CLASSNAME | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
                    lpFile: PCWSTR(f.as_ptr()),
                    lpClass: PCWSTR(c.as_ptr()),
                    nShow: SW_SHOWNORMAL.0,
                    ..std::default::Default::default()
                };
                if unsafe { ShellExecuteExW(&mut i) }.is_ok() {
                    return Ok(());
                }
            }
            if others(&path).is_ok_and(|l| l.iter().any(|(_, h)| give(h, &path).is_ok())) {
                return Ok(());
            }
            shell::execute(&path, "", "openas").map(|_| ())
        })
    }
}

// Other programs

/// Programs that can open a file, without us: their names, those Windows recommends first.
fn others(path: &str) -> windows::core::Result<Vec<(String, IAssocHandler)>> {
    let ext = path.rsplit_once('.').map(|p| p.1).unwrap_or_default();
    let mut out = vec![];
    unsafe {
        let all = SHAssocEnumHandlers(&HSTRING::from(format!(".{ext}")), ASSOC_FILTER_RECOMMENDED)?;
        loop {
            let mut one = [None];
            if all.Next(&mut one, None).is_err() {
                break;
            }
            let Some(h) = one[0].take() else { break };
            let (Ok(file), Ok(name)) = (h.GetName().map(shell::take), h.GetUIName().map(shell::take)) else { continue };
            if !file.to_lowercase().ends_with("ultraaccessories.exe") && !out.iter().any(|(n, _)| *n == name) {
                out.push((name, h));
            }
        }
    }
    Ok(out)
}
pub fn names(path: String) -> Vec<String> {
    shell::sta(move || others(&path).map(|l| l.into_iter().map(|(n, _)| n).take(12).collect()).map_err(text)).unwrap_or_default()
}
fn give(h: &IAssocHandler, path: &str) -> windows::core::Result<()> {
    unsafe {
        let d: IDataObject = shell::item(path)?.BindToHandler(None, &BHID_DataObject)?;
        h.Invoke(&d)
    }
}
pub fn open_with(path: String, name: String) -> Res<()> {
    shell::sta(move || {
        let l = others(&path).map_err(text)?;
        let (_, h) = l.iter().find(|(n, _)| *n == name).ok_or("gone")?;
        give(h, &path).map_err(text)
    })
}
