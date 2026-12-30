#![windows_subsystem = "windows"]

fn main() {
    // The worker for archives, which the whole exe has too.
    #[cfg(windows)]
    if std::env::args().nth(1).as_deref() == Some("--archive") {
        std::process::exit(ultra_archive::worker::main());
    }
    #[cfg(windows)]
    ultra_helpers::main(&std::env::args().skip(1).collect::<Vec<_>>());
}
