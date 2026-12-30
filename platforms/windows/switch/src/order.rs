//! Which program comes first: the one used last, as in the switcher of the Mac.
use crate::apps::{App, Ident};

/// Windows from the one used last to the one used first.
#[derive(Default)]
pub struct Order {
    used: Vec<isize>,
}
impl Order {
    pub fn touch(&mut self, h: isize) {
        self.used.retain(|u| *u != h);
        self.used.insert(0, h);
        self.used.truncate(256);
    }
    /// Windows never seen in front follow in the order they lie on the screen.
    fn rank(&self, h: isize, z: &[isize]) -> usize {
        self.used.iter().position(|u| *u == h).unwrap_or_else(|| 1000 + z.iter().position(|u| *u == h).unwrap_or(9000))
    }
    pub fn sort(&self, apps: &[App], z: &[isize]) -> Vec<Entry> {
        let mut l: Vec<Entry> = apps
            .iter()
            .filter(|a| !a.windows.is_empty())
            .map(|a| {
                let mut windows = a.windows.clone();
                windows.sort_by_key(|h| self.rank(*h, z));
                Entry { id: a.id.clone(), icon: a.open.clone(), name: a.name.clone(), windows }
            })
            .collect();
        l.sort_by_key(|e| self.rank(e.windows[0], z));
        l
    }
}

/// One program in the box.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Entry {
    pub id: Ident,
    pub icon: String,
    pub name: String,
    pub windows: Vec<isize>,
}

/// What is chosen.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Pick {
    pub app: usize,
    /// A window of it, while they are shown.
    pub window: Option<usize>,
}
/// One step on or back in a circle of `n`.
pub fn turn(at: usize, back: bool, n: usize) -> usize {
    if n == 0 { 0 } else if back { (at + n - 1) % n } else { (at + 1) % n }
}
impl Pick {
    /// The first press of Alt+Tab: the program before the one in front.
    pub fn first(l: &[Entry], front: isize, back: bool) -> Pick {
        let here = l.first().is_some_and(|e| e.windows.contains(&front));
        let app = match (back, here) {
            (true, _) => l.len().saturating_sub(1),
            (false, true) => turn(0, false, l.len()),
            (false, false) => 0,
        };
        Pick { app, window: None }
    }
    /// The first press of Alt with the key above Tab. None where there is nothing to go through.
    pub fn first_window(l: &[Entry], front: isize, back: bool) -> Option<Pick> {
        let app = l.iter().position(|e| e.windows.contains(&front))?;
        let at = l[app].windows.iter().position(|h| *h == front)?;
        let n = l[app].windows.len();
        (n > 1).then(|| Pick { app, window: Some(turn(at, back, n)) })
    }
    /// The next program; its windows are put away.
    pub fn next(&mut self, l: &[Entry], back: bool) {
        *self = Pick { app: turn(self.app, back, l.len()), window: None };
    }
    pub fn next_window(&mut self, l: &[Entry], back: bool) {
        let n = l.get(self.app).map_or(0, |e| e.windows.len());
        if n > 1 {
            self.window = Some(self.window.map_or(if back { n - 1 } else { 0 }, |w| turn(w, back, n)));
        }
    }
    /// Takes away the windows that are gone. The choice stays on its program and window, or moves
    /// to the next.
    pub fn prune(&mut self, l: &mut Vec<Entry>, alive: impl Fn(isize) -> bool) {
        let window = self.window.and_then(|w| l.get(self.app)?.windows.get(w).copied());
        let before = l.iter().take(self.app).filter(|e| e.windows.iter().any(|h| alive(*h))).count();
        for e in l.iter_mut() {
            e.windows.retain(|h| alive(*h));
        }
        let stays = l.get(self.app).is_some_and(|e| !e.windows.is_empty());
        l.retain(|e| !e.windows.is_empty());
        self.app = before.min(l.len().saturating_sub(1));
        self.window = match (window, l.get(self.app)) {
            (Some(h), Some(e)) if stays && e.windows.len() > 1 => Some(e.windows.iter().position(|x| *x == h).unwrap_or(self.window.unwrap_or(0).min(e.windows.len() - 1))),
            _ => None,
        };
    }
    /// The window to go to.
    pub fn target(&self, l: &[Entry]) -> Option<isize> {
        let e = l.get(self.app)?;
        e.windows.get(self.window.unwrap_or(0)).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn app(name: &str, windows: &[isize]) -> App {
        App { name: name.into(), windows: windows.to_vec(), ..Default::default() }
    }
    fn names(l: &[Entry]) -> Vec<&str> {
        l.iter().map(|e| e.name.as_str()).collect()
    }

    #[test]
    fn last_used_first() {
        let apps = [app("a", &[1, 2]), app("b", &[3]), app("pinned", &[]), app("c", &[4]), app("d", &[5])];
        let mut o = Order::default();
        for h in [3, 1, 4, 2, 4] {
            o.touch(h);
        }
        let l = o.sort(&apps, &[5, 4, 3, 2, 1]);
        assert_eq!(names(&l), ["c", "a", "b", "d"]);
        assert_eq!(l[1].windows, [2, 1]);
        // Before anything was seen, the way they lie counts.
        assert_eq!(names(&Order::default().sort(&apps, &[5, 1, 3, 4, 2])), ["d", "a", "b", "c"]);
    }

    #[test]
    fn steps() {
        let l = Order::default().sort(&[app("a", &[1, 2, 6]), app("b", &[3]), app("c", &[4, 5])], &[1, 2, 6, 3, 4, 5]);
        let mut p = Pick::first(&l, 1, false);
        assert_eq!((p.app, p.target(&l)), (1, Some(3)));
        assert_eq!(Pick::first(&l, 1, true).app, 2);
        assert_eq!(Pick::first(&l, 99, false).app, 0, "from the desktop back to the last program");
        assert_eq!(Pick::first(&l[..1], 1, false).app, 0);
        assert_eq!(Pick::first(&[], 1, false).target(&[]), None);
        p.next_window(&l, false);
        assert_eq!(p.window, None, "one window is nothing to choose from");
        p.next(&l, false);
        p.next_window(&l, false);
        p.next_window(&l, false);
        assert_eq!(p.target(&l), Some(5));
        p.next(&l, false);
        assert_eq!(p, Pick { app: 0, window: None });
        assert_eq!(Pick::first_window(&l, 1, false), Some(Pick { app: 0, window: Some(1) }));
        assert_eq!(Pick::first_window(&l, 1, true).unwrap().target(&l), Some(6));
        assert!(Pick::first_window(&l, 3, false).is_none() && Pick::first_window(&l, 99, false).is_none());
    }

    #[test]
    fn closing_moves_on() {
        let all = Order::default().sort(&[app("a", &[1]), app("b", &[2, 3]), app("c", &[4])], &[1, 2, 3, 4]);
        let (mut l, mut p) = (all.clone(), Pick { app: 1, window: None });
        p.prune(&mut l, |h| h == 1 || h == 4);
        assert_eq!((names(&l), p.target(&l)), (vec!["a", "c"], Some(4)));
        let (mut l, mut p) = (all.clone(), Pick { app: 2, window: None });
        p.prune(&mut l, |h| h < 4);
        assert_eq!(p.app, 1);
        // One before it closes.
        let (mut l, mut p) = (all.clone(), Pick { app: 1, window: Some(1) });
        p.prune(&mut l, |h| h != 1);
        assert_eq!((p, p.target(&l)), (Pick { app: 0, window: Some(1) }, Some(3)));
        p.prune(&mut l, |h| h != 2);
        assert_eq!((p.window, p.target(&l)), (None, Some(3)));
        p.prune(&mut l, |_| false);
        assert_eq!((l.len(), p.target(&l)), (0, None));
    }
}
