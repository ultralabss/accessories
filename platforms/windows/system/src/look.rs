//! Light or dark, transparency and the wallpaper.
use crate::{on, os, rules, say, text, Res};
use serde_json::{json, Value};
use windows::Win32::{System::Com::*, UI::{Shell::{Common::COMDLG_FILTERSPEC, *}, WindowsAndMessaging::GetForegroundWindow}};
use windows_core::{w, Result, HSTRING, PCWSTR};
use windows_registry::CURRENT_USER;

const THEME: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const FITS: [(&str, DESKTOP_WALLPAPER_POSITION); 6] = [("fill", DWPOS_FILL), ("fit", DWPOS_FIT), ("stretch", DWPOS_STRETCH), ("center", DWPOS_CENTER), ("tile", DWPOS_TILE), ("span", DWPOS_SPAN)];

fn flag(name: &str) -> bool {
    CURRENT_USER.open(THEME).and_then(|k| k.get_u32(name)).unwrap_or(1) != 0
}
fn walls() -> Result<IDesktopWallpaper> {
    unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL) }
}

pub fn read() -> Res<Value> {
    let fit = walls().and_then(|w| unsafe { w.GetPosition() }).ok().and_then(|p| FITS.iter().find(|f| f.1 == p)).map(|f| f.0);
    Ok(json!({ "apps_dark": !flag("AppsUseLightTheme"), "system_dark": !flag("SystemUsesLightTheme"), "glass": flag("EnableTransparency"), "fit": fit }))
}

/// The picture as Windows has prepared it for the desktop. Read apart from the rest, because it is large.
pub fn wallpaper() -> Res<Value> {
    let p = std::path::PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Windows\Themes\TranscodedWallpaper");
    let small = std::fs::metadata(&p).is_ok_and(|m| m.len() < 16 << 20);
    let b = if small { std::fs::read(&p).unwrap_or_default() } else { vec![] };
    Ok(match rules::picture(&b) {
        Some(kind) => json!(format!("data:{kind};base64,{}", rules::base64(&b))),
        None => Value::Null,
    })
}

/// Windows' own window for choosing a file. Its thread must be of the older kind.
fn choose() -> Res<Option<String>> {
    let owner = unsafe { GetForegroundWindow() }.0 as isize;
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let go = || -> Result<Option<String>> {
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)?;
            d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("JPG, PNG, BMP, WebP, HEIC"), pszSpec: w!("*.jpg;*.jpeg;*.png;*.bmp;*.webp;*.heic;*.tif;*.tiff;*.gif") }])?;
            if let Ok(p) = SHCreateItemFromParsingName::<_, _, IShellItem>(w!("shell:My Pictures"), None) {
                let _ = d.SetDefaultFolder(&p);
            }
            // Cancelled is no error.
            if d.Show(Some(windows::Win32::Foundation::HWND(owner as _))).is_err() {
                return Ok(None);
            }
            let p = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            Ok(Some(s))
        };
        let r = go().map_err(say);
        CoUninitialize();
        r
    }).join().map_err(|_| "the window for files failed".to_string())?
}

pub fn set(name: &str, v: &Value) -> Res<()> {
    let put = |name: &str, light: bool| CURRENT_USER.create(THEME).and_then(|k| k.set_u32(name, light as u32)).map_err(say);
    match name {
        "apps_dark" => put("AppsUseLightTheme", !on(v)?)?,
        "system_dark" => put("SystemUsesLightTheme", !on(v)?)?,
        "dark" => {
            let light = !on(v)?;
            put("AppsUseLightTheme", light)?;
            put("SystemUsesLightTheme", light)?;
        }
        "glass" => put("EnableTransparency", on(v)?)?,
        "fit" => {
            let want = text(v)?;
            let f = FITS.iter().find(|f| f.0 == want).ok_or("invalid value")?;
            return walls().and_then(|w| unsafe { w.SetPosition(f.1) }).map_err(say);
        }
        "wallpaper" => {
            let Some(p) = choose()? else { return Ok(()) };
            let p = HSTRING::from(p);
            // For all screens.
            return walls().and_then(|w| unsafe { w.SetWallpaper(PCWSTR::null(), PCWSTR(p.as_ptr())) }).map_err(say);
        }
        _ => return Err("unknown setting".into()),
    }
    os::tell("ImmersiveColorSet");
    Ok(())
}
