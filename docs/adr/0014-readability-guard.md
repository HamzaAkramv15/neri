# 0014 Text stays readable over any wallpaper through one even plate, lifted ink and a measured ratchet

[Русская версия](0014-readability-guard.ru.md)
Status: accepted
Date: 2026-12-23

## Context
Surfaces may be see-through (glass, window and popup opacity are settings) and sit over any wallpaper. Patches of backing behind each block of
text made a see-through panel look stained and ragged (owner, 2026-12-22). Grey secondary text, hints and faint labels fell below 4.5:1 on
bright or busy pictures. The readability lab (K-12) found many failing text runs on the first measurement.

## Decision
The guard (setting `readabilityGuard`) works in three parts, none of which changes an opaque panel:
- **One even plate.** A first pass collects where the text lies; `paint_cards` then paints ONE soft plate under the whole surface, a little inside
  the frame (`CARD_FRAME`, 6 px), never a patch per block. A surface with no text gets no plate. `scrim_alpha` brings the plate density up to
  `SCRIM_FLOOR` (0.80) and is zero where the panel is dense enough already.
- **Lifted ink.** The text roles are raised (`lift_ink`) until they reach 8, 7 and 6:1 (text, dim, faint) against the worst backdrop that still
  shows through the plate: white behind a dark theme, black behind a light one. Accent colours and fills are not touched. The roles keep their order.
- **Widgets on the bare wallpaper.** `wall_needs_backing` samples the picture under the widget and asks for a soft plate when the ink (white on a
  dark wallpaper, black on a light one) would fall below 4.5:1 against the 5th or 95th percentile of the luminance behind it (`widgetAutoPlate`).

`tools/readability.py` is the proof and a ratchet. It renders each surface twice offscreen (with and without text), lays it over a bright, a dark,
a busy and a two-tone wallpaper, each also blurred, and takes the worst WCAG ratio per text run; a run fails below 4.5:1. The per-surface result is
in `tools/readability-baseline.json`: a check fails when a surface gets worse, and `--update` refuses to record something worse. `--low` runs
the same surfaces with glass, popup and window opacity at 30 % (keys get the suffix `@low`).

## Consequences
- Lifting targets 6:1 and above because the lab measures small text from antialiased strokes, which land near 0.8 of the nominal ratio.
- The guard only changes see-through surfaces; the default look is untouched where the panel is dense enough.
- Not everything passes: the baseline records failures that still exist, and the ratchet only stops them from growing. The lab needs numpy and
  Pillow and is skipped (exit 3) without them.
- A new text-carrying surface must be added to `TARGETS` in the lab, or it is not covered.
