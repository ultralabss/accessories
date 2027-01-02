//! Names and icons of our own programs. They all run from one exe, so Windows would show one name and one icon for all of
//! them. Used by `bar/src/apps.rs`, and through it by everything that lists programs.

/// A part of the exe that has a window of its own.
pub struct Own {
    /// `own:<key>` is its place among the programs: what opens it and gives its icon.
    pub key: &'static str,
    /// The argument its process is started with.
    pub part: &'static str,
    pub sk: &'static str,
    pub en: &'static str,
    /// PNG, 256 x 256, drawn by `apps/make.mjs`.
    pub icon: &'static [u8],
}
macro_rules! own {
    ($key:literal, $part:literal, $sk:literal, $en:literal) => {
        Own { key: $key, part: $part, sk: $sk, en: $en, icon: include_bytes!(concat!("apps/", $key, ".png")) }
    };
}
pub static ALL: &[Own] = &[
    own!("files", "--files", "Súbory", "Files"),
    own!("tasks", "--tasks", "Správca úloh", "Task Manager"),
    own!("settings", "--settings", "Nastavenia", "Settings"),
    own!("setup", "--setup", "Úvodné nastavenie", "First setup"),
    own!("view", "--view", "Ultra View", "Ultra View"),
    own!("text", "--text", "Ultra Text", "Ultra Text"),
    own!("shot", "--shot", "Snímky", "Screenshots"),
    own!("drop", "--drop", "uDrop", "uDrop"),
];
/// By `own:<key>`.
pub fn get(open: &str) -> Option<&'static Own> {
    let key = open.strip_prefix("own:")?;
    ALL.iter().find(|o| o.key == key)
}
/// By the argument of the process. Started without one, or by Windows, the exe shows the settings if anything.
pub fn of(part: &str) -> Option<&'static Own> {
    let part = if matches!(part, "" | "--autostart") { "--settings" } else { part };
    ALL.iter().find(|o| o.part == part)
}
