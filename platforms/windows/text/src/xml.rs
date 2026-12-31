//! XML: whether its parts are closed, and each part on a line of its own.
use crate::shape::Wrong;

#[derive(Debug, PartialEq)]
enum Part<'a> {
    Open(&'a str, &'a str),
    /// `<a/>`
    Alone(&'a str),
    Close(&'a str, &'a str),
    /// A comment, CDATA, a declaration
    Other(&'a str),
    Text(&'a str),
}
fn parts(text: &str) -> Result<Vec<(Part<'_>, usize)>, Wrong> {
    let mut out = vec![];
    let mut i = 0;
    let to = |i: usize, start: &str, end: &str| text[i..].starts_with(start).then(|| text[i + start.len()..].find(end).map(|n| i + start.len() + n + end.len()).ok_or_else(|| Wrong::at(text, i, "unclosed")));
    while i < text.len() {
        let rest = &text[i..];
        if !rest.starts_with('<') {
            let n = rest.find('<').unwrap_or(rest.len());
            out.push((Part::Text(&rest[..n]), i));
            i += n;
            continue;
        }
        if let Some(end) = to(i, "<!--", "-->").or_else(|| to(i, "<![CDATA[", "]]>")).or_else(|| to(i, "<?", "?>")) {
            let end = end?;
            out.push((Part::Other(&text[i..end]), i));
            i = end;
            continue;
        }
        // To the bracket that is not in quotes; a declaration may hold others.
        let (mut quote, mut deep, mut end) = (None, 0, None);
        for (n, c) in rest.char_indices() {
            match (quote, c) {
                (Some(q), c) if q == c => quote = None,
                (Some(_), _) => {}
                (None, '"' | '\'') => quote = Some(c),
                (None, '[') => deep += 1,
                (None, ']') => deep -= 1,
                (None, '>') if deep <= 0 => {
                    end = Some(n + 1);
                    break;
                }
                (None, '<') if n > 0 && !rest.starts_with("<!") => break,
                _ => {}
            }
        }
        let s = &rest[..end.ok_or_else(|| Wrong::at(text, i, "unclosed"))?];
        let name = |s: &str| s.trim_start_matches(['<', '/']).split(|c: char| c.is_whitespace() || c == '/' || c == '>').next().unwrap_or_default().len();
        out.push((
            if s.starts_with("<!") {
                Part::Other(s)
            } else if s.starts_with("</") {
                Part::Close(&s[2..2 + name(s)], s)
            } else if name(s) == 0 {
                return Err(Wrong::at(text, i, "name"));
            } else if s.ends_with("/>") {
                Part::Alone(s)
            } else {
                Part::Open(&s[1..1 + name(s)], s)
            },
            i,
        ));
        i += s.len();
    }
    Ok(out)
}
fn whole<'a>(text: &'a str) -> Result<Vec<(Part<'a>, usize)>, Wrong> {
    let all = parts(text)?;
    let mut open: Vec<(&str, usize)> = vec![];
    for (p, at) in &all {
        match p {
            Part::Open(n, _) => open.push((n, *at)),
            Part::Close(n, _) => match open.pop() {
                Some((o, _)) if o == *n => {}
                Some((o, _)) => return Err(Wrong { more: o.into(), ..Wrong::at(text, *at, "closes") }),
                None => return Err(Wrong::at(text, *at, "extra")),
            },
            _ => {}
        }
    }
    match open.pop() {
        Some((n, at)) => Err(Wrong { more: n.into(), ..Wrong::at(text, at, "open") }),
        None => Ok(all),
    }
}
pub fn check(text: &str) -> Result<(), Wrong> {
    whole(text).map(|_| ())
}

/// Parts that hold text and others side by side stay as they are, because there the space has a meaning.
pub fn format(text: &str, step: &str) -> Result<String, Wrong> {
    let p = whole(text)?;
    let blank = |i: usize| matches!(p.get(i), Some((Part::Text(t), _)) if t.trim().is_empty());
    // For each opening part, where it closes and whether text lies directly in it
    let mut ends = vec![(0, false); p.len()];
    let mut open = vec![];
    for (i, (x, _)) in p.iter().enumerate() {
        match x {
            Part::Open(..) => open.push(i),
            Part::Close(..) => {
                if let Some(o) = open.pop() {
                    ends[o].0 = i;
                }
            }
            Part::Text(t) if !t.trim().is_empty() => {
                if let Some(o) = open.last() {
                    ends[*o].1 = true;
                }
            }
            Part::Other(t) if t.starts_with("<![") => {
                if let Some(o) = open.last() {
                    ends[*o].1 = true;
                }
            }
            _ => {}
        }
    }
    let raw = |i: usize| match p[i].0 {
        Part::Open(_, s) | Part::Close(_, s) | Part::Alone(s) | Part::Other(s) | Part::Text(s) => s,
    };
    let (mut out, mut deep, mut i) = (String::with_capacity(text.len() * 2), 0usize, 0);
    while i < p.len() {
        if blank(i) {
            // One empty line may stay between parts.
            if raw(i).matches('\n').count() > 1 && !out.is_empty() && i + 1 < p.len() && !matches!(p[i + 1].0, Part::Close(..)) && i > 0 && !matches!(p[i - 1].0, Part::Open(..)) {
                out.push('\n');
            }
            i += 1;
            continue;
        }
        if matches!(p[i].0, Part::Close(..)) {
            deep = deep.saturating_sub(1);
        }
        (0..deep).for_each(|_| out.push_str(step));
        if let Part::Open(_, s) = p[i].0 {
            let (end, mixed) = ends[i];
            let kept = mixed || s.contains("xml:space=\"preserve\"");
            if kept || end == i + 1 || end == i + 2 && blank(i + 1) {
                for j in i..=end {
                    if kept || !blank(j) {
                        out.push_str(raw(j));
                    }
                }
                i = end;
            } else {
                out.push_str(s);
                deep += 1;
            }
        } else {
            out.push_str(raw(i).trim());
        }
        out.push('\n');
        i += 1;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lays_out() {
        let s = "<?xml version=\"1.0\"?><!-- n --><a x=\"1>2\"><b>text <i>in</i> more</b><c/><d></d><e><f>1</f></e></a>";
        let f = format(s, "  ").unwrap();
        assert_eq!(f, "<?xml version=\"1.0\"?>\n<!-- n -->\n<a x=\"1>2\">\n  <b>text <i>in</i> more</b>\n  <c/>\n  <d></d>\n  <e>\n    <f>1</f>\n  </e>\n</a>\n");
        assert_eq!(format(&f, "  ").unwrap(), f);
    }
    #[test]
    fn says_what_is_open() {
        let w = check("<a>\n  <b>\n</a>").unwrap_err();
        assert_eq!((w.line, w.what, w.more.as_str()), (3, "closes", "b"));
        assert_eq!(check("<a><b></b>").unwrap_err().what, "open");
        assert_eq!(check("<a").unwrap_err().what, "unclosed");
        assert!(check("<!DOCTYPE a [<!ENTITY x \"y\">]><a><![CDATA[ <z> ]]></a>").is_ok());
    }
}
