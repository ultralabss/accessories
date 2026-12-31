#!/bin/sh
# Writes the licences of all crates in the program into platforms/windows/settings/CRATES.md, which the program shows.
# Run it after a change of any Cargo.lock. Needs `cargo install cargo-about --features cli`. Fails on a licence that is
# not in about.toml.
set -eu
cd "$(dirname "$0")/.."
cargo about generate --locked --fail -c about.toml -m platforms/windows/settings/Cargo.toml scripts/licenses.hbs \
  -o platforms/windows/settings/CRATES.md
