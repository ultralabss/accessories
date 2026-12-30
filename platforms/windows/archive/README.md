# Ultra Archive

Opens and makes archives. The file manager shows them (`../files/ui/archive.js`), the helpers take downloads out by themselves
(`../helpers/src/unzip.rs`). In the single exe it is the process `UltraAccessories.exe --archive`.

| | Reads | Makes |
| --- | --- | --- |
| ZIP | also ZIP64, AES and the old encryption, Deflate64, LZMA, `.z01` … `.zip`, `.zip.001` | yes, AES-256 with a password |
| 7Z | also encrypted names, `.7z.001` | yes, with a password the names are hidden too |
| RAR | 1.3 to 7, solid, encrypted, `.part1.rar`, `.r00` | no, the licence of RAR does not allow it |
| TAR | alone or in GZ, BZ2, XZ, ZST | no |
| GZ, BZ2, XZ, ZST | one file | no |

Any part finds the others beside it; one that is missing is named. Ours are cut as `.001`, `.002` …, as 7-Zip does.

## How it works

- **A process of its own.** The exe ends at a panic, and archives come from strangers. So `worker.rs` runs one job and ends: the
  job is one line of JSON on its input (no password in a command line), the answer lines of JSON. When the input closes, it
  stops and cleans up. `worker::ask` is the other side.
- **Nothing half done.** All work is in a hidden folder `~ultra-…` beside its goal, which gets its name at the end. Nothing is ever
  replaced: a name that is taken gets a number. Free space is checked before and during the work.
- **One folder.** What comes out is always in one folder: the only one in the archive, or a new one with its name.
- **Hostile archives.** Names lose `..`, drives, reserved names and streams (`name::clean`), links are left out, two names that differ only
  in case are both kept. Sizes are counted while writing, not believed. Every checksum is checked.
- **The mark of the internet** (`Zone.Identifier`) goes from the archive to each file, so Windows and Office warn as before.

## Licences

All in Rust, no C. `rars` (RAR, MIT or Apache-2.0) is written from descriptions, not from the code of UnRAR; it is only used for reading.
`sevenz-rust2` and `lzma-rust2` are Apache-2.0, `zip`, `tar`, `bzip2`, `flate2` MIT or Apache-2.0, `zstd` BSD-3-Clause.

## Tests

`cargo test`: reads archives of 7-Zip, RAR, Info-ZIP and GNU tar and has ours read by them, with parts, passwords, broken and hostile
ones. Programs that are not installed are skipped. On Windows it was only tried under Wine.
