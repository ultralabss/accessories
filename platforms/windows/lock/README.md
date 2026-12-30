# Ultra Lock for Windows

Chosen programs open only after Windows Hello or a PIN. In the single exe it is `UltraAccessories.exe --lock`, which
ends at once when nothing is locked. The page for it is `settings/ui/lock.js`.

## What it protects against

Somebody who sits down at the unlocked computer and clicks on a program. It is not a wall against somebody who knows
Windows, and the page in settings says so:

- Whoever ends Ultra Accessories (its menu, the Task Manager) ends the lock too. This is on purpose: nobody may be shut
  out of their own computer by it.
- The files of the program are not encrypted, and its messages in the corner stay visible.
- A window can be seen for a moment before it goes down, and Windows' own Alt+Tab keeps its last picture. Our dock and
  our Alt+Tab show neither picture nor title (window property `UltraLocked`).
- Programs with administrator rights may refuse to be minimized. A window that stays up for 6 seconds is given up on: its program is left open until the lock starts again, and the log says so.

Against strangers there is Win+L and BitLocker.

## How it works

- `watch.rs`: Windows reports new, restored and foreground windows (`SetWinEventHook`, out of context). Windows of a
  locked program are minimized and the panel asks. Nothing is put into other programs, none is stopped, started or
  changed, and no file or registry entry of theirs is touched. After Cancel the window stays minimized.
- Without news from Windows the windows that are held down are looked at once a second.
- It locks again after the program is closed, or minutes after its last window was minimized or closed, and always when
  Windows is locked or its session is disconnected. What starts while nobody uses the computer goes down without a question.
- `model.rs`: a program is known by its application id (Store) or by its file without the folders named after a
  version, so updates do not unlock it.
- Never locked: what lies in the Windows folder, Windows' own Store apps, Defender, our own program, and games (known
  folders of launchers, or an anticheat beside the program). Of other processes only the name is read
  (`PROCESS_QUERY_LIMITED_INFORMATION`).
- `hello.rs`: `UserConsentVerifier` for the window of the panel. Windows asks; we get yes or no.
- `store.rs`: `%APPDATA%\Ultra Accessories\lock.dat`, encrypted by Windows for the account (DPAPI). The PIN (4 to 12
  digits) is there only as PBKDF2-SHA256 with 600,000 rounds. After five wrong ones there is a pause of 30 s, up to 5 min.
- `lock.log` has errors only, never names of programs.

## Ways out

- "I cannot unlock" in the panel: an hour later everything is unlocked and the PIN deleted. Unlocking before that stops it.
- Quitting Ultra Accessories.
- A missing or damaged `lock.dat` means that nothing is locked. An uninstaller has to delete it.

## For the settings

`--lock --ask confirm|pin|hello` shows the panel for one question. Exit code 0: yes, 1: no, 2: it could not ask. The
lock reads its file again on the message `UltraAccessories.SettingsChanged`; `WM_CLOSE` to the class `UltraLock` ends it.

## Tests

`cargo test`, also in Wine with a stand-in `magnification.dll`. The feature `shots` adds `--shots <folder>`, which draws
the panel over `dark.png` and `light.png`, and `--try <exe>`, which locks one program with the PIN 2580.

Tried in Wine with a small program: locking at the start, for a new and for a restored window, wrong and right PIN,
cancel, locking again after closing and with Windows, and letting go at the end. Not tried on real Windows: Windows
Hello, Store apps, glass, programs with administrator rights, how long a window is seen, and any anticheat.
