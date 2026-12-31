//! The part of `island.cfg` that concerns screenshots.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum After {
    /// The island shows the picture, ready to be dragged away.
    Island,
    /// Straight into the marking up.
    Editor,
    /// Only the clipboard and the folder.
    Nothing,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Config {
    pub glass: bool,
    pub lang: String,
    /// Kept in the folder with screenshots; otherwise only for a day in ours.
    pub save: bool,
    pub after: After,
}

impl Config {
    pub fn parse(s: &str) -> Config {
        let get = |k: &str| s.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('=')).filter(|(n, _)| n.trim() == k).map(|(_, v)| v.trim()).next_back();
        let after = match get("shot_after") {
            Some("editor") => After::Editor,
            Some("none") => After::Nothing,
            _ => After::Island,
        };
        Config { glass: get("style") != Some("solid"), lang: get("lang").unwrap_or("auto").into(), save: get("shot_save") != Some("0"), after }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_its_keys() {
        let c = Config::parse("");
        assert!(c.save && c.glass && c.after == After::Island && c.lang == "auto");
        let c = Config::parse("\u{feff}shot_save = 0\r\nshot_after=editor\nstyle=solid\nlang=sk\n");
        assert!(!c.save && !c.glass && c.after == After::Editor && c.lang == "sk");
        assert_eq!(Config::parse("shot_after=none").after, After::Nothing);
    }
}
