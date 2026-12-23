#!/usr/bin/env python3
"""A11y contrast sampler: text contrast of every Settings page (and other opaque surfaces) in dark, light and high-contrast.

Renders each target twice (`shot --text-json` and `--no-text`), takes the ink of every text run from what the text changed and the
background from the same pixels without it. Prints runs under 4.5:1 (text). Needs numpy and Pillow.

    tools/a11y-contrast.py [--modes dark,light,hc] [--min 4.5] [TARGET...]    (default: all settings:* pages)
"""
import argparse, json, os, re, subprocess, sys, tempfile
import numpy as np
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MODES = {"dark": '{"light":false}', "light": '{"light":true}', "hc": '{"highContrast":true}'}


def lin(c):
    c = c / 255.0
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def lum(rgb):
    l = lin(np.asarray(rgb, dtype=np.float64))
    return 0.2126 * l[..., 0] + 0.7152 * l[..., 1] + 0.0722 * l[..., 2]


def ratio(a, b):
    return (max(a, b) + 0.05) / (min(a, b) + 0.05)


def shot(binary, targets, out, extra, setj, tmp):
    env = {"HOME": os.path.join(tmp, "home"), "PATH": "/usr/bin:/bin", "LANG": "C.UTF-8", "NERI_FROZEN_NOW": "1795000000", "NERI_NO_KBD": "1", "NERI_SHOT_SET": setj}
    os.makedirs(env["HOME"], exist_ok=True)
    os.makedirs(out, exist_ok=True)
    subprocess.run([binary, "shot", "--defaults", "--lang", "en", "-o", out, *extra, *targets], env=env, capture_output=True, text=True)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("targets", nargs="*")
    ap.add_argument("--modes", default="dark,light,hc")
    ap.add_argument("--min", type=float, default=4.5)
    ap.add_argument("--bin", default=os.path.join(ROOT, "shell/target/release/neri-shell"))
    a = ap.parse_args()
    targets = a.targets
    if not targets:
        src = open(os.path.join(ROOT, "shell/src/shot.rs")).read()
        targets = sorted(set(re.findall(r'"(settings:[a-z0-9-]+)"', src)))
    total = 0
    with tempfile.TemporaryDirectory() as tmp:
        for mode in a.modes.split(","):
            w, o = os.path.join(tmp, mode, "w"), os.path.join(tmp, mode, "o")
            shot(a.bin, targets, w, ["--text-json"], MODES[mode], tmp)
            shot(a.bin, targets, o, ["--no-text"], MODES[mode], tmp)
            for t in targets:
                n = t.replace(":", "-")
                pw, po, pj = os.path.join(w, n + ".png"), os.path.join(o, n + ".png"), os.path.join(w, n + ".text.json")
                if not (os.path.exists(pw) and os.path.exists(po) and os.path.exists(pj)):
                    continue
                A = np.asarray(Image.open(pw).convert("RGB"), dtype=np.float64)
                B = np.asarray(Image.open(po).convert("RGB"), dtype=np.float64)
                d = np.abs(A - B).max(axis=2)
                seen = {}
                for r in json.load(open(pj)):
                    x, y, ww, hh = r["r"]
                    x0, y0, x1, y1 = max(0, x), max(0, y), min(A.shape[1], x + ww), min(A.shape[0], y + hh)
                    if x1 - x0 < 2 or y1 - y0 < 2:
                        continue
                    dd = d[y0:y1, x0:x1]
                    if dd.max() < 40:
                        continue
                    ink = np.median(A[y0:y1, x0:x1][dd >= 0.8 * dd.max()], axis=0)
                    lb = lum(B[y0:y1, x0:x1]).ravel()
                    li = float(lum(ink))
                    worst = min(ratio(li, float(v)) for v in (np.percentile(lb, 5), np.percentile(lb, 50), np.percentile(lb, 95)))
                    if worst < seen.get(r["s"], (99,))[0]:
                        seen[r["s"]] = (worst,)
                bad = sorted((v[0], s) for s, v in seen.items() if v[0] < a.min)
                total += len(bad)
                if bad:
                    print(f"{mode:5} {t}: {len(bad)}/{len(seen)} under {a.min}: " + "; ".join(f"{s!r} {r:.1f}" for r, s in bad[:6]))
    print(f"a11y-contrast: {total} failing texts")
    return 0


if __name__ == "__main__":
    sys.exit(main())
