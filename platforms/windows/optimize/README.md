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

## Administrator rights

The window has none. For changes that need them the crate starts the same program again as
`--optimize on|off|undo <SID> <ids>` and Windows asks the user. That process accepts only ids from the table.
So `ultra_optimize::elevated()` must be the first call in `main`.

## Tests

`cargo test` runs the logic in memory. On a throwaway Windows or in Wine, `ULTRA_OPTIMIZE_REAL=1` also turns everything
on and back in the real registry. Not testable in Wine: scheduled tasks, Store apps, restore points and whether Windows
obeys each value.
