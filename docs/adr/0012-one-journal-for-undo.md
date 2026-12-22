# 0012 One journal for every change a person could regret

[Русская версия](0012-one-journal-for-undo.ru.md)
Status: accepted (not built yet)
Date: 2026-12-23

## Context
Neri already has several ways back, each built for one thing and none aware of the others: Super+Z undoes the last settings change and brings
back dismissed notifications (`prefs.rs`), `cfgsnap.rs` keeps snapshots of the settings, a pending display change reverts itself after 15 seconds
(`displays.rs`), the niri config has a last good copy (`cfgguard.rs`), the updater keeps its own snapshots (`upinstall.rs`). There is no history a
person can read, no way to undo something older than the last step, and nothing says honestly what cannot be undone (a deleted file, a
sent command, a hardware setting, a `sudo` action). The owner asked for undo as the first Foundations job: settings, wallpapers, layouts,
updates, and later "places" and Studio edits all want the same thing.

## Decision
One append-only journal, `~/.local/state/neri/journal.jsonl` (mode 0600, local, never sent anywhere). Every change a person could regret is a
**transaction** with a begin line and a commit line:
- who did it (a settings page, the shell, the updater, a Studio, a named script), when, and **what in plain words**;
- a **reversibility class**: *reversible* (an exact undo exists), *partly* (undo restores most and says what it does not), *never* (cannot be
  undone: Neri says so before it acts and asks);
- what is needed to undo it: the before and after values, or content-addressed copies of files under `journal/blobs/`.
Operations: `record`, `history`, `diff`, `undo` (and redo), and `recover` at start (a transaction with a begin and no commit is completed or
rolled back, never left half done). History is kept 30 days or 500 entries, blobs at most 64 MB, oldest first out; the person can clear it.
The existing ways back become **providers** of the journal (settings, notifications, display, niri config, updates), not rewrites. Super+Z asks
the journal for the newest reversible entry; the Settings "Changes" sheet and `neri history` / `neri undo [id]` read it.

## Consequences
- K-03, K-04 and K-05 (the journaled display revert, the config restore, the safe writes) are the first milestone: their writes become journal entries.
- Every provider is tested by killing the process in the middle of a transaction and checking that the next start leaves a whole state.
- Undo never deletes or rewrites the person's own data files; files go through the trash, and a "never" entry says so.
- Scripts from the sandbox (K-17) write their changes as entries named after the script, so an add-on's changes can be undone as a group.
- The journal is bounded and private; it is not a backup system (backups and restore points are a separate Phase 4 item that uses it).
