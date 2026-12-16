# 0011 Keep the command-line helpers (nmcli, pactl, playerctl) until a measurement says otherwise

[Русская версия](0011-keep-the-command-line-helpers.ru.md)
Status: accepted
Date: 2026-12-01

## Context
The plan (FX2) listed replacing `nmcli` with NetworkManager over D-Bus, `pactl subscribe` with a native PipeWire client, and the resident
`playerctl -F` with MPRIS over D-Bus, each "if measured". Measured on the author's machine (the running session, 2026-12-01, idle desktop with a
wallpaper):
- three resident helpers (`playerctl -F`, `pactl subscribe`, `wlsunset`), about 17 MB of resident memory in total and **0 s of CPU in 15 s**;
  they are event-driven and wake only when something changes;
- `nmcli` runs only while the Wi-Fi page is open or an action is taken, never in the background;
- the shell itself: 14.2 MB PSS (19.8 MB RSS) with the wallpaper decoded once on a worker thread and the big decode returned to the system
  (`trim_heap`), inside the 13–15 MB target of the plan.

## Decision
Keep the helpers. A rewrite would add code and a size cost (the shell is at 14.3 of 15 MiB) to remove processes that cost nothing at idle.
Their real weakness, parsing text in the user's language, is already handled: `LC_ALL=C` and JSON output for `pactl`, terse `nmcli -t`
fields, and a test for a line that is not understood. Revisit when a measurement shows a cost (battery, or a helper missing on a distribution).

## Consequences
- `doctor` keeps listing the helpers as optional programs with the feature each one gives.
- The start time of the shell is recorded at every start (`~/.cache/neri/startup-ms`, included in the problem report), so a regression of
  login-to-usable time shows up in a report instead of being guessed.
- Per-profile defaults (power saver lowers the frame cap and pauses animated widgets) belong to the battery work (B1) and are not part of P1.
