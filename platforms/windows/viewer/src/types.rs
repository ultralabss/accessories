//! Which files the viewer opens, and opening them. The file manager, the dock and the search include this file too
//! (`#[path]`), so it needs nothing but the standard library.
#![allow(dead_code)]

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Picture,
    Video,
}
/// A type of file the viewer opens.
pub struct Type {
    pub ext: &'static str,
    pub kind: Kind,
    /// Counted among the defaults; the rest are only offered in "Open with".
    pub main: bool,
    /// What the page gets. Empty where the page cannot show it and Windows has to read it.
    pub mime: &'static str,
}
const fn t(ext: &'static str, kind: Kind, main: bool, mime: &'static str) -> Type {
    Type { ext, kind, main, mime }
}
use Kind::*;
pub const TYPES: &[Type] = &[
    t("jpg", Picture, true, "image/jpeg"),
    t("jpeg", Picture, true, "image/jpeg"),
    t("png", Picture, true, "image/png"),
    t("webp", Picture, true, "image/webp"),
    t("gif", Picture, true, "image/gif"),
    t("heic", Picture, true, ""),
    t("bmp", Picture, true, "image/bmp"),
    t("jfif", Picture, false, "image/jpeg"),
    t("avif", Picture, false, "image/avif"),
    t("svg", Picture, false, "image/svg+xml"),
    t("ico", Picture, false, "image/x-icon"),
    t("heif", Picture, false, ""),
    t("tif", Picture, false, ""),
    t("tiff", Picture, false, ""),
    t("jxl", Picture, false, ""),
    t("dng", Picture, false, ""),
    t("cr2", Picture, false, ""),
    t("cr3", Picture, false, ""),
    t("nef", Picture, false, ""),
    t("arw", Picture, false, ""),
    t("mp4", Video, true, "video/mp4"),
    t("mov", Video, true, "video/mp4"),
    t("mkv", Video, true, "video/x-matroska"),
    t("webm", Video, true, "video/webm"),
    t("m4v", Video, false, "video/mp4"),
    t("ogv", Video, false, "video/ogg"),
];
pub fn kind(path: &str) -> Option<&'static Type> {
    let (stem, ext) = path.rsplit(['\\', '/']).next()?.rsplit_once('.')?;
    TYPES.iter().find(|t| !stem.is_empty() && t.ext.eq_ignore_ascii_case(ext))
}

/// Whether the viewer is switched on: `viewer` in `island.cfg`, on without the key.
pub fn on() -> bool {
    let cfg = std::env::var_os("APPDATA").map(|d| std::path::Path::new(&d).join(r"Ultra Accessories\island.cfg"));
    let text = cfg.and_then(|p| std::fs::read(p).ok()).unwrap_or_default();
    !String::from_utf8_lossy(&text).lines().any(|l| l.split_once('=').is_some_and(|(k, v)| k.trim() == "viewer" && v.trim() == "0"))
}
/// Opens a picture or video in the viewer. False when it is not one, the viewer is off or this program is only one part
/// of Ultra Accessories: then Windows is to open it.
pub fn view(path: &str) -> bool {
    if kind(path).is_none() || !on() || !std::path::Path::new(path).is_file() {
        return false;
    }
    let Ok(exe) = std::env::current_exe() else { return false };
    exe.file_stem().is_some_and(|s| s.to_string_lossy().to_lowercase().starts_with("ultraaccessories")) && std::process::Command::new(exe).arg("--view").arg(path).spawn().is_ok()
}
