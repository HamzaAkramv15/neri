# 0013 "Rust-only" means our programs, our resident helpers and our direct dependencies

[Русская версия](0013-rust-only-means.ru.md)
Status: accepted
Date: 2026-12-23

## Context
The owner's direction is to build what is unsupported ourselves, in Rust, and to be "all Rust". The audit of 2026-12-22
(`GAP-ANALYSIS.md`, round 2) found: `neri-shell` links only `libpam` and `libxkbcommon`; the compositor is niri (Rust) with libraries it chooses
itself (libinput brings a Lua interpreter, cairo brings X11 libraries); the shell starts programs written in other languages: `playerctl`,
`pactl subscribe`, `wlsunset`, `wl-paste` and `cliphist`, `grim`, `curl`, `bsdtar`, `tesseract`, `zbarimg`, `fc-list`; the installer is 3,361
lines of bash. Measured cost of the resident helpers: about 1.25 MB PSS in total and almost no CPU (ADR 0011).

## Decision
"Rust-only" means: every program we write, every long-running helper we start, and every direct dependency for which a mature Rust crate exists.
The kernel, Mesa, libinput, libdrm, PAM, libxkbcommon and libpipewire are the platform and stay. A helper is replaced when a crate exists **and**
it fixes a real problem (reliability, privacy, speed) or removes a resident process **and** the binary budget allows (ADR 0001); the before and
after memory and CPU are recorded. Go: MPRIS through `zbus` (the Player first), the clipboard through `wl-clipboard-rs` together with clipboard
v2, in-process screen capture for the Screenshot app (the shell already has it), a gamma client for night light (low priority), the installer
and two small scripts with the updates rebuild. No-go for now: `curl` (TLS), `tesseract` and `zbarimg` (no mature small replacement), `bsdtar`,
niri's own pango and cairo screens (0.43 MB saved against about 4,500 lines to rewrite).

## Consequences
- ADR 0011 stays valid: a helper that costs nothing stays until a measurement says otherwise; this record says what replaces it when it does.
- `neri doctor` keeps listing every external program with the feature it gives.
- Every replacement carries a measurement (RSS and CPU before and after) in its commit message.
- "All Rust" stops at the platform line above; saying so is part of the product's honesty.
