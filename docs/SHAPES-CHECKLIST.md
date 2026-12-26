English · [Русский](SHAPES-CHECKLIST.ru.md)

# Shape and icon checklist

Every surface, whether `tools/shapes-scan.sh` is clean on it and whether a person looked at it at 3x to 4x (date). A box is ticked as looked only after really looking. "Not yet" means the scan is clean but nobody has looked; the scan only sees stair edges and uneven corners, not a square frame inside a round card.

| Surface | Scan | Looked at (4x) | Notes |
|---|---|---|---|
| Bar (every look: hug, float, split, pills, notch, island, left/right rails) | clean | not yet at 4x (only the wifi glyph, 2026-12-26) | status ring wifi is a pixel glyph by design (allow-list) |
| Bar module: wifi / network | clean | 4x 2026-12-26 | pixel glyph in an antialiased ring |
| Bar modules: bluetooth, volume, battery, clock, workspaces, tray, power, caffeine, tasks, notch/island | clean | not yet |  |
| Dock (Orbit) | clean | 3x 2026-12-26 | fake app icons of the sample have dark square backing (sample data); running dots fine |
| Tooltips (battery, net, profile) | clean | 3x 2026-12-26 | FOUND: soft shadow cut at the surface edge = dark square corners; fixed in popkit::plate_of |
| Tray popup | clean | 3x 2026-12-26 | same shadow cut, fixed |
| OSD (sound, brightness, curtain) | clean | 3x 2026-12-26 | good |
| Notification (progress card) | clean | 3x 2026-12-26 | good |
| Boxed calendar widget | clean | 4x 2026-12-26 | FOUND: square frame poked out of the rounded card; fixed (rounded caption frame) |
| Weather widget, other widgets | clean | weather 2x 2026-12-26 |  |
| Wallpaper card (hybrid) | clean | code read | FOUND: hard stair corners; fixed (antialiased round_mask) |
| Lock and login screens | clean (jellyfish art is pixel by design) | not yet |  |
| Settings (all pages) | clean | not yet |  |
| Menus, launcher, clipboard, power, popups (control, media, sound, net, bt, calendar, weather) | clean | not yet |  |
| Cursors | not scanned (they are not in the shot targets) | not yet |  |
| Games hub | clean | not yet |  |
| Colour picker | not present in the shot targets | n/a |  |
| Windows: title bars, taskbar, switcher (desk mode) | clean | not yet |  |
| Icons: line icon audit (cargo run -p neri-px --example icon_audit) | centring 0 off, span 0, strokes 0 straddling | numbers 2026-12-26 | soft counts are curves by nature |
| File tiles and icons in neri-files (hand-drawn bitmaps) | n/a | code read 2026-12-26 | FOUND: PAGE bitmap 13 cells wide in a 16 grid (centre off by half a cell); needs a fix in ~/neri-modules/neri-files |
