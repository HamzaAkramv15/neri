English · [Русский](SHAPES-CHECKLIST.ru.md)

# Shape and icon checklist

Every surface, whether `tools/shapes-scan.sh` is clean on it and whether a person looked at it at 3x to 4x (date). A box is ticked as looked only after really looking. "Not yet" means the scan is clean but nobody has looked; the scan only sees stair edges and uneven corners, not a square frame inside a round card.

| Surface | Scan | Looked at (4x) | Notes |
|---|---|---|---|
| Bar (every look: hug, float, split, pills, notch, island, left/right rails) | clean | not yet at 4x (only the wifi glyph, 2026-12-26) | status ring wifi is a pixel glyph by design (allow-list) |
| Bar module: wifi / network | clean | 4x 2026-12-26 | pixel glyph in an antialiased ring |
| Bar modules: bluetooth, volume, battery, clock, workspaces, tray, power, caffeine, tasks, notch/island | clean | 4x 2026-12-26 (module sheet, shapes sheet, pills, notch, island hang) | FOUND: icon containers (circle, ring) of Wi-Fi and sound overlapped by 2 px (the bar gap was smaller than the container overhang); fixed in `panel_look::container_gap`. Workspace dot is a true 11 px circle, power circle centred, battery and caffeine centred |
| Dock (Orbit) | clean | 3x 2026-12-26 | fake app icons of the sample have dark square backing (sample data); running dots fine |
| Tooltips (battery, net, profile) | clean | 3x 2026-12-26 | FOUND: soft shadow cut at the surface edge = dark square corners; fixed in popkit::plate_of |
| Tray popup | clean | 3x 2026-12-26 | same shadow cut, fixed |
| OSD (sound, brightness, curtain) | clean | 3x 2026-12-26 | good |
| Notification (progress card) | clean | 3x 2026-12-26; countdown bar 6x | FOUND and fixed: the countdown bar started inside the corner arc with a square end; it now starts after the arc and has round caps |
| Boxed calendar widget | clean | 4x 2026-12-26 | FOUND: square frame poked out of the rounded card; fixed (rounded caption frame) |
| Weather widget, other widgets | clean | weather 2x 2026-12-26 |  |
| Wallpaper card (hybrid) | clean | code read | FOUND: hard stair corners; fixed (antialiased round_mask) |
| Lock and login screens | clean (jellyfish art is pixel by design) | 4x 2026-12-26 (lock Orbit, all states; the login greeter and its settings page NOT looked at) | field, key chips, avatar circle and the arrow disc are round and mirrored; the arrow disc sits 1 px closer to the right cap than to the top (left as is) |
| Settings (all pages) | clean | 4x 2026-12-26 (Bluetooth, Bar modules; window corners, toggles, sidebar icons) | window corners and toggles are round and symmetric; the sidebar gear is a pixel icon by design. The other pages were looked at at 1x only |
| Menus, launcher, clipboard, power, popups (control, media, sound, net, bt, calendar, weather) | clean | 4x 2026-12-26 (control, media, weather, tray, calendar, launcher, clipboard, power) | FOUND and fixed: media and weather popup headers hung 4 px above the title line; the control-centre wallpaper banner and the clipboard picture thumbnails had square corners on round plates (new `Canvas::round_photo`); the calendar today mark was an oval, now a circle; the tray attention dot was a square |
| Cursors | not scanned (they are not in the shot targets) | 10x 2026-12-26 (the installed sage theme, 24 px, dumped with a script) | smooth and symmetric; `copy` and `context-menu` have no badge (plain arrow): a theme gap, not a shape defect |
| Games hub | clean | 6x 2026-12-26 (library) | FOUND and fixed: the key hint arrows were lumpy font arrows, now line icons; cover, badges and key caps are round. Perf, detail and couch pages not looked at |
| First-run wizard pages | clean | 4x 2026-12-26 (bar, modules, hello) | FOUND and fixed: the bar, style and module miniatures had square strips and chips poking out of their round ground. The other pages were looked at at 1x only |
| Colour picker (colour:orbit, -oklch, -low) | clean | 8x 2026-12-26 | round knobs are concentric, the square and strips end in clean arcs: good |
| Hybrid look | clean | 1x 2026-12-26 (control, calendar) | the pixel notch look is square-edged by design; the rounded fixes above branch on the flat looks only. Surfaces were mostly looked at in Orbit |
| Windows: title bars, taskbar, switcher (desk mode) | clean | 8x 2026-12-26 | FOUND and fixed: the minimise dash hung 2.5 px above the middle of the maximise square. Taskbar, switcher, title corners are round and symmetric |
| Icons: line icon audit (cargo run -p neri-px --example icon_audit) | centring 0 off, span 0, strokes 0 straddling | numbers 2026-12-26 | soft counts are curves by nature |
| File tiles and icons in neri-files (hand-drawn bitmaps) | n/a | code read 2026-12-26 | FOUND: PAGE bitmap 13 cells wide in a 16 grid (centre off by half a cell); needs a fix in ~/neri-modules/neri-files |
| SVG icon theme config/icons/Neri (71 apps, 16 and 24 px) | n/a | 16x rendering measured 2026-12-26 | FOUND and fixed: 19 glyphs at 24 px sat 1 px off the tile centre (generator centres the ink now, play stays leaning by design); plates are centred at both sizes; 16 px glyphs are within half a pixel by the hinted lattice. Stroke weight is the same 1 unit everywhere |
| Pixel icons (`cv.icon`, 7x7 cells) | n/a | grid read 2026-12-26 | FOUND and fixed: grid, menu, redo were off by a whole cell. 16 more have an even ink size (6 cells) so they cannot be centred in 7 without a redraw (copy, check, folder, term, sticky, cloudsun, bt, temp, ram, music, about, camera...); left, listed here |
