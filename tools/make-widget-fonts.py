#!/usr/bin/env python3
"""Builds the widget fonts in fonts/ from the open-licence (SIL OFL 1.1) sources: a fixed weight cut from the variable fonts, subset to
Latin and Cyrillic letters, digits and punctuation, renamed "Neri ..." (a modified, subset copy). Sources in $1 (default ~/.cache/wfonts):
Outfit[wght].ttf, JetBrainsMono[wght].ttf, InstrumentSerif-Italic.ttf, SpaceMono-Regular.ttf, BebasNeue-Regular.ttf. Needs fonttools."""
import sys, os
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools import subset

src = sys.argv[1] if len(sys.argv) > 1 else os.path.expanduser("~/.cache/wfonts")
out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "fonts")
UNI = "U+0020-007E,U+00A0-00FF,U+0131,U+0152-0153,U+2013-2014,U+2018-201E,U+2022,U+2026,U+2190-2193,U+00B0,U+2212,U+0400-04FF"

def make(file, axes, family, style, dest):
    f = TTFont(os.path.join(src, file))
    if axes:
        f = instantiateVariableFont(f, axes)
    opts = subset.Options()
    opts.layout_features = ["kern", "liga", "tnum", "lnum", "case"]
    opts.name_IDs = [0, 1, 2, 3, 4, 5, 6, 13, 14]
    opts.notdef_outline = True
    ss = subset.Subsetter(opts)
    ss.populate(unicodes=subset.parse_unicodes(UNI))
    ss.subset(f)
    n = f["name"]
    full = family if style == "Regular" else f"{family} {style}"
    for rec in list(n.names):
        if rec.nameID in (16, 17, 21, 22, 25):
            n.removeNames(nameID=rec.nameID)
    for pid, eid, lid in ((3, 1, 0x409), (1, 0, 0)):
        n.setName(family, 1, pid, eid, lid); n.setName(style, 2, pid, eid, lid)
        n.setName(full, 4, pid, eid, lid); n.setName(full.replace(" ", "") , 6, pid, eid, lid)
        n.setName(full + " (subset of an OFL font)", 3, pid, eid, lid)
    if "STAT" in f: del f["STAT"]
    f.save(os.path.join(out, dest))
    print(dest, os.path.getsize(os.path.join(out, dest)))

make("Outfit[wght].ttf", {"wght": 800}, "Neri Slab", "Regular", "NeriSlab.ttf")
make("Outfit[wght].ttf", {"wght": 300}, "Neri Thin", "Regular", "NeriThin.ttf")
make("BebasNeue-Regular.ttf", None, "Neri Condensed", "Regular", "NeriCondensed.ttf")
make("InstrumentSerif-Italic.ttf", None, "Neri Serif Italic", "Regular", "NeriSerifItalic.ttf")
make("SpaceMono-Regular.ttf", None, "Neri Space Mono", "Regular", "NeriSpaceMono.ttf")
make("JetBrainsMono[wght].ttf", {"wght": 500}, "Neri Mono", "Regular", "NeriMono.ttf")
make("JetBrainsMono[wght].ttf", {"wght": 700}, "Neri Mono Bold", "Regular", "NeriMonoBold.ttf")
make("Outfit[wght].ttf", {"wght": 500}, "Neri Medium", "Regular", "NeriMedium.ttf")
