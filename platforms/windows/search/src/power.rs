//! The menu of the power button: sleep, restart, shut down. Restart held for a moment, or its
//! arrow, opens a second one beside it with times.
use super::t as t_;
use super::*;
use crate::{draw::Ink, plan, view::FIELD, view::FOOT};

/// How long Restart is held, and the times in minutes.
const HOLD: f32 = 1.0;
const TIMES: [u32; 6] = [5, 10, 15, 30, 60, 120];
const ROW: f32 = 38.0;
const EDGE: f32 = 6.0;
const WIDE: f32 = 218.0;
const SECOND: f32 = 168.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Row {
    /// Takes a planned restart back.
    Cancel,
    Sleep,
    Restart,
    Off,
    /// In so many minutes.
    In(u32),
}
pub struct Menu {
    pub show: Spring,
    more: Spring,
    sel: Option<Row>,
    /// The mouse went down on this row, then. Restart fills up meanwhile.
    held: Option<(Row, Instant)>,
    /// The pointer is on the arrow.
    arrow: bool,
    /// Right end over the button.
    right: f32,
}
impl Default for Menu {
    fn default() -> Menu {
        Menu { show: Spring::at(0.0), more: Spring::at(0.0), sel: None, held: None, arrow: false, right: 0.0 }
    }
}
fn first(planned: bool) -> Vec<Row> {
    let l = [Row::Cancel, Row::Sleep, Row::Restart, Row::Off];
    l[!planned as usize..].to_vec()
}
fn times() -> Vec<Row> {
    TIMES.map(Row::In).to_vec()
}
pub fn span(min: u32) -> String {
    let h = min / 60;
    match (min % 60, slovak()) {
        (0, true) if h > 0 => format!("{h} {}", match h { 1 => "hodinu", 2..=4 => "hodiny", _ => "hodín" }),
        (0, false) if h > 0 => format!("{h} {}", if h == 1 { "hour" } else { "hours" }),
        (_, true) => format!("{min} {}", match min { 1 => "minútu", 2..=4 => "minúty", _ => "minút" }),
        _ => format!("{min} {}", if min == 1 { "minute" } else { "minutes" }),
    }
}
fn clock(p: plan::Plan) -> String {
    let n = tools::now();
    // The seconds of the present minute count too.
    let m = (n[4] as u64 * 3600 + n[5] as u64 * 60 + n[6] as u64 + p.left() / 1000) / 60 % 1440;
    format!("{}:{:02}", m / 60, m % 60)
}
impl Menu {
    pub fn open(&self) -> bool {
        self.show.to > 0.0
    }
    fn deep(&self) -> bool {
        self.more.to > 0.0
    }
    pub fn shut(&mut self) {
        (self.show.to, self.more.to, self.held, self.sel) = (0.0, 0.0, None, None);
    }
    fn unfold(&mut self, on: bool) {
        self.more.to = on as u8 as f32;
    }
    /// Panels for a box of height `h`: the first menu and the second one.
    fn panels(&self, h: f32, planned: bool) -> ([f32; 4], [f32; 4]) {
        let tall = |n: usize| n as f32 * ROW + 2.0 * EDGE;
        let low = h - FOOT + 1.0;
        let a = tall(first(planned).len());
        let b = tall(TIMES.len());
        let x = self.right - WIDE;
        // Level with the row it belongs to, as far as the box allows.
        let y = (low - 2.0 * ROW - EDGE - b / 2.0 + ROW / 2.0).min(low - b).max(FIELD - 40.0);
        ([x, low - a, WIDE, a], [x - SECOND - 6.0, y, SECOND, b])
    }
    fn rows(&self, h: f32, planned: bool) -> Vec<(Row, [f32; 4])> {
        let (a, b) = self.panels(h, planned);
        let place = |p: [f32; 4], n: usize| [p[0] + EDGE, p[1] + EDGE + n as f32 * ROW, p[2] - 2.0 * EDGE, ROW];
        let mut l: Vec<_> = first(planned).into_iter().enumerate().map(|(n, r)| (r, place(a, n))).collect();
        if self.deep() {
            l.extend(times().into_iter().enumerate().map(|(n, r)| (r, place(b, n))));
        }
        l
    }
    fn at(&self, p: (f32, f32), h: f32, planned: bool) -> Option<(Row, bool)> {
        let hit = |r: &[f32; 4]| p.0 >= r[0] && p.0 < r[0] + r[2] && p.1 >= r[1] && p.1 < r[1] + r[3];
        self.rows(h, planned).into_iter().find(|(_, r)| hit(r)).map(|(k, r)| (k, k == Row::Restart && p.0 >= r[0] + r[2] - 38.0))
    }
    /// True while something moves.
    pub fn step(&mut self, dt: f32) -> bool {
        let mut busy = self.show.step(dt, 420.0, 32.0, 0.004);
        busy |= self.more.step(dt, 420.0, 32.0, 0.004);
        if let Some((Row::Restart, t)) = self.held {
            if t.elapsed().as_secs_f32() >= HOLD && !self.deep() {
                self.unfold(true);
            }
            busy |= !self.deep();
        }
        busy
    }

    pub fn draw(&self, i: &Ink, c: [f32; 3], light: f32, h: f32, planned: Option<plan::Plan>) {
        if self.show.x <= 0.004 {
            return;
        }
        let (a, b) = self.panels(h, planned.is_some());
        let g = &i.g;
        let panel = |r: [f32; 4], x: f32| {
            let back = 0.13 + 0.84 * light;
            // A soft shadow lifts it from what lies below.
            for n in 1..=5 {
                let d = n as f32 * 3.0;
                g.rrect([r[0] - d, r[1] - d + 3.0, r[2] + 2.0 * d, r[3] + 2.0 * d], 18.0 + d, [0.0; 3], 0.05 * x);
            }
            g.rrect(r, 18.0, [back, back, back + 0.015], 0.97 * x);
            g.rrect_line([r[0] + 0.5, r[1] + 0.5, r[2] - 1.0, r[3] - 1.0], 17.5, 1.0, c, 0.16 * x);
        };
        let row = |k: Row, r: [f32; 4], x: f32| {
            let on = self.sel == Some(k);
            if on {
                g.rrect(r, 12.0, c, (0.13 - 0.05 * light) * x);
            }
            let (icon, name, note) = match k {
                Row::Cancel => (icons::CROSS, t_("Zrušiť reštart", "Cancel the restart").to_string(), planned.map(clock).unwrap_or_default()),
                Row::Sleep => (lucide::MOON, t_("Spánok", "Sleep").into(), String::new()),
                Row::Restart => (icons::RESTART, t_("Reštartovať", "Restart").into(), String::new()),
                Row::Off => (icons::POWER, t_("Vypnúť", "Shut down").into(), String::new()),
                Row::In(m) => ("", format!("{} {}", t_("O", "In"), span(m)), String::new()),
            };
            let y = r[1] + r[3] / 2.0;
            let left = if icon.is_empty() { 14.0 } else { 40.0 };
            if let (Row::Restart, Some((Row::Restart, t)), false) = (k, self.held, self.deep()) {
                // Fills up while it is held, but not at a short click.
                let f = ((t.elapsed().as_secs_f32() - 0.15) / (HOLD - 0.15)).clamp(0.0, 1.0);
                if f > 0.0 {
                    g.rrect([r[0] + left, r[1] + r[3] - 6.0, (r[2] - left - 40.0) * f, 2.5], 1.25, draw::active(), x);
                }
            }
            if !icon.is_empty() {
                i.icon(icon, (r[0] + 20.0, y), 16.0, 1.8, c, 0.88 * x);
            }
            g.text(&name, [r[0] + left, r[1], r[2] - left - 10.0, r[3]], 13.5, 500, -1, c, 0.95 * x);
            if !note.is_empty() {
                g.text(&note, [r[0] + r[2] - 70.0, r[1], 58.0, r[3]], 12.0, 500, 1, c, 0.6 * x);
            }
            if k == Row::Restart {
                if on && self.arrow || self.deep() {
                    g.rrect([r[0] + r[2] - 34.0, y - 13.0, 28.0, 26.0], 9.0, c, 0.12 * x);
                }
                // It points to where the second menu is.
                i.icon(lucide::CHEVRON_LEFT, (r[0] + r[2] - 20.0, y), 14.0, 2.0, c, 0.75 * x);
            }
        };
        let x = self.show.x.clamp(0.0, 1.0);
        let up = 10.0 * (1.0 - x);
        panel([a[0], a[1] + up, a[2], a[3]], x);
        for (n, k) in first(planned.is_some()).into_iter().enumerate() {
            row(k, [a[0] + EDGE, a[1] + EDGE + n as f32 * ROW + up, a[2] - 2.0 * EDGE, ROW], x);
        }
        let x = self.more.x.clamp(0.0, 1.0) * x;
        if x > 0.004 {
            let from = 12.0 * (1.0 - x);
            panel([b[0] + from, b[1], b[2], b[3]], x);
            for (n, k) in times().into_iter().enumerate() {
                row(k, [b[0] + from + EDGE, b[1] + EDGE + n as f32 * ROW, b[2] - 2.0 * EDGE, ROW], x);
            }
        }
    }
    #[cfg(feature = "shots")]
    pub fn sample(deep: bool) -> Menu {
        Menu { show: Spring::at(1.0), more: Spring::at(deep as u8 as f32), sel: Some(if deep { Row::In(15) } else { Row::Restart }), right: view::W - 10.0, ..Default::default() }
    }
}

impl App {
    /// The buttons at the right end of the footer.
    pub fn power_buttons() -> Vec<Item> {
        vec![
            Item { name: t_("Nastavenia Windowsu", "Windows Settings").into(), detail: String::new(), pic: Pic::Line(icons::SETTINGS), act: Do::Page("ms-settings:".into()) },
            power_item(&power_items()[0]),
            Item { name: t_("Napájanie", "Power").into(), detail: String::new(), pic: Pic::Line(icons::POWER), act: Do::Leave },
        ]
    }
    /// Opens the menu, or closes it.
    pub fn leave(&mut self) {
        if self.menu.open() {
            return self.menu.shut();
        }
        let r = self.l.cells.iter().find(|c| c.item.act == Do::Leave).map_or([0.0; 4], |c| c.rect);
        self.menu = Menu { right: r[0] + r[2] + 4.0, show: self.menu.show, ..Default::default() };
        self.menu.show.to = 1.0;
        self.surf.dirty = true;
    }
    fn choose(&mut self, k: Row) {
        match k {
            Row::Cancel => {
                self.unplan();
                self.menu.shut();
                self.surf.dirty = true;
                return;
            }
            Row::Sleep => power(Power::Sleep),
            Row::Off => power(Power::Off),
            Row::Restart => power(Power::Restart),
            Row::In(m) => self.plan_restart(m),
        }
        self.close(true);
    }
    pub fn menu_key(&mut self, k: VIRTUAL_KEY, again: bool) {
        let (planned, m) = (self.plan.is_some(), &mut self.menu);
        let deep = matches!(m.sel, Some(Row::In(_)));
        let l = if deep { times() } else { first(planned) };
        let at = l.iter().position(|r| Some(*r) == m.sel);
        match k {
            VK_DOWN | VK_TAB => m.sel = Some(l[at.map_or(0, |n| (n + 1) % l.len())]),
            VK_UP => m.sel = Some(l[at.map_or(l.len() - 1, |n| (n + l.len() - 1) % l.len())]),
            VK_LEFT if m.sel == Some(Row::Restart) => {
                m.unfold(true);
                m.sel = Some(Row::In(TIMES[0]));
            }
            VK_RIGHT | VK_ESCAPE | VK_BACK if deep || m.deep() => {
                m.unfold(false);
                m.sel = Some(Row::Restart);
            }
            VK_ESCAPE | VK_BACK => m.shut(),
            // The key that opened it may still be down.
            VK_RETURN if !again => {
                if let Some(k) = m.sel {
                    return self.choose(k);
                }
            }
            _ => {}
        }
        self.surf.dirty = true;
    }
    pub fn menu_mouse(&mut self, m: u32, p: (f32, f32)) {
        let hit = self.menu.at(p, self.tall.x, self.plan.is_some());
        self.surf.dirty = true;
        match m {
            WM_MOUSEMOVE => {
                let Some((k, arrow)) = hit else { return };
                if self.menu.held.is_some_and(|h| h.0 != k) {
                    self.menu.held = None;
                }
                (self.menu.sel, self.menu.arrow) = (Some(k), arrow);
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => match hit {
                Some((k, arrow)) => {
                    (self.menu.sel, self.menu.arrow) = (Some(k), arrow);
                    // The arrow opens it at once.
                    if arrow { self.menu.unfold(!self.menu.deep()) } else { self.menu.held = Some((k, Instant::now())) }
                }
                None => self.menu.shut(),
            },
            WM_LBUTTONUP => {
                let was = self.menu.held.take();
                if let Some((k, false)) = hit {
                    let long = |t: Instant| k == Row::Restart && t.elapsed().as_secs_f32() >= HOLD;
                    // Let go over a time after holding counts too.
                    if was.is_some_and(|w| w.0 == k && !long(w.1)) || matches!(k, Row::In(_)) {
                        self.choose(k);
                    }
                }
            }
            WM_RBUTTONUP if hit.is_some_and(|h| h.0 == Row::Restart) => self.menu.unfold(true),
            _ => {}
        }
    }

    /// Restarts in so many minutes. Another plan gives way.
    pub fn plan_restart(&mut self, minutes: u32) {
        self.plan_at(plan::now() + minutes as u64 * 60_000);
    }
    fn plan_at(&mut self, due: u64) {
        match plan::write(due) {
            Ok(p) => self.plan = Some(p),
            Err(e) => log(&format!("planned restart: {e}")),
        }
        plan::tell(self.plan);
    }
    pub fn unplan(&mut self) {
        plan::remove();
        self.plan = None;
        plan::tell(None);
    }
    /// The island asks, cancels or puts it off.
    pub fn plan_asked(&mut self, what: usize) {
        match (what, self.plan) {
            (1, Some(_)) => self.unplan(),
            (2, Some(p)) => self.plan_at(p.due + 5 * 60_000),
            _ => plan::tell(self.plan),
        }
        self.surf.dirty = true;
    }
    /// Restarts when the time has come.
    pub fn plan_due(&mut self) {
        let Some(p) = self.plan.filter(|p| p.left() == 0) else { return };
        // Slept through, it is dropped.
        let late = p.late();
        self.unplan();
        log(if late { "planned restart: slept through, dropped" } else { "planned restart" });
        if !late {
            power(Power::Restart);
        }
    }
    pub fn plan_items(&self, q: &str) -> Vec<Item> {
        let mut l = vec![];
        if let Some(m) = plan::asked(q) {
            l.push(line(&format!("{} {}", t_("Reštartovať o", "Restart in"), span(m)), t_("Počítač", "Computer"), icons::RESTART, Do::RestartIn(m)));
        }
        if let Some(p) = self.plan.filter(|_| by_name(q, "Zrušiť naplánovaný reštart", "Cancel the planned restart").is_some()) {
            l.push(line(t_("Zrušiť naplánovaný reštart", "Cancel the planned restart"), &format!("{} {}", t_("Reštart o", "Restart at"), clock(p)), icons::CROSS, Do::KeepOn));
        }
        l
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_where_they_are_drawn() {
        let mut m = Menu { right: 660.0, show: Spring::at(1.0), ..Default::default() };
        let h = 400.0;
        assert_eq!((m.rows(h, false).len(), m.rows(h, true).len()), (3, 4));
        m.more = Spring::at(1.0);
        for planned in [false, true] {
            for (k, r) in m.rows(h, planned) {
                assert_eq!(m.at((r[0] + 5.0, r[1] + 5.0), h, planned), Some((k, false)));
                assert!(r[0] > 0.0 && r[1] > 0.0 && r[1] + r[3] <= h - FOOT);
            }
        }
        let r = m.rows(h, false)[1].1;
        assert_eq!(m.at((r[0] + r[2] - 5.0, r[1] + 5.0), h, false), Some((Row::Restart, true)));
        assert_eq!(m.at((5.0, 5.0), h, false), None);
    }
}
