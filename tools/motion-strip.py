#!/usr/bin/env python3
"""Animation strips of the list and page motion: tools/motion-strip.py NAME OUT.png [--scale N]

Draws the same picture of `neri-shell shot` at fixed moments of a motion (NERI_SHOT_MOTION, the clocks of src/listfx.rs) and lays the frames
side by side with their times. NAME: cal-month (the calendar's month slides in), cal-month-back, centre-gone (a notification leaves the
centre and its place closes), launcher-open (the results stagger in), lock-open, lock-leave. Looks at the pictures: that is the test."""
import os, subprocess, sys, tempfile
from PIL import Image, ImageDraw

SCEN = {
    "cal-month": ("popup:cal-orbit", [0, 25, 50, 80, 110, 140], {"dir": 1}),
    "cal-month-back": ("popup:cal-orbit", [0, 25, 50, 80, 110, 140], {"dir": -1}),
    "centre-gone": ("popup:cal-groups-orbit", [0, 25, 50, 80, 110, 140], {"gone": "3"}),
    "launcher-open": ("launcher:orbit-list", [0, 40, 80, 120, 160, 220], {}),
    "clip-open": ("clip:orbit", [0, 40, 80, 120, 160, 220], {}),
    "walls-open": ("walls:orbit", [0, 40, 80, 120, 200, 400], {}),
    "lock-open": ("lock:orbit", [0, 50, 100, 150, 200, 300], {}),
    "lock-leave": ("lock:orbit", [0, 50, 100, 150, 200, 240], {"leave": 1}),
}

def main():
    name, out = sys.argv[1], sys.argv[2]
    scale = sys.argv[sys.argv.index("--scale") + 1] if "--scale" in sys.argv else "1"
    target, times, opt = SCEN[name]
    exe = os.environ.get("NERI_SHELL", os.path.join(os.path.dirname(__file__), "..", "shell", "target", "release", "neri-shell"))
    tmp = tempfile.mkdtemp(prefix="motion-strip-")
    frames = []
    for ms in times:
        env = dict(os.environ, NERI_SHOT_MOTION=f"{ms}:{opt.get('dir', 1)}", NERI_FROZEN_NOW="1795000000", NERI_NO_KBD="1")
        env["XDG_CACHE_HOME"] = os.path.join(tmp, "cache")
        if "gone" in opt: env["NERI_SHOT_GONE"] = opt["gone"]
        if "leave" in opt: env["NERI_SHOT_LEAVE"] = "1"
        d = os.path.join(tmp, str(ms)); os.makedirs(d)
        subprocess.run([exe, "shot", target, "--defaults", "--scale", scale, "-o", d], env=env, check=True, stdout=subprocess.DEVNULL)
        png = [f for f in os.listdir(d) if f.endswith(".png")][0]
        frames.append((ms, Image.open(os.path.join(d, png)).convert("RGB")))
    w, h = frames[0][1].size
    cols = 3 if w < 700 else 2
    rows = (len(frames) + cols - 1) // cols
    sheet = Image.new("RGB", (cols * w, rows * h), (20, 20, 20))
    for i, (ms, im) in enumerate(frames):
        sheet.paste(im, ((i % cols) * w, (i // cols) * h))
        ImageDraw.Draw(sheet).text(((i % cols) * w + 6, (i // cols) * h + 4), f"{ms} ms", fill=(255, 255, 0))
    sheet.save(out)
    print(out, sheet.size)

main()
