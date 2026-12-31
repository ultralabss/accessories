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

/// The maker by which entries are shown together, or `None` for makers whose programs have nothing in common.
/// Squirrel installers call themselves GitHub whatever they install.
pub fn maker(company: &str) -> Option<String> {
    let word = company.split([' ', ',']).next().unwrap_or_default();
    let word = if word.eq_ignore_ascii_case("asustek") { "ASUS" } else { word };
    (!word.is_empty() && !["microsoft", "github", "overwolf", "google", "the"].contains(&word.to_lowercase().as_str())).then(|| word.into())
}

/// What a person can read: the program's own description, or the name of the entry when that says nothing.
pub fn title(label: &str, description: Option<String>, exe: &str) -> String {
    let file = exe.rsplit('\\').next().unwrap_or_default().to_lowercase();
    match description {
        Some(d) if !["update.exe", "updater.exe"].contains(&file.as_str()) && (d.contains(' ') || !d.contains('.')) => d,
        _ => label.trim().into(),
    }
}

/// A start-up task declared by a Store app.
#[derive(Debug, PartialEq)]
pub struct Declared {
    pub task: String,
    pub name: String,
    pub exe: String,
}
/// Reads them from an AppxManifest.xml.
pub fn declared(manifest: &str) -> Vec<Declared> {
    let attr = |tag: &str, name: &str| {
        let from = tag.find(&format!(" {name}=\""))? + name.len() + 3;
        Some(tag[from..].split('"').next()?.replace("&amp;", "&"))
    };
    let (mut exe, mut out) = (String::new(), vec![]);
    for tag in manifest.split('<').filter_map(|t| t.split('>').next()) {
        // One space between attributes, whatever the file has.
        let tag = tag.split_whitespace().collect::<Vec<_>>().join(" ");
        let kind = tag.split(' ').next().unwrap_or_default().rsplit(':').next().unwrap_or_default().trim_end_matches('/').to_string();
        match kind.as_str() {
            "Extension" => exe = attr(&tag, "Executable").unwrap_or_default().replace('/', "\\"),
            "StartupTask" => {
                if let Some(task) = attr(&tag, "TaskId") {
                    out.push(Declared { task, name: attr(&tag, "DisplayName").unwrap_or_default(), exe: exe.clone() });
                }
            }
            _ => {}
        }
    }
    out
}

/// The folder whose programs belong to an entry, or `None` when only the program itself does.
fn home(exe: &str) -> Option<String> {
    let dir = exe.rsplit_once('\\')?.0;
    let shared = [r"\program files", r"\program files (x86)", r"\programs", r"\local", r"\roaming", r"\downloads", r"\desktop", r"\system32", r"\windows"];
    (dir.len() > 3 && !shared.iter().any(|s| dir.ends_with(s))).then(|| format!("{dir}\\"))
}
/// How closely a running program fits an entry, 0 when it is no part of it. Games that Steam starts are not.
pub fn fit(process: &str, entry: &str) -> usize {
    let (p, e) = (process.to_lowercase(), entry.to_lowercase());
    if p == e && !p.is_empty() {
        return usize::MAX;
    }
    home(&e).filter(|h| p.strip_prefix(h).is_some_and(|rest| !rest.starts_with("steamapps\\"))).map_or(0, |h| h.len())
}
/// The entry for each program: the closest one, so that nothing counts twice within a folder.
pub fn owner(process: &str, entries: &[&str]) -> Option<usize> {
    let best = entries.iter().map(|e| fit(process, e)).enumerate().rev().max_by_key(|x| x.1)?;
    (best.1 > 0).then_some(best.0)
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
    /// As Windows and the disk know it, so that the page can say more about programs it knows.
    pub key: String,
    pub file: String,
    /// Entries of one maker or Store app.
    pub group: Option<String>,
    /// The program does not exist any more.
    pub missing: bool,
    /// A task that also runs at other times, usually for updates. Turning it off would stop those too.
    pub also: bool,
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
    pub memory_mb: u32,
    pub memory_free_mb: u32,
}

pub fn busiest(all: &[(Process, f32)]) -> Vec<Busy> {
    let mut sums: Vec<(String, f32, u64)> = vec![];
    for (p, cpu) in all {
        match sums.iter_mut().find(|s| s.0.eq_ignore_ascii_case(&p.name)) {
            Some(s) => (s.1, s.2) = (s.1 + cpu, s.2 + p.memory),
            None => sums.push((p.name.clone(), *cpu, p.memory)),
        }
    }
    sums.retain(|s| s.1 >= 0.1 && !s.0.is_empty());
    sums.sort_by(|a, b| b.1.total_cmp(&a.1));
    // More than the page shows, because it averages several answers.
    sums.truncate(20);
    sums.into_iter().map(|(name, cpu, m)| Busy { name, cpu, memory_mb: (m >> 20) as u32 }).collect()
}

/// `on|off <id>,<id>…` of the administrator process.
pub fn parse(args: &[String]) -> Option<(bool, Vec<&str>)> {
    let [word, ids] = args else { return None };
    let on = match word.as_str() {
        "on" => true,
        "off" => false,
        _ => return None,
    };
    let ids: Vec<&str> = ids.split(',').collect();
    ids.iter().all(|i| parse_id(i).is_some_and(|p| p.0.admin())).then_some((on, ids))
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
        assert_eq!(parse(&a(&["off", "machine:41,task:42"])).unwrap().1.len(), 2);
        // The user's own entries never need the administrator process.
        for bad in [&["off", "user:41"][..], &["run", "machine:41"], &["off"], &["off", "machine:41", "x"], &["off", "machine:41,user:41"], &["off", "machine:41,"]] {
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
    fn closest_owner() {
        let e = [r"C:\P\Opera\opera.exe", r"C:\P\Opera\assistant\a.exe", r"C:\W\iCloud\Drive.exe", r"C:\W\iCloud\Photos.exe"];
        let at = |p: &str| owner(p, &e);
        assert_eq!((at(r"C:\P\Opera\1\opera.exe"), at(r"C:\P\Opera\assistant\b.exe"), at(r"C:\W\iCloud\photos.exe"), at(r"C:\X\x.exe"), at("")), (Some(0), Some(1), Some(3), None, None));
    }

    #[test]
    fn what_belongs_and_what_is_left_alone() {
        let d = r"C:\Users\Me\AppData\Local\Discord\Update.exe";
        assert!(0 < fit(r"C:\Users\Me\AppData\Local\Discord\app-1.0\Discord.exe", d));
        assert!(fit(r"C:\Users\Me\AppData\Local\DiscordPTB\Discord.exe", d) == 0);
        let s = r"C:\Program Files (x86)\Steam\steam.exe";
        assert!(0 < fit(r"C:\Program Files (x86)\Steam\bin\steamwebhelper.exe", s));
        assert!(fit(r"C:\Program Files (x86)\Steam\steamapps\common\Game\g.exe", s) == 0);
        assert!(fit(r"C:\Program Files\B\b.exe", r"C:\Program Files\a.exe") == 0);
        assert!(fit("", d) == 0);
        let w = r"C:\Windows";
        assert!(protected("SecurityHealth", r"C:\Windows\system32\SecurityHealthSystray.exe", w));
        assert!(protected("Riot Vanguard", r"C:\Program Files\Riot Vanguard\vgtray.exe", w));
        assert!(protected("x", "rundll32", w) && protected("x", "", w));
        assert!(!protected("Discord", d, w) && !protected("Steam", s, w));
    }

    #[test]
    fn names_and_makers() {
        let d = |s: &str| Some(s.to_string());
        assert_eq!(title("Discord", d("Update"), r"C:\a\Update.exe"), "Discord");
        assert_eq!(title("PowerToys", d("PowerToys.Runner"), r"C:\a\PowerToys.exe"), "PowerToys");
        assert_eq!(title("RiotClient", d("Riot Client"), r"C:\a\R.exe"), "Riot Client");
        assert_eq!(title("NVIDIA Broadcast ", None, ""), "NVIDIA Broadcast");
        assert_eq!(maker("ASUSTeK COMPUTER INC."), maker("ASUS"));
        assert_eq!(maker("Razer, Inc."), d("Razer"));
        assert!(maker("Microsoft Corporation").is_none() && maker("GitHub").is_none() && maker("").is_none());
    }

    #[test]
    fn manifest_of_a_store_app() {
        let m = r#"<Package><Applications><Application Id="A" Executable="main.exe"><Extensions>
            <desktop:Extension Category="windows.startupTask"
                Executable="iCloud/iCloudDrive.exe" EntryPoint="x"><desktop:StartupTask TaskId="Drive"
                Enabled="false" DisplayName="ms-resource:Name" /></desktop:Extension>
            <uap5:Extension Category="windows.startupTask"><uap5:StartupTask TaskId="B" DisplayName="Q &amp; A"/></uap5:Extension>
            </Extensions></Application></Applications></Package>"#;
        let t = |task: &str, name: &str, exe: &str| Declared { task: task.into(), name: name.into(), exe: exe.into() };
        assert_eq!(declared(m), [t("Drive", "ms-resource:Name", r"iCloud\iCloudDrive.exe"), t("B", "Q & A", "")]);
        assert!(declared("<Package").is_empty() && declared("").is_empty());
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
