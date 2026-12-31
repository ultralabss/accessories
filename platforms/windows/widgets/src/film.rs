//! Widgets in the animations of the README, see `../ui/film.rs`. They come and go as in `App::step`.
use crate::{defs, draw::Spring, film_kit::*, format::*, paint::*, sample};
use serde_json::{json, Value};
use windows::core::Result;

/// What stands where, in cells of the grid.
const PLACES: [(&str, Size, (f32, f32)); 6] = [("weather", Size::Large, (0.0, 0.0)), ("digital", Size::Small, (2.0, 0.0)), ("system", Size::Small, (3.0, 0.0)), ("clock", Size::Small, (4.0, 0.0)), ("screen", Size::Medium, (2.0, 1.0)), ("battery", Size::Small, (4.0, 1.0))];
const END: f32 = 6.0;

pub fn run(dir: &str, scene: &str) -> Result<()> {
    if scene != "widgets" {
        return Ok(eprintln!("no such scene: {scene}"));
    }
    unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED).ok()? };
    let s = 1.35;
    let mut film = Film::new(dir, scene, scene, s);
    let mut studio = Studio::new(s)?;
    let (cw, ch) = studio.canvas();
    let (w, h) = film.dips();
    let step = CELL + GAP;
    let (left, top) = ((w - 5.0 * step + GAP) / 2.0, (h - 2.0 * step + GAP) / 2.0);
    let defs = defs::all(false);
    let mut data = sample::data(false);
    data["weather"]["place"] = json!("Reykjavik");
    let mut show = PLACES.map(|_| Spring::at(0.0));
    while film.t() < END + 0.7 {
        let t = film.t();
        data["clock"]["second"] = json!((36.0 + t) as i64);
        for k in ["cpu", "gpu", "ram"] {
            let base = json!({"cpu": 0.23, "gpu": 0.41, "ram": 0.58})[k].as_f64().unwrap();
            data["system"][k] = json!(base + 0.12 * (t as f64 * 1.3).sin() * if k == "ram" { 0.1 } else { 1.0 });
        }
        for (n, (id, size, at)) in PLACES.into_iter().enumerate() {
            show[n].to = (t > 0.4 + 0.12 * n as f32 && t < END) as u8 as f32;
            show[n].step(DT, 300.0, 24.0, 0.002);
            let v = show[n].x;
            if v < 0.01 {
                continue;
            }
            let d = defs.iter().find(|d| d.id == id).expect("widget");
            let options = Value::Object(d.switches.iter().map(|s| (s.key.clone(), s.on.into())).collect());
            let (x, y) = (((left + at.0 * step - MARGIN) * s) as i32, ((top + at.1 * step - MARGIN) * s) as i32);
            let k = 0.8 + 0.2 * v;
            let b = back(d, (&data, &options), false);
            let p = studio.plate(Some(&film.behind([x, y, cw, ch])), size.dips(), k, true, b)?;
            let ops = studio.ops(d, size, (&data, &options), false);
            let mut px = studio.finish(&p, &ops, size.dips(), size.dips(), k, light_of(b), 1.0)?;
            let a = (v * 1.3).clamp(0.0, 1.0);
            px.iter_mut().for_each(|c| *c = (*c as f32 * a) as u8);
            film.put(&px, p.w as usize, (x, y));
        }
        film.next();
    }
    Ok(())
}
