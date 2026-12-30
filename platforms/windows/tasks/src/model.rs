//! What is shown, without Windows: programs made of processes, their order, and what slows the PC down.
use std::collections::HashMap;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Proc {
    pub pid: u32,
    pub parent: u32,
    /// Name of the file.
    pub file: String,
    pub path: String,
    /// When it started; process numbers are used again.
    pub born: i64,
    /// Time on processors in units of 100 ns.
    pub time: u64,
    /// Everything read and written since it started.
    pub moved: u64,
    pub threads: u32,
    pub handles: u32,
    pub mem: u64,
    /// Percent of the whole PC.
    pub cpu: f32,
    /// Bytes per second.
    pub io: f64,
    pub net: f64,
    pub gpu: f32,
    /// Every thread is held.
    pub asleep: bool,
    /// Windows on the screen.
    pub wins: Vec<isize>,
    pub hung: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Kind {
    App,
    #[default]
    Back,
    Windows,
}

/// All processes of one program.
#[derive(Clone, Debug, Default)]
pub struct Group {
    pub id: u64,
    pub name: String,
    pub file: String,
    pub path: String,
    pub kind: Kind,
    pub procs: Vec<Proc>,
    pub cpu: f32,
    pub mem: u64,
    pub io: f64,
    pub net: f64,
    pub gpu: f32,
    pub hung: bool,
    pub asleep: bool,
}

/// The same number for the same text for as long as the program runs.
pub fn id(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)) | 1 << 63
}

/// Reads the answer of Windows to a question about all processes (64-bit; its fixed part has not
/// changed since Vista).
pub fn parse(b: &[u8]) -> Vec<Proc> {
    let num = |at: usize, n: usize| b.get(at..at + n).map(|b| b.iter().rev().fold(0u64, |a, x| a << 8 | *x as u64));
    let start = b.as_ptr() as u64;
    let (mut at, mut out) = (0usize, vec![]);
    let mut one = |at: usize| {
        let threads = num(at + 4, 4)?;
        let (len, name) = (num(at + 56, 2)? as usize, num(at + 64, 8)?);
        // The name lies in the same buffer.
        let name = name.checked_sub(start).and_then(|o| b.get(o as usize..(o as usize).checked_add(len)?)).unwrap_or_default();
        // Waiting (5) because it was suspended (5).
        let held = |n: u64| num(at + 256 + n as usize * 80 + 68, 4) == Some(5) && num(at + 256 + n as usize * 80 + 72, 4) == Some(5);
        out.push(Proc {
            pid: num(at + 80, 8)? as u32,
            parent: num(at + 88, 8)? as u32,
            file: String::from_utf16_lossy(&name.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
            born: num(at + 32, 8)? as i64,
            time: num(at + 40, 8)?.wrapping_add(num(at + 48, 8)?),
            moved: num(at + 232, 8)?.wrapping_add(num(at + 240, 8)?),
            handles: num(at + 96, 4)? as u32,
            // Private memory, as in Task Manager; Wine knows only the whole.
            mem: num(at + 8, 8).filter(|m| *m != 0).or_else(|| num(at + 144, 8))?,
            asleep: threads > 0 && (0..threads).all(held),
            threads: threads as u32,
            ..Default::default()
        });
        num(at, 4)
    };
    while let Some(next) = one(at) {
        if next == 0 {
            break;
        }
        at += next as usize;
    }
    out
}

/// Fills in what is measured between two looks, `span` in 100 ns of one processor, `cores` of them.
pub fn measure(old: &[Proc], new: &mut Vec<Proc>, span: u64, cores: u32) {
    let before: HashMap<(u32, i64), (u64, u64)> = old.iter().map(|p| ((p.pid, p.born), (p.time, p.moved))).collect();
    // The idle process is what is left over.
    new.retain(|p| p.pid != 0);
    let span = span.max(1);
    for p in new.iter_mut() {
        // Without an earlier look nothing is known yet.
        let Some((time, moved)) = before.get(&(p.pid, p.born)) else { continue };
        p.cpu = (p.time.saturating_sub(*time) as f32 * 100.0 / (span as f32 * cores.max(1) as f32)).min(100.0);
        p.io = p.moved.saturating_sub(*moved) as f64 * 1e7 / span as f64;
    }
}

/// Puts processes of one program together. `name` gives the name for people.
pub fn group(procs: Vec<Proc>, windows: &str, name: impl Fn(&Proc) -> Option<String>) -> Vec<Group> {
    let windows = format!("{}\\", windows.trim_end_matches('\\').to_lowercase());
    let mut at: HashMap<u64, usize> = HashMap::new();
    let mut out: Vec<Group> = vec![];
    for p in procs {
        let key = id(&if p.path.is_empty() { p.file.to_lowercase() } else { p.path.to_lowercase() });
        let n = *at.entry(key).or_insert_with(|| {
            let kind = if p.path.is_empty() || p.path.to_lowercase().starts_with(&windows) { Kind::Windows } else { Kind::Back };
            let stem = p.file.strip_suffix(".exe").or(p.file.strip_suffix(".EXE")).unwrap_or(&p.file);
            out.push(Group { id: key, name: name(&p).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| stem.into()), file: p.file.clone(), path: p.path.clone(), kind, asleep: true, ..Default::default() });
            out.len() - 1
        });
        let g = &mut out[n];
        if !p.wins.is_empty() {
            g.kind = Kind::App;
        }
        g.cpu += p.cpu;
        g.mem += p.mem;
        g.io += p.io;
        g.net += p.net;
        // Programs share the parts of a graphics card, so a sum can be past the whole.
        g.gpu = (g.gpu + p.gpu).min(100.0);
        g.hung |= p.hung;
        g.asleep &= p.asleep;
        g.procs.push(p);
    }
    for g in &mut out {
        g.procs.sort_by_key(|p| (p.wins.is_empty(), std::cmp::Reverse(p.mem), p.pid));
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Col {
    Name,
    Cpu,
    Mem,
    Io,
    Net,
    Gpu,
}

/// Whether a program or one of its processes is meant by `q`, in lower case.
pub fn meant(g: &Group, q: &str) -> bool {
    q.is_empty() || g.name.to_lowercase().contains(q) || g.file.to_lowercase().contains(q) || g.procs.iter().any(|p| p.pid.to_string() == q)
}

/// The order of the programs. Small differences do not count, or rows would jump all the time.
pub fn order(all: &[Group], col: Col, down: bool, pass: impl Fn(&Group) -> bool) -> Vec<u64> {
    let step = |g: &Group| match col {
        Col::Name => 0,
        Col::Cpu => (g.cpu * 2.0).round() as i64,
        Col::Mem => (g.mem >> 23) as i64,
        Col::Io => (g.io / 65536.0).round() as i64,
        Col::Net => (g.net / 8192.0).round() as i64,
        Col::Gpu => (g.gpu * 2.0).round() as i64,
    };
    let mut v: Vec<(i64, i64, String, u64)> = all.iter().filter(|g| pass(g)).map(|g| (step(g), (g.mem >> 25) as i64, g.name.to_lowercase(), g.id)).collect();
    v.sort_by(|a, b| {
        let by = if col == Col::Name { a.2.cmp(&b.2) } else { b.0.cmp(&a.0) };
        let by = if down { by } else { by.reverse() };
        by.then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2)).then(a.3.cmp(&b.3))
    });
    v.into_iter().map(|x| x.3).collect()
}

/// What may slow the PC down now.
#[derive(Clone, Debug, PartialEq)]
pub enum Slow {
    /// A program does not answer.
    Hung(u64),
    /// Loads the processor for a longer time: percent.
    Busy(u64, f32),
    Graphics(u64, f32),
    /// Memory is nearly full: percent, and who has the most of it.
    Memory(f32, Option<u64>),
    /// Little room on the system drive: free bytes.
    Room(u64),
    Hot(f32),
    /// So many programs start with Windows.
    Start(usize),
}
/// `usual` is the load of each program over the last seconds.
pub struct Now<'a> {
    pub groups: &'a [Group],
    pub usual: &'a HashMap<u64, (f32, f32)>,
    pub ram: f32,
    pub disk: f32,
    pub free: u64,
    pub hot: Option<f32>,
    pub start: usize,
}
pub fn slow(n: Now) -> Vec<Slow> {
    let mut v: Vec<Slow> = n.groups.iter().filter(|g| g.hung).map(|g| Slow::Hung(g.id)).collect();
    let load = |f: fn(&(f32, f32)) -> f32, least: f32| {
        let mut b: Vec<(u64, f32)> = n.groups.iter().filter_map(|g| Some((g.id, f(n.usual.get(&g.id)?)))).filter(|b| b.1 >= least).collect();
        b.sort_by(|a, b| b.1.total_cmp(&a.1));
        b.truncate(3);
        b
    };
    v.extend(load(|u| u.0, 15.0).into_iter().map(|(g, x)| Slow::Busy(g, x)));
    v.extend(load(|u| u.1, 50.0).into_iter().map(|(g, x)| Slow::Graphics(g, x)));
    if n.ram >= 0.85 {
        v.push(Slow::Memory(n.ram * 100.0, n.groups.iter().filter(|g| g.kind != Kind::Windows).max_by_key(|g| g.mem).map(|g| g.id)));
    }
    if n.disk >= 0.92 {
        v.push(Slow::Room(n.free));
    }
    v.extend(n.hot.filter(|t| *t >= 90.0).map(Slow::Hot));
    if n.start >= 12 {
        v.push(Slow::Start(n.start));
    }
    v
}

/// One decimal place under ten, with the sign of the language.
pub fn number(v: f64, sk: bool) -> String {
    let s = if v.abs() < 9.95 { format!("{v:.1}") } else { format!("{v:.0}") };
    let s = s.strip_suffix(".0").map(Into::into).unwrap_or(s);
    if sk { s.replace('.', ",") } else { s }
}
pub fn bytes(b: f64, sk: bool) -> String {
    let (mut v, mut n) = (b, 0);
    while v >= 999.5 && n < 4 {
        (v, n) = (v / 1024.0, n + 1);
    }
    format!("{} {}", number(if n < 2 { v.round() } else { v }, sk), ["B", "KB", "MB", "GB", "TB"][n])
}
pub fn span(secs: u64, sk: bool) -> String {
    let (d, h, m) = (secs / 86400, secs / 3600 % 24, secs / 60 % 60);
    if d > 0 { format!("{d} {} {h} h", if sk { "d" } else { "d" }) } else if h > 0 { format!("{h} h {m} min") } else { format!("{m} min") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: u32, path: &str, mem: u64) -> Proc {
        Proc { pid, path: path.into(), file: path.rsplit('\\').next().unwrap().into(), mem, ..Default::default() }
    }

    #[test]
    fn only_the_same_process_is_measured() {
        let mut a = p(4, r"C:\a.exe", 0);
        (a.time, a.moved, a.born) = (1000, 500, 7);
        let mut new = vec![Proc { time: 6_001_000, moved: 1500, ..a.clone() }, Proc { born: 8, time: 9_000_000, ..a.clone() }, Proc::default()];
        measure(&[a], &mut new, 10_000_000, 4);
        assert_eq!(new.len(), 2);
        assert_eq!((new[0].cpu, new[0].io), (15.0, 1000.0));
        // The number was given to another process.
        assert_eq!((new[1].cpu, new[1].io), (0.0, 0.0));
    }

    #[test]
    fn programs_are_put_together() {
        let mut w = p(3, r"C:\P\Opera.exe", 10);
        (w.wins, w.cpu) = (vec![1], 2.0);
        let g = group(vec![p(1, r"C:\Windows\System32\svchost.exe", 5), p(2, r"C:\p\opera.exe", 30), w, p(4, "", 1), p(9, r"C:\Windowsill\x.exe", 1)], r"C:\Windows", |p| (p.pid == 2).then(|| "Opera".into()));
        assert_eq!(g.iter().map(|g| (g.name.as_str(), g.kind, g.procs.len())).collect::<Vec<_>>(), [("svchost", Kind::Windows, 1), ("Opera", Kind::App, 2), ("", Kind::Windows, 1), ("x", Kind::Back, 1)]);
        assert_eq!((g[1].mem, g[1].cpu, g[1].procs[0].pid), (40, 2.0, 3));
        assert!(meant(&g[1], "oper") && meant(&g[1], "3") && !meant(&g[1], "4"));
    }

    #[test]
    fn rows_hold_still_over_small_changes() {
        let g = |id, cpu, name: &str| Group { id, cpu, name: name.into(), ..Default::default() };
        let one = order(&[g(1, 4.01, "b"), g(2, 4.1, "a"), g(3, 9.0, "c")], Col::Cpu, true, |_| true);
        let two = order(&[g(1, 4.12, "b"), g(2, 3.9, "a"), g(3, 9.0, "c")], Col::Cpu, true, |_| true);
        assert_eq!(one, [3, 2, 1]);
        assert_eq!(one, two);
        assert_eq!(order(&[g(1, 4.0, "b"), g(2, 0.0, "a")], Col::Name, true, |g| g.id != 9), [2, 1]);
    }

    #[test]
    fn reasons_to_be_slow() {
        let g = [Group { id: 1, hung: true, mem: 9, ..Default::default() }, Group { id: 2, mem: 5, ..Default::default() }];
        let usual = HashMap::from([(1, (3.0, 0.0)), (2, (40.0, 70.0))]);
        let now = |ram, disk, start| slow(Now { groups: &g, usual: &usual, ram, disk, free: 7, hot: Some(60.0), start });
        assert_eq!(now(0.5, 0.5, 3), [Slow::Hung(1), Slow::Busy(2, 40.0), Slow::Graphics(2, 70.0)]);
        assert_eq!(now(0.9, 0.95, 20)[3..], [Slow::Memory(90.0, Some(1)), Slow::Room(7), Slow::Start(20)]);
    }

    #[test]
    fn numbers_for_people() {
        assert_eq!((number(3.04, true), number(3.26, true), number(12.4, true)), ("3".into(), "3,3".into(), "12".into()));
        assert_eq!((bytes(0.0, true), bytes(1536.0, true), bytes(1.25 * (1u64 << 30) as f64, true)), ("0 B".into(), "2 KB".into(), "1,2 GB".into()));
        assert_eq!((span(90_000, true), span(3700, true), span(59, true)), ("1 d 1 h".into(), "1 h 1 min".into(), "0 min".into()));
    }

    #[test]
    fn broken_answers_do_no_harm() {
        assert!(parse(&[]).is_empty() && parse(&[1; 90]).is_empty());
    }
}
