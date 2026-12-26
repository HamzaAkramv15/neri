English · [Русский](ICONS.ru.md)

# Line icons

The line icon set is Neri's own: about 160 glyphs drawn for this project as compact vector data, 1.5 px stroke at 16 px with round caps and round joins. The Orbit look uses it; the `hybrid` look keeps the pixel icons, which stay a style of their own. Nothing in it is copied from another icon set. The data is `shell/px/src/lineicons.txt` (about 12 KB, one line per glyph), the drawing code is `shell/px/src/vicon.rs`.

## The style setting

`iconStyle` is `""` (follow the look: line for Orbit and plain, pixel for the others), `line` or `pixel`; settings → look and settings → bar have the same button. `normal`, the old name of the smooth vector icons, is read as `line`. A glyph that the line set lacks is drawn as the pixel glyph, so a missing line glyph never leaves a hole.

## Centring and the audit

Every glyph is moved by whole pixels so that its ink box sits in the middle of its box at the size it is drawn (strokes are snapped glyph by glyph and size by size, and at 18 or 20 px that used to put a glyph a pixel off). Half a pixel is left alone: an odd ink width in an even box cannot do better. A few glyphs are centred by weight, not by box (the play triangle, the pointer, a speaker with fewer waves, the memory stick, the window-shade bar); their offset is the table `vicon::OPTICAL`, with the reason beside each. Straight strokes sit on pixel centres (x.5), dots have two radii (0.9 and 1.2). `cargo run --release -p neri-px --example icon_audit` renders every glyph at 14, 16, 18, 20, 22, 24, 28, 32 and 48 px and prints the offenders; `... -- sheet OUT.png SIZE ZOOM [names]` writes the enlarged grid for looking at.

## Designs of the bar

The bar's modules can draw the same glyphs in nine designs (`barIconStyle` for the whole bar, `barIconStyles` for one module; settings → bar → look shows each design with the bar's own Wi-Fi, sound, Bluetooth and bell glyphs): `line` (1.5 px stroke), `bold` (2 px), `filled` (solid shapes, open strokes cut through them), `capsule` (a small line glyph inside a ring), `badge` (the glyph cut out of a solid disc), `tile` (cut out of a rounded square), `tinted` (a medium stroke, a colour for each kind of glyph on dark plates), `dot` (a smaller glyph with a status dot at its corner) and `pixel` (the 7x7 bitmaps). Levels (Wi-Fi bars, sound waves, battery charge) show in every design. Every design draws in the ink the module chose, so the 3:1 floor of icons holds unchanged. Icon by icon: `barIconStyles` picks the design of a single icon, so Wi-Fi can come from one design and Bluetooth from another; settings → bar → look shows every icon in every design, and "save as my pack" keeps the mix as a JSON file in `~/.config/neri/iconpacks` (send it to a friend, or drop theirs into the folder). `iconStyle` keeps its meaning for the panels and is what the bar follows when no design is chosen.

## How a glyph is drawn

Each line of the data is `name,alias,alias ops`, and the ops are separated by `;`. The grid is 16 units; strokes are centred on `x.5`, so at 16 px a line is one solid pixel row with a soft quarter on each side.

- `l x y x y ...`: an open polyline (stroke, round caps and joins).
- `g x y x y ...`: a closed polygon outline.
- `c cx cy r`: a ring; `d cx cy r`: a filled dot.
- `a cx cy r a0 a1`: an arc in degrees, clockwise from 3 o'clock.
- `r x y w h rad`: a rounded-rectangle outline; `f x y w h rad`: a filled rounded rectangle.

The raster is the distance to the shapes, so edges are smooth at any size. A coordinate that is a multiple of 0.5 is snapped at the size being drawn (to a pixel centre, or to a pixel edge from 19 px on, when the stroke is two pixels wide); any other coordinate stays where it is. The stroke is 1.5 units of 16 and never thinner than 1.2 px, so 12 px icons keep a line. Everything is computed in device pixels, so a fractional scale (1.25, 1.5) draws a crisp 15, 17 or 21 px icon and not a stretched one. Glyphs keep half a unit of room inside the square.

## Using it

`Canvas::icon_px(name, x, y, size, colour)` draws any size in px; `Canvas::icon(name, x, y, cell, colour)` keeps its old meaning (a 7 x 7 cell glyph, `7 * cell` px). In the line style both ask the line set first and fall back to the pixel glyph. Colours come from the roles: `Roles::icon()` (secondary text, quiet icons) and `Roles::icon_active()` (accent) and `Roles::icon_ink(colour)` lift any colour until it has 3:1 on both grounds. The roles already give text 10:1, secondary text 5:1 and the accent 4.6:1, so an icon in a role colour is always above the 3:1 floor on bright, dark and busy wallpapers (the plates under the icons keep their backing, see `Theme::scrim_for`).

## The glyphs

- **Controls, arrows and files:** `plus`; `min`, `minus`; `close`, `x`; `check`; `max`; `restore`; `menu`; `dots`, `overflow`; `drag`, `drag-handle`; `search`; `gear`, `settings`; `left`, `chevron-left`; `right`, `chevron-right`; `up`, `chevron-up`; `down`, `chevron-down`; `arrow-left`; `arrow-right`; `arrow-up`; `arrow-down`; `arrow`; `external`; `send`; `stop`; `copy`; `trash`; `pin`; `star`; `eye`; `eye-off`; `edit`, `pen`; `refresh`; `file`; `folder`; `image`; `clipboard`; `link`; `code`; `braces`.
- **Windows and tools:** `float`; `tile`; `top`; `shade`; `window`; `screen`, `monitor`; `sticky`; `term`; `rect`; `fit`; `full`; `crop`; `one`; `zoomin`; `zoomout`; `rotl`; `rotr`; `fliph`; `redo`; `save`; `slides`; `keys`, `keyboard`; `cursor`; `mosaic`; `marker`; `count`; `text`; `calc`; `qr`; `grid`; `layout`, `panel`.
- **Status, system and weather:** `power`; `reboot`, `restart`; `moon`, `sleep`; `exit`, `logout`; `lock`; `unlock`; `user`; `bolt`, `zap`, `run`; `leaf`; `drop`; `sun`; `brightness`; `coffee`; `clock`; `cal`, `calendar`; `timer`, `pomodoro`; `alarm`; `about`, `info`; `warning`; `error`; `success`; `chart`, `activity`; `gauge`; `bars`.
- **Network, sound and media:** `wifi`; `wifi-off`; `bt`, `bluetooth`; `net`; `lan`; `cloud`; `cloudsun`; `rain`; `snow`; `storm`; `fog`; `speaker`, `volume-high`; `volume-mid`; `volume-low`; `mute`, `volume-mute`; `mic`; `mic-off`; `bell`; `bell-off`, `bellx`, `dnd`; `music`; `play`; `pause`; `next`; `prev`; `shuffle`; `repeat`; `lyrics`; `equaliser`, `equalizer`; `cover`, `disc`; `play-disc`; `camera`; `video`.
- **Hardware, apps and the rest:** `cpu`; `gpu`, `chip`; `ram`; `temp`, `thermometer`; `disk`; `network`, `globe`; `notes`; `tasks`; `mouse-pointer`; `translate`; `palette`; `wallpaper`; `home`; `heart`; `history`; `download`; `upload`; `filter`; `tag`; `shield`; `key`; `usb`; `print`; `battery`; `battery-charging`; `minus-circle`; `plus-circle`; `flag`; `bookmark`; `mail`; `chat`; `phone`; `target`; `sliders`; `sparkle`.

Every pixel glyph has a line glyph now, so the list of names that fall back to pixels is empty (`PIXEL_ONLY` in `vicon.rs`, checked by a test that also finds every icon name that the source asks for). A name that neither table has draws nothing.

## States and motion

A glyph can be drawn in a state: `St { level, swing }` (`vicon::coverage_st`, `Canvas::icon_st`). `level` (0..1) shows the volume waves of `speaker` / `volume-mid`, the bars of `wifi` (the dot stays) and the fill of `battery`; `swing` turns the glyph about its top, in degrees (the bell). The shell moves these only through the shared motion module: `Motion::level` glides a level in the fast token (140 ms, out-cubic) and `Motion::ring` is the bell's damped swing (540 ms of key frames, 14, -11, 8, -5, 2, 0 degrees); both are 0 ms with reduce motion on and follow the speed setting (`shell/src/iconmotion.rs` keeps the per-icon state). The bar's volume glyph glides its waves when the volume changes and the bell rings when a notification arrives. Hover and press scale of icon buttons is `Motion::button_scale` (1.08, 0.88), as for every button.

## Centring

One helper places every icon: `vicon::centre(outer, inner)` (an odd leftover pixel goes right and down). `Canvas::icon_in`, `Canvas::icon_st` and the bar's ring buttons use it, so an icon is at the same integer pixel in a ring, a tile or a list row. Glyphs are drawn with the ink centred in the 16 grid (tested at 16, 20, 24 and 32 px; `shade` and `volume-low` are the two listed exceptions, on purpose).

## Surfaces

| Surface | Glyphs |
| --- | --- |
| Bar | clock, cal, wifi, wifi-off, lan, bt, speaker, volume-mid, volume-low, mute, mic, mic-off, bell, bell-off, battery, battery-charging, chevron-right, overflow, keys, brightness |
| Control Center | wifi, bt, mic, bell-off, brightness, speaker, mute, moon, coffee, gear, chevron-right, home, cal, activity, power, sleep, reboot, timer, lock, logout |
| Settings sidebar | grid (Overview), activity (System), palette (Appearance), layout (Panel), play-disc (Media Player), bell, keys, screen (Displays), mouse-pointer, wallpaper, braces (Widgets), zap (Animations), translate (Language), about, gear |
| Notifications | bell, bell-off, close, check, image, chat, mail, download, warning, error, success, info |
| Launcher | search, calc, term, folder, file, clipboard, window, gear, power, link, star, history |
| Clipboard | clipboard, image, text, trash, search, copy, pin, eye, close, filter |
| Power menu | lock, sleep, reboot, power, logout, user |
| Widgets | cpu, gpu, ram, temp, disk, network, timer, notes, tasks, sun, cloud, rain, cal, music, bars, download, upload, battery, clock |
| Dock and windows | close, min, max, restore, float, tile, pin, plus, menu, dots, term, folder |
| Media | prev, play, pause, next, shuffle, repeat, lyrics, equaliser, cover, speaker, music |

A test (`every_surface_has_its_glyphs`) keeps the table true. `neri-shell shot icons:scales` draws 48 key glyphs at 14 and 16 px as scales 1.0, 1.25, 1.5 and 2.0 make them (14, 18, 21, 28 and 16, 20, 24, 32 device px), 1:1, for the 4x zoom comparisons in `compare/icons/`.

## Picture and tests

`neri-shell shot icons:line` and `neri-shell shot icons:line-light` draw every glyph at 22, 16, 14 and 12 px, a strip of sizes, and the line style next to the pixel style in the colours of the roles. The tests are in `vicon.rs` (geometry bounds, sizes 12 to 44 including fractional ones, the stroke width, every name resolving) and `tokens.rs` (the 3:1 floor of `icon_ink`).
