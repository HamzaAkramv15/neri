# 0016 The keyboard colour follows the screen, the window or the program, through one fading thread

[Русская версия](0016-keyboard-colour-engine.ru.md)
Status: accepted
Date: 2026-12-23

## Context
An RGB keyboard can show where the person is. Averaging a screen gives brown from red and green, a capture tool started for each look costs
CPU (measured in `kbdcap.rs`: `grim` about 55 ms a run, 3.5 % of a core at two looks a second), and a keyboard daemon pays for every write
(about 0.2 ms of CPU). Firmware can reset the LEDs during sleep. Today this works on ASUS laptops only (asusd over D-Bus, no root).

## Decision
The setting `kbdAdaptive` is off by default; nothing is written to the keyboard until it is switched on. `kbdAdaptMode` picks the source:
- `screen`: the whole focused output, with the focused window leading; `window`: only the focused window's region (`kbdgeo.rs` works its place
  out from niri's layout, which gives no position for tiled windows); `program`: a fixed colour per kind of program (`place_of`: terminal green,
  browser blue, game red…), the desktop accent for an unknown one.
- Colour science is pure code in `kbdlab.rs` (OKLab, a palette by chroma-weighted hue, one target, a profile such as accurate, natural, vivid,
  cinematic or subtle, then gamut fit). `kbdAdaptGamma` raises the bytes to a power before sending, because most keyboard LEDs are driven linearly.
- Capture (`kbdcap.rs`) is damage-driven wlr-screencopy in-process, reads about 5000 pixels, keeps nothing, falls back to `grim`.
- One animator thread is the only one that talks to asusd. It fades at 25 steps a second only while a fade runs; a new target starts from the
  colour now; a change under delta E 0.02 is not a fade. A moving picture gets quick fades and one write per look.
- What the person had before (effect, colours, speed) is read first, kept in a file and put back when the option is switched off, also after a
  restart or a crash. On resume the shell forgets what it showed and re-applies the colour (`Msg::Resumed`, `kbdcolor::reapply`).
- Nothing is sampled while the lock screen is up or the keyboard light is off for idleness; the battery and `kbdAdaptRate` slow the looks.

## Consequences
- A still screen costs nothing: no polling beyond a `poll()` with a timeout.
- Only ASUS with `asusctl` is supported; `NERI_NO_KBD` switches it off. Other keyboards are not built.
- The right gamma is found by eye (a probe shows ramps A and B); the code does not guess it.
