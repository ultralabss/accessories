//! Reads what `powercfg /requests` prints: who keeps the screen on or the PC from sleeping.

/// When Windows turns the screen off and goes to sleep by itself, in seconds. 0 means never.
#[derive(serde::Serialize, Clone, Copy, Debug, Default)]
pub struct Sleep {
    pub screen_after: u32,
    pub sleep_after: u32,
}
#[derive(serde::Serialize, Clone, PartialEq, Eq, Debug)]
pub struct Awake {
    /// `process`, `service` or `driver`.
    pub kind: &'static str,
    pub name: String,
    /// In the words of the program, often in English.
    pub why: String,
    pub screen: bool,
    pub sleep: bool,
}

/// The headings are the same in every language, the words between them are not. `None` when no heading is known.
pub fn read(out: &str) -> Option<Vec<Awake>> {
    let mut all: Vec<Awake> = vec![];
    let (mut heading, mut known, mut last) = ("", false, None);
    for line in out.lines().map(str::trim) {
        if let Some(h) = line.strip_suffix(':').filter(|h| h.len() > 3 && h.bytes().all(|b| b.is_ascii_uppercase())) {
            (heading, last) = (h, None);
            known |= matches!(h, "DISPLAY" | "SYSTEM");
            continue;
        }
        // The other sections do not keep the PC from sleeping.
        let (screen, sleep) = (heading == "DISPLAY", matches!(heading, "SYSTEM" | "AWAYMODE"));
        if line.is_empty() || !(screen || sleep) {
            continue;
        }
        if let Some((kind, rest)) = line.strip_prefix('[').and_then(|l| l.split_once(']')) {
            let kind = match kind {
                "PROCESS" => "process",
                "SERVICE" => "service",
                _ => "driver",
            };
            let name = name(kind, rest.trim());
            let i = all.iter().position(|a| a.kind == kind && a.name == name).unwrap_or_else(|| {
                all.push(Awake { kind, name, why: String::new(), screen: false, sleep: false });
                all.len() - 1
            });
            all[i].screen |= screen;
            all[i].sleep |= sleep;
            last = Some(i);
        } else if let Some(i) = last {
            let why = &mut all[i].why;
            if !why.contains(line) {
                *why = if why.is_empty() { line.into() } else { format!("{why} {line}") };
            }
        }
    }
    known.then_some(all)
}
fn name(kind: &str, s: &str) -> String {
    // `svchost.exe (name of the service)` and `Realtek Audio (HDAUDIO\FUNC_01...)`
    let (before, inside) = s.strip_suffix(')').and_then(|s| s.rsplit_once(" (")).unwrap_or((s, ""));
    match kind {
        "service" if !inside.is_empty() => inside,
        "driver" if inside.contains('\\') => before,
        "driver" => s,
        _ => s.rsplit('\\').next().unwrap_or(s),
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_powercfg() {
        let out = "DISPLAY:\r\n[PROCESS] \\Device\\HarddiskVolume3\\Program Files\\Google\\Chrome\\chrome.exe\r\nVideo Wake Lock\r\n\r\nSYSTEM:\r\n\
            [DRIVER] Realtek High Definition Audio (HDAUDIO\\FUNC_01&VEN_10EC\\4&1&0001)\r\nAn audio stream is currently in use.\r\n\
            [PROCESS] \\Device\\HarddiskVolume3\\Program Files\\Google\\Chrome\\chrome.exe\r\nPlaying audio\r\n\
            [SERVICE] \\Device\\HarddiskVolume3\\Windows\\System32\\svchost.exe (wuauserv)\r\n[DRIVER] Legacy Kernel Caller\r\n\r\n\
            AWAYMODE:\r\nNone.\r\n\r\nEXECUTION:\r\n[PROCESS] \\Device\\HarddiskVolume3\\Windows\\MoUsoCoreWorker.exe\r\nUSO Worker\r\n\r\nPERFBOOST:\r\nNone.\r\n";
        let all = read(out).unwrap();
        let short: Vec<_> = all.iter().map(|a| (a.kind, a.name.as_str(), a.why.as_str(), a.screen, a.sleep)).collect();
        assert_eq!(short, [
            ("process", "chrome.exe", "Video Wake Lock Playing audio", true, true),
            ("driver", "Realtek High Definition Audio", "An audio stream is currently in use.", false, true),
            ("service", "wuauserv", "", false, true),
            ("driver", "Legacy Kernel Caller", "", false, true),
        ]);
        assert_eq!(read("DISPLAY:\nŽiadne.\n\nSYSTEM:\nŽiadne.\n"), Some(vec![]));
        assert_eq!(read("Vyžaduje sa oprávnenie správcu: spustite"), None);
    }
}
