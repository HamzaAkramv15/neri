# Motion sweep: every surface, one language

English · [Русский](MOTION-SWEEP.ru.md)

Every animation of the Orbit look draws from the tokens of `neri_px::motion` (`shell/px/src/motion.rs`): `FAST` 140 ms, `NORMAL` 240 ms, `FOLLOW_MS` 80 ms for a hover fill, `PAGE_SLIDE` 12 px, `STAGGER_MS` 24 ms. The person's speed, the per-group multiplier and the spring setting apply to all of them; with animations off, reduce motion or lite mode every duration is 0 and the final picture is drawn at once. The first picture of anything (a popup that has just opened, a list that has just opened) is the finished one: only a change you can see happening is animated. The code is `shell/src/listfx.rs` (clocks and lists) and the pure functions `Motion::page_dir`, `row`, `stagger`, `glide`.

| Surface | Motion | Token / group | Added |
|---|---|---|---|
| Calendar popup, month change | the new month slides in from the side you are going to and fades from 55 % | `page_dir`, fast, Tab | new |
| Notch card, tab change | same page motion (was 26 px / own ease) | `page_dir`, fast, Tab | rebuilt on the tokens |
| Settings page change | page fade and 4 px rise; now follows the spring and group settings | `page`, fast, Tab | speed settings |
| Tab rows and segmented switches (notch card, popups, Orbits/List) | the accent capsule glides to the new cell, the label ink changes as it passes | `glide`, fast, Tab | new |
| Notification centre, bar notch notifications | a removed, snoozed, muted or cleared row fades out and its place closes; a new row opens its place, then fades up | `row`, fast, Element ("notifs") | new |
| Launcher results | rows come in one after another when it opens; a new result fades up; the chosen-row plate glides | `stagger`, `FOLLOW_MS` | new |
| Clipboard rows | same as the launcher | `stagger`, `FOLLOW_MS` | new |
| Workspaces in the bar (orbs, dots, numbers, circles) | the active orb or pill grows and the colour moves with it; the number marker glides | `tween` over fast, Panel | new (marker, colour) |
| Dock icons | an icon glides to its slot, a new one grows from 60 % and fades in | `glide`, `row`, fast, Hover | new |
| Taskbar entries (desk mode) | glide to the cell, new entry fades in, active and hover fills follow | `glide`, `row`, `FOLLOW_MS` | new |
| Desktop widgets | pop up into place from below (was an ad-hoc dissolve) | `Reveal::Pop`, widgets group | token |
| Widget arrange mode | frame and handles fade in and out, handles grow from half size | `glide`, fast, Panel | new |
| Dimming behind windows, widget grid | fade over the window token (was the old dissolve timing) | `Reveal::Fade` | token |
| Lock screen | the clock comes up, the card follows 3 rows of stagger later; the right password fades both out and the wallpaper's veil and scan lines with them over the normal token, so the last lock frame is the bare wallpaper; then the screen opens and the bar, dock and widgets fade in over the same wallpaper (it does not fade in again; tick guard 150 ms). Ctrl+Space shows or hides the typed password | `reveal`, `stagger`, `normal`, `intro` | new |
| Hover fills (popup rows, chips, ring buttons) | one timing: `FOLLOW_MS` for fills, fast for grow | `fill_ms`, `hover_ms` | one shared follower |
| Wallpaper deck (Orbit) | cards rise one after another from the front card outwards, on the deck spring; the hand glides to the chosen card; a card without its picture breathes | `stagger`, `deck_rise`, windows group | new |
| Wallpaper change (Orbit) | the old picture cross-fades into the new over the window token, one picture per frame, no dither | `slow`, `ease_out_cubic`, windows group | new |
| First-run wizard page (Orbit) | the page slides in from the side the person goes to | `page_dir`, fast, Tab | new |
| Login screen | lives in the neri-greet repository (it already dissolves in and out and shakes); not changed here | | not in this tree |

Strips (look at them, they are the test): `tools/motion-strip.py cal-month | cal-month-back | centre-gone | launcher-open | clip-open | lock-open | lock-leave OUT.png`.
