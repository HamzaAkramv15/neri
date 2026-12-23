# Architecture decision records

[Русская версия](README.ru.md)

One short file per decision that shaped Neri, written so that nobody has to re-argue it: what we faced, what we chose, what it costs.
A decision is changed by a new record that says it replaces the old one; the old record stays.

| # | Decision | Status |
|---|---|---|
| [0001](0001-binary-size-budget.md) | The shell binary has a size budget with at least 5 % headroom | accepted |
| [0002](0002-own-pixel-renderer.md) | The shell and the apps draw with their own pixel renderer, no GUI toolkit | accepted |
| [0003](0003-cpu-rendering.md) | Drawing is done on the CPU into shared-memory buffers | accepted |
| [0004](0004-niri-and-the-neri-niri-fork.md) | niri is the compositor; a small fork adds what Neri needs | accepted |
| [0005](0005-registry-and-providers.md) | Surfaces, actions and data come from one registry, one surface per widget | accepted |
| [0006](0006-update-trust.md) | Updates are trusted through signed release tags, never through moving refs | accepted |
| [0007](0007-shared-widgets-in-neri-px.md) | Shared widgets live in `neri-px`, and a gallery proves them | accepted |
| [0008](0008-environment-policy.md) | The session environment is a short audited list | accepted |
| [0009](0009-sandbox-untrusted-programs.md) | Programs Neri did not verify run sandboxed | accepted (not built yet) |
| [0010](0010-settings-schema.md) | A setting is one row of a schema; the type stays the truth about its value | accepted |
| [0011](0011-keep-the-command-line-helpers.md) | Keep nmcli, pactl and playerctl until a measurement says otherwise | accepted |
| [0012](0012-one-journal-for-undo.md) | One journal for every change a person could regret | accepted (not built yet) |
| [0013](0013-rust-only-means.md) | "Rust-only" means our programs, our resident helpers and our direct dependencies | accepted |
| [0014](0014-readability-guard.md) | Text stays readable over any wallpaper: one even plate, lifted ink, a measured ratchet | accepted |
| [0015](0015-wallpaper-palette-engine.md) | The wallpaper palette engine is its own staged pipeline, apart from the keyboard's | accepted |
| [0016](0016-keyboard-colour-engine.md) | The keyboard colour follows the screen, the window or the program, through one fading thread | accepted |
| [0017](0017-game-memory-guard.md) | Every game starts in its own cgroup scope with a hard memory cap | accepted |
| [0018](0018-niri-config-safety-net.md) | A broken niri config is never allowed to take the desktop with it | accepted |
| [0019](0019-script-sandbox-slice.md) | Script widgets declare what they need; bubblewrap gives them only what the person granted | accepted (scripts only) |

## Format

```
# NNNN Title
Status: accepted | replaced by NNNN | proposed
Date: YYYY-MM-DD
## Context      what we faced, with the facts and numbers
## Decision     what we chose, in one or two sentences
## Consequences what it costs and what it gives, what must stay true
```

The headings above are the English ones; the Russian twins of the records translate them.
