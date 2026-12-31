//! Keeps the Windows index out of folders that programs fill with thousands of small, ever-changing files.
//!
//! Microsoft documents a `*` inside a rule as one folder, but other people report more. So the rules grow
//! level by level, and the indexer itself is asked whether another one is needed.
use crate::engine::Res;

/// Found anywhere inside projects.
const DEEP: [&str; 4] = ["node_modules", ".git", ".venv", "__pycache__"];
/// Directly in the folder of the user.
const NEAR: [&str; 7] = [".cargo", ".rustup", ".gradle", ".nuget", ".m2", ".npm", ".vscode"];
const LEVELS: usize = 8;

/// The parts of the indexer that this needs.
pub trait Rules {
    /// Whether it would index this address.
    fn covers(&self, url: &str) -> Res<bool>;
    fn add(&self, url: &str) -> Res<()>;
}

fn names() -> impl Iterator<Item = (&'static str, usize)> {
    DEEP.into_iter().map(|n| (n, LEVELS)).chain(NEAR.into_iter().map(|n| (n, 1)))
}
fn probe(base: &str, name: &str, level: usize) -> String {
    format!(r"{base}{}{name}\x\y.txt", r"a\".repeat(level))
}

/// Of the indexed places those on disks where projects may be: not Start's, and none inside another.
pub fn bases(included: Vec<String>) -> Vec<String> {
    let mut all: Vec<String> = included
        .into_iter()
        .filter(|u| {
            let u = u.to_lowercase();
            u.strip_prefix("file:///").is_some_and(|p| p.as_bytes().get(1) == Some(&b':')) && u.ends_with('\\') && !u.contains('*') && !u.contains(r"\programdata\")
        })
        .collect();
    all.sort_by_key(|u| u.len());
    let mut out: Vec<String> = vec![];
    for u in all {
        if !out.iter().any(|b| u.to_lowercase().starts_with(&b.to_lowercase())) {
            out.push(u);
        }
    }
    out
}

/// Adds what is missing. `added` hears of every new rule, also when a later one fails.
pub fn exclude(r: &dyn Rules, bases: &[String], added: &mut Vec<String>) -> Res<()> {
    for base in bases {
        for (name, levels) in names() {
            for level in 0..=levels {
                if r.covers(&probe(base, name, level))? {
                    let url = format!(r"{base}{}{name}\*", r"*\".repeat(level));
                    r.add(&url)?;
                    added.push(url);
                }
            }
        }
    }
    if excluded(r, bases)? { Ok(()) } else { Err("the indexer ignores the rules".into()) }
}

pub fn excluded(r: &dyn Rules, bases: &[String]) -> Res<bool> {
    for base in bases {
        for (name, levels) in names() {
            for level in 0..=levels {
                if r.covers(&probe(base, name, level))? {
                    return Ok(false);
                }
            }
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// An indexer whose `*` stands for one folder, or for any number of them.
    struct Fake {
        many: bool,
        deaf: bool,
        rules: RefCell<Vec<String>>,
    }
    fn fits(rule: &[&str], path: &[&str], many: bool) -> bool {
        match (rule, path) {
            (["*"], p) => !p.is_empty(),
            (["*", r @ ..], [_, p @ ..]) => fits(r, p, many) || (many && fits(rule, p, many)),
            ([a, r @ ..], [b, p @ ..]) => a == b && fits(r, p, many),
            _ => false,
        }
    }
    impl Rules for Fake {
        fn covers(&self, url: &str) -> Res<bool> {
            let split = |s: &str| s.split('\\').map(str::to_owned).collect::<Vec<_>>();
            let p = split(url);
            let p: Vec<&str> = p.iter().map(String::as_str).collect();
            Ok(!self.rules.borrow().iter().any(|r| fits(&split(r).iter().map(String::as_str).collect::<Vec<_>>(), &p, self.many)))
        }
        fn add(&self, url: &str) -> Res<()> {
            if !self.deaf {
                self.rules.borrow_mut().push(url.into());
            }
            Ok(())
        }
    }

    #[test]
    fn works_with_both_meanings_of_the_star() {
        let bases = bases([r"file:///C:\Users\", r"file:///C:\Users\Me\Docs\", r"file:///C:\ProgramData\Microsoft\Windows\Start Menu\", "csc://x/", r"file:///D:\", r"file:///C:\Users\*\AppData\"].map(String::from).to_vec());
        assert_eq!(bases, [r"file:///D:\", r"file:///C:\Users\"]);
        for (many, count) in [(false, 100), (true, 44)] {
            let f = Fake { many, deaf: false, rules: Default::default() };
            let mut added = vec![];
            exclude(&f, &bases, &mut added).unwrap();
            assert_eq!((added.len(), &added), (count, &*f.rules.borrow()));
            assert!(!f.covers(r"file:///C:\Users\Me\source\repos\app\node_modules\left-pad\index.js").unwrap());
            assert!(!f.covers(r"file:///C:\Users\Me\.cargo\registry\a.rs").unwrap());
            assert!(f.covers(r"file:///C:\Users\Me\Documents\node_modules.txt").unwrap());
            assert!(f.covers(r"file:///C:\Users\Me\source\repos\app\src\main.rs").unwrap());
            // A second time there is nothing to add.
            exclude(&f, &bases, &mut vec![]).unwrap();
            assert_eq!(f.rules.borrow().len(), count);
        }
    }

    #[test]
    fn says_when_rules_do_nothing() {
        let f = Fake { many: false, deaf: true, rules: Default::default() };
        assert!(exclude(&f, &[r"file:///C:\Users\".into()], &mut vec![]).is_err());
    }
}
