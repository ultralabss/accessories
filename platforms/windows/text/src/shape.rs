//! What a file holds, apart from how it is written: a tree or a table. And one door to reading, checking and formatting.
use crate::{json, xml, yaml};
use serde::Serialize;

#[derive(Default, Debug, Clone, PartialEq, Serialize)]
pub struct Node {
    #[serde(rename = "k", skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// `object`, `array`, `string`, `number`, `bool`, `null` or `date`.
    #[serde(rename = "t")]
    pub kind: &'static str,
    #[serde(rename = "v", skip_serializing_if = "String::is_empty")]
    pub value: String,
    #[serde(rename = "l")]
    pub line: u32,
    #[serde(rename = "c", skip_serializing_if = "Vec::is_empty")]
    pub kids: Vec<Node>,
}
impl Node {
    pub fn move_down(&mut self, by: u32) {
        self.line += by;
        self.kids.iter_mut().for_each(|k| k.move_down(by));
    }
}
/// Why a text cannot be read: the place, from 1, and a word the page knows. `more` is what the reader itself says.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Wrong {
    pub line: u32,
    /// In the units of JavaScript.
    pub col: u32,
    pub what: &'static str,
    pub more: String,
}
impl Wrong {
    pub fn at(text: &str, at: usize, what: &'static str) -> Wrong {
        let before = &text[..text.floor_char_boundary(at)];
        let start = before.rfind('\n').map_or(0, |i| i + 1);
        Wrong { line: before.matches('\n').count() as u32 + 1, col: before[start..].encode_utf16().count() as u32 + 1, what, more: String::new() }
    }
}

fn toml(text: &str) -> Result<toml_edit::Document<String>, Wrong> {
    toml_edit::Document::parse(text.to_string()).map_err(|e| Wrong { more: e.message().lines().next().unwrap_or_default().into(), ..Wrong::at(text, e.span().map_or(0, |s| s.start), "toml") })
}
fn toml_tree(text: &str) -> Result<Node, Wrong> {
    use toml_edit::{Item, TableLike, Value};
    type At = Option<std::ops::Range<usize>>;
    // Lines are looked up by halving, a table may have many keys.
    let ends: Vec<usize> = text.match_indices('\n').map(|(i, _)| i).collect();
    let line = |at: At| at.map_or(1, |r| ends.partition_point(|e| *e < r.start) as u32 + 1);
    fn table(t: &dyn TableLike, line: &dyn Fn(At) -> u32, text: &str) -> Vec<Node> {
        t.iter().map(|(k, i)| {
            let at = t.key(k).and_then(|k| k.span()).or(i.span());
            Node { key: Some(k.into()), ..item(i, at, line, text) }
        }).collect()
    }
    fn item(i: &Item, at: At, line: &dyn Fn(At) -> u32, text: &str) -> Node {
        let at = line(at);
        match i {
            Item::Table(t) => Node { kind: "object", line: at, kids: table(t, line, text), ..Node::default() },
            Item::ArrayOfTables(a) => Node { kind: "array", line: at, kids: a.iter().map(|t| Node { kind: "object", line: line(t.span()), kids: table(t, line, text), ..Node::default() }).collect(), ..Node::default() },
            Item::Value(v) => value(v, at, line, text),
            Item::None => Node { kind: "null", line: at, ..Node::default() },
        }
    }
    fn value(v: &Value, at: u32, line: &dyn Fn(At) -> u32, text: &str) -> Node {
        let (kind, value) = match v {
            Value::String(s) => ("string", s.value().clone()),
            // As written: a value itself would forget `0x`.
            Value::Integer(_) | Value::Float(_) => ("number", v.span().and_then(|r| text.get(r)).unwrap_or_default().trim().to_string()),
            Value::Boolean(b) => ("bool", b.value().to_string()),
            Value::Datetime(d) => ("date", d.value().to_string()),
            Value::Array(a) => return Node { kind: "array", line: at, kids: a.iter().map(|v| value(v, line(v.span()), line, text)).collect(), ..Node::default() },
            Value::InlineTable(t) => return Node { kind: "object", line: at, kids: table(t, line, text), ..Node::default() },
        };
        Node { kind, value, line: at, ..Node::default() }
    }
    let d = toml(text)?;
    Ok(Node { kind: "object", line: 1, kids: table(d.as_table(), &line, text), ..Node::default() })
}

/// The tree of a text in a language that has one.
pub fn tree(text: &str, lang: &str) -> Result<Node, Wrong> {
    match lang {
        "json" => json::read(text, false),
        "jsonc" => json::read(text, true),
        "jsonl" => json::read_lines(text),
        "yaml" => yaml::read(text),
        "toml" => toml_tree(text),
        _ => Err(Wrong::at(text, 0, "none")),
    }
}
/// Nothing where the text is right or the language is not checked.
pub fn check(text: &str, lang: &str) -> Option<Wrong> {
    match lang {
        _ if text.trim().is_empty() => None,
        "json" | "jsonc" | "jsonl" | "yaml" => tree(text, lang).err(),
        "toml" => toml(text).err(),
        "xml" => xml::check(text).err(),
        _ => None,
    }
}

/// One step of indentation, as the file has it: a tab or some spaces.
pub fn step(text: &str) -> String {
    let first = text.lines().take(2000).find_map(|l| {
        let n = l.len() - l.trim_start_matches([' ', '\t']).len();
        (n > 0 && n < l.len() && !l.trim_start().starts_with(['*', '#'])).then(|| &l[..n])
    });
    match first {
        Some(s) if s.starts_with('\t') => "\t".into(),
        Some(s) if matches!(s.len(), 2 | 3 | 4 | 8) && s.bytes().all(|c| c == b' ') => s.into(),
        _ => "  ".into(),
    }
}
/// The same content, nicely laid out. `small`: on as little space as possible.
pub fn format(text: &str, lang: &str, small: bool) -> Result<String, Wrong> {
    match lang {
        "json" | "jsonc" => json::format(text, &if small { String::new() } else { step(text) }),
        "xml" => xml::format(text, &step(text)),
        "yaml" => yaml::format(text),
        "toml" => toml_format(text),
        _ => Err(Wrong::at(text, 0, "none")),
    }
}
/// One space on both sides of `=`, nothing at the ends of lines, one empty line before a table.
fn toml_format(text: &str) -> Result<String, Wrong> {
    fn tidy(t: &mut dyn toml_edit::TableLike) {
        let blank = |d: Option<&toml_edit::RawString>| d.and_then(|r| r.as_str()).is_none_or(|s| s.trim().is_empty());
        for (mut k, i) in t.iter_mut() {
            if let toml_edit::Item::Value(v) = i {
                let own = k.leaf_decor().prefix().and_then(|p| p.as_str()).unwrap_or_default().to_string();
                let lines: Vec<&str> = own.split('\n').map(str::trim).collect();
                k.leaf_decor_mut().set_prefix(lines.join("\n"));
                if blank(k.leaf_decor().suffix()) {
                    k.leaf_decor_mut().set_suffix(" ");
                }
                if blank(v.decor().prefix()) {
                    v.decor_mut().set_prefix(" ");
                }
            } else if let Some(t) = i.as_table_like_mut() {
                tidy(t);
            } else if let Some(a) = i.as_array_of_tables_mut() {
                a.iter_mut().for_each(|t| tidy(t));
            }
        }
    }
    let was = toml_tree(text)?;
    let mut d = toml(text)?.into_mut();
    tidy(d.as_table_mut());
    let out = d.to_string();
    // The same values as before, or nothing is changed.
    if toml_tree(&out).is_ok_and(|n| same(&n, &was)) { Ok(out) } else { Ok(text.into()) }
}
/// The same content, wherever it stands.
pub fn same(a: &Node, b: &Node) -> bool {
    a.key == b.key && a.kind == b.kind && a.value == b.value && a.kids.len() == b.kids.len() && a.kids.iter().zip(&b.kids).all(|(a, b)| same(a, b))
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Table {
    pub rows: Vec<Vec<String>>,
    /// The line each row begins on.
    pub lines: Vec<u32>,
    /// The first row names the columns.
    pub head: bool,
}
/// The sign between the values: the one that splits the first lines evenly.
fn between(text: &str) -> char {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).take(12).collect();
    let score = |c: char| {
        let n: Vec<usize> = lines.iter().map(|l| { let mut q = false; l.chars().filter(|x| { if *x == '"' { q = !q; } *x == c && !q }).count() }).collect();
        let first = n.first().copied().unwrap_or(0);
        (first > 0) as usize * (1000 * n.iter().filter(|x| **x == first).count() / n.len().max(1) + first.min(99))
    };
    ['\t', ';', ',', '|'].into_iter().rev().max_by_key(|c| score(*c)).unwrap_or(',')
}
pub fn table(text: &str) -> Table {
    let sign = between(text);
    let (mut rows, mut lines, mut row, mut cell) = (vec![], vec![], vec![], String::new());
    let (mut quoted, mut line, mut first) = (false, 1, 1);
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\n' {
            line += 1;
        }
        match c {
            '"' if quoted && it.peek() == Some(&'"') => {
                it.next();
                cell.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if cell.is_empty() => quoted = true,
            '\n' if !quoted => {
                row.push(std::mem::take(&mut cell));
                let r = std::mem::take(&mut row);
                // An empty line is no row.
                if r.len() > 1 || !r[0].is_empty() {
                    rows.push(r);
                    lines.push(first);
                }
                first = line;
            }
            c if c == sign && !quoted => row.push(std::mem::take(&mut cell)),
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
        lines.push(first);
    }
    let number = |s: &String| s.trim().replace([' ', ','], ".").trim_end_matches('%').parse::<f64>().is_ok();
    let head = rows.len() > 1 && rows[0].iter().all(|c| !c.trim().is_empty() && !number(c));
    Table { rows, lines, head }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toml_as_a_tree_and_tidy() {
        let s = "a=1\n# note\nb   =  \"x\"\n[t]\nd = 2026-12-31\n[[l]]\nn = 0x1f\n[[l]]\nn = { m=[1, 2] }\n";
        let n = tree(s, "toml").unwrap();
        assert_eq!(n.kids.iter().map(|k| (k.key.clone().unwrap(), k.kind, k.line)).collect::<Vec<_>>(), [("a".into(), "number", 1), ("b".into(), "string", 3), ("t".into(), "object", 4), ("l".into(), "array", 6)]);
        assert_eq!((n.kids[2].kids[0].kind, n.kids[3].kids[0].kids[0].value.as_str(), n.kids[3].kids[1].kids[0].line), ("date", "0x1f", 9));
        let f = format(s, "toml", false).unwrap();
        assert!(f.starts_with("a = 1\n# note\nb = \"x\"\n[t]\n"), "{f}");
        let w = check("a = 1\nb = = 2\n", "toml").unwrap();
        assert_eq!((w.line, w.what), (2, "toml"));
    }
    #[test]
    fn tables() {
        let t = table("Meno;Vek;\"Poznámka; dlhá\"\nJana;31;\"prvý\ndruhý\"\n\nPeter;40;\"a \"\"b\"\"\"\n");
        assert!(t.head);
        assert_eq!(t.lines, [1, 2, 5]);
        assert_eq!(t.rows, [["Meno", "Vek", "Poznámka; dlhá"], ["Jana", "31", "prvý\ndruhý"], ["Peter", "40", "a \"b\""]]);
        assert_eq!(table("1,5\t2\n3\t4\n").rows, [["1,5", "2"], ["3", "4"]]);
        assert!(!table("1,2\n3,4").head && table("").rows.is_empty());
    }
    #[test]
    fn the_step_of_a_file() {
        assert_eq!((step("a:\n    b: 1").as_str(), step("{\n\t\"a\": 1").as_str(), step("{}").as_str()), ("    ", "\t", "  "));
    }
    #[test]
    fn checks() {
        assert_eq!(check("", "json"), None);
        assert_eq!(check("whatever {", "text"), None);
        assert_eq!(check("a: [1", "yaml").unwrap().what, "yaml");
    }
}
