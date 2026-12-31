//! Comparing what was typed with names: case and accents do not matter.

/// Lower case without accents.
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    fold_into(s, &mut out);
    out
}
pub fn fold_into(s: &str, out: &mut String) {
    out.clear();
    if s.is_ascii() {
        out.push_str(s);
        out.make_ascii_lowercase();
        return;
    }
    for c in s.chars().flat_map(char::to_lowercase) {
        out.push(match c {
            'á' | 'ä' | 'â' | 'à' | 'ã' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
            'č' | 'ç' | 'ć' | 'ĉ' | 'ċ' => 'c',
            'ď' | 'đ' => 'd',
            'é' | 'ě' | 'ë' | 'ê' | 'è' | 'ē' | 'ė' | 'ę' => 'e',
            'ğ' | 'ģ' => 'g',
            'í' | 'ï' | 'î' | 'ì' | 'ī' | 'į' | 'ı' => 'i',
            'ķ' => 'k',
            'ľ' | 'ĺ' | 'ł' | 'ļ' => 'l',
            'ň' | 'ñ' | 'ń' | 'ņ' => 'n',
            'ó' | 'ô' | 'ö' | 'ò' | 'õ' | 'ő' | 'ø' | 'ō' => 'o',
            'ŕ' | 'ř' => 'r',
            'š' | 'ś' | 'ş' | 'ș' | 'ß' => 's',
            'ť' | 'ţ' | 'ț' => 't',
            'ú' | 'ů' | 'ü' | 'û' | 'ù' | 'ű' | 'ū' | 'ų' => 'u',
            'ý' | 'ÿ' => 'y',
            'ž' | 'ź' | 'ż' => 'z',
            // Accents stored as their own characters, as files from a Mac have them.
            '\u{300}'..='\u{36f}' => continue,
            c => c,
        });
    }
}

/// Whether a word of `name` begins at byte `i`.
fn begins(name: &str, i: usize) -> bool {
    !name[..i].chars().next_back().is_some_and(char::is_alphanumeric)
}
/// Best place of `t`: 2 at the start of a word, 1 inside one.
fn place(name: &str, t: &str) -> u8 {
    let mut best = 0;
    for (i, _) in name.match_indices(t) {
        if begins(name, i) {
            return 2;
        }
        best = 1;
    }
    best
}

/// How well a folded name answers a folded query without spaces around it.
pub fn score(q: &str, name: &str) -> Option<i32> {
    if q.is_empty() || name.is_empty() {
        return None;
    }
    let long = (name.len() as i32 - q.len() as i32).clamp(0, 60);
    if name == q {
        return Some(1000);
    }
    if name.starts_with(q) {
        return Some(900 - long);
    }
    // One letter in the middle of something says nothing.
    let whole = place(name, q);
    if whole == 2 {
        return Some(800 - long);
    }
    if q.len() < 2 {
        return None;
    }
    let mut worst = 2;
    for t in q.split_whitespace() {
        worst = worst.min(place(name, t));
        if worst == 0 {
            break;
        }
    }
    if worst == 2 {
        return Some(700 - long);
    }
    let mut first = name.split(|c: char| !c.is_alphanumeric()).filter_map(|w| w.chars().next());
    if q.chars().all(|c| first.next() == Some(c)) {
        return Some(650 - long);
    }
    (worst == 1).then_some(500 - long)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accents_do_not_matter() {
        assert_eq!(fold("Čučoriedka ŽĽAB"), "cucoriedka zlab");
        assert_eq!(fold("ty\u{301}z\u{30c}den\u{30c}"), "tyzden");
        assert_eq!(fold("Firma s.r.o"), "firma s.r.o");
    }

    #[test]
    fn better_matches_come_first() {
        let s = |n: &str, q: &str| score(q, &fold(n));
        let list = ["Word", "WordPad", "Microsoft Word", "Swordfish"].map(|n| s(n, "word").unwrap());
        assert!(list.windows(2).all(|w| w[0] > w[1]), "{list:?}");
        assert!(s("Visual Studio Code", "vsc").is_some() && s("Visual Studio Code", "code visual").is_some());
        assert_eq!(s("Visual Studio Code", "vsx"), None);
        assert_eq!(s("Kalkulačka", "u"), None);
        assert_eq!(s("Faktúra máj.pdf", "maj fakt").map(|v| v > 600), Some(true));
    }
}
