# ADR 0001: the size of neri-shell is budgeted, and moving the limit needs a reason

[Русская версия](0001-binary-size-budget.ru.md)

Status: accepted 2026-11-30 (corrected the same day: the first draft misread the file size). Context: plan card F12.

## Context
`tools/budget.txt` limits the release binary: `size_neri-shell 14848` KiB (14.5 MiB). The file measured on 2026-11-30 is **14,754,392 bytes = 14.07 MiB**
(14,403 KiB), so the headroom was **445 KiB = 3.0 %**. (A first reading took the `size` command's text segment, 13.4 MiB, for the file size and
concluded there was 7 % room; that was wrong. The gate printed whole MiB, "14.0 MB (limit 14 MB)", which hid the real room.)
History: 12.0 MB → 13.7 MB with the screen-reader bridge (2026-11-24) → limit 14.5 MiB (2026-11-26) → 14.07 MiB with the settings search, phone tab, firmware row and
graphics truth. What is in it, roughly: program text 13.4 MiB, data 0.7 MiB; the seven translation tables are ≈ 0.9 MB of source (`src/i18n*.rs`) compiled in as static strings.

## Decision
1. **Raise the limit to 15,360 KiB (15.0 MiB) now** (headroom 6.6 %), because the features added since the last move are wanted and there is no cheap
   reclaim in this phase. The reason is written in `tools/budget.txt`.
2. **A ratchet, not a wall:** a limit may only move up with a reason in `tools/budget.txt` and the commit message, and a limit must leave **at least 5 %
   headroom** over the measured size. The gate prints MiB and the headroom and notes when it is below 5 %.
3. **Reclaim before the next big feature set** (the game layer, the monitor core, updates all add code). In this order: (a) the translation tables move
   to data files loaded at start (plan card Q2b: the 0.9 MB of source is a large share of the data and the unused languages stop costing memory);
   (b) rarely used features (theme tools, some widgets, weather) become on-demand modules; (c) `cargo bloat` on the heaviest dependencies
   (not installed yet: add it when the first reclaim starts). Q2b moves earlier in the plan if the headroom falls under 5 % again.
4. **Idle memory is the user-visible budget** (PSS 9–10 MB); the file size is secondary. Anything that adds idle memory needs its own reason.

## Consequences
- The size risk in the plan stays a real watch item with a trigger (headroom < 5 % → reclaim first).
- A feature larger than the headroom either brings a reclaim with it or ships as a module.

## Addendum 2026-12-16: reclaim by building the dependencies for size
After PR #1 the binary was 14.62 MiB against the 14.75 MiB limit (0.3 % headroom). Instead of moving the limit, `[profile.release.package."*"] opt-level = "s"`
builds the third-party crates (image, zbus, fonts, …) for size; the shell and neri-px (workspace members, the hot loop of the renderer) stay at opt-level 3.
Measured: 15,332,184 → 14,107,480 bytes (13.4 MiB, headroom 8 %, above the 5 % rule); agents 5.3 → 4.7 MiB; idle PSS 9.7 → 9.3 MB; 344 golden pictures byte-identical;
the wallpaper deck performance e2e unchanged. The limit stays at 14.75 MiB. The translation-table and on-demand-module reclaims above are not needed yet.
