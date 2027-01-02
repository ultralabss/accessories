//! Against a stand-in for the server, made after the contract in README.md. It checks what the real
//! one would: PKCE, the one redirect, tokens used once, and the signature of the device.
use super::*;
use std::{collections::HashMap, sync::Arc, thread::spawn};

struct Pc {
    id: String,
    name: String,
    refresh: String,
}
#[derive(Default)]
struct State {
    /// Code to its PKCE challenge and redirect.
    codes: HashMap<String, (String, String)>,
    /// Refresh token to the sign-in it belongs to.
    refresh: HashMap<String, String>,
    access: HashMap<String, String>,
    challenges: Vec<String>,
    pcs: Vec<Pc>,
    version: u32,
    n: u32,
    limit: usize,
    unchanged: u32,
    refreshed: u32,
    foreign: bool,
    lie: bool,
    down: bool,
    /// Only the server of the devices.
    lost: bool,
}
type Shared = Arc<Mutex<State>>;

fn server() -> (String, Shared) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let s: Shared = Arc::new(Mutex::new(State { limit: 10, ..Default::default() }));
    let (b, all) = (base.clone(), s.clone());
    spawn(move || {
        for tcp in l.incoming().flatten() {
            let (b, all) = (b.clone(), all.clone());
            spawn(move || {
                let mut w = Wire::new(tcp);
                while let Ok(Some(h)) = w.request() {
                    let body = w.whole(1 << 20).unwrap();
                    let (status, more, v) = answer(&b, &mut all.lock().unwrap(), &h, &body);
                    let body = if status == 304 || status == 204 { vec![] } else { v.to_string().into_bytes() };
                    if w.respond(status, "application/json", &more, &body).is_err() {
                        break;
                    }
                }
            });
        }
    });
    (base, s)
}
fn issue(s: &mut State, who: &str) -> Value {
    s.n += 1;
    let (a, r) = (format!("access{}", s.n), format!("refresh{}", s.n));
    s.access.insert(a.clone(), who.into());
    s.refresh.insert(r.clone(), who.into());
    json!({ "access_token": a, "refresh_token": r, "expires_in": 900, "token_type": "Bearer" })
}
fn answer(base: &str, s: &mut State, h: &crate::http::Head, body: &[u8]) -> (u16, String, Value) {
    let no = |c: u16, e: &str| (c, String::new(), json!({ "error": e }));
    let ok = |v: Value| (200, String::new(), v);
    if s.down {
        return no(503, "down");
    }
    if h.path == "/.well-known/openid-configuration" {
        let issuer = if s.lie { "http://127.0.0.1:1" } else { base };
        return ok(json!({ "issuer": issuer, "authorization_endpoint": format!("{base}/oauth2/authorize"), "token_endpoint": format!("{base}/oauth2/token"), "revocation_endpoint": format!("{base}/oauth2/revoke") }));
    }
    if h.path == "/oauth2/token" {
        let q = query(std::str::from_utf8(body).unwrap());
        assert_eq!(q["client_id"], "accessories");
        if q["grant_type"] == "refresh_token" {
            let Some(who) = s.refresh.remove(&q["refresh_token"]) else { return no(400, "invalid_grant") };
            s.refreshed += 1;
            return ok(issue(s, &who));
        }
        let Some((challenge, back)) = s.codes.remove(&q["code"]) else { return no(400, "invalid_grant") };
        let made = base64(ring::digest::digest(&ring::digest::SHA256, q["code_verifier"].as_bytes()).as_ref(), true);
        if made != challenge || back != q["redirect_uri"] {
            return no(400, "invalid_grant");
        }
        s.n += 1;
        let who = format!("in{}", s.n);
        return ok(issue(s, &who));
    }
    if h.path == "/oauth2/revoke" {
        s.refresh.remove(&query(std::str::from_utf8(body).unwrap())["token"]);
        return ok(json!({}));
    }
    if s.lost {
        return no(503, "down");
    }
    let Some(who) = h.get("authorization").and_then(|a| a.strip_prefix("Bearer ")).and_then(|a| s.access.get(a)).cloned() else { return no(401, "invalid_token") };
    let v: Value = serde_json::from_slice(body).unwrap_or_default();
    match (h.method.as_str(), h.path.strip_prefix("/me/computers").unwrap()) {
        ("POST", "/challenge") => {
            s.challenges.push(base64(&tls::random::<32>(), true));
            ok(json!({ "d": { "challenge": s.challenges.last() }, "s": "ok", "t": "2026-12-31T03:00:00Z" }))
        }
        ("POST", "") => {
            assert_eq!(v.as_object().unwrap().len(), 5);
            let c = v["challenge"].as_str().unwrap().to_string();
            assert!(s.challenges.contains(&c));
            s.challenges.retain(|x| *x != c);
            let cert = rustls::pki_types::CertificateDer::from(tls::unbase64(v["certificate"].as_str().unwrap()).unwrap());
            let sig = tls::unhex(v["signature"].as_str().unwrap()).unwrap();
            let end = rustls::server::ParsedCertificate::try_from(&cert).unwrap();
            let key = end.subject_public_key_info();
            // An uncompressed point is the end of the key's description.
            let point = &key[key.len() - 65..];
            ring::signature::UnparsedPublicKey::new(&ring::signature::ECDSA_P256_SHA256_ASN1, point).verify(&[b"Ultra Accessories device\n", &tls::unbase64(&c).unwrap()[..]].concat(), &sig).unwrap();
            let id = tls::fingerprint(&cert);
            let known = s.pcs.iter().position(|p| p.id == id);
            if known.is_none() && s.pcs.len() >= s.limit {
                return (409, String::new(), json!({ "s": "error", "d": if s.foreign { "device_conflict" } else { "device_limit_reached" }, "params": { "limit": s.limit } }));
            }
            if let Some(n) = known {
                s.pcs.remove(n);
            }
            s.pcs.push(Pc { id, name: v["name"].as_str().unwrap().into(), refresh: who });
            s.version += 1;
            (if known.is_some() { 200 } else { 201 }, String::new(), json!({ "s": "ok", "d": { "created": known.is_none() } }))
        }
        ("GET", "") => {
            let tag = format!("\"v{}\"", s.version);
            if h.get("if-none-match") == Some(&tag) {
                s.unchanged += 1;
                return (304, String::new(), Value::Null);
            }
            let all: Vec<_> = s.pcs.iter().map(|p| json!({ "id": p.id, "name": p.name, "kind": "laptop", "lastSeenAt": "2026-12-30T03:00:00Z", "current": p.refresh == who, "certificate": "x" })).collect();
            (200, format!("ETag: {tag}\r\n"), json!({ "d": { "name": "Jana", "picture": null, "devices": all }, "s": "ok", "t": "2026-12-31T03:00:00Z" }))
        }
        (m, id) => {
            let Some(n) = s.pcs.iter().position(|p| p.id == id[1..]) else { return no(404, "not_found") };
            s.version += 1;
            if m == "PATCH" {
                s.pcs[n].name = v["name"].as_str().unwrap().into();
                return ok(json!({}));
            }
            assert_eq!(m, "DELETE");
            let p = s.pcs.remove(n);
            s.refresh.retain(|_, w| *w != p.refresh);
            s.access.retain(|_, w| *w != p.refresh);
            ok(json!({ "s": "ok", "d": { "removed": true } }))
        }
    }
}
/// The user in a browser: agrees, and is sent back to `back` with this in the address.
fn browser(s: &Shared, more: &'static str) -> impl Fn(&str) -> bool {
    let s = s.clone();
    move |url| {
        let q = query(url.split_once('?').unwrap().1);
        assert_eq!((&*q["client_id"], &*q["code_challenge_method"], &*q["scope"], &*q["prompt"]), ("accessories", "S256", SCOPES, "select_account"));
        s.lock().unwrap().codes.insert("good".into(), (q["code_challenge"].clone(), q["redirect_uri"].clone()));
        let (back, state) = (q["redirect_uri"].clone(), q["state"].clone());
        spawn(move || {
            // A browser looks for an icon too, and somebody else may try a code of their own.
            assert_eq!(get(&back.replace("/accessories/callback", "/favicon.ico")), 404);
            assert_eq!(get(&format!("{back}?code=bad&state=guess")), 404);
            let more = if more.is_empty() { "code=good" } else { more };
            assert_eq!(get(&format!("{back}?{more}&state={state}")), 200);
        });
        true
    }
}
fn get(url: &str) -> u16 {
    web::send(&Request { method: "GET", url, headers: vec![], body: vec![] }).unwrap().status
}
fn link(name: &str, issuer: &str) -> Link {
    let dir = std::env::temp_dir().join(format!("ultra-link-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    Link { dir, issuer: issuer.into(), api: issuer.into() }
}
/// These share the token in memory, so one at a time.
static ONE: Mutex<()> = Mutex::new(());
const GO: AtomicBool = AtomicBool::new(false);

#[test]
fn whole_life() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (base, s) = server();
    let (a, b) = (link("a", &base), link("b", &base));
    assert_eq!(a.refresh().unwrap(), None);
    let me = a.sign_in(&browser(&s, ""), &GO, true).unwrap();
    assert_eq!((me.name.as_str(), me.devices.len(), me.devices[0].current), ("Jana", 1, true));
    assert_eq!(super::super::read(&a.dir), Some(me.clone()));

    // Nothing new, by the token in memory.
    assert_eq!(a.refresh().unwrap(), Some(me.clone()));
    assert_eq!(s.lock().map(|s| (s.unchanged, s.refreshed)).unwrap(), (1, 0));
    // After a restart the kept token gives new ones, each used once.
    for n in 1..4 {
        *TOKEN.lock().unwrap() = None;
        assert!(a.refresh().unwrap().is_some());
        assert_eq!(s.lock().unwrap().refreshed, n);
    }
    // A token that the server no longer takes is replaced in the same call.
    s.lock().unwrap().access.clear();
    assert!(a.refresh().unwrap().is_some());

    // The second computer; the first renames it, and then is renamed from there.
    let two = b.sign_in(&browser(&s, ""), &GO, false).unwrap();
    let id = |l: &Link| device::open(&l.dir).unwrap().0.id;
    assert_eq!(two.devices.len(), 2);
    let r = a.rename(&id(&b), "  Stolný ").unwrap().unwrap();
    assert!(r.devices.iter().any(|d| d.name == "Stolný" && !d.current));
    b.refresh().unwrap();
    assert_eq!(device::open(&b.dir).unwrap().0.name, "Stolný");
    // Its own name, changed in the settings, goes to the account.
    device::rename_in(&b.dir, "Herný").unwrap();
    b.refresh().unwrap();
    assert!(a.refresh().unwrap().unwrap().devices.iter().any(|d| d.name == "Herný"));

    // No connection takes nothing away.
    s.lock().unwrap().down = true;
    assert_eq!(a.refresh(), Err(Fail::Offline));
    assert!(super::super::read(&a.dir).is_some());
    s.lock().unwrap().down = false;

    // Taken off by the first, the second is signed out and trusts nobody by the account.
    assert_eq!(a.remove(&id(&b)).unwrap().unwrap().devices.len(), 1);
    assert_eq!(b.refresh(), Err(Fail::SignedOut));
    assert!(super::super::read(&b.dir).is_none() && b.session().is_none());
    assert_eq!(b.refresh().unwrap(), None);

    // Without the list the sign-in ends all the same.
    b.sign_in(&browser(&s, ""), &GO, true).unwrap();
    let before = s.lock().unwrap().refresh.len();
    s.lock().unwrap().lost = true;
    b.sign_out().unwrap();
    assert!(b.session().is_none());
    assert_eq!(s.lock().unwrap().refresh.len(), before - 1);
    s.lock().unwrap().lost = false;
    a.remove(&id(&b)).unwrap();

    a.sign_out().unwrap();
    assert!(s.lock().unwrap().pcs.is_empty());
    assert!(!a.dir.join("session.key").exists() && !a.dir.join("account.json").exists());
    // The device itself stays.
    assert!(a.dir.join("device.key").exists());
}
#[test]
fn what_goes_wrong() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (base, s) = server();
    let l = link("c", &base);
    let clean = || !l.dir.join("session.key").exists() && !l.dir.join("account.json").exists();
    assert_eq!(l.sign_in(&browser(&s, "error=access_denied"), &GO, true), Err(Fail::Denied));
    assert_eq!(l.sign_in(&browser(&s, "code=stolen"), &GO, true), Err(Fail::Server));
    assert_eq!(l.sign_in(&|_| true, &AtomicBool::new(true), true), Err(Fail::Cancelled));
    assert_eq!(l.sign_in(&|_| false, &GO, true), Err(Fail::Server));
    s.lock().unwrap().limit = 0;
    assert_eq!(l.sign_in(&browser(&s, ""), &GO, true), Err(Fail::Full));
    s.lock().unwrap().foreign = true;
    assert_eq!(l.sign_in(&browser(&s, ""), &GO, true), Err(Fail::Taken));
    assert!(clean() && s.lock().unwrap().refresh.is_empty());
    s.lock().unwrap().lie = true;
    assert_eq!(l.sign_in(&|_| panic!("asked"), &GO, true), Err(Fail::Server));
    let gone = link("d", "http://127.0.0.1:1");
    assert_eq!(gone.sign_in(&|_| panic!("asked"), &GO, true), Err(Fail::Offline));
    assert!(clean());
}
#[test]
fn asks_which_account() {
    let of = |v: Value| {
        let mut e = json!({ "issuer": "", "authorization_endpoint": "", "token_endpoint": "" });
        if !v.is_null() {
            e["prompt_values_supported"] = v;
        }
        serde_json::from_value::<Endpoints>(e).unwrap().choice()
    };
    assert_eq!((of(Value::Null), of(json!(["login", "consent"])), of(json!(["consent"]))), (Some("select_account"), Some("login"), None));
}
#[test]
fn addresses() {
    for good in ["https://auth.example.com", "https://a.b:8443/x?y=1", "http://127.0.0.1:80/"] {
        assert!(web::parse(good).is_some(), "{good}");
    }
    for bad in ["http://example.com/", "http://localhost/", "https://me@a.b/", "https://", "file:///c:/x", "https://a.b/x y", "https://a.b/\r\nX: y"] {
        assert!(web::parse(bad).is_none(), "{bad}");
    }
    assert_eq!(web::origin("https://a.b/oauth2/token").unwrap(), "https://a.b:443");
    // The example of the server's authors, also with `=`.
    let c = "4OHi4-Tl5ufo6err7O3u7_Dx8vP09fb3-Pn6-_z9_v8";
    let bytes: Vec<u8> = (0xe0..=0xff).collect();
    assert_eq!((raw(c), raw(&format!("{c}=")), raw("abc")), (Some(bytes.clone()), Some(bytes), None));
    assert_eq!((fit(" <b>PC</b>\u{202e} "), fit("<>")), ("bPC/b".into(), "PC".into()));
    assert_eq!((base64(b"\xfb\xff", true), base64(b"\xfb\xff", false)), ("-_8".into(), "+/8=".into()));
}
