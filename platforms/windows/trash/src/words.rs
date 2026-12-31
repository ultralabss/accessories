//! What the panel says, in Slovak and English.

/// `one` for 1, `few` for 2 to 4, `many` otherwise; English uses the first and the last.
fn plural(n: u64, sk: bool, words: [&'static str; 3]) -> &'static str {
    match (n, sk) {
        (1, _) => words[0],
        (2..=4, true) => words[1],
        _ => words[2],
    }
}
/// With spaces between thousands, or commas in English.
pub fn number(n: u64, sk: bool) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(if sk { '\u{a0}' } else { ',' });
        }
        out.push(c);
    }
    out
}
pub fn items(n: u64, sk: bool) -> String {
    let w = if sk { ["položka", "položky", "položiek"] } else { ["item", "", "items"] };
    format!("{} {}", number(n, sk), plural(n, sk, w))
}
/// In the units of Windows, 1024 each.
pub fn size(b: u64, sk: bool) -> String {
    let (mut v, mut u) = (b as f64, 0);
    while v >= 1000.0 && u < 4 {
        v /= 1024.0;
        u += 1;
    }
    let s = if u == 0 || v >= 100.0 { format!("{v:.0}") } else { format!("{v:.1}") };
    let s = s.strip_suffix(".0").unwrap_or(&s).to_string();
    format!("{} {}", if sk { s.replace('.', ",") } else { s }, ["B", "KB", "MB", "GB", "TB"][u])
}
pub fn time(secs: f32, sk: bool) -> String {
    let s = secs.round() as u64;
    match s {
        0..=9 => {
            let t = format!("{:.1} s", secs.max(0.1));
            if sk { t.replace('.', ",") } else { t }
        }
        10..=59 => format!("{s} s"),
        _ => format!("{} min {} s", s / 60, s % 60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slovak_and_english() {
        assert_eq!([0, 1, 3, 5, 1186948].map(|n| items(n, true)), ["0 položiek", "1 položka", "3 položky", "5 položiek", "1\u{a0}186\u{a0}948 položiek"]);
        assert_eq!([1, 2, 1000].map(|n| items(n, false)), ["1 item", "2 items", "1,000 items"]);
        assert_eq!([0, 999, 1000, 26628797235, 2048].map(|b| size(b, true)), ["0 B", "999 B", "1 KB", "24,8 GB", "2 KB"]);
        assert_eq!([0.0, 3.2, 41.0, 125.0].map(|s| time(s, true)), ["0,1 s", "3,2 s", "41 s", "2 min 5 s"]);
    }
}
