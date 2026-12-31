# Ultra Optimize

Switches that turn off what Windows 11 adds: Copilot, telemetry, ads and background work. Every one can be turned back.
A library without a window; the page is `../settings/ui/optimize.js`.

- `src/tweaks.rs`: what each switch changes and which ones belong to the basic optimization
- `src/engine.rs`: on, off, undo and the backup
- `src/win.rs`: registry, services, tasks, apps, restore point, administrator rights

## Rules

- Windows Update, Defender, the firewall, UAC, core isolation, Secure Boot and TPM are never touched; a test checks the table.
  Anticheat such as Vanguard needs some of them.
- Before the first change the old value is saved: the user's own settings below `HKCU\Software\Ultra Accessories\Optimize`,
  everything else below the same path in `HKLM`, where only administrators can write.
- Off gives back the saved value, or the Windows default when another tool had turned the switch on. Undo gives back
  exactly what was there. A value changed by somebody else in the meantime stays.
- Never remove an action or change its key in a later version, or people who use it cannot turn it off.

## Font

The switch `font` gives Windows Inter instead of Segoe UI. `FontSubstitutes` reaches only old programs, so `src/font.rs`
writes 32 files into the Fonts folder that call themselves Segoe UI and Segoe UI Variable, and points the entries in
`HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts` at them. Microsoft's files, icon fonts and emoji are not touched.

- `font/build.py` makes `font/faces.xz`: Inter with the line height and about the width of Segoe UI, digits of one width,
  and Arabic, Hebrew, Armenian and Georgian from Noto Sans, because Segoe UI has them and Inter does not.
- We ship the faces as "Ultra UI" (`font/LICENSE.txt`, SIL OFL); the names are written only on the user's PC.
- When Windows cannot be used with it: safe mode, then `C:\Program Files\Ultra Accessories\original-font.reg`.
- A feature update of Windows brings Segoe UI back; the switch then shows that.

## Windows index

`calmindex` lowers the priority of the three indexer programs (`PerfOptions`) and adds exclusion rules for developer
folders through the indexer's own interface, `ISearchCrawlScopeManager` (`src/scope.rs`). Afterwards it asks the indexer
whether the rules work and fails when they do not. The rules we added are listed in `IndexRules` in our HKLM key.
`indexing` disables the service; then the rules can be neither read nor removed, so the page locks `calmindex`.
`rebuild_index()` restarts the service and resets the catalog. It is not a switch and has no undo; Windows builds the index
again by itself.

## Startup and load

`src/startup.rs` and `src/win_startup.rs` list what starts with Windows (`Run`, the Startup folders, sign-in tasks of other
companies, Store apps) and turn it off the way Task Manager does, in `StartupApproved`. That state is Windows' own, so there
is no backup and "undo everything" does not touch it. Windows, drivers, antivirus and anticheat have no switch, and the
administrator process refuses them too. The load comes from one question about all processes, asked twice a second apart.

## Same view for all folders

`sameview` moves aside only `Bags\<number>\Shell` of File Explorer (`src/win_views.rs`), never `BagMRU` or the rest of a bag,
and gives it back when turned off.

## What keeps the PC awake

Windows tells only administrators, so `--optimize awake` runs `powercfg /requests` and leaves its answer in our HKLM key;
`src/awake.rs` reads it. The page asks only on a click.

## Folders from OneDrive

`src/onedrive.rs` copies Desktop, Documents, Pictures, Music and Videos back to the disk when they lie in OneDrive's folder.

- Nothing is deleted or overwritten. A different file with the same name stays, and the copy gets "(OneDrive)" in its name.
- Windows gets the new place only when every file has a copy. Until then a stop, an error or a power cut changes nothing,
  and the next try goes on where the last one ended.
- The preview reads names, sizes and times only, so that it downloads nothing.
- Links to other places are counted, not followed.
- Not tested: the last step, `SHSetKnownFolderPath`, which Wine does not have, and files that are only in the cloud.

## Windowed games

`windowedgames` is Windows' own "Optimizations for windowed games". It is one item of a text that holds other graphics
settings too (`A=1;B=0;`), so `Action::Item` changes that item only and refuses a value that is not a text.
Turning on Auto HDR in Windows turns it on as well. There is no switch for turning full screen optimizations off:
Microsoft added them to make switching out of full screen faster.

## PowerToys

PowerToys makes its sign-in task again whenever it is opened with "run at startup" on, so `powertoys` also sets its own policy.
With the policy PowerToys deletes the task instead. We keep a copy of the task in our HKLM key and undoing registers it again.

## Administrator rights

The window has none. For changes that need them the crate starts the same program again as
`--optimize on|off|undo <SID> <ids>` `--optimize rebuild-index` or
`--optimize startup on|off <ids>` and Windows asks the user. That process accepts only ids from the table and
startup entries that exist.
So `ultra_optimize::elevated()` must be the first call in `main`.

## Tests

`cargo test` runs the logic in memory. On a throwaway Windows or in Wine, `ULTRA_OPTIMIZE_REAL=1` also turns everything
on and back in the real registry. Not testable in Wine: scheduled tasks, the Windows index, Store apps, restore points and whether Windows
obeys each value.
