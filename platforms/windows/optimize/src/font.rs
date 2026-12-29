//! Inter in place of Segoe UI, the font of Windows.
//!
//! Windows finds fonts by the names inside the files listed in one registry key. Pointing those entries at files that carry
//! the same names reaches every program, also Start and Settings, which ignore font substitution. Microsoft's files stay
//! where they are. The names are written on the user's PC; we ship the faces as "Ultra UI" (font/build.py).
use std::ops::Range;

static FACES: &[u8] = include_bytes!("../font/faces.xz");

/// How our files in the Fonts folder begin.
pub const PREFIX: &str = "ultra-ui-";

pub struct Target {
    /// Name of the registry value.
    pub value: String,
    /// What Windows ships there; `None` when the entry is ours alone.
    pub default: Option<&'static str>,
    /// Name of our file without prefix.
    pub file: String,
    face: usize,
    family: &'static str,
    style: &'static str,
}

const SEGOE: &[(&str, &str)] = &[
    ("Light", "segoeuil.ttf"),
    ("Semilight", "segoeuisl.ttf"),
    ("Regular", "segoeui.ttf"),
    ("Semibold", "seguisb.ttf"),
    ("Bold", "segoeuib.ttf"),
    ("Black", "seguibl.ttf"),
    ("Light Italic", "seguili.ttf"),
    ("Semilight Italic", "seguisli.ttf"),
    ("Italic", "segoeuii.ttf"),
    ("Semibold Italic", "seguisbi.ttf"),
    ("Bold Italic", "segoeuiz.ttf"),
    ("Black Italic", "seguibli.ttf"),
];
/// One variable file in Windows, seen by programs as these four families.
const VARIABLE: &[&str] = &["Segoe UI Variable", "Segoe UI Variable Small", "Segoe UI Variable Text", "Segoe UI Variable Display"];

pub fn targets() -> Vec<Target> {
    let entry = |family: &'static str, face: usize, default| {
        let style = SEGOE[face].0;
        let full = if style == "Regular" { family.to_string() } else { format!("{family} {style}") };
        Target { value: format!("{full} (TrueType)"), default, file: full.to_lowercase().replace(' ', "-") + ".ttf", face, family, style }
    };
    let mut all: Vec<_> = SEGOE.iter().enumerate().map(|(i, s)| entry("Segoe UI", i, Some(s.1))).collect();
    for family in VARIABLE {
        // Without Black, which the original does not have either.
        all.extend((0..5).map(|i| entry(family, i, (i == 2 && *family == VARIABLE[0]).then_some("SegUIVar.ttf"))));
    }
    all
}

pub struct Faces {
    data: Vec<u8>,
    parts: Vec<Range<usize>>,
}
impl Faces {
    pub fn open() -> Option<Faces> {
        let mut data = vec![];
        lzma_rs::xz_decompress(&mut &FACES[..], &mut data).ok()?;
        let n = le32(&data, 0)?;
        let mut at = 4;
        let mut parts = vec![];
        for _ in 0..n {
            let len = le32(&data, at)?;
            parts.push(at + 4..at + 4 + len);
            at += 4 + len;
        }
        (parts.len() == SEGOE.len() && at == data.len()).then_some(Faces { data, parts })
    }
    /// The finished file, named as Windows expects.
    pub fn build(&self, t: &Target) -> Option<Vec<u8>> {
        rename(&self.data[self.parts[t.face].clone()], t.family, t.style)
    }
}

fn le32(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize)
}
fn be32(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_be_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize)
}
fn sum(d: &[u8]) -> u32 {
    d.chunks(4).fold(0u32, |s, c| {
        let mut b = [0; 4];
        b[..c.len()].copy_from_slice(c);
        s.wrapping_add(u32::from_be_bytes(b))
    })
}

fn names(family: &str, style: &str) -> Vec<u8> {
    // Old programs know four styles per family, so every other weight is a family of its own, with at most 31 letters.
    let (weight, italic) = match style.strip_suffix("Italic") {
        Some(w) => (w.trim_end(), true),
        None => (style, false),
    };
    let four = matches!(weight, "" | "Regular" | "Bold");
    let old_family: String = if four { family.into() } else { format!("{family} {weight}").chars().take(31).collect() };
    let old_style = match (weight == "Bold", italic) {
        (true, true) => "Bold Italic",
        (true, false) => "Bold",
        (false, true) => "Italic",
        _ => "Regular",
    };
    let full = if style == "Regular" { family.to_string() } else { format!("{family} {style}") };
    let mut list = vec![
        (0u16, "Copyright 2020 The Inter Project Authors, 2022 The Noto Project Authors. Changed by Ultra Labs.".to_string()),
        (1, old_family.clone()),
        (2, old_style.into()),
        (3, format!("Ultra UI as {full}")),
        (4, full),
        (5, "Version 1.000".into()),
        (6, format!("{}-{}", family.replace(' ', ""), style.replace(' ', ""))),
        (13, "SIL Open Font License 1.1, https://openfontlicense.org".into()),
    ];
    if !four {
        list.extend([(16, family.into()), (17, style.into())]);
    }
    let mut head = vec![];
    let mut text: Vec<u8> = vec![];
    for v in [0, list.len() as u16, 6 + 12 * list.len() as u16] {
        head.extend(v.to_be_bytes());
    }
    for (id, s) in list {
        let s: Vec<u8> = s.encode_utf16().flat_map(u16::to_be_bytes).collect();
        // Windows, Unicode, English.
        for v in [3, 1, 0x409, id, s.len() as u16, text.len() as u16] {
            head.extend(v.to_be_bytes());
        }
        text.extend(s);
    }
    head.extend(text);
    head
}

fn rename(font: &[u8], family: &str, style: &str) -> Option<Vec<u8>> {
    let count = u16::from_be_bytes(font.get(4..6)?.try_into().ok()?) as usize;
    let mut tables: Vec<([u8; 4], Vec<u8>)> = vec![];
    for i in 0..count {
        let r = 12 + 16 * i;
        let tag: [u8; 4] = font.get(r..r + 4)?.try_into().ok()?;
        let (at, len) = (be32(font, r + 8)?, be32(font, r + 12)?);
        let mut data = if &tag == b"name" { names(family, style) } else { font.get(at..at + len)?.to_vec() };
        if &tag == b"head" {
            data.get_mut(8..12)?.fill(0);
        }
        tables.push((tag, data));
    }
    let mut out = font[..12].to_vec();
    let mut at = 12 + 16 * count;
    for (tag, data) in &tables {
        out.extend(tag);
        for v in [sum(data), at as u32, data.len() as u32] {
            out.extend(v.to_be_bytes());
        }
        at += data.len().next_multiple_of(4);
    }
    let mut head = None;
    for (tag, data) in &tables {
        if tag == b"head" {
            head = Some(out.len());
        }
        out.extend(data);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    let fix = 0xB1B0_AFBAu32.wrapping_sub(sum(&out));
    let h = head? + 8;
    out[h..h + 4].copy_from_slice(&fix.to_be_bytes());
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// `ULTRA_OPTIMIZE_FONTS=<folder>` also saves the files for a look with other tools.
    #[test]
    fn every_face_builds() {
        let faces = Faces::open().unwrap();
        let all = targets();
        assert_eq!(all.len(), 32);
        assert_eq!(all.iter().map(|t| &t.file).collect::<BTreeSet<_>>().len(), 32);
        assert_eq!(all.iter().map(|t| &t.value).collect::<BTreeSet<_>>().len(), 32);
        let dir = std::env::var_os("ULTRA_OPTIMIZE_FONTS").map(std::path::PathBuf::from);
        for t in &all {
            let f = faces.build(t).unwrap();
            assert_eq!(sum(&f), 0xB1B0_AFBA, "{}", t.file);
            if let Some(d) = &dir {
                std::fs::write(d.join(&t.file), f).unwrap();
            }
        }
    }
}
