//! Prints what the pages read, or changes one thing: `read [page]`, `read set <what> <value as JSON>`.
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if let [set, what, value] = &a[..] {
        assert_eq!(set, "set");
        println!("{:?}", ultra_system::set(what, &serde_json::from_str(value).expect("JSON")));
        return;
    }
    let all = ["network", "bluetooth", "display", "sound", "look", "notify", "input", "power", "storage", "privacy", "about"];
    for p in all.iter().filter(|p| a.is_empty() || a[0] == **p) {
        println!("{p}: {}", ultra_system::read(p).map_or_else(|e| format!("FAILED {e}"), |v| format!("{v:#}")));
    }
}
