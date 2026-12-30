# Ultra Dictation

Typing by voice in Slovak. Part `--dictate` of the one program; off until the user turns it on (Settings › Dictation).
Everything is recognised on this computer: the internet is needed once, for the download.

| Argument | What it does |
| --- | --- |
| `--dictate` | waits for the shortcut; ends at once where `dictate` is not `1`. A new one takes over from a running one |
| `--dictate --measure speech.wav` | the text and the times of a recording (16 kHz, 16 bits, one channel) into `speech.wav.txt` |

The keys `dictate` and `dictate_key` are in `../settings/README.md`. The settings page is `../settings/ui/dictate.js`.

- **Shortcut**: press, speak, press again; or hold it while speaking (over 450 ms). Esc throws the recording away.
- **Text** is typed with `SendInput`, so the clipboard stays as it was. If the window changed meanwhile, or runs with
  administrator rights, the text goes to the clipboard and the bubble says so.
- **Long speech** is recognised in pieces, cut at pauses of the voice, while the user still speaks. 10 minutes at most.
- **Memory**: the model takes about 1.3 GB while it is loaded; 3 minutes after the last use it is let go.
- **Privacy**: what was said is never written to a file or a log. `dictate.log` has only lengths, times and errors.

## What it downloads

Into `%LOCALAPPDATA%\Ultra Accessories\dictation`, 689 MB together; `src/fetch.rs` pins every file by its SHA-256.
An interrupted download goes on where it stopped. `state.txt` holds the bytes that are done and the fault, for the settings.

| What | From | Licence |
| --- | --- | --- |
| parakeet-tdt-0.6b-v3-sk (KInIT, from NVIDIA's), int8 by vibeide-dev, 671 MB | Hugging Face, a fixed revision | CC BY 4.0 |
| sherpa-onnx 2.0.4 with ONNX Runtime, 18 MB | PyPI, the package for Windows | Apache-2.0, MIT |

Notices are in `THIRD-PARTY.md`, shown in Settings › About. How the model was chosen: `../../../experiments/dictation`.

The converted model belongs to a private person's account and could disappear. The licence allows us to keep a copy;
once Ultra Labs has a place for files, put it there and change `MODEL` in `fetch.rs`.

## Code

`cut.rs` (pauses), `words.rs` (capitals, joining), `config.rs` and `fetch.rs` work anywhere, so `cargo test` runs on Linux.
`audio.rs` the microphone (WASAPI), `engine.rs` the C interface of sherpa-onnx, loaded at run time; its struct offsets are
those of 2.0.4, so the version changes only together with them. `insert.rs` typing, `view.rs` the bubble, `app.rs` the loop.
`--shots <folder>` with the feature `shots` draws the bubble over `dark.png` and `light.png` (960 × 212).

## Limits

- About 6 words of 100 are wrong in free speech, more in noise. Foreign names and numbers suffer most.
- The language is recognised from the voice and cannot be forced: Czech, English, German, Polish, Hungarian and Ukrainian
  also come out, but only Slovak was measured. Now and then a Czech letter appears in a Slovak word.
- Tried only under Wine: shortcut, holding, Esc, long speech, typing into Notepad, the clipboard, the whole download and
  its continuation. Not tried: real Windows, a real microphone, programs with administrator rights, an antivirus, the
  glass over a real desktop, an ordinary laptop (its speed was only simulated).
