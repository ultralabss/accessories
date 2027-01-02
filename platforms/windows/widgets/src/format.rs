//! What a widget is: a description in JSON without any code, see FORMAT.md. It is read with exact
//! messages about what is wrong and where, as a person or an AI may have written it.
use crate::data::{Expr, Template};
use serde_json::{Map, Value};
use std::collections::BTreeSet;

pub const FORMAT: u64 = 1;
/// Limits, so that no description can hold the program up.
const NODES: usize = 400;
const DEPTH: usize = 14;
const LETTERS: usize = 400;
/// Repetitions of one template.
pub const REPEAT: usize = 48;
/// Everything a widget may read.
pub const SOURCES: [&str; 18] = ["clock", "weather", "calendar", "system", "disks", "battery", "devices", "screen", "reminders", "discord", "valorant", "steam", "music", "unread", "lyrics", "steamgame", "league", "games"];
pub const ACTIONS: [&str; 7] = ["clock", "weather", "tasks", "network", "files", "power", "reminders"];
/// What a part of a widget can do when it is pressed; some need to know with what, after a colon.
pub const PRESSES: [&str; 16] = [
    "discord.open", "discord.connect", "discord.mute", "discord.deafen", "discord.leave",
    "valorant.play", "valorant.status", "steam.open", "steam.play",
    "music.toggle", "music.previous", "music.next", "unread.open", "steam.news", "league.play", "league.status",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Size {
    Small,
    Medium,
    Large,
}
pub const SIZES: [Size; 3] = [Size::Small, Size::Medium, Size::Large];
/// Side of the small one, and what lies between two.
pub const CELL: f32 = 160.0;
pub const GAP: f32 = 16.0;
impl Size {
    pub fn key(self) -> &'static str {
        ["small", "medium", "large"][self as usize]
    }
    pub fn parse(s: &str) -> Option<Size> {
        SIZES.into_iter().find(|z| z.key() == s)
    }
    pub fn dips(self) -> (f32, f32) {
        let wide = 2.0 * CELL + GAP;
        match self {
            Size::Small => (CELL, CELL),
            Size::Medium => (wide, CELL),
            Size::Large => (wide, wide),
        }
    }
}

/// Colours that fit dark and light glass; `Rgb` is the same on both.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tone {
    Primary,
    Secondary,
    Faint,
    /// Barely there: tracks and backgrounds.
    Track,
    Accent,
    /// Written on the accent colour.
    OnAccent,
    Blue,
    Orange,
    Aqua,
    Yellow,
    Magenta,
    Green,
    Violet,
    Red,
    /// The colour of the writing, this many percent of it.
    Shade(u8),
    Rgb([u8; 3]),
}
pub fn tone(s: &str) -> Option<Tone> {
    use Tone::*;
    Some(match s {
        "primary" => Primary,
        "secondary" => Secondary,
        "faint" => Faint,
        "track" => Track,
        "accent" => Accent,
        "on-accent" => OnAccent,
        "blue" => Blue,
        "orange" => Orange,
        "aqua" => Aqua,
        "yellow" => Yellow,
        "magenta" => Magenta,
        "green" => Green,
        "violet" => Violet,
        "red" => Red,
        s if s.starts_with("shade-") => Shade(s[6..].parse().ok().filter(|n| *n <= 100)?),
        _ => {
            let h = s.strip_prefix('#').filter(|h| h.len() == 6 && h.is_ascii())?;
            let n = u32::from_str_radix(h, 16).ok()?;
            Rgb([(n >> 16) as u8, (n >> 8) as u8, n as u8])
        }
    })
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Axis {
    Row,
    Column,
    Stack,
}
/// -1 left or top, 0 in the middle, 1 right or bottom.
pub type Align = i32;

#[derive(Clone, Debug)]
pub struct Node {
    pub kind: Kind,
    /// Share of the room that is left over.
    pub grow: f32,
    pub width: Option<f32>,
    pub height: Option<f32>,
    /// Above and below, left and right.
    pub pad: [f32; 2],
    pub fill: Option<Template>,
    pub round: f32,
    pub when: Option<Expr>,
    pub align: Option<Align>,
    pub valign: Option<Align>,
    /// Reaches to the right edge of the widget, past its margin.
    pub edge: bool,
    /// What a press on it does.
    pub press: Option<Template>,
}
#[derive(Clone, Debug)]
pub enum Kind {
    Group { axis: Axis, kids: Vec<Node>, gap: f32, each: Option<Each>, side: bool },
    Text { text: Template, size: f32, weight: i32, color: Template, lines: usize },
    /// `full`: not only its outline, and weather in its colours.
    Icon { name: Template, size: f32, color: Template, full: bool },
    /// A picture that a source gives out, such as the icon of a program.
    /// With `cover` it fills its room and is cut where it is too long.
    Picture { key: Template, size: f32, cover: bool },
    /// Tall digits, as high as there is room.
    Digits { text: Template, color: Template },
    /// Sixty lines around the whole widget, `at` is the darkest one.
    Ticks { at: Expr },
    Ring { value: Expr, color: Template, thick: f32, inside: Option<Box<Node>> },
    /// From one share to another.
    Bar { from: Option<Expr>, value: Expr, color: Template, thick: f32 },
    Graph { lines: Vec<(Expr, Template)>, max: Option<Expr>, columns: bool, scale: Vec<Template>, times: Vec<(f32, Template)> },
    Watch { seconds: Expr, numbers: bool },
    Space,
}
#[derive(Clone, Debug)]
pub struct Each {
    pub list: Expr,
    pub skip: usize,
    pub take: usize,
}

#[derive(Clone, Debug)]
pub struct Switch {
    pub key: String,
    pub name: String,
    pub on: bool,
}
#[derive(Clone, Debug)]
pub struct Def {
    pub id: String,
    pub name: String,
    pub note: String,
    pub icon: String,
    pub click: Option<String>,
    pub switches: Vec<Switch>,
    pub sizes: Vec<(Size, Node)>,
    /// A colour poured into the glass, and how much of it.
    pub back: Option<(Template, f32)>,
}

type Res<T> = Result<T, String>;

struct Reader {
    sk: bool,
    nodes: usize,
    /// Names of switches, which may be read as `option.<key>`.
    switches: Vec<String>,
}
fn bad<T>(at: &str, s: impl std::fmt::Display) -> Res<T> {
    Err(format!("{at}: {s}"))
}
fn object<'a>(v: &'a Value, at: &str) -> Res<&'a Map<String, Value>> {
    v.as_object().ok_or_else(|| format!("{at}: must be an object"))
}
/// A misspelt key would otherwise be ignored without a word.
fn known(m: &Map<String, Value>, at: &str, keys: &[&str]) -> Res<()> {
    match m.keys().find(|k| !keys.contains(&k.as_str())) {
        Some(k) => bad(at, format!("unknown key \"{k}\", allowed are {}", keys.join(", "))),
        None => Ok(()),
    }
}
fn number(m: &Map<String, Value>, at: &str, k: &str, (low, high): (f32, f32), or: f32) -> Res<f32> {
    let Some(v) = m.get(k) else { return Ok(or) };
    match v.as_f64().map(|n| n as f32).filter(|n| (low..=high).contains(n)) {
        Some(n) => Ok(n),
        None => bad(at, format!("{k} must be a number from {low} to {high}")),
    }
}
fn pick<T: Copy>(m: &Map<String, Value>, at: &str, k: &str, all: &[(&str, T)]) -> Res<Option<T>> {
    let Some(v) = m.get(k) else { return Ok(None) };
    match all.iter().find(|a| v.as_str() == Some(a.0)) {
        Some(a) => Ok(Some(a.1)),
        None => bad(at, format!("{k} must be one of {}", all.iter().map(|a| a.0).collect::<Vec<_>>().join(", "))),
    }
}

impl Reader {
    /// A text, or one for each language.
    fn words(&self, v: &Value, at: &str) -> Res<String> {
        let s = match v {
            Value::Object(m) => {
                known(m, at, &["en", "sk"])?;
                m.get(if self.sk { "sk" } else { "en" }).or(m.get("en")).and_then(|v| v.as_str())
            }
            v => v.as_str(),
        };
        match s {
            Some(s) if s.chars().count() <= LETTERS => Ok(s.into()),
            Some(_) => bad(at, format!("longer than {LETTERS} letters")),
            None => bad(at, "must be a text, or {\"en\": \"...\", \"sk\": \"...\"}"),
        }
    }
    fn paths(&self, p: &[&str], at: &str, item: bool) -> Res<()> {
        for path in p {
            let first = path.split('.').next().unwrap_or("");
            let ok = match first {
                "item" => item,
                "option" => self.switches.iter().any(|s| path.strip_prefix("option.") == Some(s)),
                s => SOURCES.contains(&s),
            };
            if !ok {
                return bad(at, format!("\"{path}\" is not known; data are {}, item.* inside each, and option.* of a switch", SOURCES.join(".*, ") + ".*"));
            }
        }
        Ok(())
    }
    fn template(&self, v: &Value, at: &str, item: bool) -> Res<Template> {
        let t = Template::parse(&self.words(v, at)?).map_err(|e| format!("{at}: {e}"))?;
        self.paths(&t.paths(), at, item)?;
        Ok(t)
    }
    fn color(&self, m: &Map<String, Value>, k: &str, at: &str, item: bool, or: &str) -> Res<Template> {
        let Some(v) = m.get(k) else { return Ok(Template::plain(or)) };
        let at = format!("{at}.{k}");
        let t = self.template(v, &at, item)?;
        match t.constant() {
            Some(s) if tone(s).is_none() => bad(&at, format!("\"{s}\" is not a colour; use primary, secondary, faint, track, accent, on-accent, blue, orange, aqua, yellow, magenta, green, violet, red, shade-1 to shade-100 or #rrggbb")),
            _ => Ok(t),
        }
    }
    fn expr(&self, v: &Value, at: &str, item: bool) -> Res<Expr> {
        let e = match v {
            Value::Number(_) | Value::Bool(_) => Ok(Expr::constant(v.clone())),
            Value::String(s) if s.len() <= LETTERS => Expr::parse(s),
            _ => Err("must be a number or the name of a value".into()),
        };
        let e = e.map_err(|e| format!("{at}: {e}"))?;
        self.paths(&e.paths(), at, item)?;
        Ok(e)
    }

    fn press(&self, v: &Value, at: &str, item: bool) -> Res<Template> {
        let s = v.as_str().unwrap_or("");
        let what = s.split(':').next().unwrap_or("");
        if !ACTIONS.iter().chain(&PRESSES).any(|a| *a == what) {
            return bad(at, format!("\"{what}\" is not one of {}", ACTIONS.iter().chain(&PRESSES).copied().collect::<Vec<_>>().join(", ")));
        }
        self.template(v, at, item)
    }
    fn node(&mut self, v: &Value, at: &str, depth: usize, item: bool) -> Res<Node> {
        const COMMON: [&str; 11] = ["press", "grow", "width", "height", "pad", "fill", "round", "when", "align", "valign", "edge"];
        const KINDS: [&str; 13] = ["row", "column", "stack", "text", "icon", "picture", "digits", "ring", "bar", "graph", "clock", "ticks", "space"];
        let m = object(v, at)?;
        self.nodes += 1;
        if self.nodes > NODES {
            return bad(at, format!("more than {NODES} elements"));
        }
        if depth > DEPTH {
            return bad(at, format!("nested deeper than {DEPTH}"));
        }
        let kinds: Vec<_> = KINDS.into_iter().filter(|k| m.contains_key(*k)).collect();
        let [kind] = kinds[..] else {
            return bad(at, format!("needs exactly one of {}", KINDS.join(", ")));
        };
        let own: &[&str] = match kind {
            "row" | "column" | "stack" => &["gap", "each", "skip", "take", "side"],
            "text" => &["size", "weight", "color", "lines"],
            "icon" => &["size", "color", "full"],
            "picture" => &["size", "cover"],
            "digits" => &["color"],
            "ring" => &["color", "thick", "inside"],
            "bar" => &["from", "color", "thick"],
            "graph" => &["color", "max", "columns", "scale", "times"],
            "clock" => &["seconds", "numbers"],
            _ => &[],
        };
        known(m, at, &[&[kind], own, &COMMON].concat())?;
        let here = &m[kind];
        let yes = |k: &str| m.get(k) == Some(&Value::Bool(true));
        let down = format!("{at}.{kind}");
        let k = match kind {
            "row" | "column" | "stack" => {
                let axis = match kind {
                    "row" => Axis::Row,
                    "column" => Axis::Column,
                    _ => Axis::Stack,
                };
                let list = here.as_array().ok_or_else(|| format!("{down}: must be a list"))?;
                let each = match m.get("each") {
                    None if m.contains_key("take") || m.contains_key("skip") => return bad(at, "take and skip need each"),
                    None => None,
                    Some(e) => {
                        if list.len() != 1 {
                            return bad(&down, "with each it holds exactly one element, which is repeated");
                        }
                        Some(Each { list: self.expr(e, &format!("{at}.each"), item)?, skip: number(m, at, "skip", (0.0, 1000.0), 0.0)? as usize, take: number(m, at, "take", (1.0, REPEAT as f32), REPEAT as f32)? as usize })
                    }
                };
                let inside = item || each.is_some();
                let kids = list.iter().enumerate().map(|(n, v)| self.node(v, &format!("{down}[{n}]"), depth + 1, inside)).collect::<Res<_>>()?;
                Kind::Group { axis, kids, gap: number(m, at, "gap", (0.0, 100.0), 0.0)?, each, side: yes("side") }
            }
            "text" => Kind::Text {
                text: self.template(here, &down, item)?,
                size: number(m, at, "size", (7.0, 160.0), 13.0)?,
                weight: number(m, at, "weight", (100.0, 900.0), 500.0)? as i32,
                color: self.color(m, "color", at, item, "primary")?,
                lines: number(m, at, "lines", (1.0, 8.0), 1.0)? as usize,
            },
            "icon" => {
                let name = self.template(here, &down, item)?;
                if let Some(s) = name.constant().filter(|s| crate::names::find(s).is_none()) {
                    return bad(&down, format!("there is no icon \"{s}\"; there are {}", crate::names::all()));
                }
                Kind::Icon { name, size: number(m, at, "size", (8.0, 160.0), 18.0)?, color: self.color(m, "color", at, item, "primary")?, full: yes("full") }
            }
            "picture" => Kind::Picture { key: self.template(here, &down, item)?, size: number(m, at, "size", (8.0, 160.0), 20.0)?, cover: yes("cover") },
            "digits" => Kind::Digits { text: self.template(here, &down, item)?, color: self.color(m, "color", at, item, "primary")? },
            "ticks" => Kind::Ticks { at: self.expr(here, &down, item)? },
            "ring" => Kind::Ring {
                value: self.expr(here, &down, item)?,
                color: self.color(m, "color", at, item, "accent")?,
                thick: number(m, at, "thick", (1.0, 30.0), 6.0)?,
                inside: m.get("inside").map(|v| self.node(v, &format!("{at}.inside"), depth + 1, item)).transpose()?.map(Box::new),
            },
            "bar" => Kind::Bar {
                from: m.get("from").map(|v| self.expr(v, &format!("{at}.from"), item)).transpose()?,
                value: self.expr(here, &down, item)?,
                color: self.color(m, "color", at, item, "accent")?,
                thick: number(m, at, "thick", (1.0, 24.0), 6.0)?,
            },
            "graph" => {
                let one = |s: &Self, v: &Value, at: &str, c: &Value| -> Res<(Expr, Template)> {
                    let m = Map::from_iter([("color".to_string(), c.clone())]);
                    Ok((s.expr(v, at, item)?, s.color(&m, "color", at, item, "accent")?))
                };
                let lines = match here {
                    Value::Array(l) if (1..=4).contains(&l.len()) => l
                        .iter()
                        .enumerate()
                        .map(|(n, v)| {
                            let at = format!("{down}[{n}]");
                            let m = object(v, &at)?;
                            known(m, &at, &["values", "color"])?;
                            one(self, m.get("values").unwrap_or(&Value::Null), &at, m.get("color").unwrap_or(&"accent".into()))
                        })
                        .collect::<Res<_>>()?,
                    Value::Array(_) => return bad(&down, "holds one to four lines"),
                    v => vec![one(self, v, &down, m.get("color").unwrap_or(&"accent".into()))?],
                };
                let list = |k: &str| match m.get(k) {
                    None => Ok(&[][..]),
                    Some(Value::Array(l)) if l.len() <= 8 => Ok(&l[..]),
                    _ => bad(at, format!("{k} must be a list of at most 8")),
                };
                let scale = list("scale")?.iter().enumerate().map(|(n, v)| self.template(v, &format!("{at}.scale[{n}]"), item)).collect::<Res<_>>()?;
                let times = list("times")?
                    .iter()
                    .enumerate()
                    .map(|(n, v)| {
                        let at = format!("{at}.times[{n}]");
                        let m = object(v, &at)?;
                        known(m, &at, &["at", "text"])?;
                        Ok((number(m, &at, "at", (0.0, 1.0), 0.0)?, self.template(m.get("text").unwrap_or(&Value::Null), &at, item)?))
                    })
                    .collect::<Res<_>>()?;
                Kind::Graph { lines, max: m.get("max").map(|v| self.expr(v, &format!("{at}.max"), item)).transpose()?, columns: yes("columns"), scale, times }
            }
            "clock" => Kind::Watch {
                seconds: m.get("seconds").map(|v| self.expr(v, &format!("{at}.seconds"), item)).transpose()?.unwrap_or(Expr::constant(false.into())),
                numbers: yes("numbers"),
            },
            _ => Kind::Space,
        };
        let pad = match m.get("pad") {
            None => [0.0; 2],
            Some(Value::Array(l)) if l.len() == 2 => {
                let n = |i: usize| l[i].as_f64().map(|n| n as f32).filter(|n| (0.0..=100.0).contains(n));
                match (n(0), n(1)) {
                    (Some(a), Some(b)) => [a, b],
                    _ => return bad(at, "pad must be numbers from 0 to 100"),
                }
            }
            Some(_) => [number(m, at, "pad", (0.0, 100.0), 0.0)?; 2],
        };
        let size = |k: &str| if m.contains_key(k) { number(m, at, k, (0.0, 400.0), 0.0).map(Some) } else { Ok(None) };
        Ok(Node {
            grow: number(m, at, "grow", (0.0, 100.0), if kind == "space" && !m.contains_key("width") && !m.contains_key("height") { 1.0 } else { 0.0 })?,
            width: size("width")?,
            height: size("height")?,
            pad,
            fill: if m.contains_key("fill") { Some(self.color(m, "fill", at, item, "track")?) } else { None },
            round: number(m, at, "round", (0.0, 100.0), 0.0)?,
            when: m.get("when").map(|v| self.expr(v, &format!("{at}.when"), item)).transpose()?,
            align: pick(m, at, "align", &[("left", -1), ("center", 0), ("right", 1)])?,
            valign: pick(m, at, "valign", &[("top", -1), ("center", 0), ("bottom", 1)])?,
            edge: yes("edge"),
            press: m.get("press").map(|v| self.press(v, &format!("{at}.press"), item)).transpose()?,
            kind: k,
        })
    }
}

impl Def {
    /// `sk`: texts in Slovak, where there are some, otherwise in English.
    pub fn parse(json: &str, sk: bool) -> Res<Def> {
        if json.len() > 200_000 {
            return Err("the file is larger than 200 kB".into());
        }
        let v: Value = serde_json::from_str(json).map_err(|e| format!("not valid JSON: {e}"))?;
        let m = object(&v, "widget")?;
        known(m, "widget", &["format", "id", "name", "note", "icon", "click", "switches", "sizes", "back"])?;
        if m.get("format").and_then(|f| f.as_u64()) != Some(FORMAT) {
            return bad("format", format!("must be {FORMAT}"));
        }
        let mut r = Reader { sk, nodes: 0, switches: vec![] };
        let word = |k: &str| m.get(k).map_or_else(|| bad(k, "is missing"), |v| r.words(v, k));
        let id = word("id")?;
        if id.is_empty() || id.len() > 60 || !id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') {
            return bad("id", "only a-z, 0-9 and -, at most 60");
        }
        let (name, icon) = (word("name")?, word("icon")?);
        let note = m.get("note").map_or(Ok(String::new()), |v| r.words(v, "note"))?;
        if crate::names::find(&icon).is_none() {
            return bad("icon", format!("there is no icon \"{icon}\""));
        }
        let click = m.get("click").map(|v| r.words(v, "click")).transpose()?;
        if let Some(c) = click.as_ref().filter(|c| !ACTIONS.iter().chain(&PRESSES).any(|a| a == c)) {
            return bad("click", format!("\"{c}\" is not one of {}", ACTIONS.iter().chain(&PRESSES).copied().collect::<Vec<_>>().join(", ")));
        }
        let mut switches = vec![];
        for (n, v) in m.get("switches").and_then(|v| v.as_array()).into_iter().flatten().enumerate() {
            let at = format!("switches[{n}]");
            let m = object(v, &at)?;
            known(m, &at, &["key", "name", "on"])?;
            let key = m.get("key").and_then(|k| k.as_str()).filter(|k| !k.is_empty() && k.len() < 40 && k.bytes().all(|b| b.is_ascii_lowercase()));
            let Some(key) = key else { return bad(&at, "key must be letters a-z") };
            switches.push(Switch { key: key.into(), name: r.words(m.get("name").unwrap_or(&Value::Null), &format!("{at}.name"))?, on: m.get("on") == Some(&Value::Bool(true)) });
        }
        if switches.len() > 6 {
            return bad("switches", "at most 6");
        }
        r.switches = switches.iter().map(|s| s.key.clone()).collect();
        let back = match m.get("back") {
            None => None,
            Some(v) => {
                let m = object(v, "back")?;
                known(m, "back", &["color", "strength"])?;
                Some((r.color(m, "color", "back", false, "#000000")?, number(m, "back", "strength", (0.0, 1.0), 0.9)?))
            }
        };
        let all = object(m.get("sizes").unwrap_or(&Value::Null), "sizes")?;
        known(all, "sizes", &SIZES.map(|s| s.key()))?;
        let mut sizes = vec![];
        for s in SIZES {
            if let Some(v) = all.get(s.key()) {
                r.nodes = 0;
                sizes.push((s, r.node(v, &format!("sizes.{}", s.key()), 0, false)?));
            }
        }
        if sizes.is_empty() {
            return bad("sizes", "needs at least one of small, medium, large");
        }
        Ok(Def { id, name, note, icon, click, switches, sizes, back })
    }
    pub fn node(&self, s: Size) -> Option<&Node> {
        self.sizes.iter().find(|z| z.0 == s).map(|z| &z.1)
    }
    /// What this size reads, so that only that is looked up. Also what to tell the user before a
    /// widget of somebody else is added.
    pub fn uses(&self, s: Size) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        if let Some(n) = self.node(s) {
            self.back.iter().for_each(|b| out.extend(b.0.paths().iter().filter_map(|p| p.split('.').next()).filter(|p| SOURCES.contains(p)).map(String::from)));
            n.uses(&mut out);
        }
        out
    }
}
impl Node {
    fn uses(&self, out: &mut BTreeSet<String>) {
        let mut add = |p: Vec<&str>| out.extend(p.iter().filter_map(|p| p.split('.').next()).filter(|p| SOURCES.contains(p)).map(String::from));
        self.when.iter().for_each(|e| add(e.paths()));
        self.fill.iter().chain(&self.press).for_each(|t| add(t.paths()));
        match &self.kind {
            Kind::Group { kids, each, .. } => {
                each.iter().for_each(|e| add(e.list.paths()));
                kids.iter().for_each(|k| k.uses(out));
            }
            Kind::Text { text, color, .. } => [text, color].iter().for_each(|t| add(t.paths())),
            Kind::Icon { name, color, .. } => [name, color].iter().for_each(|t| add(t.paths())),
            Kind::Digits { text, color } => [text, color].iter().for_each(|t| add(t.paths())),
            Kind::Picture { key, .. } => add(key.paths()),
            Kind::Ticks { at } => add(at.paths()),
            Kind::Ring { value, color, inside, .. } => {
                add(value.paths());
                add(color.paths());
                inside.iter().for_each(|k| k.uses(out));
            }
            Kind::Bar { from, value, color, .. } => {
                from.iter().for_each(|e| add(e.paths()));
                add(value.paths());
                add(color.paths());
            }
            Kind::Graph { lines, max, scale, times, .. } => {
                scale.iter().chain(times.iter().map(|t| &t.1)).for_each(|t| add(t.paths()));
                max.iter().for_each(|e| add(e.paths()));
                lines.iter().for_each(|l| add([l.0.paths(), l.1.paths()].concat()));
            }
            Kind::Watch { .. } => {
                out.insert("clock".into());
            }
            Kind::Space => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(node: &str) -> Res<Def> {
        Def::parse(&format!(r#"{{"format":1,"id":"a","name":{{"en":"A","sk":"Á"}},"icon":"clock","switches":[{{"key":"big","name":"Big","on":true}}],"sizes":{{"small":{node}}}}}"#), true)
    }
    fn wrong(node: &str) -> String {
        with(node).unwrap_err()
    }

    #[test]
    fn reads() {
        let d = with(r#"{"column":[{"text":"{system.cpu|percent} %","when":"option.big"},{"row":[{"text":"{item.temp}"}],"each":"weather.hours","take":3},{"space":true}]}"#).unwrap();
        assert_eq!((d.name.as_str(), d.uses(Size::Small).into_iter().collect::<Vec<_>>()), ("Á", vec!["system".to_string(), "weather".into()]));
        assert!(d.uses(Size::Large).is_empty() && d.node(Size::Large).is_none());
    }

    #[test]
    fn says_what_is_wrong_and_where() {
        for (node, part) in [
            (r#"{"text":"x","colour":"red"}"#, "sizes.small: unknown key \"colour\""),
            (r#"{"column":[{"text":"{files.secret}"}]}"#, "sizes.small.column[0].text: \"files.secret\" is not known"),
            (r#"{"text":"{item.a}"}"#, "item.a"),
            (r#"{"text":"{option.other}"}"#, "option.other"),
            (r#"{"text":"x","row":[]}"#, "exactly one of"),
            (r#"{"icon":"rocket-ship"}"#, "there is no icon"),
            (r#"{"text":"x","color":"pinkish"}"#, "sizes.small.color"),
            (r#"{"text":"x","size":9999}"#, "size must be a number from 7 to 160"),
            (r#"{"row":[{"space":true},{"space":true}],"each":"weather.hours"}"#, "exactly one element"),
            (r#"{"text":"{system.cpu|explode}"}"#, "explode"),
            (r#"{"script":"alert(1)"}"#, "exactly one of"),
            (r#"{"space":true,"press":"{weather.text}"}"#, "sizes.small.press"),
            (r#"{"space":true,"press":"steam.play:{item.id}"}"#, "item.id"),
        ] {
            assert!(wrong(node).contains(part), "{node}: {}", wrong(node));
        }
    }

    #[test]
    fn has_limits() {
        let many = format!(r#"{{"row":[{}]}}"#, vec![r#"{"space":true}"#; 500].join(","));
        assert!(wrong(&many).contains("more than 400"));
        let deep = r#"{"row":["#.repeat(30) + r#"{"space":true}"# + &"]}".repeat(30);
        assert!(wrong(&deep).contains("deeper"));
        assert!(Def::parse(&" ".repeat(300_000), false).is_err());
    }
    #[test]
    fn the_example_in_the_docs() {
        let t = include_str!("../FORMAT.md");
        let d = Def::parse(t.split("```json").nth(1).unwrap().split("```").next().unwrap(), true).unwrap();
        assert_eq!((d.name.as_str(), d.uses(Size::Small).into_iter().collect::<Vec<_>>()), ("Pamäť", vec!["system".to_string()]));
    }
}
