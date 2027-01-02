//! The pages of the modes. They only change `modes.json`; the helpers turn modes on and off, see `../helpers/README.md`.
use serde::Serialize;
use ultra_helpers::modes::model::Mode;

/// What is on, for the page while it is open.
#[derive(Serialize, Default)]
pub struct Now {
    /// Somebody looks after the modes.
    there: bool,
    id: String,
    until: i64,
    by: String,
    /// Windows did not let us quiet its notifications.
    refused: bool,
}
#[derive(Serialize, Default)]
pub struct State {
    modes: Vec<Mode>,
    now: Now,
    /// Icons by the source of a program.
    pictures: std::collections::HashMap<String, String>,
}

#[cfg(windows)]
mod os {
    use super::*;
    use ultra_helpers::modes::{self, model::{App, Store}};

    pub fn now() -> Now {
        let s = modes::now();
        let get = |k: &str| s.get(k).cloned().unwrap_or_default();
        Now { there: !s.is_empty(), id: get("id"), until: get("until").parse().unwrap_or(0), by: get("by"), refused: get("quiet") == "failed" }
    }
    pub fn state() -> State {
        let modes = modes::load().modes;
        let mut all: Vec<String> = modes.iter().flat_map(|m| [&m.only, &m.except, &m.away, &m.open, &m.with]).flatten().map(|a| a.source.clone()).collect();
        all.sort();
        all.dedup();
        let pictures = all.iter().cloned().zip(ultra_lock::addresses(all.clone())).collect();
        State { modes, now: now(), pictures }
    }
    pub fn save(modes: Vec<Mode>) -> Result<(), String> {
        modes::save(&Store { modes })?;
        crate::os::broadcast();
        Ok(())
    }
    pub fn reset(id: &str) -> Result<(), String> {
        let all: Vec<App> = ultra_lock::names().into_iter().map(|p| App { key: p.key, name: p.name, source: p.source }).collect();
        let mut s = modes::load();
        let first = Store::first(&all).get(id).cloned().ok_or("not one of ours")?;
        for m in s.modes.iter_mut().filter(|m| m.id == id) {
            *m = first.clone();
        }
        save(s.modes)
    }
    pub fn turn(id: Option<&str>) -> Result<(), String> {
        let n = match id {
            Some(id) => Some((modes::load().modes.iter().position(|m| m.id == id).ok_or("no such mode")?, 0)),
            None => None,
        };
        modes::turn(n)
    }
}
/// Lets the page and its tests build outside Windows.
#[cfg(not(windows))]
mod os {
    use super::*;
    pub fn now() -> Now {
        Now::default()
    }
    pub fn state() -> State {
        State::default()
    }
    pub fn save(_: Vec<Mode>) -> Result<(), String> {
        Ok(())
    }
    pub fn reset(_: &str) -> Result<(), String> {
        Ok(())
    }
    pub fn turn(_: Option<&str>) -> Result<(), String> {
        Ok(())
    }
}

// The first reading looks for programs, so these run beside the window's thread.
#[tauri::command(async)]
pub fn modes_state() -> State {
    os::state()
}
#[tauri::command(async)]
pub fn modes_now() -> Now {
    os::now()
}
#[tauri::command(async)]
pub fn modes_save(modes: Vec<Mode>) -> Result<(), String> {
    os::save(modes)
}
/// One of ours as it came.
#[tauri::command(async)]
pub fn modes_reset(id: String) -> Result<(), String> {
    os::reset(&id)
}
/// Until it is turned off; `None` turns off what is on.
#[tauri::command(async)]
pub fn modes_turn(id: Option<String>) -> Result<(), String> {
    os::turn(id.as_deref())
}
