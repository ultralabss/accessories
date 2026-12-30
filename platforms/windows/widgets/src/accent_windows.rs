//! The colour Windows is set to, in the shade it uses for controls on dark backgrounds.
use windows_registry::CURRENT_USER;

pub fn read() -> Option<[u8; 3]> {
    let k = CURRENT_USER.open(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent").and_then(|k| k.get_value("AccentPalette"));
    if let Some(b) = k.ok().filter(|b| b.len() >= 16) {
        let at = |n: usize| [b[n * 4], b[n * 4 + 1], b[n * 4 + 2]];
        let c = at(3);
        // A dark colour would be lost on dark glass, so it gets the lighter shade, as in the bar.
        let bright = 0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32;
        return Some(if bright < 60.0 { at(2) } else { c });
    }
    let [r, g, b, _] = CURRENT_USER.open(r"Software\Microsoft\Windows\DWM").and_then(|k| k.get_u32("AccentColor")).ok()?.to_le_bytes();
    Some([r, g, b])
}
