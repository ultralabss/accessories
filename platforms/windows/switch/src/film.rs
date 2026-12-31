//! Alt + Tab in the animations of the README, see `../ui/film.rs`. It moves as in `App::step` and `App::aim`.
use crate::{draw::*, film_kit::*, gfx::*, order::Pick, surface::consts, view, view::*};
use std::collections::HashMap;
use windows::core::Result;

const APPS: [(&str, &str, usize); 7] = [("files", "Files", 3), ("view", "Ultra View", 1), ("shot", "Screenshots", 1), ("tasks", "Tasks", 1), ("drop", "uDrop", 1), ("settings", "Settings", 1), ("setup", "Setup", 1)];

pub fn run(dir: &str, scene: &str) -> Result<()> {
    if scene != "switch" {
        return Ok(eprintln!("no such scene: {scene}"));
    }
    unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED).ok()? };
    let s = 1.6;
    let mut film = Film::new(dir, scene, scene, s);
    let (w, h) = film.size;
    let mut g = Gfx::new(Target::Offscreen, w, h)?;
    g.set_background(&film.wall);
    let i = Ink::new(g, s);
    let load = |n: &str| i.g.decode(&std::fs::read(format!("{dir}/{n}.png")).unwrap(), 384);
    let mut pics = HashMap::new();
    for n in APPS.iter().map(|a| a.0).chain(["win-files", "win-disk", "win-apps"]) {
        pics.insert(n, load(n)?);
    }
    let apps: Vec<_> = APPS.iter().map(|a| (a.0.to_string(), a.1.to_string(), a.2, 0isize)).collect();
    let plan = Plan::new(APPS.len(), film.dips(), false);
    let ats = view::row(&[1.6; 3]);
    let cards: Vec<Card> = ats.iter().zip(["Home", "This PC", "Photos"]).enumerate().map(|(k, (at, t))| Card { at: *at, title: t.into(), icon: "files".into(), key: k as isize }).collect();
    let (mut show, mut wide, mut shown) = (Spring::at(0.0), Spring::at(plan.width(0.0)), Spring::at(0.0));
    let r = plan.icon(1);
    let mut mark = [r[0], r[1], r[2]].map(Spring::at);
    let mut mark2 = ats[0].map(Spring::at);
    let mut pick = Pick { app: 1, window: None };
    let (mut open, mut scroll) = (false, Spring::at(0.0));
    // When, which program, which of its windows.
    let steps = [(1.2, 2, None), (1.6, 3, None), (2.0, 4, None), (2.7, 3, None), (2.95, 2, None), (3.2, 1, None), (3.45, 0, None), (4.0, 0, Some(0)), (4.8, 0, Some(1)), (5.3, 0, Some(2))];
    while film.n < (7.0 * FPS as f32) as u32 {
        let t = film.t();
        let now = |at: f32| (t - at).abs() < DT / 2.0;
        if now(0.4) {
            open = true;
            show.aim(1.0, 0.0);
        }
        for (at, app, window) in steps {
            if now(at) {
                pick = Pick { app, window };
                shown.aim(window.is_some() as u8 as f32, 1.5);
                wide.to = plan.width(if window.is_some() { view::span(&ats) } else { 0.0 });
                let r = plan.icon(app);
                mark.iter_mut().zip([r[0], r[1], r[2]]).for_each(|(m, to)| m.to = to);
                if let Some(c) = window.map(|k| ats[k]) {
                    mark2.iter_mut().zip(c).for_each(|(m, to)| m.to = to);
                    scroll.to = plan.scroll_to(c, view::span(&ats), scroll.to);
                }
            }
        }
        if now(6.1) {
            open = false;
            show.aim(0.0, 0.0);
        }
        if open { show.step(DT, 460.0, 29.0, 0.002) } else { show.step(DT, 900.0, 60.0, 0.01) };
        wide.step(DT, 360.0, 34.0, 0.2);
        shown.step(DT, 300.0, 33.0, 0.003);
        mark.iter_mut().for_each(|m| { m.step(DT, 700.0, 42.0, 0.2); });
        mark2.iter_mut().for_each(|m| { m.step(DT, 700.0, 46.0, 0.2); });
        scroll.step(DT, 320.0, 36.0, 0.2);
        if show.x > 0.0 {
            let look = Look { plan: &plan, apps: &apps, cards: &cards, pick, mark: mark.map(|m| m.x), mark2: mark2.map(|m| m.x), scroll: scroll.x, shown: shown.x.max(0.0), width: wide.x, sk: false };
            let (k, a) = view::pose(show.x, open);
            i.g.frame(consts(plan.shape(k, wide.x, shown.x.max(0.0), a), s, 1.0, 0.0), true, |_| {
                i.view(View::around(k, plan.centre()));
                view::draw(&i, &look, 0.0, &|p| pics.get(p).cloned(), &|k| Some((pics[["win-files", "win-disk", "win-apps"][k as usize]].clone(), true)))
            })?;
            film.put(&i.g.read_back()?, w as usize, (0, 0));
        }
        film.next();
    }
    Ok(())
}
