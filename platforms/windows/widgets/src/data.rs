//! Values that widgets show, and the small language they are named with: `path|filter:argument`.
//! It can only read and format; there are no loops and no calculations of its own.
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
enum From {
    Path(String),
    Constant(Value),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    from: From,
    filters: Vec<(Filter, String)>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Filter {
    Round,
    Percent,
    Bytes,
    Rate,
    Time,
    Date,
    Upper,
    Or,
    Not,
    Is,
    Over,
    Then,
}
const FILTERS: [(&str, Filter); 12] = [
    ("round", Filter::Round),
    ("percent", Filter::Percent),
    ("bytes", Filter::Bytes),
    ("rate", Filter::Rate),
    ("time", Filter::Time),
    ("date", Filter::Date),
    ("upper", Filter::Upper),
    ("or", Filter::Or),
    ("not", Filter::Not),
    ("is", Filter::Is),
    ("over", Filter::Over),
    ("then", Filter::Then),
];

/// Where values are looked up: the sources, the switches of the widget and the present item.
#[derive(Clone, Copy)]
pub struct Scope<'a> {
    pub data: &'a Value,
    pub options: &'a Value,
    pub item: Option<&'a Value>,
    pub sk: bool,
}
impl<'a> Scope<'a> {
    fn find(&self, path: &str) -> Option<&'a Value> {
        let mut parts = path.split('.');
        let first = parts.next()?;
        let mut v = match first {
            "item" => self.item?,
            "option" => self.options,
            _ => self.data.get(first)?,
        };
        for p in parts {
            v = match v {
                Value::Array(l) => l.get(p.parse::<usize>().ok()?)?,
                v => v.get(p)?,
            };
        }
        Some(v)
    }
}

impl Expr {
    pub fn constant(v: Value) -> Expr {
        Expr { from: From::Constant(v), filters: vec![] }
    }
    pub fn parse(s: &str) -> Result<Expr, String> {
        let mut parts = s.split('|');
        let path = parts.next().unwrap_or("").trim();
        let ok = !path.is_empty() && path.split('.').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'));
        if !ok {
            return Err(format!("\"{path}\" is not the name of a value"));
        }
        let filters = parts
            .map(|f| {
                let (name, arg) = f.split_once(':').unwrap_or((f, ""));
                match FILTERS.iter().find(|x| x.0 == name.trim()) {
                    Some(x) => Ok((x.1, arg.to_string())),
                    None => Err(format!("there is no filter \"{}\"; there are {}", name.trim(), FILTERS.map(|f| f.0).join(", "))),
                }
            })
            .collect::<Result<Vec<_>, String>>()?;
        if filters.len() > 6 {
            return Err("more than 6 filters".into());
        }
        Ok(Expr { from: From::Path(path.into()), filters })
    }
    pub fn paths(&self) -> Vec<&str> {
        match &self.from {
            From::Path(p) => vec![p],
            From::Constant(_) => vec![],
        }
    }
    pub fn value(&self, s: Scope) -> Value {
        let mut v = match &self.from {
            From::Path(p) => s.find(p).cloned().unwrap_or(Value::Null),
            From::Constant(v) => v.clone(),
        };
        for (f, arg) in &self.filters {
            v = apply(*f, arg, v, s.sk);
        }
        v
    }
    pub fn list<'a>(&self, s: Scope<'a>) -> &'a [Value] {
        match &self.from {
            From::Path(p) if self.filters.is_empty() => s.find(p).and_then(|v| v.as_array()).map_or(&[], |l| l.as_slice()),
            _ => &[],
        }
    }
    /// Numbers of a graph.
    pub fn numbers(&self, s: Scope) -> Vec<f32> {
        self.list(s).iter().map(|v| v.as_f64().unwrap_or(0.0) as f32).collect()
    }
    pub fn number(&self, s: Scope) -> Option<f32> {
        self.value(s).as_f64().map(|n| n as f32).filter(|n| n.is_finite())
    }
    pub fn holds(&self, s: Scope) -> bool {
        truth(&self.value(s))
    }
}
fn truth(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(l) => !l.is_empty(),
        Value::Object(_) => true,
    }
}
fn text(v: &Value, sk: bool) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => {
            let s = n.to_string();
            if sk { s.replace('.', ",") } else { s }
        }
        _ => String::new(),
    }
}
fn fixed(n: f64, places: usize, sk: bool) -> String {
    let s = format!("{n:.places$}");
    // Never a minus before nothing.
    let s = if s.starts_with('-') && s.bytes().all(|b| matches!(b, b'-' | b'0' | b'.')) { s[1..].into() } else { s };
    if sk { s.replace('.', ",") } else { s }
}

fn apply(f: Filter, arg: &str, v: Value, sk: bool) -> Value {
    let n = v.as_f64();
    let or_empty = |s: Option<String>| s.map_or(Value::Null, Value::String);
    match f {
        Filter::Round => or_empty(n.map(|n| fixed(n, arg.parse::<usize>().unwrap_or(0).min(3), sk))),
        Filter::Percent => or_empty(n.map(|n| fixed(n * 100.0, 0, sk))),
        Filter::Bytes => or_empty(n.map(|n| bytes(n, sk))),
        Filter::Rate => or_empty(n.map(|n| format!("{}/s", bytes(n, sk)))),
        Filter::Time => or_empty(n.map(|n| {
            let m = (n as i64).div_euclid(60).rem_euclid(1440);
            format!("{}:{:02}", m / 60, m % 60)
        })),
        Filter::Date => or_empty(n.map(|n| date((n as i64).div_euclid(86_400), arg, sk))),
        Filter::Upper => or_empty(Some(text(&v, sk).to_uppercase())),
        Filter::Or => if truth(&v) || n.is_some() { v } else { Value::String(arg.into()) },
        Filter::Then => if truth(&v) { Value::String(arg.into()) } else { Value::Null },
        Filter::Not => Value::Bool(!truth(&v)),
        Filter::Is => Value::Bool(text(&v, false) == arg),
        Filter::Over => Value::Bool(n.zip(arg.parse::<f64>().ok()).is_some_and(|(n, a)| n > a)),
    }
}

/// Like Windows shows it: three digits, in steps of 1024.
pub fn bytes(n: f64, sk: bool) -> String {
    let (mut n, mut unit) = (n.max(0.0), 0);
    // From 1000 on there would be four digits.
    while n >= 999.5 && unit < 4 {
        n /= 1024.0;
        unit += 1;
    }
    let places = if unit < 2 || n >= 99.95 { 0 } else { 1 };
    format!("{} {}", fixed(n, places, sk), ["B", "kB", "MB", "GB", "TB"][unit])
}

// --- days, counted from 1970 on our own clock

pub const DAYS_SK: [&str; 7] = ["pondelok", "utorok", "streda", "štvrtok", "piatok", "sobota", "nedeľa"];
pub const DAYS_EN: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const SHORT_SK: [&str; 7] = ["po", "ut", "st", "št", "pi", "so", "ne"];
/// Alone, and with a day before it.
const MONTHS_SK: [(&str, &str); 12] = [("január", "januára"), ("február", "februára"), ("marec", "marca"), ("apríl", "apríla"), ("máj", "mája"), ("jún", "júna"), ("júl", "júla"), ("august", "augusta"), ("september", "septembra"), ("október", "októbra"), ("november", "novembra"), ("december", "decembra")];
const MONTHS_EN: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

pub fn weekday(day: i64) -> usize {
    (day + 3).rem_euclid(7) as usize
}
/// Year, month and day.
pub fn civil(day: i64) -> (i64, i64, i64) {
    let z = day + 719_468;
    let e = z.div_euclid(146_097);
    let d = z.rem_euclid(146_097);
    let y = (d - d / 1460 + d / 36_524 - d / 146_096) / 365;
    let n = d - (365 * y + y / 4 - y / 100);
    let m = (5 * n + 2) / 153;
    (y + e * 400 + (m >= 10) as i64, if m < 10 { m + 3 } else { m - 9 }, n - (153 * m + 2) / 5 + 1)
}
pub fn day_of(y: i64, m: i64, d: i64) -> i64 {
    let y = y - (m <= 2) as i64;
    let e = y.div_euclid(400);
    let n = y.rem_euclid(400);
    let k = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    e * 146_097 + n * 365 + n / 4 - n / 100 + k - 719_468
}
/// `d dd` day, `ddd dddd` weekday, `M MM` month, `MMM MMMM` its name after a day, `LLLL` alone, `yyyy`.
pub fn date(day: i64, f: &str, sk: bool) -> String {
    let (y, m, d) = civil(day);
    let (w, n) = (weekday(day), m as usize - 1);
    let mut out = String::new();
    let mut c = f.chars().peekable();
    while let Some(k) = c.next() {
        let mut len = 1;
        while c.peek() == Some(&k) && matches!(k, 'd' | 'M' | 'y' | 'L') {
            c.next();
            len += 1;
        }
        let first3 = |s: &str| s.chars().take(3).collect::<String>();
        out += &match (k, len) {
            ('d', 1) => d.to_string(),
            ('d', 2) => format!("{d:02}"),
            ('d', 3) => if sk { SHORT_SK[w].into() } else { first3(DAYS_EN[w]) },
            ('d', _) => if sk { DAYS_SK[w] } else { DAYS_EN[w] }.into(),
            ('M', 1) => m.to_string(),
            ('M', 2) => format!("{m:02}"),
            ('M', 3) => first3(if sk { MONTHS_SK[n].0 } else { MONTHS_EN[n] }),
            ('M', _) => if sk { MONTHS_SK[n].1 } else { MONTHS_EN[n] }.into(),
            ('L', _) => if sk { MONTHS_SK[n].0 } else { MONTHS_EN[n] }.into(),
            ('y', _) => y.to_string(),
            (k, _) => k.to_string(),
        };
    }
    capital(&out)
}
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

/// A text with values in braces.
#[derive(Clone, Debug, PartialEq)]
pub struct Template(Vec<Part>);
#[derive(Clone, Debug, PartialEq)]
enum Part {
    Text(String),
    Value(Expr),
}
impl Template {
    pub fn plain(s: &str) -> Template {
        Template(vec![Part::Text(s.into())])
    }
    pub fn parse(s: &str) -> Result<Template, String> {
        let (mut out, mut rest) = (vec![], s);
        while let Some(a) = rest.find('{') {
            let b = rest[a..].find('}').ok_or("a { without its }")? + a;
            if a > 0 {
                out.push(Part::Text(rest[..a].into()));
            }
            out.push(Part::Value(Expr::parse(&rest[a + 1..b])?));
            rest = &rest[b + 1..];
        }
        if !rest.is_empty() || out.is_empty() {
            out.push(Part::Text(rest.into()));
        }
        Ok(Template(out))
    }
    pub fn constant(&self) -> Option<&str> {
        match &self.0[..] {
            [Part::Text(s)] => Some(s),
            _ => None,
        }
    }
    pub fn paths(&self) -> Vec<&str> {
        self.0.iter().filter_map(|p| if let Part::Value(e) = p { Some(e.paths()) } else { None }).flatten().collect()
    }
    pub fn fill(&self, s: Scope) -> String {
        let mut out: String = self.0.iter().map(|p| match p {
            Part::Text(s) => s.clone(),
            Part::Value(e) => text(&e.value(s), s.sk),
        }).collect();
        // Titles of events come from others and may be endless.
        if let Some((n, _)) = out.char_indices().nth(400) {
            out.truncate(n);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn show(t: &str, sk: bool) -> String {
        let data = json!({"system": {"cpu": 0.426, "gone": null, "down": 1_572_864.0, "none": -0.2}, "clock": {"now": 1_798_596_185i64}, "calendar": {"events": [{"title": "Porada"}]}});
        Template::parse(t).unwrap().fill(Scope { data: &data, options: &json!({"big": true}), item: None, sk })
    }
    #[test]
    fn formats() {
        assert_eq!(show("{system.cpu|percent} %", true), "43 %");
        assert_eq!(show("{system.down|rate}", true), "1,5 MB/s");
        assert_eq!(show("{system.none|round}°", true), "0°");
        assert_eq!(show("{system.gone|round|or:–}", true), "–");
        assert_eq!(show("{calendar.events.0.title|upper} {calendar.events.9.title}", true), "PORADA ");
        assert_eq!(show("{clock.now|time}", true), "2:03");
        assert_eq!(show("{clock.now|date:dddd d. MMMM}", true), "Streda 30. decembra");
        assert_eq!(show("{clock.now|date:ddd d MMM yyyy}", false), "Wed 30 Dec 2026");
        assert_eq!(show("{clock.now|date:LLLL}", true), "December");
    }
    #[test]
    fn conditions() {
        let data = json!({"system": {"cpu": 0.9}, "weather": {"icon": "sun"}});
        let is = |e: &str| Expr::parse(e).unwrap().holds(Scope { data: &data, options: &json!({"big": false}), item: None, sk: true });
        assert!(is("system.cpu|over:0.8") && is("weather.icon|is:sun") && is("option.big|then:x|not") && is("weather.icon|then:x|is:x") && is("system.gone|not"));
        assert!(!is("option.big") && !is("weather.hours") && !is("system.cpu|over:0.95"));
    }
    #[test]
    fn sizes() {
        assert_eq!([0.0, 999.0, 1000.0, 1023.0 * 1024.0, 512.0 * 1073741824.0].map(|n| bytes(n, false)), ["0 B", "999 B", "1 kB", "1.0 MB", "512 GB"]);
    }
    #[test]
    fn calendar_goes_both_ways() {
        assert_eq!((day_of(1970, 1, 1), day_of(2000, 3, 1), weekday(day_of(2026, 12, 30))), (0, 11_017, 2));
        for d in -200_000..200_000 {
            let (y, m, n) = civil(d);
            assert_eq!(day_of(y, m, n), d);
        }
    }
    #[test]
    fn mistakes() {
        for s in ["{system.cpu", "{}", "{a b}", "{a|b}", "{a..b}"] {
            assert!(Template::parse(s).is_err(), "{s}");
        }
    }
}
