#!/usr/bin/env python3
"""Pictures for the readability work: each surface laid over a bright and a busy wallpaper, side by side (the same laying-over the lab measures).
    tools/readability_pictures.py OUTDIR [TARGET...]
Run it before and after a change and compare the two folders."""
import os, subprocess, sys, tempfile, importlib.util
from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
spec = importlib.util.spec_from_file_location("readability", os.path.join(ROOT, "tools", "readability.py"))
rd = importlib.util.module_from_spec(spec)
spec.loader.exec_module(rd)

DEFAULT = ["notif", "launcher", "cheat", "power", "popup:cal", "popup:control", "popup:media", "reply", "lock", "settings:color", "bar:float", "widget:clock"]


def main():
    out = sys.argv[1]
    targets = sys.argv[2:] or DEFAULT
    os.makedirs(out, exist_ok=True)
    walls = {n: w for n, w in rd.wallpapers() if n in ("bright", "busy", "dark")}
    with tempfile.TemporaryDirectory() as tmp:
        rd.run_targets(os.path.join(ROOT, "shell/target/release/neri-shell"), targets, tmp)
        for t in targets:
            n = t.replace(":", "-")
            p = os.path.join(tmp, "with", n + ".png")
            if not os.path.exists(p):
                continue
            s = Image.open(p).convert("RGBA")
            at = (max(0, 220 - s.size[0] // 2), 200)
            tiles = []
            for name in ("bright", "busy", "dark"):
                bg = walls[name].crop((at[0], at[1], at[0] + s.size[0], at[1] + s.size[1])).convert("RGBA")
                tiles.append(Image.alpha_composite(bg, s).convert("RGB"))
            sheet = Image.new("RGB", (sum(t.size[0] for t in tiles) + 8 * (len(tiles) - 1), tiles[0].size[1]), (128, 0, 128))
            x = 0
            for t_ in tiles:
                sheet.paste(t_, (x, 0))
                x += t_.size[0] + 8
            sheet.save(os.path.join(out, n + ".png"))
    print(f"{len(targets)} sheets in {out} (bright | busy | dark)")


main()
