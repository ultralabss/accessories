//! The part of `island.cfg` that concerns the desktop.
use crate::layout::Sort;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Config {
    pub on: bool,
    /// `None` until something is chosen; then the icons lie as Windows has them.
    pub sort: Option<Sort>,
    /// Edge and icon size of our dock, which covers a part of the desktop.
    pub dock: Option<(Edge, i32)>,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Edge {
    Left,
    Right,
    Bottom,
}

impl Config {
    pub fn parse(s: &str) -> Config {
        let get = |k: &str| s.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('=')).filter(|(n, _)| n.trim() == k).map(|(_, v)| v.trim()).next_back();
        let edge = match get("dock_pos") {
            Some("left") => Edge::Left,
            Some("right") => Edge::Right,
            _ => Edge::Bottom,
        };
        Config {
            on: get("desktop") != Some("0"),
            sort: get("desktop_sort").and_then(Sort::parse),
            dock: (get("dock") != Some("0")).then(|| (edge, get("dock_size").and_then(|n| n.parse().ok()).unwrap_or(48).clamp(28, 80))),
        }
    }
}

/// Changes one line and leaves the others as they are.
pub fn with(text: &str, key: &str, value: &str) -> String {
    let mut out: String = text.trim_start_matches('\u{feff}').lines().filter(|l| l.split_once('=').is_none_or(|(k, _)| k.trim() != key)).map(|l| format!("{l}\n")).collect();
    out += &format!("{key}={value}\n");
    out
}
/// A reader never sees half of the file.
pub fn write(path: &Path, text: &str) -> std::io::Result<()> {
    let tmp = path.with_extension("desktop.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values() {
        assert_eq!(Config::parse(""), Config { on: true, sort: None, dock: Some((Edge::Bottom, 48)) });
        assert_eq!(Config::parse("\u{feff}desktop=0\r\ndesktop_sort = za\r\ndock=0\n"), Config { on: false, sort: Some(Sort::Za), dock: None });
        assert_eq!(with("a=1\ndesktop_sort=az\n# x", "desktop_sort", "none"), "a=1\n# x\ndesktop_sort=none\n");
    }
}
