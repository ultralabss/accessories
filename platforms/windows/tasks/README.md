# Ultra Tasks: our own Task Manager

`UltraAccessories.exe --tasks`, or `UltraTasks.exe` on its own. Drawn natively like the dock and the island, not a web
page, so that it opens at once also when the PC is busy. Looks like our file manager (`../files`): sizes, colours,
the font Inter and the sidebar come from its `style.css` (`../ui/DESIGN.md`), and
so do the blue and violet gradients in the glass (`view::background`); the wallpaper is not used. Follows `settings_theme`, `accent`, `style`,
`win_glass` and `lang`.

| Page | What it does |
| --- | --- |
| Procesy | programs with their processes, filters, search by typing, sorting by a column; end, close, suspend, efficiency mode, restart of Explorer |
| Výkon | graphs of the last minute, each processor core, memory, graphics, disk, network |
| Čo spomaľuje | what loads the PC over the last 10 seconds, programs that do not answer, full memory or disk, heat |
| Spúšťanie | what starts with Windows, from `../optimize`, the same switches as in the settings |
| Služby | services, start and stop |

Keys: arrows, Enter opens a program's processes, Delete ends, F5, Ctrl+F, Ctrl+1 to 5, Esc.

## Administrator rights

- The start asks Windows for them (`runas`). A yes starts the program again with `--admin`.
- A no opens the limited version: all processes are listed, but those of other users and with higher rights cannot be
  ended, services cannot be switched and there is no network column. The button at the lower left asks again.
- `--limited` never asks. A second start only brings the open window to the front.
- Links and folders are opened by the Explorer that already runs, so nothing inherits the rights.

## Rules

- Nothing is injected or hooked, and there is no driver. The list, load, memory, disk and paths come from
  `NtQuerySystemInformation`, so no process is opened just to be shown: games with an anticheat watch that.
  A process is opened only for what the user does with it: ending, suspending, efficiency mode, and the right-click
  menu, which looks whether that mode is on.
- A process is ended only if it still has the time of its start that was shown (`act::open`), because Windows gives
  numbers of ended processes to new ones. Those Windows cannot live without are refused, other parts of Windows need
  a yes.
- Network by program needs Windows' event tracing, which only administrators may start. The session is named and is
  ended with the window; one left by a crash is ended at the next start.
- Nothing is measured while the window is minimized.
- Ctrl+Shift+Esc and Ctrl+Alt+Del still open the one of Windows. Taking them over would need a redirect of
  `taskmgr.exe` (IFEO), which antivirus programs treat as an attack.
- If the window cannot be made, `taskmgr.exe` is started instead.

Ideas from WinRust (instant opening, "What's slow", a second start that finds the first); no code from it.

## Files and checks

`model.rs` thinks and has the tests, `sample.rs` looks at the processes, `net.rs` at the traffic, `act.rs` does things,
`view.rs` draws, `lib.rs` is the window.

    cargo test --lib --target x86_64-pc-windows-gnu          # with Wine as the runner
    UltraTasks.exe --shots <folder>                          # built with --features shots; pictures with made-up programs

Checked under Wine 9: the list, search, menu, ending a program, all pages, sizing, maximizing, a second start,
closing. Wine always says it is an administrator and knows neither event tracing for the network, graphics counters
nor unpacking of the font, so **these are not tried on real Windows**: the question for rights and its refusal, the
network column, load of the graphics card and disk, services, efficiency mode, the font, and how fast it opens.
