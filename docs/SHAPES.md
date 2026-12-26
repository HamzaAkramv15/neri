English · [Русский](SHAPES.ru.md)

# How to draw round things and icons

One rounded shape serves the whole desktop: `neri_px::shape` (signed distance, one pixel of coverage, centred on the box, so a d x d box with radius d/2 is a true circle for odd and even d).

- Fill, border and top highlight of a plate: `cv.plate(r, rad, &Coat::fill(c).with_border(b, 1).with_highlight(h))`. Fill and border are blended once.
- Only a fill: `cv.rounded(r, rad, c)`; only a ring: `cv.round_ring(r, rad, bw, c)`; shell helpers `widgetpanel::round_fill`, `round_ring`, `round_plate`.
- A highlight on a plate drawn elsewhere: `cv.highlight(r, rad, bw, c)`.
- A picture (wallpaper banner, thumbnail, miniature) on a round plate: `cv.round_photo(r, rad, |cv| ...)`, or `cv.keep_corners(r, rad)` before and `cv.restore_corners(keep)` after drawing when a closure does not fit. The corners are mixed back by the same distance as every plate, at any canvas scale, so the picture ends in the plate's arc instead of a square corner.
- Shadows: `shape::soft_shadow`, `shape::hard_shadow`. Blur under the shape: `cv.blur_round(r, rad)` (the mask comes from the same distance).
- Discs and dots: `cv.rounded(R::new(x, y, d, d), d / 2, c)`.
- Icons: `cv.icon_st(name, cell, size, c, St::FULL)` centres the glyph by its ink at every size; glyphs that are centred by weight are listed in `vicon::OPTICAL`. Straight strokes on x.5, dots radius 0.9 or 1.2. Check with `cargo run -p neri-px --example icon_audit`.

- A picture clipped to a rounded card (photo, thumbnail, cover): `cv.image_rrect(&img, r, rad, 1.0)`; for a picture bigger than its window `cv.image_rrect_in(&img, picture_rect, window, rad, 1.0)`. Same edge as `cv.rounded`.
- Symbols the sans lacks (arrows, √ ≤ ≥ ≠ ≈ ∞ ✓ ✕ ⌫) are drawn by `neri_px::symbols` from `sd_capsule` strokes in smooth looks; `SYMBOLS_PNG=out.png cargo test -p neri-px symbol_sheet` writes a sheet.

Do not write a private distance function, row-by-row span fills or a second ring/shadow routine: `tools/shapes.sh` (in `tools/check.sh`) counts them and the count may only fall. The pixel panel style keeps its stair shapes on purpose (`widgetpanel::hard_*`).

Fixing a finding of `tools/shapes-scan.sh` (it prints the picture, the coordinates and a 4x crop): find which routine drew that edge, replace it by `cv.plate` / `cv.rounded` / `cv.round_ring` / `cv.highlight`, run the script again; the total may only fall (`--update` records it).

The shape scan (`tools/shapes-scan.sh`, by hand or in the gate) renders without text in several looks and also checks the alpha silhouette of every surface for four mirror corners; `tools/shapescan.py --selftest` proves the detectors still see a hard-edged disc and an uneven corner. A finding that is right by design (a pixel-art glyph, a card with a tail) goes into `tools/shapescan-allow.txt` with a reason, after looking at its 4x crop. `tools/shapes.sh` skips a line that carries `// shape-ok: reason` (a glyph painter that is not a rounded box: the moon's crescent, a progress arc). Distance functions for glyphs: `shape::sd_circle`, `shape::sd_capsule`. The surfaces and what has been looked at: docs/SHAPES-CHECKLIST.md.
