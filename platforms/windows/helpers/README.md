# Ultra Helpers

Small fixes of how Windows behaves. Each has a switch on the page Správanie (Behavior) of the settings window. The modes (Režimy) run here too.

`ultra_helpers::main(args)` runs until its window `UltraHelpers` gets `WM_CLOSE`; a newer copy closes the running one
first. `--restore` gives back by hand what a crash has left changed. Without a switch turned on it only waits for messages.

## Settings

In `%APPDATA%\Ultra Accessories\island.cfg`, read again after the message `UltraAccessories.SettingsChanged`.

| Key | Default | Does |
| --- | --- | --- |
| `win_return` | `1` | windows go back to their places when the same monitors are there again |
| `reopen` | `1` | programs, folders and documents that were open are offered after the next sign-in |
| `focus_keep` | `0` | another window that takes the keyboard while the user types is sent back |
| `unzip` | `0` | archives are taken out as soon as they are downloaded |
| `unzip_bin` | `0` | and then go to the bin; only with `unzip` |
| `sound_keep`, `mic_keep` | `0` | sound and the microphone stay on their device when another one is connected |
| `mic_hotkey` | empty | mutes all microphones, with `../island/src/micmute.rs`; the island shows it |
| `keys_app` | `0` | every program remembers its keyboard layout |
| `keys_fixed` | `0` | Alt + Shift and Ctrl + Shift do not change the layout |
| `keys_clean` | `0` | layouts that are loaded but missing in Windows' list are removed |
| `mode_hotkey` | empty | turns the mode used last on, or off the one that is on |
| `corner_tl`, `corner_tr`, `corner_bl`, `corner_br` | `none` | `desktop`, `windows`, `search`, `lock`, `off` |

## How it works and where it ends

Nothing is injected. There is one keyboard hook, for Win + Shift + S (`shot_win`, on by default): Explorer holds that shortcut, so `../switch/src/tap.rs` takes the S. It looks at no other key, and is gone while a program fills the screen or Valorant or League of Legends runs (`../switch/src/judge.rs`). Riot's games are never touched, and neither are windows in full screen.

- **Places** (`places.rs`): while it is calm, every five seconds and after each move by hand, the places are noted for the
  current arrangement of monitors. After a change they are put back 1.2 s later and checked twice more. Only the place
  changes; a window minimized or maximized meanwhile stays so. Programs with administrator rights refuse.
- **Session** (`session.rs`): every five seconds what is open goes to `session.txt`. After a new sign-in, told by a registry
  key that lasts only until sign-out, it becomes `session.last.txt`. 15 s later the island gets `UltraAccessories.Reopen` with
  the number of things that are missing (0 takes the offer away). The same message to `UltraHelpers` with 1 opens them, with
  0 only answers how many there are. Left out: programs with administrator rights, installers, games in full screen, and
  programs started with a script. Of the arguments only existing documents are used. Quitting the program empties the
  list, turning it off deletes both files. An unused offer survives another restart within ten minutes.
- **Focus** (`focus.rs`): Windows has no permitted way to forbid it from outside, so the other window is in front for a
  moment. Typing means a writing key within 1.5 s and no mouse after it. Raw input tells about keys; only the time of the
  last one is kept, never which it was. A program that insists a third time within ten seconds is let through.
- **Downloads** (`unzip.rs`, what counts as one in `downloads.rs`): Windows tells of changes in the downloads folder, folders inside it are
  not watched. An archive is taken out when it carries the mark of the internet and is less than ten minutes old, or when a
  file under way (`.crdownload`, `.part` …) went as it came. So nothing happens to those that were there before, that the user made or
  moved there, or got back from the bin. It must rest for 1.5 s and be free. Of several parts all are awaited, for up to
  a day. One with a password, broken or too large stays, and the island says so. Only drives with a bin send archives there.
- **Sound** (`sound.rs`): Windows does not say who switched. A change within six seconds after a device came counts as
  Windows' own and is undone once; any other is the user's choice. Whoever lets the
  user choose a device posts the registered message `UltraAccessories.SoundChosen` to `UltraHelpers` just before the change. `IPolicyConfig` is undocumented, as in the bar.
- **Keyboards** (`keyboards.rs`): the layout for each program uses Windows' own setting until sign-out and
  `keyboards.txt`. The original shortcuts are noted in `HKCU\Software\Ultra Accessories\Helpers` and put back at the end. A layout
  is removed only if the list of Windows can be read and has at least one of the loaded ones, and is tried once.
- **Corners** (`corners.rs`): the pointer is asked for every 50 ms while a corner is set. It must rest there for a quarter
  of a second, with no button held. Corners where another monitor continues do nothing.

## Modes

As Focus on a Mac (`modes/`): Nerušiť, Sústredenie, Práca, Čas pre seba, Hranie, Spánok, Prezentácia and the user's own, ten at most.
What each does is in `modes.json` (`model.rs`, also changed by the settings window); the first start puts in the programs
found on this computer. Nothing turns on by itself until the user says so.

- **Which is on** (`model.rs`, `Turn`): what the user turned on wins; otherwise the latest of the reasons that hold (time, an open
  program, a game, a shared screen), and when it is gone the one before. Turning a mode off by hand refuses the reasons that
  hold just then until they have been gone once.
- **Notifications** (`quiet.rs`): the bubble and the sound of each quiet program are turned off with the values `ShowBanner` and `SoundFile`
  that Windows' own settings use (`HKCU\...\Notifications\Settings`). Windows follows at once and keeps the notifications in its
  list. Every 5 s programs that have just come are added. What was there before is noted first (`modes.banners.json`) and put back at the
  end, after a crash at the next start; what the user has changed meanwhile stays. Alarms of Windows always come. Do Not Disturb itself is not
  touched: on Windows 26100 every order to its undocumented server `QuietHoursSettings` crashed the notification service.
  `quiet=failed` says that the registry refused. Programs that draw their own bubbles are not reached; putting them away is what helps.
- **Put away** (`hush.rs`): their windows are minimized once and their sound sessions muted. A program the user brings back is left
  alone until the mode ends.
- **Also**: the PC stays awake, the dark look of Windows, programs that open with the mode.
- **Game** is what Windows lists in `GameConfigStore`, or a window in front of a known shop's folder. **Screen sharing** is the
  property `UltraAccessories.Sharing` (1) on the island's window `UltraIslandInput`, or a slide show of PowerPoint.

Other parts read `mode.txt` after the registered message `UltraAccessories.Mode`, which goes to `UltraIslandInput` and `UltraBarInput`
(WPARAM 1 on, 0 off; LPARAM 1 when another mode is on than before). It holds as long as the window `UltraHelpers` exists:

| Line | Value |
| --- | --- |
| `id`, `name`, `icon`, `color` | the mode that is on, `id` is empty for none; icons are in `../ui/modes.json` |
| `until` | its end in seconds of Unix time, or 0 |
| `by` | `hand`, `time`, `app`, `share`, `game` |
| `silent`, `badges` | `silent=1`: the island makes no sound except alarms and timers; `badges=0`: the dock shows no numbers |
| `quiet` | `ok`, `failed` |
| `last` | the mode used last |
| `mode` | one line for each: id, icon and name, with tabs between |

The same message to `UltraHelpers` asks for something: WPARAM 0 to be told, 1 turn off, 2 turn on the mode with the number in the low word
of LPARAM, for the minutes in the high word (0 until it is turned off).

## Files

`helpers.log` and `helpers.old.log`: what was done, with names of programs only. `keyboards.txt`: programs and their layouts.
`modes.json`: the modes. `mode.txt`: the one that is on. `modes.kept.json`, `modes.banners.json`, `modes.muted.txt`: what to put back.
`session.txt`, `session.last.txt`: programs, folders and documents that were open, never sent anywhere.

## Tests

`cargo test --lib --target x86_64-pc-windows-gnu`, also under Wine. Wine reports no foreground changes of other programs;
the feature `poll` asks for them instead. Under Wine the return of the keyboard was tried with two programs. Reopening was tried
there with Notepad; downloads of one and of several parts were, but not the bin, which Wine does not have; documents, folders and programs from the Store were not, Wine does not tell them. Monitors, sound
devices, `keys_app`, `keys_clean` and the actions of the corners need a real Windows and have not been tried there yet.

That notifications stay quiet is checked on a real Windows by `tests/toast.ps1`, run for each pull request. Muting, games and the dark look
of a mode have only been tried in parts under Wine.
