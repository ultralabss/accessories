#!/usr/bin/env python3
"""Builds the island's sounds from two recorded notes, so that all of them are in one key.

Needs numpy. Usage: make.py <output folder>
"""
import pathlib
import sys
import wave

import numpy as np

HERE = pathlib.Path(__file__).parent
RATE = 32000
# Pitch of the source notes in Hz.
SOURCE = {"warm": 632.6, "glass": 2486.0}
D5, FS5, A5, D6, FS6, A6 = 587.33, 739.99, 880.0, 1174.66, 1479.98, 1760.0

# name: total seconds, decay seconds, [(start, pitch, level)]
SOUNDS = {
    "charge": (0.9, 0.24, [(0.0, A5, 0.8), (0.095, D6, 1.0)]),
    "unplug": (0.7, 0.16, [(0.0, D6, 0.8), (0.095, A5, 0.9)]),
    "low": (0.8, 0.15, [(0.0, D5, 1.0), (0.19, D5, 0.9)]),
    "connect": (1.0, 0.26, [(0.0, D5, 0.7), (0.075, FS5, 0.8), (0.15, A5, 1.0)]),
    "notify": (0.9, 0.24, [(0.0, D6, 1.0), (0.05, FS6, 0.45)]),
    "drop": (0.3, 0.045, [(0.0, A5, 0.7), (0.045, A6, 0.8)]),
    # Played in a loop; the end is silent on purpose.
    "timer": (2.6, 0.30, [(0.0, D5, 0.8), (0.16, FS5, 0.85), (0.32, A5, 0.9), (0.48, D6, 1.0), (0.80, A5, 0.7), (0.96, D6, 0.9)]),
}
# How much of each source note is heard, and how loud the result is.
KITS = {"glass": {"warm": 0.62, "glass": 0.30}, "soft": {"warm": 1.0, "glass": 0.0}}
RMS = {"timer": 0.11, "drop": 0.06}


def load(name):
    with wave.open(str(HERE / "source" / f"{name}.wav")) as w:
        assert w.getsampwidth() == 2 and w.getnchannels() == 1
        x = np.frombuffer(w.readframes(w.getnframes()), "<i2") / 32768
        return x / abs(x).max(), w.getframerate()


def note(src, rate, base, pitch, seconds, decay):
    n = int(seconds * RATE)
    at = np.arange(n) * (pitch / base) * rate / RATE
    x = np.interp(at, np.arange(len(src)), src, right=0.0)
    t = np.arange(n) / RATE
    return x * np.minimum(1, t / 0.002) * np.exp(-t / decay)


def sound(kit, name):
    total, decay, notes = SOUNDS[name]
    out = np.zeros(int(total * RATE))
    for start, pitch, level in notes:
        a = int(start * RATE)
        left = total - start
        for part, gain in KITS[kit].items():
            if gain:
                # The glass layer rings two octaves up and dies sooner.
                p, d = (pitch, decay) if part == "warm" else (pitch * 2, decay * 0.7)
                src, rate = SRC[part]
                out[a:] += level * gain * note(src, rate, SOURCE[part], p, left, d)[: len(out) - a]
    end = int(0.03 * RATE)
    out[-end:] *= np.linspace(1, 0, end)
    loud = np.sqrt(np.convolve(out**2, np.ones(1600) / 1600, "same").max())
    out *= RMS.get(name, 0.085) / loud
    assert abs(out).max() < 0.9, (kit, name)
    return out


if __name__ == "__main__":
    SRC = {n: load(n) for n in SOURCE}
    for kit in KITS:
        folder = pathlib.Path(sys.argv[1]) / kit
        folder.mkdir(parents=True, exist_ok=True)
        for name in SOUNDS:
            with wave.open(str(folder / f"{name}.wav"), "wb") as w:
                w.setnchannels(1)
                w.setsampwidth(2)
                w.setframerate(RATE)
                w.writeframes((sound(kit, name) * 32767).astype("<i2").tobytes())
