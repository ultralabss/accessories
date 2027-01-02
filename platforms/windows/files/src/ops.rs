//! Copying, moving, renaming and deleting through Windows, with our own progress and a way back.
use crate::shell::{item, sta, take, text, Res};
use std::{
    cell::RefCell,
    collections::HashSet,
    path::Path,
    rc::Rc,
    sync::Mutex,
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Storage::FileSystem::*,
        System::Com::*,
        UI::Shell::{PropertiesSystem::IPropertyChangeArray, *},
    },
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Copy,
    Move,
    Trash,
    /// Not into the bin.
    Delete,
}
/// What takes a change back.
#[derive(Clone, Debug)]
enum Back {
    /// Where things are now, and where they were.
    Put(Vec<(String, String)>),
    /// These were made and go into the bin.
    Drop(Vec<String>),
}
static BACK: Mutex<Vec<Back>> = Mutex::new(vec![]);
static STOP: Mutex<Option<HashSet<u32>>> = Mutex::new(None);

pub fn stop(id: u32) {
    STOP.lock().unwrap().get_or_insert_default().insert(id);
}
pub fn stopped(id: u32) -> bool {
    STOP.lock().unwrap().as_ref().is_some_and(|s| s.contains(&id))
}

/// The work `id` is over.
pub fn forget(id: u32) {
    if let Some(s) = STOP.lock().unwrap().as_mut() {
        s.remove(&id);
    }
}

#[derive(Default)]
struct Seen {
    /// Before and after, both as paths.
    done: Vec<(String, String)>,
    failed: Vec<(String, HRESULT)>,
}
type Tell = Box<dyn Fn(u32, u32, &str)>;

#[implement(IFileOperationProgressSink)]
struct Sink {
    id: u32,
    seen: Rc<RefCell<Seen>>,
    tell: Tell,
}
fn path_of(i: Ref<'_, IShellItem>) -> String {
    i.as_ref().and_then(|i| unsafe { i.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING) }.ok()).map(take).unwrap_or_default()
}
impl Sink {
    fn after(&self, from: Ref<'_, IShellItem>, r: HRESULT, new: Ref<'_, IShellItem>) -> Result<()> {
        let mut s = self.seen.borrow_mut();
        if r.is_ok() { s.done.push((path_of(from), path_of(new))) } else { s.failed.push((path_of(from), r)) }
        Ok(())
    }
    fn before(&self) -> Result<()> {
        if stopped(self.id) { Err(ERROR_CANCELLED.into()) } else { Ok(()) }
    }
}
#[allow(non_snake_case)]
impl IFileOperationProgressSink_Impl for Sink_Impl {
    fn StartOperations(&self) -> Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, _: HRESULT) -> Result<()> {
        Ok(())
    }
    fn PreRenameItem(&self, _: u32, _: Ref<'_, IShellItem>, _: &PCWSTR) -> Result<()> {
        self.before()
    }
    fn PostRenameItem(&self, _: u32, i: Ref<'_, IShellItem>, _: &PCWSTR, r: HRESULT, n: Ref<'_, IShellItem>) -> Result<()> {
        self.after(i, r, n)
    }
    fn PreMoveItem(&self, _: u32, _: Ref<'_, IShellItem>, _: Ref<'_, IShellItem>, _: &PCWSTR) -> Result<()> {
        self.before()
    }
    fn PostMoveItem(&self, _: u32, i: Ref<'_, IShellItem>, _: Ref<'_, IShellItem>, _: &PCWSTR, r: HRESULT, n: Ref<'_, IShellItem>) -> Result<()> {
        self.after(i, r, n)
    }
    fn PreCopyItem(&self, _: u32, _: Ref<'_, IShellItem>, _: Ref<'_, IShellItem>, _: &PCWSTR) -> Result<()> {
        self.before()
    }
    fn PostCopyItem(&self, _: u32, i: Ref<'_, IShellItem>, _: Ref<'_, IShellItem>, _: &PCWSTR, r: HRESULT, n: Ref<'_, IShellItem>) -> Result<()> {
        self.after(i, r, n)
    }
    fn PreDeleteItem(&self, _: u32, _: Ref<'_, IShellItem>) -> Result<()> {
        self.before()
    }
    fn PostDeleteItem(&self, _: u32, i: Ref<'_, IShellItem>, r: HRESULT, n: Ref<'_, IShellItem>) -> Result<()> {
        self.after(i, r, n)
    }
    fn PreNewItem(&self, _: u32, _: Ref<'_, IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostNewItem(&self, _: u32, _: Ref<'_, IShellItem>, _: &PCWSTR, _: &PCWSTR, _: u32, _: HRESULT, _: Ref<'_, IShellItem>) -> Result<()> {
        Ok(())
    }
    fn UpdateProgress(&self, total: u32, done: u32) -> Result<()> {
        (self.tell)(done, total, "");
        self.before()
    }
    fn ResetTimer(&self) -> Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> Result<()> {
        Ok(())
    }
}

enum Step {
    Copy(String, String),
    Move(String, String, Option<String>),
    Rename(String, String),
    Remove(String),
}
/// Runs all steps as one operation. The calling thread must be one of `sta`.
fn run(id: u32, steps: &[Step], flags: FILEOPERATION_FLAGS, tell: Tell) -> Res<Seen> {
    let seen = Rc::new(RefCell::new(Seen::default()));
    let go = || unsafe {
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        op.SetOperationFlags(flags | FOF_SILENT | FOF_NOERRORUI | FOFX_SHOWELEVATIONPROMPT | FOF_NOCONFIRMMKDIR)?;
        let _: Result<()> = op.SetProperties(None::<&IPropertyChangeArray>);
        let sink: IFileOperationProgressSink = Sink { id, seen: seen.clone(), tell }.into();
        let cookie = op.Advise(&sink)?;
        for s in steps {
            match s {
                Step::Copy(a, to) => op.CopyItem(&item(a)?, &item(to)?, None, None)?,
                Step::Move(a, to, None) => op.MoveItem(&item(a)?, &item(to)?, None, None)?,
                Step::Move(a, to, Some(n)) => op.MoveItem(&item(a)?, &item(to)?, &HSTRING::from(n), None)?,
                Step::Rename(a, n) => op.RenameItem(&item(a)?, &HSTRING::from(n), None)?,
                Step::Remove(a) => op.DeleteItem(&item(a)?, None)?,
            }
        }
        let r = op.PerformOperations();
        let _ = op.Unadvise(cookie);
        r
    };
    let r = go();
    let s = seen.take();
    match r {
        _ if stopped(id) => Ok(s),
        Err(e) if s.failed.is_empty() => Err(text(e)),
        _ => Ok(s),
    }
}
/// What went wrong, with the name of the first file. Null means that Windows stopped on its own.
fn result(s: &Seen) -> Res<()> {
    let Some((p, r)) = s.failed.iter().find(|f| f.1 != ERROR_CANCELLED.to_hresult() && f.1 .0 as u32 != 0x8027_0000) else { return Ok(()) };
    let name = p.rsplit('\\').next().unwrap_or(p);
    let more = if s.failed.len() > 1 { format!(" (+{})", s.failed.len() - 1) } else { String::new() };
    let why = text(Error::from_hresult(*r));
    // The page asks who holds it.
    let held = [ERROR_SHARING_VIOLATION.to_hresult(), ERROR_LOCK_VIOLATION.to_hresult(), E_ACCESSDENIED, COPYENGINE_E_SHARING_VIOLATION_SRC, COPYENGINE_E_SHARING_VIOLATION_DEST, COPYENGINE_E_ACCESS_DENIED_SRC].contains(r);
    Err(format!("{}{name}{more}: {why}", if held { "held|" } else { "" }))
}
/// Things made without Windows' help. Undoing puts them into the bin.
pub fn made(paths: Vec<String>) {
    if !paths.is_empty() {
        keep(Back::Drop(paths));
    }
}
fn keep(b: Back) {
    let mut l = BACK.lock().unwrap();
    l.push(b);
    if l.len() > 50 {
        l.remove(0);
    }
}

/// Windows reports long paths, also for one given in the short form (C:\Users\RUNNER~1).
fn long(p: String) -> String {
    if !p.contains('~') {
        return p;
    }
    let mut b = vec![0u16; 32768];
    match unsafe { GetLongPathNameW(&HSTRING::from(&p), Some(&mut b)) } as usize {
        n if n > 0 && n < b.len() => String::from_utf16_lossy(&b[..n]),
        _ => p,
    }
}
fn parent(p: &str) -> String {
    Path::new(p).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
}
fn name(p: &str) -> String {
    Path::new(p).file_name().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
}

/// `clash`: `both` keeps both under other names, `replace` replaces, folders are merged.
/// Gives back where the things are now.
pub fn start(id: u32, kind: Kind, paths: Vec<String>, to: String, clash: String, tell: impl Fn(u32, u32, &str) + Send + 'static) -> Res<Vec<String>> {
    if matches!(kind, Kind::Copy | Kind::Move) {
        let deep = |p: &String| format!("{}\\", to.to_lowercase()).starts_with(&format!("{}\\", p.to_lowercase().trim_end_matches('\\')));
        if paths.iter().any(|p| Path::new(p).is_dir() && deep(p)) {
            return Err("inside".into());
        }
    }
    let r = sta(move || {
        let steps: Vec<_> = paths
            .into_iter()
            .map(long)
            .map(|p| match kind {
                Kind::Copy => Step::Copy(p, to.clone()),
                Kind::Move => Step::Move(p, to.clone(), None),
                Kind::Trash | Kind::Delete => Step::Remove(p),
            })
            .collect();
        let mut f = FOF_NOCONFIRMATION;
        match kind {
            // Windows still warns when something is too large for the bin.
            Kind::Trash => f |= FOF_ALLOWUNDO | FOFX_RECYCLEONDELETE | FOF_WANTNUKEWARNING,
            Kind::Delete => {}
            _ if clash == "both" => f |= FOF_RENAMEONCOLLISION | FOF_ALLOWUNDO,
            _ => f |= FOF_ALLOWUNDO,
        }
        let s = run(id, &steps, f, Box::new(tell))?;
        // The steps report what lies inside folders too; only the things themselves count.
        let asked: HashSet<String> = steps.iter().map(|s| match s { Step::Copy(p, _) | Step::Move(p, ..) | Step::Rename(p, _) | Step::Remove(p) => p.to_lowercase() }).collect();
        let done: Vec<_> = s.done.iter().filter(|(a, b)| asked.contains(&a.to_lowercase()) && !b.is_empty()).cloned().collect();
        if !done.is_empty() && clash != "replace" {
            match kind {
                Kind::Copy => keep(Back::Drop(done.iter().map(|d| d.1.clone()).collect())),
                Kind::Move | Kind::Trash => keep(Back::Put(done.iter().map(|(a, b)| (b.clone(), a.clone())).collect())),
                Kind::Delete => {}
            }
        }
        result(&s)?;
        Ok(done.into_iter().map(|d| d.1).collect())
    });
    forget(id);
    r
}

/// Names in `to` that would be in the way.
pub fn clashes(paths: &[String], to: &str) -> Vec<String> {
    paths.iter().filter(|p| !parent(p).eq_ignore_ascii_case(to.trim_end_matches('\\')) || parent(p).len() < 3).map(|p| name(p)).filter(|n| Path::new(to).join(n).symlink_metadata().is_ok()).collect()
}

pub fn rename(path: String, new: String) -> Res<String> {
    if crate::model::bad_name(&new) {
        return Err("name".into());
    }
    let to = Path::new(&parent(&path)).join(&new).to_string_lossy().into_owned();
    if !to.eq_ignore_ascii_case(&path) && Path::new(&to).symlink_metadata().is_ok() {
        return Err("taken".into());
    }
    sta(move || {
        let s = run(0, &[Step::Rename(path.clone(), new)], FOF_ALLOWUNDO | FOF_NOCONFIRMATION, Box::new(|_, _, _| {}))?;
        result(&s)?;
        keep(Back::Put(vec![(to.clone(), path)]));
        Ok(to)
    })
}

/// An empty folder, or an empty file if the name has an extension.
pub fn make(dir: String, wanted: String, folder: bool) -> Res<String> {
    let d = Path::new(&dir);
    let p = d.join(crate::model::free_name(&wanted, |n| d.join(n).symlink_metadata().is_ok()));
    if folder { std::fs::create_dir(&p) } else { std::fs::File::create_new(&p).map(|_| ()) }.map_err(|e| e.to_string())?;
    let p = p.to_string_lossy().into_owned();
    keep(Back::Drop(vec![p.clone()]));
    Ok(p)
}

/// Moves things from where they are to where they were, making their folders again. Beside something of the same name they
/// get another one. Gives their paths now.
pub fn restore(id: u32, l: Vec<(String, String)>, tell: impl Fn(u32, u32, &str) + Send + 'static) -> Res<Vec<String>> {
    let r = sta(move || {
        for (_, was) in &l {
            std::fs::create_dir_all(parent(was)).map_err(|e| e.to_string())?;
        }
        let steps: Vec<_> = l.iter().map(|(now, was)| Step::Move(now.clone(), parent(was), Some(name(was)))).collect();
        let s = run(id, &steps, FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_RENAMEONCOLLISION, Box::new(tell))?;
        let new = |now: &str| s.done.iter().find(|(a, b)| a.eq_ignore_ascii_case(now) && !b.is_empty()).map(|d| d.1.clone());
        let done: Vec<_> = l.iter().filter(|(now, _)| Path::new(now).symlink_metadata().is_err()).map(|(now, was)| new(now).unwrap_or(was.clone())).collect();
        made(done.clone());
        result(&s)?;
        Ok(done)
    });
    forget(id);
    r
}

/// Takes the last change back. False when there is none.
pub fn undo() -> Res<bool> {
    let Some(b) = BACK.lock().unwrap().pop() else { return Ok(false) };
    sta(move || {
        match b {
            Back::Drop(l) => {
                let l: Vec<_> = l.into_iter().filter(|p| Path::new(p).symlink_metadata().is_ok()).map(Step::Remove).collect();
                if !l.is_empty() {
                    result(&run(0, &l, FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOFX_RECYCLEONDELETE | FOF_WANTNUKEWARNING, Box::new(|_, _, _| {}))?)?;
                }
            }
            Back::Put(l) => {
                // Something else may have taken the old place; then nothing is overwritten.
                let steps: Vec<_> = l.iter().map(|(now, was)| Step::Move(now.clone(), parent(was), Some(name(was)))).collect();
                result(&run(0, &steps, FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_RENAMEONCOLLISION, Box::new(|_, _, _| {}))?)?;
                for (now, was) in &l {
                    // The note that belongs to a thing in the bin: `$I…` beside `$R…`.
                    if now.to_lowercase().contains("\\$recycle.bin\\") && Path::new(was).symlink_metadata().is_ok() {
                        if let Some(n) = name(now).strip_prefix("$R") {
                            let _ = std::fs::remove_file(Path::new(&parent(now)).join(format!("$I{n}")));
                        }
                    }
                }
            }
        }
        Ok(true)
    })
}

/// Whether deleted things can go into the bin: not from a network place or a memory stick.
pub fn has_bin(path: &str) -> bool {
    let root: String = path.chars().take(3).collect();
    root.ends_with(":\\") && unsafe { GetDriveTypeW(&HSTRING::from(root)) } == 3
}
/// Whether a drop moves: within one drive, or with Shift; Ctrl always copies.
pub fn drop_moves(from: &str, to: &str) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    let held = |k: VIRTUAL_KEY| unsafe { GetAsyncKeyState(k.0 as i32) } < 0;
    if held(VK_CONTROL) {
        return false;
    }
    let root = |p: &str| p.split('\\').take(if p.starts_with("\\\\") { 4 } else { 1 }).collect::<Vec<_>>().join("\\").to_lowercase();
    held(VK_SHIFT) || root(from) == root(to)
}
