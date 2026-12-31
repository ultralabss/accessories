//! The colour chosen in our settings, key `accent` of `island.cfg`. `None`: take the one of Windows.

/// The same colours as in `settings/ui/kit.js`.
pub fn chosen(cfg: &str) -> Option<[u8; 3]> {
    let v = cfg.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('=')).filter(|(k, _)| k.trim() == "accent").map(|(_, v)| v.trim()).last()?;
    Some(match v {
        "blue" => [0x34, 0x78, 0xf6],
        "purple" => [0x9a, 0x55, 0xa3],
        "pink" => [0xe5, 0x5a, 0x9c],
        "red" => [0xec, 0x5f, 0x5d],
        "orange" => [0xe8, 0x88, 0x3a],
        "yellow" => [0xf6, 0xc8, 0x44],
        "green" => [0x6f, 0xb2, 0x4c],
        "gray" => [0x8c, 0x8c, 0x8c],
        _ => return None,
    })
}
