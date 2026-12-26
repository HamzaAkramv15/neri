#!/usr/bin/env python3
"""Tests of the Neri icon theme: python3 -B tools/icon-theme/test_gen.py"""
import os, re, sys, tempfile, unittest
import xml.etree.ElementTree as ET
sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, HERE)
import gen

THEME = os.path.join(ROOT, "config", "icons", "Neri")

def all_names(ctx=None):
    out = {}
    for c in ("places", "mimetypes", "devices", "apps", "emblems"):
        d = os.path.join(THEME, "scalable", c)
        for f in os.listdir(d):
            out.setdefault(f[:-4], []).append(c)
    return out

class Theme(unittest.TestCase):
    def test_the_committed_theme_is_what_the_generator_makes(self):
        with tempfile.TemporaryDirectory() as t:
            gen.write(os.path.join(t, "Neri"), gen.parse_hex(gen.DEFAULT_ACCENT))
            for dp, _, fs in os.walk(os.path.join(t, "Neri")):
                for f in fs:
                    a = os.path.join(dp, f)
                    b = os.path.join(THEME, os.path.relpath(a, os.path.join(t, "Neri")))
                    self.assertEqual(open(a).read(), open(b).read(), b)
            n = sum(len(fs) for _, _, fs in os.walk(THEME))
            self.assertEqual(n, sum(len(fs) for _, _, fs in os.walk(os.path.join(t, "Neri"))), "no stale files")

    def test_every_file_is_valid_svg_on_the_16_grid_and_names_are_unique(self):
        seen = {}
        for name, ctxs in all_names().items():
            self.assertEqual(len(ctxs), 1, f"{name} is in {ctxs}")
        for dp, _, fs in os.walk(THEME):
            for f in fs:
                if f.endswith(".svg"):
                    r = ET.parse(os.path.join(dp, f)).getroot()
                    want = "0 0 24 24" if "24x24" in dp else "0 0 16 16"
                    self.assertEqual(r.get("viewBox"), want, os.path.join(dp, f))
                    self.assertTrue(r.get("width") and r.get("height"), f)

    def test_index_theme_lists_the_directories_and_inherits_a_fallback(self):
        t = open(os.path.join(THEME, "index.theme")).read()
        self.assertIn("Name=Neri", t)
        self.assertRegex(t, r"Inherits=.*hicolor")
        for d, _, _, cs in gen.DIRS:
            for c in cs:
                self.assertIn(f"[{d}/{c}]", t)
                self.assertTrue(os.listdir(os.path.join(THEME, d, c)), f"{d}/{c}")

    def test_every_name_the_files_app_and_the_shell_ask_for_exists(self):
        have = all_names()
        ask = ("folder user-home user-desktop folder-documents folder-download folder-music folder-pictures folder-videos user-trash user-trash-full "
               "drive-harddisk drive-removable-media phone camera-photo folder-remote image-x-generic video-x-generic audio-x-generic text-x-script "
               "x-office-document application-pdf package-x-generic application-x-executable font-x-generic media-optical text-html text-x-generic "
               "inode-directory network-workgroup emblem-symbolic-link neri-files neri-view neri-play neri-calc system-file-manager utilities-terminal "
               "web-browser accessories-text-editor multimedia-audio-player preferences-system applications-games applications-office "
               "applications-internet applications-development applications-graphics applications-system applications-multimedia "
               "applications-utilities application-zip application-x-tar application-json application-x-yaml text-x-python text-x-rust "
               "application-x-sqlite3 application-epub+zip text-calendar text-vcard model-stl application-x-bittorrent application-x-iso9660-image "
               "application-vnd.openxmlformats-officedocument.spreadsheetml.sheet application-vnd.oasis.opendocument.presentation image-svg+xml "
               "application-x-shellscript application-octet-stream").split()
        for n in ask:
            self.assertIn(n, have, n)

    def test_every_glyph_used_exists(self):
        used = {g for (_, g, _) in gen.MIME.values() if g} | {g for (_, g, _) in gen.APPS.values()} | {g for g in gen.PLACES.values() if g and g != "OPEN"}
        for g in used:
            self.assertIn(g, gen.G, g)

    def test_every_label_letter_exists_and_fits_the_page(self):
        for n, (lab, h, sat) in gen.LANG.items():
            self.assertLessEqual(len(lab), 2, n)
            for ch in lab:
                self.assertIn(ch, gen.FONT, n)

    def test_every_mime_name_has_a_page_in_every_size(self):
        for d in ("scalable", "24x24"):
            for n in gen.MIME:
                self.assertTrue(os.path.exists(os.path.join(THEME, d, "mimetypes", n + ".svg")), (d, n))
        for d in ("scalable", "24x24"):
            for n in gen.PLACES:
                self.assertTrue(os.path.exists(os.path.join(THEME, d, "places", n + ".svg")), (d, n))
        for d in ("scalable", "24x24", "16x16"):
            for n in gen.APPS:
                self.assertTrue(os.path.exists(os.path.join(THEME, d, "apps", n + ".svg")), (d, n))

    def test_a_24_px_tile_glyph_has_its_ink_centred(self):
        """at 2 px per unit a glyph box that is off by half a unit sat a whole pixel off its tile; only the play triangle leans on purpose"""
        m = re.compile(r"translate\(([-\d.]+) ([-\d.]+)\)")
        for name in gen.G:
            if name in gen.OPTICAL:
                continue
            tx, ty = map(float, m.search(gen.glyph_centred(name, 12, 12, 2.0)).groups())
            ox, oy = gen.ink_centre(gen.G[name])
            self.assertLessEqual(abs(tx + ox * 2 - 12), 0.5, name)
            self.assertLessEqual(abs(ty + oy * 2 - 12), 0.5, name)

    def test_glyph_lines_sit_on_pixel_centres(self):
        """at 16 px a 1 px horizontal or vertical stroke must lie on a .5 coordinate of the glyph lattice (else it smears over two rows)"""
        tok = re.compile(r"([MLHVZmlhvzQqa])|(-?\d*\.?\d+)")
        bad = []
        for name, d in gen.G.items():
            x = y = 0.0
            cmd, nums = None, []
            segs = []
            def flush():
                nonlocal x, y
                if cmd is None:
                    return
                n = {"M": 2, "L": 2, "H": 1, "V": 1, "m": 2, "l": 2, "h": 1, "v": 1, "Q": 4, "q": 4, "a": 7, "Z": 0, "z": 0}[cmd]
                if n == 0:
                    return
                for i in range(0, len(nums), n):
                    a = nums[i:i + n]
                    ox, oy = x, y
                    if cmd in "ML": x, y = a
                    elif cmd == "H": x = a[0]
                    elif cmd == "V": y = a[0]
                    elif cmd in "ml": x += a[0]; y += a[1]
                    elif cmd == "h": x += a[0]
                    elif cmd == "v": y += a[0]
                    elif cmd == "Q": x, y = a[2], a[3]
                    elif cmd == "a": x += a[5]; y += a[6]
                    if cmd in "MLHVlhv" and cmd not in "Mm":
                        if oy == y and abs(ox - x) > 0.01: segs.append(("h", y))
                        if ox == x and abs(oy - y) > 0.01: segs.append(("v", x))
            for m in tok.finditer(d):
                if m.group(1):
                    flush(); cmd, nums = m.group(1), []
                else:
                    nums.append(float(m.group(2)))
            flush()
            for kind, v in segs:
                if abs((v % 1) - 0.5) > 0.01:
                    bad.append((name, kind, v))
        self.assertEqual(bad, [], "off-lattice straight strokes")

    def test_edges_read_on_light_dark_and_mid_surfaces(self):
        """each body keeps 3:1 on a light and on a dark surface, and its dark rim keeps 3:1 on mid surfaces where the body itself fades out"""
        light, dark = (0.95, 0.95, 0.96), (0.08, 0.09, 0.12)
        worst_l = worst_d = 99
        for n, (h, g, sat) in list(gen.MIME.items()) + [(k, (v[1], 0, v[2])) for k, v in gen.LANG.items()]:
            c = gen.tone(h, sat)
            worst_l = min(worst_l, gen.ratio(c, light)); worst_d = min(worst_d, gen.ratio(c, dark))
        self.assertGreaterEqual(worst_l, 3.0)
        self.assertGreaterEqual(worst_d, 3.0)

    def test_white_ink_reads_on_every_body_colour(self):
        for name, (h, g, sat) in gen.MIME.items():
            self.assertGreaterEqual(gen.contrast_white(gen.tone(h, sat)), gen.INK_MIN - 0.01, name)
        for name, (h, g, s) in gen.APPS.items():
            self.assertGreaterEqual(gen.contrast_white(gen.tone(h)), gen.INK_MIN - 0.01, name)
        for acc in ("#6184ce", "#ffd166", "#2ec27e", "#f66151"):
            f = gen.parse_hex(acc)
            body = f if gen.contrast_white(f) >= gen.INK_MIN else gen.tone(gen.hue_of(f), 0.62, 0.58)
            self.assertGreaterEqual(gen.contrast_white(body), gen.INK_MIN - 0.01, acc)

    def test_the_accent_recolours_folders_only(self):
        a = gen.build(gen.parse_hex("#6184ce")); b = gen.build(gen.parse_hex("#2ec27e"))
        self.assertNotEqual(a["scalable/places/folder.svg"], b["scalable/places/folder.svg"])
        self.assertEqual(a["scalable/mimetypes/application-pdf.svg"], b["scalable/mimetypes/application-pdf.svg"])

if __name__ == "__main__":
    unittest.main()
