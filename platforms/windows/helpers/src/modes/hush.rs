//! Programs put away by a mode make no sound. Windows remembers that a program is muted, also after it has ended, so
//! those still to be given their sound back are kept in a file until they make one again.
use super::file;
use std::{
    collections::BTreeSet,
    sync::mpsc::{channel, RecvTimeoutError, Sender},
    time::Duration,
};
use windows::{
    core::*,
    Win32::{Media::Audio::*, System::Com::*},
};

const NOTE: &str = "modes.muted.txt";

fn each(mut f: impl FnMut(&str, &ISimpleAudioVolume)) -> Result<()> {
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let devices = all.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for d in 0..devices.GetCount()? {
            let Ok(list) = devices.Item(d).and_then(|d| d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)).and_then(|m| m.GetSessionEnumerator()) else { continue };
            for n in 0..list.GetCount()? {
                let one = || -> Result<(u32, ISimpleAudioVolume)> {
                    let s = list.GetSession(n)?;
                    Ok((s.cast::<IAudioSessionControl2>()?.GetProcessId()?, s.cast()?))
                };
                if let Ok((pid, v)) = one() {
                    if let Some(key) = (pid != 0).then(|| ultra_lock::of_process(pid)).flatten() {
                        f(&key, &v);
                    }
                }
            }
        }
    }
    Ok(())
}

/// `ours` are those we have muted; one the user had muted before is left alone.
fn look(want: &BTreeSet<String>, ours: &mut BTreeSet<String>) -> Result<()> {
    let (mut muted, mut freed) = (BTreeSet::new(), BTreeSet::new());
    each(|key, v| unsafe {
        let off = v.GetMute().is_ok_and(|m| m.as_bool());
        if want.contains(key) {
            if !off && v.SetMute(true, std::ptr::null()).is_ok() {
                muted.insert(key.to_string());
            }
        } else if ours.contains(key) && (!off || v.SetMute(false, std::ptr::null()).is_ok()) {
            freed.insert(key.to_string());
        }
    })?;
    let was = ours.clone();
    ours.extend(muted);
    ours.retain(|k| !freed.contains(k));
    if *ours != was {
        let r = if ours.is_empty() { file::remove(NOTE); Ok(()) } else { file::write(NOTE, &ours.iter().cloned().collect::<Vec<_>>().join("\n")) };
        if let Err(e) = r {
            crate::log(&format!("modes: {NOTE}: {e}"));
        }
    }
    Ok(())
}

pub struct Hush(Option<(Sender<Vec<String>>, std::thread::JoinHandle<()>)>);
impl Hush {
    pub fn start() -> Hush {
        let mut ours: BTreeSet<String> = file::read(NOTE).unwrap_or_default().lines().map(String::from).filter(|l| !l.is_empty()).collect();
        let (tx, rx) = channel::<Vec<String>>();
        let thread = std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let mut want = BTreeSet::new();
            loop {
                // A program may begin to play later.
                let wait = if !want.is_empty() { 3 } else if !ours.is_empty() { 20 } else { 86_400 };
                let end = match rx.recv_timeout(Duration::from_secs(wait)) {
                    Ok(w) => {
                        want = w.into_iter().collect();
                        false
                    }
                    Err(RecvTimeoutError::Timeout) => false,
                    Err(RecvTimeoutError::Disconnected) => {
                        want.clear();
                        true
                    }
                };
                if !want.is_empty() || !ours.is_empty() {
                    if let Err(e) = look(&want, &mut ours) {
                        crate::log(&format!("modes: sound of programs: {e}"));
                    }
                }
                if end {
                    return;
                }
            }
        });
        Hush(Some((tx, thread)))
    }
    pub fn set(&self, keys: Vec<String>) {
        if let Some((tx, _)) = &self.0 {
            let _ = tx.send(keys);
        }
    }
    pub fn stop(mut self) {
        if let Some((tx, h)) = self.0.take() {
            drop(tx);
            let _ = h.join();
        }
    }
}
