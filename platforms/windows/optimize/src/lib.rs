//! Reversible clean-up of Windows: Copilot, telemetry, ads and background work.
//! README.md says how the settings window uses this.
#[cfg_attr(not(windows), allow(dead_code))]
mod awake;
mod engine;
#[cfg(any(test, windows))]
#[cfg_attr(not(windows), allow(dead_code))]
mod font;
#[cfg_attr(not(windows), allow(dead_code))]
mod onedrive;
#[cfg(not(windows))]
mod sample;
#[cfg(any(test, windows))]
mod scope;
#[cfg_attr(not(windows), allow(dead_code))]
mod startup;
mod tweaks;
#[cfg(windows)]
mod win;

#[cfg(not(windows))]
use sample as os;
#[cfg(windows)]
use win as os;

pub use awake::{Awake, Sleep};
pub use onedrive::OneDrive;
pub use startup::{Entry, Startup};
use engine::{changed, has, run, status, Change, Part, Status, Val};
use tweaks::{After, APPS, TWEAKS};

#[derive(serde::Serialize)]
pub struct Item {
    pub id: &'static str,
    pub group: &'static str,
    pub on: bool,
    /// It was on, but Windows has taken a part back.
    pub broken: bool,
    pub basic: bool,
    /// Windows will ask for permission.
    pub admin: bool,
    /// Visible only after a restart.
    pub restart: bool,
}
#[derive(serde::Serialize)]
pub struct App {
    pub name: &'static str,
    pub package: &'static str,
    pub installed: bool,
}
#[derive(serde::Serialize, Clone, Copy, Debug)]
pub struct Load {
    pub processes: u32,
    pub memory_mb: u32,
}
/// What the Windows index is doing.
#[derive(serde::Serialize, Clone, Debug)]
pub struct Index {
    /// `idle`, `working`, `paused`, or `silent` when it does not answer.
    pub status: &'static str,
    pub items: u32,
    /// Still to be indexed.
    pub waiting: u32,
}
#[derive(serde::Serialize)]
pub struct State {
    pub items: Vec<Item>,
    /// Installed ones, and those removed here.
    pub apps: Vec<App>,
    /// How many switches can be undone.
    pub changed: usize,
    /// Whether Windows made a restore point before the first change; `None` before that change.
    pub restore_point: Option<bool>,
    pub load: Load,
    /// Measured just before the basic optimization.
    pub load_before: Option<Load>,
}

/// Call first in `main`. In the process started with administrator rights this makes the changes and returns
/// the exit code; in every other process it returns `None`.
///
/// It accepts only `--optimize on|off|undo <SID> <known switch ids>` `--optimize rebuild-index`,
/// `--optimize awake` and
/// `--optimize startup on|off <ids of entries that exist>`: never paths, values or commands.
pub fn elevated() -> Option<i32> {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    if args.first().map(String::as_str) != Some("--optimize") {
        return None;
    }
    if args[1..] == [REBUILD] {
        return Some(os::elevated_rebuild());
    }
    if args[1..] == [AWAKE] {
        return Some(os::elevated_awake());
    }
    if args[1..].first().is_some_and(|a| a == "startup") {
        let Some((on, ids)) = startup::parse(&args[2..]) else { return Some(2) };
        return Some(os::elevated_startup(on, &ids));
    }
    let Some((change, sid, ids)) = parse(&args[1..]) else { return Some(2) };
    Some(os::elevated(change, sid, &ids))
}
const REBUILD: &str = "rebuild-index";
pub(crate) const AWAKE: &str = "awake";
fn parse(args: &[String]) -> Option<(Change, &str, Vec<&str>)> {
    let [change, sid, ids] = args else { return None };
    let change = match change.as_str() {
        "on" => Change::On,
        "off" => Change::Off,
        "undo" => Change::Undo,
        _ => return None,
    };
    // Accounts of people: local, domain and Microsoft Entra ID. Never SYSTEM or the services.
    let person = ["S-1-5-21-", "S-1-12-1-"].iter().find_map(|p| sid.strip_prefix(p))?;
    if !person.split('-').all(|n| !n.is_empty() && n.len() <= 10 && n.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    let ids: Vec<&str> = ids.split(',').collect();
    ids.iter().all(|i| tweaks::find(i).is_some()).then_some((change, sid.as_str(), ids))
}

/// Everything the page shows. Takes a moment, so not for the thread of the window.
pub fn state() -> Result<State, String> {
    let s = os::system()?;
    let build = os::build();
    let items = TWEAKS.iter().filter(|t| t.min_build <= build).filter_map(|t| {
        // What cannot be read counts as off; turning it on then reports the reason.
        let st = status(t, &s).unwrap_or(Status::Off);
        (st != Status::Missing).then_some(Item {
            id: t.id,
            group: t.group,
            on: st == Status::On,
            broken: st == Status::Broken,
            basic: t.basic,
            admin: has(t, Part::Admin),
            restart: t.after == After::Restart,
        })
    });
    let items = items.collect();
    let (installed, removed) = (os::installed(), os::removed());
    let apps = APPS.iter().filter_map(|&(name, package)| {
        let here = installed.iter().any(|p| p == package);
        (here || removed.iter().any(|p| p == package)).then_some(App { name, package, installed: here })
    });
    Ok(State { items, apps: apps.collect(), changed: changed(&s).len(), restore_point: os::restore_point(), load: os::load(), load_before: os::load_before() })
}

/// Turns switches on or off. Asks for administrator rights at most once.
/// Fails with `cancelled` when the user says no; then nothing has changed.
pub fn set(ids: &[String], on: bool) -> Result<(), String> {
    let mut ids: Vec<&str> = ids.iter().map(|i| tweaks::find(i).map(|t| t.id).ok_or(format!("unknown switch {i}"))).collect::<Result<_, _>>()?;
    ids.sort_unstable();
    ids.dedup();
    change(&ids, if on { Change::On } else { Change::Off })
}

/// Turns on every switch of the basic optimization and remembers the load before it.
pub fn basic() -> Result<(), String> {
    let s = os::system()?;
    let build = os::build();
    let ids: Vec<&str> = TWEAKS
        .iter()
        .filter(|t| t.basic && t.min_build <= build && !matches!(status(t, &s), Ok(Status::On | Status::Missing)))
        .map(|t| t.id)
        .collect();
    let before = os::load();
    change(&ids, Change::On)?;
    if !ids.is_empty() && os::load_before().is_none() {
        os::remember_load(Some(before));
    }
    Ok(())
}

/// Puts back everything as it was before the first change.
pub fn undo() -> Result<(), String> {
    let s = os::system()?;
    change(&changed(&s).iter().map(|t| t.id).collect::<Vec<_>>(), Change::Undo)?;
    os::remember_load(None);
    Ok(())
}

fn change(ids: &[&str], change: Change) -> Result<(), String> {
    if ids.is_empty() {
        return Ok(());
    }
    let s = os::system()?;
    // For undoing, ask only when something above the user's own settings has changed.
    let admin: Vec<&str> = ids
        .iter()
        .copied()
        .filter(|i| tweaks::find(i).is_some_and(|t| t.actions.iter().any(|a| a.part() == Part::Admin && (change != Change::Undo || engine::System::saved(&s, Part::Admin, &a.key()).is_some()))))
        .collect();
    let mut errors = vec![];
    if !admin.is_empty() {
        errors.extend(os::ask_admin(change, &admin)?);
    }
    errors.extend(run(ids, change, Part::User, &s));
    os::tell_windows();
    if errors.is_empty() { Ok(()) } else { Err(errors.join("; ")) }
}

/// `None` when the Windows index is turned off. Takes up to three seconds when it hangs.
pub fn index() -> Option<Index> {
    os::index()
}
/// Restarts the Windows index and lets it start from nothing. Asks for administrator rights.
pub fn rebuild_index() -> Result<(), String> {
    let errors = os::run_admin(REBUILD)?;
    if errors.is_empty() { Ok(()) } else { Err(errors.join("; ")) }
}

/// What starts with Windows and what loads the PC now. Takes over a second.
pub fn startup() -> Result<Startup, String> {
    os::startup()
}
/// What a program says about itself, such as `FileDescription`.
#[cfg(windows)]
pub fn about(exe: &str, what: &str) -> Option<String> {
    os::about(exe, what)
}
/// Lets programs start with Windows or not, as Task Manager does. Asks for administrator rights when one is not the user's own.
pub fn set_startup(ids: &[String], on: bool) -> Result<(), String> {
    os::set_startup(ids, on)
}

/// When the PC goes to sleep by itself.
pub fn sleep() -> Sleep {
    os::sleep_after()
}
/// Who keeps the PC or its screen awake now. Asks for administrator rights, because Windows tells nobody else.
pub fn awake() -> Result<Vec<Awake>, String> {
    os::awake()
}

/// Which folders lie in OneDrive and what bringing them back would copy. Changes nothing. Takes a while with many
/// files; while they are being copied, it answers at once with the progress.
pub fn onedrive() -> Result<OneDrive, String> {
    if let Some(now) = onedrive::now() {
        return Ok(now);
    }
    let mut o = os::folders();
    onedrive::preview(&mut o.folders)?;
    o.need = onedrive::need(&o.folders);
    if let Some(f) = o.folders.first() {
        o.free = os::free(&f.to)?;
    }
    Ok(o)
}
/// Copies the folders back to the disk and tells Windows to use them there. OneDrive keeps its files.
/// Fails with `space`, `managed`, `stopped`, `files` (they keep changing) or a description, and then every folder that
/// could not be finished stays in OneDrive. Returns when it is done, which can take hours.
pub fn onedrive_back() -> Result<(), String> {
    let o = onedrive()?;
    if o.progress.is_some() {
        return Err("already copying".into());
    }
    if o.managed {
        return Err("managed".into());
    }
    // Windows itself needs some room too.
    if o.free < o.need.saturating_add(2 << 30) {
        return Err("space".into());
    }
    os::give_back(o)
}
pub fn onedrive_stop() {
    onedrive::stop();
}

fn known(package: &str) -> Result<&'static str, String> {
    APPS.iter().find(|a| a.1 == package).map(|a| a.1).ok_or_else(|| format!("unknown app {package}"))
}
/// Removes a preinstalled app of this user, with its data. The desktop version of Copilot has no quiet way,
/// so for that one the list of apps in Windows Settings opens.
pub fn remove_app(package: &str) -> Result<(), String> {
    os::remove_app(known(package)?)
}
/// Installs it again, or opens its page in Microsoft Store. `true` means the Store is open.
pub fn restore_app(package: &str) -> Result<bool, String> {
    os::restore_app(known(package)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_arguments() {
        let sid = "S-1-5-21-1-22-333-1001";
        let p = |a: &[&str]| parse(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>()).map(|(c, _, i)| (c, i.len()));
        assert_eq!(p(&["on", sid, "copilot,recall"]), Some((Change::On, 2)));
        assert_eq!(p(&["undo", "S-1-12-1-1-2-3-4", "copilot"]), Some((Change::Undo, 1)));
        for bad in [
            &["on", sid][..],
            &["on", sid, ""],
            &["on", sid, "copilot,evil"],
            &["run", sid, "copilot"],
            &["on", "S-1-5-18", "copilot"],
            &["on", r"S-1-5-21-1\..", "copilot"],
            &["on", "S-1-5-21-", "copilot"],
            &["on", sid, "copilot", "more"],
        ] {
            assert_eq!(p(bad), None, "{bad:?}");
        }
    }
}
