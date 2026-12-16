# 0006 Updates are trusted through signed release tags, never through moving refs

[Русская версия](0006-update-trust.ru.md)
Status: accepted
Date: 2026-11-30

## Context
Neri updates itself from a git clone at `~/.local/share/neri/src`. Anything that can move a ref could make an install run different code.
An unforced fetch of every tag broke the update check once (a tag that was not a release moved); the fix had to keep the safety.

## Decision
- A release is a signed tag `vX.Y.Z` made by `tools/release.sh` with the release key; the installer verifies it against the key in `keys/`.
- The update check fetches `main` and only tags `v*`, and never forces them: a release tag that moved is refused and named
  ("would clobber existing tag"), a tag that is not a release cannot break the check.
- Repository rules forbid rewriting `main` and moving or deleting `v*` tags, with no exceptions.
- The check installs nothing: it reports. Applying is the person's decision (or a schedule they enabled).

## Consequences
- A tampered or substituted release cannot be installed silently.
- Prebuilt artifacts (planned, P4) are covered by signed checksums, so a download is verified before it is used.
- The `installs` counter lives in a release/tag of its own; it must never match `v*`.
