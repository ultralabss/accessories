//! Ultra View among the programs of Windows (`ultra_files::defaults`).
use crate::model::{Kind, TYPES};
use serde::Serialize;
use ultra_files::{
    defaults::{App, Kind as Type},
    shell::{text, Res},
};
use windows::{
    core::w,
    Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
};
pub use ultra_files::defaults::{names, open_with};

pub const NAME: &str = "Ultra View";
fn app() -> App {
    App {
        name: NAME,
        part: "--view",
        home: r"Software\Ultra Accessories\Viewer",
        about: ["Obrázky a videá v Ultra Accessories", "Pictures and videos in Ultra Accessories"],
        types: TYPES.iter().map(|t| Type { ext: t.ext, label: if t.kind == Kind::Picture { ["Obrázok", "Picture"] } else { ["Video", "Video"] } }).collect(),
    }
}
pub fn enter(sk: bool) -> windows::core::Result<()> {
    app().enter(sk)
}
/// `all` is for uninstalling, see `App::leave`.
pub fn leave(all: bool) {
    app().leave(all);
}
pub fn ask() -> Res<()> {
    app().ask()
}
pub fn hand_on(path: &str) -> Res<()> {
    app().hand_on(path)
}

#[derive(Serialize)]
pub struct Default {
    pub ext: &'static str,
    pub video: bool,
    pub ours: bool,
}
/// The main types, and whether Windows opens them with us.
pub fn state() -> Vec<Default> {
    let app = app();
    TYPES.iter().filter(|t| t.main).map(|t| Default { ext: t.ext, video: t.kind == Kind::Video, ours: app.is(t.ext) }).collect()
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
    use windows::core::w;
    use windows_registry::CURRENT_USER;

    const CLASSES: &str = r"Software\Classes";
    const HOME: &str = r"Software\Ultra Accessories\Viewer";
    const APPS: &str = r"Software\RegisteredApplications";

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
