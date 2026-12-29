//! What starts with Windows and what loads the PC: the parts that need no Windows. The rest is in win_startup.rs.
//!
//! A program is stopped the way Task Manager does it (`StartupApproved`), so its own entry stays and Windows shows the
//! same state everywhere.


/// Where an entry comes from. The names are arguments of the administrator process.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    /// `Run` of the user, of the machine, and of 32-bit programs of the machine.
    User,
    Machine,
    Machine32,
    /// The Startup folder of the user and of everybody.
    Folder,
    Common,
    /// A scheduled task that waits for the sign-in.
    Task,
    /// A task of a Store app.
    Store,
}
const PLACES: [(Place, &str); 7] =
    [(Place::User, "user"), (Place::Machine, "machine"), (Place::Machine32, "machine32"), (Place::Folder, "folder"), (Place::Common, "common"), (Place::Task, "task"), (Place::Store, "store")];
impl Place {
    pub fn word(self) -> &'static str {
        PLACES.iter().find(|p| p.0 == self).unwrap().1
    }
    pub fn admin(self) -> bool {
        matches!(self, Place::Machine | Place::Machine32 | Place::Common | Place::Task)
    }
}

/// One word for an entry that survives a command line whatever its name is.
pub fn id(place: Place, name: &str) -> String {
    format!("{}:{}", place.word(), name.bytes().map(|b| format!("{b:02x}")).collect::<String>())
}
pub fn parse_id(id: &str) -> Option<(Place, String)> {
    let (word, hex) = id.split_once(':')?;
    let place = PLACES.iter().find(|p| p.1 == word)?.0;
    if hex.is_empty() || hex.len() % 2 != 0 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let bytes = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok()).collect::<Option<_>>()?;
    Some((place, String::from_utf8(bytes).ok()?))
}

/// The program of a command, with or without quotes.
pub fn program(command: &str) -> String {
    let c = command.trim();
    if let Some(rest) = c.strip_prefix('"') {
        return rest.split('"').next().unwrap_or_default().into();
    }
    // ASCII only, so that the positions fit.
    match c.to_ascii_lowercase().find(".exe") {
        Some(i) => c[..i + 4].into(),
        None => c.split(' ').next().unwrap_or_default().into(),
    }
}

/// Odd first byte: turned off. No value: never turned off.
pub fn approved(bytes: Option<&[u8]>) -> bool {
    bytes.and_then(|b| b.first()).is_none_or(|b| b & 1 == 0)
}

/// Left alone: Windows with its drivers, security and what games need. `windows` is the folder of Windows.
pub fn protected(name: &str, exe: &str, windows: &str) -> bool {
    let (name, exe) = (name.to_lowercase(), exe.to_lowercase());
    exe.is_empty()
        || exe.starts_with(&format!("{}\\", windows.to_lowercase()))
        || !exe.contains('\\')
        || ["securityhealth", "riot vanguard", r"\vgtray", "defender", "easyanticheat", "battleye", "faceit", "bitdefender", "eset", "kaspersky", "avast", "avg antivirus", "malwarebytes", "norton", "mcafee", "sophos"].iter().any(|b| name.contains(b) || exe.contains(b))
}

/// The folder whose programs belong to an entry, or `None` when only the program itself does.
fn home(exe: &str) -> Option<String> {
    let dir = exe.rsplit_once('\\')?.0;
    let shared = [r"\program files", r"\program files (x86)", r"\programs", r"\local", r"\roaming", r"\downloads", r"\desktop", r"\system32", r"\windows"];
    (dir.len() > 3 && !shared.iter().any(|s| dir.ends_with(s))).then(|| format!("{dir}\\"))
}
/// Whether a running program is part of the entry. Games that Steam starts are not.
pub fn belongs(process: &str, entry: &str) -> bool {
    let (p, e) = (process.to_lowercase(), entry.to_lowercase());
    p == e || home(&e).is_some_and(|h| p.strip_prefix(&h).is_some_and(|rest| !rest.starts_with("steamapps\\")))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Process {
    pub pid: u32,
    pub name: String,
    pub path: String,
    /// Time on processors in units of 100 ns.
    pub time: u64,
    /// When it started; process numbers are used again.
    pub born: i64,
    pub memory: u64,
}
/// Reads the answer of Windows to a question about all processes. Its fixed part has not changed since Vista (64-bit).
pub fn processes(b: &[u8]) -> Vec<Process> {
    let num = |at: usize, n: usize| b.get(at..at + n).map(|b| b.iter().rev().fold(0u64, |a, x| a << 8 | *x as u64));
    let start = b.as_ptr() as u64;
    let (mut at, mut out) = (0, vec![]);
    let mut one = |at: usize| {
        let (len, name) = (num(at + 56, 2)? as usize, num(at + 64, 8)?);
        // The name lies in the same buffer.
        let name = name.checked_sub(start).and_then(|o| b.get(o as usize..o as usize + len)).unwrap_or_default();
        out.push(Process {
            pid: num(at + 80, 8)? as u32,
            name: String::from_utf16_lossy(&name.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()),
            path: String::new(),
            time: num(at + 40, 8)? + num(at + 48, 8)?,
            born: num(at + 32, 8)? as i64,
            // Private memory, as in Task Manager; Wine knows only the whole.
            memory: num(at + 8, 8).filter(|m| *m != 0).or_else(|| num(at + 144, 8))?,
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

/// Percent of the whole PC for each process of `after`. The idle process has number 0 and does not count.
pub fn loads(before: &[Process], after: Vec<Process>, span: u64) -> Vec<(Process, f32)> {
    after
        .into_iter()
        .filter(|p| p.pid != 0)
        .map(|p| {
            let old = before.iter().find(|o| o.pid == p.pid && o.born == p.born).map_or(0, |o| o.time);
            let part = p.time.saturating_sub(old) as f32 * 100. / span.max(1) as f32;
            (p, part.min(100.))
        })
        .collect()
}

#[derive(serde::Serialize, Debug)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub on: bool,
    /// Windows, drivers, security and anticheat: shown, but without a switch.
    pub locked: bool,
    pub admin: bool,
    pub running: bool,
    /// Percent of the whole PC now.
    pub cpu: f32,
    pub memory_mb: u32,
}
#[derive(serde::Serialize, Debug, PartialEq)]
pub struct Busy {
    pub name: String,
    pub cpu: f32,
    pub memory_mb: u32,
}
#[derive(serde::Serialize, Debug)]
pub struct Startup {
    pub entries: Vec<Entry>,
    /// The programs that load the processor the most, processes of one name together.
    pub busy: Vec<Busy>,
    pub cpu: f32,
}

pub fn busiest(all: &[(Process, f32)]) -> Vec<Busy> {
    let mut sums: Vec<(String, f32, u64)> = vec![];
    for (p, cpu) in all {
        match sums.iter_mut().find(|s| s.0.eq_ignore_ascii_case(&p.name)) {
            Some(s) => (s.1, s.2) = (s.1 + cpu, s.2 + p.memory),
            None => sums.push((p.name.clone(), *cpu, p.memory)),
        }
    }
    sums.retain(|s| s.1 >= 0.5 && !s.0.is_empty());
    sums.sort_by(|a, b| b.1.total_cmp(&a.1));
    sums.truncate(6);
    sums.into_iter().map(|(name, cpu, m)| Busy { name, cpu, memory_mb: (m >> 20) as u32 }).collect()
}

/// `on|off <id>` of the administrator process.
pub fn parse(args: &[String]) -> Option<(bool, &str)> {
    let [word, id] = args else { return None };
    let on = match word.as_str() {
        "on" => true,
        "off" => false,
        _ => return None,
    };
    parse_id(id)?.0.admin().then_some((on, id))
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_survive() {
        for n in ["Discord", "a \"b\" & c", "Žltý kôň"] {
            assert_eq!(parse_id(&id(Place::Common, n)), Some((Place::Common, n.into())));
        }
        for bad in ["", "user", "user:", "user:f", "user:zz", "user:ff", "evil:41", "user:é1"] {
            assert_eq!(parse_id(bad), None, "{bad}");
        }
        let a = |s: &[&str]| s.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(parse(&a(&["off", "machine:41"])).is_some());
        // The user's own entries never need the administrator process.
        for bad in [&["off", "user:41"][..], &["run", "machine:41"], &["off"], &["off", "machine:41", "x"]] {
            assert!(parse(&a(bad)).is_none());
        }
    }

    #[test]
    fn commands() {
        for (c, p) in [
            (r#""C:\Program Files\A B\a.exe" --min"#, r"C:\Program Files\A B\a.exe"),
            (r"C:\Program Files\A B\a.EXE /x", r"C:\Program Files\A B\a.EXE"),
            ("rundll32 x,y", "rundll32"),
            ("", ""),
        ] {
            assert_eq!(program(c), p);
        }
        assert!(approved(None) && approved(Some(&[2, 0])) && approved(Some(&[6])) && !approved(Some(&[3, 0])) && !approved(Some(&[7])));
    }

    #[test]
    fn what_belongs_and_what_is_left_alone() {
        let d = r"C:\Users\Me\AppData\Local\Discord\Update.exe";
        assert!(belongs(r"C:\Users\Me\AppData\Local\Discord\app-1.0\Discord.exe", d));
        assert!(!belongs(r"C:\Users\Me\AppData\Local\DiscordPTB\Discord.exe", d));
        let s = r"C:\Program Files (x86)\Steam\steam.exe";
        assert!(belongs(r"C:\Program Files (x86)\Steam\bin\steamwebhelper.exe", s));
        assert!(!belongs(r"C:\Program Files (x86)\Steam\steamapps\common\Game\g.exe", s));
        assert!(!belongs(r"C:\Program Files\B\b.exe", r"C:\Program Files\a.exe"));
        assert!(!belongs("", d));
        let w = r"C:\Windows";
        assert!(protected("SecurityHealth", r"C:\Windows\system32\SecurityHealthSystray.exe", w));
        assert!(protected("Riot Vanguard", r"C:\Program Files\Riot Vanguard\vgtray.exe", w));
        assert!(protected("x", "rundll32", w) && protected("x", "", w));
        assert!(!protected("Discord", d, w) && !protected("Steam", s, w));
    }

    #[test]
    fn load_of_processes() {
        let p = |pid, name: &str, time, born| Process { pid, name: name.into(), path: String::new(), time, born, memory: 3 << 20 };
        let before = [p(0, "", 0, 0), p(4, "a.exe", 100, 1), p(8, "b.exe", 900, 1)];
        let after = vec![p(0, "", 9999, 0), p(4, "a.exe", 350, 1), p(8, "c.exe", 100, 2), p(12, "A.exe", 50, 3), p(16, "d.exe", 0, 1)];
        let l = loads(&before, after, 1000);
        assert_eq!(l.iter().map(|x| x.1).collect::<Vec<_>>(), [25., 10., 5., 0.]);
        assert_eq!(busiest(&l), [Busy { name: "a.exe".into(), cpu: 30., memory_mb: 6 }, Busy { name: "c.exe".into(), cpu: 10., memory_mb: 3 }]);
        assert!(processes(&[]).is_empty() && processes(&[1; 30]).is_empty());
    }
}
