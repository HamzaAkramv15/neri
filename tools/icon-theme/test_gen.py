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
    for c, _ in gen.CONTEXTS:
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
                    self.assertEqual(r.get("viewBox"), "0 0 16 16", f)
                    self.assertTrue(r.get("width") and r.get("height"), f)

    def test_index_theme_lists_the_directories_and_inherits_a_fallback(self):
        t = open(os.path.join(THEME, "index.theme")).read()
        self.assertIn("Name=Neri", t)
        self.assertRegex(t, r"Inherits=.*hicolor")
        for c, _ in gen.CONTEXTS:
            self.assertIn(f"[scalable/{c}]", t)
            self.assertTrue(os.listdir(os.path.join(THEME, "scalable", c)))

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
        used = {g for (_, g, _) in gen.MIME.values()} | {g for (_, g, _) in gen.APPS.values()} | {g for g in gen.PLACES.values() if g and g != "OPEN"}
        for g in used:
            self.assertIn(g, gen.G, g)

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
