#!/usr/bin/env python3
"""Neri icon theme generator: writes a freedesktop icon theme (index.theme + SVGs) from the drawing below.

    gen.py OUTDIR [--accent #rrggbb]

Own drawing, no shape is taken from another icon set (docs/ICON-THEME.md). Three renderings of every icon:
  16x16   hinted: every edge on a pixel, every 1 px glyph line on a pixel centre (the glyph lattice is +-.5, +-1.5, +-2.5),
          also used for 32/48/64 px by the scalable directory (same drawing, 2x/3x/4x stays crisp)
  24x24   hinted on its own grid: the glyph is drawn at 2 px per unit so the strokes are 2 px
  scalable  the 16 drawing with a bigger app glyph, for 20 px and the fractional scales
A file is a page with a rounded outline, a lighter folded corner, a soft top light, a darker inner rim and a white line glyph or a
two-letter label in the Neri letter grid; the body colour of each category is lightened only as far as white ink keeps 3.4:1. Folders
use the accent, apps are squircle tiles.
"""
import colorsys, os, re, sys

# ---------------------------------------------------------------- colour
def hsl(h, s, l):
    return colorsys.hls_to_rgb((h % 360) / 360, l, s)

def lin(v):
    return v / 12.92 if v <= 0.03928 else ((v + 0.055) / 1.055) ** 2.4

def lum(c):
    return 0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])

def ratio(a, b):
    la, lb = lum(a), lum(b)
    if la < lb:
        la, lb = lb, la
    return (la + 0.05) / (lb + 0.05)

def contrast_white(c):
    return 1.05 / (lum(c) + 0.05)

def hexc(c):
    return "#%02x%02x%02x" % tuple(round(max(0, min(1, v)) * 255) for v in c)

def mix(a, b, t):
    return tuple(a[i] + (b[i] - a[i]) * t for i in range(3))

WHITE = (1.0, 1.0, 1.0)
BLACK = (0.0, 0.0, 0.0)
INK_MIN = 3.4

def tone(h, s=0.58, l=0.80):
    """the body colour of a hue: as light as it can be while white ink keeps INK_MIN"""
    while l > 0.15:
        c = hsl(h, s, l)
        if contrast_white(c) >= INK_MIN:
            return c
        l -= 0.01
    return hsl(h, s, 0.15)

def parse_hex(s):
    s = s.lstrip("#")
    return tuple(int(s[i:i + 2], 16) / 255 for i in (0, 2, 4))

def hue_of(c):
    return colorsys.rgb_to_hls(*c)[0] * 360

def rim_of(c):
    return mix(c, BLACK, 0.26)

# ---------------------------------------------------------------- the letter grid: 3 x 5 cells, strokes through the cell centres
FONT = {
    "A": "M.5 4.5V.5H2.5V4.5M.5 2.5H2.5", "B": "M.5 .5V4.5H2.5V.5ZM.5 2.5H2.5", "C": "M2.5 .5H.5V4.5H2.5", "D": "M.5 .5H1.5L2.5 1.5V3.5L1.5 4.5H.5Z",
    "E": "M2.5 .5H.5V4.5H2.5M.5 2.5H2", "F": "M2.5 .5H.5V4.5M.5 2.5H2", "G": "M2.5 .5H.5V4.5H2.5V2.5H1.5", "H": "M.5 .5V4.5M2.5 .5V4.5M.5 2.5H2.5",
    "I": "M.5 .5H2.5M1.5 .5V4.5M.5 4.5H2.5", "J": "M2.5 .5V4.5H.5V3.5", "K": "M.5 .5V4.5M2.5 .5L.5 2.5L2.5 4.5", "L": "M.5 .5V4.5H2.5",
    "M": "M.5 4.5V.5L1.5 1.5L2.5 .5V4.5", "N": "M.5 4.5V.5L2.5 4.5V.5", "O": "M.5 .5H2.5V4.5H.5Z", "P": "M.5 4.5V.5H2.5V2.5H.5",
    "Q": "M.5 .5H2.5V4.5H.5ZM1.5 3.5L2.5 4.5", "R": "M.5 4.5V.5H2.5V2.5H.5M1.5 2.5L2.5 4.5", "S": "M2.5 .5H.5V2.5H2.5V4.5H.5", "T": "M.5 .5H2.5M1.5 .5V4.5",
    "U": "M.5 .5V4.5H2.5V.5", "V": "M.5 .5L1.5 4.5L2.5 .5", "W": "M.5 .5V4.5H2.5V.5M1.5 2.5V4.5", "X": "M.5 .5L2.5 4.5M2.5 .5L.5 4.5",
    "Y": "M.5 .5L1.5 2.5L2.5 .5M1.5 2.5V4.5", "Z": "M.5 .5H2.5L.5 4.5H2.5",
    "0": "M.5 .5H2.5V4.5H.5Z", "1": "M.5 1.5L1.5 .5V4.5M.5 4.5H2.5", "2": "M.5 .5H2.5V2.5H.5V4.5H2.5", "3": "M.5 .5H2.5V4.5H.5M1.5 2.5H2.5",
    "4": "M.5 .5V2.5H2.5M2.5 .5V4.5", "5": "M2.5 .5H.5V2.5H2.5V4.5H.5", "6": "M2.5 .5H.5V4.5H2.5V2.5H.5", "7": "M.5 .5H2.5V4.5",
    "8": "M.5 .5H2.5V4.5H.5ZM.5 2.5H2.5", "9": "M2.5 2.5H.5V.5H2.5V4.5H.5",
    "+": "M.5 2.5H2.5M1.5 1.5V3.5", "#": "M.5 1.5H2.5M.5 3.5H2.5M1.5 .5V4.5", "-": "M.5 2.5H2.5", ".": "M1.5 4.5V4.5",
}

def label(text, cx, cy, cell=1.0, ink="#ffffff"):
    """a short label in the letter grid, centred on (cx, cy) with its top left on a whole pixel"""
    n = len(text)
    w = 3 * n + (n - 1)
    x0 = int(cx - w * cell / 2 + 0.5)
    y0 = int(cy - 5 * cell / 2 + 0.5)
    parts = []
    for i, ch in enumerate(text):
        parts.append(f'<path transform="translate({x0 + i * 4 * cell:g} {y0}) scale({cell:g})" d="{FONT[ch]}"/>')
    return (f'<g fill="none" stroke="{ink}" stroke-width="1" stroke-linecap="square" stroke-linejoin="miter">' + "".join(parts) + "</g>\n")

# ---------------------------------------------------------------- glyphs: local coordinates, a 6x6 pixel lattice of +-.5, +-1.5, +-2.5
INK = "#ffffff"
G = {
    "lines": 'M-2.5-2.5H2.5M-2.5-.5H2.5M-2.5 1.5H.5',
    "grid": 'M-2.5-2.5H2.5V2.5H-2.5ZM-2.5-.5H2.5M-.5-2.5V2.5',
    "slides": 'M-2.5-2.5H2.5V.5H-2.5ZM.5 .5V2.5M-1.5 2.5H2.5',
    "pdf": 'M-2.5 1.5Q-1.5-2.5 0-.5Q1.5 1.5 2.5-2',
    "image": 'M-2.5 2.5L-.5-.5L1.5 2.5ZM1.5-1.5V-1.5',
    "note": 'M.5 1.5V-2.5L2.5-1.5M-2.5 1.5H-.5V2.5H-2.5Z',
    "play": 'M-1.5-2.5L2.5 .5L-1.5 2.5Z',
    "zip": 'M.5-2.5V2.5M-.5-2.5H.5M.5-.5H1.5M-.5 1.5H.5',
    "code": 'M-.5-1.5L-2.5 .5L-.5 2.5M.5-1.5L2.5 .5L.5 2.5',
    "sliders": 'M-2.5-1.5H2.5M-2.5 1.5H2.5M-.5-2.5V-.5M.5 .5V2.5',
    "braces": 'M-.5-2.5H-1.5V-.5L-2.5 .5L-1.5 1.5V2.5H-.5M.5-2.5H1.5V-.5L2.5 .5L1.5 1.5V2.5H.5',
    "term": 'M-2.5-1.5L-.5 .5L-2.5 2.5M.5 2.5H2.5',
    "bolt": 'M.5-2.5L-1.5 .5H1.5L-.5 2.5',
    "font": 'M-2.5 2.5L-.5-2.5H.5L2.5 2.5M-1.5 .5H1.5',
    "disc": 'M-2.5-.5V.5H-1.5V2.5H1.5V.5H2.5V-.5H1.5V-2.5H-1.5V-.5Z',
    "cube": 'M-.5-2.5L2.5-.5V.5L-.5 2.5L-2.5 1.5V-1.5ZM-.5-.5V2.5M-.5-.5L2.5-.5M-.5-.5L-2.5-1.5',
    "tray": 'M-.5-2.5V.5M-2.5-.5L-.5 1.5L1.5-.5M-2.5 2.5H1.5',
    "book": 'M-.5-1.5V2.5M-2.5-2.5Q-1.5-2.5-.5-1.5Q1.5-2.5 2.5-2.5V1.5Q1.5 1.5 .5 2.5Q-1.5 1.5-2.5 1.5Z',
    "cal": 'M-2.5-1.5H2.5V2.5H-2.5ZM-2.5 .5H2.5M-1.5-2.5V-.5M1.5-2.5V-.5',
    "user": 'M-1.5-1.5H.5V.5H-1.5ZM-2.5 2.5L-.5 .5L1.5 2.5',
    "db": 'M-2.5-1.5H2.5M-2.5-1.5V1.5H2.5V-1.5M-2.5 .5H2.5M-2.5-1.5Q0-3.5 2.5-1.5M-2.5 1.5Q0 3.5 2.5 1.5',
    "q": 'M-1.5-1.5L-.5-2.5H.5L1.5-1.5V-.5L-.5 .5V1.5M-.5 2.5V2.5',
    "globe": 'M-2.5-.5H2.5M-.5-2.5V2.5M-2.5-.5V.5L-1.5 1.5H1.5L2.5 .5V-.5L1.5-1.5H-1.5Z',
    "mail": 'M-2.5-1.5H2.5V2.5H-2.5ZM-2.5-1.5L0 .5L2.5-1.5',
    "key": 'M-2.5 .5H-.5V2.5H-2.5ZM-.5 .5L2.5-2.5M1.5-1.5L2.5-.5',
    "chip": 'M-1.5-1.5H1.5V1.5H-1.5ZM-.5-2.5V-1.5M.5-2.5V-1.5M-.5 1.5V2.5M.5 1.5V2.5M-2.5-.5H-1.5M-2.5 .5H-1.5M1.5-.5H2.5M1.5 .5H2.5',
    "pen": 'M-2.5 2.5V1.5L.5-1.5L1.5-.5L-1.5 2.5ZM1.5-2.5L2.5-1.5',
    "star": 'M-.5-2.5L.5-.5L2.5-.5L1.5 .5L1.5 2.5L-.5 1.5L-2.5 2.5L-1.5 .5L-2.5-.5L-.5-.5Z',
    "house": 'M-2.5 .5L-.5-2.5L2.5 .5M-1.5-.5V2.5H1.5V-.5',
    "down": 'M-.5-2.5V1.5M-2.5-.5L-.5 1.5L1.5-.5M-2.5 2.5H1.5',
    "monitor": 'M-2.5-2.5H2.5V.5H-2.5ZM-.5 .5V2.5M-1.5 2.5H.5',
    "film": 'M-2.5-2.5H2.5V2.5H-2.5ZM-2.5-.5H2.5M-2.5 1.5H2.5M-.5-2.5V-.5M.5 1.5V2.5',
    "wave": 'M-2.5-.5V.5M-1.5-1.5V1.5M-.5-2.5V2.5M.5-1.5V1.5M1.5-2.5V2.5M2.5-.5V.5',
    "cloud": 'M-1.5 2.5H1.5L2.5 1.5V.5L1.5-.5L.5-1.5H-.5L-1.5-.5L-2.5 .5V1.5Z',
    "wifi": 'M-2.5-.5L-.5-2.5H.5L2.5-.5M-1.5 .5L-.5-.5H.5L1.5 .5M-.5 2.5V2.5',
    "usb": 'M-.5-2.5V2.5M-.5-1.5L-1.5-.5V.5M-.5 .5L1.5-.5V-1.5M-1.5 2.5H.5',
    "camera": 'M-2.5-1.5H2.5V2.5H-2.5ZM-1.5-1.5L-.5-2.5H.5L1.5-1.5M-.5 .5V.5',
    "phone": 'M-1.5-2.5H1.5V2.5H-1.5ZM-.5 1.5H.5',
    "gamepad": 'M-2.5-1.5H2.5V1.5H-2.5ZM-1.5 .5H.5M-.5-.5V1.5M1.5 .5V.5',
    "palette": 'M-.5-2.5H.5L2.5-.5V.5L1.5 .5L.5 1.5V2.5H-.5L-2.5 .5V-.5Z',
    "chat": 'M-2.5-2.5H2.5V.5H-.5L-2.5 2.5V.5Z',
    "doc": 'M-1.5-2.5H1.5V2.5H-1.5ZM-.5-.5H.5M-.5 .5H.5',
    "mag": 'M-2.5-2.5H.5V.5H-2.5ZM.5 .5L2.5 2.5',
    "cog": 'M-.5-.5H.5V.5H-.5ZM-.5-2.5H.5M-.5 2.5H.5M-2.5-.5V.5M2.5-.5V.5M-1.5-1.5V-1.5M1.5-1.5V-1.5M-1.5 1.5V1.5M1.5 1.5V1.5',
    "calc": 'M-2.5-2.5H2.5V2.5H-2.5ZM-1.5-1.5H1.5M-1.5 .5V.5M-.5 .5V.5M.5 .5V.5M1.5 .5V.5M-1.5 1.5V1.5M-.5 1.5V1.5',
    "mic": 'M-.5-2.5H.5V.5H-.5ZM-1.5 0V.5L-.5 1.5H.5L1.5 .5V0M-.5 2.5H.5',
    "tag": 'M-2.5-.5L-.5-2.5H2.5V.5L.5 2.5Z',
    "heart": 'M-.5 2.5L-2.5 .5V-1.5L-1.5-2.5H-.5L.5-1.5L1.5-2.5H2.5V.5L.5 2.5Z',
    "fold": 'M-2.5-1.5V2.5H2.5V-.5H.5L-.5-1.5Z',
    "shot": 'M-2.5-.5V-2.5H-.5M.5-2.5H2.5V-.5M2.5 .5V2.5H.5M-.5 2.5H-2.5V.5M-.5-.5H.5V.5H-.5Z',
    "gauge": 'M-2.5 1.5V.5L-1.5-1.5L.5-2.5L2.5-.5V1.5M.5 1.5L1.5-.5',
    "lock": 'M-2.5-.5H2.5V2.5H-2.5ZM-1.5-.5V-1.5L-.5-2.5H.5L1.5-1.5V-.5',
    "arrow": 'M-2.5 2.5L1.5-1.5M-.5-2.5H2.5V.5',
    "trash": 'M-2.5-1.5H2.5M-.5-2.5H.5M-1.5-1.5V2.5H1.5V-1.5',
    "sun": 'M-.5-.5H.5V.5H-.5ZM-.5-2.5H.5M-.5 2.5H.5M-2.5-.5V.5M2.5-.5V.5',
    "plus": 'M-.5-2.5V2.5M-2.5-.5H2.5',
    "pkg": 'M-2.5-1.5H2.5V2.5H-2.5ZM-2.5 .5H2.5M-.5-2.5H.5',
}

def glyph(name, cx, cy, s=1.0, ink=INK, sw=1.0):
    d = G[name]
    f = "none"
    return (f'<path transform="translate({cx:g} {cy:g}) scale({s:g})" d="{d}" fill="{f}" stroke="{ink}" '
            f'stroke-width="{sw:g}" stroke-linecap="round" stroke-linejoin="round"/>\n')

OPTICAL = {"play"}  # leans on purpose: its mass sits left of its box, the box is placed right of centre

def ink_centre(d):
    """the centre of a glyph's drawn extent (end points and the peak of each quadratic), in glyph units"""
    tok = re.compile(r"([MLHVZQ])|(-?\d*\.?\d+)")
    xs, ys, x, y, cmd, nums, segs = [], [], 0.0, 0.0, None, [], []
    for m in tok.finditer(d):
        if m.group(1):
            if cmd:
                segs.append((cmd, nums))
            cmd, nums = m.group(1), []
        else:
            nums.append(float(m.group(2)))
    segs.append((cmd, nums))
    for c, n in segs:
        step = {"M": 2, "L": 2, "H": 1, "V": 1, "Q": 4, "Z": 0}[c]
        for i in range(0, len(n), step or 1):
            a = n[i:i + step]
            if c in "ML":
                x, y = a
            elif c == "H":
                x = a[0]
            elif c == "V":
                y = a[0]
            elif c == "Q":
                (qx, qy), (ex, ey) = (a[0], a[1]), (a[2], a[3])
                xs.append((x + 2 * qx + ex) / 4)
                ys.append((y + 2 * qy + ey) / 4)
                x, y = ex, ey
            if c != "Z":
                xs.append(x)
                ys.append(y)
    return (min(xs) + max(xs)) / 2, (min(ys) + max(ys)) / 2

def glyph_centred(name, cx, cy, s, **kw):
    """a glyph with the centre of its ink on (cx, cy): at 2 px per unit a half unit is a whole pixel, so the hinted lines stay on pixels"""
    if name in OPTICAL or name not in G:
        return glyph(name, cx, cy, s, **kw)
    ox, oy = ink_centre(G[name])
    return glyph(name, cx - round(ox * 2) / 2 * s, cy - round(oy * 2) / 2 * s, s, **kw)

# ---------------------------------------------------------------- shapes (z = 16 or 24: the drawing's own pixel grid)
def doc(z, body, defs="", px=None):
    px = px or (64 if z == 16 else z)
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {z} {z}" width="{px}" height="{px}">\n'
            + (f'<defs>{defs}</defs>\n' if defs else "") + body + '</svg>\n')

def lgrad(c, gid="g", top=0.20, bot=0.10):
    return (f'<linearGradient id="{gid}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{hexc(mix(c, WHITE, top))}"/>'
            f'<stop offset=".5" stop-color="{hexc(c)}"/><stop offset="1" stop-color="{hexc(mix(c, BLACK, bot))}"/></linearGradient>')

PAGE = {
    16: dict(d="M3 3Q3 1 5 1H9L13 5V13Q13 15 11 15H5Q3 15 3 13Z", fold="M9 1V3Q9 5 11 5H13Z", g=(8, 10), s=1.0),
    24: dict(d="M4 4Q4 2 6 2H14L20 8V20Q20 22 18 22H6Q4 22 4 20Z", fold="M14 2V6Q14 8 16 8H20Z", g=(12, 15), s=2.0),
}

def page(h, g=None, sat=0.58, z=16, lab=None, ink=INK):
    c = tone(h, sat)
    P = PAGE[z]
    fold = mix(c, WHITE, 0.38)
    out = (f'<path d="{P["d"]}" fill="url(#g)"/>\n'
           f'<path d="{P["d"]}" fill="none" stroke="{hexc(rim_of(c))}" stroke-width="2" clip-path="url(#c)"/>\n'
           f'<path d="{P["fold"]}" fill="{hexc(fold)}"/>\n')
    cx, cy = P["g"]
    if lab:
        n = len(lab)
        cell = 1.0 if (z == 16 or n > 1) else 2.0
        out += label(lab, cx + (0.5 if n == 2 and z == 16 else 0), cy, cell, ink)
    elif g:
        out += glyph(g, cx, cy, P["s"], ink)
    defs = lgrad(c) + f'<clipPath id="c"><path d="{P["d"]}"/></clipPath>'
    return out, defs

def folder(accent, g=None, open_=False, z=16):
    h = hue_of(accent)
    front = accent if contrast_white(accent) >= INK_MIN else tone(h, 0.62)
    front = parse_hex(hexc(front))   # whole 8 bit values: the shell's recolor step (iconsets.rs) derives the same colours
    back = mix(front, BLACK, 0.30)
    k = 1 if z == 16 else 1.5
    if z == 16:
        bk = "M2 4Q2 2 4 2H6.5L8 3.5H12Q14 3.5 14 5.5V12Q14 14 12 14H4Q2 14 2 12Z"
        fr = "M2 7Q2 5 4 5H12Q14 5 14 7V12Q14 14 12 14H4Q2 14 2 12Z"
        fo = "M1.5 14L3 8Q3.3 7 4.3 7H14.5Q15.5 7 15.3 8L14 12.5Q13.6 14 12 14H3Q1.5 14 1.5 14Z"
        hl, gc = "M4 5.5H12", (8, 10)
    else:
        bk = "M3 6Q3 3 6 3H10L12 5.5H18Q21 5.5 21 8.5V18Q21 21 18 21H6Q3 21 3 18Z"
        fr = "M3 10Q3 7 6 7H18Q21 7 21 10V18Q21 21 18 21H6Q3 21 3 18Z"
        fo = "M2 21L4.5 11Q5 10 6 10H21.5Q23 10 22.7 11.5L21 19Q20.5 21 18.5 21H4Q2 21 2 21Z"
        hl, gc = "M6 7.5H18", (12, 15)
    body = fo if open_ else fr
    c2 = front
    defs = lgrad(c2, "f", 0.24, 0.12) + f'<clipPath id="c"><path d="{body}"/></clipPath>'
    out = (f'<path d="{bk}" fill="{hexc(back)}"/>\n'
           f'<path d="{body}" fill="url(#f)"/>\n'
           f'<path d="{body}" fill="none" stroke="{hexc(rim_of(front))}" stroke-width="2" clip-path="url(#c)" opacity=".55"/>\n')
    if not open_:
        out += f'<path d="{hl}" stroke="{hexc(mix(front, WHITE, .4))}" stroke-width="1" stroke-linecap="round" opacity=".8"/>\n'
    if g:
        out += glyph(g, gc[0] + (0.5 if open_ else 0), gc[1] - (0 if z == 16 else 0), 1.0 if z == 16 else 2.0, sw=1.0)
    return out, defs

TILE = {16: dict(r='<rect x="1" y="1" width="14" height="14" rx="4"', g=(8, 8), s=1.0), 24: dict(r='<rect x="1" y="1" width="22" height="22" rx="6"', g=(12, 12), s=2.0)}

def tile(h, g, s=1.3, sat=0.58, z=16, scalable=False):
    c = tone(h, sat)
    T = TILE[z]
    defs = lgrad(c, "g", 0.22, 0.12) + f'<clipPath id="c">{T["r"]}/></clipPath>'
    out = (f'{T["r"]} fill="url(#g)"/>\n'
           f'{T["r"]} fill="none" stroke="{hexc(rim_of(c))}" stroke-width="2" clip-path="url(#c)" opacity=".7"/>\n')
    gs = (s if scalable else T["s"])
    # the 24 px tile draws at 2 px per unit: a glyph whose box is off by a half unit sat a whole pixel off; centre its ink (16 px keeps its lattice)
    put = glyph_centred if (z == 24 and not scalable) else glyph
    out += put(g, T["g"][0], T["g"][1], gs, sw=(1.15 if scalable else 1.0))
    return out, defs

# ---------------------------------------------------------------- the lists
# hue per category
H = dict(text=215, doc=214, sheet=142, slides=24, pdf=2, image=292, audio=330, video=262, archive=38, code=174, config=196,
         script=150, exec=225, font=348, disk=205, pkg=28, book=14, cal=8, contact=190, d3=280, db=228, unk=220, tor=120, web=204,
         key=48, mail=210)

# mime icon name -> (hue, glyph, sat)
MIME = {}
def mime(names, h, g, sat=0.58):
    for n in names.split():
        MIME[n] = (H[h] if isinstance(h, str) else h, g, sat)

mime("text-x-generic text-plain text-x-log text-x-readme text-markdown text-x-markdown text-x-changelog text-x-authors text-x-copying text-x-install text-x-tex text-x-makefile", "text", "lines", 0.18)
mime("x-office-document application-vnd.oasis.opendocument.text application-msword application-vnd.openxmlformats-officedocument.wordprocessingml.document application-rtf application-vnd.oasis.opendocument.text-template", "doc", "lines")
mime("x-office-spreadsheet application-vnd.oasis.opendocument.spreadsheet application-vnd.ms-excel application-vnd.openxmlformats-officedocument.spreadsheetml.sheet text-csv text-tab-separated-values", "sheet", "grid")
mime("x-office-presentation application-vnd.oasis.opendocument.presentation application-vnd.ms-powerpoint application-vnd.openxmlformats-officedocument.presentationml.presentation", "slides", "slides")
mime("application-pdf application-postscript application-x-bzpdf application-x-gzpdf image-vnd.djvu application-illustrator", "pdf", "pdf", 0.62)
mime("image-x-generic image-png image-jpeg image-gif image-webp image-bmp image-tiff image-avif image-heif image-heic image-x-icon image-x-xcf image-x-portable-pixmap image-x-psd image-vnd.adobe.photoshop image-x-raw image-x-dcraw", "image", "image")
mime("image-svg+xml image-svg+xml-compressed image-x-eps application-x-krita application-vnd.oasis.opendocument.graphics x-office-drawing", 300, "pen")
mime("audio-x-generic audio-mpeg audio-ogg audio-flac audio-x-wav audio-x-vorbis+ogg audio-x-opus+ogg audio-aac audio-mp4 audio-x-ms-wma audio-x-matroska audio-midi audio-x-mp3 audio-x-flac application-ogg audio-x-m4a audio-x-aiff audio-webm audio-vnd.wave audio-x-mpegurl audio-x-scpls", "audio", "note")
mime("video-x-generic video-mp4 video-x-matroska video-webm video-quicktime video-x-msvideo video-mpeg video-ogg video-x-flv video-x-ms-wmv video-vnd.mpegurl video-3gpp application-x-matroska", "video", "play")
mime("package-x-generic application-zip application-x-tar application-x-compressed-tar application-x-7z-compressed application-x-rar application-x-xz-compressed-tar application-x-bzip-compressed-tar application-x-zstd-compressed-tar application-gzip application-x-bzip2 application-x-xz application-zstd application-x-archive application-x-cpio application-x-lzma application-vnd.rar application-x-lha application-x-zip application-x-zip-compressed application-x-gtar application-x-compress application-x-cd-image-archive application-x-stuffit application-x-compressed-xz", "archive", "zip")
mime("application-x-rpm application-x-deb application-vnd.debian.binary-package application-vnd.flatpak application-vnd.flatpak.ref application-vnd.snap application-x-appimage application-vnd.appimage application-x-java-archive application-java-archive application-x-msi application-x-ms-dos-executable-installer application-x-apk application-vnd.android.package-archive application-x-source-rpm application-x-archlinux-package application-x-xz-pkg", "pkg", "pkg")
mime("text-x-script text-x-python text-x-python3 application-x-python-bytecode text-x-java text-x-csrc text-x-chdr text-x-c++src text-x-c++hdr text-x-c++ text-x-csharp text-x-go text-x-rust text-rust text-x-javascript application-javascript application-x-javascript text-javascript text-x-typescript application-typescript text-x-php application-x-php text-x-ruby application-x-ruby text-x-lua text-x-perl application-x-perl text-x-haskell text-x-kotlin text-x-swift text-x-scala text-x-sql text-x-diff text-x-patch text-x-dart text-x-zig text-x-nim text-x-vala text-x-objcsrc text-x-ocaml text-x-r text-css text-x-scss text-x-sass text-x-less text-html application-xhtml+xml text-xml application-xml application-x-sh application-x-php text-x-cmake text-x-meson text-x-java-source text-x-elixir text-x-erlang text-x-clojure", "code", "code")
mime("text-html application-xhtml+xml", "web", "globe")
mime("text-x-shellscript application-x-shellscript text-x-sh application-x-shell application-x-csh text-x-batch application-x-bat application-x-powershell text-x-fish", "script", "term")
mime("application-json application-x-yaml text-yaml text-x-yaml application-toml text-x-toml application-x-desktop text-x-ini text-x-properties text-x-conf application-x-conf application-x-config text-x-systemd-unit application-x-wine-extension-ini application-x-theme application-x-kdelnk application-vnd.kde.kcfg", "config", "braces")
mime("application-x-executable application-x-sharedlib application-x-pie-executable application-x-object application-x-core application-vnd.microsoft.portable-executable application-x-ms-dos-executable application-x-ms-shortcut application-x-elf application-x-mach-binary application-x-wasm application-wasm application-x-shared-library-la application-x-sharedlib", "exec", "bolt")
mime("font-x-generic application-x-font-ttf application-x-font-otf application-x-font-woff font-ttf font-otf font-woff font-woff2 application-font-woff application-x-font-type1 application-x-font-pcf application-x-font-bdf application-vnd.ms-fontobject application-x-font-ttc font-sfnt font-collection", "font", "font")
mime("application-x-cd-image application-x-iso9660-image application-x-raw-disk-image application-x-raw-disk-image-xz-compressed application-x-qcow2-image application-vnd.efi.iso application-x-virtualbox-vdi application-x-vmdk application-x-virtualbox-vhd application-x-ms-vhd application-x-apple-diskimage application-x-floppy-image application-x-img application-x-extension-img application-x-wii-rom application-x-cue application-x-toc application-x-nrg", "disk", "disc")
mime("application-x-bittorrent application-x-torrent", "tor", "tray")
mime("application-epub+zip application-x-mobipocket-ebook application-vnd.amazon.ebook application-x-fictionbook+xml application-x-cbz application-x-cbr application-vnd.comicbook+zip application-vnd.comicbook-rar application-x-azw3 application-x-ibooks+zip application-x-kindle-ebook text-x-ebook", "book", "book")
mime("text-calendar application-ics text-x-vcalendar application-vnd.ms-outlook-calendar", "cal", "cal")
mime("text-vcard text-x-vcard x-office-address-book application-vnd.oasis.opendocument.vcard text-directory application-pgp-keys", "contact", "user")
mime("application-x-pgp-keys application-pgp-signature application-pkcs7-signature application-pkcs12 application-x-x509-ca-cert application-x-pem-file application-pkix-cert application-x-cert application-pgp-encrypted application-x-pkcs12 application-x-ssh-key application-x-gnupg-keyring application-x-x509-user-cert application-vnd.shana.informed.formdata", "key", "key")
mime("model-gltf-binary model-gltf+json model-stl model-obj model-x-blender application-x-blender model-vnd.collada+xml application-x-3ds model-3mf application-sla application-x-freecad application-x-fbx model-x-fbx application-x-openscad application-x-gcode model-iges model-step application-x-stl application-vnd.ms-3mfdocument", "d3", "cube")
mime("application-x-sqlite3 application-vnd.sqlite3 application-x-sqlite2 application-vnd.oasis.opendocument.database application-x-kexiproject-sqlite3 application-x-mdb application-x-dbf application-x-hdf application-x-parquet application-x-feather application-x-leveldb application-x-lmdb application-vnd.oasis.opendocument.base text-x-sql", "db", "db")
mime("application-x-mailbox message-rfc822 application-vnd.ms-outlook message-news application-x-mbox application-x-eml application-x-emlx application-mbox text-x-mail", "mail", "mail")
mime("application-octet-stream application-x-zerosize unknown application-x-generic application-x-trash application-x-backup text-x-backup application-x-temporary application-x-partial-download application-x-cache application-vnd.fdsn.seed application-x-java application-x-bytecode", "unk", "q", 0.12)
mime("text-vtt application-x-subrip text-x-srt application-x-subtitle application-x-sami text-x-ssa application-x-ass text-x-lyrics application-x-lrc application-x-ms-sub", "text", "lines", 0.2)
mime("application-x-gnumeric application-x-kspread application-x-quattropro application-x-lotus", "sheet", "grid")
mime("application-vnd.oasis.opendocument.chart application-vnd.oasis.opendocument.formula application-x-mathematica", "doc", "sliders")
mime("application-x-shared-lib application-x-pak application-x-dosexec application-x-wine application-vnd.microsoft.portable-executable-lib", "exec", "chip")


# a short label in the letter grid instead of a glyph: language / format -> (label, hue)
LANG = {}
def lang(names, lab, h, sat=0.58):
    for n in names.split():
        LANG[n] = (lab, h, sat)

lang("text-x-python text-x-python3 application-x-python-bytecode", "PY", 208)
lang("text-x-rust text-rust", "RS", 20)
lang("text-x-javascript application-javascript application-x-javascript text-javascript", "JS", 46, 0.7)
lang("text-x-typescript application-typescript", "TS", 218)
lang("text-x-csrc", "C", 234)
lang("text-x-chdr", "H", 234)
lang("text-x-c++src text-x-c++", "C+", 262)
lang("text-x-c++hdr", "H+", 262)
lang("text-x-csharp", "C#", 284)
lang("text-x-go", "GO", 190)
lang("text-x-java text-x-java-source", "JV", 8)
lang("text-x-php application-x-php", "PH", 248)
lang("text-x-ruby application-x-ruby", "RB", 350)
lang("text-x-lua", "LU", 228)
lang("text-x-perl application-x-perl", "PL", 200)
lang("text-x-haskell", "HS", 284)
lang("text-x-kotlin", "KT", 300)
lang("text-x-swift", "SW", 24)
lang("text-x-scala", "SC", 356)
lang("text-x-dart", "DA", 196)
lang("text-x-zig", "ZG", 36)
lang("text-x-nim", "NM", 52, 0.7)
lang("text-x-vala", "VA", 270)
lang("text-x-objcsrc", "OC", 214)
lang("text-x-ocaml", "ML", 30)
lang("text-x-elixir", "EX", 276)
lang("text-x-erlang", "ER", 2)
lang("text-x-clojure", "CJ", 150)
lang("text-x-r", "R", 212)
lang("text-css", "CS", 218)
lang("text-x-scss", "SS", 330)
lang("text-x-sass", "SA", 322)
lang("text-x-less", "LS", 232)
lang("text-x-diff text-x-patch", "+-", 160)
lang("text-x-cmake", "CM", 134)
lang("text-x-meson", "MS", 168)
lang("text-x-makefile", "MK", 40, 0.5)
lang("text-markdown text-x-markdown", "MD", 214, 0.2)
lang("text-x-tex", "TX", 150, 0.4)
lang("text-x-sql", "SQ", 196)
lang("application-x-yaml text-yaml text-x-yaml", "YM", 330, 0.5)
lang("application-toml text-x-toml", "TM", 20, 0.5)
lang("text-x-ini text-x-properties", "IN", 196, 0.4)
lang("text-x-changelog text-x-readme text-x-authors text-x-copying text-x-install text-x-log", "TX", 214, 0.18)
lang("application-x-7z-compressed", "7Z", 38)
lang("application-gzip application-x-compressed-tar", "GZ", 38)
lang("application-x-xz application-x-compressed-xz application-x-xz-compressed-tar", "XZ", 38)
lang("application-x-bzip2 application-x-bzip-compressed-tar", "BZ", 38)
lang("application-zstd application-x-zstd-compressed-tar", "ZS", 38)
lang("application-vnd.rar application-x-rar", "RR", 38)
lang("application-x-tar application-x-gtar", "TR", 38)
LANG = {k: v for k, v in LANG.items() if k in MIME}
LANG["application-x-iso9660-image"] = ("IS", 205, 0.5)
LANG["application-x-cd-image"] = ("IS", 205, 0.5)
LANG.update({"application-x-wii-rom": ("RM", 205, 0.5)})

# places: name -> (glyph, hue or None=accent)
PLACES = {
    "folder": None, "inode-directory": None, "folder-visiting": None, "folder-drag-accept": None, "folder-new": "plus",
    "folder-open": "OPEN", "folder-documents": "lines", "folder-download": "down", "folder-music": "note", "folder-pictures": "image",
    "folder-videos": "film", "folder-publicshare": "wifi", "folder-templates": "doc", "folder-recent": "cog", "folder-favorites": "star",
    "folder-remote": "cloud", "folder-cloud": "cloud", "folder-network": "globe", "folder-saved-search": "mag", "folder-projects": "code",
    "folder-code": "code", "folder-games": "gamepad", "folder-locked": "lock", "folder-encrypted": "key", "folder-symbolic-link": "arrow", "folder-git": "fold",
    "user-home": "house", "user-desktop": "monitor", "user-bookmarks": "star", "folder-bookmarks": "star", "folder-link": "arrow",
    "network-workgroup": "globe", "network-server": "chip", "network-server-symbolic": "chip", "folder-cloud-sync": "cloud", "folder-camera": "camera", "folder-phone": "phone",
}


# ---------------------------------------------------------------- trash, drives, emblems (one drawing, 16 grid)
def solid(d, c, n, rim=True, top=0.2, bot=0.1):
    """a body with the soft top light and the dark inner rim; returns (svg, defs)"""
    defs = lgrad(c, f"g{n}", top, bot) + f'<clipPath id="c{n}"><path d="{d}"/></clipPath>'
    out = f'<path d="{d}" fill="url(#g{n})"/>\n'
    if rim:
        out += f'<path d="{d}" fill="none" stroke="{hexc(rim_of(c))}" stroke-width="2" clip-path="url(#c{n})"/>\n'
    return out, defs

def combine(*parts):
    return "".join(p[0] for p in parts), "".join(p[1] for p in parts)

def trash(accent, full):
    c = tone(hue_of(accent), 0.12)
    lid = mix(c, WHITE, 0.25)
    body = solid("M4 5H12V13Q12 15 10 15H6Q4 15 4 13Z", c, 1)
    lidp = solid("M2 3.5Q2 3 2.5 3H13.5Q14 3 14 3.5V5H2Z", lid, 2, top=0.1, bot=0.0)
    knob = solid("M6 1.5Q6 1 6.5 1H9.5Q10 1 10 1.5V3H6Z", lid, 3, rim=False)
    bars = ('<path d="M6.5 7V12M9.5 7V12" stroke="#ffffff" stroke-width="1" stroke-linecap="square" opacity=".95"/>\n')
    extra = ('<path d="M5 1.5L6.5 3M11 1.5L9.5 3" stroke="%s" stroke-width="1" stroke-linecap="round"/>\n' % hexc(mix(lid, WHITE, .3))) if full else ""
    b = combine(knob, body, lidp)
    return b[0] + bars + extra, b[1]

def drive(h, kind):
    c = tone(h, 0.12)
    dark = mix(c, BLACK, 0.30)
    if kind == "usb":
        a = solid("M4 5H12V13Q12 15 10 15H6Q4 15 4 13Z", c, 1)
        b = solid("M5.5 1H10.5V5H5.5Z", mix(c, BLACK, .35), 2, rim=False)
        return combine(a, b)[0] + '<path d="M7 9V11M9 9V11" stroke="#ffffff" stroke-width="1" stroke-linecap="square"/>\n', combine(a, b)[1]
    if kind == "optical":
        o = tone(h, .45)
        a = solid("M8 2A6 6 0 1 1 7.99 2Z", o, 1)
        return (a[0] + f'<circle cx="8" cy="8" r="2" fill="{hexc(dark)}"/><circle cx="8" cy="8" r=".5" fill="#ffffff" opacity=".8"/>\n'
                '<path d="M3.5 6.5A5 5 0 0 1 6.5 3.5" stroke="#ffffff" stroke-width="1" stroke-linecap="round" fill="none" opacity=".6"/>\n', a[1])
    if kind == "phone":
        a = solid("M5 3Q5 1 7 1H9Q11 1 11 3V13Q11 15 9 15H7Q5 15 5 13Z", c, 1)
        return a[0] + '<path d="M7 12.5H9" stroke="#ffffff" stroke-width="1" stroke-linecap="square"/>\n', a[1]
    if kind == "camera":
        a = solid("M2 7Q2 6 3 6H13Q14 6 14 7V12Q14 13 13 13H3Q2 13 2 12Z", c, 1)
        b = solid("M5 6L6 4H10L11 6Z", c, 2, rim=False)
        return combine(b, a)[0] + '<circle cx="8" cy="9.5" r="2" fill="none" stroke="#ffffff" stroke-width="1"/>\n', combine(b, a)[1]
    a = solid("M2 4Q2 3 3 3H13Q14 3 14 4V12Q14 13 13 13H3Q2 13 2 12Z", c, 1)
    return (a[0] + f'<path d="M3 9.5H13" stroke="{hexc(dark)}" stroke-width="1"/>\n'
            '<path d="M4 11.5H7" stroke="#ffffff" stroke-width="1" stroke-linecap="square"/>\n<circle cx="11.5" cy="11.5" r=".6" fill="#ffffff"/>\n', a[1])

DEVICES = {
    "drive-harddisk": "hdd", "drive-harddisk-root": "hdd", "drive-harddisk-system": "hdd", "drive-harddisk-solidstate": "hdd", "drive-multidisk": "hdd",
    "drive-removable-media": "usb", "drive-removable-media-usb": "usb", "media-removable": "usb", "media-flash": "usb", "media-flash-sd-mmc": "usb",
    "drive-optical": "optical", "media-optical": "optical", "media-optical-cd": "optical", "media-optical-dvd": "optical", "media-optical-blu-ray": "optical",
    "media-optical-audio": "optical", "media-optical-video": "optical", "media-optical-data": "optical",
    "phone": "phone", "multimedia-player": "phone", "camera-photo": "camera", "camera-video": "camera", "camera": "camera",
}

# apps: id -> (hue, glyph, scale)
APPS = {
    "neri-files": (212, "fold", 1.3), "neri-view": (292, "image", 1.35), "neri-play": (350, "play", 1.2), "neri-calc": (160, "calc", 1.2),
    "neri-shot": (265, "shot", 1.3), "neri-monitor": (150, "gauge", 1.35), "neri-settings": (222, "sliders", 1.3), "neri-shell": (222, "star", 1.2),
    "system-file-manager": (212, "fold", 1.3), "utilities-terminal": (225, "term", 1.3), "web-browser": (204, "globe", 1.3),
    "internet-web-browser": (204, "globe", 1.3), "accessories-text-editor": (38, "pen", 1.3), "text-editor": (38, "pen", 1.3),
    "multimedia-audio-player": (330, "note", 1.3), "multimedia-video-player": (350, "play", 1.2), "audio-player": (330, "note", 1.3),
    "video-player": (350, "play", 1.2), "preferences-system": (222, "sliders", 1.3), "preferences-desktop": (222, "sliders", 1.3),
    "preferences-desktop-theme": (292, "palette", 1.3), "preferences-system-network": (204, "wifi", 1.3),
    "applications-games": (270, "gamepad", 1.3), "applications-office": (214, "doc", 1.3), "applications-internet": (204, "globe", 1.3),
    "applications-development": (174, "code", 1.3), "applications-graphics": (292, "palette", 1.3), "applications-system": (222, "cog", 1.3),
    "applications-multimedia": (330, "play", 1.2), "applications-utilities": (38, "cog", 1.3), "applications-science": (160, "gauge", 1.3),
    "applications-education": (14, "book", 1.3), "applications-accessories": (38, "pen", 1.3), "applications-other": (220, "cube", 1.3),
    "applications-communication": (190, "chat", 1.3), "applications-engineering": (174, "chip", 1.3),
    "utilities-system-monitor": (150, "gauge", 1.35), "utilities-calculator": (160, "calc", 1.2), "accessories-calculator": (160, "calc", 1.2),
    "accessories-screenshot-tool": (265, "shot", 1.3), "accessories-dictionary": (14, "book", 1.3), "accessories-character-map": (348, "font", 1.3),
    "accessories-archiver": (38, "zip", 1.3), "mail-client": (210, "mail", 1.3), "internet-mail": (210, "mail", 1.3), "internet-chat": (190, "chat", 1.3),
    "office-calendar": (8, "cal", 1.3), "x-office-calendar": (8, "cal", 1.3), "office-address-book": (190, "user", 1.3), "system-software-install": (28, "pkg", 1.3),
    "system-software-update": (28, "tray", 1.3), "system-users": (190, "user", 1.3), "system-run": (225, "term", 1.3), "system-search": (204, "mag", 1.3),
    "image-viewer": (292, "image", 1.35), "document-viewer": (214, "lines", 1.3), "camera-web": (190, "camera", 1.3), "audio-input-microphone": (350, "mic", 1.3),
    "preferences-desktop-keyboard": (220, "sliders", 1.3), "preferences-desktop-display": (204, "monitor", 1.3), "preferences-desktop-sound": (330, "note", 1.3),
    "preferences-desktop-wallpaper": (292, "image", 1.35), "preferences-desktop-locale": (174, "globe", 1.3), "preferences-system-power": (150, "bolt", 1.3),
    "help-about": (222, "q", 1.2), "help-browser": (222, "q", 1.2), "system-help": (222, "q", 1.2), "dialog-information": (204, "q", 1.2),
    "weather-clear": (38, "sun", 1.3), "weather-few-clouds": (204, "cloud", 1.3), "emblem-favorite": (350, "heart", 1.3),
}
# a few well known app ids Neri has no own picture for are NOT drawn on purpose: they keep the icon of the program itself


# a few well known app ids Neri has no own picture for are NOT drawn on purpose: they keep the icon of the program itself

# ---------------------------------------------------------------- the theme
# directory, size, type, contexts drawn there
DIRS = [
    ("scalable", 64, "Scalable", ["places", "mimetypes", "devices", "apps", "emblems"]),
    ("24x24", 24, "Fixed", ["places", "mimetypes", "apps"]),
    ("16x16", 16, "Fixed", ["apps"]),
]
# MimeTypes and Emblems carry no Context key on purpose: the freedesktop lookup does not use it, and the Files program (built against an
# older neri-px) skips directories whose context it does not list
CONTEXT = {"places": "Places", "devices": "Devices", "apps": "Applications"}

def emblem(kind):
    if kind == "link":
        return ('<circle cx="11.5" cy="11.5" r="4" fill="#1b1e29"/>\n<path d="M9.5 13.5L13.5 9.5M11 9.5H13.5V12" fill="none" stroke="#ffffff" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/>\n')
    if kind == "lock":
        return ('<circle cx="11.5" cy="11.5" r="4" fill="#1b1e29"/>\n' + glyph("lock", 11.5, 11.5, .55, sw=1.8))
    return ('<circle cx="11.5" cy="11.5" r="4" fill="#1b1e29"/>\n<path d="M9.5 11.5L11 13L13.5 10" fill="none" stroke="#ffffff" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/>\n')

def draw_mime(name, z):
    h, g, sat = MIME[name]
    if name in LANG:
        lab, h, sat = LANG[name]
        return page(h, None, sat, z, lab)
    return page(h, g, sat, z)

def draw_place(name, accent, z):
    g = PLACES[name]
    if g == "OPEN":
        return folder(accent, None, True, z)
    return folder(accent, g, False, z) if g else folder(accent, None, False, z)

def build(accent):
    files = {}
    def put(d, ctx, name, art, z=16):
        body, defs = art if isinstance(art, tuple) else (art, "")
        files[f"{d}/{ctx}/{name}.svg"] = doc(z, body, defs, 64 if d == "scalable" else z)
    for d, size, _, ctxs in DIRS:
        z = 24 if d == "24x24" else 16
        for ctx in ctxs:
            if ctx == "mimetypes":
                for n in MIME:
                    put(d, ctx, n, draw_mime(n, z), z)
            elif ctx == "places":
                for n in PLACES:
                    put(d, ctx, n, draw_place(n, accent, z), z)
                if d == "scalable":
                    for n, full in (("user-trash", False), ("user-trash-full", True), ("trash-empty", False), ("trash-full", True)):
                        put(d, ctx, n, trash(accent, full))
            elif ctx == "devices":
                for n, kind in DEVICES.items():
                    put(d, ctx, n, drive(205 if kind != "optical" else 262, kind))
            elif ctx == "apps":
                for n, (h, g, s) in APPS.items():
                    put(d, ctx, n, tile(h, g, s, 0.58, z, scalable=(d == "scalable")), z)
            elif ctx == "emblems":
                for n, k in (("emblem-symbolic-link", "link"), ("emblem-readonly", "lock"), ("emblem-locked", "lock"), ("emblem-default", "ok")):
                    put(d, ctx, n, emblem(k))
    return files

def index():
    dirs = [f"{d}/{c}" for d, _, _, cs in DIRS for c in cs]
    out = ["[Icon Theme]", "Name=Neri", "Comment=Neri icons: rounded two-tone tiles with a line glyph (own drawing)", "Inherits=Adwaita,hicolor",
           f"Directories={','.join(dirs)}", "Example=folder", ""]
    for d, size, typ, cs in DIRS:
        for c in cs:
            out.append(f"[{d}/{c}]")
            out.append(f"Size={size}")
            if typ == "Scalable":
                out += ["MinSize=8", "MaxSize=512"]
            out.append(f"Type={typ}")
            if c in CONTEXT:
                out.append(f"Context={CONTEXT[c]}")
            out.append("")
    return "\n".join(out)

def write(outdir, accent):
    import shutil
    if os.path.isdir(outdir):
        shutil.rmtree(outdir)
    files = build(accent)
    files["index.theme"] = index()
    files[".accent"] = hexc(accent) + "\n"
    for p, t in sorted(files.items()):
        f = os.path.join(outdir, p)
        os.makedirs(os.path.dirname(f), exist_ok=True)
        open(f, "w").write(t)
    return len(files)

DEFAULT_ACCENT = "#6184ce"

if __name__ == "__main__":
    a = sys.argv[1:]
    if not a:
        sys.exit(__doc__)
    acc = DEFAULT_ACCENT
    if "--accent" in a:
        i = a.index("--accent"); acc = a[i + 1]; del a[i:i + 2]
    n = write(a[0], parse_hex(acc))
    print(f"{n} files in {a[0]}")
