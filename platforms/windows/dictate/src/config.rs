//! The dictation's part of `island.cfg`, the settings file of all Ultra Accessories programs.

#[derive(Clone, PartialEq, Debug)]
pub struct Config {
    pub on: bool,
    pub key: Option<(u32, u32)>,
    pub glass: bool,
    pub lang: String,
}

impl Config {
    pub fn parse(s: &str) -> Config {
        let get = |k: &str| s.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('=')).filter(|(n, _)| n.trim() == k).map(|(_, v)| v.trim()).last();
        Config { on: get("dictate") == Some("1"), key: hotkey(get("dictate_key").unwrap_or("Win+Shift+D")), glass: get("style") != Some("solid"), lang: get("lang").unwrap_or("auto").into() }
    }
}

/// `Win+Shift+D` as `RegisterHotKey` modifiers and a virtual key code; the settings window lets nothing else in.
fn hotkey(s: &str) -> Option<(u32, u32)> {
    let (mods, key) = s.rsplit_once('+')?;
    let mut m = 0;
    for p in mods.split('+') {
        m |= match p {
            "Alt" => 1,
            "Ctrl" => 2,
            "Shift" => 4,
            "Win" => 8,
            _ => return None,
        };
    }
    let k = match key.as_bytes() {
        [b] if b.is_ascii_uppercase() || b.is_ascii_digit() => *b as u32,
        _ => 0x6f + key.strip_prefix('F')?.parse::<u32>().ok().filter(|n| (1..=24).contains(n))?,
    };
    Some((m, k))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn off_until_turned_on() {
        let c = Config::parse("");
        assert_eq!((c.on, c.key, c.glass), (false, Some((12, 0x44)), true));
        let c = Config::parse("\u{feff}dictate = 1\r\ndictate_key=Ctrl+Alt+F9\nstyle=solid");
        assert_eq!((c.on, c.key, c.glass), (true, Some((3, 0x78)), false));
        assert_eq!(Config::parse("dictate_key=").key, None);
    }
}
