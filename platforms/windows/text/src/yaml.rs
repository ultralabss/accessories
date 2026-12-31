//! YAML as a tree, and its indentation put in order. What formatting makes is read again: were it not the same content,
//! nothing would be changed.
use crate::shape::{same, Node, Wrong};
use yaml_rust2::{
    parser::{Event, MarkedEventReceiver, Parser},
    scanner::{Marker, TScalarStyle},
};

/// A document made of links to itself could grow without end.
const MOST: usize = 400_000;

#[derive(Default)]
struct Builder {
    docs: Vec<Node>,
    /// Open lists and maps, the anchor each has, and the key that waits for its value.
    open: Vec<(Node, usize, Option<(String, u32)>)>,
    anchors: std::collections::HashMap<usize, (Node, usize)>,
    count: usize,
    too_much: bool,
}
fn size(n: &Node) -> usize {
    1 + n.kids.iter().map(size).sum::<usize>()
}
impl Builder {
    fn put(&mut self, mut n: Node, anchor: usize) {
        self.count += 1;
        if anchor > 0 {
            let s = size(&n);
            self.anchors.insert(anchor, (n.clone(), s));
        }
        let Some((into, _, key)) = self.open.last_mut() else {
            self.docs.push(n);
            return;
        };
        if into.kind == "object" {
            match key.take() {
                None => {
                    // A key; one that is a list or a map itself is only named.
                    let name = if n.kids.is_empty() { n.value } else { "…".into() };
                    *key = Some((name, n.line));
                    return;
                }
                Some((k, line)) => {
                    n.key = Some(k);
                    n.line = line;
                }
            }
        }
        into.kids.push(n);
    }
}
impl MarkedEventReceiver for Builder {
    fn on_event(&mut self, e: Event, at: Marker) {
        if self.too_much {
            return;
        }
        let node = |kind, value| Node { kind, value, line: at.line() as u32, ..Node::default() };
        match e {
            Event::Scalar(v, style, anchor, tag) => {
                let kind = if style == TScalarStyle::Plain && tag.is_none() { plain(&v) } else { "string" };
                self.put(node(kind, v), anchor);
            }
            Event::SequenceStart(a, _) => self.open.push((node("array", String::new()), a, None)),
            Event::MappingStart(a, _) => self.open.push((node("object", String::new()), a, None)),
            Event::SequenceEnd | Event::MappingEnd => {
                if let Some((n, a, _)) = self.open.pop() {
                    self.put(n, a);
                }
            }
            Event::Alias(a) => {
                let (n, s) = self.anchors.get(&a).cloned().unwrap_or((node("null", String::new()), 1));
                self.count += s;
                if self.count > MOST {
                    self.too_much = true;
                } else {
                    self.put(n, 0);
                }
            }
            _ => {}
        }
    }
}
fn plain(v: &str) -> &'static str {
    let n = v.trim_start_matches(['+', '-']);
    match v {
        "" | "~" | "null" | "Null" | "NULL" => "null",
        "true" | "false" | "True" | "False" | "TRUE" | "FALSE" => "bool",
        ".inf" | "-.inf" | ".nan" => "number",
        _ if n.starts_with(|c: char| c.is_ascii_digit() || c == '.') && (n.parse::<f64>().is_ok() || n.strip_prefix("0x").is_some_and(|h| u64::from_str_radix(h, 16).is_ok())) => "number",
        _ if v.len() >= 10 && v.is_char_boundary(10) && v[..10].bytes().enumerate().all(|(i, c)| if i == 4 || i == 7 { c == b'-' } else { c.is_ascii_digit() }) => "date",
        _ => "string",
    }
}

pub fn read(text: &str) -> Result<Node, Wrong> {
    let mut b = Builder::default();
    Parser::new_from_str(text).load(&mut b, true).map_err(|e| Wrong { line: e.marker().line() as u32, col: e.marker().col() as u32 + 1, what: "yaml", more: e.info().into() })?;
    if b.too_much {
        return Err(Wrong::at(text, 0, "large"));
    }
    Ok(match b.docs.len() {
        0 => Node { kind: "null", line: 1, ..Node::default() },
        1 => b.docs.remove(0),
        _ => Node { kind: "array", line: 1, kids: b.docs, ..Node::default() },
    })
}

/// Two spaces for each level, nothing at the ends of lines. Comments and the way values are written stay.
pub fn format(text: &str) -> Result<String, Wrong> {
    let was = read(text)?;
    let whole = |s: String| Some(s).filter(|s| read(s).is_ok_and(|n| same(&n, &was)));
    let ends = || text.lines().map(str::trim_end).collect::<Vec<_>>().join("\n") + "\n";
    Ok(whole(indent(text)).or_else(|| whole(ends())).unwrap_or_else(|| text.into()))
}
fn indent(text: &str) -> String {
    let mut out: Vec<String> = vec![];
    // Columns where levels began, and where they begin now.
    let mut levels: Vec<(usize, usize)> = vec![(0, 0)];
    // Inside a text over more lines: the column of its owner, its first line and where that goes.
    let mut block: Option<(usize, Option<usize>, usize)> = None;
    for l in text.lines() {
        let body = l.trim_start_matches(' ');
        let col = l.len() - body.len();
        if let Some((owner, first, new)) = &mut block {
            if body.trim().is_empty() {
                out.push(l.get(first.unwrap_or(usize::MAX)..).unwrap_or_default().into());
                if let Some(s) = out.last_mut().filter(|s| !s.is_empty()) {
                    *s = " ".repeat(*new) + s;
                }
                continue;
            }
            if col > *owner || *owner == 0 && first.is_some_and(|f| col >= f && f > 0) {
                let f = *first.get_or_insert(col);
                out.push(" ".repeat(*new + col.saturating_sub(f)) + body);
                continue;
            }
            block = None;
        }
        let body = body.trim_end();
        if body.is_empty() {
            out.push(String::new());
            continue;
        }
        if body.starts_with('#') {
            // A note belongs to what follows as deep as itself; the nearest level will do.
            let new = levels.iter().rev().find(|(o, _)| *o <= col).map_or(0, |(o, n)| if *o == col { *n } else { n + 2 });
            out.push(" ".repeat(new) + body);
            continue;
        }
        if body.starts_with("---") || body.starts_with("...") || body.starts_with('%') {
            levels = vec![(0, 0)];
            out.push(body.into());
            continue;
        }
        while levels.len() > 1 && levels.last().is_some_and(|(o, _)| *o > col) {
            levels.pop();
        }
        let (o, n) = *levels.last().unwrap_or(&(0, 0));
        let mut new = if o == col { n } else { n + 2 };
        if o != col {
            levels.push((col, new));
        }
        let mut line = " ".repeat(new);
        // Each dash opens a level of its own.
        let (mut rest, mut at) = (body, col);
        while let Some(r) = rest.strip_prefix("- ") {
            let inner = r.trim_start_matches(' ');
            at += rest.len() - inner.len();
            new += 2;
            line.push_str("- ");
            rest = inner;
            levels.push((at, new));
        }
        line.push_str(rest);
        let head = rest.split(" #").next().unwrap_or(rest).trim_end();
        let sign = head.rsplit([' ', ':']).next().unwrap_or_default();
        if sign.starts_with(['|', '>']) && sign[1..].chars().all(|c| matches!(c, '+' | '-')) && (head.len() == sign.len() || head[..head.len() - sign.len()].ends_with(' ')) {
            // The owner is the key, or the dash where there is none.
            let keyed = rest.len() > sign.len() && rest.contains(':');
            let (o, n) = if keyed { (at, new) } else { levels.iter().rev().nth(1).copied().unwrap_or((0, 0)) };
            block = Some((o, None, n + 2));
        }
        out.push(line);
    }
    while out.last().is_some_and(|l| l.trim().is_empty()) && out.len() > 1 {
        out.pop();
    }
    out.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tree_with_kinds_and_lines() {
        let n = read("name: Ultra\nport: 8080\non: true\nday: 2026-12-31\nnone:\nlist:\n  - a\n  - b: 0x1f\n    c: \"1\"\n").unwrap();
        assert_eq!(n.kids.iter().map(|k| k.kind).collect::<Vec<_>>(), ["string", "number", "bool", "date", "null", "array"]);
        assert_eq!((n.kids[5].line, n.kids[5].kids[1].kids[1].line, n.kids[5].kids[1].kids[1].kind), (6, 9, "string"));
        assert_eq!(read("a: 1\n---\nb: 2\n").unwrap().kids.len(), 2);
        assert_eq!(read("").unwrap().kind, "null");
    }
    #[test]
    fn links_do_not_grow_without_end() {
        let n = read("base: &b\n  x: 1\nuse: *b\n").unwrap();
        assert_eq!(n.kids[1].kids[0].value, "1");
        let mut s = String::from("a0: &a0 [x,x,x,x,x,x,x,x,x]\n");
        for i in 1..12 {
            s += &format!("a{i}: &a{i} [{}]\n", vec![format!("*a{}", i - 1); 9].join(","));
        }
        assert_eq!(read(&s).unwrap_err().what, "large");
    }
    #[test]
    fn puts_the_indentation_in_order() {
        let s = "a:\n    b: 1   \n    # note\n    c:\n    -   x: 1\n        y: 2\n    -   z\n    text: |\n        one\n          two\n\n        three\nd: [1,\n  2]\n\n\n";
        let f = format(s).unwrap();
        assert_eq!(f, "a:\n  b: 1\n  # note\n  c:\n  - x: 1\n    y: 2\n  - z\n  text: |\n    one\n      two\n\n    three\nd: [1,\n  2]\n");
        assert_eq!(format(&f).unwrap(), f);
    }
    #[test]
    fn leaves_what_it_would_change() {
        for s in ["a: |2\n    x\n", "- |\n  a\n   b\n- >-\n  c\n", "k: \"one\n    two\"\n", "x:\n- - 1\n  - 2\n- 3\n"] {
            let f = format(s).unwrap();
            assert!(same(&read(&f).unwrap(), &read(s).unwrap()), "{s}\n{f}");
            assert_eq!(format(&f).unwrap(), f);
        }
        assert!(format("a: [1\n").is_err());
    }
}
