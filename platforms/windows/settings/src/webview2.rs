//! Keeps the program in one file. The GNU toolchain cannot link Microsoft's static WebView2 loader,
//! so the DLL travels inside the program and is put on disk when the window opens.
//! These functions take the place of the imports, so Windows does not look for the DLL at start.
use std::{ffi::c_void, fs, io, mem::transmute, path::PathBuf, sync::OnceLock};
use windows::{
    core::{s, HSTRING, PCSTR, PCWSTR, PWSTR},
    Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW},
};

static DLL: &[u8] = include_bytes!(env!("WEBVIEW2_LOADER"));

/// Our own copy of the loader, written again unless it is exactly the one inside.
fn file() -> io::Result<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or(io::ErrorKind::NotFound)?).join("Ultra Accessories");
    let path = dir.join("WebView2Loader.dll");
    if fs::read(&path).is_ok_and(|b| b == DLL) {
        return Ok(path);
    }
    fs::create_dir_all(&dir)?;
    let new = dir.join(format!("WebView2Loader.{}.tmp", std::process::id()));
    fs::write(&new, DLL)?;
    fs::rename(&new, &path)?;
    Ok(path)
}

fn function(name: PCSTR) -> Option<unsafe extern "system" fn() -> isize> {
    static MODULE: OnceLock<Option<usize>> = OnceLock::new();
    let module = (*MODULE.get_or_init(|| {
        let path = file().ok()?;
        unsafe { LoadLibraryW(&HSTRING::from(path.as_path())) }.ok().map(|m| m.0 as usize)
    }))?;
    unsafe { GetProcAddress(windows::Win32::Foundation::HMODULE(module as _), name) }
}

/// ERROR_MOD_NOT_FOUND as an HRESULT.
const MISSING: i32 = 0x8007_007E_u32 as i32;

#[no_mangle]
unsafe extern "system" fn CreateCoreWebView2EnvironmentWithOptions(browser: PCWSTR, data: PCWSTR, options: *mut c_void, done: *mut c_void) -> i32 {
    type F = unsafe extern "system" fn(PCWSTR, PCWSTR, *mut c_void, *mut c_void) -> i32;
    match function(s!("CreateCoreWebView2EnvironmentWithOptions")) {
        Some(f) => unsafe { transmute::<_, F>(f)(browser, data, options, done) },
        None => MISSING,
    }
}

#[no_mangle]
unsafe extern "system" fn GetAvailableCoreWebView2BrowserVersionString(browser: PCWSTR, version: *mut PWSTR) -> i32 {
    type F = unsafe extern "system" fn(PCWSTR, *mut PWSTR) -> i32;
    match function(s!("GetAvailableCoreWebView2BrowserVersionString")) {
        Some(f) => unsafe { transmute::<_, F>(f)(browser, version) },
        None => MISSING,
    }
}
