# 0018 A broken niri config is never allowed to take the desktop with it

[Русская версия](0018-niri-config-safety-net.ru.md)
Status: accepted
Date: 2026-12-23

## Context
niri reads everything Neri writes to `~/.config/neri/niri` together with the person's own config. One bad part and niri starts without it, and
without the shell. A write of Neri's own, a hand edit with a typo and a half-finished update can all do this.

## Decision
Three layers, all in `shell/src/cfgguard.rs` plus the session wrapper:
- **Checked writes.** A write to a `.kdl` part of Neri's niri folder goes through `write_with`: the whole config is checked with `niri validate`
  before and after. If it was valid and the write broke it, the file is put back as it was (or removed if it was new), the reason is written to
  `niri-rejected.txt` (read by `doctor` and settings), a line goes to the history journal (ADR 0012) and the caller gets an error. If it was
  already broken by hand, Neri's write is not blamed and not rolled back, and it does not become the "good" copy.
- **Last good copy.** After every successful check `~/.local/state/neri/niri-last-good` holds `config.kdl` (unless it is a symlink, as on Nix) and
  every part. Parts that no longer exist are dropped, so a rollback does not bring them back.
- **Guard at login.** `neri-session` (in `neri-greet`) runs `neri-shell niri guard` before `niri-session`, with a time limit
  (`NERI_GUARD_TIMEOUT`, default 10 s) and its output in `guard.log`. If the config is broken, the broken files are kept beside it as
  `niri-broken-<time>`, the good copy is put back and checked again, and the history gets an entry. It can also be run by hand. It never blocks login.

## Consequences
- Tests: `cfgguard.rs` unit tests use a stand-in validator (a part rolled back with the reason kept, a config already broken by hand, the guard
  restoring and keeping the broken copy, nothing to return). `tools/test-cfgguard.sh` does the end-to-end proof with the real `niri validate`
  and a throwaway home; it skips (exit 0) without niri.
- It protects against what `niri validate` rejects. A config that is valid but wrong (a bind that does nothing) is not caught.
- If no good copy exists yet, the guard says so and changes nothing; the first run on a good config makes the first copy.
