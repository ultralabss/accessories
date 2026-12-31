//! From the pieces the model wrote to the text that is put into the program.

/// Capital letters at the start and after the end of a sentence, which the model leaves out
/// in a part of the recordings. Words are never changed.
pub fn tidy(pieces: &[String]) -> String {
    let mut out = String::new();
    let mut start = true;
    let all = pieces.iter().map(|p| p.trim()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
    let mut last = ' ';
    for c in all.chars() {
        if c == ' ' && last == ' ' {
            continue;
        }
        if start && c.is_alphabetic() {
            out.extend(c.to_uppercase());
        } else {
            out.push(c);
        }
        if c.is_alphanumeric() {
            start = false;
        } else if c == ' ' && matches!(last, '?' | '!') || c == ' ' && last == '.' && ends(&out) {
            start = true;
        }
        last = c;
    }
    out.trim().into()
}
/// Whether the full stop before the space ends a sentence, and not a number such as `15. augusta` or a shortcut.
fn ends(s: &str) -> bool {
    let w = s.trim_end().trim_end_matches('.').rsplit([' ', '(']).next().unwrap_or("");
    !matches!(w, "napr" | "resp") && w.chars().count() > 3 && !w.contains('.') && !w.chars().all(|c| c.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::tidy;
    fn t(s: &[&str]) -> String {
        tidy(&s.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn sentences_begin_with_a_capital() {
        assert_eq!(t(&["ahoj, ako sa máš? dobre. ďakujem pekne", " čo ty "]), "Ahoj, ako sa máš? Dobre. Ďakujem pekne čo ty");
        assert_eq!(t(&["", " "]), "");
    }
    #[test]
    fn dates_and_shortcuts_stay() {
        assert_eq!(t(&["prídem 15. augusta o 10. hodine, napr. autom"]), "Prídem 15. augusta o 10. hodine, napr. autom");
        assert_eq!(t(&["150 kusov"]), "150 kusov");
    }
}
