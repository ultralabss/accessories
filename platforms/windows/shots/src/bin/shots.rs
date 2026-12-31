//! The part alone, without its editor; for checks only.
#![windows_subsystem = "windows"]
fn main() {
    #[cfg(windows)]
    ultra_shots::main(|| None, &std::env::args().skip(1).collect::<Vec<_>>());
}
