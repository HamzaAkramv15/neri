# 0015 The wallpaper palette engine is its own staged pipeline, apart from the keyboard's

[Русская версия](0015-wallpaper-palette-engine.ru.md)
Status: accepted
Date: 2026-12-23

## Context
The desktop takes its accent, a second colour and a surface tint from the wallpaper. Averaging pixels gives mud, and one big blue sky hides a
small vivid sun. The keyboard has a colour engine too (ADR 0016), but it must follow a screen that changes ten times a second; the wallpaper
engine has to understand one picture well.

## Decision
`shell/src/wallpal.rs` is a pipeline of separate stages, so a bad colour can be traced to the stage that made it:
1. **Decode** the wallpaper itself (never a card thumbnail), upright, aspect kept, at most 384 px on the long side (`LONG_SIDE`).
2. **Extract** by k-means in OKLab, k = 12, seeded farthest-first from the densest colour, near duplicates merged. Each cluster keeps its share
   and its spread (in how many of 8 x 6 regions it appears), so a colour in one corner is not the picture's colour.
3. **Rank** with Material's score (smoothed hue population plus a chroma bonus, constants from material-color-utilities) times a spread factor.
4. **Palette**, one function per mode (setting `wallScheme`): `content` (As in picture: the actual colours), `tonal` (tonal palettes round one
   seed; also the fallback for an unknown key), `vibrant` (the strong colours, richer), `muted` (restrained), `mono` (one hue, almost none).
5. **Theme** receives roles: accent (None when the picture has no colour worth leading with), secondary, and a neutral tint (the seed's hue at a
   whisper of chroma). `visible_crop` can limit the analysis to the part a screen of a given aspect shows.
Nothing in stages 2 to 4 depends on the theme, and stage 5 does not re-read the picture. Only the colour conversions come from `kbdlab`.

## Consequences
- A grey picture gives no accent and no invented colour (tested); the extraction is deterministic and survives noise (tested).
- A small vivid cloud beats a wide dull sky; a corner colour does not outrank one that is everywhere (tested).
- The modes differ in substance, not only in saturation (tested). Each stage can be tested with synthetic pictures; there is a `probe` command.
- Changing a mode means changing one function; the contrast of text on the result is the readability guard's job (ADR 0014), not this one's.
