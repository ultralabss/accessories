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
    /// The bubble is under the island; where that is joined to the edge it ends higher.
    pub attached: bool,
    /// What a video hears, and its pictures in a second.
    pub sound: bool,
    pub mic: bool,
    pub fps: u32,
}

impl Config {
    pub fn parse(s: &str) -> Config {
        let get = |k: &str| s.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('=')).filter(|(n, _)| n.trim() == k).map(|(_, v)| v.trim()).next_back();
        let after = match get("shot_after") {
            Some("editor") => After::Editor,
            Some("none") => After::Nothing,
            _ => After::Island,
        };
        Config { glass: get("style") != Some("solid"), lang: get("lang").unwrap_or("auto").into(), save: get("shot_save") != Some("0"), after, attached: get("placement") == Some("attached"), sound: get("video_sound") != Some("0"), mic: get("video_mic") == Some("1"), fps: if get("video_fps") == Some("30") { 30 } else { 60 } }
    }
}

/// The settings file with other values; all other lines stay as they are.
pub fn with(text: &str, values: &[(&str, &str)]) -> String {
    let key = |l: &str| l.trim_start_matches('\u{feff}').split_once('=').map(|(k, _)| k.trim().to_string());
    let mut out: Vec<String> = text.lines().filter(|l| key(l).is_none_or(|k| values.iter().all(|v| v.0 != k))).map(Into::into).collect();
    out.extend(values.iter().map(|(k, v)| format!("{k}={v}")));
    out.join("\n") + "\n"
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
        assert!(c.sound && !c.mic && c.fps == 60 && !c.attached);
        let c = Config::parse("video_sound=0\nvideo_mic=1\nvideo_fps=30\nplacement=attached");
        assert!(!c.sound && c.mic && c.fps == 30 && c.attached);
    }

    #[test]
    fn remembers_only_its_own() {
        assert_eq!(with("\u{feff}style=solid\r\nvideo_mic=0\n# note\n", &[("video_mic", "1"), ("video_sound", "0")]), "\u{feff}style=solid\n# note\nvideo_mic=1\nvideo_sound=0\n");
        assert_eq!(with("", &[("a", "1")]), "a=1\n");
    }
}
