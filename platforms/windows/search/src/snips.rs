//! Text shortcuts: a short name typed in the box stands for a text that is pasted into the window
//! that was in front. Nothing listens to the keyboard elsewhere. They lie in one file, encrypted
//! like the clipboard's history (`vault.rs`), but apart from it, so that clearing that one does
//! not touch them.
use super::t as t_;
use super::*;
use crate::vault::{self, Key};
use std::io::{Error, ErrorKind};

/// Letters of one text, and of its name.
pub const LONG: usize = 5000;
const NAME: usize = 60;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Snip {
    pub id: u64,
    pub name: String,
    pub text: String,
}
/// What is being made or changed. Without `id` it is new.
#[derive(Default)]
pub struct Draft {
    id: Option<u64>,
    name: String,
    text: String,
    failed: bool,
}
pub struct Snips {
    /// By name.
    pub list: Vec<Snip>,
    dir: PathBuf,
    key: Option<Key>,
}
pub fn dir() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join(r"Ultra Accessories\shortcuts")
}
fn pack(l: &[Snip]) -> Vec<u8> {
    let mut b = vec![1];
    for s in l {
        b.extend(s.id.to_le_bytes());
        for p in [&s.name, &s.text] {
            b.extend((p.len() as u32).to_le_bytes());
            b.extend(p.as_bytes());
        }
    }
    b
}
fn unpack(b: &[u8]) -> Option<Vec<Snip>> {
    let (1, mut b) = b.split_first().map(|(v, r)| (*v, r))? else { return None };
    let mut l = vec![];
    while !b.is_empty() {
        let mut take = |n: usize| {
            let (a, rest) = b.split_at_checked(n)?;
            b = rest;
            Some(a)
        };
        let id = u64::from_le_bytes(take(8)?.try_into().ok()?);
        let mut word = || {
            let n = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
            String::from_utf8(take(n)?.into()).ok()
        };
        l.push(Snip { id, name: word()?, text: word()? });
    }
    Some(l)
}
impl Snips {
    pub fn open(dir: PathBuf) -> Snips {
        let mut s = Snips { list: vec![], dir, key: None };
        // Nothing is made on the disk before the first one is saved.
        if s.dir.join("list").exists() {
            if let Err(e) = s.load() {
                log(&format!("text shortcuts: {e}"));
            }
        }
        s
    }
    fn load(&mut self) -> std::io::Result<()> {
        let file = self.dir.join("list");
        std::fs::create_dir_all(&self.dir)?;
        let read = |dir: &Path| {
            let key = vault::unlocked(dir)?;
            let l = match std::fs::read(&file) {
                Ok(b) => key.unlock(&b).ok().and_then(|b| unpack(&b)).ok_or(Error::from(ErrorKind::InvalidData))?,
                Err(e) if e.kind() == ErrorKind::NotFound => vec![],
                Err(e) => return Err(e),
            };
            Ok((key, l))
        };
        let (key, list) = match read(&self.dir) {
            Err(e) if e.kind() == ErrorKind::InvalidData => {
                // As after a password reset by somebody else. Set aside, never deleted.
                log("text shortcuts: the old ones cannot be unlocked, they are set aside");
                std::fs::rename(&self.dir, self.dir.with_extension(format!("unreadable-{}", clips::now())))?;
                std::fs::create_dir_all(&self.dir)?;
                read(&self.dir)?
            }
            r => r?,
        };
        (self.key, self.list) = (Some(key), list);
        Ok(())
    }
    /// Keeps the change only if the disk took it.
    fn change(&mut self, f: impl FnOnce(&mut Vec<Snip>)) -> std::io::Result<()> {
        // The folder may have been deleted meanwhile, and with it the key.
        if self.key.is_none() || !self.dir.join("key").exists() {
            self.load()?;
        }
        let mut l = self.list.clone();
        f(&mut l);
        l.sort_by_cached_key(|s| find::fold(&s.name));
        let b = self.key.as_ref().unwrap().lock(&pack(&l))?;
        let tmp = self.dir.join("list.new");
        std::fs::write(&tmp, b)?;
        std::fs::rename(&tmp, self.dir.join("list"))?;
        self.list = l;
        Ok(())
    }
    /// Another one of the same name gives way.
    pub fn save(&mut self, id: Option<u64>, name: &str, text: &str) -> std::io::Result<()> {
        let (name, text) = (name.trim().to_string(), text.to_string());
        let same = find::fold(&name);
        self.change(|l| {
            let id = id.unwrap_or_else(|| clips::now().max(l.iter().map(|s| s.id + 1).max().unwrap_or(0)));
            l.retain(|s| s.id != id && find::fold(&s.name) != same);
            l.push(Snip { id, name, text });
        })
    }
    pub fn remove(&mut self, id: u64) -> std::io::Result<()> {
        self.change(|l| l.retain(|s| s.id != id))
    }
    pub fn get(&self, id: u64) -> Option<&Snip> {
        self.list.iter().find(|s| s.id == id)
    }
    fn taken(&self, id: Option<u64>, name: &str) -> bool {
        let n = find::fold(name.trim());
        self.list.iter().any(|s| Some(s.id) != id && find::fold(&s.name) == n)
    }
}
/// Puts the present date and time where the text asks for them.
pub fn fill_in(s: &str, n: [u32; 7]) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let word = rest.find('}').map(|e| (e, find::fold(&rest[1..e])));
        let (what, e) = match word {
            Some((e, w)) if ["datum", "date"].contains(&w.as_str()) => (format!("{}. {}. {}", n[2], n[1], n[0]), e + 1),
            Some((e, w)) if ["cas", "time"].contains(&w.as_str()) => (format!("{}:{:02}", n[4], n[5]), e + 1),
            _ => ("{".into(), 1),
        };
        out.push_str(&what);
        rest = &rest[e..];
    }
    out + rest
}
fn first_line(s: &str) -> String {
    s.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").chars().take(200).collect()
}

impl App {
    fn snip_item(&self, s: &Snip) -> Item {
        line(&s.name, &first_line(&s.text), icons::TEXT, Do::Snip(s.id))
    }
    /// The first of the pair is the one typed exactly.
    pub fn snip_items(&self, q: &str) -> (Option<Item>, Vec<(i32, Item)>) {
        let (mut whole, mut l) = (None, vec![]);
        for s in &self.snips.list {
            match find::score(q, &find::fold(&s.name)) {
                Some(1000) => whole = Some(self.snip_item(s)),
                Some(k) => l.push((k, self.snip_item(s))),
                None => {}
            }
        }
        l.sort_by_key(|i| -i.0);
        (whole, l)
    }
    pub fn snips_page(&self) -> Layout {
        let q = find::fold(self.field.string().trim());
        let new = |d: &str| line(t_("Nová skratka", "New shortcut"), d, lucide::PLUS, Do::NewSnip);
        let l: Vec<Item> = self.snips.list.iter().filter(|s| q.is_empty() || find::fold(&s.name).contains(&q) || find::fold(&s.text).contains(&q)).map(|s| self.snip_item(s)).collect();
        let head = t_("Textové skratky", "Text shortcuts");
        if l.is_empty() {
            return Layout::list(vec![(head, vec![new(t_("Napríklad iban, adresa alebo podpis", "For example iban, address or signature"))])]);
        }
        self.foot(Layout::list(vec![(head, l)]), new(""), vec![])
    }
    pub fn snip_page(&self, id: u64) -> Layout {
        let Some(s) = self.snips.get(id) else { return Layout::default() };
        Layout::list(vec![(
            &s.name,
            vec![
                line(t_("Zmeniť text", "Change the text"), &first_line(&s.text), lucide::PENCIL, Do::EditSnip(id, false)),
                line(t_("Premenovať", "Rename"), &s.name, icons::TEXT, Do::EditSnip(id, true)),
                line(t_("Zmazať skratku", "Delete the shortcut"), if self.draft.failed { failed() } else { "" }, icons::TRASH, Do::DropSnip(id)),
            ],
        )])
    }
    /// The text is written here or taken from the clipboard's history.
    pub fn snip_text_page(&self) -> Layout {
        let typed = self.field.string();
        let q = find::fold(typed.trim());
        let mut own = vec![];
        if !q.is_empty() {
            let n = self.field.text.len();
            let mut d = pages::letters(n as u32);
            if self.draft.failed {
                d = failed().into();
            } else if n >= LONG {
                d = format!("{d} · {}", t_("viac sa nezmestí", "no more fits"));
            }
            let name = if self.draft.id.is_some() { t_("Uložiť tento text", "Save this text") } else { t_("Použiť tento text", "Use this text") };
            own.push(line(name, &d, lucide::CHECK, Do::SnipText));
        }
        let shelf = self.clips.lock().unwrap();
        let copied = |c: &&vault::Entry| c.kind == vault::Kind::Text && c.n.0 as usize <= LONG && (q.is_empty() || c.hay.contains(&q));
        let old = shelf.list.iter().filter(copied).take(30).map(|c| line(&c.first, &pages::letters(c.n.0), icons::CLIPBOARD, Do::SnipFrom(c.id))).collect();
        Layout::list(vec![("", own), (t_("Alebo vyberte skopírovaný text", "Or choose a copied text"), old)])
    }
    pub fn snip_name_page(&self) -> Layout {
        let typed = self.field.string();
        let name = typed.trim();
        if name.is_empty() {
            return Layout::default();
        }
        let taken = self.snips.taken(self.draft.id, name);
        let d = match (self.draft.failed, taken) {
            (true, _) => failed().into(),
            (_, true) => t_("Taká už je, jej text sa nahradí", "It exists, its text will be replaced").into(),
            _ => first_line(&self.draft.text),
        };
        let says = if slovak() { format!("Uložiť ako „{name}“") } else { format!("Save as “{name}”") };
        Layout::list(vec![("", vec![line(&says, &d, lucide::CHECK, Do::SaveSnip(taken))])])
    }

    /// Opens the page where the name or the text is typed, with what it is now.
    fn write_snip(&mut self, name: bool) {
        self.turn(if name { Page::SnipName } else { Page::SnipText }, true);
        let was = if name { self.draft.name.clone() } else { self.draft.text.clone() };
        if !was.is_empty() {
            self.field.insert(&was);
            self.fill(false);
        }
    }
    fn save_snip(&mut self) {
        let d = &self.draft;
        let r = self.snips.save(d.id, &d.name, &d.text);
        self.after(r);
    }
    fn after(&mut self, r: std::io::Result<()>) {
        self.armed = None;
        match r {
            Ok(()) => {
                self.draft = Draft::default();
                self.turn(Page::Snips, true);
            }
            Err(e) => {
                log(&format!("text shortcuts: {e}"));
                self.draft.failed = true;
                self.fill(true);
            }
        }
    }
    /// A copied text becomes the new one's.
    pub fn snip_from(&mut self, id: u64) {
        let Some(s) = clips::text(&self.clips, id).filter(|s| s.chars().count() <= LONG && !s.trim().is_empty()) else { return };
        if self.page == Page::Clip {
            self.draft = Draft::default();
        }
        self.draft.text = s;
        if self.draft.id.is_some() { self.save_snip() } else { self.write_snip(true) }
    }
    pub fn snip_act(&mut self, act: Do) {
        match act {
            Do::NewSnip => {
                self.draft = Draft::default();
                self.write_snip(false);
            }
            Do::EditSnip(id, name) => {
                let Some(s) = self.snips.get(id).cloned() else { return };
                self.draft = Draft { id: Some(id), name: s.name, text: s.text, failed: false };
                self.write_snip(name);
            }
            Do::SnipFrom(id) => self.snip_from(id),
            Do::SnipText => {
                self.draft.text = self.field.whole();
                if self.draft.id.is_some() { self.save_snip() } else { self.write_snip(true) }
            }
            Do::SaveSnip(_) => {
                self.draft.name = self.field.string().trim().chars().take(NAME).collect();
                self.save_snip();
            }
            Do::DropSnip(id) => {
                let r = self.snips.remove(id);
                self.after(r);
            }
            _ => {}
        }
    }
}
fn failed() -> &'static str {
    t_("Nepodarilo sa uložiť, skúste znova", "Could not be saved, try again")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_encrypted_and_by_name() {
        let d = std::env::temp_dir().join(format!("ultra-snips-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let mut s = Snips::open(d.clone());
        assert!(!d.exists());
        s.save(None, "podpis", "S pozdravom\r\nJana").unwrap();
        s.save(None, " IBAN ", "SK00 1234").unwrap();
        assert!(s.taken(None, "iban") && !s.taken(Some(s.list[0].id), "iban"));
        s.save(None, "íban", "SK99").unwrap();
        let mut s = Snips::open(d.clone());
        assert_eq!(s.list.iter().map(|s| (s.name.as_str(), s.text.as_str())).collect::<Vec<_>>(), [("íban", "SK99"), ("podpis", "S pozdravom\r\nJana")]);
        let raw = std::fs::read(d.join("list")).unwrap();
        assert!(!raw.windows(6).any(|w| w == b"podpis"));
        let id = s.list[1].id;
        s.save(Some(id), "p", "x").unwrap();
        assert_eq!((s.list.len(), s.get(id).unwrap().name.as_str()), (2, "p"));
        s.remove(id).unwrap();
        assert_eq!(Snips::open(d.clone()).list.len(), 1);
        let mut s = Snips::open(d.clone());
        std::fs::remove_dir_all(&d).unwrap();
        s.save(None, "nová", "x").unwrap();
        assert_eq!(Snips::open(d.clone()).list.len(), 1);
        // What cannot be read is set aside, not written over.
        std::fs::write(d.join("list"), b"broken").unwrap();
        assert!(Snips::open(d.clone()).list.is_empty());
        let name = d.file_name().unwrap().to_string_lossy().to_string();
        let aside: Vec<_> = std::fs::read_dir(d.parent().unwrap()).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with(&format!("{name}.unreadable"))).collect();
        assert_eq!(std::fs::read(aside[0].path().join("list")).unwrap(), b"broken");
        for p in aside.iter().map(|e| e.path()).chain([d]) {
            std::fs::remove_dir_all(p).unwrap();
        }
    }

    #[test]
    fn date_and_time() {
        let n = [2026, 12, 30, 3, 9, 5, 0];
        assert_eq!(fill_in("Dňa {dátum} o {TIME}, {x} {", n), "Dňa 30. 12. 2026 o 9:05, {x} {");
    }
}
