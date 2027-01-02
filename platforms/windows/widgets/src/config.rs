//! The part of `island.cfg` that concerns the widgets.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Edge {
    Left,
    Right,
    Bottom,
}
#[derive(Clone, PartialEq, Debug)]
pub struct Config {
    pub on: bool,
    pub glass: bool,
    pub lang: String,
    /// Latitude and longitude; `None` asks Windows.
    pub place: Option<(f64, f64)>,
    /// Edge and icon size of our dock, which covers a part of the desktop.
    pub dock: Option<(Edge, f32)>,
    /// Our own file manager instead of Explorer.
    pub files: bool,
    /// Our own Task Manager instead of the one of Windows.
    pub tasks: bool,
    /// The colour chosen in our settings; `None` takes the one of Windows.
    pub accent: Option<[u8; 3]>,
    /// `Sort By > Snap to Grid` of the desktop.
    pub grid: bool,
    /// Words of songs may be looked up.
    pub lyrics: bool,
}
impl Config {
    pub fn parse(s: &str) -> Config {
        let get = |k: &str| s.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('=')).filter(|(n, _)| n.trim() == k).map(|(_, v)| v.trim()).next_back();
        let edge = match get("dock_pos") {
            Some("left") => Edge::Left,
            Some("right") => Edge::Right,
            _ => Edge::Bottom,
        };
        let place = |v: &str| {
            let (a, b) = v.split_once(',')?;
            let (a, b) = (a.trim().parse::<f64>().ok()?, b.trim().parse::<f64>().ok()?);
            (a.abs() <= 90.0 && b.abs() <= 180.0).then_some((a, b))
        };
        Config {
            on: get("widgets") != Some("0"),
            glass: get("style") != Some("solid"),
            lang: get("lang").unwrap_or("auto").into(),
            place: get("weather_place").and_then(place),
            dock: (get("dock") != Some("0")).then(|| (edge, get("dock_size").and_then(|n| n.parse::<f32>().ok()).filter(|n| n.is_finite()).unwrap_or(48.0).clamp(28.0, 80.0))),
            files: get("files") != Some("0"),
            tasks: get("tasks") != Some("0"),
            accent: crate::accent::chosen(s),
            lyrics: get("lyrics") != Some("0"),
            grid: get("desktop_sort") == Some("grid") && get("desktop") != Some("0"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values() {
        let c = Config::parse("");
        assert!(c.lyrics && !Config::parse("lyrics=0").lyrics);
        assert!(c.on && c.glass && c.files && c.place.is_none() && c.dock == Some((Edge::Bottom, 48.0)) && c.accent.is_none());
        assert!(Config::parse("accent=pink").accent.is_some());
        let c = Config::parse("\u{feff}widgets=0\r\nstyle = solid\nweather_place=48.15, 17.11\ndock_pos=left\ndock_size=900\nfiles=0");
        assert!(!c.on && !c.glass && !c.files && c.place == Some((48.15, 17.11)) && c.dock == Some((Edge::Left, 80.0)));
        assert!(Config::parse("dock=0\nweather_place=99,1").dock.is_none());
        assert_eq!(Config::parse("weather_place=99,1").place, None);
        let grid = |s| Config::parse(s).grid;
        assert!(grid("desktop_sort=grid") && !grid("") && !grid("desktop_sort=none") && !grid("desktop_sort=name") && !grid("desktop=0\ndesktop_sort=grid"));
    }
}
