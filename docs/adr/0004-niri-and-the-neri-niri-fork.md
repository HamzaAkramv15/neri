# 0004 niri is the compositor; a small fork adds what Neri needs

[Русская версия](0004-niri-and-the-neri-niri-fork.ru.md)
Status: accepted
Date: 2026-11-30

## Context
Neri is a shell, not a compositor. niri (scrollable tiling, Wayland, Rust) already does windows, outputs, input and screencasting well.
Some things Neri needs are not in upstream: tearing for games, a layer that only screencasts draw (the privacy curtain), a few IPC details.

## Decision
niri stays the compositor. `neri-niri` is a fork that carries only the patches Neri needs, rebased on upstream releases, versioned
`<niri version>-neri.N`. Without the fork everything else works; the features that need it say so (for example `gameTearing`: "needs neri-niri").

## Consequences
- Neri writes niri configuration through an include line at the top of the user's own `config.kdl`; what the user writes below it wins.
- Display behaviour (modes, Keep/Revert, hotplug) is Neri's logic on top of niri's outputs, with niri's lack of native mirroring answered
  by `wl-mirror` as an optional, labelled compatibility mode.
- The fork has to be watched against upstream (`tools/upstream-watch.sh` watches Yami; niri is checked by hand at each release).
