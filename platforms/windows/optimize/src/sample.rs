//! Stands in for Windows elsewhere, so the settings window still builds.
use crate::{
    engine::{memory::Memory, Res},
    Change, Load,
};
pub fn system() -> Res<Memory> {
    Ok(Memory::default())
}
pub fn build() -> u32 {
    u32::MAX
}
pub fn elevated(_: Change, _: &str, _: &[&str]) -> i32 {
    1
}
pub fn ask_admin(_: Change, _: &[&str]) -> Res<Vec<String>> {
    Err("only on Windows".into())
}
pub fn elevated_rebuild() -> i32 {
    1
}
pub fn elevated_startup(_: bool, _: &[&str]) -> i32 {
    1
}
pub fn startup() -> Res<crate::startup::Startup> {
    Err("only on Windows".into())
}
pub fn set_startup(_: &[String], _: bool) -> Res<()> {
    Err("only on Windows".into())
}
pub fn run_admin(_: &str) -> Res<Vec<String>> {
    Err("only on Windows".into())
}
pub fn index() -> Option<crate::Index> {
    None
}
pub fn tell_windows() {}
pub fn installed() -> Vec<String> {
    vec![]
}
pub fn removed() -> Vec<String> {
    vec![]
}
pub fn remove_app(_: &str) -> Res<()> {
    Err("only on Windows".into())
}
pub fn restore_app(_: &str) -> Res<bool> {
    Err("only on Windows".into())
}
pub fn restore_point() -> Option<bool> {
    None
}
pub fn load() -> Load {
    Load { processes: 0, memory_mb: 0 }
}
pub fn load_before() -> Option<Load> {
    None
}
pub fn remember_load(_: Option<Load>) {}
pub fn elevated_awake() -> i32 {
    1
}
pub fn sleep_after() -> crate::Sleep {
    Default::default()
}
pub fn awake() -> Res<Vec<crate::Awake>> {
    Err("only on Windows".into())
}
pub fn folders() -> crate::OneDrive {
    Default::default()
}
pub fn free(_: &std::path::Path) -> Res<u64> {
    Ok(0)
}
pub fn give_back(_: crate::OneDrive) -> Res<()> {
    Err("only on Windows".into())
}
