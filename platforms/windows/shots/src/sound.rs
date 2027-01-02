//! What is heard in a video: everything the computer plays, and the microphone.
use crate::track::{self, Clock, Mixer};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Win32::{
        Media::Audio::*,
        System::{Com::*, Performance::*},
    },
};

/// Seconds of the clock that Windows also puts on sound.
pub fn now() -> f64 {
    let (mut t, mut f) = (0, 1);
    unsafe {
        let _ = QueryPerformanceCounter(&mut t);
        let _ = QueryPerformanceFrequency(&mut f);
    }
    t as f64 / f as f64
}

/// Listens until `stop`, into the track `n`.
pub fn listen(mic: bool, n: usize, to: Arc<Mutex<Mixer>>, clock: Arc<Mutex<Clock>>, stop: Arc<AtomicBool>) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut said = false;
        while !stop.load(Relaxed) {
            // Ends when headphones are connected or the device goes away; then the next one is heard.
            if let Err(e) = run(mic, n, &to, &clock, &stop) {
                if !std::mem::replace(&mut said, true) {
                    crate::log(&format!("sound, microphone {mic}: {e}"));
                }
                for _ in 0..10 {
                    if !stop.load(Relaxed) {
                        std::thread::sleep(Duration::from_millis(50));
                    }
                }
            }
        }
    })
}

fn run(mic: bool, n: usize, to: &Mutex<Mixer>, clock: &Mutex<Clock>, stop: &AtomicBool) -> Result<()> {
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let find = || en.GetDefaultAudioEndpoint(if mic { eCapture } else { eRender }, eConsole);
        let id = |d: &IMMDevice| -> Result<String> {
            let p = d.GetId()?;
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            Ok(s)
        };
        let device = find()?;
        let own = id(&device)?;
        let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
        // 3 is floating point numbers; Windows converts from what the device has.
        let f = WAVEFORMATEX { wFormatTag: 3, nChannels: 2, nSamplesPerSec: track::RATE, nAvgBytesPerSec: track::RATE * 8, nBlockAlign: 8, wBitsPerSample: 32, cbSize: 0 };
        let back = if mic { 0 } else { AUDCLNT_STREAMFLAGS_LOOPBACK };
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, back | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 5_000_000, 0, &f, None)?;
        let c: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        let mut looked = Instant::now();
        while !stop.load(Relaxed) {
            std::thread::sleep(Duration::from_millis(10));
            while c.GetNextPacketSize()? > 0 {
                let (mut p, mut count, mut flags, mut at) = (std::ptr::null_mut(), 0, 0, 0u64);
                c.GetBuffer(&mut p, &mut count, &mut flags, None, Some(&mut at))?;
                let is = |f: _AUDCLNT_BUFFERFLAGS| flags & f.0 as u32 != 0;
                let t = if is(AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR) || at == 0 { now() - count as f64 / track::RATE as f64 } else { at as f64 / 1e7 };
                if !is(AUDCLNT_BUFFERFLAGS_SILENT) && !p.is_null() {
                    let place = clock.lock().unwrap().place(t);
                    if let Some(x) = place {
                        to.lock().unwrap().tracks[n].push(x, std::slice::from_raw_parts(p as *const [f32; 2], count as usize));
                    }
                }
                c.ReleaseBuffer(count)?;
            }
            if looked.elapsed() > Duration::from_secs(1) {
                looked = Instant::now();
                if find().and_then(|d| id(&d)).is_ok_and(|d| d != own) {
                    break;
                }
            }
        }
        client.Stop()
    }
}
