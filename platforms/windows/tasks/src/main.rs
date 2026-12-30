#![windows_subsystem = "windows"]
fn main() {
    ultra_tasks::main(&std::env::args().skip(1).collect::<Vec<_>>());
}
