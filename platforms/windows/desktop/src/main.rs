#![windows_subsystem = "windows"]

fn main() {
    #[cfg(windows)]
    ultra_desktop::main(&[], &std::env::args().skip(1).collect::<Vec<_>>());
}
