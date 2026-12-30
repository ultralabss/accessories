//! `cargo run --example try -- <folder> [file…]`: the engine without a window. Says yes to everything
//! that comes into the folder, prints the address of the page for browsers, and sends the files to
//! the first device found if `SEND=1`. `CODE=123456` writes that code, `CODE=show` shows one.
use std::{path::PathBuf, sync::atomic::Ordering::SeqCst, time::Duration};
use ultra_drop::{engine::*, web::Web};

fn main() {
    let mut a = std::env::args().skip(1).map(PathBuf::from);
    let dir = a.next().expect("a folder");
    let files: Vec<PathBuf> = a.collect();
    ultra_drop::device::rename_in(&dir, "Skúška").unwrap();
    let e = Engine::start(&dir, dir.join("in"), 0, Box::new(|| {})).unwrap();
    e.looking.store(true, SeqCst);
    let ip = std::env::var("IP").ok().map_or_else(|| addresses()[0], |i| i.parse().unwrap());
    let w = Web::start(e.clone(), ip, collect(&files).unwrap_or_default()).unwrap();
    println!("{}", w.url);
    match std::env::var("CODE").as_deref() {
        Ok("show") => {
            e.show_code();
            println!("code {}", e.code().unwrap().0);
        }
        Ok(c) => e.enter_code(c.into()),
        Err(_) => {}
    }
    let mut was = Pairing::No;
    let mut sent = std::env::var_os("SEND").is_none();
    loop {
        let now = e.pairing();
        if now != was {
            println!("{now:?}");
            was = now;
        }
        for j in e.jobs() {
            if j.stage == Stage::Ask {
                println!("{} sends {} files, {} bytes: yes", j.peer, j.count, j.total);
                e.answer(j.id, std::env::var_os("NO").is_none());
            } else if j.stage.over() {
                println!("{:?} {} of {}", j.stage, j.done, j.total);
                e.forget(j.id);
            }
        }
        if let Some(d) = e.devices().first().filter(|_| !sent) {
            println!("found {} ({:?})", d.name, d.kind);
            e.send(&d.id, files.clone());
            sent = true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}
