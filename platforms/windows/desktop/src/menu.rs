//! "Sort By" in the menu of the desktop. Only entries in the user's registry that start this program;
//! no code of ours runs in Explorer.
use crate::layout::{Sort, ALL};
use windows_registry::{Result, CURRENT_USER};

const KEY: &str = r"Software\Classes\DesktopBackground\Shell\UltraAccessories.SortBy";
const SEPARATOR_BEFORE: u32 = 0x20;

/// `command` starts this program; the value from `ALL` is added to it.
pub fn add(command: &str, now: Option<Sort>, check: &str) -> Result<()> {
    let k = CURRENT_USER.create(KEY)?;
    k.set_string("MUIVerb", "Sort By")?;
    k.set_string("SubCommands", "")?;
    k.set_string("Position", "Top")?;
    for (n, (sort, value, label)) in ALL.iter().enumerate() {
        // Windows shows them in the order of these names.
        let e = k.create(format!(r"shell\{:02}{value}", n + 1))?;
        e.set_string("MUIVerb", label)?;
        if matches!(sort, Sort::Name | Sort::Az) {
            e.set_u32("CommandFlags", SEPARATOR_BEFORE)?;
        }
        if now == Some(*sort) {
            e.set_string("Icon", check)?;
        } else {
            let _ = e.remove_value("Icon");
        }
        e.create("command")?.set_string("", format!("{command} {value}"))?;
    }
    Ok(())
}
/// The entry of the widgets, which take it away themselves unless they were ended the hard way.
pub fn remove_widgets() {
    let _ = CURRENT_USER.remove_tree(r"Software\Classes\DesktopBackground\Shell\UltraAccessories.Widgets");
}
pub fn remove() {
    let _ = CURRENT_USER.remove_tree(KEY);
}
#[cfg(test)]
pub fn exists() -> bool {
    CURRENT_USER.open(KEY).is_ok()
}
