#!/usr/bin/env python3
"""Round-shape scan: renders every shot target without text (`neri-shell shot --no-text`, so letters cannot be mistaken for shapes) in
several variants and looks for
  stair   runs of 5 or more diagonal 1 px steps where every step is a hard (no intermediate coverage) contrast edge: the signature of a
          rounded corner or circle drawn row by row. A properly antialiased arc has grey pixels on its steps.
  mirror  a surface (alpha silhouette of a `--transparent` picture) whose four corners are not mirror images of each other.
Variants (docs/SHAPES.md): default (Orbit, dark), hybrid, pixel, plain looks, light mode, 2x scale. Every variant but `default` renders
a sample of the targets (SAMPLE below) so the gate stays about 30 s.
Findings that are right by design are listed in tools/shapescan-allow.txt (picture-glob, x0 y0 x1 y1, reason); the rest are counted against
tools/shapescan-baseline (a ratchet: it may only fall).
    tools/shapescan.py [--update] [--bin PATH] [--dir PNGDIR] [--variant NAME ...] [--list]"""
import argparse, fnmatch, multiprocessing, os, subprocess, sys, tempfile
import numpy as np
from PIL import Image
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BASE = os.path.join(ROOT, "tools", "shapescan-baseline")
ALLOW = os.path.join(ROOT, "tools", "shapescan-allow.txt")
RUN, HARD = 5, 70
# variant: (settings laid over the defaults (NERI_SHOT_SET), extra args, targets or None for all)
SAMPLE = ["bar", "bar:pill", "bar:hug", "bar:notch-open1", "bar:island-media", "bar:left-shapes", "dock:orbit", "launcher:orbit-list", "launcher:orbit-groups", "lock:all",
          "popup:control-orbit", "popup:media-orbit", "popup:sound-orbit", "popup:net-orbit", "popup:cal-orbit", "settings:look", "settings:system", "settings:widgets-cats",
          "settings:wall", "settings:keys", "settings:bt", "notif:orbit", "notif:actions", "menu:widget-orbit", "tip:battery-orbit", "osd", "popup:tray-orbit", "welcome:hello",
          "clip:preview", "icons:line", "icons:scales", "reply", "states:sheet", "gallery", "desk:orbit-titles", "desk:orbit-taskbar"]

ORBIT = {"look": "orbit", "preset": "plain", "reveal": "fade", "icon_pixel": False, "glass": 0.8, "icon_theme": "Neri"}
HYBRID = {"look": "hybrid", "preset": "neri", "icon_pixel": True, "icon_theme": ""}
PLAIN = {"look": "plain", "preset": "plain", "reveal": "fade", "icon_pixel": False, "glass": 1.0}
VARIANTS = {
    # the default look (Orbit since 2026-12-26), every picture; hybrid, the older look, every picture too
    "default": ({}, [], None),
    # Orbit light and 2x scale, plain and pixel and light-hybrid samples
    "hybrid": (HYBRID, [], None),
    "orbit-light": (ORBIT, ["--theme", "light"], SAMPLE),
    "orbit-2x": (ORBIT, ["--scale", "2"], SAMPLE),
    "plain": (PLAIN, [], SAMPLE),
    "pixel": ({"look": "pixel"}, [], SAMPLE),
    "light": ({}, ["--theme", "light"], SAMPLE),
    # the silhouettes (alpha): four mirror corners
    "alpha": ({}, ["--transparent"], None),
    "alpha-hybrid": (HYBRID, ["--transparent"], None),
}

def hard_runs(a, sx):
    """a: (h, w, 3) int16. Returns [(x, y, n)] of diagonal stair runs going down and sx (+1 right, -1 left)."""
    h, w, _ = a.shape
    def d(p, q): return np.abs(p - q).max(axis=2)
    # cell (y, x): its right/left neighbour R, its lower neighbour D and the diagonal G
    cur = a[:-1, 1:-1]
    R = a[:-1, 1 + sx: w - 1 + sx] if sx > 0 else a[:-1, 0: w - 2]
    D = a[1:, 1:-1]
    G = a[1:, 1 + sx: w - 1 + sx] if sx > 0 else a[1:, 0: w - 2]
    V = (d(cur, R) >= HARD) & (d(cur, D) >= HARD) & ~((d(R, G) >= HARD) & (d(D, G) >= HARD))
    # run length down the diagonal: L[y, x] = V[y, x] * (1 + L[y + 1, x + sx])
    L = np.zeros(V.shape, np.int16)
    for y in range(V.shape[0] - 1, -1, -1):
        nxt = np.zeros(V.shape[1], np.int16)
        if y + 1 < V.shape[0]:
            nxt = np.zeros(V.shape[1], np.int16)
            if sx > 0: nxt[:-1] = L[y + 1, 1:]
            else: nxt[1:] = L[y + 1, :-1]
        L[y] = np.where(V[y], 1 + nxt, 0)
    start = V.copy()
    if sx > 0: start[1:, 1:] &= ~V[:-1, :-1]
    else: start[1:, :-1] &= ~V[:-1, 1:]
    ys, xs = np.nonzero(start & (L >= RUN))
    return [(int(x) + 1, int(y), int(L[y, x])) for y, x in zip(ys, xs)]

def stairs(im):
    a = np.asarray(im.convert("RGB"), dtype=np.int16)
    return hard_runs(a, 1) + hard_runs(a, -1)

def stairs_discover(im, win=14, need=5, minc=40):
    """Stair-stepped edges. A hard step is a pixel pair whose difference is at least 75 % of the contrast around it (an antialiased edge has
    in-between pixels, so its steps are smaller). A staircase is a window with `need` or more short vertical risers and `need` or more short
    horizontal treads, each at most 3 px long; a straight edge makes one long riser or tread, a square corner one of each. Returns [(x, y, risers, treads)]."""
    from scipy import ndimage
    a = np.asarray(im.convert("RGB")).astype(np.float32)
    L = a[..., 0] * 0.3 + a[..., 1] * 0.59 + a[..., 2] * 0.11
    C = ndimage.maximum_filter(L, size=5) - ndimage.minimum_filter(L, size=5)
    hx = (np.abs(L[:, 1:] - L[:, :-1]) >= 0.75 * C[:, :-1]) & (C[:, :-1] >= minc)
    hy = (np.abs(L[1:, :] - L[:-1, :]) >= 0.75 * C[:-1, :]) & (C[:-1, :] >= minc)
    cells = {}
    for k, m in enumerate((hx, hy)):
        lab, n = ndimage.label(m)
        if n == 0: continue
        sizes = ndimage.sum(m, lab, range(1, n + 1))
        for (cy, cx), sz in zip(ndimage.center_of_mass(m, lab, range(1, n + 1)), sizes):
            if sz <= 3: cells.setdefault((int(cy) // win, int(cx) // win), [0, 0])[k] += 1
    return [(cx * win, cy * win, r, t) for (cy, cx), (r, t) in sorted(cells.items()) if r >= need and t >= need]

def mirror(im):
    """The silhouette of a surface (every connected region whose alpha is at least 50 %, from a `--transparent` picture) must have four corners
    that are mirror images of each other: a corner drawn with another radius, or a pixel off, shows as a difference. Whatever lies inside
    the surface (text, icons, hover fills) cannot disturb this, because only the alpha is read."""
    from scipy import ndimage
    A = np.asarray(im.convert("RGBA"))[:, :, 3]
    lab, _ = ndimage.label(A >= 128)
    bad = []
    for i, sl in enumerate(ndimage.find_objects(lab)):
        h, w = sl[0].stop - sl[0].start, sl[1].stop - sl[1].start
        if h < 14 or w < 14 or sl[0].start == 0 or sl[1].start == 0 or sl[0].stop == A.shape[0] or sl[1].stop == A.shape[1]: continue
        m = lab[sl] == i + 1
        if m.sum() < 0.6 * h * w: continue
        k = min(12, w // 2, h // 2)
        tl, tr, bl, br = m[:k, :k], m[:k, -k:][:, ::-1], m[-k:, :k][::-1, :], m[-k:, -k:][::-1, ::-1]
        diff = max(int((tl != c).sum()) for c in (tr, bl, br))
        if diff > 2: bad.append((sl[1].start, sl[0].start, diff, w, h))
    return bad

def analyse(args):
    path, alpha = args
    im = Image.open(path)
    return [("mirror", x, y, k, w, h) for x, y, k, w, h in mirror(im)] if alpha else [("stair", x, y, k, 0, 0) for x, y, k in stairs(im)]

def read_allow():
    rows = []
    if os.path.exists(ALLOW):
        for ln in open(ALLOW):
            ln = ln.strip()
            if ln and not ln.startswith("#"):
                p = ln.split(None, 5)
                rows.append((p[0], int(p[1]), int(p[2]), int(p[3]), int(p[4])))
    return rows

def allowed(allow, name, x, y):
    return any(fnmatch.fnmatch(name, g) and x0 <= x <= x1 and y0 <= y <= y1 for g, x0, y0, x1, y1 in allow)

def render(binp, d, variant):
    sets, extra, targets = VARIANTS[variant]
    env = {"TZ": "UTC", "HOME": tempfile.mkdtemp(), "PATH": "/usr/bin:/bin", "LANG": "C.UTF-8", "NERI_FONTS": os.path.join(ROOT, "fonts"), "NERI_FROZEN_NOW": "1795000000", "NERI_NO_KBD": "1"}
    if sets:
        import json
        env["NERI_SHOT_SET"] = json.dumps(sets)
    os.makedirs(d, exist_ok=True)
    cmd = [binp, "shot", "--defaults", "--no-text", "-o", d] + extra + (targets or [])
    r = subprocess.run(cmd, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
    if r.returncode != 0 and not os.listdir(d):
        print(f"shapescan: {variant}: the screenshot run failed: {r.stderr[-300:]}"); sys.exit(2)

def selftest():
    """The detectors must see what they are for: a hard-edged disc, and must not see a antialiased one; an asymmetric silhouette."""
    n, r = 64, 24
    yy, xx = np.mgrid[0:n, 0:n]
    dist = np.hypot(xx + 0.5 - n / 2, yy + 0.5 - n / 2)
    def pic(cov):
        a = np.zeros((n, n, 4), np.uint8); a[..., :3] = 230; a[..., 3] = (cov * 255).astype(np.uint8)
        return Image.fromarray(a, "RGBA")
    def flat(cov):
        bg = Image.new("RGBA", (n, n), (20, 20, 20, 255)); bg.alpha_composite(pic(cov)); return bg.convert("RGB")
    ok = True
    hard, soft = flat((dist <= r).astype(float)), flat(np.clip(r + 0.5 - dist, 0, 1))
    ok &= len(stairs_discover(hard)) > 0 and len(stairs_discover(soft)) == 0
    box = np.zeros((n, n)); box[10:50, 10:50] = 1
    sym = np.hypot(np.maximum(np.abs(xx + 0.5 - 30) - 14, 0), np.maximum(np.abs(yy + 0.5 - 30) - 14, 0)) <= 6
    asym = sym.copy(); asym[10:13, 10:13] = False   # the top left corner cut deeper
    ok &= len(mirror(pic(sym.astype(float)))) == 0 and len(mirror(pic(asym.astype(float)))) == 1
    print("shapescan selftest: " + ("ok" if ok else "FAILED (a detector no longer sees what it is for)"))
    return 0 if ok else 1

def main():
    if "--selftest" in sys.argv: return selftest()
    ap = argparse.ArgumentParser(); ap.add_argument("--update", action="store_true"); ap.add_argument("--bin", default=os.path.join(ROOT, "shell/target/release/neri-shell"))
    ap.add_argument("--dir"); ap.add_argument("--variant", action="append"); ap.add_argument("--list", action="store_true")
    a = ap.parse_args()
    allow = read_allow()
    crops = os.environ.get("SHAPESCAN_CROPS", os.path.join(tempfile.gettempdir(), "shapescan-crops")); os.makedirs(crops, exist_ok=True)
    total, per, listed = 0, {}, 0
    for v in a.variant or VARIANTS:
        d = os.path.join(a.dir, v) if a.dir else tempfile.mkdtemp()
        if not (a.dir and os.path.isdir(d) and os.listdir(d)): render(a.bin, d, v)
        n = 0
        names = sorted(f for f in os.listdir(d) if f.endswith(".png"))
        with multiprocessing.Pool(min(8, os.cpu_count() or 1)) as pool:
            found = pool.map(analyse, [(os.path.join(d, f), v.startswith("alpha")) for f in names], chunksize=8)
        for f, hits in zip(names, found):
            im = Image.open(os.path.join(d, f))
            hits = [h for h in hits if not allowed(allow, f"{v}/{f}", h[1], h[2])]
            if not hits: continue
            n += len(hits)
            kind, x, y, _, w, h = hits[0]
            if v.startswith("alpha"):
                bg = Image.new("RGBA", im.size, (255, 0, 255, 255)); bg.alpha_composite(im.convert("RGBA")); rgb = bg.convert("RGB")
            else: rgb = im.convert("RGB")
            out = os.path.join(crops, f"{v}-{f[:-4]}-{x}-{y}-4x.png")
            if kind == "mirror":  # the four corners side by side: top left, top right, bottom left, bottom right
                k = 16; cs = [rgb.crop(b) for b in ((x - 3, y - 3, x + k, y + k), (x + w - k, y - 3, x + w + 3, y + k), (x - 3, y + h - k, x + k, y + h + 3), (x + w - k, y + h - k, x + w + 3, y + h + 3))]
                sheet = Image.new("RGB", (4 * (k + 3) * 6 + 18, (k + 3) * 6), (255, 0, 255))
                for i, cc in enumerate(cs): sheet.paste(cc.resize((cc.width * 6, cc.height * 6), Image.NEAREST), (i * ((k + 3) * 6 + 6), 0))
                sheet.save(out)
            else:
                c = rgb.crop((max(x - 16, 0), max(y - 16, 0), x + 32, y + 32))
                c.resize((c.width * 4, c.height * 4), Image.NEAREST).save(out)
            if a.list or listed < 40:
                listed += 1
                print(f"{v}/{f}: {len(hits)} findings, e.g. {hits[:3]}; 4x crop {out}")
        per[v] = n; total += n
    print("shapescan: " + ", ".join(f"{k} {n}" for k, n in per.items()) + f"; total {total}")
    if a.update: open(BASE, "w").write(str(total) + "\n"); return 0
    want = int(open(BASE).read()) if os.path.exists(BASE) else 0
    return 1 if total > want else 0

if __name__ == "__main__":
    sys.exit(main())
