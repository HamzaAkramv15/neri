# Dock, search window, clipboard, wallpaper picker in the Orbit look (job J7, branch dock-orbit, worktree ~/yami-dock)

Pictures here: `*-video-vs-ours.png` (video crop | ours, video side is a 720p frame so it is soft), `strips/*-30fps.png` (10 frames, 33 ms apart, read left to
right then down), `zoom/*-{1.0,1.25,1.5,2.0}.png` (4x nearest crops at each scale, looked at: icons, rings, text and the cursor sit on whole pixels).
Everything here applies only to the Orbit look; hybrid, pixel and plain keep their drawing (the golden pictures of all of them did not change).

Shared pieces (extended, not new ad-hoc drawing): `popkit` gained `search` (field with magnifier, slim cursor, optional key hint), `chips` (filter pills
with counts), `keycap`, `list_row` (lifted chosen row, optional accent bar), `kind_tile`; `orbitkit` gained `Rv` and `pivot_y` (one reveal function for
OSD, power, dock, search window, clipboard, wallpapers: Pop or Fade from `neri_px::motion`); `overrides::plate_own` resolves radius, opacity, border,
shadow and blur with the shared who-wins rule for every surface; `Ui::field_text` is the one text-entry code of the pixel field and the Orbit field.
One centring helper (`orbitkit::centre` over `vicon::centre`), token spacing, whole pixels. Unit tests: lights centred (`dock::orbit_tests`), icons
centred and magnified about one centre, tooltip off the plate and inside the surface, search field parts spaced equally (`popkit`).

| surface | verdict |
|---|---|
| Dock plate, tiles, icons | not shown: derived (there is no dock design folder). Sources: the m2 video dock (frosted rounded plate, round-ish tiles, a dot under running apps, a small tooltip with a caret, a separator before the bin) and the Orbit plate tokens (popup glass, xl radius, 1 px glass border, top highlight, soft shadow with 8 px room around the plate) |
| Dock magnification and hover | not shown in the QSUA video: derived from the hover rules (3.3): tile under the pointer 140 ms, icon grows by `dockZoom` in even steps with out-back (`Motion::back`, overshoot 1.1), the one that is left shrinks with out-cubic; wave mode grows the neighbours; speed = global x the dock group's multiplier; reduce motion = instant |
| Running lights | not shown: derived from the m2 dock (a dot per window, up to three) and the bar's active dot rule (the active one wider, in the accent) |
| Apps button and bin | line icons from `vicon` (`grid`, `trash`); not shown, derived from the icon set rule |
| Badges, progress | accent pill with the on-accent ink, 4 px rounded progress track: not shown, derived from the popup tokens |
| Dock tooltip | not shown: the toast plate (Plate::Toast, md radius) with a 3-row caret, as the m2 tooltip |
| Dock open and hide | derived: Pop reveal from the edge it sits on (from below for a bottom dock), 240 ms, close 110 ms fade; a pixel pattern chosen for the group keeps the dissolve |
| Search window (KRunner style) | shown: the KRunner picture in the video folder and the search gif (SPEC section I): magnifier field, group names muted at the left, selected row lighter. Ours: same anatomy; the video's field has a gear and a pin which we do not have functions for, so they are not drawn |
| Search window growth | shown in the gif (list grows downward as results come): 240 ms out-cubic through `Motion::ease` (was a 60 ms exponential); each step within one 67 ms gif frame of the gif |
| Search field open | Pop (alpha, 0.94 -> 1 with out-back, 10 px rise), 240 ms; the gif shows 130-200 ms: within one frame at the fast token. Mode crossfade 280 ms: not applicable (our search has no mode chips) |
| Clipboard | shown (video 0:58-1:00): header tile with the clipboard glyph, title and count, search field with the magnifier, filter chips with counts, two-line rows with a 32 px kind tile, chosen row lifted with the 2 px accent bar at its left, delete on hover. Differences: the video's "Clear" text button is the trash icon button (same two-press confirm); no "Ctrl F" chip because our field is always focused; list rows show 8, the video 5, per the `clipRows` setting |
| Clipboard open | derived from the popup rules: Pop 240 ms (spec: opacity + 12 px rise) |
| Clipboard preview page | not shown: kept as it was (pixel buttons in the Orbit plate); LATER |
| Wallpaper picker | shown (video 0:45-0:55, the carousel): partly. The header (tile with the image glyph, title, folder and count) and the chips (target, order, colours from the wallpaper, folder, file) now sit on a blurred glass plate, the colour strip and the controls row inside it. The fan of cards is the existing hand (kept: its bitmap cards, favourites, search, palette strip): not the video's flat carousel; LATER |
| Wallpaper apply animation | the existing rings and light sweep, smooth rounded rings out of the card in Orbit (was 4 px steps) |
| Per monitor wallpaper | NOT DONE: the wallpaper is one decoded image shared by the bar colours, lock, curtain, widgets and the login screen; a per-output image needs a per-output cache in `wall.rs` and every reader. Needs its own job |
| Title bars of Neri's windows | NOT DONE: `titles.rs` draws the title bars of niri windows (floating only) in the old look; there is no shared helper for Neri's apps yet |

Settings added (each with schema row, default, docs EN and RU, labels in 8 languages' source tables): `dockRadius`, `dockBorder`, `dockShadow`,
`dockAlpha`, `dockBlur`, `clipRadius`, `clipBorder`, `clipShadow`. They follow the shared who-wins mode (`overrideMode` and the four group overrides).

Readability: the plates use the popup glass token; text is `roles.text` (4.5:1 by construction) and `text_sub`; the search window keeps its existing floor
(0.9 with the readability guard, 0.6 without), the clipboard 35 %.
