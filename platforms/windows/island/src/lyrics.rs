//! Lyrics with times from LRCLIB (lrclib.net), a free and open collection. It is told the name, the
//! artist and the length of the song, nothing else, and only when the page of the music is open.
use crate::web;
use std::sync::{Arc, Mutex};
use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::PostMessageW};

/// Seconds from the start, and what is sung then.
pub type Lines = Arc<Vec<(f64, String)>>;
/// Which song, and its lyrics; `None` when there are none.
type Found = ((String, String), Option<Lines>);
/// The last ones, the newest at the end.
static FOUND: Mutex<Vec<Found>> = Mutex::new(vec![]);
const KEPT: usize = 30;

pub fn known(title: &str, artist: &str) -> Option<Option<Lines>> {
    FOUND.lock().unwrap().iter().find(|f| f.0 .0 == title && f.0 .1 == artist).map(|f| f.1.clone())
}

/// Looks for them and sends `msg` when it is done.
pub fn find(hwnd: HWND, msg: u32, title: String, artist: String, length: f64) {
    let hwnd = hwnd.0 as isize;
    std::thread::spawn(move || {
        let mut found = look(&title, &artist, length);
        // The network may be away for a moment, as after sleep.
        for wait in [3, 15] {
            if found.is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_secs(wait));
            found = look(&title, &artist, length);
        }
        match found {
            Ok(l) => {
                let mut all = FOUND.lock().unwrap();
                if all.len() >= KEPT {
                    all.remove(0);
                }
                all.push(((title, artist), l));
            }
            Err(e) => crate::log(&format!("lyrics: {e}")),
        }
        let _ = unsafe { PostMessageW(Some(HWND(hwnd as _)), msg, WPARAM(0), LPARAM(0)) };
    });
}

/// First the very song, then what the collection has under similar names.
fn look(title: &str, artist: &str, length: f64) -> std::io::Result<Option<Lines>> {
    let all = guesses(title, artist);
    for way in [ask, search] {
        for (t, a) in &all {
            if let Some(l) = way(t, a, length)? {
                return Ok(Some(l));
            }
        }
    }
    Ok(None)
}

/// Words every second and a half, to look at without the internet.
#[cfg(feature = "shots")]
pub fn pretend(title: &str, artist: &str) {
    let l = (0..60).map(|i| (i as f64 * 1.5 + 3.0, format!("Riadok piesne číslo {}", i + 1))).collect();
    FOUND.lock().unwrap().push(((title.into(), artist.into()), Some(Arc::new(l))));
}

/// What the song may be called there. Videos often carry the artist in their name.
fn guesses(title: &str, artist: &str) -> Vec<(String, String)> {
    let artist = artist.trim().trim_end_matches(" - Topic").trim_end_matches("VEVO").trim();
    let title = plain(title);
    let mut v = vec![];
    if !artist.is_empty() {
        v.push((title.clone(), artist.to_string()));
    }
    if let Some((a, t)) = title.split_once(" - ") {
        v.push((t.trim().into(), a.trim().into()));
    }
    // `Song - Remastered 2011`, `Song (feat. B)` and `A, B` are often kept there in the short form.
    if let Some((t, a)) = v.first() {
        let lower = t.to_ascii_lowercase();
        let cut = [" (feat", " [feat", " feat.", " (with ", " (ft", " ft.", " - remaster", " - 20", " - 19", " - radio edit", " - single version"];
        let short = cut.iter().filter_map(|c| lower.find(c)).min().map_or(t.as_str(), |i| &t[..i]).trim().to_string();
        let first = a.split([',', ';']).next().unwrap_or(a).trim().to_string();
        if (&short, &first) != (t, a) {
            v.push((short, first));
        }
    }
    v.retain(|(t, a)| !t.is_empty() && !a.is_empty());
    v
}
/// Without remarks such as `(Official Video)`.
fn plain(title: &str) -> String {
    let mut out = String::new();
    let mut rest = title;
    while let Some(i) = rest.find(['(', '[']) {
        let close = if rest[i..].starts_with('(') { ')' } else { ']' };
        let Some(n) = rest[i..].find(close) else { break };
        let inside = rest[i + 1..i + n].to_lowercase();
        out += &rest[..i];
        if !["official", "video", "audio", "lyric", "visualizer", "4k", "hd"].iter().any(|w| inside.contains(w)) {
            out += &rest[i..=i + n];
        }
        rest = &rest[i + n + 1..];
    }
    out += rest;
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn ask(title: &str, artist: &str, length: f64) -> std::io::Result<Option<Lines>> {
    let mut url = format!("https://lrclib.net/api/get?track_name={}&artist_name={}", web_text(title), web_text(artist));
    if length > 1.0 {
        url += &format!("&duration={}", length.round());
    }
    Ok(get(&url)?.and_then(|v| words(&v)))
}
/// Other records of the song: another album, or one with times where the first has none.
fn search(title: &str, artist: &str, length: f64) -> std::io::Result<Option<Lines>> {
    let url = format!("https://lrclib.net/api/search?track_name={}&artist_name={}", web_text(title), web_text(artist));
    Ok(get(&url)?.and_then(|v| nearest(&v, title, artist, length)))
}
fn get(url: &str) -> std::io::Result<Option<serde_json::Value>> {
    let a = web::send(&web::Request { method: "GET", url, headers: vec![], body: vec![] })?;
    match a.status {
        200 => Ok(Some(serde_json::from_slice(&a.body)?)),
        404 | 400 => Ok(None),
        n => Err(std::io::Error::other(format!("answer {n}"))),
    }
}
fn words(v: &serde_json::Value) -> Option<Lines> {
    v["syncedLyrics"].as_str().map(read).filter(|l| !l.is_empty()).map(Arc::new)
}
/// The one nearest in length. The same song often differs by some seconds of silence at its end, and its
/// times still fit; anything under another name has to be as long as the song, or it is another version.
fn nearest(v: &serde_json::Value, title: &str, artist: &str, length: f64) -> Option<Lines> {
    let bare = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let is = |v: &serde_json::Value, key: &str, s: &str| v[key].as_str().is_some_and(|n| bare(n) == bare(s));
    let mut all: Vec<_> = v
        .as_array()?
        .iter()
        .map(|v| (if length > 1.0 { v["duration"].as_f64().map_or(f64::MAX, |d| (d - length).abs()) } else { 0.0 }, v))
        .filter(|(off, v)| *off <= if is(v, "trackName", title) && is(v, "artistName", artist) { 10.0 } else { 3.0 })
        .collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all.into_iter().find_map(|(_, v)| words(v))
}
/// For an address: everything but letters and digits is written as numbers.
pub fn web_text(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Lines such as `[01:02.34] words`; a line may have several times.
fn read(s: &str) -> Vec<(f64, String)> {
    let mut v = vec![];
    for line in s.lines() {
        let (mut rest, mut times) = (line.trim(), vec![]);
        while let Some((t, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            let Some((m, s)) = t.split_once(':') else { break };
            let (Ok(m), Ok(s)) = (m.trim().parse::<u32>(), s.trim().replace(':', ".").parse::<f64>()) else { break };
            times.push(m as f64 * 60.0 + s);
            rest = after.trim_start();
        }
        v.extend(times.into_iter().filter(|t| t.is_finite()).map(|t| (t, rest.to_string())));
    }
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_of_the_lines() {
        let v = read("[ar:Somebody]\n[00:12.50] one\n[01:02.00][00:40.1]again\n[00:20.00]\nno time\n[x:y] z");
        assert_eq!(v, [(12.5, "one".into()), (20.0, String::new()), (40.1, "again".into()), (62.0, "again".into())]);
    }

    #[test]
    fn names_of_videos() {
        assert_eq!(guesses("Aurora Lane - City Lights (Official Video) [4K]", "AuroraLaneVEVO"), [("Aurora Lane - City Lights".into(), "AuroraLane".into()), ("City Lights".into(), "Aurora Lane".into())]);
        assert_eq!(guesses("Lights (Part II)", "Aurora Lane - Topic"), [("Lights (Part II)".into(), "Aurora Lane".into())]);
        assert!(guesses("Something", "").is_empty());
        assert_eq!(guesses("City Lights (feat. Tom) - Remastered 2011", "Aurora Lane, Tom").last(), Some(&("City Lights".into(), "Aurora Lane".into())));
    }

    #[test]
    fn as_long_as_the_song() {
        let song = |name: &str, d: f64, l: Option<&str>| serde_json::json!({"trackName": name, "artistName": "Aurora Lane", "duration": d, "syncedLyrics": l});
        let v = serde_json::json!([song("City Lights", 240.0, Some("[00:01.00]long")), song("City Lights", 189.0, None), song("City Lights", 195.0, Some("[00:02.00]right")), song("City Lights (Live)", 193.0, Some("[00:03.00]live"))]);
        let find = |title, length| nearest(&v, title, "aurora lane", length).map(|l| l[0].1.clone());
        assert_eq!(find("city lights", 189.2).as_deref(), Some("right"));
        assert_eq!(find("City Lights (Live)", 189.0).as_deref(), Some("live"));
        assert!(find("city lights", 100.0).is_none() && find("Lights", 189.0).is_none());
    }

    #[test]
    fn names_in_addresses() {
        assert_eq!(web_text("Ž & a"), "%C5%BD%20%26%20a");
    }
}
