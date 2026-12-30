//! The process that does the work, and starting it. One job as JSON on its input, one answer in lines of JSON on its output:
//! `{"dir":…}` names the hidden folder of the work, `{"done":…,"total":…}` how far it is, `{"ok":…}` or `{"no":…}` is the end.
//! The input stays open while someone waits; when it closes, the work is stopped and cleaned up.
use crate::{make, name, read, Res, Why};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc, Arc, Mutex,
    },
    time::{Duration, Instant},
};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "do", rename_all = "lowercase")]
pub enum Job {
    /// What is in an archive: `read::Contents`.
    List { path: PathBuf, #[serde(default)] password: String },
    /// Takes it out into `to`: the paths of what is new.
    Unpack { path: PathBuf, to: PathBuf, #[serde(default)] password: String, #[serde(default)] only: Option<Vec<String>> },
    /// Makes one in `to`: the paths of its files.
    Make { paths: Vec<PathBuf>, to: PathBuf, name: String, kind: String, #[serde(default)] password: String, #[serde(default)] part: u64 },
    /// The files that belong to an archive.
    Set { path: PathBuf },
}

fn say(v: &Value) -> bool {
    let mut o = std::io::stdout().lock();
    writeln!(o, "{v}").and_then(|_| o.flush()).is_ok()
}
fn run(j: Job, stop: Arc<AtomicBool>) -> Res<Value> {
    let last = Mutex::new(None::<Instant>);
    let s = stop.clone();
    let tell = Box::new(move |done: u64, total: u64| {
        let mut l = last.lock().unwrap();
        if l.is_none_or(|l| l.elapsed() > Duration::from_millis(80)) {
            *l = Some(Instant::now());
            if !say(&json!({ "done": done, "total": total })) {
                s.store(true, Relaxed);
            }
        }
    });
    let begun = |d: &Path| {
        say(&json!({ "dir": d }));
    };
    Ok(match j {
        Job::List { path, password } => json!(read::list(&name::set(&path)?, &password)?),
        Job::Unpack { path, to, password, only } => json!(read::unpack(&name::set(&path)?, &to, read::How { password, only }, stop, tell, begun)?),
        Job::Make { paths, to, name, kind, password, part } => json!(make::make(&paths, &to, &make::Plan { kind, name, password, part }, stop, tell, begun)?),
        Job::Set { path } => json!(name::set(&path)?.files),
    })
}
/// `--archive`. The answer is its only output; what to do comes on the input, so no password stands in a command line.
pub fn main() -> i32 {
    let mut line = String::new();
    if std::io::stdin().read_line(&mut line).is_err() {
        return 2;
    }
    let Ok(j) = serde_json::from_str(&line) else { return 2 };
    let stop = Arc::new(AtomicBool::new(false));
    let s = stop.clone();
    std::thread::spawn(move || {
        let _ = std::io::copy(&mut std::io::stdin().lock(), &mut std::io::sink());
        s.store(true, Relaxed);
    });
    let r = run(j, stop);
    say(&match &r {
        Ok(v) => json!({ "ok": v }),
        Err(w) => json!({ "no": w.to_string() }),
    });
    i32::from(r.is_err())
}

/// Lets a process of `program` do a job and waits for it. `gentle` leaves the computer to others.
pub fn ask(program: &mut Command, job: &Job, gentle: bool, stop: &dyn Fn() -> bool, step: &mut dyn FnMut(u64, u64)) -> Result<Value, String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No window, below normal
        program.creation_flags(0x0800_0000 | if gentle { 0x4000 } else { 0 });
    }
    let _ = gentle;
    let mut c = program.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    let mut input = c.stdin.take();
    let sent = writeln!(input.as_mut().unwrap(), "{}", serde_json::to_string(job).map_err(|e| e.to_string())?);
    let (tx, rx) = mpsc::channel();
    let out = c.stdout.take().unwrap();
    std::thread::spawn(move || {
        for l in BufReader::new(out).lines().map_while(Result::ok) {
            if tx.send(serde_json::from_str::<Value>(&l).unwrap_or_default()).is_err() {
                break;
            }
        }
    });
    let (mut end, mut dir, mut stopped) = (None, None::<PathBuf>, None::<Instant>);
    if sent.is_ok() {
        loop {
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(v) => {
                    if let (Some(d), Some(t)) = (v["done"].as_u64(), v["total"].as_u64()) {
                        step(d, t);
                    } else if let Some(d) = v["dir"].as_str() {
                        dir = Some(d.into());
                    } else {
                        end = Some(v);
                        break;
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(_) => break,
            }
            if stopped.is_none() && stop() {
                stopped = Some(Instant::now());
                input = None;
            }
            // It should have noticed by now.
            if stopped.is_some_and(|t| t.elapsed() > Duration::from_secs(3)) {
                let _ = c.kill();
            }
        }
    }
    drop(input);
    let _ = c.wait();
    if let Some(d) = dir.filter(|d| d.exists()) {
        let _ = std::fs::remove_dir_all(d);
    }
    match end {
        Some(mut v) if !v["ok"].is_null() => Ok(v["ok"].take()),
        Some(v) => Err(v["no"].as_str().unwrap_or("damaged").into()),
        None if stopped.is_some() => Err(Why::Stopped.to_string()),
        // It crashed, which only something broken on purpose should manage.
        None => Err(Why::Damaged.to_string()),
    }
}
