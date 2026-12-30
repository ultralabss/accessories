use super::*;

struct Box_(PathBuf, Arc<Engine>);
impl Drop for Box_ {
    fn drop(&mut self) {
        self.1.stop();
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn engine(name: &str) -> Box_ {
    let d = std::env::temp_dir().join(format!("ultra-drop-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(d.join("out/sub/deep")).unwrap();
    let e = Engine::start(&d, d.join("in"), name.into(), 0, Box::new(|| {})).unwrap();
    Box_(d, e)
}
fn addr(e: &Engine) -> SocketAddr {
    (Ipv4Addr::LOCALHOST, e.port).into()
}
/// Tests that run at the same time find each other too.
fn to(e: &Engine, name: &str) -> String {
    until(|| e.devices().into_iter().find(|d| d.name == name)).id
}
fn until<T>(f: impl Fn() -> Option<T>) -> T {
    let t = Instant::now();
    loop {
        if let Some(v) = f() {
            return v;
        }
        assert!(t.elapsed() < 20 * SECOND, "took too long");
        std::thread::sleep(Duration::from_millis(5));
    }
}
fn asks(e: &Engine) -> Job {
    until(|| e.jobs().into_iter().find(|j| j.stage == Stage::Ask))
}
/// Files in a folder. Wine keeps the mark of a download as a file of its own.
pub fn count(d: &Path) -> usize {
    fs::read_dir(d).unwrap().filter(|f| !f.as_ref().unwrap().file_name().to_string_lossy().contains(':')).count()
}
fn over(e: &Engine, id: u64) -> Stage {
    until(|| Some(e.stage(id)).filter(|s| s.over()))
}

#[test]
fn files_and_folders_arrive_whole() {
    let (a, b) = (engine("whole-a"), engine("whole-b"));
    assert!(a.1.greet(addr(&b.1), Some(&b.1.me.fingerprint)));
    // Both know each other after one hello.
    let d = to(&a.1, "whole-b");
    until(|| b.1.devices().iter().any(|d| d.name == "whole-a" && d.kind == Kind::Windows).then_some(()));
    let big: Vec<u8> = (0..5_000_000u32).map(|n| (n * 7 >> 3) as u8).collect();
    fs::write(a.0.join("out/veľký.bin"), &big).unwrap();
    fs::write(a.0.join("out/sub/empty.txt"), "").unwrap();
    fs::write(a.0.join("out/sub/deep/c.txt"), "c").unwrap();
    for n in 0..60 {
        fs::write(a.0.join(format!("out/sub/{n}.txt")), n.to_string()).unwrap();
    }
    for round in 1..3 {
        let id = a.1.send(&d, vec![a.0.join("out/veľký.bin"), a.0.join("out/sub")]).unwrap();
        let j = asks(&b.1);
        assert_eq!((j.count, j.peer.as_str()), (63, "whole-a"));
        assert!(!b.0.join("in").exists() || round == 2, "nothing is written before the yes");
        b.1.answer(j.id, true);
        assert_eq!((over(&a.1, id), over(&b.1, j.id)), (Stage::Done, Stage::Done));
        let j = b.1.jobs().into_iter().find(|x| x.id == j.id).unwrap();
        assert!(j.done == j.total && j.places.len() == 63);
        // The second time beside the first.
        let (f, s) = if round == 1 { ("veľký.bin", "sub") } else { ("veľký (2).bin", "sub (2)") };
        assert!(fs::read(b.0.join("in").join(f)).unwrap() == big);
        assert_eq!(fs::read_to_string(b.0.join("in").join(s).join("deep/c.txt")).unwrap(), "c");
        assert_eq!(fs::read_to_string(b.0.join("in").join(s).join("59.txt")).unwrap(), "59");
        assert!(fs::read_dir(b.0.join("in")).unwrap().flatten().all(|e| !e.path().to_string_lossy().ends_with(".part")));
        b.1.keep_free();
    }
}
impl Engine {
    fn keep_free(&self) {
        self.st().session = None;
    }
}

#[test]
fn no_means_no() {
    let (a, b) = (engine("no-a"), engine("no-b"));
    a.1.greet(addr(&b.1), None);
    let d = to(&a.1, "no-b");
    fs::write(a.0.join("out/a.txt"), "a").unwrap();
    let send = || a.1.send(&d, vec![a.0.join("out/a.txt")]).unwrap();
    let id = send();
    let j = asks(&b.1);
    b.1.answer(j.id, false);
    assert_eq!(over(&a.1, id), Stage::Refused);
    // Asking again at once does not even show.
    assert_eq!(over(&a.1, send()), Stage::Refused);
    assert_eq!(b.1.jobs().len(), 1);
    b.1.st().quiet.clear();
    // The sender changes its mind: the question goes away.
    let id = send();
    let j = asks(&b.1);
    a.1.cancel(id);
    assert_eq!((over(&a.1, id), over(&b.1, j.id)), (Stage::Stopped, Stage::Stopped));
    assert!(!b.0.join("in").exists());
}

#[test]
fn stopped_half_way_leaves_nothing() {
    let (a, b) = (engine("half-a"), engine("half-b"));
    a.1.greet(addr(&b.1), None);
    let d = to(&a.1, "half-b");
    let f = fs::File::create(a.0.join("out/big")).unwrap();
    f.set_len(4 << 30).unwrap();
    for by_sender in [true, false] {
        let id = a.1.send(&d, vec![a.0.join("out/big")]).unwrap();
        let j = asks(&b.1);
        b.1.answer(j.id, true);
        until(|| b.1.jobs().iter().any(|x| x.id == j.id && x.done > 1 << 20).then_some(()));
        if by_sender { a.1.cancel(id) } else { b.1.cancel(j.id) }
        assert!(over(&a.1, id).over() && over(&b.1, j.id).over());
        until(|| fs::read_dir(b.0.join("in")).unwrap().next().is_none().then_some(()));
    }
}

#[test]
fn strangers_get_nothing() {
    let (a, b, c) = (engine("strange-a"), engine("strange-b"), engine("strange-c"));
    // Another certificate than expected ends the call.
    assert!(!a.1.greet(addr(&b.1), Some(&c.1.me.fingerprint)));
    let post = |e: &Engine, path: &str, body: &str| {
        let (mut w, _) = e.call(addr(&b.1), None).unwrap();
        w.ask("x", &format!("{API}{path}"), "application/json", body.len() as u64).unwrap();
        w.out().write_all(body.as_bytes()).unwrap();
        w.out().flush().unwrap();
        let s = w.answer().unwrap().status;
        (s, w.whole(1 << 20).unwrap())
    };
    // In the name of another
    let offer = |e: &Engine, name: &str, size: u64| serde_json::to_string(&Offer { info: e.info(), files: [("f".to_string(), File { id: "f".into(), file_name: name.into(), size, ..Default::default() })].into() }).unwrap();
    assert_eq!(post(&a.1, "prepare-upload", &offer(&c.1, "x", 1)).0, 403);
    assert!(b.1.jobs().is_empty());
    assert_eq!(post(&a.1, "upload?sessionId=x&fileId=f&token=y", "a").0, 403);
    // A yes for one is not a yes for another, nor for more than was said, nor for elsewhere.
    let r = std::thread::scope(|t| {
        let r = t.spawn(|| post(&a.1, "prepare-upload", &offer(&a.1, "../../evil.txt", 3)));
        let j = asks(&b.1);
        assert_eq!(j.first, "evil.txt");
        assert_eq!(post(&c.1, "prepare-upload", &offer(&c.1, "y", 1)).0, 409);
        b.1.answer(j.id, true);
        r.join().unwrap()
    });
    let y: Accepted = serde_json::from_slice(&r.1).unwrap();
    let to = format!("upload?sessionId={}&fileId=f&token={}", y.session_id, y.files["f"]);
    assert_eq!(post(&c.1, &to, "abc").0, 403);
    assert_eq!(post(&a.1, &to, "abcd").0, 500);
    assert_eq!(post(&a.1, &to, "ab").0, 500);
    assert_eq!(post(&a.1, &to, "abc").0, 200);
    assert_eq!(post(&a.1, &to, "abc").0, 403);
    assert_eq!(fs::read_to_string(b.0.join("in/evil.txt")).unwrap(), "abc");
    assert_eq!(count(&b.0.join("in")), 1);
}

#[test]
fn messages_and_checksums() {
    let (a, b) = (engine("text-a"), engine("text-b"));
    let post = |path: &str, body: String| {
        let (mut w, _) = a.1.call(addr(&b.1), None).unwrap();
        w.ask("x", &format!("{API}{path}"), "application/json", body.len() as u64).unwrap();
        w.out().write_all(body.as_bytes()).unwrap();
        w.out().flush().unwrap();
        let s = w.answer().unwrap().status;
        (s, w.whole(1 << 20).unwrap())
    };
    let offer = |f: File| serde_json::to_string(&Offer { info: a.1.info(), files: [("f".to_string(), f)].into() }).unwrap();
    std::thread::scope(|t| {
        let r = t.spawn(|| post("prepare-upload", offer(File { file_name: "x.txt".into(), file_type: "text/plain".into(), size: 5, preview: Some("ahoj!".into()), ..Default::default() })));
        let j = asks(&b.1);
        assert_eq!(j.text.as_deref(), Some("ahoj!"));
        b.1.answer(j.id, true);
        assert_eq!(r.join().unwrap().0, 204);
    });
    let sum = tls::fingerprint(b"abc").to_lowercase();
    std::thread::scope(|t| {
        let r = t.spawn(|| post("prepare-upload", offer(File { file_name: "x".into(), size: 3, sha256: Some(sum.clone()), ..Default::default() })));
        let j = asks(&b.1);
        b.1.answer(j.id, true);
        let y: Accepted = serde_json::from_slice(&r.join().unwrap().1).unwrap();
        let to = format!("upload?sessionId={}&fileId=f&token={}", y.session_id, y.files["f"]);
        assert_eq!(post(&to, "abd".into()).0, 422);
        assert_eq!(post(&to, "abc".into()).0, 200);
        assert_eq!(over(&b.1, j.id), Stage::Done);
    });
}

/// Over a real network interface, as the hellos do not go over the loopback.
#[test]
fn they_find_each_other() {
    if addresses().is_empty() {
        return;
    }
    let (a, b) = (engine("find-a"), engine("find-b"));
    a.1.looking.store(true, SeqCst);
    until(|| {
        let has = |e: &Engine, n: &str| e.devices().iter().any(|d| d.name == n);
        (has(&a.1, "find-b") && has(&b.1, "find-a")).then_some(())
    });
}
