"""Checks the frames of one window opening and closing that tools/winanim.sh filmed in a nested niri: argv = mode, folder with rec.mkv.
The window is a kitty with a known blue background, so its colour against the empty desktop says how visible it is at each frame."""
import glob, os, subprocess, sys
from PIL import Image

mode, d = sys.argv[1], sys.argv[2]
fr = os.path.join(d, "f")
os.makedirs(fr, exist_ok=True)
for f in glob.glob(fr + "/*.png"):
    os.remove(f)
info = subprocess.run(["ffmpeg", "-i", os.path.join(d, "rec.mkv"), "-vf", "showinfo", "-fps_mode", "passthrough", fr + "/%04d.png"], capture_output=True, text=True).stderr
ts = []
for line in info.splitlines():
    if "pts_time:" in line:
        ts.append(float(line.split("pts_time:")[1].split()[0]) * 1000)
files = sorted(glob.glob(fr + "/*.png"))
fails = []


def bad(msg):
    fails.append(msg)


if len(files) < (3 if mode == "off" else 5) or len(ts) < len(files):
    print(f"✗ {mode}: the film has {len(files)} frames (film again)")
    sys.exit(3)
ims = [Image.open(f).convert("RGB") for f in files]
w, h = ims[0].size
bg = ims[0].getpixel((8, h // 2))  # the empty desktop at the left edge
blue = lambda p: p[2] - (p[0] + p[1]) / 2


def pixel(im):
    # the mean of a patch inside the window (centred column), away from the cursor and the text: a dissolve switches single cells
    cx, cy = int(w * 0.5), int(h * 0.3)
    px = [im.getpixel((x, y)) for x in range(cx - 24, cx + 24, 3) for y in range(cy - 24, cy + 24, 3)]
    return tuple(sum(p[k] for p in px) / len(px) for k in range(3))


def vis(im):
    p = pixel(im)
    return max(0.0, blue(p) - blue(bg))


def bezier(x1, y1, x2, y2, t):
    """CSS cubic-bezier: progress at time t (0..1)"""
    lo, hi = 0.0, 1.0
    for _ in range(40):
        u = (lo + hi) / 2
        x = 3 * (1 - u) ** 2 * u * x1 + 3 * (1 - u) * u * u * x2 + u ** 3
        lo, hi = (u, hi) if x < t else (lo, u)
    u = (lo + hi) / 2
    return 3 * (1 - u) ** 2 * u * y1 + 3 * (1 - u) * u * u * y2 + u ** 3


def cross(vs, level, rising):
    """the time (ms) at which the series passes `level`, interpolated between frames"""
    for i in range(len(vs) - 1):
        a, b = vs[i], vs[i + 1]
        if (rising and a < level <= b) or (not rising and a > level >= b):
            return ts[i] + (ts[i + 1] - ts[i]) * (level - a) / (b - a)
    return None


final = max(vis(i) for i in ims)
if final < 20:
    print(f"✗ {mode}: the window never showed (colour {pixel(ims[len(ims) // 2])})")
    sys.exit(1)
v = [vis(i) / final for i in ims]
first = next(i for i, x in enumerate(v) if x > 0.04)
full = next(i for i in range(first, len(v)) if v[i] >= 0.97)
last_full = max(i for i, x in enumerate(v) if x >= 0.97)
gone = next((i for i in range(last_full, len(v)) if v[i] <= 0.03), len(v) - 1)
opening, closing = v[max(0, first - 1):full + 1], v[last_full:gone + 1]


def width(im, level):
    th = level * (blue(pixel(im)) - blue(bg)) * 0.5 / max(level, 1e-6)
    xs = [x for y in range(h // 4, h * 3 // 4, 6) for x in range(0, w, 2) if blue(im.getpixel((x, y))) - blue(bg) > th]
    return (max(xs) - min(xs)) if xs else 0


# time between 10 % and 90 % of the way, and what the curve says it should be
o10, o90 = cross(v, 0.10, True), cross(v, 0.90, True)
c90, c10 = cross(v, 0.90, False), cross(v, 0.10, False)
t_open = (o90 - o10) if o10 is not None and o90 is not None else 0
t_close = (c10 - c90) if c10 is not None and c90 is not None else 0
print(f"{mode}: 10-90 % open {t_open:.0f} ms, close {t_close:.0f} ms; first visible frame {v[first]:.2f}; {len(files)} frames ({len(opening)} while opening, {len(closing)} while closing)")


def model_open(dur, bez):
    xs = [i / 400 for i in range(401)]
    ps = [bezier(*bez, x) for x in xs]
    a = next(x for x, p in zip(xs, ps) if p >= 0.10)
    b = next(x for x, p in zip(xs, ps) if p >= 0.90)
    return (b - a) * dur


if mode == "off":
    if len(opening) > 3 or len(closing) > 3:
        bad(f"off: the window did not appear and vanish at once ({len(opening)} and {len(closing)} frames)")
else:
    if mode in ("orbit", "fade"):
        # the film must have the frames of the motion (a film that skipped them proves nothing)
        if len(opening) < 6 or len(closing) < 5:
            bad(f"too few frames of the motion ({len(opening)} opening, {len(closing)} closing): film again")
        if any(v[i] > v[i + 1] + 0.08 for i in range(first, full)):
            bad("the opening is not smooth (a frame is brighter than the next)")
        if max(opening) > 1.06:
            bad("the window flashes brighter than it ends")
        if v[first] > 0.30:
            bad(f"the first visible frame is already {v[first]:.2f} of the colour (a pop)")
    want_open = {"orbit": model_open(270, (0.215, 0.61, 0.355, 1.0)), "fade": model_open(180, (0.215, 0.61, 0.355, 1.0)), "dissolve": None}[mode]
    want_close = {"orbit": 0.8 * 165, "fade": 0.8 * 150, "dissolve": None}[mode]
    if want_open is not None and abs(t_open - want_open) > 35:
        bad(f"opening 10-90 % took {t_open:.0f} ms, the curve says {want_open:.0f}")
    if want_close is not None and abs(t_close - want_close) > 35:
        bad(f"closing 90-10 % took {t_close:.0f} ms, the curve says {want_close:.0f}")
    if mode == "dissolve" and not (20 <= t_open <= 200 and 20 <= t_close <= 200):
        bad("the dissolve is not about 140 ms")
    if mode == "orbit":
        ratio = width(ims[first], v[first]) / max(1, width(ims[full], 1.0))
        print(f"  scale of the first visible frame {ratio:.3f} (design: 0.93 at progress 0; the frame is at {v[first]:.2f})")
        if not 0.92 <= ratio <= 0.97:
            bad(f"the window starts at {ratio:.2f} of its size, the design says 0.93")
for m in fails:
    print(f"✗ {mode}: {m}")
if not fails:
    print(f"✓ {mode}: frames as designed")
# 3: the recorder dropped frames (it only films what the compositor damages): the caller films again
sys.exit(3 if any("film again" in m for m in fails) else (1 if fails else 0))
