//! The user's own short list, kept in `reminders.json` on this computer only. No Windows calls.
use serde_json::{json, Value};

/// More would not be a short list.
pub const MOST: usize = 200;

/// `None` when the file is damaged.
pub fn parse(s: &str) -> Option<Vec<String>> {
    let v: Value = serde_json::from_str(s).ok()?;
    Some(v.as_array()?.iter().filter_map(|t| t.as_str()).map(String::from).take(MOST).collect())
}
pub fn write(l: &[String]) -> String {
    serde_json::to_string_pretty(l).unwrap_or_default()
}
pub fn read(l: &[String], sk: bool) -> Value {
    let list: Vec<_> = l.iter().map(|t| json!({"text": t})).collect();
    let note = if sk { "Všetko hotovo. Kliknutím pridáš pripomienku." } else { "All reminders completed. Click to add one." };
    json!({"open": l.len(), "list": list, "note": note})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_and_back() {
        let l = vec!["Kúpiť \"mlieko\"".to_string(), "Zubár".into()];
        assert_eq!(parse(&write(&l)), Some(l.clone()));
        assert_eq!((read(&l, true)["open"].as_u64(), read(&[], true)["open"].as_u64()), (Some(2), Some(0)));
        assert!(parse("{").is_none() && parse("{}").is_none());
    }
}
