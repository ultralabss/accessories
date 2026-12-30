//! Turns switches on and off and remembers what was there before.
use crate::tweaks::{Action, Data, Root, Tweak, TWEAKS};

/// A registry value with its type number, or none.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Val {
    Absent,
    Raw(u32, Vec<u8>),
}
impl Val {
    fn write(&self) -> String {
        match self {
            Val::Absent => "-".into(),
            Val::Raw(ty, bytes) => format!("{ty}:{}", bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()),
        }
    }
    fn read(s: &str) -> Option<Val> {
        if s == "-" {
            return Some(Val::Absent);
        }
        let (ty, hex) = s.split_once(':')?;
        if hex.len() % 2 != 0 || !hex.is_ascii() {
            return None;
        }
        let bytes = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16)).collect::<Result<_, _>>().ok()?;
        Some(Val::Raw(ty.parse().ok()?, bytes))
    }
}

pub type Res<T> = Result<T, String>;

/// A text as the registry keeps it.
fn words(s: &str) -> Val {
    Val::Raw(1, s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect())
}
fn plain(v: &Val) -> Res<String> {
    match v {
        Val::Absent => Ok(String::new()),
        Val::Raw(1, b) => Ok(String::from_utf16_lossy(&b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()).trim_end_matches('\0').into()),
        _ => Err("the value is not a text".into()),
    }
}
/// `A=1;B=0;` in its order.
fn items(v: &Val) -> Res<Vec<(String, String)>> {
    let text = plain(v)?;
    Ok(text.split(';').filter(|i| !i.trim().is_empty()).map(|i| i.split_once('=').unwrap_or((i, ""))).map(|(k, v)| (k.trim().into(), v.trim().into())).collect())
}

/// The parts of Windows that switches touch.
pub trait System {
    fn get(&self, root: Root, path: &str, name: &str) -> Res<Val>;
    /// `Val::Absent` removes the value and the keys this leaves empty.
    fn put(&self, root: Root, path: &str, name: &str, v: &Val) -> Res<()>;
    /// Start type, or `None` when there is no such service.
    fn service(&self, name: &str) -> Res<Option<u32>>;
    /// Also stops a service that is now disabled and starts one that is automatic again.
    fn set_service(&self, name: &str, start: u32) -> Res<()>;
    /// Whether the task is enabled, or `None` when it does not exist or may not be read.
    fn task(&self, path: &str) -> Res<Option<bool>>;
    fn set_task(&self, path: &str, enabled: bool) -> Res<()>;
    /// Whether every face of the system font is ours.
    fn font(&self) -> Res<bool>;
    /// Keeps its own list of what was there; `false` gives back every face that is still ours.
    fn set_font(&self, ours: bool) -> Res<()>;
    /// Whether the Windows index leaves out our list of folders, or `None` when there is no index.
    fn scope(&self) -> Res<Option<bool>>;
    /// Keeps its own list of added rules; `false` removes only those.
    fn set_scope(&self, ours: bool) -> Res<()>;
    /// Whether the saved views of single folders are put aside.
    fn views(&self) -> bool;
    /// Keeps its own copy; `false` gives them back.
    fn set_views(&self, aside: bool) -> Res<()>;
    /// What was there before the first change. The admin part lies where only administrators can write.
    fn saved(&self, part: Part, key: &str) -> Option<String>;
    fn save(&self, part: Part, key: &str, v: Option<&str>) -> Res<()>;
}

/// Who may make a change.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    User,
    Admin,
}

impl Action {
    pub fn part(&self) -> Part {
        match self {
            Action::Reg { root: Root::User, .. } | Action::Item { .. } | Action::Views => Part::User,
            _ => Part::Admin,
        }
    }
    pub fn key(&self) -> String {
        match self {
            Action::Reg { root, path, name, .. } => {
                let root = match root {
                    Root::User => "user",
                    Root::UserPolicy => "policy",
                    Root::Machine => "machine",
                };
                format!(r"{root}\{path}\{name}")
            }
            Action::Item { path, name, item, .. } => format!(r"user\{path}\{name}\{item}"),
            Action::Service { name, .. } => format!("service:{name}"),
            Action::Task(path) => format!("task:{path}"),
            Action::Font => "font".into(),
            Action::Scope => "scope".into(),
            Action::Views => "views".into(),
        }
    }
    /// The value with the switch on, and the one Windows ships with.
    fn goal(&self) -> (Val, Val) {
        let num = |n: u32| Val::Raw(4, n.to_le_bytes().to_vec());
        match self {
            Action::Reg { on, default, .. } => (on.val(), default.val()),
            Action::Item { on, .. } => (Data::Text(on).val(), Val::Absent),
            Action::Service { on, default, .. } => (num(*on), num(*default)),
            Action::Task(_) => (num(0), num(1)),
            Action::Font | Action::Scope | Action::Views => (num(1), num(0)),
        }
    }
    /// `None` when this PC does not have the thing.
    fn now(&self, s: &dyn System) -> Res<Option<Val>> {
        let num = |n: u32| Val::Raw(4, n.to_le_bytes().to_vec());
        match self {
            Action::Reg { root, path, name, .. } => s.get(*root, path, name).map(Some),
            Action::Item { path, name, item, .. } => Ok(Some(items(&s.get(Root::User, path, name)?)?.into_iter().find(|i| i.0 == *item).map_or(Val::Absent, |i| words(&i.1)))),
            Action::Service { name, .. } => Ok(s.service(name)?.map(num)),
            Action::Task(path) => Ok(s.task(path)?.map(|on| num(on as u32))),
            Action::Font => s.font().map(|ours| Some(num(ours as u32))),
            Action::Views => Ok(Some(num(s.views() as u32))),
            Action::Scope => Ok(s.scope()?.map(|ours| num(ours as u32))),
        }
    }
    fn write(&self, s: &dyn System, v: &Val) -> Res<()> {
        let num = || match v {
            Val::Raw(4, b) => b.as_slice().try_into().map(u32::from_le_bytes).map_err(|_| "damaged backup".to_string()),
            _ => Err("damaged backup".into()),
        };
        match self {
            Action::Reg { root, path, name, .. } => s.put(*root, path, name, v),
            Action::Item { path, name, item, .. } => {
                let mut all = items(&s.get(Root::User, path, name)?)?;
                let new = if *v == Val::Absent { None } else { Some(plain(v)?) };
                match (all.iter().position(|i| i.0 == *item), new) {
                    (Some(i), Some(new)) => all[i].1 = new,
                    (Some(i), None) => drop(all.remove(i)),
                    (None, Some(new)) => all.push((item.to_string(), new)),
                    (None, None) => {}
                }
                let text: String = all.iter().map(|(k, v)| if v.is_empty() { format!("{k};") } else { format!("{k}={v};") }).collect();
                s.put(Root::User, path, name, &if text.is_empty() { Val::Absent } else { words(&text) })
            }
            Action::Service { name, .. } => match num()? {
                n @ 2..=4 => s.set_service(name, n),
                _ => Err("damaged backup".into()),
            },
            Action::Task(path) => s.set_task(path, num()? != 0),
            Action::Font => s.set_font(num()? != 0),
            Action::Scope => s.set_scope(num()? != 0),
            Action::Views => s.set_views(num()? != 0),
        }
    }
    fn on(&self, s: &dyn System) -> Res<()> {
        let (goal, _) = self.goal();
        let Some(now) = self.now(s)? else { return Ok(()) };
        if s.saved(self.part(), &self.key()).is_none() || now != goal {
            s.save(self.part(), &self.key(), Some(&now.write()))?;
        }
        if now == goal { Ok(()) } else { self.write(s, &goal) }
    }
    /// Gives back what was there before. A value somebody has changed since then stays.
    fn off(&self, s: &dyn System, undo: bool) -> Res<()> {
        let (goal, default) = self.goal();
        let saved = s.saved(self.part(), &self.key());
        if undo && saved.is_none() {
            return Ok(());
        }
        if matches!(self, Action::Font) {
            // After Windows took back some faces, the others still have to go.
            s.set_font(false)?;
        } else if matches!(self, Action::Scope) {
            // Fails while the index is off, and then the backup stays for the next try.
            s.set_scope(false)?;
        } else if self.now(s)?.as_ref() == Some(&goal) {
            let mut back = saved.as_deref().and_then(Val::read).unwrap_or(default.clone());
            // It was on before us: turning the switch off then means the Windows default, undoing means leaving it.
            if back == goal && !undo {
                back = default;
            }
            if back != goal {
                self.write(s, &back)?;
            }
        }
        if saved.is_some() { s.save(self.part(), &self.key(), None) } else { Ok(()) }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    On,
    Off,
    /// We turned it on, but Windows or another program has taken a part of it back.
    Broken,
    /// This PC has nothing to switch.
    Missing,
}

pub fn status(t: &Tweak, s: &dyn System) -> Res<Status> {
    let (mut on, mut all, mut ours, mut program) = (0, 0, false, true);
    for a in t.actions {
        ours |= s.saved(a.part(), &a.key()).is_some();
        if let Some(v) = a.now(s)? {
            all += 1;
            on += (v == a.goal().0) as u32;
        } else if matches!(a, Action::Task(p) if p.contains("{user}")) {
            program = false;
        }
    }
    Ok(match (on, all) {
        (_, 0) => Status::Missing,
        _ if !program && !ours => Status::Missing,
        _ if on == all => Status::On,
        _ if ours => Status::Broken,
        _ => Status::Off,
    })
}

pub fn has(t: &Tweak, part: Part) -> bool {
    t.actions.iter().any(|a| a.part() == part)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Change {
    On,
    Off,
    /// Back to the state before the first change.
    Undo,
}

/// Does everything it can and reports the first problem of each switch.
pub fn run(ids: &[&str], change: Change, part: Part, s: &dyn System) -> Vec<String> {
    let mut errors = vec![];
    for t in TWEAKS.iter().filter(|t| ids.contains(&t.id)) {
        let results = t.actions.iter().filter(|a| a.part() == part).map(|a| match change {
            Change::On => a.on(s),
            Change::Off => a.off(s, false),
            Change::Undo => a.off(s, true),
        });
        // Collect first: one failure must not stop the other actions.
        let results: Vec<_> = results.collect();
        errors.extend(results.into_iter().find_map(Result::err).map(|e| format!("{}: {e}", t.id)));
    }
    errors
}

/// Switches with something to undo.
pub fn changed(s: &dyn System) -> Vec<&'static Tweak> {
    TWEAKS.iter().filter(|t| t.actions.iter().any(|a| s.saved(a.part(), &a.key()).is_some())).collect()
}

/// Windows in memory, for tests and for working on the page away from Windows.
#[cfg(any(test, not(windows)))]
pub mod memory {
    use super::*;
    use std::{cell::RefCell, collections::BTreeMap};

    #[derive(Default)]
    pub struct Memory {
        pub values: RefCell<BTreeMap<String, Val>>,
        pub services: RefCell<BTreeMap<String, u32>>,
        pub tasks: RefCell<BTreeMap<String, bool>>,
        pub font: std::cell::Cell<bool>,
        pub scope: std::cell::Cell<bool>,
        pub views: std::cell::Cell<bool>,
        pub backup: RefCell<BTreeMap<String, String>>,
        /// Writing this key fails.
        pub locked: RefCell<Option<String>>,
    }
    impl System for Memory {
        fn get(&self, root: Root, path: &str, name: &str) -> Res<Val> {
            Ok(self.values.borrow().get(&format!("{root:?}\\{path}\\{name}")).cloned().unwrap_or(Val::Absent))
        }
        fn put(&self, root: Root, path: &str, name: &str, v: &Val) -> Res<()> {
            if self.locked.borrow().as_deref() == Some(name) {
                return Err("access denied".into());
            }
            let k = format!("{root:?}\\{path}\\{name}");
            match v {
                Val::Absent => self.values.borrow_mut().remove(&k),
                v => self.values.borrow_mut().insert(k, v.clone()),
            };
            Ok(())
        }
        fn service(&self, name: &str) -> Res<Option<u32>> {
            Ok(self.services.borrow().get(name).copied())
        }
        fn set_service(&self, name: &str, start: u32) -> Res<()> {
            self.services.borrow_mut().insert(name.into(), start);
            Ok(())
        }
        fn task(&self, path: &str) -> Res<Option<bool>> {
            Ok(self.tasks.borrow().get(path).copied())
        }
        fn set_task(&self, path: &str, enabled: bool) -> Res<()> {
            self.tasks.borrow_mut().insert(path.into(), enabled);
            Ok(())
        }
        fn font(&self) -> Res<bool> {
            Ok(self.font.get())
        }
        fn set_font(&self, ours: bool) -> Res<()> {
            self.font.set(ours);
            Ok(())
        }
        fn scope(&self) -> Res<Option<bool>> {
            Ok(self.services.borrow().get("WSearch").filter(|s| **s != 4).map(|_| self.scope.get()))
        }
        fn set_scope(&self, ours: bool) -> Res<()> {
            if self.scope.get() != ours && self.services.borrow().get("WSearch") == Some(&4) {
                return Err("the index is off".into());
            }
            self.scope.set(ours);
            Ok(())
        }
        fn views(&self) -> bool {
            self.views.get()
        }
        fn set_views(&self, aside: bool) -> Res<()> {
            self.views.set(aside);
            Ok(())
        }
        fn saved(&self, part: Part, key: &str) -> Option<String> {
            self.backup.borrow().get(&format!("{part:?}{key}")).cloned()
        }
        fn save(&self, part: Part, key: &str, v: Option<&str>) -> Res<()> {
            let k = format!("{part:?}{key}");
            match v {
                Some(v) => self.backup.borrow_mut().insert(k, v.into()),
                None => self.backup.borrow_mut().remove(&k),
            };
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{memory::Memory, *};
    use crate::tweaks::find;
    use std::collections::BTreeSet;

    fn both(ids: &[&str], c: Change, m: &Memory) -> Vec<String> {
        [run(ids, c, Part::Admin, m), run(ids, c, Part::User, m)].concat()
    }
    fn all() -> Vec<&'static str> {
        TWEAKS.iter().map(|t| t.id).collect()
    }
    /// A PC with every service and task, some values set by the user and some already on.
    fn pc() -> Memory {
        let m = Memory::default();
        for (i, a) in TWEAKS.iter().flat_map(|t| t.actions).enumerate() {
            match a {
                Action::Service { name, default, .. } => drop(m.services.borrow_mut().insert(name.to_string(), *default)),
                Action::Item { path, name, .. } => m.put(Root::User, path, name, &words("VRROptimizeEnable=1;")).unwrap(),
                Action::Font | Action::Scope | Action::Views => {}
                Action::Task(p) => drop(m.tasks.borrow_mut().insert(p.to_string(), i % 2 == 0)),
                Action::Reg { root, path, name, on, default } => {
                    let v = [on.val(), default.val(), Val::Absent, Val::Raw(3, vec![1, 2, 255]), Val::Raw(4, vec![7, 0, 0, 0])][i % 5].clone();
                    m.put(*root, path, name, &v).unwrap();
                }
            }
        }
        m
    }

    #[test]
    fn table_is_sound() {
        let (mut ids, mut keys) = (BTreeSet::new(), BTreeSet::new());
        for t in TWEAKS {
            assert!(ids.insert(t.id), "{} twice", t.id);
            assert!(t.id.chars().all(|c| c.is_ascii_lowercase()), "{}", t.id);
            assert!(!t.actions.is_empty());
            for a in t.actions {
                assert!(keys.insert(a.key().to_lowercase()), "{} belongs to two switches", a.key());
                let (on, default) = a.goal();
                assert_ne!(on, default, "{}", a.key());
                if let Action::Reg { root, path, .. } = a {
                    let policy = path.to_lowercase().starts_with(r"software\policies");
                    assert_eq!(*root == Root::UserPolicy, policy && *root != Root::Machine, "{path}");
                }
            }
        }
    }

    /// The promise of the page: security, updates and what anticheat needs stay out of reach.
    #[test]
    fn never_touches_security_or_updates() {
        for k in TWEAKS.iter().flat_map(|t| t.actions).map(|a| a.key().to_lowercase()) {
            for bad in ["defender", "windowsupdate", "wuauserv", "usosvc", "deviceguard", "hypervisor", "smartscreen", "enablelua", "firewall", "mpssvc", "bitlocker", "secureboot", r"control\lsa", "vgc", "tcpip"] {
                assert!(!k.contains(bad), "{k}");
            }
        }
    }

    #[test]
    fn undo_restores_everything_exactly() {
        let m = pc();
        let before = (m.values.borrow().clone(), m.services.borrow().clone(), m.tasks.borrow().clone());
        assert!(both(&all(), Change::On, &m).is_empty());
        for t in TWEAKS {
            assert_eq!(status(t, &m).unwrap(), Status::On, "{}", t.id);
        }
        // Turning it on again must not overwrite the backup.
        assert!(both(&all(), Change::On, &m).is_empty());
        assert_eq!(changed(&m).len(), TWEAKS.len());
        assert!(both(&all(), Change::Undo, &m).is_empty());
        assert_eq!(before, (m.values.borrow().clone(), m.services.borrow().clone(), m.tasks.borrow().clone()));
        assert!(m.backup.borrow().is_empty() && changed(&m).is_empty() && !m.font.get() && !m.scope.get());
    }

    #[test]
    fn calm_index_before_it_is_turned_off() {
        let m = pc();
        assert!(both(&["calmindex"], Change::On, &m).is_empty() && m.scope.get());
        assert!(both(&["indexing"], Change::On, &m).is_empty());
        assert_eq!(status(find("calmindex").unwrap(), &m).unwrap(), Status::On);
        // Its rules cannot be removed now, but they are not forgotten.
        assert_eq!(both(&["calmindex"], Change::Off, &m), ["calmindex: the index is off"]);
        assert_eq!(changed(&m).len(), 2);
        assert!(both(&all(), Change::Undo, &m).is_empty());
        assert!(!m.scope.get() && m.backup.borrow().is_empty());
    }

    #[test]
    fn off_works_after_another_tool() {
        // Another tool turned it on, so there is no backup.
        let m = Memory::default();
        let t = find("adid").unwrap();
        for a in t.actions {
            a.write(&m, &a.goal().0).unwrap();
        }
        assert_eq!(status(t, &m).unwrap(), Status::On);
        both(&["adid"], Change::Undo, &m);
        assert_eq!(status(t, &m).unwrap(), Status::On, "undo leaves what was there before us");
        both(&["adid"], Change::Off, &m);
        for a in t.actions {
            assert_eq!(a.now(&m).unwrap(), Some(a.goal().1));
        }
        // On top of the other tool: off still goes to the Windows default.
        for a in t.actions {
            a.write(&m, &a.goal().0).unwrap();
        }
        both(&["adid"], Change::On, &m);
        both(&["adid"], Change::Off, &m);
        assert_eq!(status(t, &m).unwrap(), Status::Off);
    }

    #[test]
    fn later_changes_by_others_stay() {
        let m = Memory::default();
        both(&["extensions"], Change::On, &m);
        let Action::Reg { root, path, name, .. } = find("extensions").unwrap().actions[0] else { panic!() };
        m.put(root, path, name, &Data::Num(5).val()).unwrap();
        assert_eq!(status(find("extensions").unwrap(), &m).unwrap(), Status::Broken);
        both(&["extensions"], Change::Undo, &m);
        assert_eq!(m.get(root, path, name).unwrap(), Data::Num(5).val());
        assert_eq!(status(find("extensions").unwrap(), &m).unwrap(), Status::Off);
    }

    #[test]
    fn missing_services_and_errors() {
        let m = Memory::default();
        assert_eq!(status(find("indexing").unwrap(), &m).unwrap(), Status::Missing);
        assert!(both(&["indexing"], Change::On, &m).is_empty());
        assert!(m.services.borrow().is_empty());
        *m.locked.borrow_mut() = Some("TurnOffWindowsCopilot".into());
        let e = both(&["copilot"], Change::On, &m);
        assert_eq!(e, ["copilot: access denied"]);
        assert_eq!(status(find("copilot").unwrap(), &m).unwrap(), Status::Broken);
        *m.locked.borrow_mut() = None;
        assert!(both(&["copilot"], Change::Undo, &m).is_empty());
        assert!(m.values.borrow().is_empty() && m.backup.borrow().is_empty());
    }

    #[test]
    fn switch_of_a_program_that_is_not_here() {
        let m = Memory::default();
        let t = find("powertoys").unwrap();
        assert_eq!(status(t, &m).unwrap(), Status::Missing);
        m.tasks.borrow_mut().insert(r"\PowerToys\Autorun for {user}".into(), true);
        assert_eq!(status(t, &m).unwrap(), Status::Off);
        assert!(both(&["powertoys"], Change::On, &m).is_empty());
        assert_eq!(status(t, &m).unwrap(), Status::On);
        assert!(both(&["powertoys"], Change::Undo, &m).is_empty());
        assert!(m.tasks.borrow().values().all(|on| *on) && m.values.borrow().is_empty());
    }

    #[test]
    fn one_item_of_a_shared_text() {
        let t = find("windowedgames").unwrap();
        let Action::Item { path, name, .. } = t.actions[0] else { panic!() };
        let vrr = "VRROptimizeEnable=1;";
        for (before, on) in [
            ("", "SwapEffectUpgradeEnable=1;".to_string()),
            (vrr, format!("{vrr}SwapEffectUpgradeEnable=1;")),
            ("SwapEffectUpgradeEnable=0;VRROptimizeEnable=1;", format!("SwapEffectUpgradeEnable=1;{vrr}")),
        ] {
            let m = Memory::default();
            let old = if before.is_empty() { Val::Absent } else { words(before) };
            m.put(Root::User, path, name, &old).unwrap();
            assert!(both(&["windowedgames"], Change::On, &m).is_empty());
            assert_eq!((m.get(Root::User, path, name).unwrap(), status(t, &m).unwrap()), (words(&on), Status::On));
            assert!(both(&["windowedgames"], Change::Undo, &m).is_empty());
            assert_eq!(m.get(Root::User, path, name).unwrap(), old);
            // What the user changes beside it in the meantime stays.
            both(&["windowedgames"], Change::On, &m);
            m.put(Root::User, path, name, &words("SwapEffectUpgradeEnable=1;AutoHDREnable=1;")).unwrap();
            both(&["windowedgames"], Change::Off, &m);
            assert!(plain(&m.get(Root::User, path, name).unwrap()).unwrap().ends_with("AutoHDREnable=1;"));
        }
        let m = Memory::default();
        m.put(Root::User, path, name, &Val::Raw(4, vec![1, 0, 0, 0])).unwrap();
        assert_eq!(both(&["windowedgames"], Change::On, &m), ["windowedgames: the value is not a text"]);
    }

    #[test]
    fn damaged_backup_is_not_written() {
        for s in ["", "4", "4:0", "4:zz", "x:00", "4:é0"] {
            assert_eq!(Val::read(s), None, "{s}");
        }
        for v in [Val::Absent, Val::Raw(1, vec![]), Val::Raw(4, vec![1, 0, 0, 0])] {
            assert_eq!(Val::read(&v.write()), Some(v));
        }
    }
}
