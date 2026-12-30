//! The line of text being typed.

#[derive(Default, Clone)]
pub struct Field {
    pub text: Vec<char>,
    pub caret: usize,
    /// The other end of the selection.
    pub anchor: usize,
    /// For a longer text: ends of lines and tabs stay, shown as signs.
    pub long: bool,
}
/// How they are shown.
const SIGNS: [(char, char); 2] = [('\n', '↵'), ('\t', '⇥')];
impl Field {
    pub fn string(&self) -> String {
        self.text.iter().collect()
    }
    /// The text with its lines and tabs.
    pub fn whole(&self) -> String {
        self.string().replace('↵', "\r\n").replace('⇥', "\t")
    }
    pub fn range(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }
    pub fn clear(&mut self) {
        *self = Field { long: self.long, ..Default::default() };
    }
    pub fn selected(&self) -> String {
        let (a, b) = self.range();
        self.text[a..b].iter().collect()
    }
    pub fn insert(&mut self, s: &str) {
        let (a, b) = self.range();
        let sign = |c: char| SIGNS.iter().find(|s| s.0 == c).map_or(c, |s| if self.long { s.1 } else { ' ' });
        let most = if self.long { crate::snips::LONG } else { 300 };
        let new: Vec<char> = s.chars().map(sign).filter(|c| !c.is_control()).take(most.saturating_sub(self.text.len())).collect();
        let n = new.len();
        self.text.splice(a..b, new);
        self.caret = a + n;
        self.anchor = self.caret;
    }
    fn word(&self, from: usize, back: bool) -> usize {
        let mut i = from;
        if back {
            while i > 0 && self.text[i - 1] == ' ' {
                i -= 1;
            }
            while i > 0 && self.text[i - 1] != ' ' {
                i -= 1;
            }
        } else {
            while i < self.text.len() && self.text[i] != ' ' {
                i += 1;
            }
            while i < self.text.len() && self.text[i] == ' ' {
                i += 1;
            }
        }
        i
    }
    pub fn delete(&mut self, back: bool, word: bool) {
        if self.caret == self.anchor {
            self.anchor = match (back, word) {
                (_, true) => self.word(self.caret, back),
                (true, _) => self.caret.saturating_sub(1),
                _ => (self.caret + 1).min(self.text.len()),
            };
        }
        self.insert("");
    }
    /// `to` is a place in the text; `extend` keeps the other end of the selection.
    pub fn go(&mut self, to: usize, extend: bool) {
        self.caret = to.min(self.text.len());
        if !extend {
            self.anchor = self.caret;
        }
    }
    pub fn step(&mut self, back: bool, word: bool, extend: bool) {
        let (a, b) = self.range();
        let to = match (back, word) {
            // Without Shift a selection ends at its edge.
            _ if a != b && !extend && !word => if back { a } else { b },
            (_, true) => self.word(self.caret, back),
            (true, _) => self.caret.saturating_sub(1),
            _ => self.caret + 1,
        };
        self.go(to, extend);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing() {
        let mut f = Field::default();
        f.insert("ahoj svet");
        f.delete(true, true);
        assert_eq!(f.string(), "ahoj ");
        f.step(true, false, false);
        f.step(true, true, true);
        assert_eq!(f.selected(), "ahoj");
        f.insert("Čau\r\n");
        assert_eq!((f.string().as_str(), f.caret), ("Čau  ", 4));
        f.delete(false, false);
        f.delete(false, false);
        f.go(99, false);
        assert_eq!((f.string().as_str(), f.caret), ("Čau ", 4));
        f.go(0, true);
        f.delete(true, false);
        assert!(f.text.is_empty());
        f.delete(true, true);
        f.insert(&"x".repeat(1000));
        assert_eq!(f.text.len(), 300);
        let mut f = Field { long: true, ..Default::default() };
        f.insert("a\r\n\tb");
        assert_eq!((f.string().as_str(), f.whole().as_str()), ("a↵⇥b", "a\r\n\tb"));
    }
}
