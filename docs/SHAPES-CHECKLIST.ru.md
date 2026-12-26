[English](SHAPES-CHECKLIST.md) · Русский

# Список проверки форм и значков

Каждая поверхность: чиста ли она по `tools/shapes-scan.sh` и смотрели ли на неё в увеличении 3x-4x (дата). Отмечено «осмотрено» только после настоящего взгляда. «Ещё нет» значит: скан чист, но никто не смотрел; скан видит только ступени и неровные углы, а не квадратную рамку в круглой карточке.

| Поверхность | Скан | Осмотрено (4x) | Заметки |
|---|---|---|---|
| Bar (every look: hug, float, split, pills, notch, island, left/right rails) | clean | not yet at 4x (only the wifi glyph, 2026-12-26) | кольцо статуса: пиксельный глиф wifi по замыслу (список допусков) |
| Bar module: wifi / network | clean | 4x 2026-12-26 | пиксельный глиф в сглаженном кольце |
| Bar modules: bluetooth, volume, battery, clock, workspaces, tray, power, caffeine, tasks, notch/island | clean | not yet |  |
| Dock (Orbit) | clean | 3x 2026-12-26 | образцы значков в снимке имеют тёмную квадратную подложку (данные образца) |
| Tooltips (battery, net, profile) | clean | 3x 2026-12-26 | НАЙДЕНО: мягкая тень обрезалась краем поверхности, тёмные квадратные углы; исправлено в popkit::plate_of |
| Tray popup | clean | 3x 2026-12-26 | та же обрезанная тень, исправлено |
| OSD (sound, brightness, curtain) | clean | 3x 2026-12-26 | хорошо |
| Notification (progress card) | clean | 3x 2026-12-26 | хорошо |
| Boxed calendar widget | clean | 4x 2026-12-26 | НАЙДЕНО: квадратная рамка торчала из скруглённой карточки; исправлено |
| Weather widget, other widgets | clean | weather 2x 2026-12-26 |  |
| Wallpaper card (hybrid) | clean | code read | НАЙДЕНО: жёсткие ступенчатые углы; исправлено |
| Lock and login screens | clean (jellyfish art is pixel by design) | not yet |  |
| Settings (all pages) | clean | not yet |  |
| Menus, launcher, clipboard, power, popups (control, media, sound, net, bt, calendar, weather) | clean | not yet |  |
| Cursors | not scanned (they are not in the shot targets) | not yet |  |
| Games hub | clean | not yet |  |
| Colour picker | not present in the shot targets | n/a |  |
| Windows: title bars, taskbar, switcher (desk mode) | clean | not yet |  |
| Icons: line icon audit (cargo run -p neri-px --example icon_audit) | centring 0 off, span 0, strokes 0 straddling | numbers 2026-12-26 | soft counts are curves by nature |
| File tiles and icons in neri-files (hand-drawn bitmaps) | n/a | code read 2026-12-26 | НАЙДЕНО: битмап PAGE 13 клеток в сетке 16 (центр сдвинут на полклетки); нужна правка в neri-files |
