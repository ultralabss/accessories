//! Compares Windows with this program on made-up files in the temporary folder. The real bin is
//! never touched. Results go to `trash.log`.
use crate::{bins::Bin, log, wipe::*};
use std::{fs, path::Path, sync::{atomic::Ordering::Relaxed, Arc}, time::Instant};
use windows::{
    core::*,
    Win32::UI::Shell::*,
};

const SID: &str = "S-1-5-21-0-0-0-1000";

/// Many small files in many folders, such as the packages of a web project.
fn make(root: &Path, files: usize) -> std::io::Result<()> {
    let text = "export default function () {}\n".repeat(60);
    std::thread::scope(|s| {
        let all: Vec<_> = (0..4).map(|t| {
            let text = &text;
            s.spawn(move || -> std::io::Result<()> {
                for n in (t..files).step_by(4) {
                    // 20 files in a folder, 10 folders in a package.
                    let d = root.join(format!("package{}", n / 200)).join(format!("lib{}", n / 20 % 10));
                    if n % 20 < 4 {
                        fs::create_dir_all(&d)?;
                    }
                    let f = d.join(format!("file{n}.js"));
                    if fs::write(&f, &text[..200 + n * 37 % 1500]).is_err() {
                        fs::create_dir_all(&d)?;
                        fs::write(&f, text)?;
                    }
                }
                Ok(())
            })
        }).collect();
        all.into_iter().try_for_each(|t| t.join().unwrap())
    })
}

fn by_windows(what: &Path) -> bool {
    let from: Vec<u16> = what.to_string_lossy().encode_utf16().chain([0, 0]).collect();
    let mut op = SHFILEOPSTRUCTW { wFunc: FO_DELETE, pFrom: PCWSTR(from.as_ptr()), fFlags: (FOF_NOCONFIRMATION.0 | FOF_NOERRORUI.0 | FOF_SILENT.0) as u16, ..Default::default() };
    unsafe { SHFileOperationW(&mut op) == 0 }
}

pub fn run(files: usize) -> std::io::Result<()> {
    let drive = std::env::temp_dir().join(format!("ultra-trash-measure-{}", std::process::id()));
    let bin = drive.join("$Recycle.Bin").join(SID);
    // A new folder, so that nothing of anybody's can be in it.
    fs::create_dir(&drive)?;
    fs::create_dir_all(&bin)?;
    let mut sums = [(0u32, 0.0f32); 4];
    let ways = [0, 1, 4, 8];
    // There and back, so that a warmed up disk helps nobody.
    for n in [0, 1, 2, 3, 3, 2, 1, 0] {
        make(&bin.join("$RMEASUR"), files)?;
        fs::write(bin.join("$IMEASUR"), [2u64, files as u64 * 1000, 0, 0].map(u64::to_le_bytes).concat())?;
        let t = Instant::now();
        let ok = if ways[n] == 0 {
            by_windows(&bin.join("$RMEASUR"))
        } else {
            let entries = Bin::open(&format!(r"\??\{}\", drive.display()), SID).map(|b| Arc::new(b).entries().0).unwrap_or_default();
            let p = Progress::default();
            wipe(&entries, &p, ways[n]);
            p.kept.load(Relaxed) == 0
        };
        let secs = t.elapsed().as_secs_f32();
        if !ok || bin.join("$RMEASUR").exists() {
            log(&format!("measure: way {} left something", ways[n]));
            let _ = fs::remove_dir_all(&drive);
            return Ok(());
        }
        sums[n].0 += 1;
        sums[n].1 += secs;
    }
    for (n, (runs, secs)) in ways.iter().zip(sums) {
        let who = if *n == 0 { "Windows".into() } else { format!("{n} threads") };
        log(&format!("measure: {who}: {files} files in {:.2} s, {:.0}/s", secs / runs as f32, files as f32 * runs as f32 / secs));
    }
    fs::remove_dir_all(&drive)
}
