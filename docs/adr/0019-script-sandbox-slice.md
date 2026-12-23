# 0019 Script widgets declare what they need; bubblewrap gives them only what the person granted

[Русская версия](0019-script-sandbox-slice.ru.md)
Status: accepted (the script slice of ADR 0009 is built; installers, themes and the game layer are not)
Date: 2026-12-23

## Context
ADR 0009 says programs Neri did not verify run sandboxed. Bar and widget scripts are the first such programs, and some were written by the owner
before any sandbox existed, so switching them all would stop things working before anyone could say yes.

## Decision
`shell/src/sandbox.rs`:
- **Header.** A script says what it needs in its first 20 lines: `# neri-needs: net, sys, read:/path, write:~/path` (several lines add up).
  A script with a `neri-needs:` line, even an empty one, is sandboxed; one without keeps running as before, and the Privacy page lists it as
  unrestricted.
- **Grant.** What it may do is the intersection of the header and the person's grant (`~/.config/neri/scripts/.grants/NAME.json`, changed by
  the Privacy page switches). No grant file means no permission. Paths that are `..`, the root, `/home`, `/etc`, `/var`, `/run`, `/boot`, `/dev`,
  `/proc`, the home folder itself, or secrets under it (`.ssh`, `.gnupg`, `.config`, keyrings, `.mozilla`, `.pki`, `.password-store`, `.cache`)
  are refused even when declared and granted.
- **Bubblewrap.** `plan` builds the arguments: `--unshare-all --die-with-parent --new-session --clearenv`; the network (and DNS and
  certificates) only with `net`; `/usr` and friends read-only; a private `/tmp`; `/sys` read-only only with `sys`; the script read-only at `/script`;
  a cache folder as the only writable home (`HOME=/cache`); a short fixed environment. No session bus, no display, no home folder.
- **Fail closed.** A script that asks for the sandbox on a machine without `bwrap` does not run (`/bin/false`).
- `neri sandbox check NAME` and `neri sandbox run NAME` exist; the bar/widget runner (`plugins.rs`) and the Privacy tab use it.

## Consequences
- Tests cover the header, the header-or-not decision, grant intersection, the never-list, the shut-by-default plan and a real run that sees no
  home folder and no network.
- Not covered: game and app installers, downloaded themes, scripts without a header, anything Neri runs for the person on request. A granted
  `read:` or `write:` path is trusted fully. The sandbox does not limit CPU or memory. Seccomp filtering is not built.
- Download verification, secrets never logged and fuzz targets (also in ADR 0009) are not part of this slice.
