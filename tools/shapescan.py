#!/usr/bin/env python3
"""Aliased-edge scan: renders every shot target (default look, `neri-shell shot --defaults`) and looks for stair steps: runs of 5 or more
diagonal 1 px steps where every step is a hard (no intermediate coverage) contrast edge, the signature of a rounded corner or circle drawn
row by row. A properly antialiased arc has grey pixels on its steps. Prints target and coordinates; ratchet against tools/shapescan-baseline.
    tools/shapescan.py [--update] [--bin PATH] [--dir PNGDIR]"""
import argparse, os, subprocess, sys, tempfile
from PIL import Image
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BASE = os.path.join(ROOT, "tools", "shapescan-baseline")
RUN, HARD = 5, 70

def scan(path):
    im = Image.open(path).convert("RGB"); w, h = im.size; px = im.load()
    def d(a, b): return max(abs(a[i] - b[i]) for i in range(3))
    hit = []
    for sx, sy in ((1, 1), (-1, 1)):
        seen = set()
        for y in range(h - 1):
            for x in range(1, w - 1):
                if (x, y) in seen: continue
                n, cx, cy = 0, x, y
                while 0 <= cx + sx < w and cy + 1 < h:
                    a = px[cx, cy]
                    if d(a, px[cx + sx, cy]) < HARD or d(a, px[cx, cy + 1]) < HARD: break
                    if d(px[cx + sx, cy], px[cx + sx, cy + 1]) >= HARD and d(px[cx, cy + 1], px[cx + sx, cy + 1]) >= HARD: break
                    seen.add((cx, cy)); n += 1; cx += sx; cy += 1
                if n >= RUN: hit.append((x, y, n))
    return hit

def main():
    ap = argparse.ArgumentParser(); ap.add_argument("--update", action="store_true"); ap.add_argument("--bin", default=os.path.join(ROOT, "shell/target/release/neri-shell")); ap.add_argument("--dir")
    a = ap.parse_args()
    d = a.dir or tempfile.mkdtemp()
    if not a.dir:
        env = {"TZ": "UTC", "HOME": tempfile.mkdtemp(), "PATH": "/usr/bin:/bin", "LANG": "C.UTF-8", "NERI_FONTS": os.path.join(ROOT, "fonts"), "NERI_FROZEN_NOW": "1795000000", "NERI_NO_KBD": "1"}
        subprocess.run([a.bin, "shot", "--defaults", "-o", d], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    total, rows = 0, []
    for f in sorted(os.listdir(d)):
        if f.endswith(".png"):
            h = scan(os.path.join(d, f))
            if h: total += len(h); rows.append((f, h[:3], len(h)))
    crops = os.environ.get("SHAPESCAN_CROPS", os.path.join(tempfile.gettempdir(), "shapescan-crops"))
    os.makedirs(crops, exist_ok=True)
    for f, h, n in rows:
        x, y, _ = h[0]
        im = Image.open(os.path.join(d, f)).convert("RGB").crop((max(x - 16, 0), max(y - 16, 0), x + 32, y + 32))
        out = os.path.join(crops, f"{f[:-4]}-{x}-{y}-4x.png")
        im.resize((im.width * 4, im.height * 4), Image.NEAREST).save(out)
        print(f"{f}: {n} stair runs, e.g. {h}; 4x crop {out}")
    print(f"shapescan: {total} stair runs in {len(rows)} pictures")
    if a.update: open(BASE, "w").write(str(total) + "\n"); return 0
    want = int(open(BASE).read()) if os.path.exists(BASE) else 0
    return 1 if total > want else 0
sys.exit(main())
