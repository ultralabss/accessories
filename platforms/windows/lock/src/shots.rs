//! Puts the panel over a picture of a desktop, for visual review, and locks a program for a test.
use crate::{controls::Feels, draw::*, field::Field, gfx::*, model, store::*, surface::consts, view::*};
use windows::core::Result;

const S: f32 = 2.0;

/// Locks one program with the PIN 2580.
pub fn lock(exe: &str) -> i32 {
    let app = Locked { key: model::key(None, exe).expect("exe"), name: "Skúšobná appka".into(), source: exe.into() };
    Store::default().save().unwrap();
    Store::change(|s| (s.apps, s.pin, s.again) = (vec![app], Pin::new("2580").ok(), model::Again::Close)).is_err() as i32
}

pub fn run(dir: &str) -> Result<()> {
    unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED).ok()? };
    let open = || What::Open("Discord".into());
    let pin = Stage::Pin { wrong: false, busy: false, wait: 0, hello: false, gone: None };
    let cases = [
        ("1-pin", open(), pin, "258", true),
        ("2-wrong", open(), Stage::Pin { wrong: true, busy: false, wait: 0, hello: true, gone: None }, "", true),
        ("3-wait", open(), Stage::Pin { wrong: true, busy: false, wait: 27, hello: false, gone: None }, "", true),
        ("4-hello", open(), Stage::Hello { busy: false, pin: true, failed: false, first: false }, "", true),
        ("5-failed", What::Change, Stage::Hello { busy: false, pin: false, failed: true, first: false }, "", true),
        ("6-new", What::Begin, Stage::New { short: false }, "2580", true),
        ("7-forgot", open(), Stage::Forgot, "", true),
        ("8-en", open(), Stage::Forgot, "", false),
        ("9-en", What::Change, Stage::Pin { wrong: false, busy: false, wait: 0, hello: false, gone: Some(42) }, "25", false),
    ];
    let icon = std::fs::read(format!("{dir}/icon.png")).ok().and_then(|b| decode_pixels(&b, None).ok());
    for back in ["dark", "light"] {
        let (w, h, px) = decode_pixels(&std::fs::read(format!("{dir}/{back}.png")).expect("background"), None)?;
        let light = (back == "light") as u8 as f32;
        for (name, what, s, typed, sk) in &cases {
            let mut g = Gfx::new(Target::Offscreen, w, h)?;
            g.set_background(&px);
            let i = Ink::new(g, S);
            let mut feels = Feels::default();
            feels.step(0.0, false, s.buttons().into_iter().map(|b| (b.0, false)), None);
            let view = View { k: 1.0, x: MARGIN, y: MARGIN };
            let mut field = Field::new(typed);
            field.secret = true;
            let pic = icon.as_ref().filter(|_| matches!(what, What::Open(_))).and_then(|(w, h, px)| i.g.bitmap(*w, *h, px).ok());
            i.g.frame(consts(shape(1.0, s.height(), 1.0, 0.0), S, 1.0, light), true, |_| {
                i.view(view);
                draw(&i, Paint { what, stage: *s, sk: *sk, light, feels: &feels, view, a: 1.0, field: &field, caret: true, icon: pic.as_ref() });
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
