//! Installed programs, how often they are used, and what was opened lately.
use crate::find::fold;
use std::{collections::HashMap, path::PathBuf};
use windows::{
    core::*,
    Win32::{
        System::Com::*,
        UI::Shell::*,
    },
};

#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub name: String,
    pub folded: String,
    /// Name of its file, for those who know it better.
    pub exe: String,
    /// Its id under `shell:AppsFolder`, or the path of a shortcut.
    pub id: String,
}
impl Program {
    fn new(name: String, id: String) -> Program {
        let file = id.rsplit('\\').next().unwrap_or("").to_lowercase();
        let exe = [".exe", ".msc"].iter().find_map(|e| file.strip_suffix(e)).unwrap_or("").to_string();
        Program { folded: fold(&name), name, exe, id }
    }
    pub fn open(&self) -> String {
        if self.id.to_lowercase().ends_with(".lnk") { self.id.clone() } else { format!("shell:AppsFolder\\{}", self.id) }
    }
    /// Entries that Start also only shows inside a program's folder.
    pub fn minor(&self) -> bool {
        let id = self.id.to_lowercase();
        ["uninstall", "odinstal", "readme", "release notes", "documentation", "website"].iter().any(|w| self.folded.contains(w))
            || [".txt", ".url", ".html", ".htm", ".chm", ".pdf"].iter().any(|e| id.ends_with(e))
            || id.starts_with("http")
    }
}

fn text(p: PWSTR) -> String {
    let s = unsafe { p.to_string() }.unwrap_or_default();
    unsafe { CoTaskMemFree(Some(p.0 as _)) };
    s
}

/// Everything in Start's list, programs from the Store included.
fn from_shell() -> Result<Vec<Program>> {
    unsafe {
        let f: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None)?;
        let all: IEnumShellItems = f.BindToHandler(None, &BHID_EnumItems)?;
        let mut out = vec![];
        loop {
            let mut one = [None];
            if all.Next(&mut one, None).is_err() {
                break;
            }
            let Some(i) = one[0].take() else { break };
            if let (Ok(n), Ok(id)) = (i.GetDisplayName(SIGDN_NORMALDISPLAY), i.GetDisplayName(SIGDN_PARENTRELATIVEPARSING)) {
                out.push(Program::new(text(n), text(id)));
            }
        }
        Ok(out)
    }
}

/// The shortcuts of Start, should the shell not answer.
fn from_shortcuts() -> Vec<Program> {
    let mut out = vec![];
    let mut todo: Vec<PathBuf> = ["APPDATA", "ProgramData"].iter().filter_map(std::env::var_os).map(|d| PathBuf::from(d).join(r"Microsoft\Windows\Start Menu\Programs")).collect();
    while let Some(d) = todo.pop() {
        for p in std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()) {
            if p.is_dir() {
                todo.push(p);
            } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
                out.push(Program::new(p.file_stem().unwrap_or_default().to_string_lossy().into(), p.to_string_lossy().into()));
            }
        }
    }
    out
}

pub fn list() -> Vec<Program> {
    let mut l = from_shell().unwrap_or_else(|e| {
        crate::log(&format!("programs: {e}"));
        vec![]
    });
    if l.is_empty() {
        l = from_shortcuts();
    }
    l.retain(|p| !p.name.is_empty() && !p.id.is_empty());
    l.sort_by(|a, b| a.folded.cmp(&b.folded).then(a.id.cmp(&b.id)));
    l.dedup_by(|a, b| a.id == b.id);
    l
}

/// How often Windows has seen programs started, by lower-case id. Its record is in ROT13.
pub fn windows_counts() -> HashMap<String, u32> {
    let mut out = HashMap::new();
    for g in ["{CEBFF5CD-ACE2-4F4F-9178-9926F41749EA}", "{F4E57C4B-2036-45F0-A9AB-443BCFE33D9F}"] {
        let key = format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\UserAssist\{g}\Count");
        let Ok(k) = windows_registry::CURRENT_USER.open(key) else { continue };
        for (name, v) in k.values().into_iter().flatten() {
            if let Some(n) = v.get(4..8).map(|b| u32::from_le_bytes(b.try_into().unwrap())).filter(|n| (1..100_000).contains(n)) {
                let mut id = rot13(&name).to_lowercase();
                // A shortcut in Start counts for the program of that name.
                if id.ends_with(".lnk") {
                    id = id.rsplit('\\').next().unwrap_or("").trim_end_matches(".lnk").into();
                }
                *out.entry(id).or_insert(0) += n;
            }
        }
    }
    out
}
fn rot13(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'a'..='m' | 'A'..='M' => (c as u8 + 13) as char,
            'n'..='z' | 'N'..='Z' => (c as u8 - 13) as char,
            _ => c,
        })
        .collect()
}

/// Files opened lately, newest first. Empty when Windows is told not to remember them.
pub fn recent(n: usize) -> Vec<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Windows\Recent");
    let mut l: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).filter(|e| e.1.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"))).collect();
    l.sort_by_key(|e| std::cmp::Reverse(e.0));
    let target = |p: &PathBuf| -> Result<PathBuf> {
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.cast::<IPersistFile>()?.Load(&HSTRING::from(p.as_os_str()), STGM_READ)?;
            let mut b = [0u16; 1024];
            link.GetPath(&mut b, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)?;
            Ok(PathBuf::from(String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)])))
        }
    };
    let mut out: Vec<PathBuf> = vec![];
    for (_, p) in l.iter().take(40) {
        // Only on lettered disks; a sleeping network place would hold up the rest.
        if let Ok(t) = target(p) {
            if t.to_string_lossy().get(1..3) == Some(":\\") && !out.contains(&t) && t.is_file() {
                out.push(t);
            }
        }
        if out.len() == n {
            break;
        }
    }
    out
}

/// What was opened from here: `id`, tab, count, tab, day. Only these are kept, never what was typed.
#[derive(Default)]
pub struct Usage(HashMap<String, (u32, u16)>);
impl Usage {
    fn path() -> PathBuf {
        crate::data_dir().join("search.txt")
    }
    pub fn load() -> Usage {
        Self::parse(&std::fs::read_to_string(Self::path()).unwrap_or_default())
    }
    fn parse(s: &str) -> Usage {
        Usage(s.lines().filter_map(|l| { let mut p = l.split('\t'); Some((p.next()?.to_string(), (p.next()?.parse().ok()?, p.next()?.parse().ok()?))) }).collect())
    }
    pub fn count(&mut self, id: &str) {
        let e = self.0.entry(id.replace(['\t', '\n'], " ")).or_insert((0, 0));
        *e = (e.0.saturating_add(1), crate::files::today());
        // Files come and go; the oldest are forgotten.
        if self.0.len() > 400 {
            if let Some(k) = self.0.iter().min_by_key(|e| e.1 .1).map(|e| e.0.clone()) {
                self.0.remove(&k);
            }
        }
        let s: String = self.0.iter().map(|(k, v)| format!("{k}\t{}\t{}\n", v.0, v.1)).collect();
        if let Err(e) = std::fs::write(Self::path(), s) {
            crate::log(&format!("search.txt: {e}"));
        }
    }
    /// Points on top of the match, less than what separates two kinds of match for a single use.
    pub fn boost(&self, id: &str) -> i32 {
        let Some((n, d)) = self.0.get(id) else { return 0 };
        let new = match crate::files::today().saturating_sub(*d) {
            0..=7 => 40,
            8..=31 => 20,
            _ => 0,
        };
        ((*n).min(20) * 6) as i32 + new
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_know_their_file() {
        let p = Program::new("Editor databázy Registry".into(), "{F38BF404-1D43-42F2-9305-67DE0B28FC23}\\regedit.exe".into());
        assert_eq!((p.exe.as_str(), p.folded.as_str()), ("regedit", "editor databazy registry"));
        assert!(p.open().starts_with("shell:AppsFolder\\{"));
        assert_eq!(Program::new("Spotify".into(), "Spotify.exe_x!App".into()).exe, "");
        assert!(Program::new("Uninstall Tool X".into(), "x".into()).minor());
        assert_eq!(rot13("Zvpebfbsg.JvaqbjfPnyphyngbe"), "Microsoft.WindowsCalculator");
    }

    #[test]
    fn usage_adds_up() {
        let mut u = Usage::parse("a\t3\t1\nbroken\nb\tx\t1\n");
        assert_eq!((u.boost("a"), u.boost("b")), (18, 0));
        u.0.get_mut("a").unwrap().1 = crate::files::today();
        assert_eq!(u.boost("a"), 58);
    }
}
