# 0002 The shell and the apps draw with their own pixel renderer

[Русская версия](0002-own-pixel-renderer.ru.md)
Status: accepted
Date: 2026-11-30 (written down; the choice dates from the start of the project)

## Context
Neri wants one look (pixel art, one accent) on the bar, the popups, the lock screen and every app, and a desktop light enough to forget:
an idle shell around 10 MB with a handful of wakeups a second. GTK and Qt each bring their own look, their own theming rules, a large
runtime and their own idea of accessibility and right-to-left text.

## Decision
`neri-px` is a small drawing library (canvas, fonts, icons, an immediate-mode `Ui`, themes, text shaping, wheel handling). The shell, the
login screen and the apps (`neri-files`, `neri-view`, `neri-play`, `neri-shot`, `neri-minnow`) are layer-shell or xdg windows that draw
into a buffer with it. No GUI toolkit is linked.

## Consequences
- One look is a property of the code, not of a theme file: a change in `neri-px` changes every program (pictures in `tools/golden.txt` show it).
- Everything a toolkit gives for free has to be built here: the accessibility tree (AT-SPI through AccessKit), right-to-left mirroring,
  text input, scrolling feel. These are planned work (D4), not optional extras.
- Apps stay small and start fast; the cost is paid once, in the library.
- Programs written with a toolkit look foreign next to Neri; `neri recolor` colours the common ones (terminals, editors, GTK, Qt).
