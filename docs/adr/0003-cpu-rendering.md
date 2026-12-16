# 0003 Drawing is done on the CPU into shared-memory buffers

[Русская версия](0003-cpu-rendering.ru.md)
Status: accepted
Date: 2026-11-30

## Context
A GPU context per process costs memory (tens of MB of driver state) and wakes the GPU, which on a hybrid laptop can wake the dedicated
card. The surfaces of a desktop shell are small and change rarely.

## Decision
Every surface is drawn by the CPU into a `wl_shm` buffer (ARGB8888). High-DPI is a buffer in physical pixels with a viewport, scaled with
nearest neighbour so pixel art stays crisp. A surface is redrawn only when something changed or an animation runs.

## Consequences
- Idle cost is measurable and tested (`tools/budget.sh`: PSS, wakeups per second, CPU, thread count).
- Heavy per-frame effects (blur, large animations) are not the shell's job: blur and shadows come from the compositor
  (`ext-background-effect`).
- Pictures can be rendered without a display (`neri-shell shot`), which is what makes the golden pictures and the offscreen checks possible.
- A scene that needs the GPU (a game, a video) is another program's surface, not Neri's.
