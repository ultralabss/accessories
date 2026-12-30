//! Puts the window over a picture of a desktop, for visual review.
use crate::{controls::Feels, draw::*, engine::{Kind, Stage}, gfx::*, surface::consts, view::*};
use windows::core::Result;

const S: f32 = 2.0;

pub fn run(dir: &str) -> Result<()> {
    unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED).ok()? };
    let mb = 1u64 << 20;
    let peer = |id, name: &str, kind, stage: Option<Stage>, share| Peer { id, name: name.into(), kind, own: id == 3, stage, share };
    let near = |files: Option<(&str, usize)>, peers, late| Page::Near { on: true, me: "Herny-PC".into(), files: files.map(|f| (f.0.into(), f.1)), peers, late };
    let some = || vec![peer(1, "MacBook", Kind::Mac, Some(Stage::Moving), 0.43), peer(2, "iPhone", Kind::Phone, None, 0.0), peer(3, "Notebook", Kind::Laptop, None, 0.0)];
    let card = |stage: Stage, name: &str| Page::Card { job: Card { id: 1, incoming: true, peer: name.into(), kind: Kind::Desktop, first: "Dovolenka 2026.mov".into(), count: 3, total: 482 * mb, done: 207 * mb, stage, own: name == "Notebook" }, rate: 58 * mb };
    let q = qrcodegen::QrCode::encode_text("http://192.168.1.24:51234/#0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef", qrcodegen::QrCodeEcc::Medium).unwrap();
    let n = q.size();
    let code = Code::Ready(n as usize, (0..n * n).map(|i| q.get_module(i % n, i / n)).collect());
    let mut many = some();
    many.extend([peer(4, "Obývačka", Kind::Desktop, Some(Stage::Done), 1.0), peer(5, "Pixel 9", Kind::Phone, Some(Stage::Refused), 0.0)]);
    let cases = [
        ("1-search", near(None, vec![], false), true),
        ("2-near", near(Some(("Dovolenka 2026.mov", 3)), some(), false), true),
        ("3-many", near(None, many, false), true),
        ("4-ask", card(Stage::Ask, "Obývačka"), true),
        ("5-move", card(Stage::Moving, "Obývačka"), true),
        ("6-done", card(Stage::Done, "Obývačka"), true),
        ("7-fail", card(Stage::Failed("gone"), "Obývačka"), true),
        ("8-own", card(Stage::Ask, "Notebook"), true),
        ("9-qr", Page::Phone { code, files: 3, state: None }, true),
        ("a-off", Page::Near { on: false, me: "Herny-PC".into(), files: None, peers: vec![], late: false }, true),
        ("c-add", Page::Add { trusted: vec![(1, "Notebook".into(), Kind::Laptop), (2, "Obývačka".into(), Kind::Desktop)] }, true),
        ("d-enter", Page::Enter { digits: ['4', '0', '7', '0', '0', '0'], count: 3, state: Try::Write }, true),
        ("e-nobody", Page::Enter { digits: ['4', '0', '7', '1', '9', '2'], count: 6, state: Try::Nobody }, true),
        ("f-mine", Page::Mine { digits: ['4', '0', '7', '1', '9', '2'], left: Some(83) }, true),
        ("g-expired", Page::Mine { digits: ['4', '0', '7', '1', '9', '2'], left: None }, true),
        ("h-added", Page::Added { name: "Notebook".into(), kind: Kind::Laptop }, true),
        ("b-late", near(None, vec![], true), false),
    ];
    for back in ["dark", "light"] {
        let (w, h, px) = decode_pixels(&std::fs::read(format!("{dir}/{back}.png")).expect("background"), None)?;
        let light = (back == "light") as u8 as f32;
        for (name, p, sk) in &cases {
            let mut g = Gfx::new(Target::Offscreen, w, h)?;
            g.set_background(&px);
            let i = Ink::new(g, S);
            let mut feels = Feels::default();
            feels.step(0.0, true, p.buttons(0.0).into_iter().map(|b| (b.0, b.0 == Button::Visible && name != &"a-off")).chain(p.fields()), if name == &"2-near" { Some(Button::Device(2)) } else { (name == &"c-add").then_some(Button::Enter) });
            let view = View { k: 1.0, x: MARGIN, y: MARGIN };
            let m = Motion { time: 5.0, bar: if let Page::Card { job, .. } = p { job.share() } else { 0.69 }, row: 0.0, at: if let Page::Enter { count, .. } = p { *count as f32 } else { 0.0 }, shake: 0.0 };
            i.g.frame(consts(shape(1.0, p.height(), 1.0), S, 1.0, light), true, |_| {
                i.view(view);
                draw(&i, p, *sk, light, m, &feels, view, 1.0);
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
