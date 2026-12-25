# The Neri icon theme

Neri draws its own icons for files, folders, places, drives and apps: the freedesktop theme `Neri`, installed into
`~/.local/share/icons/Neri` by `install.sh` (step "Neri icons"), so Files, the launcher, the dock, the viewer and GTK and Qt programs
read it like any other theme. Orbit uses it by default; `hybrid` and `pixel` keep the system's icons (or the pixel ones); Settings > Look > icons
lists it first, `neri icons` can set it.

## What is in it

About 500 names in four contexts (`places`, `mimetypes`, `devices`, `apps`) plus a few emblems: the standard folders (home, desktop, documents,
downloads, music, pictures, videos, remote, cloud, locked, open), trash (empty and full), drives (disk, USB, optical, phone, camera), the file types
by MIME (text, documents, sheets, slides, PDF, pictures, vectors, audio, video, archives, packages, code in the common languages, config, scripts,
programs, fonts, disk images, torrents, books, calendar, contacts, keys, 3D, databases, mail, unknown), the app categories and the apps Neri ships.
Programs of other makers keep their own icon; anything missing falls back to Adwaita and hicolor.

## Style

Everything is drawn on a 16 unit grid with one scalable SVG per name, so one unit is one pixel at 16 px and the edges stay on pixels at 32, 48 and 64 px.
A file is a coloured page with a lighter folded corner and a white line glyph (1.5 units, round caps, like `vicon.rs`); the body colour of each
category is lightened only as far as white ink keeps 3.4:1, so the icon reads on dark and light surfaces. Folders and places use the accent (the installer
redraws them in the person's accent), apps are squircle tiles with a bigger glyph, drives are neutral. The pixel look keeps its pixel icons.

## Making it

`python3 tools/icon-theme/gen.py OUTDIR [--accent #rrggbb]` writes the theme; `config/icons/Neri` is its output with the default accent and
`tools/icon-theme/test_gen.py` (in `tools/check.sh`) checks that the committed files are the generator's output, that every name the apps ask
for exists, and the ink contrast. Sheets and 4x zooms at 16, 20, 24 and 32 px (scales 1.0, 1.25, 1.5, 2.0) come from
`cargo run -p neri-px --example icon_sheet` with the shell's own SVG renderer. Licences: `tools/icon-theme/LICENSES.md`.
