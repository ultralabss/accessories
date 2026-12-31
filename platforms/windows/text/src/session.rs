//! What is open and how it is shown, kept between starts in `text.json`. Text that was not saved lies beside it in `text\`.
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tab {
    /// Empty for a new text that has no file yet.
    pub path: String,
    /// The name of its unsaved text, empty where there is none.
    pub draft: String,
    /// Chosen by the user instead of the one by the name.
    pub lang: String,
    pub view: String,
    pub at: u64,
    pub enc: String,
    pub eol: String,
    /// When the file was read, so that a change from elsewhere is seen even after a restart.
    pub stamp: i64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub recent: Vec<String>,
    pub width: f64,
    pub height: f64,
    pub max: bool,
    pub side: f64,
    pub side_on: bool,
    /// The size of the letters in percent.
    pub zoom: u32,
    /// Lines are broken at the window, by language.
    pub wrap: HashMap<String, bool>,
    /// The way a language was shown the last time.
    pub views: HashMap<String, String>,
}
impl Default for Session {
    fn default() -> Session {
        Session { tabs: vec![], active: 0, recent: vec![], width: 1080., height: 720., max: false, side: 212., side_on: true, zoom: 100, wrap: HashMap::new(), views: HashMap::new() }
    }
}
const RECENT: usize = 30;

/// A whole new file beside the old one, then in its place: a crash leaves one or the other.
fn replace(p: &Path, b: &[u8]) -> io::Result<()> {
    if let Some(d) = p.parent() {
        fs::create_dir_all(d)?;
    }
    let new = p.with_extension("new");
    fs::write(&new, b)?;
    fs::rename(new, p)
}
impl Session {
    pub fn load(p: &Path) -> Session {
        fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    pub fn save(&self, p: &Path) -> io::Result<()> {
        replace(p, &serde_json::to_vec(self)?)
    }
    pub fn opened(&mut self, path: &str) {
        self.recent.retain(|r| !r.eq_ignore_ascii_case(path));
        self.recent.insert(0, path.into());
        self.recent.truncate(RECENT);
    }
}

/// The folder of the unsaved texts.
pub struct Drafts(pub PathBuf);
impl Drafts {
    /// Names come from the page, so they are only letters and digits.
    fn file(&self, id: &str) -> Option<PathBuf> {
        (!id.is_empty() && id.len() <= 40 && id.bytes().all(|c| c.is_ascii_alphanumeric())).then(|| self.0.join(format!("{id}.txt")))
    }
    pub fn read(&self, id: &str) -> Option<String> {
        self.file(id).and_then(|p| fs::read_to_string(p).ok())
    }
    pub fn write(&self, id: &str, text: &str) -> io::Result<()> {
        replace(&self.file(id).ok_or(io::ErrorKind::InvalidInput)?, text.as_bytes())
    }
    pub fn drop(&self, id: &str) {
        if let Some(p) = self.file(id) {
            let _ = fs::remove_file(p);
        }
    }
    /// Texts that belong to no tab.
    pub fn lost(&self, tabs: &[Tab]) -> Vec<String> {
        fs::read_dir(&self.0).into_iter().flatten().flatten().filter_map(|f| f.file_name().to_str()?.strip_suffix(".txt").map(String::from)).filter(|id| self.file(id).is_some() && !tabs.iter().any(|t| t.draft == *id)).collect()
    }
    pub fn tidy(&self, tabs: &[Tab]) {
        self.lost(tabs).iter().for_each(|id| self.drop(id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_between_starts() {
        let d = std::env::temp_dir().join(format!("ultra-text-{}", std::process::id()));
        let p = d.join("text.json");
        assert_eq!(Session::load(&p), Session::default());
        let mut s = Session { tabs: vec![Tab { draft: "a1".into(), ..Tab::default() }], ..Session::default() };
        for n in ["C:\\a.txt", "C:\\b.txt", "c:\\A.txt"] {
            s.opened(n);
        }
        assert_eq!(s.recent, ["c:\\A.txt", "C:\\b.txt"]);
        s.save(&p).unwrap();
        assert_eq!(Session::load(&p), s);
        let f = Drafts(d.join("text"));
        f.write("a1", "žlté").unwrap();
        f.write("b2", "x").unwrap();
        assert!(f.write("../x", "x").is_err());
        assert_eq!(f.lost(&s.tabs), ["b2"]);
        f.tidy(&s.tabs);
        assert_eq!((f.read("a1").as_deref(), f.read("b2")), (Some("žlté"), None));
        f.drop("a1");
        assert_eq!(f.read("a1"), None);
        // A file from another version, or a broken one
        fs::write(&p, "{\"zoom\": 120}").unwrap();
        assert_eq!((Session::load(&p).zoom, Session::load(&p).side_on), (120, true));
        fs::write(&p, "{").unwrap();
        assert_eq!(Session::load(&p), Session::default());
        fs::remove_dir_all(d).unwrap();
    }
}
