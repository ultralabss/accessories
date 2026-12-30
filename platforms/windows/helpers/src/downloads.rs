//! Which archives in the downloads folder have just been downloaded, all of them there and at rest. No Windows in here.
use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant},
};

/// Names of downloads that are still under way.
const UNDER_WAY: &[&str] = &[".crdownload", ".part", ".partial", ".opdownload", ".download", ".tmp", ".!qb", ".!ut"];
/// This long nothing may change.
const REST: Duration = Duration::from_millis(1500);
/// Browsers mark a file a moment after it has its name; what has no mark by then was not downloaded.
const MARK: Duration = Duration::from_secs(8);
/// Parts that are missing are waited for this long.
const PARTS: Duration = Duration::from_secs(24 * 3600);
/// Written longer ago: an old download that was moved here.
const FRESH: i64 = 10 * 60 * 1000;

pub struct File {
    pub name: String,
    pub size: u64,
    /// Milliseconds since 1970.
    pub time: i64,
}
struct New {
    size: u64,
    time: i64,
    /// Since when it has not changed, and when it was first seen.
    rest: Instant,
    seen: Instant,
    changed: Instant,
    downloaded: bool,
    /// Parts were missing when so many files were at rest.
    missing: Option<usize>,
}
pub struct Downloads {
    /// Size and time of all archives that are not to be touched: a new name or the way back from the bin changes neither.
    done: HashSet<(u64, i64)>,
    under_way: HashSet<String>,
    ended: Option<Instant>,
    new: HashMap<String, New>,
}
fn under_way(n: &str) -> bool {
    let n = n.to_lowercase();
    UNDER_WAY.iter().any(|e| n.ends_with(e))
}
impl Downloads {
    /// What is there already stays as it is.
    pub fn new(files: &[File]) -> Downloads {
        Downloads {
            done: files.iter().filter(|f| f.size > 0).map(|f| (f.size, f.time)).collect(),
            under_way: files.iter().filter(|f| under_way(&f.name)).map(|f| f.name.clone()).collect(),
            ended: None,
            new: HashMap::new(),
        }
    }
    /// `known` says what is an archive, `web` whether a file carries the mark of the internet, `clock` is the time of day.
    /// Gives back what can be taken out now; `finish` or `missing` has to follow for each.
    pub fn look(&mut self, files: &[File], now: Instant, clock: i64, known: impl Fn(&str) -> bool, web: impl Fn(&str) -> bool) -> Vec<String> {
        let going: HashSet<String> = files.iter().filter(|f| under_way(&f.name)).map(|f| f.name.clone()).collect();
        if self.under_way.difference(&going).next().is_some() {
            self.ended = Some(now);
        }
        self.new.retain(|n, _| files.iter().any(|f| f.name == *n));
        for f in files.iter().filter(|f| known(&f.name) && !under_way(&f.name)) {
            if self.done.contains(&(f.size, f.time)) {
                self.new.remove(&f.name);
                continue;
            }
            let n = self.new.entry(f.name.clone()).or_insert(New { size: f.size, time: f.time, rest: now, seen: now, changed: now, downloaded: false, missing: None });
            if (n.size, n.time) != (f.size, f.time) {
                (n.size, n.time, n.rest, n.changed, n.missing) = (f.size, f.time, now, now, None);
            }
            // The name of the file under way often begins with that of the whole.
            if going.iter().any(|g| g.starts_with(&f.name)) || f.size == 0 {
                n.rest = now;
            }
            // It got its name or its contents just when a file under way went.
            let ended = self.ended.is_some_and(|t| t.max(n.changed) - t.min(n.changed) < Duration::from_secs(2));
            n.downloaded |= ended || clock - f.time < FRESH && web(&f.name);
        }
        self.under_way = going;
        let old: Vec<_> = self.new.iter().filter(|(_, n)| if n.downloaded { now - n.seen > PARTS } else { now - n.rest > MARK }).map(|(k, _)| k.clone()).collect();
        self.finish(&old);
        let resting = self.resting(now);
        let mut l: Vec<_> = self.new.iter().filter(|(_, n)| n.downloaded && now - n.rest >= REST && n.missing != Some(resting)).map(|(k, _)| k.clone()).collect();
        l.sort();
        l
    }
    fn resting(&self, now: Instant) -> usize {
        self.new.values().filter(|n| now - n.rest >= REST).count()
    }
    /// Whether it still waits for being taken out.
    pub fn has(&self, name: &str) -> bool {
        self.new.contains_key(name)
    }
    /// Whether a part of an archive is still being written.
    pub fn moving(&self, name: &str, now: Instant) -> bool {
        self.new.get(name).is_some_and(|n| now - n.rest < REST)
    }
    /// Parts are missing: it comes again when more is there.
    pub fn missing(&mut self, name: &str, now: Instant) {
        let r = self.resting(now);
        if let Some(n) = self.new.get_mut(name) {
            n.missing = Some(r);
        }
    }
    /// These are not looked at again.
    pub fn finish(&mut self, names: &[String]) {
        for n in names {
            if let Some(n) = self.new.remove(n) {
                self.done.insert((n.size, n.time));
            }
        }
    }
    /// Something is about to happen without another change in the folder.
    pub fn waits(&self, now: Instant) -> bool {
        let r = self.resting(now);
        self.new.values().any(|n| n.missing != Some(r))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLOCK: i64 = 1_800_000_000_000;
    fn f(name: &str, size: u64, time: i64) -> File {
        File { name: name.into(), size, time: CLOCK + time }
    }
    fn known(n: &str) -> bool {
        n.ends_with(".zip") || n.ends_with(".rar")
    }
    struct Try(Downloads, Instant);
    impl Try {
        fn at(&mut self, s: f32, files: &[File], web: bool) -> Vec<String> {
            self.0.look(files, self.1 + Duration::from_secs_f32(s), CLOCK, known, |_| web)
        }
    }
    fn begin(files: &[File]) -> Try {
        Try(Downloads::new(files), Instant::now())
    }

    #[test]
    fn chrome_and_firefox() {
        let old = || f("starý.zip", 5, -9_000_000);
        // Under a name of its own first
        let mut t = begin(&[old()]);
        assert!(t.at(0., &[old(), f("Nepotvrdené 1.crdownload", 50, 0)], false).is_empty());
        assert!(t.at(1., &[old(), f("fotky.zip", 90, 1)], false).is_empty());
        assert!(t.at(2., &[old(), f("fotky.zip", 90, 1)], false).is_empty());
        assert_eq!(t.at(3., &[old(), f("fotky.zip", 90, 1)], false), ["fotky.zip"]);
        t.0.finish(&["fotky.zip".into()]);
        // Neither a new name nor the way back from the bin brings it again.
        assert!(t.at(4., &[f("iný názov.zip", 90, 1), f("v2.zip", 5, -9_000_000)], true).is_empty());
        assert!(!t.0.waits(t.1 + Duration::from_secs(4)));
        // An empty file holds the place while the other grows; the mark comes later.
        let mut t = begin(&[]);
        assert!(t.at(0., &[f("a.zip", 0, 0), f("a.zip.part", 10, 0)], false).is_empty());
        assert!(t.at(60., &[f("a.zip", 0, 0), f("a.zip.part", 99, 60_000)], false).is_empty());
        assert!(t.at(61., &[f("a.zip", 99, 60_000)], true).is_empty());
        assert_eq!(t.at(63., &[f("a.zip", 99, 60_000)], true), ["a.zip"]);
    }
    #[test]
    fn what_was_not_downloaded_stays() {
        let mut t = begin(&[]);
        // Made here by the user
        for s in [0., 3., 9.] {
            assert!(t.at(s, &[f("moje.zip", 9, 0)], false).is_empty());
        }
        assert!(t.at(20., &[f("moje.zip", 9, 0)], true).is_empty());
        // Neither when a download ends a little later
        for (s, more) in [(21., f("b.crdownload", 1, 0)), (25., f("b.crdownload", 9, 0)), (26., f("b.zip", 10, 0))] {
            assert!(t.at(s, &[f("m2.zip", 8, 0), more], false).is_empty());
        }
        assert_eq!(t.at(29., &[f("m2.zip", 8, 0), f("b.zip", 10, 0)], false), ["b.zip"]);
        // An old one from another folder
        for s in [30., 33., 40.] {
            assert!(t.at(s, &[f("dávno.zip", 7, -FRESH - 1)], true).is_empty());
        }
        assert!(t.at(50., &[f("text.txt", 7, 0)], true).is_empty());
    }
    #[test]
    fn parts_come_one_after_another() {
        let mut t = begin(&[]);
        let (a, b) = (|| f("a.part1.rar", 9, 0), |n| f("a.part2.rar", n, 5000));
        assert!(t.at(0., &[a()], true).is_empty());
        assert_eq!(t.at(2., &[a()], true), ["a.part1.rar"]);
        t.0.missing("a.part1.rar", t.1 + Duration::from_secs(2));
        assert!(t.at(3., &[a()], true).is_empty());
        assert!(!t.0.waits(t.1 + Duration::from_secs(3)));
        assert!(t.at(5., &[a(), b(3)], true).is_empty());
        assert!(t.0.moving("a.part2.rar", t.1 + Duration::from_secs(5)) && t.0.waits(t.1 + Duration::from_secs(5)));
        assert!(t.at(6., &[a(), b(8)], true).is_empty());
        assert_eq!(t.at(8., &[a(), b(8)], true), ["a.part1.rar", "a.part2.rar"]);
        t.0.finish(&["a.part1.rar".into(), "a.part2.rar".into()]);
        assert!(t.at(9., &[a(), b(8)], true).is_empty());
    }
}
