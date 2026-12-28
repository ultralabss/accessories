//! Now playing, from the Windows media session (Spotify, browsers, players).
use std::{
    sync::{
        mpsc::{channel, Receiver, Sender},
        Arc, Mutex,
    },
    time::Duration,
};
use windows::{
    core::*,
    Foundation::TypedEventHandler,
    Media::Control::*,
    Storage::Streams::DataReader,
    Win32::{
        Foundation::*,
        System::{
            SystemInformation::GetSystemTimeAsFileTime,
            WinRT::{RoInitialize, RO_INIT_MULTITHREADED},
        },
        UI::WindowsAndMessaging::PostMessageW,
    },
};

pub enum Cmd {
    Session,
    Track,
    State,
    Toggle,
    Next,
    Prev,
    Seek(f64),
}

#[derive(Clone, Default)]
pub struct Media {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub duration: f64,
    /// Position in seconds at `stamp`.
    pub position: f64,
    pub stamp: f64,
    pub art: Option<Arc<Vec<u8>>>,
    pub art_id: u32,
}

impl Media {
    pub fn now(&self) -> f64 {
        let p = if self.playing { self.position + (unix_like_now() - self.stamp).max(0.0) } else { self.position };
        p.clamp(0.0, self.duration.max(0.0))
    }
}

/// Seconds on the clock WinRT uses for DateTime.
pub fn unix_like_now() -> f64 {
    let f = unsafe { GetSystemTimeAsFileTime() };
    (((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64) as f64 / 1e7
}

pub type Slot = Arc<Mutex<Option<Media>>>;

pub fn start(hwnd: HWND, msg: u32, slot: Slot) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let (tx2, hwnd) = (tx.clone(), hwnd.0 as isize);
    std::thread::spawn(move || {
        if let Err(e) = run(hwnd, msg, slot, tx2, rx) {
            crate::log(&format!("media: {e}"));
        }
    });
    tx
}

fn art(p: &GlobalSystemMediaTransportControlsSessionMediaProperties) -> Result<Vec<u8>> {
    let s = p.Thumbnail()?.OpenReadAsync()?.join()?;
    let n = s.Size()? as u32;
    if n == 0 || n > 16 << 20 {
        return Err(E_FAIL.into());
    }
    let r = DataReader::CreateDataReader(&s.GetInputStreamAt(0)?)?;
    let got = r.LoadAsync(n)?.join()?;
    let mut v = vec![0; got as usize];
    r.ReadBytes(&mut v)?;
    Ok(v)
}

fn run(hwnd: isize, msg: u32, slot: Slot, tx: Sender<Cmd>, rx: Receiver<Cmd>) -> Result<()> {
    unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
    let mgr = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.join()?;
    let t = tx.clone();
    mgr.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
        let _ = t.send(Cmd::Session);
        Ok(())
    }))?;
    let mut ses: Option<GlobalSystemMediaTransportControlsSession> = None;
    let mut tokens = (0i64, 0i64, 0i64);
    let mut m = Media::default();
    let _ = tx.send(Cmd::Session);
    while let Ok(first) = rx.recv() {
        // Players fire several events per change, so read once per burst.
        if matches!(first, Cmd::Session | Cmd::Track | Cmd::State) {
            std::thread::sleep(Duration::from_millis(50));
        }
        let (mut session, mut track, mut state) = (false, false, false);
        for c in std::iter::once(first).chain(rx.try_iter()) {
            let s = ses.as_ref();
            match c {
                Cmd::Session => session = true,
                Cmd::Track => track = true,
                Cmd::State => state = true,
                Cmd::Toggle => drop(s.map(|s| s.TryTogglePlayPauseAsync())),
                Cmd::Next => drop(s.map(|s| s.TrySkipNextAsync())),
                Cmd::Prev => drop(s.map(|s| s.TrySkipPreviousAsync())),
                Cmd::Seek(t) => drop(s.map(|s| s.TryChangePlaybackPositionAsync((t * 1e7) as i64))),
            }
        }
        if session {
            if let Some(o) = ses.take() {
                let _ = o.RemoveMediaPropertiesChanged(tokens.0);
                let _ = o.RemovePlaybackInfoChanged(tokens.1);
                let _ = o.RemoveTimelinePropertiesChanged(tokens.2);
            }
            ses = mgr.GetCurrentSession().ok();
            if let Some(s) = &ses {
                let (a, b, c) = (tx.clone(), tx.clone(), tx.clone());
                tokens.0 = s.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
                    let _ = a.send(Cmd::Track);
                    Ok(())
                }))?;
                tokens.1 = s.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
                    let _ = b.send(Cmd::State);
                    Ok(())
                }))?;
                tokens.2 = s.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| {
                    let _ = c.send(Cmd::State);
                    Ok(())
                }))?;
            }
            (track, state) = (true, true);
        }
        let Some(s) = &ses else {
            m = Media { art_id: m.art_id + 1, ..Default::default() };
            *slot.lock().unwrap() = None;
            post(hwnd, msg);
            continue;
        };
        if track {
            if let Ok(p) = s.TryGetMediaPropertiesAsync().and_then(|o| o.join()) {
                m.title = p.Title().map(|t| t.to_string()).unwrap_or_default();
                m.artist = p.Artist().map(|t| t.to_string()).unwrap_or_default();
                let a = art(&p).ok();
                if a.as_deref() != m.art.as_deref().map(|v| v.as_slice()) {
                    m.art = a.map(Arc::new);
                    m.art_id += 1;
                }
            }
        }
        if state || track {
            m.playing = s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|x| x == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);
            if let Ok(t) = s.GetTimelineProperties() {
                let sec = |v: Result<windows::Foundation::TimeSpan>| v.map(|v| v.Duration as f64 / 1e7).unwrap_or(0.0);
                m.duration = sec(t.EndTime()) - sec(t.StartTime());
                m.position = sec(t.Position());
                m.stamp = t.LastUpdatedTime().map(|v| v.UniversalTime as f64 / 1e7).unwrap_or(0.0);
                if m.stamp < 1e9 {
                    m.stamp = unix_like_now();
                }
            }
            *slot.lock().unwrap() = (!m.title.is_empty()).then(|| m.clone());
            post(hwnd, msg);
        }
    }
    Ok(())
}

fn post(hwnd: isize, msg: u32) {
    let _ = unsafe { PostMessageW(Some(HWND(hwnd as _)), msg, WPARAM(0), LPARAM(0)) };
}
