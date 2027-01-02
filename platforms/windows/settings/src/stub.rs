//! Lets the shared code and its tests build outside Windows.
use tauri::WebviewWindow;

pub fn watch(_: &WebviewWindow) -> Result<(), Box<dyn std::error::Error>> {
    Ok(())
}
pub fn broadcast() {}
pub fn running() -> bool {
    false
}
pub fn stop() -> Result<(), String> {
    Ok(())
}
pub fn discord(_: bool) -> Result<(), String> {
    Ok(())
}
pub fn autostart() -> bool {
    false
}
pub fn set_autostart(_: bool) -> Result<(), String> {
    Ok(())
}
pub fn hotkey_free(_: u32, _: u32) -> bool {
    true
}
pub fn glass() -> bool {
    false
}
pub fn device() -> Option<String> {
    None
}
pub fn rename_device(_: &str) -> Result<(), String> {
    Ok(())
}
pub fn account() -> Option<serde_json::Value> {
    None
}
pub fn accent() -> Option<String> {
    None
}
pub fn make_device(_: Option<&str>) -> Result<(), String> {
    Ok(())
}
pub fn reads_slovak() -> bool {
    true
}
pub fn add_slovak() -> Result<bool, String> {
    Ok(true)
}
pub fn viewer(_: bool) {}
pub fn viewer_types() -> Vec<serde_json::Value> {
    vec![]
}
pub fn viewer_ask() -> Result<(), String> {
    Ok(())
}
pub fn text(_: bool) {}
pub fn text_types() -> Vec<serde_json::Value> {
    vec![]
}
pub fn text_ask() -> Result<(), String> {
    Ok(())
}
pub fn backdrop(_: &WebviewWindow, _: bool) -> Result<(), String> {
    Ok(())
}
