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
