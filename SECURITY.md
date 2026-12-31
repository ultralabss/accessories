# Security

Please do not write about a vulnerability in a public issue. Report it with **Security › Report a vulnerability** on GitHub.

Most sensitive are the parts that run with more rights or talk to the network: the VPN service (`platforms/windows/vpn`), the optimization with administrator rights (`platforms/windows/optimize`), uDrop (`platforms/windows/drop`) and the sign-in in it, and the updates (`platforms/windows/settings/src/update.rs`, `install.rs`).

Only the newest version gets fixes. What the app lock does not protect against is in [its README](platforms/windows/lock/README.md).
