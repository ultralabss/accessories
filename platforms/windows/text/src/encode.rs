//! Bytes to text and back. What is written has the encoding and the line ends the file had.
use encoding_rs::Encoding;
use serde::Serialize;

#[derive(Debug, PartialEq, Serialize)]
pub struct Text {
    pub text: String,
    /// `utf8`, `utf8bom`, `utf16le`, `utf16be` or a label of the encoding standard (`windows-1250`).
    pub enc: String,
    /// `crlf`, `lf` or `cr`. The page works with `\n` alone.
    pub eol: &'static str,
    /// Both kinds are in the file; saving makes them one.
    pub mixed: bool,
}

fn utf16(b: &[u8], big: bool) -> String {
    let u: Vec<u16> = b.chunks_exact(2).map(|c| if big { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) }).collect();
    String::from_utf16_lossy(&u)
}
/// `old` is the encoding for files that are not Unicode, the one Windows uses for old programs. `binary`: this is no text.
pub fn guess(b: &[u8], old: &str) -> Result<String, &'static str> {
    if b.starts_with(&[0xef, 0xbb, 0xbf]) {
        return Ok("utf8bom".into());
    }
    if b.starts_with(&[0xff, 0xfe]) {
        return Ok("utf16le".into());
    }
    if b.starts_with(&[0xfe, 0xff]) {
        return Ok("utf16be".into());
    }
    let head = &b[..b.len().min(8192)];
    let zeros = head.iter().filter(|x| **x == 0).count();
    if zeros > 0 {
        // Letters of European languages have a zero in every other byte.
        let odd = head.iter().skip(1).step_by(2).filter(|x| **x == 0).count();
        let half = head.len() / 2;
        return if half > 1 && odd * 10 > half * 7 && zeros - odd < half / 20 + 1 {
            Ok("utf16le".into())
        } else if half > 1 && (zeros - odd) * 10 > half * 7 && odd < half / 20 + 1 {
            Ok("utf16be".into())
        } else {
            Err("binary")
        };
    }
    match std::str::from_utf8(b) {
        Ok(_) => Ok("utf8".into()),
        Err(_) => {
            let odd = head.iter().filter(|c| **c < 32 && !matches!(**c, b'\t' | b'\n' | b'\r' | 0x0c | 0x1b)).count();
            if odd * 50 > head.len() { Err("binary") } else { Ok(old.into()) }
        }
    }
}
pub fn decode(b: &[u8], enc: &str) -> Text {
    let s = match enc {
        "utf8" | "utf8bom" => String::from_utf8_lossy(b.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(b)).into_owned(),
        "utf16le" => utf16(b.strip_prefix(&[0xff, 0xfe]).unwrap_or(b), false),
        "utf16be" => utf16(b.strip_prefix(&[0xfe, 0xff]).unwrap_or(b), true),
        e => Encoding::for_label(e.as_bytes()).unwrap_or(encoding_rs::WINDOWS_1252).decode_without_bom_handling(b).0.into_owned(),
    };
    let crlf = s.matches("\r\n").count();
    let (lf, cr) = (s.matches('\n').count() - crlf, s.matches('\r').count() - crlf);
    let eol = if crlf >= lf && crlf >= cr && (crlf > 0 || cfg!(windows) && lf + cr == 0) { "crlf" } else if cr > lf { "cr" } else { "lf" };
    let mixed = [crlf, lf, cr].iter().filter(|n| **n > 0).count() > 1;
    let text = if crlf + cr > 0 { s.replace("\r\n", "\n").replace('\r', "\n") } else { s };
    Text { text, enc: enc.into(), eol, mixed }
}
/// `chars`: the encoding has no place for a letter of the text.
pub fn encode(text: &str, enc: &str, eol: &str) -> Result<Vec<u8>, &'static str> {
    let t = match eol {
        "crlf" => text.replace('\n', "\r\n"),
        "cr" => text.replace('\n', "\r"),
        _ => text.into(),
    };
    Ok(match enc {
        "utf8" => t.into_bytes(),
        "utf8bom" => [&[0xef, 0xbb, 0xbf], t.as_bytes()].concat(),
        "utf16le" => std::iter::once(0xfeff).chain(t.encode_utf16()).flat_map(u16::to_le_bytes).collect(),
        "utf16be" => std::iter::once(0xfeff).chain(t.encode_utf16()).flat_map(u16::to_be_bytes).collect(),
        e => {
            let (b, _, lost) = Encoding::for_label(e.as_bytes()).ok_or("encoding")?.encode(&t);
            if lost {
                return Err("chars");
            }
            b.into_owned()
        }
    })
}
/// What was added to the end of a file, up to the last whole line: the text and how many bytes it took.
pub fn added(b: &[u8], enc: &str) -> (String, usize) {
    let n = b.iter().rposition(|c| *c == b'\n').map_or(0, |i| i + 1);
    (decode(&b[..n], enc).text, n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_and_back() {
        for (enc, eol) in [("utf8", "lf"), ("utf8bom", "crlf"), ("utf16le", "crlf"), ("utf16be", "lf"), ("windows-1250", "crlf"), ("iso-8859-2", "cr")] {
            let b = encode("Žltý kôň\nďalší riadok\n", enc, eol).unwrap();
            let found = guess(&b, enc).unwrap();
            assert_eq!(found, enc);
            let t = decode(&b, &found);
            assert_eq!((t.text.as_str(), t.eol, t.mixed), ("Žltý kôň\nďalší riadok\n", eol, false));
            assert_eq!(encode(&t.text, &t.enc, t.eol).unwrap(), b);
        }
    }
    #[test]
    fn what_is_no_text() {
        assert_eq!(guess(b"MZ\x90\x00\x03\x00\x00\x00\x04\x00\x00\x00\xff\xff", "windows-1250"), Err("binary"));
        assert_eq!(guess(b"\x89PNG\r\n\x1a\n\x01\x02\x03\xfe", "windows-1250"), Err("binary"));
        assert_eq!(guess(b"", "windows-1250"), Ok("utf8".into()));
        // UTF-16 without a mark
        assert_eq!(guess(b"a\0b\0c\0d\0", "windows-1250"), Ok("utf16le".into()));
    }
    #[test]
    fn letters_without_a_place() {
        assert_eq!(encode("日本", "windows-1250", "lf"), Err("chars"));
        assert_eq!(encode("€ ľ", "windows-1250", "lf").unwrap(), [0x80, b' ', 0xbe]);
    }
    #[test]
    fn mixed_ends_and_growing_files() {
        let t = decode(b"a\r\nb\r\nc\n", "utf8");
        assert_eq!((t.text.as_str(), t.eol, t.mixed), ("a\nb\nc\n", "crlf", true));
        assert_eq!(added("á\r\nb\r\nhalf \u{17e}".as_bytes(), "utf8"), ("á\nb\n".into(), 7));
        assert_eq!(added(b"no end", "utf8"), (String::new(), 0));
    }
}
