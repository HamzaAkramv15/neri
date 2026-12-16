# 0008 The session environment is a short audited list

[Русская версия](0008-environment-policy.ru.md)
Status: accepted
Date: 2026-11-30

## Context
Environment variables set for the whole session reach every program, including old ones. `SDL_VIDEODRIVER="wayland,x11"` in niri's
`environment {}` made old SDL2 programs (Ren'Py 7 games such as Being a DIK) fail with "wayland,x11 not available" because that SDL cannot
parse the list. Nobody had decided on it; it was copied in.

## Decision
`config/niri/base.kdl` sets only variables that are on an allow-list with a reason for each, and a deny-list names the ones that are known to
do harm. A unit test (`environment_variables_are_a_short_audited_list`) fails when a variable is added without a reason. The shell also removes
its own old `SDL_VIDEODRIVER` from the environment it hands to launched programs, so a fix works without logging out.

## Consequences
- Per-program needs (a game's video driver, a runner's settings) are set for that program by the launch wrapper, never for the session.
- Adding a session variable is a recorded decision with a reason, which is what keeps the next surprise from happening silently.
