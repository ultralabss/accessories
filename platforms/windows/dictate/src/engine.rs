//! Speech to text with sherpa-onnx, loaded from the downloaded files. Only the few functions and
//! fields that are needed; their places in the structure belong to version 2.0.4 (`fetch::FILES`).
use std::{ffi::*, path::Path};
use windows::{
    core::*,
    Win32::System::LibraryLoader::*,
};

/// `SherpaOnnxOfflineRecognizerConfig` of 2.0.4 on 64-bit systems; zero means the default.
const SIZE: usize = 640;
mod place {
    pub const RATE: usize = 0;
    pub const BANDS: usize = 4;
    pub const ENCODER: usize = 8;
    pub const DECODER: usize = 16;
    pub const JOINER: usize = 24;
    pub const TOKENS: usize = 104;
    pub const THREADS: usize = 112;
    pub const PROVIDER: usize = 120;
    pub const TYPE: usize = 128;
    pub const METHOD: usize = 544;
}

type Ptr = *mut c_void;
struct Api {
    make: unsafe extern "C" fn(*const u8) -> Ptr,
    free: unsafe extern "C" fn(Ptr),
    stream: unsafe extern "C" fn(Ptr) -> Ptr,
    feed: unsafe extern "C" fn(Ptr, i32, *const f32, i32),
    decode: unsafe extern "C" fn(Ptr, Ptr),
    /// The text is the first field of the result.
    result: unsafe extern "C" fn(Ptr) -> *const *const c_char,
    free_result: unsafe extern "C" fn(*const *const c_char),
    free_stream: unsafe extern "C" fn(Ptr),
}

pub struct Engine {
    api: Api,
    rec: Ptr,
}

/// Half of the processor at most, so that the computer stays usable.
fn threads() -> i32 {
    (std::thread::available_parallelism().map_or(4, |n| n.get()) / 2).clamp(2, 6) as i32
}

impl Engine {
    pub fn load(dir: &Path) -> Result<Engine> {
        unsafe {
            // The runtime of the same name that comes with Windows is older.
            let open = |n: &str| LoadLibraryExW(&HSTRING::from(dir.join(n).as_os_str()), None, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32);
            open("onnxruntime.dll")?;
            let lib = open("sherpa-onnx-c-api.dll")?;
            macro_rules! get {
                ($n:literal) => {
                    std::mem::transmute(GetProcAddress(lib, s!($n)).ok_or_else(Error::from_thread)?)
                };
            }
            let api = Api {
                make: get!("SherpaOnnxCreateOfflineRecognizer"),
                free: get!("SherpaOnnxDestroyOfflineRecognizer"),
                stream: get!("SherpaOnnxCreateOfflineStream"),
                feed: get!("SherpaOnnxAcceptWaveformOffline"),
                decode: get!("SherpaOnnxDecodeOfflineStream"),
                result: get!("SherpaOnnxGetOfflineStreamResult"),
                free_result: get!("SherpaOnnxDestroyOfflineRecognizerResult"),
                free_stream: get!("SherpaOnnxDestroyOfflineStream"),
            };
            // Names without a folder: what the library does with letters outside of ASCII in a user's name does not matter then.
            let _ = std::env::set_current_dir(dir);
            let mut c = [0u64; SIZE / 8];
            let b = c.as_mut_ptr() as *mut u8;
            let int = |at: usize, v: i32| (b.add(at) as *mut i32).write(v);
            let text = |at: usize, v: &'static CStr| (b.add(at) as *mut *const c_char).write(v.as_ptr());
            int(place::RATE, 16_000);
            int(place::BANDS, 80);
            int(place::THREADS, threads());
            text(place::ENCODER, c"encoder.int8.onnx");
            text(place::DECODER, c"decoder.int8.onnx");
            text(place::JOINER, c"joiner.int8.onnx");
            text(place::TOKENS, c"tokens.txt");
            text(place::PROVIDER, c"cpu");
            text(place::TYPE, c"nemo_transducer");
            text(place::METHOD, c"greedy_search");
            let rec = (api.make)(b);
            if rec.is_null() {
                return Err(Error::new(windows::Win32::Foundation::E_FAIL, "the model was refused"));
            }
            Ok(Engine { api, rec })
        }
    }

    /// 16 kHz, one channel.
    pub fn text(&self, x: &[f32]) -> String {
        let s = self.once(x);
        if !s.is_empty() || x.len() < 8000 {
            return s;
        }
        // Now and then the model gives up on a good recording; a little silence before it is enough.
        let mut y = vec![0.0; 6400];
        y.extend_from_slice(x);
        self.once(&y)
    }
    fn once(&self, x: &[f32]) -> String {
        let a = &self.api;
        unsafe {
            let s = (a.stream)(self.rec);
            if s.is_null() {
                return String::new();
            }
            (a.feed)(s, 16_000, x.as_ptr(), x.len() as i32);
            (a.decode)(self.rec, s);
            let r = (a.result)(s);
            let mut out = String::new();
            if !r.is_null() {
                if !(*r).is_null() {
                    out = CStr::from_ptr(*r).to_string_lossy().trim().into();
                }
                (a.free_result)(r);
            }
            (a.free_stream)(s);
            out
        }
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        unsafe { (self.api.free)(self.rec) };
    }
}
