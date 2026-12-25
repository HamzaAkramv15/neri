English · [Русский](ICON-THEME.ru.md)

# The Neri icon theme

Neri draws its own icons for files, folders, places, drives and apps: the freedesktop theme `Neri`, installed into
`~/.local/share/icons/Neri` by `install.sh` (step "Neri icons"), so Files, the launcher, the dock, the viewer and GTK and Qt programs
read it like any other theme. Orbit uses it by default; `hybrid` and `pixel` keep the system's icons (or the pixel ones); Settings > Look > icons
lists it first, `neri icons Neri` sets it (and `neri icons` lists it first). Files draws places and files from it whenever the look's icon set is
Neri: the exact icon of the file's MIME type, then the generic one of its kind, then its own drawing.

## What is in it

About 530 names in four contexts (`places`, `mimetypes`, `devices`, `apps`) plus a few emblems: the standard folders (home, desktop, documents,
downloads, music, pictures, videos, remote, cloud, locked, open), trash (empty and full), drives (disk, USB, optical, phone, camera), the file types
by MIME (text, documents, sheets, slides, PDF, pictures, vectors, audio, video, archives, packages, config, scripts, programs, fonts, disk images,
torrents, books, calendar, contacts, keys, 3D, databases, mail, unknown), the app categories and the apps Neri ships. Source code, archives and
config formats carry a two-letter label (PY, RS, JS, C+, GZ, 7Z, YM...) in the Neri letter grid, so a folder full of files can be read at a glance.
Programs of other makers keep their own icon; anything missing falls back to Adwaita and hicolor.

## Style

A file is a rounded page with a soft top light, a darker inner rim, a lighter folded corner and a white one-pixel line glyph or label. The body
colour of each category is the lightest colour of its hue that still gives white ink 3.4:1, which also keeps every body at 3:1 or more on both
the light and the dark surfaces; the dark rim keeps the shape on mid and busy wallpapers. Folders use the accent (Settings accent changes redraw
them: the recolor step swaps the folder colours in the installed copy, `.accent` remembers which accent the files were drawn with), apps are
squircle tiles with a bigger glyph, drives and trash are neutral. The pixel look keeps its pixel icons.

## Sizes

Three drawings of every icon: `scalable/` (16 unit grid, edges and 1 unit lines on pixels, so 16, 32, 48 and 64 px are crisp), `24x24/` (its
own grid, glyph strokes 2 px) and `16x16/` for apps (a 14 px tile with a 6 px glyph; the scalable app tile has a bigger glyph). 20 px and the
fractional scales use the 24 px drawing scaled down. The `MimeTypes` and `Emblems` directories carry no `Context` key on purpose: the lookup
does not use it, and programs built against an older neri-px skip directories whose context they do not list.

## Making it

`python3 tools/icon-theme/gen.py OUTDIR [--accent #rrggbb]` writes the theme; `config/icons/Neri` is its output with the default accent and
`tools/icon-theme/test_gen.py` (in `tools/check.sh`) checks that the committed files are the generator's output, that every name the apps ask
for exists in every size, that glyph lines sit on pixel centres, the ink and edge contrast, and the labels. Sheets and 4x zooms (16, 20, 24, 32 px
= scales 1.0 to 2.0, on dark, light, mid and a busy background) come from `cargo run -p neri-px --example icon_sheet` with the shell's own SVG
renderer. Licences: `tools/icon-theme/LICENSES.md`.
