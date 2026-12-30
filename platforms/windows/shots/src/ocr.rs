//! Reads text in a picture with the recogniser that is part of Windows. It works without the
//! internet, and the picture never leaves the computer.
use crate::{paint::Picture, words};
use windows::{
    core::*,
    Globalization::Language,
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
};

/// Whether Windows can read a language, `sk`. Others with Latin letters are read as well, but their
/// accents get lost.
pub fn reads(lang: &str) -> bool {
    OcrEngine::AvailableRecognizerLanguages().is_ok_and(|l| l.into_iter().any(|l| l.LanguageTag().is_ok_and(|t| t.to_string().starts_with(lang))))
}
fn engine() -> Result<OcrEngine> {
    // Slovak also reads English and Czech letters; the other way round accents get lost.
    if crate::slovak() {
        if let Ok(e) = Language::CreateLanguage(&HSTRING::from("sk")).and_then(|l| OcrEngine::TryCreateFromLanguage(&l)) {
            return Ok(e);
        }
    }
    OcrEngine::TryCreateFromUserProfileLanguages().or_else(|_| {
        // None of the user's languages can be read, but another one can.
        let l = OcrEngine::AvailableRecognizerLanguages()?.GetAt(0)?;
        OcrEngine::TryCreateFromLanguage(&l)
    })
}

/// The lines of a picture with the places of their words, in its pixels.
pub fn read(p: &Picture) -> Result<Vec<words::Line>> {
    let e = engine()?;
    let most = OcrEngine::MaxImageDimension()? as i32;
    let (q, k) = words::prepare(p, most);
    let w = DataWriter::new()?;
    w.WriteBytes(&q.px)?;
    let b = SoftwareBitmap::CreateCopyFromBuffer(&w.DetachBuffer()?, BitmapPixelFormat::Bgra8, q.w, q.h)?;
    let r = e.RecognizeAsync(&b)?.join()?;
    let mut out = vec![];
    for l in r.Lines()? {
        let mut line = words::Line::default();
        for w in l.Words()? {
            let (t, r) = (w.Text()?.to_string(), w.BoundingRect()?);
            line.words.push(words::Word { t, r: [r.X, r.Y, r.Width, r.Height].map(|v| v / k) });
        }
        out.push(line);
    }
    Ok(words::order(out))
}
