//! The master volume, looked after by a thread of its own: Windows' sound service may take its
//! time, such as while headphones connect.
use crate::audio::Audio;
use std::sync::mpsc::{channel, Sender};
use windows::Win32::{Foundation::*, System::Com::*, UI::WindowsAndMessaging::PostMessageW};

pub enum Cmd {
    Set(f32),
    Mute(bool),
    /// Another device.
    Renew,
}
/// Stands for no sound device at all.
pub const NONE: usize = usize::MAX;

/// `volume` is posted with the volume in thousandths and whether it is muted, `device` when there is another device.
pub fn start(owner: HWND, volume: u32, device: u32) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let owner = owner.0 as isize;
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let hwnd = HWND(owner as _);
        let mut audio = Audio::new(hwnd, volume, device).map_err(|e| crate::log(&format!("audio: {e}"))).ok();
        let tell = |a: &Option<Audio>| {
            let (v, off) = a.as_ref().and_then(|a| a.volume()).map_or((NONE, false), |(v, off)| ((v * 1000.0).round() as usize, off));
            let _ = unsafe { PostMessageW(Some(hwnd), volume, WPARAM(v), LPARAM(off as _)) };
        };
        tell(&audio);
        while let Ok(mut c) = rx.recv() {
            // Of a slider on the move only the last place counts.
            while let Cmd::Set(_) = c {
                match rx.try_recv() {
                    Ok(next @ Cmd::Set(_)) => c = next,
                    Ok(next) => {
                        apply(&mut audio, c);
                        c = next;
                    }
                    Err(_) => break,
                }
            }
            let renew = matches!(c, Cmd::Renew);
            apply(&mut audio, c);
            if renew {
                tell(&audio);
            }
        }
    });
    tx
}
fn apply(audio: &mut Option<Audio>, c: Cmd) {
    let Some(a) = audio else { return };
    match c {
        Cmd::Set(v) => a.set_volume(v),
        Cmd::Mute(on) => a.set_mute(on),
        Cmd::Renew => a.reconnect(),
    }
}
