//! The line and its menus over a picture of a desktop, for visual review.
use super::{
    built::{self, Do, Of, Row},
    front::{Front, Kind},
    line::{self, Spot},
    list::{Body, Bubble, Hit, Quit},
    quit::Proc,
};
use crate::{
    bar::{fg, LINE},
    controls::Feels,
    draw::*,
    shots::{app_icon, Desk},
    surface::Shape,
};
use std::sync::Arc;
use windows::{core::Result, Win32::Foundation::*};

fn bubble(d: &Desk, body: Body, q: &mut Quit, at: (f32, f32), side: Option<f32>, light: f32, hot: Option<(f32, f32)>) -> Result<Bubble> {
    let mut b = Bubble::new(HWND::default(), HWND::default());
    b.surface = d.surface([0.0, 0.0, 1100.0, 620.0], light)?;
    b.open_at(body, q, at, side);
    if let Some(p) = hot {
        (b.pointer, b.inside) = (p, true);
    }
    b.step(0.0, true, q);
    Ok(b)
}
pub fn run(dir: &str) -> Result<()> {
    unsafe { windows::Win32::System::Ole::OleInitialize(None)? };
    if let Some(c) = std::env::var("ULTRA_TEST_ACCENT").ok().and_then(|v| u32::from_str_radix(&v, 16).ok()) {
        set_accent([(c >> 16) as u8, (c >> 8) as u8, c as u8]);
    }
    let front = |name: &str, kind| Front { hwnd: 1, name: name.into(), kind, open: "x".into(), exe: "c:\\x.exe".into(), windows: vec![1], ..Default::default() };
    let p = |key: usize, name: &str, mb: u64, n: usize, frozen, heavy| Proc { key: key as u64, name: name.into(), exe: name.to_lowercase(), pids: vec![1; n], mem: mb << 20, frozen, heavy, app: true, icon: Some(Arc::new(app_icon(key))) };
    let list = vec![p(4, "Photoshop", 1210, 1, true, false), p(0, "Opera", 4720, 24, false, true), p(1, "Discord", 612, 6, false, false), p(2, "Spotify", 388, 5, false, false), p(3, "Prieskumník", 176, 1, false, false), p(5, "Poznámkový blok", 41, 1, false, false)];
    for back in ["dark", "light"] {
        let l = (back == "light") as u8 as f32;
        for (n, (name, kind, attached, open)) in [("Discord", Kind::Web, false, Spot::Logo), ("Opera", Kind::Chrome, true, Spot::Title(0)), ("Prieskumník", Kind::Files, false, Spot::Name), ("Notepad++", Kind::Plain, false, Spot::More)].into_iter().enumerate() {
            let mut d = Desk::open(dir, back)?;
            let f = front(name, kind);
            let mut titles: Vec<(String, Of)> = built::titles(kind, true);
            if n == 3 {
                titles = ["Súbor", "Upraviť", "Hľadať", "Zobraziť", "Kódovanie", "Jazyk", "Nastavenia", "Nástroje", "Makro", "Spustiť", "Doplnky", "Okno", "?"].iter().map(|s| (s.to_string(), Of::Theirs(0, true))).collect();
            }
            let s = d.surface([0.0, 0.0, 640.0, 64.0], l)?;
            let ink = s.ink.as_ref().unwrap();
            let names: Vec<String> = titles.iter().map(|t| t.0.clone()).collect();
            let w: Vec<f32> = names.iter().map(|t| ink.g.text_width(t, 12.5, 500)).collect();
            let line = line::layout(ink.g.text_width(name, 13.0, 700), &w, 560.0);
            let y = if attached { 0.0 } else { 8.0 };
            s.frame(Shape { rect: [8.0, y, line.len, LINE], r: 16.0, attached, alpha: 1.0, tint: 0.35 }, 1.0, true, |i, light| {
                i.view(View::NONE);
                line.draw(i, y, 8.0, name, &names, &Feels::default(), Some(open), fg(light), 1.0, 1.0);
            })?;
            d.put(&s)?;
            let rows = match open {
                Spot::Logo => built::system("Fiuipko", 1, true),
                Spot::Name => built::app(&f, true),
                Spot::Title(t) => built::menu(titles[t].1, &f, true),
                Spot::More => names.iter().enumerate().skip(line.hidden()).map(|(n, s)| Row::new(s, Do::Title(n))).collect(),
            };
            let at = (8.0 + line.place(open).unwrap().0, y + LINE + 6.0);
            let mut q = Quit::new(true);
            q.take(list.clone(), false);
            let row = rows.iter().position(|r| r.act == Do::Quit).unwrap_or(1);
            let hot = (20.0, 7.0 + rows[..row].iter().map(|r| if r.text.is_empty() { 9.0 } else { 28.0 }).sum::<f32>() + 10.0);
            let m = bubble(&d, Body::Menu(rows), &mut q, at, None, l, Some(hot))?;
            m.draw(&q, 1.0, true)?;
            d.put(&m.surface)?;
            if n == 0 {
                let r = m.target();
                q.ask(Some(1));
                let side = bubble(&d, Body::Quit, &mut q, (r[0] + r[2] + 6.0, m.row_top(row) - 7.0), Some(r[0] - 6.0), l, Some((300.0, 92.0 + 42.0 + 18.0)))?;
                assert_eq!(side.hot(&q).map(|h| h.0), Some(Hit::Kill(0)));
                side.draw(&q, 1.0, true)?;
                d.put(&side.surface)?;
                // The question, further right.
                let mut q = Quit::new(true);
                q.take(vec![], false);
                q.tab(true);
                q.field.insert("xyz");
                q.typing = true;
                q.again();
                let none = bubble(&d, Body::Quit, &mut q, (r[0] + r[2] + 360.0, 60.0), None, l, None)?;
                none.draw(&q, 1.0, true)?;
                d.put(&none.surface)?;
            } else if n == 2 {
                let b = bubble(&d, Body::Menu(built::sure(built::Power::Off, true)), &mut q, (420.0, 60.0), None, l, None)?;
                b.draw(&q, 1.0, true)?;
                d.put(&b.surface)?;
            }
            d.save(&format!("{dir}/menu-{back}-{n}.ppm"));
        }
    }
    Ok(())
}
