//! Which program is in front, what kind it is and what may be done with it.
use crate::{
    apps::Apps,
    traymenu::{self, Reach},
};
use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

/// Which menus fit a program that shows none of its own.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Kind {
    /// The desktop itself.
    Desk,
    /// A window of the Explorer.
    Files,
    /// Browsers made of Chromium.
    Chrome,
    Firefox,
    /// Visual Studio Code and its relatives.
    Code,
    /// Programs made of web pages, such as Discord.
    Web,
    Terminal,
    #[default]
    Plain,
    /// Only its window is touched: games, and programs with administrator rights.
    Bare,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Front {
    pub hwnd: isize,
    pub pid: u32,
    pub name: String,
    /// Starts the program, see `apps::App`.
    pub open: String,
    pub exe: String,
    pub windows: Vec<isize>,
    pub kind: Kind,
    pub class: String,
}

/// What the shell and we ourselves put in front without being a program one works in.
fn passes(class: &str, exe: &str) -> bool {
    class.starts_with("Ultra")
        || matches!(class, "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "XamlExplorerHostIslandWindow" | "MultitaskingViewFrame" | "TaskSwitcherWnd" | "ForegroundStaging" | "NotifyIconOverflowWindow" | "TopLevelWindowForOverflowXamlIsland" | "ControlCenterWindow" | "#32768" | "#32769")
        || ["startmenuexperiencehost.exe", "searchhost.exe", "searchapp.exe", "shellexperiencehost.exe", "textinputhost.exe", "lockapp.exe", "shellhost.exe", "consent.exe"].iter().any(|e| exe.ends_with(e))
}

pub fn kind(class: &str, exe: &str, bare: bool) -> Kind {
    let file = exe.rsplit('\\').next().unwrap_or("");
    let is = |l: &[&str]| l.contains(&file.trim_end_matches(".exe"));
    if matches!(class, "Progman" | "WorkerW") {
        Kind::Desk
    } else if bare {
        Kind::Bare
    } else if matches!(class, "CabinetWClass" | "ExploreWClass") {
        Kind::Files
    } else if matches!(class, "CASCADIA_HOSTING_WINDOW_CLASS" | "ConsoleWindowClass" | "mintty" | "VirtualConsoleClass") || is(&["alacritty", "wezterm-gui", "putty", "kitty"]) {
        Kind::Terminal
    } else if class == "MozillaWindowClass" {
        // The mail program shares the class but not the shortcuts.
        if is(&["firefox", "librewolf", "waterfox", "zen", "floorp"]) { Kind::Firefox } else { Kind::Plain }
    } else if class.starts_with("Chrome_WidgetWin_") {
        if is(&["chrome", "msedge", "brave", "opera", "vivaldi", "chromium", "arc", "thorium"]) {
            Kind::Chrome
        } else if is(&["code", "code - insiders", "cursor", "vscodium", "windsurf", "antigravity"]) {
            Kind::Code
        } else {
            Kind::Web
        }
    } else {
        Kind::Plain
    }
}

impl Front {
    /// The program a window belongs to; `None` for what does not count as one.
    pub fn of(h: HWND, apps: &Apps, sk: bool) -> Option<Front> {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
        if h.is_invalid() || pid == 0 {
            return None;
        }
        let class = crate::class(h);
        let file = traymenu::file_of(pid);
        if passes(&class, &file) {
            return None;
        }
        // A dialog belongs to its window.
        let top = unsafe { GetAncestor(h, GA_ROOTOWNER) };
        let of = |h: HWND| apps.list.iter().find(|a| a.windows.contains(&(h.0 as isize)));
        let (hwnd, app) = match (of(h), of(top)) {
            (Some(a), _) => (h, Some(a)),
            (_, Some(a)) => (top, Some(a)),
            _ => (h, apps.list.iter().find(|a| a.windows.iter().any(|w| pid_of(*w) == pid))),
        };
        let class = if hwnd == h { class } else { crate::class(hwnd) };
        let bare = !matches!(traymenu::reach(pid, file.rsplit('\\').next().unwrap_or("")), Reach::Free);
        let mut kind = kind(&class, &file, bare);
        // Our own settings are a web page too, though their window does not say so.
        if kind == Kind::Plain && ours(&file) {
            kind = Kind::Web;
        }
        let files = if sk { "Prieskumník" } else { "File Explorer" };
        let name = match (kind, app) {
            (Kind::Desk | Kind::Files, _) => files.to_string(),
            // Our file manager, which stands at the Explorer's icon.
            (Kind::Web, Some(a)) if a.is_explorer() => if sk { "Súbory" } else { "Files" }.to_string(),
            (_, Some(a)) if !a.name.is_empty() => a.name.clone(),
            _ => nice(&file),
        };
        Some(Front {
            hwnd: hwnd.0 as isize,
            pid,
            name: name.trim_end_matches(".exe").chars().take(40).collect(),
            open: app.map_or(String::new(), |a| a.open.clone()),
            // One process stands for all apps from the Store, its file says nothing.
            exe: if file.contains('\\') && !file.ends_with("\\applicationframehost.exe") { file } else { String::new() },
            windows: app.map_or(vec![], |a| a.windows.iter().take(9).copied().collect()),
            kind,
            class,
        })
    }
    pub fn zoomed(&self) -> bool {
        unsafe { IsZoomed(HWND(self.hwnd as _)) }.as_bool()
    }
    /// Whether it is worth looking for a menu bar through UI Automation. Web pages would build
    /// their whole interface for screen readers because of the question, and stay slower for it.
    pub fn automation(&self) -> bool {
        self.kind == Kind::Plain && !self.exe.is_empty() && !matches!(self.class.as_str(), "MozillaWindowClass" | "OpusApp" | "XLMAIN" | "PPTFrameClass" | "rctrl_renwnd32" | "UnrealWindow" | "UnityWndClass" | "SDL_app" | "GLFW30" | "SunAwtFrame" | "Valve001")
    }
    /// Whether anything may be asked of it at all.
    pub fn may_read(&self) -> bool {
        !matches!(self.kind, Kind::Bare | Kind::Desk | Kind::Files | Kind::Chrome | Kind::Firefox | Kind::Terminal)
    }
}
/// Whether a file (in small letters) is this very program.
fn ours(file: &str) -> bool {
    std::env::current_exe().is_ok_and(|p| p.to_string_lossy().trim_start_matches(r"\\?\").to_lowercase() == file)
}
pub fn pid_of(h: isize) -> u32 {
    let mut p = 0;
    unsafe { GetWindowThreadProcessId(HWND(h as _), Some(&mut p)) };
    p
}
/// `c:\x\some app.exe` as a name.
pub fn nice(file: &str) -> String {
    let s = file.rsplit('\\').next().unwrap_or("").trim_end_matches(".exe");
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds() {
        for (class, exe, want) in [
            ("Progman", r"c:\windows\explorer.exe", Kind::Desk),
            ("CabinetWClass", r"c:\windows\explorer.exe", Kind::Files),
            ("Chrome_WidgetWin_1", r"c:\program files\google\chrome\application\chrome.exe", Kind::Chrome),
            ("Chrome_WidgetWin_1", r"c:\u\discord\app-1.0.9\discord.exe", Kind::Web),
            ("Chrome_WidgetWin_1", r"c:\u\code\code.exe", Kind::Code),
            ("MozillaWindowClass", r"c:\p\thunderbird.exe", Kind::Plain),
            ("ConsoleWindowClass", r"c:\windows\system32\cmd.exe", Kind::Terminal),
            ("Notepad", r"c:\windows\notepad.exe", Kind::Plain),
        ] {
            assert_eq!(kind(class, exe, false), want, "{exe}");
        }
        assert_eq!(kind("Chrome_WidgetWin_1", r"c:\x\razer.exe", true), Kind::Bare);
        assert_eq!(kind("Progman", "", true), Kind::Desk);
        assert!(passes("UltraSearch", "") && passes("X", r"c:\windows\systemapps\searchhost.exe") && !passes("Notepad", r"c:\windows\notepad.exe"));
        assert_eq!(nice(r"c:\x\some app.exe"), "Some app");
    }

    #[test]
    fn our_own_file() {
        let me = std::env::current_exe().unwrap().to_string_lossy().trim_start_matches(r"\\?\").to_lowercase();
        assert!(ours(&me) && !ours("") && !ours(r"c:\windows\notepad.exe"));
    }

    #[test]
    fn web_pages_are_not_asked() {
        let f = |kind, class: &str| Front { kind, class: class.into(), exe: "x".into(), ..Default::default() };
        assert!(!f(Kind::Web, "Chrome_WidgetWin_1").automation() && !f(Kind::Bare, "X").automation());
        assert!(!f(Kind::Bare, "X").may_read() && f(Kind::Plain, "Notepad").automation());
    }
}
