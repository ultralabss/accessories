# Trial of offline Slovak dictation

December 2026. Which free model writes Slovak best without the internet, and is it fast enough? What came of it is
`platforms/windows/dictate`.

Share of wrong words (WER, after removing capitals and punctuation), the lower the better:

| Model (int8) | Read sentences, FLEURS, 100 | Free speech, VoxPopuli | Download | Memory | Seconds per second of speech |
| --- | --- | --- | --- | --- | --- |
| **Parakeet v3 SK** (KInIT, CC BY 4.0) | 8.8 % | **6.0 %** (80) | 671 MB | 1.3 GB | **0.06** |
| Whisper large-v3-turbo SK (KInIT, MIT) | 6.0 % | 5.6 % (40) | 788 MB | 1.6 GB | 0.46 |
| Canary 1B v2 (NVIDIA, CC BY 4.0) | 8.7 % | | 1.4 GB | 2.6 GB | 0.27 |
| Whisper small SK (Apache-2.0) | 9.6 % | | 242 MB | 0.65 to 1 GB | 0.17 |
| Parakeet v3 (NVIDIA, CC BY 4.0) | 11.2 % | 13.1 % (80) | 671 MB | 1.3 GB | 0.06 |
| Whisper large-v3-turbo (OpenAI, MIT) | 14.0 % | | 1.6 GB | 2.0 GB | |
| Whisper small (OpenAI, MIT) | 38.2 % (40) | | 464 MB | | |

With noise at 10 dB, Parakeet v3 SK has 7.2 % in free speech (40) and 14.5 % in read sentences (50).

Parakeet v3 SK was chosen: as good as Whisper in free speech, seven times faster, and it adds punctuation there.

Read with care: KInIT trained its models also on FLEURS (another part of it), so those numbers flatter them; VoxPopuli is
speech from the European Parliament, not a person at a laptop. The samples are small. Speed is from 4 threads of a 2.3 GHz
server processor limited to the instructions of an ordinary one (`avx2only.c`); no real laptop was measured.

`bench.py` measures: `python bench.py nemo <model folder> --fleurs <folder> --n 100 --threads 4 --out result.json`.
FLEURS is CC BY 4.0; VoxPopuli is CC0 according to its authors. No recording is in this repository.
