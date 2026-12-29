//! Goes through the whole flow with the pretended tunnel; needs an account with administrator rights.
use crate::{client::*, model::*};
use std::{thread::sleep, time::{Duration, Instant}};

fn until(what: &str, f: impl Fn(&View) -> bool) -> View {
    let start = Instant::now();
    loop {
        let v = view();
        if f(&v) {
            println!("ok    {what} ({} ms)", start.elapsed().as_millis());
            return v;
        }
        if start.elapsed() > Duration::from_secs(25) {
            println!("FAIL  {what}: {v:?}");
            std::process::exit(1);
        }
        sleep(Duration::from_millis(20));
    }
}
pub fn try_out() {
    start(|| {});
    watch(true);
    if std::env::args().nth(1).as_deref() == Some("after") {
        until("tunnel gone after a crash, VPNs kept", |v| v.known && !v.on());
        // WireGuard goes on without us.
        if let Some(o) = view().other() {
            switch_other(o);
            sleep(Duration::from_millis(500));
            until("WireGuard off", |v| !v.busy && v.other().is_none());
        }
        for p in view().profiles {
            remove(&p.id);
        }
        until("all removed", |v| !v.busy && v.profiles.is_empty());
        uninstall();
        until("uninstalled", |v| !v.busy && v.known && !v.installed && v.trouble.is_none());
        return;
    }
    let v = until("known without service", |v| v.known && v.profiles.is_empty());
    println!("      {:?}", v.others);
    assert!(!toggle());
    let d = |name: &str, end: &str| Draft { name: name.into(), address: "10.0.0.2".into(), server_key: Key([7; 32]).text(), endpoint: end.into(), ..Draft::fresh() };
    save(Draft { address: "x".into(), ..d("Domov", "a.test") });
    until("wrong form", |v| !v.busy && v.trouble == Some(Trouble::Form(vec![Field::Address])));
    save(d("Domov", "a.test"));
    let v = until("saved", |v| v.saved == 1 && v.installed && v.profiles.len() == 1);
    assert!(toggle());
    until("connecting", |v| v.active.as_ref().is_some_and(|a| a.phase == Phase::Connecting));
    until("connected", |v| v.active.as_ref().is_some_and(|a| a.phase == Phase::Connected && a.received > 0));
    let mut e = Draft::edit(&v.profiles[0]);
    e.name = "Domov 2".into();
    save(e);
    until("renamed, still connected", |v| v.saved == 2 && v.name() == Some("Domov 2") && v.active.as_ref().is_some_and(|a| a.phase == Phase::Connected));
    toggle();
    until("off", |v| !v.busy && !v.on());
    save(d("Nikto", "missing.test"));
    let v = until("second", |v| v.saved == 3 && v.profiles.len() == 2);
    let id = &v.profiles.iter().find(|p| p.name == "Nikto").unwrap().id;
    connect(id);
    until("unknown server", |v| v.trouble == Some(Trouble::Name) && !v.on());
    clear_trouble();
    save(Draft { endpoint: "a.test:1".into(), ..Draft::edit(v.profiles.iter().find(|p| p.name == "Nikto").unwrap()) });
    until("edited", |v| v.saved == 4 && v.trouble.is_none());
    connect(id);
    until("silent server gives the internet back", |v| v.trouble == Some(Trouble::Silent) && !v.on());
    connect(&v.profiles[0].id);
    until("connected again", |v| v.active.as_ref().is_some_and(|a| a.phase == Phase::Connected));
    if view().others.is_empty() {
        println!("no WireGuard to stand in for");
        std::process::abort();
    }
    let find = |v: &View, n: &str| v.others.iter().find(|o| o.name == n).cloned().unwrap();
    println!("      {:?}", view().others);
    switch_other(&find(&view(), "Praca"));
    until("WireGuard on, ours stays", |v| v.on() && find(v, "Praca").phase == Some(Phase::Connected));
    until("counts", |v| find(v, "Praca").seconds.is_some_and(|s| (2..60).contains(&s)));
    switch_other(&find(&view(), "Zle"));
    until("another one that fails", |v| v.trouble == Some(Trouble::Other("Zle".into())) && find(v, "Praca").phase == Some(Phase::Connected));
    disconnect();
    until("only WireGuard", |v| !v.busy && !v.on() && v.other().is_some());
    assert!(!toggle());
    switch_other(&find(&view(), "Praca"));
    sleep(Duration::from_millis(500));
    until("none", |v| !v.busy && v.other().is_none());
    switch_other(&find(&view(), "Praca"));
    until("on", |v| find(v, "Praca").phase == Some(Phase::Connected));
    connect(&v.profiles[0].id);
    let shown = || windows_registry::CURRENT_USER.open(crate::sys::KEY).and_then(|k| k.get_string("Connected")).ok();
    until("both", |v| v.other().is_some() && v.active.as_ref().is_some_and(|a| a.phase == Phase::Connected));
    until("published", |_| shown() == v.profiles.iter().find(|p| p.id == view().active.unwrap().id).map(|p| p.name.clone()));
    disconnect();
    until("published no more", |v| !v.on() && shown().is_none());
    connect(&v.profiles[0].id);
    until("on for the crash", |v| v.active.as_ref().is_some_and(|a| a.phase == Phase::Connected));
    // Ends without a word, like a crash.
    std::process::abort();
}
