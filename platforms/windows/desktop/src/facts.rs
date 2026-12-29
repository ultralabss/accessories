//! What sorting needs to know about each icon.
use crate::{
    layout::{Item, Sort},
    view::{text, Id},
};
use std::{collections::HashMap, os::windows::fs::MetadataExt, path::{Path, PathBuf}, time::SystemTime};
use windows::{
    core::*,
    Win32::{
        Storage::{EnhancedStorage::*, FileSystem::*},
        System::{Com::{StructuredStorage::PropVariantToString, *}, SystemServices::*},
        UI::Shell::*,
    },
};

pub fn names(a: &str, b: &str) -> std::cmp::Ordering {
    unsafe { StrCmpLogicalW(&HSTRING::from(a), &HSTRING::from(b)) }.cmp(&0)
}
/// As a Windows file time.
fn stamp(t: SystemTime) -> u64 {
    t.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| (d.as_nanos() / 100) as u64 + 116_444_736_000_000_000)
}

/// When Windows last saw a shortcut started, by lower-case file name. Its record is in ROT13.
fn started() -> HashMap<String, u64> {
    let mut out = HashMap::new();
    for g in ["{CEBFF5CD-ACE2-4F4F-9178-9926F41749EA}", "{F4E57C4B-2036-45F0-A9AB-443BCFE33D9F}"] {
        let key = format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\UserAssist\{g}\Count");
        let Ok(k) = windows_registry::CURRENT_USER.open(key) else { continue };
        for (name, v) in k.values().into_iter().flatten() {
            let Some(t) = v.get(60..68).map(|b| u64::from_le_bytes(b.try_into().unwrap())) else { continue };
            let name = rot13(&name).to_lowercase();
            let e = out.entry(name.rsplit('\\').next().unwrap_or("").to_string()).or_insert(0);
            *e = t.max(*e);
        }
    }
    out
}
fn rot13(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'a'..='z' => ((c as u8 - b'a' + 13) % 26 + b'a') as char,
            'A'..='Z' => ((c as u8 - b'A' + 13) % 26 + b'A') as char,
            _ => c,
        })
        .collect()
}

/// When files were last opened, by lower-case path, from the shortcuts Windows keeps under Recent.
/// Only those with a name from the desktop are looked into.
fn recent(on_desktop: &[String]) -> HashMap<String, u64> {
    let dir = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Windows\Recent");
    let mut out = HashMap::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().to_lowercase();
        let Some(name) = name.strip_suffix(".lnk") else { continue };
        // Named after the file with or without its extension, perhaps with a number: "a (2)".
        let name = name.rsplit_once(" (").filter(|(_, n)| n.trim_end_matches(')').parse::<u32>().is_ok()).map_or(name, |(n, _)| n);
        if !on_desktop.iter().any(|d| d == name || d.rsplit_once('.').is_some_and(|(s, _)| s == name) || name.rsplit_once(" (").is_some_and(|(s, _)| d.starts_with(s))) {
            continue;
        }
        if let (Ok(t), Ok(m)) = (target(&e.path()), e.metadata()) {
            let v = out.entry(t.to_lowercase()).or_insert(0);
            *v = m.last_write_time().max(*v);
        }
    }
    out
}
fn target(p: &Path) -> Result<String> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.cast::<IPersistFile>()?.Load(&HSTRING::from(p.as_os_str()), STGM_READ)?;
        let mut b = [0u16; 1024];
        link.GetPath(&mut b, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)?;
        Ok(String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]))
    }
}

/// When each thing appeared on the desktop. Windows does not keep that, so it is noted here from the first
/// start on. What was there before counts from its creation.
pub struct Added(HashMap<String, u64>);
impl Added {
    fn path() -> PathBuf {
        crate::data_dir().join("desktop-added.txt")
    }
    pub fn load() -> Added {
        let s = std::fs::read_to_string(Self::path()).unwrap_or_default();
        Added(s.lines().filter_map(|l| l.split_once('\t')).filter_map(|(t, id)| Some((id.into(), t.parse().ok()?))).collect())
    }
    /// `watched`: it came just now. Otherwise it came at some time since the last note.
    pub fn note<'a>(&mut self, ids: impl Iterator<Item = &'a str>, watched: bool) {
        let first = self.0.is_empty();
        let last = std::fs::metadata(Self::path()).map_or(0, |m| m.last_write_time());
        let mut new = HashMap::new();
        for id in ids {
            let t = self.0.get(id).copied().unwrap_or_else(|| {
                let created = std::fs::metadata(id).map_or(0, |m| m.creation_time());
                if first { created } else if watched { stamp(SystemTime::now()) } else { created.max(last) }
            });
            new.insert(id.to_string(), t);
        }
        if new != self.0 {
            self.0 = new;
            let s: String = self.0.iter().map(|(id, t)| format!("{t}\t{id}\n")).collect();
            if let Err(e) = std::fs::write(Self::path(), s) {
                crate::log(&format!("desktop-added.txt: {e}"));
            }
        }
    }
}

pub fn collect(items: &[(Id, String)], sort: Sort, added: &Added) -> Vec<Item> {
    let files: Vec<String> = items.iter().map(|(_, p)| p.rsplit('\\').next().unwrap_or("").to_lowercase()).collect();
    let (started, recent) = if sort == Sort::Opened { (started(), recent(&files)) } else { Default::default() };
    items
        .iter()
        .zip(&files)
        .map(|((id, path), file)| unsafe {
            let mut i = Item { id: path.clone(), added: added.0.get(path).copied().unwrap_or(0), ..Default::default() };
            let Ok(item) = SHCreateItemFromIDList::<IShellItem2>(id.0) else { return i };
            i.name = item.GetDisplayName(SIGDN_NORMALDISPLAY).map(text).unwrap_or_default();
            let a = item.GetAttributes(SFGAO_FOLDER | SFGAO_STREAM | SFGAO_FILESYSTEM).unwrap_or_default();
            i.system = !a.contains(SFGAO_FILESYSTEM);
            // An archive is both a folder and a file.
            i.folder = a.contains(SFGAO_FOLDER) && !a.contains(SFGAO_STREAM);
            if i.system {
                return i;
            }
            let offline = match std::fs::metadata(path) {
                Ok(m) => {
                    (i.size, i.modified, i.created) = (m.file_size(), m.last_write_time(), m.creation_time());
                    m.file_attributes() & (FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0 | FILE_ATTRIBUTE_OFFLINE.0) != 0
                }
                Err(_) => false,
            };
            match sort {
                Sort::Kind => i.kind = item.GetString(&PKEY_ItemTypeText).map(text).unwrap_or_default(),
                // Reading them opens the file, which would download one that is only in the cloud.
                Sort::Tags if !offline => {
                    let mut b = [0; 256];
                    if item.GetProperty(&PKEY_Keywords).is_ok_and(|v| PropVariantToString(&v, &mut b).is_ok()) {
                        i.tags = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]);
                    }
                }
                Sort::Opened => i.opened = started.get(file).copied().unwrap_or(0).max(recent.get(&path.to_lowercase()).copied().unwrap_or(0)),
                _ => {}
            }
            i
        })
        .collect()
}
