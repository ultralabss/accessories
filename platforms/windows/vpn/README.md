# Ultra VPN

A WireGuard client inside Ultra Accessories. The menus are in the bar; this crate holds the tunnel.

## Parts

- **Service** `UltraAccessoriesVpn` (`--vpn service`): runs as LocalSystem from `C:\Program Files\Ultra Accessories\VPN`, where only administrators can write. It starts when the menus need it and ends ten seconds after the last program that uses it, and takes the tunnel with it. After a restart of Windows the VPN is off.
- **Client** (`ultra_vpn::client`): called by the bar. `start(changed)` once, then `view()` for the current picture, `watch(true)` while a menu shows it, `toggle`, `connect`, `disconnect`, `save(Draft)`, `remove`, `uninstall`. Nothing blocks. The open connection to the service is what keeps the tunnel up.
- **Sign for other parts**: `HKCU\Software\Ultra Accessories\VPN`, value `Connected`: name of our VPN from the first answer of its server until it ends. Counts only while the adapter "Ultra VPN" is up.
- **Installation** (`--vpn install <SID>`, `--vpn remove`): the only two steps with administrator rights. The first saved VPN triggers one; raise `sys::VERSION` when the service or the DLL has changed, then the next save asks again.

`ultra_vpn::run()` has to be the first call in `main` of the program that contains this crate.

## Safety

- The adapter, its routes and the leak rules belong to the service process, so Windows drops them when it ends in any way. DNS servers are set for the adapter only. The usual connection is never edited.
- A server that does not answer within 15 seconds ends the attempt, and the usual connection comes back.
- While all of the internet goes through the tunnel, DNS around it is blocked if the VPN has its own DNS, and IPv6 outside the home network is blocked if the tunnel has none.
- VPNs are stored encrypted (DPAPI of LocalSystem) in a folder that only Windows and administrators can read. The menus never get a stored private or preshared key back. Errors and `Debug` output do not contain keys; there is no log.
- The pipe accepts only the accounts named at installation, and the client checks that the other end is the service. Any program of such an account can switch the VPN or add one, but not read keys.
- "Remove service" in the menu, or `client::uninstall()`, asks for administrator rights and runs `remove`. It deletes the service, files, registry keys, the entries of our adapters in the network list and the driver, unless WireGuard itself is installed.

## Other programs

`src/others.rs`; the menu shows them below ours. Switching one on leaves the others alone, because people run several of them together; only ours are one at a time. The tile of the control center switches ours only.

- **WireGuard**: the names come from its folder, which only Windows and administrators can read, so our service looks, and answers administrator accounts only. The files are never opened. On, off and the time come from its Windows services `WireGuardTunnel$name`; it is switched with `wireguard.exe /installtunnelservice` and `/uninstalltunnelservice`. "Connected" means switched on: whether the server answers is not known. A VPN left on comes back after a restart of Windows, as it does with WireGuard itself. Without our service there is one line that asks for the administrator prompt.
- On one PC (Windows build 26300, WireGuardNT 1.1) the driver did not start again after the last tunnel had ended, until a restart of the computer: Kernel-PnP event 411, status 0xC00002F0, which WireGuard reports as "The system cannot find the file specified". The cause is not known. Our own tunnel uses the same driver.
- **Windows' own**: `RasEnumEntries` and `RasEnumConnections`; switched with `rasdial.exe`, and if Windows has no password for it, `rasphone.exe` asks.
- **OpenVPN GUI**: files from its config folders; it is on while OpenVPN holds its log open, and the log says since when. Switched with `openvpn-gui.exe --command`. No administrator prompt of ours.
- **OpenVPN Connect**: says nothing about its VPNs, so there is one line that opens it; on while its adapter is.

## Licences

`wireguard.dll` (WireGuardNT 1.1, amd64, from https://download.wireguard.com/wireguard-nt/) (kept packed as `wireguard.dll.xz`, unpacked when the service is installed) comes unchanged from WireGuard LLC with its *Prebuilt Binaries License* (`wireguard/LICENSE.txt`): it may be shipped with other software that uses it only through `wireguard.h`. Its source is GPLv2, so none of it is copied here. "WireGuard" is a trademark of Jason A. Donenfeld; the app may say that it uses WireGuard, but not be named after it. The Rust crates are MIT, Apache-2.0 or BSD-3-Clause.

## Later: importing files

`Profile` already takes several servers. A WireGuard `.conf` maps onto it directly. Tunnelblick uses OpenVPN, which needs a second engine: OpenVPN 2 is GPLv2 and would have to run as a separate program, OpenVPN 3 is AGPLv3 or MPL 2.0.

## Tests

`cargo test`, and with Wine the whole flow without a driver:
`cargo build --features fake --target x86_64-pc-windows-gnu`, then `vpn-try.exe`, wait 12 seconds, `vpn-try.exe after`. To include WireGuard, put `vpn-try.exe` as `wireguard.exe` into `Program Files\WireGuard` with empty files `Praca.conf.dpapi` and `Zle.conf.dpapi` in `Data\Configurations`; it then stands in for it.

Not yet tried on real Windows: the driver, addresses, routes, DNS, the leak rules, the administrator prompt, access rights of the pipe and the service, the real WireGuard and OpenVPN programs.
