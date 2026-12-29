#![windows_subsystem = "windows"]

fn main() {
    // The VPN service and its installation are this program too.
    if let Some(code) = ultra_vpn::run() {
        std::process::exit(code);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    ultra_bar::main(&[], &args);
}
