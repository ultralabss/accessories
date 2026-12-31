//! The microphone, as 16 kHz in one channel. Nothing is written to the disk.
use std::sync::{
    atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
    Arc, Mutex,
};
use windows::{
    core::*,
    Win32::{Foundation::*, Media::Audio::*, System::Com::*},
};

#[derive(Default)]
pub struct Tape {
    pub samples: Mutex<Vec<f32>>,
    /// Loudness now, bits of an `f32`.
    level: AtomicU32,
    pub stop: AtomicBool,
    pub error: Mutex<Option<Error>>,
}
impl Tape {
    pub fn level(&self) -> f32 {
        f32::from_bits(self.level.load(Relaxed))
    }
}

pub fn record() -> Arc<Tape> {
    let t = Arc::new(Tape::default());
    let u = t.clone();
    std::thread::spawn(move || {
        if let Err(e) = run(&u) {
            *u.error.lock().unwrap() = Some(e);
        }
    });
    t
}

fn run(t: &Tape) -> Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let client: IAudioClient = en.GetDefaultAudioEndpoint(eCapture, eConsole)?.Activate(CLSCTX_ALL, None)?;
        // 3 is floating point numbers; Windows converts from what the device has.
        let f = WAVEFORMATEX { wFormatTag: 3, nChannels: 1, nSamplesPerSec: 16_000, nAvgBytesPerSec: 64_000, nBlockAlign: 4, wBitsPerSample: 32, cbSize: 0 };
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 5_000_000, 0, &f, None)?;
        let c: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        while !t.stop.load(Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(15));
            take(&c, t)?;
        }
        // The last word is still on its way.
        std::thread::sleep(std::time::Duration::from_millis(30));
        take(&c, t)?;
        client.Stop()
    }
}
unsafe fn take(c: &IAudioCaptureClient, t: &Tape) -> Result<()> {
    unsafe {
        while c.GetNextPacketSize()? > 0 {
            let (mut p, mut n, mut flags) = (std::ptr::null_mut(), 0, 0);
            c.GetBuffer(&mut p, &mut n, &mut flags, None, None)?;
            let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
            let mut s = t.samples.lock().unwrap();
            let from = s.len();
            if silent || p.is_null() {
                s.resize(from + n as usize, 0.0);
            } else {
                s.extend_from_slice(std::slice::from_raw_parts(p as *const f32, n as usize));
            }
            let new = &s[from..];
            let l = (new.iter().map(|v| v * v).sum::<f32>() / new.len().max(1) as f32).sqrt();
            t.level.store(l.to_bits(), Relaxed);
            drop(s);
            c.ReleaseBuffer(n)?;
        }
        Ok(())
    }
}

/// Windows does not let this program to the microphone.
pub fn refused(e: &Error) -> bool {
    e.code() == E_ACCESSDENIED
}
