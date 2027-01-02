"""Makes outfit.ttf: one weight of Outfit (SIL OFL 1.1, OUTFIT.txt) with the letters of Latin scripts.

    pip install fonttools skia-pathops
    python font.py 'Outfit[wght].ttf'     # github.com/google/fonts, ofl/outfit

The outlines of letters are drawn as well, so the overlaps of their parts are removed.
"""
import sys
from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import OverlapMode, instantiateVariableFont

f = instantiateVariableFont(TTFont(sys.argv[1]), {"wght": 560}, overlap=OverlapMode.REMOVE)
o = Options()
o.layout_features = ["kern", "mark", "mkmk", "ccmp", "locl"]
o.hinting = False
s = Subsetter(o)
s.populate(unicodes=[*range(0x20, 0x250), *range(0x300, 0x370), *range(0x1E00, 0x1F00), *range(0x2010, 0x2040), 0x20AC])
s.subset(f)
# Not the name of the original: what we ship is changed.
for r in f["name"].names:
    if r.nameID in (1, 3, 4, 6, 16):
        r.string = "UltraVerse"
f.save("outfit.ttf")
