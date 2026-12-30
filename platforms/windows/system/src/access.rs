//! Which programs may notify, and which may use the camera and the microphone.
use crate::{on, say, Res};
use serde_json::{json, Value};
use std::collections::HashMap;
use windows::Win32::{System::Com::CoTaskMemFree, UI::Shell::*};
use windows_core::{w, Result, PWSTR};
use windows_registry::{Key, CURRENT_USER, LOCAL_MACHINE};

const PUSH: &str = r"Software\Microsoft\Windows\CurrentVersion\PushNotifications";
const NOTIFY: &str = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings";
const SOUND: &str = "NOC_GLOBAL_SETTING_ALLOW_NOTIFICATION_SOUND";
const LOCKED: &str = "NOC_GLOBAL_SETTING_ALLOW_TOASTS_ABOVE_LOCK";
const CONSENT: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";
/// Programs that did not come from the Store share one switch.
const CLASSIC: &str = "NonPackaged";

/// Names of all programs in Start by their id.
fn names() -> HashMap<String, String> {
    let go = || -> Result<HashMap<String, String>> {
        unsafe {
            let text = |p: PWSTR| {
                let s = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0 as _));
                s
            };
            let folder: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None)?;
            let list: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
            let mut all = HashMap::new();
            loop {
                let mut one = [None];
                if list.Next(&mut one, None).is_err() {
                    break;
                }
                let [Some(i)] = one else { break };
                if let (Ok(id), Ok(name)) = (i.GetDisplayName(SIGDN_PARENTRELATIVEPARSING), i.GetDisplayName(SIGDN_NORMALDISPLAY)) {
                    all.insert(text(id).to_lowercase(), text(name));
                }
            }
            Ok(all)
        }
    };
    go().unwrap_or_default()
}

fn sub(k: &Key) -> Vec<String> {
    k.keys().map(|k| k.collect()).unwrap_or_default()
}

pub fn notify() -> Res<Value> {
    let flag = |path: &str, name: &str| CURRENT_USER.open(path).and_then(|k| k.get_u32(name)).unwrap_or(1) != 0;
    let mut apps: Vec<(String, String, bool)> = vec![];
    if let Ok(k) = CURRENT_USER.open(NOTIFY) {
        let names = names();
        for id in sub(&k) {
            // Without a name in Start it is a part of Windows or a program that is gone.
            let Some(name) = names.get(&id.to_lowercase()) else { continue };
            let on = k.open(&id).and_then(|a| a.get_u32("Enabled")).unwrap_or(1) != 0;
            apps.push((id, name.clone(), on));
        }
    }
    apps.sort_by_key(|a| a.1.to_lowercase());
    Ok(json!({
        "on": flag(PUSH, "ToastEnabled"), "sound": flag(NOTIFY, SOUND), "locked": flag(NOTIFY, LOCKED),
        "apps": apps.iter().map(|a| json!({ "id": a.0, "name": a.1, "on": a.2 })).collect::<Vec<_>>(),
    }))
}

pub fn set_notify(name: &str, v: &Value) -> Res<()> {
    let put = |path: &str, name: &str, on: bool| CURRENT_USER.create(path).and_then(|k| k.set_u32(name, on as u32)).map_err(say);
    match name {
        "on" => put(PUSH, "ToastEnabled", on(v)?),
        "sound" => put(NOTIFY, SOUND, on(v)?),
        "locked" => put(NOTIFY, LOCKED, on(v)?),
        "app" => {
            let (id, on) = one(v)?;
            // Only a program that Windows already has there.
            let k = CURRENT_USER.open(NOTIFY).map_err(say)?;
            if !sub(&k).iter().any(|s| s == id) {
                return Err("the program is gone".into());
            }
            put(&format!(r"{NOTIFY}\{id}"), "Enabled", on)
        }
        _ => Err("unknown setting".into()),
    }
}
fn one(v: &Value) -> Res<(&str, bool)> {
    Ok((v["id"].as_str().ok_or("invalid value")?, on(&v["on"])?))
}

fn allowed(k: &Key) -> bool {
    k.get_string("Value").map_or(true, |v| v != "Deny")
}
/// In use now: it has started and not stopped.
fn using(k: &Key) -> bool {
    let t = |name| k.get_u64(name).unwrap_or(0);
    t("LastUsedTimeStart") != 0 && t("LastUsedTimeStop") == 0
}

pub fn privacy() -> Res<Value> {
    let names = names();
    let mut out = json!({});
    for (name, part) in [("camera", "webcam"), ("mic", "microphone")] {
        let path = format!(r"{CONSENT}\{part}");
        let Ok(k) = CURRENT_USER.open(&path) else { continue };
        // An administrator can forbid it for everyone.
        let locked = LOCAL_MACHINE.open(&path).is_ok_and(|k| !allowed(&k));
        let mut apps: Vec<(String, String, bool, bool)> = vec![];
        for id in sub(&k).into_iter().filter(|i| i != CLASSIC) {
            let start = format!("{}!", id.to_lowercase());
            let (Some(name), Ok(a)) = (names.iter().find(|n| n.0.starts_with(&start)).map(|n| n.1.clone()), k.open(&id)) else { continue };
            apps.push((id, name, allowed(&a), using(&a)));
        }
        apps.sort_by_key(|a| a.1.to_lowercase());
        let classic = k.open(CLASSIC).ok();
        // Those are kept by their path, with # in place of \.
        let mut seen: Vec<(String, bool)> = classic.as_ref().map(|c| sub(c).into_iter().filter_map(|p| {
            let file = p.rsplit('#').next()?.to_string();
            Some((file.strip_suffix(".exe").unwrap_or(&file).to_string(), c.open(&p).is_ok_and(|k| using(&k))))
        }).collect()).unwrap_or_default();
        seen.sort_by_key(|a| (!a.1, a.0.to_lowercase()));
        seen.dedup_by(|a, b| a.0.eq_ignore_ascii_case(&b.0));
        out[name] = json!({
            "on": allowed(&k) && !locked, "locked": locked, "classic": classic.as_ref().is_none_or(allowed),
            "seen": seen.iter().map(|s| json!({ "name": s.0, "using": s.1 })).collect::<Vec<_>>(),
            "apps": apps.iter().map(|a| json!({ "id": a.0, "name": a.1, "on": a.2, "using": a.3 })).collect::<Vec<_>>(),
        });
    }
    Ok(out)
}

pub fn set_privacy(name: &str, v: &Value) -> Res<()> {
    let (what, part) = match name.split_once('_') {
        Some(("camera", what)) => (what, "webcam"),
        Some(("mic", what)) => (what, "microphone"),
        _ => return Err("unknown setting".into()),
    };
    let path = format!(r"{CONSENT}\{part}");
    let word = |on: bool| if on { "Allow" } else { "Deny" };
    let put = |path: &str, on: bool| CURRENT_USER.create(path).and_then(|k| k.set_string("Value", word(on))).map_err(say);
    match what {
        "on" => put(&path, on(v)?),
        "classic" => put(&format!(r"{path}\{CLASSIC}"), on(v)?),
        "app" => {
            let (id, on) = one(v)?;
            let k = CURRENT_USER.open(&path).map_err(say)?;
            if id == CLASSIC || !sub(&k).iter().any(|s| s == id) {
                return Err("the program is gone".into());
            }
            put(&format!(r"{path}\{id}"), on)
        }
        _ => Err("unknown setting".into()),
    }
}
