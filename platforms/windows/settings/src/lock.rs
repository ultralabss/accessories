//! The page of the app lock. Whatever makes the lock weaker asks first for Windows Hello or the PIN.
use serde::{Deserialize, Serialize};

#[derive(Serialize, Default)]
pub struct State {
    on: bool,
    again: String,
    hello: bool,
    /// Windows Hello is set up in Windows.
    ready: bool,
    pin: bool,
    /// Minutes until the lock goes away because the PIN was forgotten.
    reset: Option<u64>,
    apps: Vec<App>,
}
#[derive(Serialize, Deserialize)]
pub struct App {
    key: String,
    name: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    icon: String,
    #[serde(default)]
    open: bool,
}

#[cfg(windows)]
mod os {
    use super::*;
    use std::{
        sync::Mutex,
        time::{Duration, Instant},
    };
    use ultra_lock::{Locked, Store};

    /// When the user last showed that they may change the lock; it holds for a while.
    static SHOWN: Mutex<Option<Instant>> = Mutex::new(None);
    const HOLDS: Duration = Duration::from_secs(120);

    /// Asks in the glass panel. False when the user has changed their mind.
    fn ask(what: &str) -> Result<bool, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let code = std::process::Command::new(exe).args(["--lock", "--ask", what]).status().map_err(|e| e.to_string())?.code();
        match code {
            Some(0) => *SHOWN.lock().unwrap() = Some(Instant::now()),
            Some(1) => {}
            c => return Err(format!("--ask {what}: {c:?}")),
        }
        Ok(code == Some(0))
    }
    fn may() -> Result<bool, String> {
        if !Store::load().set_up() || SHOWN.lock().unwrap().is_some_and(|t| t.elapsed() < HOLDS) {
            return Ok(true);
        }
        ask("confirm")
    }
    fn change(f: impl FnOnce(&mut Store)) -> Result<bool, String> {
        Store::change(f)?;
        crate::os::broadcast();
        // Ends at once when it runs already or nothing is locked.
        crate::start("--lock").map_err(|e| e.to_string())?;
        Ok(true)
    }

    pub fn state() -> State {
        let s = Store::load();
        let icons = ultra_lock::addresses(s.apps.iter().map(|a| a.source.clone()).collect());
        State {
            on: !s.off,
            again: serde_json::to_value(s.again).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default(),
            hello: s.hello,
            ready: ultra_lock::hello_ready(),
            pin: s.pin.is_some(),
            reset: s.minutes(),
            apps: s.apps.into_iter().zip(icons).map(|(a, icon)| App { key: a.key, name: a.name, source: a.source, icon, open: false }).collect(),
        }
    }
    pub fn programs() -> Vec<App> {
        ultra_lock::list().into_iter().map(|p| App { key: p.key, name: p.name, source: p.source, icon: p.icon, open: p.open }).collect()
    }
    pub fn add(a: App) -> Result<bool, String> {
        // The first one needs a way to open it.
        let mut hello = false;
        if !Store::load().set_up() {
            hello = ultra_lock::hello_ready();
            if !ask(if hello { "hello" } else { "pin" })? {
                return Ok(false);
            }
        }
        change(|s| {
            s.hello |= hello;
            if !s.apps.iter().any(|b| b.key == a.key) {
                s.apps.push(Locked { key: a.key, name: a.name, source: a.source });
            }
        })
    }
    pub fn remove(key: String) -> Result<bool, String> {
        Ok(may()? && change(|s| s.apps.retain(|a| a.key != key))?)
    }
    pub fn turn(on: bool) -> Result<bool, String> {
        Ok((on || may()?) && change(|s| s.off = !on)?)
    }
    pub fn again(when: String) -> Result<bool, String> {
        let when = serde_json::from_value(when.into()).map_err(|e| e.to_string())?;
        Ok(may()? && change(|s| s.again = when)?)
    }
    pub fn hello(on: bool) -> Result<bool, String> {
        let yes = if on {
            may()? && ask("hello")?
        } else {
            // Without a PIN nothing would open the programs any more.
            if Store::load().pin.is_none() { ask("pin")? } else { may()? }
        };
        Ok(yes && change(|s| s.hello = on)?)
    }
    pub fn pin() -> Result<bool, String> {
        Ok(ask("pin")? && change(|_| {})?)
    }
}
/// Lets the page and its tests build outside Windows.
#[cfg(not(windows))]
mod os {
    use super::*;
    type Res = Result<bool, String>;
    pub fn state() -> State {
        State::default()
    }
    pub fn programs() -> Vec<App> {
        vec![]
    }
    pub fn add(_: App) -> Res {
        Ok(false)
    }
    pub fn remove(_: String) -> Res {
        Ok(false)
    }
    pub fn turn(_: bool) -> Res {
        Ok(false)
    }
    pub fn again(_: String) -> Res {
        Ok(false)
    }
    pub fn hello(_: bool) -> Res {
        Ok(false)
    }
    pub fn pin() -> Res {
        Ok(false)
    }
}

// These wait for Windows and the user, so they run beside the window's thread. False: the user stopped it.
#[tauri::command(async)]
pub fn lock_state() -> State {
    os::state()
}
#[tauri::command(async)]
pub fn lock_programs() -> Vec<App> {
    os::programs()
}
#[tauri::command(async)]
pub fn lock_add(app: App) -> Result<bool, String> {
    os::add(app)
}
#[tauri::command(async)]
pub fn lock_remove(key: String) -> Result<bool, String> {
    os::remove(key)
}
#[tauri::command(async)]
pub fn lock_turn(on: bool) -> Result<bool, String> {
    os::turn(on)
}
#[tauri::command(async)]
pub fn lock_again(when: String) -> Result<bool, String> {
    os::again(when)
}
#[tauri::command(async)]
pub fn lock_hello(on: bool) -> Result<bool, String> {
    os::hello(on)
}
#[tauri::command(async)]
pub fn lock_pin() -> Result<bool, String> {
    os::pin()
}
