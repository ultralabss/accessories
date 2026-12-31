//! Being the default for pictures and videos, the way Windows allows it: we enter what we can open, the user
//! confirms it once in the settings of Windows. The choice itself is protected and never touched here.
//!
//! What opened a type before us is noted. When the viewer is switched off, types whose choice still points at us
//! are handed on to that program, so nothing stops opening.
use crate::model::{self, Kind, TYPES};
use serde::Serialize;
use ultra_files::shell::{self, text, Res};
use windows::{
    core::{w, HSTRING, PCWSTR},
    Win32::{
        Foundation::*,
        System::Com::*,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};
use windows_registry::{CLASSES_ROOT, CURRENT_USER};

pub const NAME: &str = "Ultra View";
const OURS: &str = "UltraAccessories.";
const CLASSES: &str = r"Software\Classes";
const HOME: &str = r"Software\Ultra Accessories\Viewer";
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

/// Enters the viewer in Windows, or brings the entry up to date: each version has its own folder. Quick if nothing changed.
pub fn enter(sk: bool) -> windows::core::Result<()> {
    let exe = std::env::current_exe().map_err(|_| windows::core::Error::from(ERROR_FILE_NOT_FOUND))?.display().to_string();
    let stamp = format!("2|{sk}|{exe}");
    let home = CURRENT_USER.create(HOME)?;
    let before = CURRENT_USER.create(format!(r"{HOME}\Before"))?;
    for t in TYPES {
        if let Some(c) = now(t.ext).filter(|c| !is_ours(c)) {
            if before.get_string(t.ext).ok().as_ref() != Some(&c) {
                before.set_string(t.ext, &c)?;
            }
        }
    }
    if home.get_string("Entered").is_ok_and(|s| s == stamp) && CURRENT_USER.open(APPS).and_then(|k| k.get_string(NAME)).is_ok() {
        return Ok(());
    }
    let icon = format!("\"{exe}\",0");
    for t in TYPES {
        let name = match (t.kind, sk) {
            (Kind::Picture, true) => "Obrázok",
            (Kind::Picture, false) => "Picture",
            (Kind::Video, _) => "Video",
        };
        let c = CURRENT_USER.create(format!(r"{CLASSES}\{}", class(t.ext)))?;
        c.set_string("", format!("{name} {}", t.ext.to_uppercase()))?;
        c.create("DefaultIcon")?.set_string("", &icon)?;
        c.create(r"shell\open\command")?.set_string("", format!("\"{exe}\" --view \"%1\""))?;
        let a = c.create("Application")?;
        a.set_string("ApplicationName", NAME)?;
        a.set_string("ApplicationIcon", &icon)?;
        CURRENT_USER.create(format!(r"{CLASSES}\.{}\OpenWithProgids", t.ext))?.set_string(class(t.ext), "")?;
    }
    let can = CURRENT_USER.create(format!(r"{HOME}\Capabilities"))?;
    can.set_string("ApplicationName", NAME)?;
    can.set_string("ApplicationDescription", if sk { "Obrázky a videá v Ultra Accessories" } else { "Pictures and videos in Ultra Accessories" })?;
    can.set_string("ApplicationIcon", &icon)?;
    let types = can.create("FileAssociations")?;
    for t in TYPES {
        types.set_string(format!(".{}", t.ext), class(t.ext))?;
    }
    CURRENT_USER.create(APPS)?.set_string(NAME, format!(r"{HOME}\Capabilities"))?;
    home.set_string("Entered", stamp)?;
    tell();
    Ok(())
}

/// Takes the entry out. Types the user has given to us keep their class, which then only hands files on, unless
/// `all`: that is for uninstalling, when there will be no program to hand them on.
pub fn leave(all: bool) {
    let mine: Vec<_> = TYPES.iter().filter(|t| all || !now(t.ext).is_some_and(|c| is_ours(&c))).collect();
    for t in &mine {
        if let Ok(k) = CURRENT_USER.options().read().write().open(format!(r"{CLASSES}\.{}\OpenWithProgids", t.ext)) {
            let _ = k.remove_value(class(t.ext));
        }
        let _ = CURRENT_USER.remove_tree(format!(r"{CLASSES}\{}", class(t.ext)));
    }
    if let Ok(k) = CURRENT_USER.options().read().write().open(APPS) {
        let _ = k.remove_value(NAME);
    }
    let _ = CURRENT_USER.remove_tree(format!(r"{HOME}\Capabilities"));
    if let Ok(k) = CURRENT_USER.create(HOME) {
        let _ = k.remove_value("Entered");
    }
    if all {
        let _ = CURRENT_USER.remove_tree(HOME);
    }
    tell();
}

#[derive(Serialize)]
pub struct Default {
    pub ext: &'static str,
    pub video: bool,
    pub ours: bool,
}
/// The main types, and whether Windows opens them with us.
pub fn state() -> Vec<Default> {
    TYPES.iter().filter(|t| t.main).map(|t| Default { ext: t.ext, video: t.kind == Kind::Video, ours: now(t.ext).is_some_and(|c| is_ours(&c)) }).collect()
}
/// Opens the page of the viewer in the settings of Windows. Only the user can choose there.
pub fn ask() -> Res<()> {
    shell::sta(|| shell::execute(&format!("ms-settings:defaultapps?registeredAppUser={}", NAME.replace(' ', "%20")), "", "").map(|_| ()))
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
            if name != NAME && !file.to_lowercase().ends_with("ultraaccessories.exe") && !out.iter().any(|(n, _)| *n == name) {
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
/// Opens a file with what opened its type before us, else with the first other program, else Windows asks.
pub fn hand_on(path: &str) -> Res<()> {
    let path = path.to_string();
    shell::sta(move || {
        let ext = model::kind(&path).map(|t| t.ext).unwrap_or_default();
        let before = CURRENT_USER.open(format!(r"{HOME}\Before")).and_then(|k| k.get_string(ext)).ok().filter(|c| !is_ours(c));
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

/// Windows' own extensions for what it cannot read by itself.
pub fn store(what: &str) -> Res<()> {
    let id = match what {
        "hevc" => w!("ms-windows-store://pdp/?ProductId=9NMZLZ57R3T7"),
        "heif" => w!("ms-windows-store://pdp/?ProductId=9PMMSR1CGPWG"),
        "raw" => w!("ms-windows-store://pdp/?ProductId=9NCTDW2W1BH8"),
        _ => return Err("?".into()),
    };
    let r = unsafe { ShellExecuteW(None, w!("open"), id, None, None, SW_SHOWNORMAL) };
    if r.0 as isize > 32 { Ok(()) } else { Err(text(windows::core::Error::from_thread())) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only in Wine, where the registry belongs to nobody.
    fn wine() -> bool {
        use windows::{core::s, Win32::System::LibraryLoader::*};
        unsafe { GetModuleHandleW(w!("ntdll.dll")).is_ok_and(|m| GetProcAddress(m, s!("wine_get_version")).is_some()) }
    }
    #[test]
    fn enters_and_leaves_without_a_trace() {
        if !wine() {
            return;
        }
        let class_of = |e: &str| CURRENT_USER.create(format!(r"{CLASSES}\.{e}")).unwrap();
        let old = CURRENT_USER.create(r"Software\Classes\Old.png\shell\open\command").unwrap();
        old.set_string("", "old.exe").unwrap();
        class_of("png").set_string("", "Old.png").unwrap();
        class_of("gif").set_string("", "Old.png").unwrap();
        enter(true).unwrap();
        let before = CURRENT_USER.open(format!(r"{HOME}\Before")).unwrap();
        assert_eq!(before.get_string("png").unwrap(), "Old.png");
        assert!(CURRENT_USER.open(APPS).unwrap().get_string(NAME).is_ok());
        assert!(CURRENT_USER.open(r"Software\Classes\UltraAccessories.png\shell\open\command").unwrap().get_string("").unwrap().ends_with("--view \"%1\""));
        assert!(!state().iter().any(|d| d.ours));
        // The user chooses us for one type.
        class_of("png").set_string("", "UltraAccessories.png").unwrap();
        assert_eq!(state().iter().filter(|d| d.ours).map(|d| d.ext).collect::<Vec<_>>(), ["png"]);
        // Entering again does not forget what was there.
        CURRENT_USER.open(HOME).unwrap();
        enter(false).unwrap();
        assert_eq!(before.get_string("png").unwrap(), "Old.png");
        leave(false);
        assert!(CURRENT_USER.open(r"Software\Classes\UltraAccessories.png\shell\open\command").is_ok());
        assert!(CURRENT_USER.open(r"Software\Classes\UltraAccessories.gif").is_err());
        assert!(CURRENT_USER.open(APPS).unwrap().get_string(NAME).is_err());
        leave(true);
        assert!(CURRENT_USER.open(r"Software\Classes\UltraAccessories.png").is_err() && CURRENT_USER.open(HOME).is_err());
        assert!(CURRENT_USER.open(r"Software\Classes\.png\OpenWithProgids").unwrap().get_string("UltraAccessories.png").is_err());
    }
}
