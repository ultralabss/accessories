//! Stands in for Explorer's icons: they are the lines of `desktop.fake.txt`, a `Snapshot`.
use crate::{layout::Snapshot, view::text};
use std::path::PathBuf;
use windows::{
    core::*,
    Win32::{Foundation::*, UI::{Shell::{Common::ITEMIDLIST, *}}},
};

pub struct Icons;
fn file() -> PathBuf {
    crate::data_dir().join("desktop.fake.txt")
}
fn read() -> Result<Snapshot> {
    std::fs::read_to_string(file()).ok().and_then(|s| Snapshot::parse(&s)).ok_or(E_FAIL.into())
}
fn name(p: *const ITEMIDLIST) -> String {
    unsafe { SHGetNameFromIDList(p, SIGDN_DESKTOPABSOLUTEPARSING) }.map(text).unwrap_or_default()
}
impl From<IFolderView2> for Icons {
    fn from(_: IFolderView2) -> Icons {
        Icons
    }
}
#[allow(non_snake_case)]
impl Icons {
    pub fn open() -> Result<Icons> {
        read().map(|_| Icons)
    }
    pub unsafe fn ItemCount(&self, _: _SVGIO) -> Result<i32> {
        Ok(read()?.at.len() as i32)
    }
    pub unsafe fn Item(&self, i: i32) -> Result<*mut ITEMIDLIST> {
        let s = read()?;
        let mut p = std::ptr::null_mut();
        unsafe { SHParseDisplayName(&HSTRING::from(s.at.keys().nth(i as usize).ok_or(E_FAIL)?.as_str()), None, &mut p, 0, None)? };
        Ok(p)
    }
    pub unsafe fn GetItemPosition(&self, p: *const ITEMIDLIST) -> Result<POINT> {
        read()?.at.get(&name(p)).map(|p| POINT { x: p.0, y: p.1 }).ok_or(E_FAIL.into())
    }
    pub unsafe fn GetCurrentFolderFlags(&self) -> Result<u32> {
        Ok(read()?.flags)
    }
    pub unsafe fn SetCurrentFolderFlags(&self, mask: u32, flags: u32) -> Result<()> {
        let mut s = read()?;
        s.flags = s.flags & !mask | flags & mask;
        std::fs::write(file(), s.text()).map_err(|_| E_FAIL.into())
    }
    pub unsafe fn GetSpacing(&self, p: *mut POINT) -> Result<()> {
        unsafe { *p = POINT { x: 75, y: 100 } };
        Ok(())
    }
    pub unsafe fn GetViewModeAndIconSize(&self, _: *mut FOLDERVIEWMODE, size: *mut i32) -> Result<()> {
        unsafe { *size = 48 };
        Ok(())
    }
    pub unsafe fn SelectAndPositionItems(&self, n: u32, ids: *const *const ITEMIDLIST, at: Option<*const POINT>, _: u32) -> Result<()> {
        let mut s = read()?;
        for i in 0..n as usize {
            let (id, p) = unsafe { (*ids.add(i), *at.unwrap().add(i)) };
            s.at.insert(name(id), (p.x, p.y));
        }
        std::fs::write(file(), s.text()).map_err(|_| E_FAIL.into())
    }
}
