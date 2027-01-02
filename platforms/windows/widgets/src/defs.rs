//! The widgets that come with the program. They are written in the same format that others will use.
use crate::format::Def;

const ALL: [&str; 22] = [
    include_str!("../defs/discord.json"),
    include_str!("../defs/valorant.json"),
    include_str!("../defs/league.json"),
    include_str!("../defs/steam.json"),
    include_str!("../defs/steam-news.json"),
    include_str!("../defs/games.json"),
    include_str!("../defs/music.json"),
    include_str!("../defs/lyrics.json"),
    include_str!("../defs/unread.json"),
    include_str!("../defs/digital.json"),
    include_str!("../defs/clock.json"),
    include_str!("../defs/weather.json"),
    include_str!("../defs/calendar.json"),
    include_str!("../defs/agenda.json"),
    include_str!("../defs/reminders.json"),
    include_str!("../defs/screen.json"),
    include_str!("../defs/battery.json"),
    include_str!("../defs/system.json"),
    include_str!("../defs/processor.json"),
    include_str!("../defs/graphics.json"),
    include_str!("../defs/network.json"),
    include_str!("../defs/disks.json"),
];

/// Widgets about other programs, they come first.
pub fn app(id: &str) -> bool {
    ["discord", "valorant", "league", "steam", "steam-news", "games", "music", "lyrics", "unread"].contains(&id)
}
pub fn all(sk: bool) -> Vec<Def> {
    ALL.iter().filter_map(|j| Def::parse(j, sk).ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{data::Scope, format::SIZES, layout::{build, tests::Half}};

    #[test]
    fn all_are_right() {
        for sk in [true, false] {
            for j in ALL {
                let d = Def::parse(j, sk).unwrap_or_else(|e| panic!("{e}\n{}", &j[..120]));
                assert!(!d.note.is_empty());
                for s in SIZES {
                    let n = d.node(s).unwrap_or_else(|| panic!("{} has no {}", d.id, s.key()));
                    // With nothing known yet it must not break either.
                    for data in [serde_json::json!({}), crate::sample::data(sk)] {
                        build(n, Scope { data: &data, options: &serde_json::Value::Null, item: None, sk }, s.dips(), &Half);
                    }
                }
            }
        }
    }
}
