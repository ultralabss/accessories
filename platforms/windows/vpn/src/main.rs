//! Only to try the service without the rest of the app: the arguments of `--vpn`, and with `fake` a client on the console.
fn main() {
    if let Some(code) = ultra_vpn::run() {
        std::process::exit(code);
    }
    #[cfg(all(windows, feature = "fake"))]
    ultra_vpn::try_out();
}
