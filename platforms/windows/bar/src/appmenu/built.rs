//! The menus we make ourselves: the one of the Windows logo, the one under the program's name, and
//! menus for programs that have none anybody could read. Those consist of keyboard shortcuts the
//! program knows anyway and of what can be done with any window.
use super::front::{Front, Kind};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

pub type Chord = &'static [VIRTUAL_KEY];

/// What a row does.
#[derive(Clone, PartialEq, Debug, Default)]
pub enum Do {
    #[default]
    None,
    /// Pressed one after the other in the program in front.
    Keys(&'static [Chord]),
    Open(String),
    /// Our settings window.
    Settings,
    /// The list for force quitting, beside the menu.
    Quit,
    /// Asks before the next one.
    Ask(Power),
    Power(Power),
    /// Back to where the menu was.
    Never,
    New,
    Where,
    Hide,
    HideOthers,
    CloseAll,
    CloseOne,
    Minimize,
    Zoom,
    Half(bool),
    Show(isize),
    /// A row in the program's own menu: the places on the way there.
    Theirs(Vec<usize>),
    /// The menu of a title that found no room in the line.
    Title(usize),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Power {
    Sleep,
    Restart,
    Off,
    Lock,
    LogOut,
}

/// A line of a menu; without a text it divides.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Row {
    pub text: String,
    /// On the right: a shortcut, or a word on the state.
    pub note: String,
    pub on: bool,
    pub off: bool,
    /// Something is wrong there.
    pub alarm: bool,
    pub sub: Vec<Row>,
    pub act: Do,
}
impl Row {
    pub fn new(text: &str, act: Do) -> Row {
        Row { text: text.into(), act, ..Default::default() }
    }
    pub fn line() -> Row {
        Row::default()
    }
    fn note(self, note: &str) -> Row {
        Row { note: note.into(), ..self }
    }
    pub fn words(text: &str) -> Row {
        Row { off: true, ..Row::new(text, Do::None) }
    }
    /// Opens something beside the menu.
    pub fn opens(&self) -> bool {
        !self.sub.is_empty() || matches!(self.act, Do::Quit | Do::Title(_))
    }
    pub fn chosen(&self) -> bool {
        !self.off && !self.text.is_empty()
    }
}

/// Titles in the line.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Of {
    File,
    Edit,
    View,
    Go,
    History,
    Window,
    /// Place in the program's own menu bar, and whether it is a menu rather than a button.
    Theirs(usize, bool),
}

/// The titles for a program whose own menu we do not have.
pub fn titles(kind: Kind, sk: bool) -> Vec<(String, Of)> {
    use Of::*;
    let list: &[Of] = match kind {
        Kind::Desk => &[File, Edit, View, Go],
        Kind::Files => &[File, Edit, View, Go, Window],
        Kind::Chrome | Kind::Firefox => &[File, Edit, View, History, Window],
        Kind::Code => &[File, Edit, View, Window],
        Kind::Web => &[Edit, View, Window],
        Kind::Terminal | Kind::Plain => &[Edit, Window],
        Kind::Bare => &[Window],
    };
    list.iter().map(|f| (title(*f, sk).to_string(), *f)).collect()
}
pub fn title(f: Of, sk: bool) -> &'static str {
    let t = |s, e| if sk { s } else { e };
    match f {
        File => t("Súbor", "File"),
        Edit => t("Upraviť", "Edit"),
        View => t("Zobraziť", "View"),
        Go => t("Prejsť", "Go"),
        History => t("História", "History"),
        Window => t("Okno", "Window"),
        Theirs(..) => "",
    }
}
use Of::*;
/// Whether a program's own title already stands for ours.
pub fn is_window(s: &str) -> bool {
    ["window", "windows", "okno", "okná", "fenster"].contains(&s.to_lowercase().as_str())
}

const CTRL: VIRTUAL_KEY = VK_CONTROL;
const SHIFT: VIRTUAL_KEY = VK_SHIFT;
const ALT: VIRTUAL_KEY = VK_MENU;

/// File Explorer has tabs since Windows 11 22H2.
fn tabs() -> bool {
    windows_version::OsVersion::current().build >= 22621
}

/// One of our own menus for the program in front.
pub fn menu(f: Of, front: &Front, sk: bool) -> Vec<Row> {
    let t = |s: &'static str, e: &'static str| if sk { s } else { e };
    let key = |s: &str, note: &str, k: &'static [Chord]| Row::new(s, Do::Keys(k)).note(note);
    let open = |s: &str, what: &str| Row::new(s, Do::Open(what.into()));
    let line = Row::line;
    match (f, front.kind) {
        (File, Kind::Files | Kind::Desk) => {
            let mut v = vec![open(t("Nové okno", "New window"), "explorer.exe")];
            if front.kind == Kind::Files {
                v[0] = key(t("Nové okno", "New window"), "Ctrl+N", &[&[CTRL, VK_N]]);
                if tabs() {
                    v.push(key(t("Nová karta", "New tab"), "Ctrl+T", &[&[CTRL, VK_T]]));
                }
            }
            v.push(key(t("Nový priečinok", "New folder"), "Ctrl+Shift+N", &[&[CTRL, SHIFT, VK_N]]));
            v.extend([line(), key(t("Premenovať", "Rename"), "F2", &[&[VK_F2]]), key(t("Vlastnosti", "Properties"), "Alt+Enter", &[&[ALT, VK_RETURN]])]);
            if front.kind == Kind::Files {
                let close = if tabs() { t("Zavrieť kartu", "Close tab") } else { t("Zavrieť okno", "Close window") };
                v.extend([line(), key(close, "Ctrl+W", &[&[CTRL, VK_W]])]);
            }
            v
        }
        (File, Kind::Chrome | Kind::Firefox) => vec![
            key(t("Nová karta", "New tab"), "Ctrl+T", &[&[CTRL, VK_T]]),
            key(t("Nové okno", "New window"), "Ctrl+N", &[&[CTRL, VK_N]]),
            if front.kind == Kind::Firefox { key(t("Nové súkromné okno", "New private window"), "Ctrl+Shift+P", &[&[CTRL, SHIFT, VK_P]]) } else { key(t("Nové súkromné okno", "New private window"), "Ctrl+Shift+N", &[&[CTRL, SHIFT, VK_N]]) },
            key(t("Otvoriť súbor…", "Open file…"), "Ctrl+O", &[&[CTRL, VK_O]]),
            line(),
            key(t("Uložiť stránku…", "Save page…"), "Ctrl+S", &[&[CTRL, VK_S]]),
            key(t("Tlačiť…", "Print…"), "Ctrl+P", &[&[CTRL, VK_P]]),
            line(),
            key(t("Zavrieť kartu", "Close tab"), "Ctrl+W", &[&[CTRL, VK_W]]),
        ],
        (File, _) => vec![
            key(t("Nový súbor", "New file"), "Ctrl+N", &[&[CTRL, VK_N]]),
            key(t("Nové okno", "New window"), "Ctrl+Shift+N", &[&[CTRL, SHIFT, VK_N]]),
            key(t("Otvoriť súbor…", "Open file…"), "Ctrl+O", &[&[CTRL, VK_O]]),
            line(),
            key(t("Uložiť", "Save"), "Ctrl+S", &[&[CTRL, VK_S]]),
            key(t("Uložiť ako…", "Save as…"), "Ctrl+Shift+S", &[&[CTRL, SHIFT, VK_S]]),
            line(),
            key(t("Zavrieť editor", "Close editor"), "Ctrl+W", &[&[CTRL, VK_W]]),
        ],
        // Ctrl+C would end the program that runs in there.
        (Edit, Kind::Terminal) => vec![
            key(t("Kopírovať", "Copy"), "Ctrl+Shift+C", &[&[CTRL, SHIFT, VK_C]]),
            key(t("Prilepiť", "Paste"), "Ctrl+Shift+V", &[&[CTRL, SHIFT, VK_V]]),
            line(),
            key(t("Vybrať všetko", "Select all"), "Ctrl+Shift+A", &[&[CTRL, SHIFT, VK_A]]),
            key(t("Hľadať…", "Find…"), "Ctrl+Shift+F", &[&[CTRL, SHIFT, VK_F]]),
        ],
        (Edit, k) => {
            let mut v = vec![
                key(t("Späť", "Undo"), "Ctrl+Z", &[&[CTRL, VK_Z]]),
                key(t("Znova", "Redo"), "Ctrl+Y", &[&[CTRL, VK_Y]]),
                line(),
                key(t("Vystrihnúť", "Cut"), "Ctrl+X", &[&[CTRL, VK_X]]),
                key(t("Kopírovať", "Copy"), "Ctrl+C", &[&[CTRL, VK_C]]),
                key(t("Prilepiť", "Paste"), "Ctrl+V", &[&[CTRL, VK_V]]),
                key(t("Vybrať všetko", "Select all"), "Ctrl+A", &[&[CTRL, VK_A]]),
            ];
            if k != Kind::Desk {
                v.extend([line(), key(t("Hľadať…", "Find…"), "Ctrl+F", &[&[CTRL, VK_F]])]);
            }
            v
        }
        (View, Kind::Files | Kind::Desk) => {
            let mut v = vec![
                key(t("Veľmi veľké ikony", "Extra large icons"), "Ctrl+Shift+1", &[&[CTRL, SHIFT, VK_1]]),
                key(t("Veľké ikony", "Large icons"), "Ctrl+Shift+2", &[&[CTRL, SHIFT, VK_2]]),
                key(t("Stredné ikony", "Medium icons"), "Ctrl+Shift+3", &[&[CTRL, SHIFT, VK_3]]),
                key(t("Malé ikony", "Small icons"), "Ctrl+Shift+4", &[&[CTRL, SHIFT, VK_4]]),
            ];
            if front.kind == Kind::Files {
                v.extend([key(t("Zoznam", "List"), "Ctrl+Shift+5", &[&[CTRL, SHIFT, VK_5]]), key(t("Podrobnosti", "Details"), "Ctrl+Shift+6", &[&[CTRL, SHIFT, VK_6]]), line(), key(t("Tabla s ukážkou", "Preview pane"), "Alt+P", &[&[ALT, VK_P]])]);
            }
            v.extend([line(), key(t("Obnoviť", "Refresh"), "F5", &[&[VK_F5]])]);
            v
        }
        (View, k) => {
            let mut v = vec![];
            if k == Kind::Code {
                v.extend([
                    key(t("Paleta príkazov…", "Command palette…"), "Ctrl+Shift+P", &[&[CTRL, SHIFT, VK_P]]),
                    line(),
                    key(t("Súbory", "Explorer"), "Ctrl+Shift+E", &[&[CTRL, SHIFT, VK_E]]),
                    key(t("Hľadať v súboroch", "Search in files"), "Ctrl+Shift+F", &[&[CTRL, SHIFT, VK_F]]),
                    key(t("Bočný panel", "Side bar"), "Ctrl+B", &[&[CTRL, VK_B]]),
                    line(),
                ]);
            }
            let browser = matches!(k, Kind::Chrome | Kind::Firefox);
            if browser {
                v.extend([key(t("Obnoviť stránku", "Reload"), "Ctrl+R", &[&[CTRL, VK_R]]), line()]);
            }
            v.extend([
                key(t("Priblížiť", "Zoom in"), "Ctrl++", if browser { &[&[CTRL, VK_ADD]] } else { &[&[CTRL, VK_OEM_PLUS]] }),
                key(t("Oddialiť", "Zoom out"), "Ctrl+-", if browser { &[&[CTRL, VK_SUBTRACT]] } else { &[&[CTRL, VK_OEM_MINUS]] }),
                key(t("Skutočná veľkosť", "Actual size"), "Ctrl+0", &[&[CTRL, VK_0]]),
            ]);
            if browser || k == Kind::Code {
                v.extend([line(), key(t("Celá obrazovka", "Full screen"), "F11", &[&[VK_F11]])]);
            }
            v
        }
        (Go, k) => {
            let mut v = vec![];
            if k == Kind::Files {
                v.extend([key(t("Dozadu", "Back"), "Alt+←", &[&[ALT, VK_LEFT]]), key(t("Dopredu", "Forward"), "Alt+→", &[&[ALT, VK_RIGHT]]), key(t("O úroveň vyššie", "Up"), "Alt+↑", &[&[ALT, VK_UP]]), line()]);
            }
            v.extend([
                open(t("Tento počítač", "This PC"), "shell:MyComputerFolder"),
                open(t("Domovský priečinok", "Home folder"), "shell:Profile"),
                open(t("Plocha", "Desktop"), "shell:Desktop"),
                open(t("Dokumenty", "Documents"), "shell:Personal"),
                open(t("Stiahnuté", "Downloads"), "shell:Downloads"),
                open(t("Obrázky", "Pictures"), "shell:My Pictures"),
                line(),
                open(t("Aplikácie", "Applications"), "shell:AppsFolder"),
                open(t("Sieť", "Network"), "shell:NetworkPlacesFolder"),
                open(t("Kôš", "Recycle Bin"), "shell:RecycleBinFolder"),
            ]);
            v
        }
        (History, _) => vec![
            key(t("Dozadu", "Back"), "Alt+←", &[&[ALT, VK_LEFT]]),
            key(t("Dopredu", "Forward"), "Alt+→", &[&[ALT, VK_RIGHT]]),
            line(),
            key(t("Obnoviť zavretú kartu", "Reopen closed tab"), "Ctrl+Shift+T", &[&[CTRL, SHIFT, VK_T]]),
            key(t("Celá história", "Show all history"), "Ctrl+H", &[&[CTRL, VK_H]]),
        ],
        (Window, _) => {
            let mut v = vec![
                Row::new(t("Minimalizovať", "Minimize"), Do::Minimize),
                Row::new(if front.zoomed() { t("Zmenšiť späť", "Restore") } else { t("Maximalizovať", "Maximize") }, Do::Zoom),
                line(),
                Row::new(t("Na ľavú polovicu", "Left half"), Do::Half(true)),
                Row::new(t("Na pravú polovicu", "Right half"), Do::Half(false)),
                line(),
                Row::new(t("Zavrieť okno", "Close window"), Do::CloseOne),
            ];
            if !front.windows.is_empty() {
                v.push(line());
            }
            v.extend(front.windows.iter().map(|h| {
                let s = crate::apps::title(*h);
                Row { on: *h == front.hwnd, ..Row::new(if s.is_empty() { "–" } else { &s }, Do::Show(*h)) }
            }));
            v
        }
        (Theirs(..), _) => vec![],
    }
}

/// Under the program's name.
pub fn app(front: &Front, sk: bool) -> Vec<Row> {
    let t = |s: &'static str, e: &'static str| if sk { s } else { e };
    let name = &front.name;
    if front.kind == Kind::Desk {
        return vec![Row::new(t("Otvoriť okno", "Open a window"), Do::Open("explorer.exe".into())), Row::line(), Row::new(t("Skryť všetky appky", "Hide all apps"), Do::HideOthers)];
    }
    let mut v = vec![];
    if !front.open.is_empty() {
        v.push(Row::new(t("Nové okno", "New window"), Do::New));
    }
    if !front.exe.is_empty() {
        v.push(Row::new(t("Zobraziť súbor programu", "Show the program's file"), Do::Where));
    }
    if !v.is_empty() {
        v.push(Row::line());
    }
    v.extend([
        Row::new(&format!("{} {name}", t("Skryť", "Hide")), Do::Hide),
        Row::new(t("Skryť ostatné", "Hide others"), Do::HideOthers),
        Row::line(),
        Row::new(&format!("{} {name}", t("Ukončiť", "Quit")), Do::CloseAll),
    ]);
    v
}

/// Under the Windows logo. `frozen` programs do not answer.
pub fn system(user: &str, frozen: usize, sk: bool) -> Vec<Row> {
    let t = |s: &'static str, e: &'static str| if sk { s } else { e };
    let open = |s: &str, what: &str| Row::new(s, Do::Open(what.into()));
    let note = match (frozen, sk) {
        (0, _) => String::new(),
        (n, true) => format!("{n} neodpovedá"),
        (n, false) => format!("{n} not responding"),
    };
    vec![
        open(t("O tomto počítači", "About This PC"), "ms-settings:about"),
        Row::line(),
        open(t("Nastavenia Windowsu", "Windows Settings"), "ms-settings:"),
        Row::new(t("Nastavenia Ultra Accessories", "Ultra Accessories Settings"), Do::Settings),
        open("Store", "ms-windows-store:"),
        Row::line(),
        Row { note, alarm: frozen > 0, ..Row::new(t("Vynútiť ukončenie", "Force Quit"), Do::Quit) },
        Row::line(),
        Row::new(t("Uspať", "Sleep"), Do::Power(Power::Sleep)),
        Row::new(t("Reštartovať…", "Restart…"), Do::Ask(Power::Restart)),
        Row::new(t("Vypnúť…", "Shut Down…"), Do::Ask(Power::Off)),
        Row::line(),
        Row::new(t("Zamknúť počítač", "Lock this PC"), Do::Power(Power::Lock)),
        Row::new(&format!("{} {user}…", t("Odhlásiť", "Log Out")), Do::Ask(Power::LogOut)),
    ]
}
/// What comes before anything that ends all programs.
pub fn sure(p: Power, sk: bool) -> Vec<Row> {
    let t = |s: &'static str, e: &'static str| if sk { s } else { e };
    let (ask, yes) = match p {
        Power::Restart => (t("Reštartovať počítač?", "Restart this PC?"), t("Reštartovať", "Restart")),
        Power::LogOut => (t("Odhlásiť sa?", "Log out?"), t("Odhlásiť", "Log Out")),
        _ => (t("Vypnúť počítač?", "Shut down this PC?"), t("Vypnúť", "Shut Down")),
    };
    vec![
        Row::words(ask),
        Row::words(t("Neuložená práca sa môže stratiť.", "Unsaved work may be lost.")),
        Row::line(),
        Row { alarm: true, ..Row::new(yes, Do::Power(p)) },
        Row::new(t("Zrušiť", "Cancel"), Do::Never),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_title_has_a_menu() {
        for kind in [Kind::Desk, Kind::Files, Kind::Chrome, Kind::Firefox, Kind::Code, Kind::Web, Kind::Terminal, Kind::Plain, Kind::Bare] {
            let front = Front { kind, name: "X".into(), ..Default::default() };
            for sk in [true, false] {
                for (s, f) in titles(kind, sk) {
                    let m = menu(f, &front, sk);
                    assert!(!s.is_empty() && m.iter().any(|r| r.chosen()), "{kind:?} {s}");
                    // No line at an end, and never two of them.
                    assert!(!m[0].text.is_empty() && !m.last().unwrap().text.is_empty());
                    assert!(m.windows(2).all(|w| !(w[0].text.is_empty() && w[1].text.is_empty())));
                }
            }
        }
        // Copying in a terminal must not break what runs in it.
        let front = Front { kind: Kind::Terminal, ..Default::default() };
        assert!(!menu(Edit, &front, true).iter().any(|r| r.act == Do::Keys(&[&[VK_CONTROL, VK_C]])));
        // Nothing is typed into a program with administrator rights or a game.
        assert!(titles(Kind::Bare, true).iter().all(|t| t.1 == Window));
    }

    #[test]
    fn what_ends_programs_asks_first() {
        for r in system("Fero", 0, true) {
            assert!(!matches!(r.act, Do::Power(Power::Off | Power::Restart | Power::LogOut)));
            if let Do::Ask(p) = r.act {
                assert!(sure(p, true).iter().any(|r| r.act == Do::Power(p)) && sure(p, false).iter().any(|r| r.act == Do::Never));
            }
        }
        assert!(system("Fero", 2, false).iter().any(|r| r.act == Do::Quit && r.note == "2 not responding"));
    }
}
