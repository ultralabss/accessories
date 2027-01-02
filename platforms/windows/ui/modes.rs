//! Signs of the modes on a 24 x 24 grid, from Lucide (ISC licence, see ../bar/assets/LUCIDE.txt).
//! `modes.json` has one on each line, `name: path`; the settings page has the same in `modes.js`.
const ALL: &str = include_str!("modes.json");

/// The moon for one that is not known.
pub fn sign(name: &str) -> &'static str {
    let mut all = ALL.lines().filter_map(|l| {
        let mut p = l.split('"');
        let (name, path) = (p.nth(1)?, p.nth(1)?);
        Some((name, path))
    });
    let moon = all.clone().next().map_or("", |m| m.1);
    all.find(|m| m.0 == name).map_or(moon, |m| m.1)
}

#[cfg(test)]
mod tests {
    #[test]
    fn signs() {
        assert!(super::sign("cup").starts_with("M10 2v2") && super::sign("x") == super::sign("moon") && super::sign("moon").starts_with("M20.985"));
    }
}
