//! Puts the box over a picture of a desktop, for visual review.
use crate::{draw::*, field::Field, gfx::*, icons, lucide, surface::*, view, view::*};
use windows::core::Result;

const S: f32 = 1.5;

fn app_icon(n: usize) -> (u32, u32, Vec<u8>) {
    let c = [[0x35, 0x9c, 0xff], [0x30, 0xc4, 0x6a], [0xff, 0x7a, 0x3c], [0xc0, 0x5c, 0xf0], [0xf2, 0x48, 0x5c], [0x28, 0xb8, 0xc8], [0xf5, 0xb8, 0x2e], [0x5a, 0x62, 0x70]][n % 8];
    let mut px = vec![0u8; 96 * 96 * 4];
    for y in 0..96i32 {
        for x in 0..96i32 {
            let q = |v: i32| ((v - 48).abs() as f32 - 22.0).max(0.0);
            let a = (0.5 - (q(x).hypot(q(y)) - 22.0)).clamp(0.0, 1.0);
            let ring = ((x as f32 - 48.0).hypot(y as f32 - 48.0) - 15.0).abs() < 4.0;
            let i = ((y * 96 + x) * 4) as usize;
            for k in 0..3 {
                px[i + k] = (if ring { 255.0 } else { c[2 - k] as f32 } * a) as u8;
            }
            px[i + 3] = (a * 255.0) as u8;
        }
    }
    (96, 96, px)
}

pub fn run(dir: &str) -> Result<()> {
    unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED).ok()? };
    let program = |n: usize, s: &str| Item { name: s.into(), detail: "Aplikácia".into(), pic: Pic::Shell(n.to_string()), act: Do::Program(s.into()) };
    let page = |i, s: &str| Item { name: s.into(), detail: "Nastavenia".into(), pic: Pic::Line(i), act: Do::Page(s.into()) };
    let file = |n: usize, s: &str, d: &str| Item { name: s.into(), detail: d.into(), pic: Pic::Shell(n.to_string()), act: Do::File(s.into()) };
    let power = |i, s: &str, p| Item { name: s.into(), detail: "Počítač".into(), pic: Pic::Line(i), act: Do::Power(p) };
    let names = ["Discord", "Spotify", "Opera GX", "Prieskumník", "Visual Studio Code", "Razer Synapse", "Steam", "Terminál", "Kalkulačka", "WhatsApp", "Riot Client", "Poznámkový blok"];
    let home = Layout::home(
        true,
        names.iter().enumerate().map(|(n, s)| program(n, s)).collect(),
        vec![file(2, "Faktúra december 2026.pdf", "Dokumenty › Faktúry"), file(3, "prezentácia final.pptx", "Desktop"), file(5, "IMG_2041.jpg", "Pictures › Dovolenka")],
        (Item { name: "Všetky aplikácie".into(), detail: String::new(), pic: Pic::Line(lucide::LAYOUT_GRID), act: Do::All }, 152.0),
        vec![page(icons::SETTINGS, "Nastavenia Windowsu"), power(icons::LOCK, "Zamknúť", Power::Lock), power(lucide::MOON, "Uspať", Power::Sleep), power(icons::RESTART, "Reštartovať", Power::Restart), power(icons::POWER, "Vypnúť", Power::Off)],
    );
    let list = Layout::list(vec![
        ("", vec![program(1, "Spotify")]),
        ("Aplikácie", vec![program(3, "Sports Tracker")]),
        ("Nastavenia", vec![page(crate::icons::BATTERY, "Napájanie a spánok"), page(lucide::BLUETOOTH, "Bluetooth a zariadenia")]),
        ("Súbory", (0..4).map(|n| file(n, ["spolu.docx", "Správa o projekte s veľmi dlhým názvom, ktorý sa do riadka celkom určite nezmestí.docx", "sprievodca.pdf", "Správy"][n], "Dokumenty › Projekty")).collect()),
        ("Web", vec![Item { name: "sp".into(), detail: "Hľadať na webe".into(), pic: Pic::Line(icons::GLOBE), act: Do::Web("sp".into()) }]),
    ]);
    let mut none = Layout::default();
    none.body = 74.0;
    let row = |i, s: &str, d: &str, act| Item { name: s.into(), detail: d.into(), pic: Pic::Line(i), act };
    let clip = |n: u32, pic, s: &str, d: &str| Item { name: s.into(), detail: d.into(), pic, act: Do::Clip(n) };
    let clear = || (row(icons::TRASH, "Vymazať všetko", "", Do::ClearClips), 150.0);
    let clips = Layout::list(vec![(
        "História schránky",
        vec![
            clip(1, Pic::Line(icons::FILE), "Ahoj, posielam ti tie podklady k projektu", "Text · 132 znakov · pred chvíľou"),
            clip(2, Pic::Shell("clip:2".into()), "Obrázok", "1920 × 1080 · pred 4 min"),
            clip(3, Pic::Line(icons::LINK), "https://github.com/microsoft/PowerToys", "Odkaz · pred 12 min"),
            clip(4, Pic::Line(icons::FOLDER), "Faktúra december 2026.pdf + 2", "Súbory · pred 1 h"),
        ],
    )])
    .footer(clear(), vec![]);
    let place = |n: usize, s: &str| Item { name: s.into(), detail: String::new(), pic: Pic::Shell(n.to_string()), act: Do::Dir(s.into()) };
    let files = Layout::default()
        .tiles("Miesta", ["Plocha", "Stiahnuté", "Dokumenty", "Obrázky", "Hudba", "Videá"].iter().enumerate().map(|(n, s)| place(n, s)).collect())
        .rows("Disky", vec![row(icons::DRIVE, "Disk C:", "212 GB voľných z 931 GB", Do::Dir("C:".into())), row(icons::DRIVE, "Disk D:", "1,4 TB voľných z 1,8 TB", Do::Dir("D:".into()))])
        .end()
        .footer((row(icons::FOLDER, "Otvoriť Prieskumníka", "", Do::Up), 190.0), vec![]);
    let ring = |i, k, s: &str, d: &str| Item { name: s.into(), detail: d.into(), pic: Pic::Ring(i, k), act: Do::Link(s.into()) };
    let load = Layout::list(vec![("Výkon počítača", vec![ring(icons::CPU, 23, "Procesor", "23 %"), ring(icons::MEMORY, 61, "Pamäť", "19,5 GB použitých z 32 GB"), ring(icons::DRIVE, 93, "Disk C:", "61 GB voľných z 931 GB")])]).footer((row(icons::CPU, "Otvoriť Správcu úloh", "", Do::Up), 190.0), vec![]);
    let text = |s: &str| {
        let mut f = Field::default();
        f.insert(s);
        f
    };
    let last = home.cells.len() - 1;
    let still = Morph::default();
    let there = Morph::new(&still, 1.0, &home, 0.0, &clips, 0.0, 1.0);
    let found = Morph::new(&still, 1.0, &home, 0.0, &list, 0.0, 0.0);
    // Name, layout, text, selection, second button, asked once, glass, scrolled, way, chosen
    // button and the one under the pointer.
    let cases = [
        ("home", &home, text(""), None, false, false, true, 0.0, (&still, 1.0), None, None),
        ("off", &home, text(""), Some(last), false, true, true, 0.0, (&still, 1.0), None, Some(2)),
        ("results", &list, text("sp"), Some(0), false, false, true, 0.0, (&still, 1.0), None, None),
        ("scrolled", &list, text("sprava"), Some(5), true, false, false, 120.0, (&still, 1.0), None, None),
        ("nothing", &none, text("qwertz a ešte niečo veľmi dlhé, čo sa do poľa celkom určite nezmestí nijako"), None, false, false, true, 0.0, (&still, 1.0), None, None),
        ("clip", &clips, text(""), Some(1), false, false, true, 0.0, (&still, 1.0), Some(3), Some(3)),
        ("files", &files, text(""), Some(1), false, false, true, 0.0, (&still, 1.0), Some(1), None),
        ("load", &load, text(""), Some(0), false, false, true, 0.0, (&still, 1.0), None, None),
        ("way1", &clips, text(""), None, false, false, true, 0.0, (&there, 0.2), Some(3), None),
        ("way2", &clips, text(""), None, false, false, true, 0.0, (&there, 0.6), Some(3), None),
        ("found1", &list, text("sp"), None, false, false, true, 0.0, (&found, 0.2), None, None),
        ("found2", &list, text("sp"), None, false, false, true, 0.0, (&found, 0.6), None, None),
    ];
    for back in ["dark", "light"] {
        let (w, h, px) = decode_pixels(&std::fs::read(format!("{dir}/{back}.png")).expect("background"), None)?;
        let light = (back == "light") as u8 as f32;
        for (name, l, field, sel, side, armed, glass, scroll, way, tool, over) in &cases {
            let mut g = Gfx::new(Target::Offscreen, w, h)?;
            g.set_background(&px);
            let i = Ink::new(g, S);
            let mut tools = crate::controls::Feels::default();
            tools.step(0.0, false, (0..TOOLS).map(|n| (n, *tool == Some(n))), *over);
            let view = View { k: 1.0, x: MARGIN, y: MARGIN };
            let hint = match tool { Some(3) => "Hľadať v schránke", Some(_) => "Hľadať súbory a priečinky", _ => "Hľadať aplikácie, súbory…" };
            let empty = l.cells.is_empty().then_some("Nič sa nenašlo");
            let to = l.height(999.0);
            let tall = if way.1 < 1.0 { home.height(999.0) + (to - home.height(999.0)) * way.1 } else { to };
            let look = Look { sk: true, field, hint, caret: true, l, scroll: *scroll, sel: *sel, mark: (sel.map_or([0.0; 4], |s| l.cells[s].rect), sel.is_some() as u8 as f32), side: *side, armed: *armed, h: tall, most: 999.0, morph: way.0, fresh: way.1, empty, tools: &tools, over: *over, view };
            let li = if *glass { light } else { 0.0 };
            i.g.frame(consts(view::shape(1.0, tall, 1.0), S, *glass as u8 as f32, li), true, |_| {
                i.view(view);
                view::draw(&i, &look, li, &|p| {
                    let (w, h, px) = if p.starts_with("clip") { (160, 90, [180u8, 120, 60, 255].repeat(160 * 90)) } else { app_icon(p.parse().unwrap()) };
                    i.g.bitmap(w, h, &px).ok()
                })
            })?;
            let o = i.g.read_back()?;
            let mut f = format!("P6 {w} {h} 255\n").into_bytes();
            for (p, b) in o.chunks(4).zip(px.chunks(4)) {
                f.extend([2, 1, 0].map(|k| (p[k] as u32 + b[k] as u32 * (255 - p[3] as u32) / 255).min(255) as u8));
            }
            std::fs::write(format!("{dir}/out-{back}-{name}.ppm"), f).unwrap();
        }
    }
    Ok(())
}
