//! Batteries of headphones, mice and others, as the island reads them, in the words of a widget.
//! The island writes `devices.txt`: kind, percent, 1 while it charges, and the name, divided by tabs.
use serde_json::{json, Value};

pub fn tone(level: f64, charging: bool) -> &'static str {
    match level {
        _ if charging => "green",
        l if l <= 0.1 => "red",
        l if l <= 0.2 => "yellow",
        _ => "green",
    }
}
/// `file` is `None` while the island does not run.
pub fn read(file: Option<&str>, own: Option<(f64, bool)>, sk: bool) -> Value {
    let one = |name: &str, icon: &str, level: f64, charging: bool| json!({"name": name, "icon": icon, "level": level, "charging": charging, "tone": tone(level, charging)});
    let mut list: Vec<_> = own.iter().map(|(l, c)| one(if sk { "Počítač" } else { "This PC" }, "laptop", *l, *c)).collect();
    list.extend(file.unwrap_or("").lines().filter_map(|l| {
        let mut p = l.splitn(4, '\t');
        let (kind, level, charging, name) = (p.next()?, p.next()?.parse::<u8>().ok()?.min(100), p.next()? == "1", p.next()?);
        let icon = match kind {
            "audio" | "case" => "headphones",
            "mouse" | "keyboard" | "gamepad" => kind,
            "computer" => "laptop",
            _ => "bluetooth",
        };
        Some(one(name, icon, level as f64 / 100.0, charging))
    }));
    let note = match (list.is_empty(), file.is_some(), sk) {
        (false, ..) => "",
        (_, true, true) => "Pripoj bezdrôtové slúchadlá, myš alebo klávesnicu.",
        (_, true, false) => "Connect wireless headphones, a mouse or a keyboard.",
        (_, false, true) => "Batérie zariadení číta Ultra Island. Zapni ho v nastaveniach.",
        (_, false, false) => "Ultra Island reads the batteries of devices. Turn it on in the settings.",
    };
    json!({"list": list, "note": note})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows() {
        let v = read(Some("audio\t55\t0\tBarracuda X\nmouse\t8\t0\tMyš\nbroken\n"), Some((0.8, true)), true);
        let l: Vec<_> = v["list"].as_array().unwrap().iter().map(|d| (d["name"].as_str().unwrap(), d["icon"].as_str().unwrap(), d["tone"].as_str().unwrap())).collect();
        assert_eq!(l, [("Počítač", "laptop", "green"), ("Barracuda X", "headphones", "green"), ("Myš", "mouse", "red")]);
        assert!(read(None, None, true)["note"].as_str().unwrap().contains("Island") && read(Some(""), None, false)["note"].as_str().unwrap().starts_with("Connect"));
    }
}
