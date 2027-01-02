//! Ultra Text among the programs of Windows (`ultra_files::defaults`).
use crate::types::TYPES;
use serde::Serialize;
pub use ultra_files::defaults::{names, open_with};
use ultra_files::{
    defaults::{App, Kind},
    shell::Res,
};

pub const NAME: &str = "Ultra Text";
fn app() -> App {
    App {
        name: NAME,
        part: "--text",
        home: r"Software\Ultra Accessories\Text",
        about: ["Textové súbory v Ultra Accessories", "Text files in Ultra Accessories"],
        types: TYPES.iter().map(|t| Kind { ext: t.ext, label: ["Súbor", "File"] }).collect(),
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
    pub ours: bool,
}
/// The types people have most, and whether Windows opens them with us.
pub fn state() -> Vec<Default> {
    let app = app();
    TYPES.iter().filter(|t| t.main).take(9).map(|t| Default { ext: t.ext, ours: app.is(t.ext) }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_registry::CURRENT_USER;

    /// Only in Wine, where the registry belongs to nobody.
    fn wine() -> bool {
        use windows::{core::{s, w}, Win32::System::LibraryLoader::*};
        unsafe { GetModuleHandleW(w!("ntdll.dll")).is_ok_and(|m| GetProcAddress(m, s!("wine_get_version")).is_some()) }
    }
    #[test]
    fn enters_and_leaves_without_a_trace() {
        if !wine() {
            return;
        }
        let class = CURRENT_USER.create(r"Software\Classes\.json").unwrap();
        class.set_string("", "Old.json").unwrap();
        enter(true).unwrap();
        let ours = r"Software\Classes\UltraAccessories.json";
        assert!(CURRENT_USER.open(format!(r"{ours}\shell\open\command")).unwrap().get_string("").unwrap().ends_with("--text \"%1\""));
        assert_eq!(class.get_string("").unwrap(), "Old.json");
        assert!(!state().iter().any(|d| d.ours));
        class.set_string("", "UltraAccessories.json").unwrap();
        assert_eq!(state().iter().filter(|d| d.ours).map(|d| d.ext).collect::<Vec<_>>(), ["json"]);
        leave(true);
        assert!(CURRENT_USER.open(ours).is_err() && CURRENT_USER.open(r"Software\Ultra Accessories\Text").is_err());
    }
}
