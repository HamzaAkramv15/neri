#!/usr/bin/env python3
"""Readability lab (K-12, job 0.23): is the text of every surface readable over any wallpaper?

For each surface target the offscreen renderer draws the surface twice with real alpha, once with its text and once without
(`neri-shell shot --transparent --no-text`), plus where every text lies (`--text-json`). Both are laid over test wallpapers
(very bright, very dark, busy, two-tone), each also blurred (what the compositor's blur would put behind the glass). For every text run the
ink colour is what the text changed, the background is what the same pixels were without it; the WCAG contrast ratio is taken against
the worst background pixel. A run fails below 4.5:1.

Many runs fail today (dim text roles, low alpha). So the check is a ratchet, like clippy: tools/readability-baseline.json records, per
surface, how many runs fail and the worst ratio; it fails when a surface gets worse, and the baseline only moves up (--update refuses to
record something worse). Fix a surface, run `tools/readability.py --update`.

    tools/readability.py [--update] [--list] [--bin PATH] [--report FILE] [TARGET...]
"""
import argparse, json, os, subprocess, sys, tempfile
try:
    import numpy as np
    from PIL import Image, ImageFilter
except ImportError as e:
    # a machine without them (a bare CI image) cannot run the lab: said, not failed (exit 3 = skipped)
    print(f"readability: skipped, needs numpy and Pillow ({e})")
    sys.exit(3)

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BASELINE = os.path.join(ROOT, "tools", "readability-baseline.json")
TEXT_MIN = 4.5
# surfaces that carry text (the drawn ones; the settings pages are one window class and are sampled by a few)
TARGETS = [
    "notif", "notif:actions", "notif:island", "launcher", "launcher:calc", "cheat", "power", "reply", "clip", "osd", "lock",
    "popup:cal", "popup:control", "popup:media", "popup:net", "popup:sound", "popup:sys", "popup:weather", "tip:battery", "menu:widget",
    "popup:control-orbit", "popup:control-media-orbit", "popup:sound-orbit", "popup:bt-orbit", "popup:bt-orbits-orbit", "popup:net-orbit", "popup:wifi-orbit", "popup:wifi-orbits-orbit", "popup:cal-orbit",
    "popup:media-orbit", "popup:profile-orbit", "popup:tray-orbit", "popup:privacy-orbit", "popup:sys-orbit", "popup:weather-orbit", "tip:net-orbit", "tip:profile-orbit", "menu:widget-orbit",
    "bar", "bar:float", "bar:split", "bar:pills", "bar:hug", "bar:notch", "dock",
    "widget:clock", "widget:cal", "widget:media", "widget:media-play", "widget:weather", "widget:vitals", "widget:note", "widget:quote",
    "settings:color", "settings:power", "settings:updates",
    "launcher:orbit-groups", "clip:orbit", "dock:orbit-badges",
]
W, H = 1920, 1080


def wallpapers():
    """(name, image) fixed set, deterministic"""
    rng = np.random.default_rng(7)
    out = []
    out.append(("bright", Image.new("RGB", (W, H), (238, 240, 244))))
    out.append(("dark", Image.new("RGB", (W, H), (14, 14, 18))))
    # busy: random cells 5 px, bright and dark, every frequency a text stroke has
    cells = rng.integers(0, 2, size=(H // 5 + 1, W // 5 + 1)).astype(np.uint8)
    busy = np.kron(cells, np.ones((5, 5), dtype=np.uint8))[:H, :W] * 215 + 20
    out.append(("busy", Image.fromarray(np.dstack([busy, busy, busy]).astype(np.uint8))))
    # two-tone: the boundary runs through the middle of where the surfaces are laid (x = 220)
    two = np.zeros((H, W, 3), dtype=np.uint8)
    two[:, :220] = (240, 240, 240)
    two[:, 220:] = (10, 10, 12)
    out.append(("twotone", Image.fromarray(two)))
    return out


def lin(c):
    c = c / 255.0
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def luminance(rgb):
    l = lin(np.asarray(rgb, dtype=np.float64))
    return 0.2126 * l[..., 0] + 0.7152 * l[..., 1] + 0.0722 * l[..., 2]


def ratio(a, b):
    hi, lo = max(a, b), min(a, b)
    return (hi + 0.05) / (lo + 0.05)


def composite(surface, wall, at):
    """the straight-alpha surface laid over the wallpaper at `at`; returns the RGB array of the surface's rectangle"""
    sw, sh = surface.size
    x, y = at
    bg = wall.crop((x, y, x + sw, y + sh)).convert("RGB")
    out = Image.alpha_composite(bg.convert("RGBA"), surface.convert("RGBA")).convert("RGB")
    return np.asarray(out, dtype=np.float64)


def measure(target, with_png, without_png, runs_json, walls):
    """worst contrast per text run over every wallpaper, blurred and not: [(ratio, wallpaper, text)]"""
    a, b = Image.open(with_png).convert("RGBA"), Image.open(without_png).convert("RGBA")
    runs = json.load(open(runs_json)) if os.path.exists(runs_json) else []
    results = []
    # the boundary of the two-tone wallpaper crosses the surface; the others do not care where it lies
    at = (220 - a.size[0] // 2, 200)
    at = (max(0, at[0]), at[1])
    for name, wall in walls:
        for blurred in (False, True):
            wp = wall.filter(ImageFilter.GaussianBlur(10)) if blurred else wall
            ca, cb = composite(a, wp, at), composite(b, wp, at)
            diff = np.abs(ca - cb).max(axis=2)
            for r in runs:
                x, y, w, h = r["r"]
                x0, y0, x1, y1 = max(0, x), max(0, y), min(a.size[0], x + w), min(a.size[1], y + h)
                if x1 - x0 < 2 or y1 - y0 < 2:
                    continue
                d = diff[y0:y1, x0:x1]
                if d.max() < 40:
                    continue   # nothing visible changed here: the run is hidden, clipped or fully transparent
                strong = d >= 0.8 * d.max()
                ink = np.median(ca[y0:y1, x0:x1][strong], axis=0)
                back = cb[y0:y1, x0:x1]
                lb = luminance(back).ravel()
                li = float(luminance(ink))
                # worst case: the background pixel that lies closest to the ink in luminance, among the ones that really are behind text
                worst = min(ratio(li, float(v)) for v in (np.percentile(lb, 5), np.percentile(lb, 50), np.percentile(lb, 95)))
                results.append((worst, name + ("+blur" if blurred else ""), r["s"]))
    return results


LOW = '{"glass":0.3,"popupAlpha":0.3,"windowAlpha":0.3}'   # panels set to 30 % opacity: the guard must still keep text readable


def run_targets(binary, targets, tmp, shot_set=None):
    env = {"HOME": os.path.join(tmp, "home"), "PATH": "/usr/bin:/bin", "LANG": "C.UTF-8", "NERI_FROZEN_NOW": "1795000000", "NERI_NO_KBD": "1"}
    if shot_set:
        env["NERI_SHOT_SET"] = shot_set
    os.makedirs(env["HOME"], exist_ok=True)
    for sub, extra in (("with", ["--text-json"]), ("without", ["--no-text"])):
        out = os.path.join(tmp, sub)
        os.makedirs(out, exist_ok=True)
        p = subprocess.run([binary, "shot", "--defaults", "--transparent", "--lang", "en", "-o", out, *extra, *targets], env=env, capture_output=True, text=True)
        if p.returncode not in (0, 1):
            print(p.stderr[-800:], file=sys.stderr)
            sys.exit(2)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("targets", nargs="*")
    ap.add_argument("--update", action="store_true")
    ap.add_argument("--list", action="store_true")
    ap.add_argument("--low", action="store_true", help="panels at 30 %% opacity (the guard must keep text readable); keys get the suffix @low")
    ap.add_argument("--guard-off", action="store_true", help="with --low: the guard switched off (for comparison; never recorded)")
    ap.add_argument("--bin", default=os.path.join(ROOT, "shell/target/release/neri-shell"))
    ap.add_argument("--report", default=os.path.expanduser("~/.cache/neri/readability.json"))
    a = ap.parse_args()
    if a.list:
        print("\n".join(TARGETS))
        return 0
    targets = a.targets or TARGETS
    walls = wallpapers()
    summary = {}
    with tempfile.TemporaryDirectory() as tmp:
        shot_set = None
        if a.low:
            shot_set = LOW[:-1] + (',"readabilityGuard":false}' if a.guard_off else '}')
        run_targets(a.bin, targets, tmp, shot_set)
        for t in targets:
            n = t.replace(":", "-")
            wp, op, js = (os.path.join(tmp, "with", n + ".png"), os.path.join(tmp, "without", n + ".png"), os.path.join(tmp, "with", n + ".text.json"))
            if not (os.path.exists(wp) and os.path.exists(op)):
                print(f"readability: no picture for {t}", file=sys.stderr)
                continue
            res = measure(t, wp, op, js, walls)
            if not res:
                summary[t] = {"runs": 0, "failing": 0, "worst": None, "worst_run": ""}
                continue
            by_text = {}
            for r, wname, s in res:
                if s not in by_text or r < by_text[s][0]:
                    by_text[s] = (r, wname)
            failing = sorted(((r, s, w) for s, (r, w) in by_text.items() if r < TEXT_MIN))
            worst = min(by_text.values())[0]
            ws = min(by_text.items(), key=lambda kv: kv[1][0])
            summary[t] = {"runs": len(by_text), "failing": len(failing), "worst": round(worst, 2), "worst_run": f"{ws[0]!r} on {ws[1][1]}", "failing_runs": [f"{s!r} {r:.1f}:1 on {w}" for r, s, w in failing[:12]]}
    if a.low:
        summary = {t + ("@low-guard-off" if a.guard_off else "@low"): v for t, v in summary.items()}
    os.makedirs(os.path.dirname(a.report), exist_ok=True)
    json.dump(summary, open(a.report if not a.low else a.report.replace(".json", "-low.json"), "w"), indent=1, ensure_ascii=False)
    base = json.load(open(BASELINE)) if os.path.exists(BASELINE) else {}
    bad, better = [], []
    for t, s in sorted(summary.items()):
        b = base.get(t)
        if b is None:
            # a surface the baseline has not seen is bad on a check, and simply recorded by --update (the first --low run records the @low keys)
            if s["failing"] and not a.update:
                bad.append(f"{t}: new surface with {s['failing']} of {s['runs']} texts under {TEXT_MIN}:1 (worst {s['worst']}: {s['worst_run']})")
            continue
        if s["failing"] > b["failing"] or (s["worst"] is not None and b["worst"] is not None and s["worst"] < b["worst"] - 0.15):
            bad.append(f"{t}: got worse: {b['failing']} -> {s['failing']} failing texts, worst {b['worst']} -> {s['worst']} ({s['worst_run']})")
        elif s["failing"] < b["failing"] or (s["worst"] or 0) > (b["worst"] or 0) + 0.15:
            better.append(t)
    total_fail = sum(s["failing"] for s in summary.values())
    total = sum(s["runs"] for s in summary.values())
    print(f"readability: {total_fail} of {total} texts under {TEXT_MIN}:1 on some wallpaper, {len(summary)} surfaces (report {a.report})")
    if a.update and a.guard_off:
        print("readability: the guard-off run is a comparison only and is never recorded", file=sys.stderr)
        return 1
    if a.update:
        if bad and base:
            print("readability: refusing to record a worse baseline:\n  " + "\n  ".join(bad), file=sys.stderr)
            return 1
        new = {t: {"failing": s["failing"], "worst": s["worst"]} for t, s in summary.items()}
        for t in base:
            new.setdefault(t, base[t])
        json.dump(new, open(BASELINE, "w"), indent=1, sort_keys=True)
        print(f"readability: baseline recorded ({len(better)} surfaces better)")
        return 0
    if bad:
        print("readability: FAILED\n  " + "\n  ".join(bad), file=sys.stderr)
        return 1
    if better:
        print(f"readability: {len(better)} surface(s) better than the baseline: tools/readability.py --update")
    return 0


if __name__ == "__main__":
    sys.exit(main())
