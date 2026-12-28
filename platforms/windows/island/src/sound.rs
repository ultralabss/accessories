//! Short sounds of the island, built by `sounds/make.py` and kept inside the program.
use windows::{
    core::*,
    Win32::{Media::Audio::*, System::Diagnostics::Debug::MessageBeep, UI::WindowsAndMessaging::MB_ICONINFORMATION},
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kit {
    Glass,
    Soft,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sound {
    Charge,
    Unplug,
    Low,
    Connect,
    Drop,
    Timer,
}

macro_rules! kit {
    ($k:literal, $s:expr) => {
        match $s {
            Sound::Charge => include_bytes!(concat!("../sounds/", $k, "/charge.wav")),
            Sound::Unplug => include_bytes!(concat!("../sounds/", $k, "/unplug.wav")),
            Sound::Low => include_bytes!(concat!("../sounds/", $k, "/low.wav")),
            Sound::Connect => include_bytes!(concat!("../sounds/", $k, "/connect.wav")),
            Sound::Drop => include_bytes!(concat!("../sounds/", $k, "/drop.wav")),
            Sound::Timer => include_bytes!(concat!("../sounds/", $k, "/timer.wav")),
        }
    };
}

impl Kit {
    pub fn parse(s: Option<&str>) -> Option<Kit> {
        match s {
            Some("off" | "0") => None,
            Some("soft") => Some(Kit::Soft),
            _ => Some(Kit::Glass),
        }
    }

    pub fn name(kit: Option<Kit>) -> &'static str {
        match kit {
            None => "off",
            Some(Kit::Soft) => "soft",
            Some(Kit::Glass) => "glass",
        }
    }
}

fn data(kit: Kit, s: Sound) -> &'static [u8] {
    match kit {
        Kit::Glass => kit!("glass", s),
        Kit::Soft => kit!("soft", s),
    }
}

/// Starts a sound and returns at once. Windows plays one at a time, a new one ends the last.
pub fn play(kit: Kit, s: Sound, looped: bool) {
    let flags = SND_MEMORY | SND_ASYNC | SND_NODEFAULT | if looped { SND_LOOP } else { SND_FLAGS(0) };
    // The bytes are static, which SND_ASYNC with SND_MEMORY needs.
    let ok = unsafe { PlaySoundW(PCWSTR(data(kit, s).as_ptr() as _), None, flags) }.as_bool();
    if !ok && s == Sound::Timer {
        let _ = unsafe { MessageBeep(MB_ICONINFORMATION) };
    }
}

pub fn stop() {
    let _ = unsafe { PlaySoundW(PCWSTR::null(), None, SND_ASYNC) };
}

/// The battery of something that is not always plugged in.
pub const LOW: u8 = 20;

/// Sound for a change of level and charging; `told` remembers that the low level was announced.
pub fn battery(was: Option<(u8, bool)>, now: Option<(u8, bool)>, told: &mut bool) -> Option<Sound> {
    let (level, charging) = now?;
    if charging || level > LOW + 5 {
        *told = false;
    }
    let low = !charging && level <= LOW && !std::mem::replace(told, *told || (!charging && level <= LOW));
    match was {
        Some((_, false)) if charging => Some(Sound::Charge),
        // A full battery stops charging by itself.
        Some((_, true)) if !charging && level < 100 => Some(Sound::Unplug),
        Some((before, _)) if low && before > LOW => Some(Sound::Low),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battery_changes() {
        let mut told = false;
        let mut run = |a, b| battery(a, b, &mut told);
        assert_eq!(run(None, Some((23, false))), None);
        assert_eq!(run(Some((23, false)), Some((20, false))), Some(Sound::Low));
        assert_eq!(run(Some((20, false)), Some((21, false))), None);
        assert_eq!(run(Some((21, false)), Some((20, false))), None);
        assert_eq!(run(Some((20, false)), Some((20, true))), Some(Sound::Charge));
        assert_eq!(run(Some((60, true)), Some((60, false))), Some(Sound::Unplug));
        assert_eq!(run(Some((99, true)), Some((100, false))), None);
        assert_eq!(run(Some((21, false)), Some((19, false))), Some(Sound::Low));
        assert_eq!(run(Some((19, false)), None), None);
    }

    #[test]
    fn sounds_are_plain_wave_files() {
        for kit in [Kit::Glass, Kit::Soft] {
            for s in [Sound::Charge, Sound::Unplug, Sound::Low, Sound::Connect, Sound::Drop, Sound::Timer] {
                let d = data(kit, s);
                assert_eq!((&d[..4], &d[8..12]), (&b"RIFF"[..], &b"WAVE"[..]), "{s:?}");
                assert_eq!(u32::from_le_bytes(d[4..8].try_into().unwrap()) as usize + 8, d.len());
            }
            assert_eq!(Kit::parse(Some(Kit::name(Some(kit)))), Some(kit));
        }
        assert_eq!((Kit::parse(Some("off")), Kit::parse(None)), (None, Some(Kit::Glass)));
    }
}
