//! Archives. The work is done by another process of the same exe (`--archive`, see `../archive`), so a broken or hostile
//! archive cannot take the windows with it.
use crate::{ops, shell::Res};
use serde::de::DeserializeOwned;
use std::process::Command;
use ultra_archive::worker::{ask, Job};

/// Does a job. `id` is the one `ops::stop` stops; `tell` hears of ten thousandths.
fn run<T: DeserializeOwned>(id: u32, job: Job, tell: impl Fn(u32, u32)) -> Res<T> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let r = ask(Command::new(exe).arg("--archive"), &job, false, &|| id != 0 && ops::stopped(id), &mut |done, total| tell((done as u128 * 10_000 / total.max(1) as u128) as u32, 10_000));
    ops::forget(id);
    serde_json::from_value(r?).map_err(|e| e.to_string())
}
/// What is inside, as `read::Contents`.
pub fn list(path: String, password: String) -> Res<serde_json::Value> {
    run(0, Job::List { path: path.into(), password }, |_, _| {})
}
/// All files of the archive that `path` is a part of.
pub fn set(path: String) -> Res<Vec<String>> {
    run(0, Job::Set { path: path.into() }, |_, _| {})
}
/// Takes everything out, or only `only`. Gives back what is new.
pub fn unpack(id: u32, path: String, to: String, password: String, only: Option<Vec<String>>, tell: impl Fn(u32, u32)) -> Res<Vec<String>> {
    let l: Vec<String> = run(id, Job::Unpack { path: path.into(), to: to.into(), password, only }, tell)?;
    ops::made(l.clone());
    Ok(l)
}
#[derive(serde::Deserialize)]
pub struct Plan {
    name: String,
    /// `zip` or `7z`
    kind: String,
    password: String,
    /// Bytes of one part, 0 for a single file.
    part: u64,
}
pub fn make(id: u32, paths: Vec<String>, to: String, plan: Plan, tell: impl Fn(u32, u32)) -> Res<Vec<String>> {
    let Plan { name, kind, password, part } = plan;
    let l: Vec<String> = run(id, Job::Make { paths: paths.into_iter().map(Into::into).collect(), to: to.into(), name, kind, password, part }, tell)?;
    ops::made(l.clone());
    Ok(l)
}
