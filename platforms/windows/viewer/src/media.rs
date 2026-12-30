//! What the page shows: pictures and videos as they are on the disk, in parts where asked, and pictures that only
//! Windows can read, turned into a JPEG. Nothing but files of our types and subtitles is given out.
use crate::model::{self, Kind};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
};
use tauri::http::{Request, Response, StatusCode};
use ultra_files::shell::{sta, text, Res};
use windows::{
    core::{w, Interface, Result, HSTRING},
    Win32::{
        Foundation::{E_FAIL, GENERIC_READ, SIZE},
        Graphics::{
            Gdi::{DeleteObject, GetObjectW, BITMAP},
            Imaging::*,
        },
        System::Com::{StructuredStorage::*, *},
        UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SHCreateMemStream, SIIGBF_THUMBNAILONLY},
    },
};

/// The most of a video that is read at once.
const PART: u64 = 2 << 20;
/// Browsers show no larger pictures than about this, and nobody sees more.
const SIDE: u32 = 8192;

pub fn answer(q: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let path = model::decode(q.uri().path().trim_start_matches('/'));
    let r = Response::builder().header("Access-Control-Allow-Origin", "*").header("Access-Control-Expose-Headers", "Content-Range, Content-Length");
    let none = |code: StatusCode| Response::builder().status(code).header("Access-Control-Allow-Origin", "*").header("Cache-Control", "no-store").body(vec![]).expect("a plain answer");
    let words = [".srt", ".vtt"].iter().any(|e| path.to_lowercase().ends_with(e));
    let Some((mime, video)) = model::kind(&path).map(|t| (t.mime, t.kind == Kind::Video)).or(words.then_some(("text/plain", false))) else { return none(StatusCode::FORBIDDEN) };
    if mime.is_empty() {
        return match sta(move || jpeg(&path).map_err(text)) {
            Ok(b) => r.header("Content-Type", "image/jpeg").body(b).expect("a plain answer"),
            Err(e) => {
                eprintln!("picture: {e}");
                none(StatusCode::UNSUPPORTED_MEDIA_TYPE)
            }
        };
    }
    let Ok(mut f) = File::open(&path) else { return none(StatusCode::NOT_FOUND) };
    let size = f.metadata().map(|m| m.len()).unwrap_or(0);
    let r = r.header("Content-Type", mime);
    let asked = q.headers().get("range").and_then(|h| h.to_str().ok()).unwrap_or(if video { "bytes=0-" } else { "" });
    let mut b = vec![];
    match model::range(asked, size, PART) {
        Err(()) => none(StatusCode::RANGE_NOT_SATISFIABLE),
        Ok(Some((from, to))) => {
            if f.seek(SeekFrom::Start(from)).and_then(|_| f.take(to - from + 1).read_to_end(&mut b)).is_err() {
                return none(StatusCode::NOT_FOUND);
            }
            r.status(StatusCode::PARTIAL_CONTENT).header("Accept-Ranges", "bytes").header("Cache-Control", "no-store").header("Content-Range", format!("bytes {from}-{to}/{size}")).body(b).expect("a plain answer")
        }
        Ok(None) => match f.read_to_end(&mut b) {
            Ok(_) => r.body(b).expect("a plain answer"),
            Err(_) => none(StatusCode::NOT_FOUND),
        },
    }
}

/// Which way up the camera held it, from 1 to 8.
unsafe fn side_up(f: &IWICBitmapFrameDecode) -> u16 {
    unsafe {
        let Ok(q) = f.GetMetadataQueryReader() else { return 1 };
        let mut v = PROPVARIANT::default();
        if q.GetMetadataByName(w!("System.Photo.Orientation"), &mut v).is_err() {
            return 1;
        }
        u16::try_from(&v).ok().filter(|o| (1..=8).contains(o)).unwrap_or(1)
    }
}
/// Width and height of the small picture that Explorer shows.
unsafe fn small(path: &str) -> Option<(u32, u32)> {
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
        let h = f.GetImage(SIZE { cx: 96, cy: 96 }, SIIGBF_THUMBNAILONLY).ok()?;
        let mut b = BITMAP::default();
        let n = GetObjectW(h.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as _));
        let _ = DeleteObject(h.into());
        (n != 0).then_some((b.bmWidth.unsigned_abs(), b.bmHeight.unsigned_abs()))
    }
}
/// Any picture Windows has a decoder for, as a JPEG with the right side up.
pub fn jpeg(path: &str) -> Result<Vec<u8>> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let frame = f.CreateDecoderFromFilename(&HSTRING::from(path), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let mut o = side_up(&frame);
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h)?;
        let ext = path.rsplit('.').next().unwrap_or_default().to_lowercase();
        // The decoder of HEIC may have turned the picture already. Explorer's small one shows which way is right.
        if ext.starts_with("hei") && o != 1 {
            let lies = |w: u32, h: u32| w > h;
            let right = small(path).is_some_and(|(tw, th)| o >= 5 && lies(tw, th) != lies(w, h));
            if !right {
                o = 1;
            }
        }
        let mut pic: IWICBitmapSource = frame.cast()?;
        let k = SIDE as f64 / w.max(h).max(1) as f64;
        if k < 1.0 {
            let s = f.CreateBitmapScaler()?;
            s.Initialize(&pic, ((w as f64 * k) as u32).max(1), ((h as f64 * k) as u32).max(1), WICBitmapInterpolationModeFant)?;
            pic = s.cast()?;
        }
        let c = f.CreateFormatConverter()?;
        c.Initialize(&pic, &GUID_WICPixelFormat24bppBGR, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        // Turning asks for the pixels in an order no decoder likes, so they lie in memory first.
        pic = f.CreateBitmapFromSource(&c, WICBitmapCacheOnLoad)?.cast()?;
        // Turned first and then mirrored
        let t = [0, 0, 8, 2, 16, 9, 1, 11, 3][o as usize];
        if t != 0 {
            let r = f.CreateBitmapFlipRotator()?;
            r.Initialize(&pic, WICBitmapTransformOptions(t))?;
            pic = r.cast()?;
        }
        pic.GetSize(&mut w, &mut h)?;
        let out = SHCreateMemStream(None).ok_or(E_FAIL)?;
        let e = f.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null())?;
        e.Initialize(&out, WICBitmapEncoderNoCache)?;
        let (mut to, mut bag) = (None, None);
        e.CreateNewFrame(&mut to, &mut bag)?;
        let to = to.ok_or(E_FAIL)?;
        if let Some(bag) = &bag {
            let mut name: Vec<u16> = "ImageQuality\0".encode_utf16().collect();
            let p = PROPBAG2 { pstrName: windows::core::PWSTR(name.as_mut_ptr()), ..Default::default() };
            let _ = bag.Write(1, &p, &windows::Win32::System::Variant::VARIANT::from(0.93f32));
        }
        to.Initialize(bag.as_ref())?;
        to.SetSize(w, h)?;
        let mut pf = GUID_WICPixelFormat24bppBGR;
        to.SetPixelFormat(&mut pf)?;
        to.WriteSource(&pic, std::ptr::null())?;
        to.Commit()?;
        e.Commit()?;
        let mut s = STATSTG::default();
        out.Stat(&mut s, STATFLAG_NONAME)?;
        let mut b = vec![0u8; s.cbSize as usize];
        out.Seek(0, STREAM_SEEK_SET, None)?;
        let mut n = 0;
        out.Read(b.as_mut_ptr() as _, b.len() as u32, Some(&mut n)).ok()?;
        b.truncate(n as usize);
        Ok(b)
    }
}

/// The beginning and the end of a video, where its parts are named.
pub fn inside(path: &str) -> Res<model::Inside> {
    let e = |e: std::io::Error| e.to_string();
    let mut f = File::open(path).map_err(e)?;
    let size = f.metadata().map_err(e)?.len();
    let mut b = vec![];
    f.by_ref().take(1 << 20).read_to_end(&mut b).map_err(e)?;
    if size > 1 << 20 {
        f.seek(SeekFrom::Start((size - (4 << 20).min(size)).max(1 << 20))).map_err(e)?;
        f.read_to_end(&mut b).map_err(e)?;
    }
    Ok(model::inside(&b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(path: &str, range: Option<&str>) -> Response<Vec<u8>> {
        let p: String = path.bytes().map(|b| format!("%{b:02X}")).collect();
        let mut q = Request::builder().uri(format!("http://media.localhost/{p}?v=1"));
        if let Some(r) = range {
            q = q.header("Range", r);
        }
        answer(&q.body(vec![]).unwrap())
    }
    #[test]
    fn parts_of_a_file() {
        let d = std::env::temp_dir().join(format!("ultra-view-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("čaj 1.mp4").display().to_string();
        std::fs::write(&p, (0..100u8).collect::<Vec<_>>()).unwrap();
        let r = ask(&p, Some("bytes=90-"));
        assert_eq!((r.status().as_u16(), r.body().len(), r.headers()["content-range"].to_str().unwrap()), (206, 10, "bytes 90-99/100"));
        assert_eq!(ask(&p, Some("bytes=100-")).status(), 416);
        assert_eq!(ask(&d.join("no.mp4").display().to_string(), None).status(), 404);
        assert_eq!(ask(r"C:\Windows\win.ini", None).status(), 403);
        std::fs::remove_dir_all(d).unwrap();
    }
    /// A TIFF of 2 x 1 pixels, red and blue, that lies on its side.
    #[test]
    fn tiff_becomes_a_jpeg_the_right_way_up() {
        let mut b = b"II*\0\x0e\0\0\0\xff\0\0\0\0\xff".to_vec();
        let tags: [(u16, u16, u32, u32); 10] = [(256, 3, 1, 2), (257, 3, 1, 1), (258, 3, 1, 8), (259, 3, 1, 1), (262, 3, 1, 2), (273, 4, 1, 8), (274, 3, 1, 6), (277, 3, 1, 3), (278, 3, 1, 1), (279, 4, 1, 6)];
        b.extend((tags.len() as u16).to_le_bytes());
        for (t, k, n, v) in tags {
            b.extend(t.to_le_bytes());
            b.extend(k.to_le_bytes());
            b.extend(n.to_le_bytes());
            b.extend(v.to_le_bytes());
        }
        b.extend([0; 4]);
        let p = std::env::temp_dir().join(format!("ultra-view-{}.tif", std::process::id())).display().to_string();
        std::fs::write(&p, b).unwrap();
        let j = ask(&p, None);
        assert_eq!(j.status(), 200);
        let j = j.into_body();
        assert!(j.starts_with(&[0xff, 0xd8]));
        // Height and width stand in the frame header.
        let at = j.windows(2).position(|w| w[0] == 0xff && matches!(w[1], 0xc0..=0xc2)).unwrap();
        assert_eq!(&j[at + 5..at + 9], &[0, 2, 0, 1]);
        std::fs::remove_file(p).unwrap();
    }
}
