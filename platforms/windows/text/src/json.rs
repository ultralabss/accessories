//! JSON as people write it: it is read with comments and commas too many, and says so where that is wrong. Numbers and
//! texts are kept letter by letter, so formatting changes nothing but the space between them.
use crate::shape::{Node, Wrong};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Open(u8),
    Close(u8),
    Comma,
    Colon,
    Text,
    /// A number, `true`, `false` or `null`.
    Word,
    /// To the end of the line, or `/* … */`.
    Note,
}
#[derive(Clone, Copy, Debug)]
struct Token<'a> {
    kind: Kind,
    s: &'a str,
    line: u32,
    at: usize,
}
const DEEPEST: usize = 400;

fn wrong(text: &str, at: usize, what: &'static str) -> Wrong {
    Wrong::at(text, at, what)
}
fn tokens(text: &str) -> Result<Vec<Token<'_>>, Wrong> {
    let b = text.as_bytes();
    let (mut i, mut line) = (0, 1);
    let mut out = vec![];
    while i < b.len() {
        let from = i;
        let first = line;
        let kind = match b[i] {
            b'\n' => {
                line += 1;
                i += 1;
                continue;
            }
            b' ' | b'\t' | b'\r' => {
                i += 1;
                continue;
            }
            c @ (b'{' | b'[') => Kind::Open(c),
            c @ (b'}' | b']') => Kind::Close(c),
            b',' => Kind::Comma,
            b':' => Kind::Colon,
            q @ (b'"' | b'\'') => {
                i += 1;
                loop {
                    match b.get(i) {
                        None | Some(b'\n') => return Err(wrong(text, from, "string")),
                        Some(b'\\') => i += 2,
                        Some(c) if *c == q => break,
                        _ => i += 1,
                    }
                }
                Kind::Text
            }
            b'/' if b.get(i + 1) == Some(&b'/') => {
                while i + 1 < b.len() && b[i + 1] != b'\n' {
                    i += 1;
                }
                Kind::Note
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                let n = text[i + 2..].find("*/").ok_or_else(|| wrong(text, from, "comment"))?;
                line += text[i..i + 2 + n].matches('\n').count() as u32;
                i += n + 3;
                Kind::Note
            }
            _ => {
                while i + 1 < b.len() && !matches!(b[i + 1], b' ' | b'\t' | b'\r' | b'\n' | b',' | b':' | b'{' | b'}' | b'[' | b']' | b'"' | b'/') {
                    i += 1;
                }
                Kind::Word
            }
        };
        i += 1;
        out.push(Token { kind, s: text[from..i].trim_end(), line: first, at: from });
    }
    Ok(out)
}
/// The value of a text between quotes.
fn plain(s: &str) -> String {
    if s.starts_with('"') {
        if let Ok(v) = serde_json::from_str(s) {
            return v;
        }
    }
    s[1..s.len() - 1].into()
}

struct Reader<'a> {
    text: &'a str,
    t: Vec<Token<'a>>,
    i: usize,
    /// Comments, commas at the end, keys and texts without `"` are fine.
    loose: bool,
}
impl<'a> Reader<'a> {
    fn fail<T>(&self, what: &'static str) -> Result<T, Wrong> {
        match self.t.get(self.i) {
            Some(t) => Err(wrong(self.text, t.at, what)),
            None => Err(wrong(self.text, self.text.trim_end().len(), "end")),
        }
    }
    fn value(&mut self, deep: usize) -> Result<Node, Wrong> {
        let Some(t) = self.t.get(self.i).copied() else { return self.fail("value") };
        if deep > DEEPEST {
            return self.fail("deep");
        }
        let node = |kind, value| Node { kind, value, line: t.line, ..Node::default() };
        match t.kind {
            Kind::Open(c) => {
                self.i += 1;
                let (map, end) = (c == b'{', if c == b'{' { b'}' } else { b']' });
                let mut n = node(if map { "object" } else { "array" }, String::new());
                loop {
                    match self.t.get(self.i).map(|t| t.kind) {
                        Some(Kind::Close(c)) if c == end => {
                            if !n.kids.is_empty() && !self.loose {
                                self.i -= 1;
                                return self.fail("trailing");
                            }
                            break;
                        }
                        Some(_) => {}
                        None => return self.fail("end"),
                    }
                    let mut key = None;
                    let line = self.t[self.i].line;
                    if map {
                        let k = self.t[self.i];
                        key = Some(match k.kind {
                            Kind::Text if self.loose || k.s.starts_with('"') => plain(k.s),
                            Kind::Word if self.loose => k.s.into(),
                            _ => return self.fail("key"),
                        });
                        self.i += 1;
                        if self.t.get(self.i).map(|t| t.kind) != Some(Kind::Colon) {
                            return self.fail("colon");
                        }
                        self.i += 1;
                    }
                    let mut v = self.value(deep + 1)?;
                    v.key = key;
                    v.line = line;
                    n.kids.push(v);
                    match self.t.get(self.i).map(|t| t.kind) {
                        Some(Kind::Comma) => self.i += 1,
                        Some(Kind::Close(c)) if c == end => break,
                        _ => return self.fail("comma"),
                    }
                }
                self.i += 1;
                Ok(n)
            }
            Kind::Text if self.loose || t.s.starts_with('"') => {
                if !self.loose && serde_json::from_str::<String>(t.s).is_err() {
                    return self.fail("escape");
                }
                self.i += 1;
                Ok(node("string", plain(t.s)))
            }
            Kind::Word => {
                let kind = match t.s {
                    "true" | "false" => "bool",
                    "null" => "null",
                    s if number(s) || self.loose && loose_number(s) => "number",
                    _ => return self.fail("value"),
                };
                self.i += 1;
                Ok(node(kind, t.s.into()))
            }
            _ => self.fail("value"),
        }
    }
}
/// As the standard writes numbers, of any length.
fn number(s: &str) -> bool {
    let s = s.strip_prefix('-').unwrap_or(s);
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    let (m, e) = s.split_once(['e', 'E']).map_or((s, None), |(m, e)| (m, Some(e)));
    let (w, f) = m.split_once('.').map_or((m, None), |(w, f)| (w, Some(f)));
    digits(w) && (w == "0" || !w.starts_with('0')) && f.is_none_or(digits) && e.is_none_or(|e| digits(e.strip_prefix(['+', '-']).unwrap_or(e)))
}
fn loose_number(s: &str) -> bool {
    let d = s.trim_start_matches(['+', '-']);
    matches!(d, "Infinity" | "NaN") || d.strip_prefix("0x").is_some_and(|h| u64::from_str_radix(h, 16).is_ok()) || d.parse::<f64>().is_ok()
}

/// `loose` for JSONC and JSON5.
pub fn read(text: &str, loose: bool) -> Result<Node, Wrong> {
    let all = tokens(text)?;
    if let Some(n) = all.iter().find(|t| t.kind == Kind::Note).filter(|_| !loose) {
        return Err(wrong(text, n.at, "comment"));
    }
    let mut r = Reader { text, t: all.into_iter().filter(|t| t.kind != Kind::Note).collect(), i: 0, loose };
    let n = r.value(0)?;
    if r.i < r.t.len() {
        return r.fail("extra");
    }
    Ok(n)
}
/// One value on each line.
pub fn read_lines(text: &str) -> Result<Node, Wrong> {
    let mut out = Node { kind: "array", line: 1, ..Node::default() };
    for (i, l) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let down = |n: u32| n + i as u32;
        let mut n = read(l, false).map_err(|w| Wrong { line: down(w.line), ..w })?;
        n.move_down(i as u32);
        out.kids.push(n);
    }
    Ok(out)
}

/// Lists of plain values up to this long stay on one line.
const SHORT: usize = 80;

/// `step` is one step of indentation; empty puts everything on one line. Comments and wrong commas stay as they are.
pub fn format(text: &str, step: &str) -> Result<String, Wrong> {
    let t = tokens(text)?;
    // Formatting something that is not whole would only hide where it is broken.
    let mut values = Reader { text, t: t.iter().filter(|t| t.kind != Kind::Note).copied().collect(), i: 0, loose: true };
    values.value(0)?;
    if values.i < values.t.len() {
        return values.fail("extra");
    }
    let small = step.is_empty();
    let mut out = String::with_capacity(text.len() * if small { 1 } else { 2 });
    // For each open bracket: whether what is in it stays on its line.
    let mut open: Vec<bool> = vec![];
    let line = |out: &mut String, n: usize| {
        while out.ends_with(' ') {
            out.pop();
        }
        out.push('\n');
        (0..n).for_each(|_| out.push_str(step));
    };
    let mut fresh = true;
    for (i, k) in t.iter().enumerate() {
        let flat = open.last().copied().unwrap_or(false);
        match k.kind {
            Kind::Open(c) => {
                out.push_str(k.s);
                let next = t.get(i + 1).map(|t| t.kind);
                let flat = small || matches!(next, Some(Kind::Close(_))) || c == b'[' && fits(&t[i + 1..]);
                open.push(flat);
                if !flat {
                    line(&mut out, open.len());
                }
                fresh = true;
                continue;
            }
            Kind::Close(_) => {
                let flat = open.pop().unwrap_or(false);
                if !flat {
                    if fresh {
                        // Behind a comma at the end or a comment the line is empty already.
                        while out.ends_with([' ', '\t']) {
                            out.pop();
                        }
                        (0..open.len()).for_each(|_| out.push_str(step));
                    } else {
                        line(&mut out, open.len());
                    }
                }
                out.push_str(k.s);
            }
            Kind::Comma => {
                out.push(',');
                let beside = t.get(i + 1).is_some_and(|n| n.kind == Kind::Note && n.line == k.line);
                if small {
                } else if flat || beside {
                    out.push(' ');
                } else {
                    line(&mut out, open.len());
                }
                fresh = !flat && !beside;
                continue;
            }
            Kind::Colon => out.push_str(if small { ":" } else { ": " }),
            Kind::Note => {
                if !small && !fresh && i > 0 && k.line > t[i - 1].line {
                    line(&mut out, open.len());
                } else if !fresh && !out.is_empty() && !out.ends_with(' ') {
                    out.push(' ');
                }
                if small && k.s.starts_with("//") {
                    // Without its line end it would swallow the rest.
                    out.push_str("/*");
                    out.push_str(&k.s[2..].replace("*/", "* /"));
                    out.push_str("*/");
                } else {
                    out.push_str(k.s);
                }
                let last = i + 1 == t.len();
                if !small && !last {
                    line(&mut out, open.len());
                    fresh = true;
                    continue;
                }
            }
            Kind::Text | Kind::Word => out.push_str(k.s),
        }
        fresh = false;
    }
    if !small {
        out.push('\n');
    }
    Ok(out)
}
/// Whether a list, whose tokens follow its bracket, holds only plain values and is short.
fn fits(t: &[Token]) -> bool {
    let mut n = 2;
    for k in t {
        match k.kind {
            Kind::Close(_) => return true,
            Kind::Text | Kind::Word | Kind::Comma => n += k.s.chars().count() + (k.kind == Kind::Comma) as usize,
            _ => return false,
        }
        if n > SHORT {
            return false;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_without_touching_values() {
        let s = r#"{"a":1.10,"b":[1,2,3],"c":{"d":"x\u0041","e":[]},"big":12345678901234567890123,"f":[{"g":null}]}"#;
        let f = format(s, "  ").unwrap();
        assert_eq!(f, "{\n  \"a\": 1.10,\n  \"b\": [1, 2, 3],\n  \"c\": {\n    \"d\": \"x\\u0041\",\n    \"e\": []\n  },\n  \"big\": 12345678901234567890123,\n  \"f\": [\n    {\n      \"g\": null\n    }\n  ]\n}\n");
        assert_eq!(format(&f, "").unwrap(), s);
        assert_eq!(format(&f, "  ").unwrap(), f);
    }
    #[test]
    fn keeps_comments() {
        let s = "// head\n{\n\"a\":1, // one\n/* two */ \"b\":[ // in\n1,\n2,\n],\n}\n// end";
        let f = format(s, "  ").unwrap();
        assert_eq!(f, "// head\n{\n  \"a\": 1, // one\n  /* two */\n  \"b\": [\n    // in\n    1,\n    2,\n  ],\n}\n// end\n");
        assert_eq!(format(&f, "  ").unwrap(), f);
        let one = format(s, "").unwrap();
        assert!(!one.contains('\n') && !one.contains("//"), "{one}");
        assert_eq!(read(&one, true).unwrap().kids.len(), 2);
    }
    #[test]
    fn says_where_it_is_wrong() {
        let at = |s: &str| read(s, false).map(|_| ()).unwrap_err();
        for (s, line, col, what) in [
            ("{\n  \"a\": 1\n  \"b\": 2\n}", 3, 3, "comma"),
            ("{\"a\" 1}", 1, 6, "colon"),
            ("{\"a\": 1,}", 1, 8, "trailing"),
            ("{\"a\": tru}", 1, 7, "value"),
            ("{\"ž\": 01}", 1, 7, "value"),
            ("{\"a\": \"x\n\"}", 1, 7, "string"),
            ("[1, 2", 1, 6, "end"),
            ("", 1, 1, "end"),
            ("{} {}", 1, 4, "extra"),
            ("{a: 1}", 1, 2, "key"),
            ("[1] // x", 1, 5, "comment"),
            ("[\"\\x\"]", 1, 2, "escape"),
        ] {
            assert_eq!(at(s), Wrong { line, col, what, more: String::new() }, "{s}");
        }
        assert!(read("{a: 0x1f, 'b': +.5, // x\n}", true).is_ok());
        assert_eq!(at(&"[".repeat(9000)).what, "deep");
    }
    #[test]
    fn the_tree_knows_its_lines() {
        let n = read("{\n\"a\": [1,\n{\"b\": \"č\"}]}", false).unwrap();
        assert_eq!((n.kids[0].key.as_deref(), n.kids[0].line, n.kids[0].kids[1].line), (Some("a"), 2, 3));
        assert_eq!(n.kids[0].kids[1].kids[0].value, "č");
        let l = read_lines("{\"a\":1}\n\n{\"a\":2}\n").unwrap();
        assert_eq!((l.kids.len(), l.kids[1].line, l.kids[1].kids[0].line), (2, 3, 3));
        assert_eq!(read_lines("1\n{\n").unwrap_err().line, 2);
    }
}
