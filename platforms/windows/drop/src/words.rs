//! What the window says, in Slovak and English.
use crate::engine::Stage;
pub use crate::units::{number, size};

pub fn files(n: usize, sk: bool) -> String {
    let w = match (n, sk) {
        (1, true) => "súbor",
        (2..=4, true) => "súbory",
        (_, true) => "súborov",
        (1, false) => "file",
        _ => "files",
    };
    format!("{} {w}", number(n as u64, sk))
}
/// Name of the first one and how many more there are.
pub fn first(name: &str, n: usize, sk: bool) -> String {
    match n {
        0 | 1 => name.into(),
        _ if sk => format!("{name} a ešte {}", number(n as u64 - 1, sk)),
        _ => format!("{name} and {} more", number(n as u64 - 1, sk)),
    }
}
/// What went wrong, in a few words for under a name.
pub fn short(s: &Stage, sk: bool) -> &'static str {
    let (a, b) = match s {
        Stage::Ask | Stage::Waiting => ("Čaká na súhlas", "Waiting"),
        Stage::Moving => ("Posiela sa", "Sending"),
        Stage::Done => ("Odoslané", "Sent"),
        Stage::Refused => ("Odmietnuté", "Declined"),
        Stage::Stopped => ("Zrušené", "Cancelled"),
        Stage::Failed("busy") => ("Má inú prácu", "Busy"),
        Stage::Failed("pin") => ("Chce PIN", "Needs a PIN"),
        Stage::Failed("empty") => ("Prázdny priečinok", "Empty folder"),
        Stage::Failed(_) => ("Nepodarilo sa", "Failed"),
    };
    if sk { a } else { b }
}
/// The same as a sentence.
pub fn why(s: &Stage, sk: bool) -> &'static str {
    let (a, b) = match s {
        Stage::Refused => ("Druhá strana to odmietla.", "The other side declined."),
        Stage::Stopped => ("Druhá strana to zrušila.", "The other side cancelled."),
        Stage::Failed("busy") => ("Druhé zariadenie práve prijíma niečo iné.", "The other device is busy receiving."),
        Stage::Failed("pin") => ("Druhé zariadenie chce PIN. Vypni ho tam.", "The other device wants a PIN."),
        Stage::Failed("changed") => ("Súbor prišiel poškodený alebo sa zmenil.", "The file changed or came damaged."),
        Stage::Failed("empty") => ("Nie je v tom žiadny súbor.", "There is no file in it."),
        Stage::Failed("many") => ("Je v tom priveľa súborov.", "There are too many files in it."),
        Stage::Failed("write") => ("Nedá sa uložiť. Je na disku miesto?", "Could not be saved. Is the disk full?"),
        Stage::Failed("read") => ("Súbor sa nedá prečítať.", "The file cannot be read."),
        _ => ("Spojenie sa prerušilo.", "The connection was lost."),
    };
    if sk { a } else { b }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slovak_and_english() {
        assert_eq!([1, 3, 5, 1200].map(|n| files(n, true)), ["1 súbor", "3 súbory", "5 súborov", "1\u{a0}200 súborov"]);
        assert_eq!([1, 2].map(|n| files(n, false)), ["1 file", "2 files"]);
        assert_eq!((first("a.jpg", 1, true), first("a.jpg", 4, true)), ("a.jpg".into(), "a.jpg a ešte 3".into()));
    }
}
