# 0007 Shared widgets live in `neri-px`, and a gallery proves them

[Русская версия](0007-shared-widgets-in-neri-px.ru.md)
Status: accepted
Date: 2026-11-30

## Context
Lists with a moving selection, marked matches, text fields, empty states and key hints were written again for the launcher, the clipboard, the
settings search and each app. They looked and behaved a little differently each time.

## Decision
Components (List, Match, TextField, states for empty/loading/error, key hint, alerts, later table/chart/scroll/tabs/tree) are written once in
`neri-px` with design tokens (colour, spacing, radii, borders, shadows, icon grid, type scale, motion). A gallery window shows every
component in every state in both themes, right-to-left and three accents; it is a golden picture, so a visual change anywhere changes one picture.

## Consequences
- The detail standard (S-2) becomes a property of the widget, not something to remember at every screen.
- The shell and the apps depend on the same library version (`px-vX.Y.Z` tags); modules pin it in `modules.lock`.
- A component that does not exist yet is built in the library first, then used.
