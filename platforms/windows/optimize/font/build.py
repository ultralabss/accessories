#!/usr/bin/env python3
"""Builds the 12 faces that can stand in for Segoe UI: Inter with the measures of Segoe UI, plus the scripts Inter lacks.

pip install fonttools ttfautohint-py uharfbuzz
build.py <folder with the sources> <output folder>

Sources, from github.com/google/fonts (ofl/): inter, notosansarabic, notosanshebrew, notosansarmenian, notosansgeorgian,
saved as Inter.ttf, InterI.ttf, Arab.ttf, Hebr.ttf, Armn.ttf, Geor.ttf.
"""
import lzma
import os
import struct
import sys
import tempfile
from concurrent.futures import ProcessPoolExecutor

from fontTools import subset
from fontTools.merge import Merger
from fontTools.ttLib import TTFont
from fontTools.ttLib.scaleUpem import scale_upem
from fontTools.varLib.instancer import instantiateVariableFont
from ttfautohint import ttfautohint

SRC, OUT = sys.argv[1:3]
UPEM = 2048
# With this size the usual text of Windows is as wide as in Segoe UI (measured against Selawik, which has the same widths).
SIZE = 0.93
WEIGHTS = {"light": 300, "semilight": 350, "regular": 400, "semibold": 600, "bold": 700, "black": 900}
OTHERS = {
    "Arab.ttf": "U+0600-06FF,U+0750-077F,U+FB50-FDFF,U+FE70-FEFC",
    "Hebr.ttf": "U+0591-05F4,U+FB1D-FB4F",
    "Armn.ttf": "U+0531-058F,U+FB13-FB17",
    "Geor.ttf": "U+10A0-10FF,U+1C90-1CBF,U+2D00-2D2D",
}


def load(name, weight, **axes):
    f = TTFont(os.path.join(SRC, name))
    return instantiateVariableFont(f, {"wght": weight, **axes})


def cut(f, unicodes, features):
    o = subset.Options(layout_features=features, name_IDs=[], notdef_outline=True, hinting=False, glyph_names=False)
    o.drop_tables += ["MVAR", "STAT", "HVAR", "avar", "DSIG", "meta", "gasp"]
    s = subset.Subsetter(o)
    s.populate(unicodes=unicodes)
    s.subset(f)


def size(f):
    scale_upem(f, round(UPEM * SIZE))
    f["head"].unitsPerEm = UPEM


def build(job):
    face, weight, italic = job
    f = load("InterI.ttf" if italic else "Inter.ttf", weight, opsz=14)
    # Windows lines up numbers in columns, so digits of one width are the normal ones, as in Segoe UI.
    tnum = {}
    for r in f["GSUB"].table.FeatureList.FeatureRecord:
        if r.FeatureTag == "tnum":
            for i in r.Feature.LookupListIndex:
                for t in f["GSUB"].table.LookupList.Lookup[i].SubTable:
                    tnum.update(getattr(getattr(t, "ExtSubTable", t), "mapping", {}))
    for t in f["cmap"].tables:
        for c in range(0x30, 0x3A):
            if c in t.cmap:
                t.cmap[c] = tnum.get(t.cmap[c], t.cmap[c])
    # Without `calt`: it would turn -> in file names into an arrow.
    cut(f, sorted(f.getBestCmap()), ["ccmp", "locl", "mark", "mkmk", "kern", "case", "frac", "pnum", "tnum", "zero"])
    size(f)
    with tempfile.TemporaryDirectory() as d:
        paths = [os.path.join(d, "0.ttf")]
        f.save(paths[0])
        for name, ranges in OTHERS.items():
            o = load(name, weight, wdth=100)
            have = o.getBestCmap()
            want = [c for r in ranges.split(",") for a, b in [r[2:].split("-")] for c in range(int(a, 16), int(b, 16) + 1) if c in have]
            cut(o, want, ["ccmp", "locl", "mark", "mkmk", "kern", "init", "medi", "fina", "isol", "rlig", "liga", "calt", "curs"])
            size(o)
            paths.append(os.path.join(d, name))
            o.save(paths[-1])
        f = Merger().merge(paths)
        # The measures of Segoe UI, so nothing moves or gets cut off.
        h, w = f["hhea"], f["OS/2"]
        h.ascent, h.descent, h.lineGap = 2210, -514, 0
        w.sTypoAscender, w.sTypoDescender, w.sTypoLineGap = 1491, -431, 307
        w.usWinAscent, w.usWinDescent = 2210, 514
        w.usWeightClass, w.usWidthClass, w.fsType = weight, 5, 0
        w.achVendID = "ULTR"
        w.fsSelection = (w.fsSelection & ~0b11100001) | (1 if italic else 0) | (0x20 if weight == 700 else 0) | (0 if italic or weight == 700 else 0x40)
        f["head"].macStyle = (1 if weight == 700 else 0) | (2 if italic else 0)
        w.recalcUnicodeRanges(f)
        w.recalcCodePageRanges(f)
        n = f["name"]
        n.names = []
        n.setName("Copyright 2020 The Inter Project Authors, 2022 The Noto Project Authors. Changed by Ultra Labs.", 0, 3, 1, 0x409)
        n.setName("Ultra UI", 1, 3, 1, 0x409)
        n.setName("Regular", 2, 3, 1, 0x409)
        n.setName("SIL Open Font License 1.1, https://openfontlicense.org", 13, 3, 1, 0x409)
        raw = os.path.join(d, "raw.ttf")
        f.save(raw)
        out = os.path.join(OUT, face + ("-italic" if italic else "") + ".ttf")
        ttfautohint(in_file=raw, out_file=out, hinting_range_max=36, hinting_limit=100, no_info=True)
    f = TTFont(out)
    # Hinting may have changed these.
    w, h = f["OS/2"], f["hhea"]
    w.usWinAscent, w.usWinDescent, h.ascent, h.descent = 2210, 514, 2210, -514
    f.save(out)
    return out, os.path.getsize(out), len(f.getBestCmap())


if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    with ProcessPoolExecutor() as p:
        for r in p.map(build, [(n, w, i) for i in (False, True) for n, w in WEIGHTS.items()]):
            print(*r)
    # One archive for all faces, because they share much: count, then length and bytes of each, in the order of src/font.rs.
    files = [open(os.path.join(OUT, w + i + ".ttf"), "rb").read() for i in ("", "-italic") for w in WEIGHTS]
    data = struct.pack("<I", len(files)) + b"".join(struct.pack("<I", len(f)) + f for f in files)
    with open(os.path.join(OUT, "faces.xz"), "wb") as f:
        f.write(lzma.compress(data, check=lzma.CHECK_CRC32, preset=9 | lzma.PRESET_EXTREME))
