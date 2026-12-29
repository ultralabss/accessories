# Ultra Trash for Windows

Empties the Recycle Bin of the signed-in user with several threads and without counting it first, and shows it in a
panel of liquid glass. In the single exe it is `UltraAccessories.exe --empty-bin`. It always asks before it deletes, so
whoever starts it needs no question of its own. A second start brings the running panel to the front.

## Build

As the other parts: `cargo build --release`, from Linux with `--target x86_64-pc-windows-gnu`.

## How it works

- `src/bins.rs` finds `$Recycle.Bin\<SID>` on every local drive, also on those attached to a folder. Bins of other users
  and network drives are left alone.
- The question comes at once: number and size are in the `$I…` notes that Windows keeps beside the deleted `$R…` things.
- `src/wipe.rs` deletes only what was in the bin when the question was asked. Reading a folder and deleting go together;
  when a thread has nothing to do, it takes over a folder or 128 files from another. 2 to 8 threads by the processor.
- Everything is opened by name relative to a folder that is already open, and links are opened as links, so nothing
  outside the bin can be deleted.
- NTFS deletes with POSIX semantics, which also handles read-only files. Other file systems use the older way.
- The note of an entry goes last. After a stop, a crash or a power cut Windows still shows what is left, and it can be
  emptied again. A folder that was begun may then be incomplete, the same as with Windows itself.
- A `$R…` without a note is not shown by the question and is not deleted; `trash.log` has their number.
- What another program holds stays in the bin with its folder; the rest goes.
- If the panel cannot be made, Windows empties the bin with its own question.

## Files and checks

`%APPDATA%\Ultra Accessories\trash.log` gets the number of items, bytes, time, speed and error codes of each run, never
names. Keys `style` and `lang` of `island.cfg` are used.

`--empty-bin --measure 10000` compares Windows (without its window and counting, so at its best) with 1, 4 and 8 threads
on made-up small files in the temporary folder, two rounds each, and writes the result to `trash.log`.

`cargo test` uses made-up bins in the temporary folder. The feature `shots` draws the panel over `dark.png` and
`light.png` of a folder (`--shots <folder>`), and takes the bin of a made-up drive from `ULTRA_TEST_DRIVE`.
