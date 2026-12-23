# 0017 Every game starts in its own cgroup scope with a hard memory cap

[Русская версия](0017-game-memory-guard.ru.md)
Status: accepted
Date: 2026-12-23

## Context
A game that asks for more than the machine has does not only die: the whole desktop stops answering and the person holds the power button.
Seen with Nivalis Nights (a Unity game, 16 GB laptop, 2026-12-16): it reported 11.7 GB of video memory, the session froze for over a minute and
nothing was logged.

## Decision
`neri_game::guard::wrap` (code in `shell/game/src/guard.rs`, called by the game launcher) starts every game as
`systemd-run --user --scope --quiet --collect -p MemoryMax=… -p MemorySwapMax=… <the game's command>`.
- Memory for the game is the machine's RAM minus a reserve for the desktop of a sixth of the RAM and at least 1.5 GiB, and never below 512 MiB.
- Swap allowed is 2 GiB, or half the memory cap if that is smaller: swap thrash is what freezes a machine.
- Only a hard cap. `MemoryHigh` on a process that cannot swap throttles it forever without stopping it (tested: a 600 MB hog under
  `MemoryHigh` 120M ran on, under `MemoryMax` 180M it was killed at once).
- A game the kernel stops is stopped alone. The launcher then says why, in the person's language (`stopped_text`: English, Russian, Portuguese).
- Without `systemd-run`, a user session, or a known RAM size the command is left unchanged and the game runs as before.

## Consequences
- Tests cover the limits at 16, 4 and 1 GB, the command line (the game's own command last and untouched), the three sentences, and the real thing:
  a hog on a pretend 1 GiB machine is killed within 30 s. The real test is skipped where no user scope can be made.
- A game that really needs more memory than the cap is stopped. There is no per-game override yet; ADR 0009 says that belongs to the person.
- The cap protects memory only: CPU, GPU memory use and I/O are not limited.
- `shell/src/gameboost.rs` is a separate thing, not part of this guard: it detects ntsync and GameMode and sets Proton variables.
