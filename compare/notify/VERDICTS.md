# Notification family, Orbit look (job J5, branch notify-orbit, worktree ~/yami-notify)

Pictures: notif-video-vs-ours.png (video preview card | ours), strip-*-30fps.png (frames every 33 ms: toast, OSD, power menu, island note;
close strips for OSD and power), zoom/*-4x.png (4x nearest crops at scales 1.0, 1.25, 1.5, 2.0, looked at: icon holders, rings, tracks and
text sit on whole pixels, glyphs centred in their holders). Golden pictures: shot targets `notif:orbit*`, `osd:orbit*`, `power:orbit*`,
`lock:orbit*`, `popup:orbit-cal-groups`, `bar:orbit-island-*`. Only the Orbit look changed; hybrid, pixel and plain draw as before.

Shared pieces: shell/src/orbitkit.rs (plate from tokens with the per-surface radius/alpha/border/shadow/blur choices, icon holder, 6 px track,
text action, ghost icon button, one centring rule, equal cells, motion builder; unit tests for centring and equal gaps), shell/src/toast.rs,
osd.rs. Motion: `Reveal::Side` added to the shared motion module (with a test); OSD uses Pop, power menu Window, toasts Side, wrong-password
shake is `motion::shake_dx` (lock, auth dialog; greeter has the same numbers locally because it is pinned to px 3.3.1).

| surface | verdict |
|---|---|
| notification card anatomy | shown (partly): the video's preview card (Settings > Notifications) has a bold title, body clamped with an ellipsis, accent text actions ("Open", "Answer") without a border, and a "Show all" expander. Match: text actions, clamp, glass plate, soft border. Not shown, derived from the spec C5 and the card rules: icon box 32 + app name 9 + time 8, ghost snooze/close, image 84x64, 6 px progress track, 2 px time line. Differences: no bold face exists in the shell fonts, so the title is the brighter ink; body shows up to 4 lines (old behaviour) instead of 3, and there is no "Show all" expander (new function, not added) |
| toast stack, size, gaps, margin | not shown: derived from spec C5 numbers (352 wide, pad 12x10, radius 16, gap 8, margin 12 for the shadow); corners follow notifPos |
| toast motion | not shown: derived from C5 (240 in, 5 s hold, 240 out) through the shared Side reveal (fade + 24 px slide from the edge); reduce motion = instant |
| copied cards | not shown: they are toasts (`copied_note`), same card |
| notification centre cards and groups | not shown: derived from the toast card (compact 26 px icon box, card tier fill, soft border, focus ring 2 px). The calendar popup around them is J4's and untouched |
| island / notch | not shown (the video has no island): derived from the bar plate rules; pill = card tier capsule, line glyphs, 6 px track inside the OSD content; expansion keeps the existing OutBack width motion on the motion tokens |
| OSD (volume, brightness, layout, screen cover) | shown (volume OSD only as a hint in the video at 0:35, spec C11): 200 x 34 capsule, 28 px round tile, label 11, 6 px track, value 11; the same content drawn in the island pill. Mic / caps-lock OSDs: not shown: same content model |
| power menu | not shown (spec C11 from code): five cards in a row, 36 px round holder, icon 20, label, key and number hint, live uptime in the header, armed card turns red (the existing two-press safety stays; the spec's 5 s countdown is not added), radius is the token large radius (16, not the spec's 14, which is off the scale) |
| lock screen | not shown in the video: design kept, only card, avatar disc, layout chip, token spacing, shared shake added |
| login greeter | not shown: same card as the lock screen, drawn with px 3.3.1 APIs only (the greeter pins that tag; it follows the smooth looks, Orbit included). Branch notify-orbit in ~/neri-greet, nothing installed |
| polkit / auth dialog | not shown: derived from the popup plate, header and field rules; Orbit size 446 x 284 |
