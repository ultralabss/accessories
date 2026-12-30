//! Pictures of the window with made-up programs, for visual review: `--shots <folder>`, which holds `wall.png`.
//! `icons/<file>.png` there are drawn instead of the icons of programs.
use crate::{act, draw::*, gfx::*, model::*, sample::*, surface::consts, system::Load, view::*};
use std::collections::HashMap;
use windows::{core::Result, Win32::Graphics::Direct2D::ID2D1Bitmap1};

const MB: u64 = 1 << 20;

fn programs() -> Vec<Group> {
    let all = [
        // Name, file, kind, processes, processor, memory, disk, network, graphics.
        ("Opera GX", "opera.exe", Kind::App, 14, 6.4, 2150, 1.9e6, 2.4e6, 3.1),
        ("Discord", "discord.exe", Kind::App, 6, 1.8, 612, 9e4, 42e3, 1.4),
        ("Visual Studio Code", "code.exe", Kind::App, 9, 3.2, 1340, 3.6e5, 9e3, 0.8),
        ("Spotify", "spotify.exe", Kind::App, 5, 0.9, 388, 4e4, 190e3, 0.0),
        ("Blender", "blender.exe", Kind::App, 1, 31.7, 5230, 1.2e7, 0.0, 74.0),
        ("Steam", "steam.exe", Kind::App, 8, 0.6, 471, 2e6, 6.1e6, 0.0),
        ("Prieskumník", "explorer.exe", Kind::Windows, 1, 0.7, 214, 1e4, 0.0, 0.4),
        ("Poznámkový blok", "notepad.exe", Kind::App, 1, 0.0, 48, 0.0, 0.0, 0.0),
        ("Ultra Accessories", "ultraaccessories.exe", Kind::Back, 6, 0.8, 186, 0.0, 0.0, 1.2),
        ("ASUS Framework", "asus_framework.exe", Kind::Back, 7, 0.3, 339, 0.0, 0.0, 0.0),
        ("Správca okien pracovnej plochy", "dwm.exe", Kind::Windows, 1, 1.6, 142, 0.0, 0.0, 6.2),
        ("Izolácia zvukových zariadení", "audiodg.exe", Kind::Windows, 1, 1.1, 31, 0.0, 0.0, 0.0),
        ("Hostiteľský proces služieb", "svchost.exe", Kind::Windows, 84, 0.5, 1210, 3e4, 1.1e3, 0.0),
        ("Antivírusová služba", "guard.exe", Kind::Back, 3, 0.4, 268, 5e4, 0.0, 0.0),
        ("Logitech G HUB", "lghub.exe", Kind::Back, 4, 0.1, 244, 0.0, 0.0, 0.0),
    ];
    let mut pid = 1000;
    all.iter()
        .map(|&(name, file, kind, n, cpu, mem, io, net, gpu)| {
            let path = format!(r"C:\Program Files\{name}\{file}");
            let procs = (0..n)
                .map(|k| {
                    pid += 412;
                    // The first ones have the most, as it usually is.
                    let part = if n == 1 { 1.0 } else if k == 0 { 0.5 } else { 0.5 / (n - 1) as f64 };
                    Proc { pid, file: file.into(), path: path.clone(), cpu: (cpu as f64 * part) as f32, mem: (mem as f64 * part) as u64 * MB, io: io * part, net: net * part, gpu: (gpu as f64 * part) as f32, wins: if kind == Kind::App && k == 0 { vec![1] } else { vec![] }, ..Default::default() }
                })
                .collect();
            Group { id: id(&path), name: name.into(), file: file.into(), path, kind, procs, cpu: cpu as f32, mem: mem as u64 * MB, io, net, gpu: gpu as f32, hung: file == "notepad.exe", asleep: file == "lghub.exe" }
        })
        .collect()
}
fn wave(n: usize, base: f32, swing: f32) -> Vec<f32> {
    (0..PAST).map(|i| { let t = (i * (n + 3)) as f32; (base + swing * ((t * 0.13).sin() * 0.5 + (t * 0.37 + n as f32).sin() * 0.3 + (t * 0.91).sin() * 0.2)).clamp(0.01, 1.0) }).collect()
}

fn sample(sk: bool) -> Ui {
    let mut u = Ui::new(sk);
    u.now = Moment { groups: programs(), cores: wave(2, 0.42, 0.5).into_iter().take(24).collect(), disk: Disk { busy: 0.12, read: 14e6, write: 3e6 }, vram: 6_400 * MB, processes: 342, threads: 5120, handles: 158_300, committed: 24_100 * MB, limit: 38_000 * MB, cached: 9_800 * MB, total: 32_700 * MB, up: 97_200, nets: true };
    u.load = Load { cpu: 0.47, gpu: Some(0.78), cpu_temp: Some(71.0), gpu_temp: Some(66.0), ghz: Some(4.9), ram: 0.55, ram_used: 17_900 * MB, disk: 0.71, disk_free: 274_000 * MB, down: 8.6e6, up: 0.4e6 };
    u.past = std::array::from_fn(|n| wave(n, [0.44, 0.55, 0.72, 0.14, 0.5][n], [0.34, 0.03, 0.2, 0.22, 0.6][n]));
    for (p, v) in u.past.iter_mut().zip([0.47, 0.55, 0.78, 0.12, 0.54]) {
        *p.last_mut().unwrap() = v;
    }
    u.peak = 16.8e6;
    (u.cpu_name, u.gpu_name) = ("AMD Ryzen 9 7900X 12-Core Processor".into(), "NVIDIA GeForce RTX 4070".into());
    u.admin = true;
    u.order = order(&u.now.groups, Col::Cpu, true, |_| true);
    u.arrange();
    let find = |f: &str| u.now.groups.iter().find(|g| g.file == f).unwrap().id;
    u.slow = vec![Slow::Hung(find("notepad.exe")), Slow::Busy(find("blender.exe"), 31.0), Slow::Graphics(find("blender.exe"), 74.0), Slow::Start(17)];
    let entry = |name: &str, file: &str, on, locked, missing| ultra_optimize::Entry { id: name.into(), name: name.into(), key: String::new(), file: format!(r"C:\Program Files\{name}\{file}"), group: None, missing, also: false, on, locked, admin: false, running: on, cpu: 0.2, memory_mb: if on { 180 } else { 0 } };
    u.start = Some(vec![entry("Discord", "discord.exe", true, false, false), entry("Opera GX", "opera.exe", false, false, false), entry("Spotify", "spotify.exe", true, false, false), entry("Steam", "steam.exe", true, false, false), entry("Starý aktualizátor", "old.exe", true, false, true), entry("ASUS Framework", "asus_framework.exe", true, false, false), entry("Logitech G HUB", "lghub.exe", false, false, false), entry("Antivírusová služba", "guard.exe", true, true, false)]);
    let service = |name: &str, key: &str, on, stoppable| act::Service { key: key.into(), name: name.into(), on, busy: false, pid: if on { 2044 } else { 0 }, stoppable };
    u.services = Some(vec![service("Zvuk systému Windows", "Audiosrv", true, true), service("Zaraďovač tlače", "Spooler", true, true), service("Klient DNS", "Dnscache", true, false), service("Windows Search", "WSearch", true, true), service("Protokol udalostí systému Windows", "EventLog", true, true), service("Správca procesov", "Power", true, false), service("Fax", "Fax", false, false), service("Vzdialený register", "RemoteRegistry", false, false), service("Služba Bluetooth", "bthserv", false, false)]);
    u
}
fn turn(u: &mut Ui, n: usize) {
    u.page = PAGES[n];
    u.mark = Spring::at(n as f32);
}

pub fn run(dir: &str) -> Result<()> {
    unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED).ok()? };
    let s = std::env::var("ULTRA_TEST_SCALE").ok().and_then(|s| s.parse().ok()).unwrap_or(1.0f32);
    let only = std::env::var("ULTRA_TEST_ONLY").unwrap_or_default();
    let wall = act::small(&format!("{dir}/wall.png")).ok();
    set_accent([124, 92, 255]);
    let full = Spring::at(1.0);
    type Make = fn(&mut Ui, Spring);
    let cases: [(&str, bool, bool, Make); 13] = [
        ("1-processes", true, false, |u, one| {
            u.chosen = Some(u.order[0]);
            u.foot = one;
        }),
        ("2-menu", true, false, |u, one| {
            let id = u.group(u.order[1]).unwrap().id;
            (u.chosen, u.opened, u.foot) = (Some(id), vec![id], one);
            u.arrange();
            u.places.values_mut().for_each(|p| (p.y.x, p.a.x) = (p.y.to, p.a.to));
            u.menu = Some(Menu { at: (470.0, 150.0), items: vec![Item::Close, Item::End, Item::Hold(true), Item::Calm(true), Item::Show, Item::Copy, Item::LookUp], open: one });
            u.over = Some(Key::Menu(1));
        }),
        ("3-load", true, false, |u, _| turn(u, 1)),
        ("4-slow", true, false, |u, _| turn(u, 2)),
        ("5-start", true, false, |u, _| turn(u, 3)),
        ("6-services", true, false, |u, _| turn(u, 4)),
        ("7-limited", true, false, |u, one| {
            (u.admin, u.now.nets) = (false, false);
            u.note = (u.t("Na toto treba práva správcu, zapneš ich vľavo dole", "").into(), one);
        }),
        ("8-ask", true, false, |u, one| u.ask = Some(("Správca okien pracovnej plochy".into(), one))),
        ("9-light", true, true, |u, one| {
            u.chosen = Some(u.order[2]);
            u.foot = one;
        }),
        ("10-light-load", false, true, |u, _| {
            turn(u, 1);
            u.tile = 2;
        }),
        ("11-fine", false, false, |u, _| {
            turn(u, 2);
            u.slow.clear();
        }),
        ("12-small", false, false, |u, _| (u.w, u.h) = LEAST),
        ("13-solid", true, false, |_, _| {}),
    ];
    for (name, sk, light, make) in cases {
        if !only.is_empty() && !only.split(',').any(|o| name.split('-').next() == Some(o)) {
            continue;
        }
        let mut u = sample(sk);
        make(&mut u, full);
        u.light = light as u8 as f32;
        let (w, h) = ((u.w * s) as u32, (u.h * s) as u32);
        let mut g = Gfx::new(Target::Offscreen, w, h)?;
        g.set_background(&background(wall.as_ref().filter(|_| name != "13-solid"), w, h, light));
        if let Ok(f) = std::fs::read(format!("{dir}/font.ttf")) {
            println!("font {:?}", g.use_font(&f));
        }
        let i = Ink::new(g, s);
        let mut pics: HashMap<String, Option<ID2D1Bitmap1>> = HashMap::new();
        for gr in &u.now.groups {
            pics.insert(gr.path.clone(), std::fs::read(format!("{dir}/icons/{}.png", gr.file)).ok().and_then(|b| i.g.decode(&b, 64).ok()));
        }
        let over = u.over;
        for _ in 0..80 {
            let keys: Vec<_> = u.keys().into_iter().map(|k| (k.0, k.2)).collect();
            u.feels.step(0.02, false, keys.into_iter(), over);
        }
        i.g.frame(consts(shape(u.w, u.h), s, 1.0, u.light), true, |_| u.draw(&i, &|p| pics.get(p).cloned().flatten()))?;
        let o = i.g.read_back()?;
        let mut f = format!("P6 {w} {h} 255\n").into_bytes();
        o.chunks(4).for_each(|p| f.extend([p[2], p[1], p[0]]));
        std::fs::write(format!("{dir}/{name}.ppm"), f).unwrap();
    }
    Ok(())
}
