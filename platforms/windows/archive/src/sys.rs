//! What differs between Windows and the systems the tests also run on.
use std::path::Path;

/// Free bytes for this user where `dir` lies; everything when it is not known.
pub fn free(dir: &Path) -> u64 {
    #[cfg(windows)]
    {
        use windows::{core::HSTRING, Win32::Storage::FileSystem::GetDiskFreeSpaceExW};
        let mut n = 0;
        if unsafe { GetDiskFreeSpaceExW(&HSTRING::from(dir), Some(&mut n), None, None) }.is_ok() {
            return n;
        }
    }
    let _ = dir;
    u64::MAX
}
pub fn hide(path: &Path, on: bool) {
    #[cfg(windows)]
    {
        use windows::{core::HSTRING, Win32::Storage::FileSystem::*};
        let _ = unsafe { SetFileAttributesW(&HSTRING::from(path), if on { FILE_ATTRIBUTE_HIDDEN } else { FILE_ATTRIBUTE_NORMAL }) };
    }
    let _ = (path, on);
}
/// A name without a word about its encoding: old Windows programs wrote it in the code page of DOS.
pub fn dos(b: &[u8]) -> Option<String> {
    #[cfg(windows)]
    {
        use windows::Win32::Globalization::*;
        let n = unsafe { MultiByteToWideChar(CP_OEMCP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), b, None) };
        if n > 0 {
            let mut w = vec![0u16; n as usize];
            unsafe { MultiByteToWideChar(CP_OEMCP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), b, Some(&mut w)) };
            return Some(String::from_utf16_lossy(&w));
        }
    }
    let _ = b;
    None
}

/// Between 1601 in steps of 100 ns and 1970 in milliseconds.
pub const EPOCH: i64 = 11_644_473_600_000;

/// Milliseconds since 1970 of a date and time of DOS, which are those of the clock on the wall.
pub fn from_dos(date: u16, time: u16) -> Option<i64> {
    #[cfg(windows)]
    {
        use windows::Win32::{Foundation::*, System::{Time::*, WindowsProgramming::*}};
        unsafe {
            let (mut f, mut local, mut utc) = (FILETIME::default(), SYSTEMTIME::default(), SYSTEMTIME::default());
            DosDateTimeToFileTime(date, time, &mut f).ok()?;
            FileTimeToSystemTime(&f, &mut local).ok()?;
            TzSpecificLocalTimeToSystemTime(None, &local, &mut utc).ok()?;
            SystemTimeToFileTime(&utc, &mut f).ok()?;
            return Some(((f.dwHighDateTime as i64) << 32 | f.dwLowDateTime as i64) / 10_000 - EPOCH);
        }
    }
    #[cfg(not(windows))]
    {
        let (y, m, d) = (1980 + (date >> 9) as i64, (date >> 5 & 15) as i64, (date & 31) as i64);
        if !(1..=12).contains(&m) || d == 0 {
            return None;
        }
        let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
        let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + d - 1 - 719_468;
        Some((days * 86400 + (time >> 11) as i64 * 3600 + (time >> 5 & 63) as i64 * 60 + (time & 31) as i64 * 2) * 1000)
    }
}
/// And back.
pub fn to_dos(ms: i64) -> Option<(u16, u16)> {
    #[cfg(windows)]
    {
        use windows::Win32::{Foundation::*, System::{Time::*, WindowsProgramming::*}};
        unsafe {
            let t = (ms + EPOCH) * 10_000;
            let mut f = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
            let (mut utc, mut local, mut date, mut time) = (SYSTEMTIME::default(), SYSTEMTIME::default(), 0, 0);
            FileTimeToSystemTime(&f, &mut utc).ok()?;
            SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).ok()?;
            SystemTimeToFileTime(&local, &mut f).ok()?;
            FileTimeToDosDateTime(&f, &mut date, &mut time).ok()?;
            return Some((date, time));
        }
    }
    #[cfg(not(windows))]
    {
        let s = ms.div_euclid(1000);
        let (days, t) = (s.div_euclid(86400) + 719_468, s.rem_euclid(86400));
        let era = days.div_euclid(146_097);
        let doe = days.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
        let y = yoe + era * 400 + i64::from(m <= 2);
        (1980..2108).contains(&y).then(|| (((y - 1980) << 9 | m << 5 | d) as u16, ((t / 3600) << 11 | (t / 60 % 60) << 5 | t % 60 / 2) as u16))
    }
}
