# NEXT_CLAUDE_WORK_PLAN.md

**Neri: complete handoff and work plan for the next Claude Code session**
Written 2026-12-15 by the Claude session that did the audit. Status of this document: **authoritative for what was found and what to do next; every claim carries its evidence level** (see legend). Update it as work proceeds (rule 11 below).

> Read this whole file before changing anything. Then read `~/neri/CLAUDE.md` (project rules), `~/yami/CLAUDE.md` (kept out of git) and `~/neri/PLAN.md` (the job cards live in `~/neri/phases/`). This file does **not** replace the job cards: it records what the audit found, what the user wants, and the order to do it in. IDs such as `0.15` or `1A.3` are the job-card numbers; `F-xx` are audit findings; `W-xx` wallpaper-picker bugs.

---

## 0. How to read this file

**Evidence levels** (used on every finding):
- **CONFIRMED**: reproduced by running something this session, or read in the current code with the lines named.
- **CODE-READ**: read in the code, behaviour deduced, not executed.
- **REPORTED**: the user (or an older note) reported it; not reproduced this session.
- **SUSPECTED**: a hypothesis with a stated reason.
- **DESIGN**: a weakness of the design rather than a defect.
- **INCOMPLETE**: planned or half-built.
- **RESOLVED**: fixed and checked this session (commit named).

**Where the evidence lives** (a private folder outside the repository, not to be published):
`~/The project of a life time/` (START-HERE.md first). Key files there: `AUDIT-FINDINGS.md` (every finding with proof), `VISUAL-QUALITY-AUDIT.md`, `ALPHA-BLUR-SOURCES.md`, `WALLPAPER-PICKER-AUDIT.md`, `NOTIFICATION-TEST.md`, `SECURITY-DESIGN.md`, `CODE-REVIEW.md` + `AUDIT-FILES.tsv`, `FEATURE-REVIEW.md`, `PR-1-REVIEW.md`, `REFERENCE-ANALYSIS.md`, `BRAND-MIX.md`, `DESKTOP-IMPROVEMENT-PLAN.md`, `evidence/` (pictures, lab scripts, the PR patch), `logos/vector/` (new logo as SVG). If that folder is missing, this file is still self-sufficient for the *plan*, but the pictures and numbers quoted here cannot be re-checked without re-running the labs (section 9 explains how).

**Limits of this handoff** (stated so nobody trusts it too far):
- Earlier conversations (before 2026-12-14) are not available to me; I have only the notes they left: `~/neri/STATE.md`, `~/neri/FOUND.md`, `~/neri/BUG-CAUSES.md`, `~/neri/DESKTOP.md`, `~/neri/phases/*`, `~/neri/audit/*`, and the auto-memory index. Where this file says "previously reported", the source is one of those notes.
- The audit did **not** read every line of code (610 lines fully, risky parts of about 25 more files, the rest by lint tools). `CODE-REVIEW.md` has the exact coverage and the batches still to do.
- No test on a second monitor, a weak PC, a real chat app, a screen reader, or a real update/rollback in a VM was done.

---

## 1. Project status and current state (2026-12-15)

### 1.1 What Neri is
A Rust desktop for the **niri** Wayland compositor: one shell (`neri-shell`, bar, notch/island, dock, launcher, notifications, control panel, settings, lock screen, widgets, wallpaper picker) that draws everything itself on the CPU with its own library `neri-px` (no GUI toolkit; ADR 0002/0003), a small app family (Files, Viewer, Player, Screenshot, Login/greeter, Monitor, Minnow settings), a patched niri (`neri-niri`: 5 niri + 2 smithay patches), an updater with signed tags, and an installer. It is a **fork of Yami** (`Trendorin/yami`, MIT; the upstream author is still active; Neri keeps the attribution). Aim (user, 2026-12-10): "THE Linux desktop: light, any distro, very customisable, fun, beginner friendly, no coding and no AI needed". Platform truth today: **niri 26.04 (neri-niri 26.04-neri.6) on Fedora 45, ASUS laptop (Intel iGPU + RTX 4060, 1920×1080 @ 144 Hz)**; other distros are "expected", not tested by this audit.

### 1.2 Brand decisions made on 2026-12-15 (the user's words are in `~/The project of a life time/DECISIONS.md`)
- The **jellyfish is gone completely** (not the logo, not a mascot). The new logo is the **geometric ivory wordmark** (`logos/Minimalist Ivory “Neri” Logo on Black.png`; traced SVGs in `logos/vector/`; ivory `#f7eac9`, red `#be2c36`, olive `#909552`, blue `#32667d`). A symbol candidate (the "n" with the red dot) exists but is **not approved**.
- The look is a **hybrid** (the user's idea): **pixel icons**, **geometric display type for short Latin titles**, **plain sans (Noto Sans) for everything you read**. The old pixel look stays selectable as its own World ("Neri Pixel"); nothing the user likes is deleted.
- **Still open (the user said "later")**: draw or pick the display font; whether "Neri Pixel" ships as a separate World; whether the hybrid rule applies to every World or only the default. Do not build anything that depends on these three.
- **Never**: AI features, cloud features, telemetry, an own package manager or distro, X11, a print stack, manga/anime readers.

### 1.3 Repository state at hand-over
Repository `~/yami` (remote `HamzaAkramv15/neri`), branch `main`, **local commits not pushed**:
```
436090b Lint gate that cannot be blind: fail when clippy fails; real baseline 25
534fa27 Recorder test no longer hangs when SIGINT was inherited as ignored
6a3c5eb Launcher opacity slider; the shortcut window is the cheat sheet
0326d0b (origin/main) README art: ...
```
- `6a3c5eb` is the user's previously uncommitted work (job 0.22 `windowAlpha`, cheat-sheet rename), reviewed, with three translations shortened (es/fr/pt-BR were cut by `shot --fit`) and 16 golden pictures regenerated after looking at them.
- `436090b` makes `tools/lint.sh` fail when clippy fails, fixes two clippy errors and applies clippy's safe fixes (52 → 25 warnings). **The baseline is now 25 on purpose**: the old 9 was a partial count (see V/G-03).
- `tools/check.sh --fast` is **green on `main`** (verified before the commits and on the lint branch: "check: all good").
- A git worktree `~/yami-work` (branch `audit-fixes`, already merged into `main`) exists and can be removed with `git worktree remove ~/yami-work`.
- The companion repos (`~/neri-modules/neri-*`, `~/nemo-files`, `~/nemo-greet`, `~/minnow`) were **not modified**; `neri-monitor` and `neri-minnow` do **not build** (G-04).
- Installed on the live desktop: see section 1.5 (the update was in progress when this was written; the result is recorded there).

### 1.4 Quality gates and tools you can rely on
| Tool | What it proves | Command |
|---|---|---|
| Gate | build without warnings, versions, i18n (EN/RU docs in step, `shot --fit` in 9 languages), widget audit, golden pictures, clippy ratchet + cargo-deny, exposure ratchets, detail audit, size and idle budgets, unit tests, script parsing, niri config validation | `tools/check.sh --fast` (≈10–15 min cold) |
| Golden pictures | 334 deterministic offscreen pictures; hashes in `tools/golden.txt` | `tools/golden.sh` (`--update` only after looking at the changed pictures in `~/.cache/neri/golden-changed`) |
| Offscreen render | any surface without a display | `shell/target/release/neri-shell shot [TARGET…] --defaults [--transparent] [--fit --lang xx] [--scale N] -o DIR` |
| e2e in a nested niri | real shell, real clicks, private bus, throwaway home | `tools/e2e.sh [case…]` (default skips `lock`, which leaves the nested session locked on purpose) |
| Budgets | binary size and idle PSS, wakeups, CPU | in the gate (`tools/budget.sh`) |
| Blur/lab harness (new) | real compositor blur, frame bursts, wallpaper and notification tests | `~/The project of a life time/evidence/blur-lab/lab.sh LAB.py OUTDIR` (see section 9) |
Known traps: **never launch the gate as a background job without resetting SIGINT** (a shell cannot trap an inherited-ignored signal; a recorder test then hangs; fixed in the test by `534fa27`, but other scripts may have the same dependency); `/tmp` is a tmpfs with a per-user quota: put heavy builds in `~/.cache/…`; `tools/e2e.sh` cases `lock` and the others must not be mixed in one run.

### 1.5 The live desktop update (recorded when it ended)
`./install.sh --update --yes --files --view --play --shot` from `~/yami` (the explicit app flags are mandatory: **without them the updater would remove Files, Viewer, Player and Screenshot**, see C-01). **Result (2026-12-15, 16:08): the update SUCCEEDED** on the second attempt (the first, started from a background job, was killed half-way by the session ending; nothing had been installed then). Command: `./install.sh --update --yes --files --view --play --shot` from commit `e38f167`; log `~/.cache/neri-audit/logs/desktop-update2.log`. All steps passed: rollback point, shell build (2m41), Files, Viewer, Player, Screenshot, greeter built, binaries installed, fonts, niri config (neri already included), palette, install record, shell restart. Checked afterwards: `neri-shell --version` 3.4.3, one `neri-shell` and one `neri-agents` running, shell answers `msg ping`, niri 26.04-neri.6 unchanged, shell RSS ≈24 MB, all four app binaries dated 16:08. **`~/.local/state/neri/install.json` now lists `components: core files view play shot login games look`, so a later plain `--update` should no longer plan to remove the apps** (re-check with `--dry-run` before relying on it; the updater's weakness C-01 is still unfixed in the code). The greeter (login screen) was built but **not installed** (it needs root; the installer offers it). Not checked after the update: visual look of the live bar, the new launcher-opacity slider on the live screen, file dialogs.

---

## 2. Executive summary of the audit

1. **Strong base.** About 10 MB idle shell (17 MB PSS live), 2 wakeups/s, 0% CPU, budgets as tests, 334 golden pictures, 488 tests, signed updates, a real hardening culture (images, paths, D-Bus senders, hostile input survived).
2. **The quality gate had blind spots** and the project's own safety claims were not all met: the lint gate never linted the shell (fixed), the update path does not know the apps and would delete them (open), the display Keep/Revert and the "last known good" recovery do not survive a crash (open), the lock can fail silently (open).
3. **The visual-quality complaint is real and measured.** Blur geometry is correct (0 px leaks for four bar designs; hue-correct), but **readability is not guarded anywhere**: eight different alpha sources, four blur triggers, no floor, dim text roles at 1.7–3.0:1, one alpha knob overwriting each widget style's own alpha. On a bright wallpaper with the user's settings: bar clock 2.4:1, notification body 1.6:1, hints ≈ 2:1 (minimum 4.5).
4. **Blur arrives about 100 ms before the plate in opening animations** (a ghost rectangle).
5. **The wallpaper picker has 11 reproduced bugs**, the worst: a broken file can be chosen and the desktop goes dark with no message; EXIF orientation ignored; AVIF/JXL/HEIC/GIF/BMP/TIFF/SVG silently not listed.
6. **Notifications are a strength**: spec 1.2 with inline reply, proven with real D-Bus and libnotify senders (reply reaches only the sender; replace/close protected; hostile input and a 300-flood survived). Not proven with a real chat app.
7. **The brand is changing**: the jellyfish is compiled into the binary and drawn in many places; the new wordmark exists as traced SVG.
8. **Outside contribution waiting**: PR #1 (crisp text on fractional scale, any font) merged locally onto main builds, 336 tests pass; decision: adopt; nothing posted on GitHub.
9. **Decision on the Unity question** (earlier in the session): continue Neri as the main project; Unity at most as a small side track (upstream Ubuntu Unity is alive; `sage-shell` is a copy of Unity 7.7.1, byte-identical to its parent; X11-only, Nux/Compiz-bound). The user's old Python/GTK3 Unity apps stay Python; they are not part of Neri.
10. **Credentials were typed into the chat** (a root password and a GitHub token). They are not stored anywhere by the audit. The user should rotate both. Never ask for or store secrets.

---

## 3. Complete record of the audit results

Format for each issue: **What / Where / Now / Expected / Why inadequate / Cause / To investigate / Next Claude should / Proper solution / Test / Affects.** Status uses the evidence legend. IDs are stable; the backlog in section 5 refers to them.

### GROUP C: Critical safety and data issues

**C-01. The updater would delete the user's apps** (CONFIRMED by `install.sh --update --dry-run`, 2026-12-15)
- *Where:* `installer/` (plan_apps / `drop_app`), `~/.local/state/neri/install.json`, `shell/updates/`, `shell/src/upinstall.rs`.
- *Now:* the install record lists `components: "core login games look"` only. `./install.sh --update --dry-run --yes` plans "remove neri-shot (not chosen)", "remove neri-files", "remove neri-view", "remove neri-play" although all four are installed and running (`neri-files` is running now). With `--files --view --play --shot` the plan keeps and rebuilds them.
- *Expected:* an update keeps every installed component, accounts for all of them, and reports each separately (job 0.18).
- *Why inadequate:* a plain `neri update` or `install.sh --update` can silently uninstall the file manager, image viewer, player and screenshot tool. It also explains why the apps lag (3.4.0 vs shell 3.4.3).
- *Cause:* CODE-READ/CONFIRMED symptom: the record written by an older installer did not list modules chosen later; `plan_apps` treats "not in the record" as "not chosen". Exact writer of `components` not yet traced.
- *Investigate:* `installer/apps.sh`, `installer/desktop.sh do_stamp`, `shell/src/upinstall.rs` and `neri update` (`cmd.rs` ~398 takes a snapshot first); who writes `components`; whether first-run setup writes the apps; what a fresh install records.
- *Next Claude:* (1) before anything else, make the updater **detect installed binaries** (`~/.local/bin/neri-*`) and treat them as chosen; (2) make "remove X (not chosen)" require a yes and show what it removes; (3) record all components at install; (4) add a test: fixture home with apps installed and a record without them → plan keeps them.
- *Test:* `install.sh --update --dry-run` on this machine shows no `remove`; unit/shell test of the planner; VM update from an older install (job 0.6/0.18).
- *Affects:* job 0.18, 0.6, 0.13; the live desktop (so **never run a bare `--update`**).

**C-02. The lock can fail silently** (CODE-READ, F-43)
- *Where:* `shell/src/lock.rs` `lock_now()` lines ≈149–158.
- *Now:* if `lock_state.lock()` returns `Err` (compositor lacks `ext-session-lock`, or another client holds the lock) the code sets `locked=false`, removes the flag file and returns. No notification.
- *Expected:* "could not lock: <reason>" and a fallback (`loginctl lock-session`).
- *Why:* the person walks away believing the screen is locked.
- *Investigate:* what errors `SessionLockState::lock` can return; test with a second locker (`swaylock` or a second `neri-shell`).
- *Solution:* toast + notification with the reason, try the fallback, keep the Super+Esc binding working. *Test:* e2e case (nested niri supports `ext-session-lock`; start a second locker first).

**C-03. Display Keep/Revert does not survive a crash** (CODE-READ, F-58/F-59/F-60)
- *Where:* `shell/src/displays.rs` `disp_apply` (≈488), `disp_revert`, `disp_tick`; `REVERT_S = 15`.
- *Now:* the previous text and deadline live only in `self.st.disp.revert` (memory). A shell crash/restart/logout during the 15 s leaves the unconfirmed configuration active. Write errors are ignored (`let _ =`). A monitor defined in the user's own `config.kdl` overrides Neri's file, so the panel can count down for a change with no effect.
- *Expected (plan rule 19, master prompt §16):* "Keep/Revert, countdown, revert by default; recovery even if the shell crashes".
- *Solution:* write `pending-display-revert` (previous text + deadline) to the state folder **before** applying; at shell start and in `neri-session-watch`, revert if overdue and say so; report write failures and cancel the countdown; detect a user-defined output and warn.
- *Test:* nested session: apply, kill the shell, restart, expect revert; read-only state folder test. Needs a second output for a full test.

**C-04. "Last known good" is recorded but never applied** (CODE-READ, F-57; job 0.11)
- *Where:* `shell/src/cfgsnap.rs` (`mark_good`, `restore_in`), `config.rs` `Settings::load` (≈1136–1160), `app.rs` ≈935, `crashlog.rs`.
- *Now:* snapshots, broken-file-kept-aside, and safe mode (defaults, scripts off, settings file not overwritten) exist and are well tested. **Nothing restores `last-good`**: it needs the CLI `neri config restore last-good`. No on-screen message for a broken file other than the health page.
- *Solution:* at start: parse failure or three crashes → restore last-good automatically, notify with the reason and the "undo" (the broken file is already kept), write `last-good.json` atomically.
- *Test:* corrupt `shell.json` in the nested session; crash loop via a deliberately panicking script module.

**C-05. Silent write failures on state files** (CODE-READ/grep, F-44)
- *Where:* 122 `let _ = std::fs::write|rename|copy|remove_file…` across `shell/src`, notably `cfgsnap.rs:89` (last-good), `upinstall.rs:186,460` (install.json staging), `niri.rs:371`, `dirs.rs`, `displays.rs`.
- *Solution:* one `write_state(path, text) -> Result` that logs and surfaces a notification once; replace the safety-critical ones first (last-good, update staging, display). *Test:* tmpfs of 1 MB (disk full), read-only folder.

**C-06. Lock has no rate limit** (CODE-READ, F-45). `on_pam` only counts failures. *Solution:* growing delay after 3 failures (1 s … 10 s) with visible message; fail closed if PAM cannot start. *Test:* e2e `lock` (already checks a wrong password clears the field).

**C-07. Scripts and "click" commands run unsandboxed** (CODE-READ, ADR 0009 not built for scripts; F-20)
- *Where:* `shell/src/plugins.rs` ≈189 (`/bin/sh` as the user), `click.rs` 99 (`Act::Plug(cmd) => App::sh(&cmd)`: the script's own "click" string runs through `sh -c`).
- *Solution:* see `SECURITY-DESIGN.md` (bubblewrap, permission manifest, click containment). Prototype result: 16 of 20 shipped scripts give identical output sandboxed; 4 need permissions (`net`, `processes`); cost ≈ 6 ms per run. *Test:* hostile-script test (read `~/.ssh`, network, session bus, kill the shell).

**C-08. Smaller security items** (CODE-READ): polkit dialog says "wrong ×N" when the helper cannot be started (F-55, `agents/src/polkit.rs session()`); `getpwuid` is not thread-safe and is called from several threads (F-56, `pam.rs`, `polkit.rs`); 48 `unsafe` blocks lack `// SAFETY:` (F-46; `sys.rs` 8, `camera.rs` 7, `widgets.rs` 5, px 7); notification image array copied in full before a size ceiling (F-47, `dbus.rs image_data`); two `&mut [u32]` over one shm buffer (F-48, `lock.rs draw_lock`, `render.rs`); IPC commands that change state still run while locked (F-49, `ipc.rs`); realtime patch 0003 has no watchdog (F-23); `REPLY.lock().unwrap()` panics on a poisoned mutex (3 sites, `polkit.rs`). *Each is small; see backlog S-xx.*

### GROUP V: Visual quality, blur, glass, frost, transparency (the user's top complaint)

> The user's statements, recorded: "some designs (frost, blur, transparency, glass-like) have poor results; surfaces become muddy or excessively transparent; text and notification messages become extremely difficult to read"; "blur must sample only the background immediately behind its own component"; "some bar modules took their blur from outside the bar" (STATE.md 2026-12-10); and on 2026-12-15: "each thing gets its blur from something: some from panel, some from notch and some from the opacity in Look".

**V-01. Readability failures are measured** (CONFIRMED, F-37)
- *Where:* every translucent surface; method in `VISUAL-QUALITY-AUDIT.md` part 2 and `evidence/blur-lab/`.
- *Now (real compositor, nested niri 26.04-neri.6, bright busy wallpaper), text vs plate:* with the user's settings: bar clock **2.4:1**, notification body **1.6:1**, notification header 1.5:1, launcher key hints 2.0:1, cheat footer 1.9:1; with product defaults: notification body 3.9:1, widget glass date 3.5:1, **frost 2.5:1**, hints 1.7–1.9:1; `outline` widgets unreadable by eye. Over a dark wallpaper most pass (bar clock 8.7–12.8:1) but hints stay 2.4:1.
- *Expected:* every text ≥ 4.5:1 (3:1 for large text and icons) on any wallpaper, with blur on or off.
- *Causes (all in code):* (1) no alpha floor: popup/notch/widget alpha clamp 0.2 (`config.rs` 1248–1308), master `glass` clamp 0.15 (1217), bar alpha no floor; (2) `text_dim #8c8282` and `text_faint #5c5252` (dark theme, `px/src/theme.rs` ≈177) are about 5:1 and 2.4:1 on the panel and are only lifted in High contrast (`lift_to`, ≈285); (3) `widgetAlpha` replaces every style's own alpha (`widgetpanel.rs base_recipe`: `a(default)`), so `solid`/`pixel` become translucent and styles converge; (4) `frost` is thinner than `glass` (fill `surface` at 0.62 vs `bg` at 0.72) and lighter; (5) `outline` fill is `bg` at 0.26; (6) blur strength 2 = niri `passes 2, offset 2`, stripes remain faintly visible; (7) the shell never uses what it knows about the wallpaper behind a plate.
- *Investigate further:* real photographic wallpapers (the lab used synthetic stripes); light themes; custom themes in `~/.config/neri/themes/`; `High contrast` World (only theme with a contrast test, `bundle.rs` ≈687); text on widgets without plates (`widget_contrast`, `app.rs` ≈443, `input.rs` ≈420).
- *Proper solution:* the **surface contract** and then the **material system** (V-03). *Test:* job 0.23: the lab as a gate step.

**V-02. Blur geometry (the "blur from outside the component" report)** (REPORTED, NOT REPRODUCED for static scenes; F-36)
- *What was tested:* four of the user's bar designs (`bella`, `my-bar`, `panel-with-a-notch`, `the-separate-one`) over a striped wallpaper with blur on vs off: **0 pixels changed outside the bar's own drawing**; gradient wallpaper: hue error under 4° between blurred plate and wallpaper at the same x.
- *How blur works (read):* the shell draws on the CPU and sends rectangles with `fx.set_blur_region` (`render.rs` ≈193–249); rectangles come from `Canvas::blur_rect` (`px/src/gfx.rs` ≈629) which `pxbox` calls **only when the box has a shadow and a translucent fill** (`gfx.rs` 741–742); the strip bar, header, bar ears and notch call it explicitly (`bar.rs` 215, 354, 559, 739, 1501); widgets call their own (`widgetpanel.rs`). niri does the blur; `xray` (user: `blurXray false`) decides whether windows behind are sampled.
- *Not yet tested (the likely places for the report):* motion (module added, tasks list growing, notch opening/closing), a second monitor, hover on the notch, fractional scale, RTL mirror, a module box with a translucent fill and `shadow == 0` (registers no blur), stale region when the frame hash does not change (`render.rs` ≈211: `hash == s.drawn && blur == s.blur_set`), pixel-stair corner rounding vs smooth shapes.
- *Next Claude should:* extend the lab with each of those; compare blur-changed pixels with the surface rectangle per frame; if a leak appears, record the exact configuration. Do **not** change blur code before reproducing.

**V-03. Transparency and blur have no single source** (CONFIRMED by reading all surfaces; F-51, `ALPHA-BLUR-SOURCES.md`)
- *Now:* eight alpha sources (theme `glass` and `glass+0.08`; `barAlpha`; `popupAlpha`; `barNotchAlpha`; `widgetAlpha`; new `windowAlpha`; style recipes 0.26–1.0; hidden constants such as `bar.max(0.6)` in `plate_alpha`, dock `0.97/0.55/0.7`); four blur triggers (implicit via shadow in `pxbox`; explicit `blur_rect`; widget recipes; compositor window rules for terminals and Neri Monitor); five switches (`blurShell`, `blurTerm`, `barNotchBlur`, `lite`, `blurXray`) and **one global blur strength** (niri allows `passes/offset` only globally; per surface only `blur`, `xray`, `noise`, `saturation`). Notifications follow `popupAlpha`, cheat sheet follows theme glass, launcher/power follow `windowAlpha`. Settings previews suppress blur (`widgetpanel::set_preview`).
- *Expected:* a surface declares its material and class; one function decides alpha (with a readability floor) and requests blur explicitly for exactly its rectangle.
- *Solution:* job 0.26: materials (glass, frost, solid, scrim) per World; surface classes (chrome, popup, window, widget, lock); `surface()` draw call; four user controls; old keys migrated with a note. *Test:* the lab (readability + 0 px outside).
- *Quick wins:* give cheat sheet/settings/reply the same `windowAlpha`; notifications their own density with floor ≥ 0.8; lift hint colours; bar alpha floor 0.45 with a warning.

**V-04. Blur ghost in opening animations** (CONFIRMED, F-52)
- *Now:* `render.rs` ≈193 drops the blur list while `k < 0.35` and then sends the **full** rectangle while the plate is still revealed by `dissolve_as(k, …)`. Frame bursts (`evidence/blur-lab/9-…`, `10-…`): launcher frame at ≈0.11 s is a fully blurred box with the panel ≈20% drawn; a notification card first appears as a blurred rectangle with no card.
- *History:* the code comment says "blur from the first third; before it waited for the end and popped in (#18)". So both directions were tried.
- *Solution options:* start blur when the plate is ≥ 60% drawn; reveal the blur region in the same mask steps; or fade by tinting. *Test:* the frame-burst lab with a pixel check that no frame has blur without ≥ X% plate. *Not yet captured:* closing animations, notch opening (needs a `t:hover` test command, F-53).

**V-05. Second monitor blur** (UNVERIFIED, F-54): no virtual output in niri 26.04, `sway` not installed, one display. By reading: surfaces collect their own rectangles in logical coordinates (correct for fractional scale), per output. Manual protocol in `VISUAL-QUALITY-AUDIT.md` §3.3. *Investigate with hardware or install `sway` and run `tools/smoke.sh` with two headless outputs.*

**V-06. Other visual findings** (CODE-READ/CONFIRMED): unplated widgets show wallpaper detail through digits ("1:18" struck through in the lab); quick-settings tiles are icon-only (no labels); the Settings header shows the design version "Neri 0.1.0" while the package is 3.4.3 (`brand.rs`, intended but confusing); the default window open/close animation is a pixel Bayer dissolve shader (`config/niri/base.kdl` ≈85–120) that belongs to the pixel look; the 2 px **red** active border `#c4161c`; the jellyfish drawn on lock, welcome, About, Updates page, fixtures and README art (list in `BRAND-MIX.md`); an animated mark wakes the shell every 125 ms while visible (`st.jelly`, `tick.rs`).

**V-07. Not-a-bug, recorded so nobody chases it:** a `grim` capture of a notification hidden from capture shows a black box **only on stock niri** (`curtain.rs kdl()` writes `block-out-from` when the fork is not detected; the live rules use `hide-from`). RESOLVED as explanation.

### GROUP N: Notifications (strength, with gaps)
**N-01.** Replies and actions: RESOLVED as "works with D-Bus and libnotify senders" (`NOTIFICATION-TEST.md`; 8 tests T1–T8 all pass; T9 explained). **Not proven with a real chat app** (Discord installed but not started because it would log into the account; Telegram Desktop not installed).
**N-02 gaps (CODE-READ/CONFIRMED):** Enter on an empty reply does nothing and says nothing (`reply.rs reply_send`); an app that advertises `inline-reply` as an ordinary action gets no `ActionInvoked`; capabilities `action-icons`, `body-hyperlinks`, `body-images`, `sound` not offered (decide on purpose); a cancelled reply loses its text (no draft); no snooze or per-app rules beyond mute (job 1A.3); body/header text contrast (V-01).
**N-03. Job 0.1 (notification vanishes with the notch embedded)** CODE-READ: `bar.rs` ≈803–860: while `island::shows(st)` the centre row is skipped (847) and the island is not drawn when the notch is embedded and dynamic (856), so nothing draws the message. The user's island is off, so they may never see it. *Not yet shown by a picture.* Fix: draw the message in the notch; e2e per bar design.

### GROUP W: Wallpaper picker (11 reproduced problems; `WALLPAPER-PICKER-AUDIT.md`)
Method: nested session, 61 awkward files, 620-image folder, big images, EXIF files; scripts `evidence/wallpaper/lab8–11.py`.
| ID | Problem | Status | Cause |
|---|---|---|---|
| W-1 | A corrupt/zero-byte/fake image is listed as an empty card, can be chosen, is saved in `wallpaper`, and the desktop goes near-black with **no message**; persists after restart | CONFIRMED | `walls.rs list()` checks only the extension (`wall::decodable`); `walls_choose → walls_set → wall.rs set_wall()` stores any string; loader has no fallback |
| W-2 | EXIF orientation ignored (phone photos sideways) | CONFIRMED | no `orientation|exif` anywhere in `wall.rs`, `walls.rs`, `px/src/icons.rs` |
| W-3 | GIF, BMP, TIFF, AVIF, HEIC, JXL, SVG not listed; no "N skipped" | CONFIRMED | `wall.rs IMAGES = [png,jpg,jpeg,webp]` |
| W-4 | Images > 8192 px a side refused, thumbnails > 40 MP skipped: empty card forever | CONFIRMED | `icons::decode` limits 8192; `icons::thumb` 40 MP |
| W-5 | First thumbnails of 8K PNG / 48 MP JPEG take > 1.5 s with only a dark placeholder | CONFIRMED | one `walls` thread, full decode |
| W-6 | 620 images show "1 / 501 +120" unexplained | CONFIRMED | `MAX = 500`; header prints `+N` |
| W-7 | Chosen target (desk/login/both) forgotten after closing | CODE-READ | `walls_free()` resets `Walls` |
| W-8 | No feedback after choosing (what was set, what failed) | CONFIRMED | design gap |
| W-9 | 1×1 or 64×64 images accepted and stretched | CONFIRMED | no minimum size check |
| W-10 | A file deleted after choosing makes the wallpaper black on next load | SUSPECTED (same cause as W-1) | no fallback |
| W-11 | Portrait/ultrawide are cover-cropped; the picker does not show the crop | CONFIRMED | only "fill" mode in the picker |
Works well (keep): 4K–24 MP and 8K JPEG, WebP, animated WebP, 620 images listed instantly, rapid clicking, odd file names, symlinks; memory 23 MB → 41 MB peak → 23 MB.

### GROUP G: Gate, build, repository
**G-01 (RESOLVED, `6a3c5eb`).** The gate was red: text too long in es/fr/pt-BR (`settings-color`), and `tools/golden.txt` held hashes of a different build for 12 pictures; both fixed, 16 pictures that really change regenerated after looking.
**G-02 (RESOLVED, `534fa27`).** `game/src/record.rs` test hung forever when SIGINT was inherited as ignored (background/nohup launch).
**G-03 (RESOLVED, `436090b`).** The lint gate was blind: `cargo clippy --workspace` errored in `px/src/ui.rs:546` (`40.min(r.h.max(40))`) so the shell crate was never linted; `lint.sh` counted only warnings. Now fails on clippy errors; second error in `plugins.rs:254` fixed; baseline 25 (real count after safe auto-fixes). *Remaining:* 25 warnings (11× too many arguments, `type_complexity`, `manual_checked_div`, loop index) to fix by hand; lower the baseline as they go.
**G-04 (CONFIRMED).** `neri-monitor` and `neri-minnow` do not build: they pin `neri-px` tags `px-v3.2.2` / `px-v3.3.0`, at which the package was still called `nemo-px` (`git show px-v3.2.2:shell/px/Cargo.toml`); `neri-px` first appears at `px-v3.3.1`. Fix: bump to `px-v3.3.1`, check API drift, run tests (Monitor has 190 tests, Minnow settings 0). Also `modules.lock` pins view/play at 3.4.0 vs shell 3.4.3: intended or drift? (job 0.18).
**G-05 (CONFIRMED).** `tools/e2e.sh island` fails 2 of 6 checks **when run alone** (passes inside the full suite): test isolation, not a shell bug (F-30). Fix the case to set its own starting state.
**G-06 (CONFIRMED).** Shellcheck (installed to `~/.local/bin/shellcheck`, v0.12.0) reports 72 warnings in `install.sh`, `installer/*.sh`, `tools/*.sh` (56 are SC2034 "unused", many false positives from sourced modules; 6 SC2046, 6 SC2010 `ls|grep`, 3 SC2155…). Not triaged.
**G-07 (CONFIRMED).** Documentation parity: `CONTRIBUTING.md` has no Russian version; `GAMES`, `handbook`, `GLOSSARY`, `QUALITY`, `VALIDATION`, `INSPIRATION`, `HEALTH-JSON` and the ADRs are English only (plan rule 11).
**G-08 (CONFIRMED).** GitHub: repository description still "Nemo: a pixel-art desktop for niri…"; topics include `pixel-art`; outside PR #1 unanswered since 2026-12-04; **do not change anything outward-facing without the user's yes**.

### GROUP B: Functional bugs and gaps carried from earlier notes (state must be re-verified)
| ID | Item | Source | Status | Note |
|---|---|---|---|---|
| B-01 | Night Light "reset page" also resets Do Not Disturb and the caffeine timer | BUG-CAUSES R0.2; job 0.2 | CONFIRMED in code | `config.rs` ≈668 `"comfort"` list holds `caffeineMinutes, caffeineAuto, personality, dnd` |
| B-02 | Searching "caffeine"/"do not disturb" lands on Night Light | R0.3; job 0.2 | CONFIRMED | `setindex_data.rs` 12, 153, 159–161 file them under `comfort`; the launcher picture `?caffeine` shows "settings → night light" first |
| B-03 | Updates page says "everything is up to date" over a failed check | R0.4; job 0.3 | CONFIRMED in code | `updpage.rs` ≈221–228 `total == 0` → "всё обновлено" |
| B-04 | Message pill at the far right in the notch design | R0.8; job 0.4a | REPORTED | not traced |
| B-05 | Free-hand "move modules on the bar" stays on after leaving | job 0.4b | REPORTED; e2e `barfree` passes today | re-test with the real flow (Done, Esc, outside click, closing settings, restart) |
| B-06 | Games page shows a terminal command (asusctl) instead of a button; other pages may too | job 0.4c/d | REPORTED | grep strings for `sudo`, `dnf`, `asusctl`, `flatpak `, `--` |
| B-07 | Companion apps remain on old versions after an update | STATE.md; job 0.18 | CONFIRMED (C-01) | |
| B-08 | A system update ended `dnf exited 127` (2026-12-09) | `~/.local/state/neri/fedora-update.log` | CONFIRMED log; cause not found | 2026-12-08 run was postponed ("on battery", "no snapshot to roll back to") |
| B-09 | LibreOffice presentations scroll far too fast with mouse and touchpad | user, STATE.md | REPORTED; not investigated | niri window rules accept `scroll-factor` (`niri-config/src/window_rule.rs:78`); device `scroll-factor` too; the generated `input.kdl` sets none; root cause (does Impress step a slide per wheel event?) unknown |
| B-10 | Inactive windows are faded to 0.97 for every app incl. video, games, screen share | `config/niri/base.kdl` ≈165 | CONFIRMED | master prompt forbids fading video/games/fullscreen/share without a controllable exception |
| B-11 | Old-name programs remain: `~/.local/bin/nemo`, `nemo-minnow`, `nemo-monitor`, `nemo-monitor-px` | | CONFIRMED | job 0.13 (needs the user's yes and a logout for the session part) |
| B-12 | Screenshot window mode; games not starting; duplicate clock in some bars; Arabic first setup; script widgets not redrawing | master prompt job 0.20 "old reports" | REPORTED, **not re-verified by the audit** | recheck each; the e2e `designs` and others pass today |
| B-13 | File dialogs, downloads, show-in-folder, screen-share picker in GTK/Qt/Firefox/office/Flatpak apps with old `nemo` markers | job 0.17 | REPORTED; user said the portal config "works (perfect)" after a manual fix | the updater fix for everyone is not done (`~/.config/xdg-desktop-portal/niri-portals.conf`) |
| B-14 | Neri Monitor does not build | job 0.12 | CONFIRMED (G-04) | |
| B-15 | Hold-Super shows the cheat sheet (job 0.16); currently a `keyd` rule sends Super+F1 on a quick tap (STATE.md: `/etc/keyd/default.conf`, must ignore `0000:0000` and `0000:0006` or the Armoury Crate button breaks) | job 0.16 | INCOMPLETE | built-in replacement without an external tool is not built |
| B-16 | KDE Akonadi and calendar services run in the background (≈20 agents, ≈330 MB per STATE.md) | STATE.md | CONFIRMED present; memory not re-measured | ask before changing |
| B-17 | Battery `cycle_count` reads `0` in sysfs: must display "Not available" | probe | CONFIRMED | job 1B.13; also battery health ≈81% (73.2 of 90.0 Wh) |
| B-18 | `supergfxd` inactive, `supergfxctl` absent; only `asusd` and `power-profiles-daemon` run; NVIDIA idle 2.4 W, power limit N/A | probes | CONFIRMED | graphics-mode control must hide itself with a reason |
| B-19 | Settings: 29 tabs (target 11); mouse page has pointer speed but no scroll speed; dim description text | `settings.rs` | CONFIRMED | job 1A.1, 0.14 |
| B-20 | First setup has 16 steps (target 4) and shows the jellyfish; asks beginners about niri/modules/services | welcome pictures | CONFIRMED | job 2.1 |
| B-21 | Text engine: `ab_glyph` + `unicode-bidi` + hand-made Arabic table; no shaping for Indic/Thai/etc., no vertical writing; `icons::decode` caps 8192 px | `px/Cargo.toml`, `px/src/rtl.rs` | CONFIRMED | job 1B.9; PR #1 touches fonts/scale |
| B-22 | Binary size headroom 1% (14.5 of 14.7 MiB); ADR 0001 asks 5% | gate output | CONFIRMED | any feature must pay for itself; do not raise the limit to pass |
| B-23 | Notch opening, closing animations, hover: no test; test driver has no `t:hover` | F-53 | CONFIRMED gap | |
| B-24 | The `personality` setting ("рыбка Neri", fish/character) exists | `config.rs 302`, `setindex_data.rs 155` | CONFIRMED | remove or rename with the brand change (jellyfish gone) |

### GROUP D: Design weaknesses (not defects)
- D-01 One notch/island overlap (two components, one top-centre slot); `bar.rs` is 2,327 lines holding every shape.
- D-02 The pixel look is "a property of the code" (ADR 0002), not of a theme file: the new brand (smooth geometric titles, tiles) is a library change.
- D-03 Many independent bar knobs for the same idea (shape, panel style, alpha, notch plate/alpha/colour).
- D-04 Worlds exist only as `bundle.rs` theme files (2 built in: Neri, High contrast); there is no per-World recipe for materials.
- D-05 The compositor patch 0003 (SCHED_RR) is a risk without a watchdog; patches 0002/0004/0005 are Neri-specific.
- D-06 Single maintainer; outside PR unanswered; fork of an active upstream (merge procedure not documented).
- D-07 Scripts and add-ons will need the sandbox before Widget Studio/Add-ons (phase 4).

### GROUP P: Performance and cost facts (measured)
Idle fixtures: 9.4–10.1 MB PSS, 2 wakeups/s, 0% CPU, 19 threads. Live shell (13 h uptime): 17 MB PSS / 27 MB RSS, 22 threads; `neri-agents` 1.8 MB PSS; niri 161 MB PSS. Picker walking 11 big files: 23 → 41 → 23 MB. Whole-desktop idle table, 24-hour soak and the weak-PC proof are **not done**.

---

## 4. What the next Claude must investigate independently (do not trust this audit blindly)

Each item: **inspect → where → why → look for → evidence → success.**
| # | Inspect | Where | Why / what to look for | Evidence to collect | Success |
|---|---|---|---|---|---|
| I-1 | The updater's component model (C-01) | `installer/apps.sh`, `desktop.sh do_stamp`, `shell/src/upinstall.rs`, `shell/updates/`, `cmd.rs` ≈398 | who writes `components`; why apps are missing; does `neri update` (not only `install.sh --update`) plan removals | dry-run output before/after on a fixture home | a plan that never removes installed apps without a yes |
| I-2 | Blur "from outside the component" (V-02) | `px/src/gfx.rs` `pxbox`/`blur_rect`, `bar.rs` module drawing, `render.rs` 186–262, lab `evidence/blur-lab` | the user's report did not reproduce statically: test motion (module added, tasks growing, notch open/close), hover, RTL mirror, fractional scale, `shadow==0` boxes, stale `blur_set` with unchanged hash | per-frame pixel masks of blur-changed vs surface rect | either a reproduced leak with the exact settings, or a documented negative over those cases |
| I-3 | Notch opening/closing and hover | `bar.rs` notch (≈469–620), `testdrive.rs` (add `t:hover`) | no test exists; opening is where blur/plate desync shows | frame bursts at 25 fps | frames with blur but no plate are counted and fixed (V-04) |
| I-4 | Second output | hardware (HDMI) or `sway` headless with two outputs (`tools/smoke.sh`), niri output config | untested by design; check scale mixing, bar per output, wallpaper per output, lock surfaces, popups on the focused output | pictures + zones per output | protocol in `VISUAL-QUALITY-AUDIT.md` §3.3 passes |
| I-5 | Real wallpapers and light themes for readability | `evidence/blur-lab/lab.sh` with photos (the user's `~/Pictures`), `config/themes`, `~/.config/neri/themes` | lab used synthetic stripes and a dark theme | contrast tables per surface/world | numbers reproduced on photos; light theme covered |
| I-6 | Last-good/safe-mode flow end to end (C-04) | `config.rs` 1136–1160, `cfgsnap.rs`, `crashlog.rs`, `app.rs` 935 | what exactly happens on parse failure, partial fields (`Settings::lenient`), crash loop | nested run with corrupt file / panicking script | automatic restore with explanation, tested |
| I-7 | Update, rollback and `dnf 127` (F-08/B-08) | `shell/src/update.rs`, `upinstall.rs`, `sysupd.rs`, `neri-fedora-update`, `~/.local/state/neri/fedora-update.log`, `tools/vm.sh` | never run in a VM this session; exit 127 = command not found: PATH in a timer? | VM run from an old install, log of the failing call | update + automatic rollback proven in a VM |
| I-8 | Display recovery (C-03) | `displays.rs`, `niricfg.rs`, `neri-session-watch`, a real second monitor | revert state in memory only | kill-during-countdown test, unplug test | no path leaves an unconfirmed config active |
| I-9 | Remaining code batches | `CODE-REVIEW.md` batches 3–8; `AUDIT-FILES.tsv` | only 610 lines read fully | update the TSV `review` column | Tier 1 (≈6k lines of security/recovery/untrusted data) all `read-fully` |
| I-10 | LibreOffice scroll speed (B-09) | niri `input.kdl` / window rules, `px/src/wheel.rs`, LibreOffice Impress behaviour | root cause unknown | event counts per notch, with and without `scroll-factor` | per-app factor shipped and the cause written |
| I-11 | Real chat-app notification replies (N-01) | a throwaway Telegram/Matrix/Discord account | only synthetic senders tested | recording of the reply reaching the app | confirmed or capability gaps listed |
| I-12 | PR #1 diff in full (`PR-1-REVIEW.md`, patch in `evidence/pr1/`) | `px/src/gfx.rs` +407, `fonttab.rs`, settings | only description/file list/tests read | golden at scale 1 identical; budgets at scale 1 and 1.5; e2e | safe to merge with authorship kept |
| I-13 | Weak-PC and 24-hour behaviour | `tools/soak.sh`, `tools/budget.sh`, a 4 GB machine/VM | never measured | idle table, memory growth over 24 h | budgets hold |
| I-14 | Things not yet looked at | `neri-greet` fallback login, `neri-agents` automount/screencast (6 unwraps), games layer, minnow firmware, Orca on the settings window, all themes in `~/.config/neri/themes`, installers on other distros (`distros.yml`) | coverage gaps in `AUDIT-TRACKER.md` | tracker rows | no component left at "not started" |

## 5. Backlog (bug fixing and technical improvement)

Priority: **Critical** (data/safety) · **High** · **Medium** · **Low**. "Cause" = confirmed (C) or unknown (U). Dependencies use these IDs. Acceptance and tests are in the cited section of the audit record above and in the job card.
| ID | Issue | Location | Pri | Cause | Dependencies |
|---|---|---|---|---|---|
| K-01 | Updater removes installed apps (C-01) | installer, `upinstall.rs` | Critical | C (symptom), writer U | none (do first) |
| K-02 | Lock fails silently (C-02) | `lock.rs` | Critical | C | none |
| K-03 | Display revert not crash-proof; write errors ignored (C-03) | `displays.rs` | Critical | C | K-05 |
| K-04 | Auto-restore last-good + explain (C-04) | `config.rs`, `cfgsnap.rs` | Critical | C | K-05 |
| K-05 | `write_state()` helper replacing 122 silent writes, safety-critical first (C-05) | `shell/src/*` | High | C | none |
| K-06 | Lint: 25 warnings to zero; keep baseline falling (G-03) | workspace | Medium | C | none |
| K-07 | Monitor/Minnow build (G-04) | their `Cargo.toml` | High | C | none |
| K-08 | Notch message vanishes (N-03, job 0.1) | `bar.rs` 803–860 | High | C (read) | picture first |
| K-09 | Reset scope + search index (B-01, B-02, job 0.2) | `config.rs` ≈668, `setindex_data.rs`, `settings.rs` | Medium | C | none |
| K-10 | Updates headline truth (B-03, job 0.3) | `updpage.rs` | High | C | none |
| K-11 | Wallpaper honesty: validate, fallback, notify, EXIF, skipped-format count, "+N" (W-1,2,3,6,8) | `wall.rs`, `walls.rs`, `px/icons.rs` | High | C | none |
| K-12 | Readability test (job 0.23) + text role floors + alpha floors (V-01) | `px/theme.rs`, `config.rs`, lab | High | C | K-06 helpful |
| K-13 | Material system (job 0.26, V-03) | `bar.rs`, `widgetpanel.rs`, `gfx.rs`, `ui.rs`, `config.rs` | High | C | K-12 |
| K-14 | Blur ghost in opening (V-04) | `render.rs` ≈193 | Medium | C | K-13 or before |
| K-15 | Per-app scroll speed (B-09, job 0.14) | niri rules writer (`config.rs fx_kdl`), Settings mouse page | Medium | U | I-10 |
| K-16 | Inactive-window fade exceptions (B-10) | `config/niri/base.kdl`, `rules.kdl` writer | Medium | C | none |
| K-17 | Script sandbox + click containment (C-07) | `plugins.rs`, `click.rs` | High | C | `SECURITY-DESIGN.md` |
| K-18 | Lock rate limit; polkit honesty; `getpwuid_r`; SAFETY comments; image ceiling; aliasing; IPC-while-locked; RT watchdog (C-06, C-08) | listed there | Medium | C | none |
| K-19 | Adopt PR #1 (I-12) | `px/gfx.rs`, `fonttab.rs` | Medium | n/a | K-06 |
| K-20 | e2e `island` isolation (G-05) | `tools/e2e_cases.py case_island` | Low | C | none |
| K-21 | shellcheck triage (G-06) | scripts | Low | C | none |
| K-22 | Legacy `nemo*` names and GitHub description (B-11, G-08) | `~/.local/bin`, repo settings | Low | C | the user's yes |
| K-23 | Portal/file-dialog updater fix for everyone (B-13) | `config/portal`, updater | Medium | U | I-7 |
| K-24 | Hold-Super cheat sheet built in (B-15, job 0.16) | `keys.rs`, niri binds | Medium | n/a | none |
| K-25 | Re-verify the old reports (B-12) | per report | Medium | U | none |
| K-26 | Battery "Not available" and hardware controls honesty (B-17, B-18) | `power.rs`, `hw`, `gpu` | Low | C | none |
| K-27 | Settings 29→11 pages (B-19, job 1A.1) | `settings*.rs` | High (v1) | n/a | K-13 |
| K-28 | First setup 16→4 steps (B-20, job 2.1) | `welcome*.rs`, `wiz*.rs` | High (v1) | n/a | K-27 |
| K-29 | Text shaping engine (B-21, job 1B.9) | `px` | Medium | n/a | K-19 |
| K-30 | Docs RU parity, ADR translations (G-07) | `docs/` | Low | C | none |
Each K-item must be split into subtasks when started (one logical change per commit), with test and picture named in the commit message.

## 6. Requested features and improvements

**A. Explicitly requested by the user** (sources: master prompt of 2026-12-14/15, `~/neri/PLAN.md`, conversation)
- **Worlds**: complete data-based appearances (palette, type, icons, bar, notch, dock, widgets, popups, notifications, wallpaper, lock); first three: *Neri* (hybrid), *Newspaper*, *Japanese*; preview, apply, undo, save, export, import as one file; never executable. Jobs 3.1–3.3, 3.9.
- **One notch** (island + notch merged): calm closed state with time + one live event (priority: call > recording > timer > message > charging > download > music > time), thin line when maximized, fullscreen option; open pages Now, Calendar, Notifications, Controls, Shelf (+ optional Timers, Notes, Clipboard, System). Job 1A.2.
- **Real notification replies** and actions, history, grouping, snooze, per-app mute, game quiet, DND. Job 1A.3 (reply path exists and is proven with synthetic senders).
- **Beginner-first Settings**, 11 pages (Appearance, Bar & Dock, Widgets, Windows, Notifications, Network, Sound, Screen & Power, Keyboard & Mouse, My PC, System); search, favourites, recent changes, import/export, reset/undo. Job 1A.1.
- **Four-step first setup** (language, look, wallpaper, done) tested with a real beginner. Job 2.1, 2.17.
- **Appearance → Details** (opacity, dim, blur, shadows, corners, gaps, animation speed, hover delay) with live preview, undo, defaults; **separate opacity for launcher, cheat sheet, power menu** (job 0.22: one shared slider exists now). 
- **Cheat sheet**: hold Super to show, release to hide, without an external tool (job 0.16).
- **Independent pointer and scroll speed, per-app scroll** (job 0.14; LibreOffice).
- **Display changes with preview, Keep/Revert, 15 s, revert by default.** Rule 19.
- **Hardware control for the ASUS laptop** (profiles, charge limit, fans, graphics, lights) only where real, "Not available" otherwise. Jobs 1B.12–1B.19.
- **Quick Preview (Space)**, Files, Viewer (AVIF/HEIC/JXL/TIFF/SVG), Player, Screenshot/recording, Login, Minnow, Monitor rebuild. Jobs 1B.2–1B.8, 5.2.
- **Widget Studio, Bar and World Studio, Customize this (right-click), Rules, Share, Add-ons with permissions, Time travel, Undo anything, Why?, Try before apply.** Phases 3–4.
- **Update system that cannot leave you without a desktop** (verify, keep three older versions, automatic rollback, one updates page). Jobs 0.6, 0.18.
- **Weak-PC target** (4 GB, 10-year-old CPU): whole desktop idle < 500 MB (target, unverified). Jobs 0.7, 2.16, 5.7.
- **Brand**: new logo, hybrid look (pixel icons, geometric titles, plain sans), colour tokens, icon tiles, wallpapers, widget family. `BRAND-MIX.md`, group B jobs.
- **Keep**: the old Reef widget look (user prefers it to the rewrite); the pixel look as a selectable World; every look the user likes.
- **Work rules the user set**: no AI, no cloud, no telemetry; English and Russian docs; support Arabic/RTL; nothing pops up unasked; missing readings say "Not available"; one new app at a time; printing stays with existing Linux tools.
**B. Previously discussed and agreed (this audit)**: material system (0.26); readability test (0.23); wallpaper picker honesty (0.25); script sandbox and Privacy page; adopt PR #1; honest lint gate; labelled quick-settings tiles; remove the 8 Hz mark animation with the new logo; rename the "character" setting; installer must detect installed apps; display revert persistence; last-good auto restore.
**C. Design/UX improvements**: unify surface transparency and blur by class; text role floors; blur reveal in step with the plate; tooltips and labels on icon-only controls; empty/error states with next step; "+N" style hidden counts explained; settings text contrast; consistent window open/close motion per World.
**D. Claude's suggestions (not requests)**: a readability meter in Appearance; a safe-mode recovery screen at login with "restore last good"; a Wallpaper-folder health line ("12 files skipped: why"); a `t:hover` and two-output test; notification drafts; a one-page support-matrix table (tested/experimental/unsupported distros); `shellcheck` in the gate; mark each file `read-fully` in `AUDIT-FILES.tsv` as it is reviewed.
For every feature the intended behaviour, components and acceptance criteria are in the job cards (`~/neri/phases/PHASE-*.md`: Today / Where / Build / Edges / Test / Done when / Needs). Read the card before building; correct the card if the code disagrees.

## 7. How to implement (project rules)
1. **Architecture:** shell and apps draw with `neri-px` on the CPU (ADR 0002/0003); blur and shadows come from the compositor; niri stays the compositor and `neri-niri` stays small (≤ ~1,000 patch lines; consider upstreaming). Do not migrate to QML/GTK, rewrite the renderer, or add a GUI toolkit.
2. **Integrate, do not isolate:** new surfaces use the shared `surface()`/material path once 0.26 exists; until then use `ui.frame`/`follow_plate`/`window_plate` consistently and never add a new alpha setting without a floor.
3. **Settings:** new keys go through `defaults.json`, `config.rs` (page keys, clamp, sanitize), `prefs.rs`, search index, EN+RU docs and changelog, migration of old keys. One thing lives in one place with one name.
4. **Text:** Russian source strings are translated at draw time (`tf!`, `i18n.rs PAIRS`); every new string in all 9 languages; run `shot --fit` per language.
5. **Colours/sizes:** from the theme; new hardcoded values need a reason in `tools/exposure-allow.txt`.
6. **Blur/transparency:** blur only for the surface's own rectangle; never raise alpha/blur "until it looks good"; contrast ≥ 4.5:1 text, 3:1 icons on bright, dark and busy wallpapers, blur on and off; fallbacks are opaque-enough plates, never transparent text on an uncontrolled background.
7. **Motion:** Full/Calm/Off profiles; effects measurable; blur must not appear before its plate; never fade video, games, fullscreen or screen share without a controllable exception.
8. **Errors:** nothing fails silently; every error says what, why and what to do; no raw codes; use `write_state()` for state files.
9. **Security:** untrusted data (notifications, images, themes, scripts, network) is size-capped and parsed defensively; spawns use argv, not `sh -c`, except the explicit user-script path; no secrets in files/logs/commits.
10. **Performance:** budgets are tests (size 14.7 MiB limit with 1% headroom; idle PSS ≤ 11–12.5 MB; 2 wakeups/s); report cost with every change.
11. **Accessibility:** keyboard path, AT-SPI name/role/state, reduce-motion, RTL, high contrast.
12. **Tests:** unit test for each rule, golden picture for each state (look at it), e2e in the nested session for anything with a window, budget run; `tools/check.sh --fast` green before every commit.
13. **Documentation:** EN and RU docs and changelog for user-visible change; ADR for architecture decisions; keep this file updated.
**Avoid:** raising `tools/lint-baseline`, budgets or golden hashes to pass a check; screenshotting the live desktop without a yes; restarting the live shell, logging out, uninstalling, pushing or releasing without a yes; bare `./install.sh --update` (C-01); background-launched gates without resetting SIGINT; `cargo` builds in `/tmp` (quota); copying GPL code (Neri is MIT; references are for ideas only; `neri-niri` patches stay GPL).

## 8. Roadmap (phases, order, completion criteria)
**Phase 0: baseline and safety net (days).** Verify the numbers in this file (`git log`, `tools/check.sh --fast`, `tools/golden.sh`, `install.sh --update --dry-run`). Do K-01, K-02, K-05, K-03, K-04, K-07, K-10, K-09, K-08. *Done when:* the gate is green, no dry-run plan removes an app, the lock/display/config paths have e2e proofs, Monitor and Minnow build.
**Phase 1: critical and high bugs (1–2 weeks).** K-11 wallpaper honesty, K-16, K-15, K-18, K-06 (25→0), K-20, K-21, K-24, K-25, K-26. *Done when:* each has its test; `FOUND.md` updated.
**Phase 2: readability and the material system (2–4 weeks).** K-12 (lab as a gate step) → text/alpha floors → K-13 material system → K-14 blur timing → I-2/I-3/I-4 motion and monitor tests. *Done when:* every surface class ≥ 4.5:1 in every World over bright/dark/busy wallpapers and the blur lab shows 0 px outside surfaces and no ghost frames.
**Phase 3: security hardening (parallel).** K-17 sandbox, Privacy page, lock rate limit, RT watchdog, Tier-1 code review finished (I-9). *Done when:* hostile-script test passes; every Tier-1 file `read-fully`.
**Phase 4: integrate contributions and fix foundations of text.** K-19 (PR #1 after I-12), K-29. *Done when:* fractional scales crisp, golden identical at 1.0, budgets hold.
**Phase 5: Version 1 scope (4–6 weeks).** K-27 Settings 11 pages, K-28 four-step setup, one notch (1A.2), notification centre (1A.3), launcher (1A.4), Worlds Neri/Newspaper/Japanese (3.1–3.3), weak-PC proof and a beginner test (2.16, 2.17). *Done when:* the quality bar in `~/neri/PLAN.md` holds and the user says yes.
**Phase 6: brand rollout.** Logo refinement (B.1), tokens (B.2), title font after the user decides (B.3/B.4), icon tiles, replace the jellyfish everywhere (B.9), README art. *Depends on* the user's three open decisions.
**Phase 7: ecosystem and polish.** Apps (Quick Preview, Files, Viewer formats, Player, Screenshot), My PC hardware, installer distro matrix, docs RU, community (PR reply, contributing guide), Phase 4–5 job cards (Studios, Add-ons, Time travel). *Done when:* distro table says tested/experimental/unsupported and the final integration pass (every screen used as a new person) is written up.
Independent in parallel: Phase 3 with Phase 2; K-06/K-20/K-21/K-30 anywhere; Phase 7 docs. Must wait: K-13 before the Worlds recipes; K-27 before K-28; K-17 before any Add-ons/Widget Studio.

## 9. RULES FOR THE NEXT CLAUDE SESSION
1. Read this entire document before modifying the project.
2. Inspect the current repository state (`git status`, `git log`) instead of assuming nothing changed since 2026-12-15.
3. Review the audit findings and verify the important ones before relying on them.
4. Do not repeat the completed audit; investigate the specific open questions in section 4.
5. Follow the roadmap and its dependencies.
6. Do not ignore previously requested features (section 6).
7. Do not introduce arbitrary redesigns or rewrites; keep Rust, niri, `neri-px`.
8. Do not compromise existing functionality or looks the user likes (Reef, pixel).
9. Test every meaningful change (gate, goldens looked at, e2e, budgets).
10. Update this document as tasks complete; tick the checklist below.
11. Record newly discovered issues in `FOUND.md` and here; never silently skip them.
12. Explain technical decisions when choosing between significantly different approaches (ADR).
13. Distinguish verified results from assumptions; use the evidence legend.
14. Never mark incomplete work finished.
15. Project rules from `~/neri/CLAUDE.md`: one job at a time; say what it could break; plain short words, they/them for the user; no helper agents unless asked; never screenshot or restart the live desktop, push, release, delete tags, or log out without a yes; never write passwords or tokens anywhere (two were typed in chat on 2026-12-15: do not use or store them; ask the user to rotate).
Work with initiative and judgment: the user does not want to guide every step, but expects the direction above to be respected.

## 10. Progress checklist (tick as done; add the date and commit)
- [x] K-01 updater keeps installed apps (2026-12-16 `c4576f1`: dry-run test in a throwaway HOME, red before / green after, in the gate; the writer of the short record is still not traced, the update no longer depends on it; NOT yet run on the live desktop, owner has not tried it) · [x] K-02 lock failure visible (2026-12-16: critical card on a refused/ended lock, stderr line; e2e `lockfail` red before / green after, `lock` still 5/5 alone; NOT tested: the no-`ext-session-lock` branch (nested niri has it); no `loginctl lock-session` fallback on purpose; owner has not tried it) · [x] K-03 display revert crash-proof (2026-12-16: `pending-display-revert.json` written BEFORE applying (no record, no change); keep/revert clear it; shell start puts back an unconfirmed layout; detached watchdog `neri-shell display-recover` after 20 s; write errors reported; 5 unit tests + e2e `dispcrash`; NOT done: warning for an output defined in the user's own config.kdl, `neri-session-watch` hook, variable countdown for accessibility; no real monitor change tried; owner has not tried it) · [x] K-04 last-good auto restore (2026-12-16: `cfgsnap::heal_in` at start: unreadable/empty file -> kept aside + last-good back; 3 crashes -> snapshot `before_autorestore` + last-good back; a file that turns unreadable WHILE running is no longer adopted (it reset the whole look to defaults); `mark_good` no longer swallows write errors; cards explain each; 4+ unit tests, e2e `heal` and `hotbroken`; NOT done: "failed first draw after a change" trigger, "Try again" button, wrong-type/huge-value edge tests beyond lenient parsing; owner has not tried it) · [~] K-05 `write_state()` (2026-12-16 slice 1 done: `write_atomic` fsyncs and uses unique temp names (its old shared temp name made concurrent writers fail: unit test red/green); `config::write_state` says what/why/where; settings saves use it and alert once a minute, and a failed save is not remembered as saved; e2e `savefail` red/green. STILL OPEN: displays.rs (K-03), cfgsnap `mark_good` (K-04), crashlog, session, upinstall, and the other ~100 `let _ =` writes, safety-critical first) · [x] K-07 Monitor/Minnow build (2026-12-16: both moved to `px-v3.3.1`; `cargo build --release --locked` passes, Monitor tests 189 pass; committed LOCALLY in ~/neri-modules/neri-monitor and neri-minnow, not pushed; not installed or run; Minnow has 0 tests; the Monitor warnings (5) are left)
- [x] K-08 notch message (2026-12-16: reproduced as a picture first; `bar::island_covers` — the island never suppresses an embedded dynamic notch; 5 new golden pictures bar:*-note looked at (float, pills, hug, panel, standalone notch); island e2e passes alone. NOT done: the pill is beside the clock, not centred, and a long title is clipped (R0.8); do-not-disturb / fullscreen / two-screen edges not pictured; owner has not tried it) · [x] K-09 reset/search (2026-12-16: page_keys fixed (caffeine -> power, personality -> notif, comfort = night light only), 7 index entries repointed, tab keywords cleaned, 2 permanent guards + regression test (red on the old data, green now), 3 golden pictures looked at; NOT done: "reset says what changed, with Undo", hidden-hardware controls edge; owner has not tried it) · [x] K-10 updates headline (2026-12-16: see K-10 commit; owner has not tried it) · [~] K-11 wallpaper honesty (2026-12-16 slice 1: `wall::probe` refuses empty/fake/missing/unsupported files at `set_wall`; a chosen file that fails to load falls back to the palette wallpaper with a card (once per file); picker counts skipped formats (avif heic gif bmp tiff jxl svg ico) and explains "+N"; unit tests, e2e `wallfail`, golden `walls-skipped` looked at. EXIF orientation (W-2) done in slice 2: `wall::orientation_of`/`upright`, loader + picker thumbnails + preview, unit test with a hand-built EXIF JPEG (not pictured). STILL OPEN: 8192 px limit, a deleted-after-choosing check at load time (covered by the fallback), the notification after a successful set, per-tile broken marks; owner has not tried it) · [~] K-12 readability test + floors (slice 2, 2026-12-16, owner said yes: `GLASS_FLOOR` 0.86, `PLATE_FLOOR` 0.90, text-role floors 6 / 4.5 in `Theme::readable`, config clamps, default glass 0.86, hint colours fixed; lab 241 -> 95 of 533; 134 golden pictures moved and a sample looked at; before/after sheets in `~/neri-previews/readability/` (README there); NOT installed on the desktop: held until the owner has looked. Remaining: widgets (K-13), busy-wallpaper extremes, icons/borders 3:1. Slice 1: the LAB exists and is in the gate: `tools/readability.py` renders 37 surfaces with and without text (`shot --transparent --no-text --text-json`), lays them over bright/dark/busy/two-tone wallpapers, blurred and not, and measures every text run against what is behind it; baseline `tools/readability-baseline.json` = 241 of 532 text runs under 4.5:1 (worst: widget clock 1.0, popup net 1.1, power menu 1.2, cheat sheet 1.3, notification time 1.8); ratchet: may only improve, checked to fail on a regression. NOT done: icons/borders (3:1), alpha floors, text-role floors, the fixes themselves (next: K-13 material system), the custom-theme and every-World matrix; the busy wallpaper is a harsh worst case)
- [ ] K-13 material system · [ ] K-14 blur timing · [ ] K-15 scroll speed · [ ] K-16 fade exceptions · [ ] K-17 sandbox · [ ] K-18 small security items
- [~] K-19 PR #1 (2026-12-16: integrated LOCALLY: merge commit `49f5e68` keeps the contributor wowori's commit `463e796` as a parent; main merge `a7496a6`; all 344 golden pictures byte-identical at scale 1 except the two Fonts pages (looked at), gate green, e2e suite green (2 isolation failures of my own new cases fixed), 12 clippy warnings. The integration also made the font-picker fixture machine-independent. NOT done: a real 1.25/1.5 screen, idle/CPU cost of device-size text at scale 2, the module repos' px pins, the reply to the author (draft in PR-1-REVIEW.md) and any push: all need the owner's yes. SIZE: the binary is now 14.62 of 14.75 MiB (0.3 % headroom; ADR 0001 wants 5 %): the next feature needs a reclaim (translation tables as data, cargo bloat) or a limit move with a reason: owner's decision) · [ ] K-06 clippy 25→0 · [x] K-20 (island passes alone) · [x] K-21 (shellcheck 0.12 was installed all along; error level passes; 186 findings reviewed: 86 at warning level, none changes behaviour; ratchet `tools/shellcheck-baseline` = 86 added to the gate) · [ ] K-22 (needs the owner's yes) · [x] K-26 nothing to fix yet · [ ] K-23 · [ ] K-24 not started (needs a real keyboard) · [ ] K-25 · [ ] K-29 · [ ] K-30 · [ ] K-27 Settings 11 pages · [ ] K-28 four-step setup
- [ ] Version 1 scope (phase 5) · [ ] brand rollout (phase 6, after the user's three decisions) · [ ] ecosystem (phase 7)
- [x] live desktop updated to `e38f167` (apps kept)
- [x] gate green, lint gate honest, recorder test fixed (`6a3c5eb`, `534fa27`, `436090b`)

## 11. Appendix: how to re-run the labs
Nested real-compositor lab: `~/The project of a life time/evidence/blur-lab/lab.sh LAB.py OUTDIR` (needs `ROOT=$HOME/yami` release build, `grim`, a Wayland session; it starts a nested niri with a throwaway home and prints nothing to the live desktop; `LAB_BASE=defaults` uses product defaults, otherwise the user's own `shell.json` minus widgets/personal keys). Scripts: `lab2.py` (surfaces over wallpapers), `lab4/5.py` (blur position), `lab7-notification-sender-test.py`, `lab8–11.py` (wallpaper), `lab12/13.py` (frame bursts). Contrast helper: `tools/contrast-probe.py`. Heavy builds and clones: `~/.cache/neri-audit/` (safe to delete; 5 GB).

### 1.6 The live desktop update of 2026-12-16 (owner said "commit and install here")
`./install.sh --update --yes --files --view --play --shot` from `~/yami` at commit `9d18115` (K-01..K-04, K-05 slice 1, K-08..K-10). Dry run first: nothing removed, rollback point made. Log `~/.cache/neri-audit/logs/install-2026-12-16.log`. Checked after: `neri-shell --version` 3.4.3, one shell and one agents process, `msg ping` answers, `install.json` lists all components, no `safe-mode` or `pending-display-revert` file. NOT checked: the owner has not looked at the desktop since; no screenshot of the live desktop was taken. Nothing was pushed.

### 1.7 Card 0.4 and K-20 (2026-12-16)
- 0.4 (b) done: the bar arrange mode now ends on `close_all()` and on switching to the default placement; `barfree` asserts it (red before, green after; the driver gained the `editbar` zone kind). The old "barfree then designs fails" did not reproduce (both pass).
- 0.4 (a) deferred to card 1A.2 (the notch redesign): the message pill is beside the clock, not centred. 0.4 (c) deferred to 1B.15 (graphics switch button: hardware write). 0.4 (d) written as a list in `~/neri/FOUND.md`.
- K-20: `tools/e2e.sh island` passes alone today (6/6 checks, 2026-12-16): the G-05 failure no longer reproduces; kept open only until the full `all` run is repeated. `lock` and `lockfail` are excluded from `all` (they leave the nested session locked).

### 1.8 K-06 progress (2026-12-16)
Clippy baseline 25 -> 12 (`tools/lint-baseline`). Fixed: index loop, sort_by_key, manual checked divisions (shot, icons, dev i18n), `as_chunks`, identical `if` blocks, manual prefix strip, two complex types (aliases), field-after-default, and the variant `Act::NotifAct` -> `NotifAction` (e2e strings updated; dnd/actions/lockfail pass). Left: 11 "too many arguments" (bar.rs x4, popups, keys, settabs, px gfx x2, vicon, dev art) and 1 large enum variant (`dbus::TrayEv::Upsert`): each needs a small struct, not an `allow`.

### 1.9 K-05 slice 2 (2026-12-16)
Update and rollback code no longer swallows write errors (`upinstall.rs`): the settings copy for an older version (`snapshot_settings`) is a Result and an update/rollback to an older version stops if it cannot be written; the install-record staging and restore report failures; `restore_settings` keeps its snapshot unless the keys were written; a forced install against a failed signature is recorded BEFORE it happens and does not happen if the record cannot be written (the message promises the record). The lock marker (`lock.rs flag`) and the session-restore list (`session.rs`) report failures to the log. Proof: `upinstall` unit tests pass; updater scenario `module-files` passes 42/42 (rollback, settings kept). `failures` scenario is red on the code from before this session too (see ~/neri/FOUND.md). Still open under K-05: crashlog panic-hook writes (best effort by design), ~80 less critical `let _ =` writes.

### 1.10 K-18 slice 1 (2026-12-16): IPC while locked (F-49)
`ipc.rs`: while `st.locked`, only ping/lock/restart/quit/reload/profile/night/caffeine/media/t: are run (`locked_ok`, unit tested). e2e `lock` now sends launcher/settings/power/wallpaper while locked and checks nothing opened and the wallpaper setting did not change: RED without the gate (the wallpaper did change while locked), green with it. Still open under K-18: lock rate limit, polkit "wrong xN" honesty, getpwuid_r, SAFETY comments on 48 unsafe blocks, notification image ceiling, aliasing in lock draw, RT watchdog, poisoned-mutex unwraps.
K-18 slice 2: lock rate limit (C-06): `lock::lock_delay` (0,0,0,1,2,4,8,10 s), `st.lock_wait`, Enter refused while waiting with a countdown line; unit test; e2e `lock` (three wrong passwords -> wait; an attempt during the wait is not made and the text stays): RED with the delay disabled, green with it. NOT done: "fail closed if PAM cannot start" (not examined).
K-18 slice 3: `neri_px::paths::user_name_of` (getpwuid_r, thread-safe, unit test incl. 8 threads) replaces `getpwuid` in `pam.rs` and `agents/polkit.rs`; the 3 `REPLY.lock().unwrap()` in the polkit agent recover a poisoned lock; `dbus::image_data` bounds the array length before copying. Still open under K-18: polkit "wrong xN" honesty, SAFETY comments on ~48 unsafe blocks, aliasing in `lock.rs draw_lock`/`render.rs`, RT watchdog.

### 1.11 K-16 and K-26 (2026-12-16)
- K-16: `config/niri/base.kdl`: after the 0.97 inactive fade, a later rule sets `opacity 1.0` for video players, PiP, games (steam_app, gamescope, `.exe`) and `is-window-cast-target`. niri validates the config (checked with `niri validate`, 26.04-neri.6; the gate's niri-config step). NOT tested in a real session; "controllable" part = the app list is editable in this file; no setting yet.
- K-26: nothing to fix today: the shell shows no battery cycle count yet (card 1B.13 will, and must say "Not available" for 0), and the graphics hint already hides itself without `asusctl` (test in `gpu.rs`). Rule recorded for 1B.13/1B.15.

### 1.12 K-23 / card 0.17 (2026-12-16)
`agents::is_ours`: a portal file marked `# nemo:` or `# yami:` is taken over and rewritten (it was left alone, so apps kept asking for a file window that no longer exists: the cause on this machine); the installer's removal branch accepts the same marks. Unit test of the marker rule. NOT done from the card: the "file windows" line in `neri doctor`, repair on start when the file window points at something missing, a VM upgrade-from-Nemo run, the app-by-app open/save checks.

### 1.13 K-24 (2026-12-16, owner's word)
The owner says K-24 (cheat sheet on a Super press) is done. What exists in the repository: no built-in implementation (no code that reacts to a Super tap or hold). What exists on this machine: `keyd` is active with `/etc/keyd/default.conf` (a quick tap of Super sends Super+F1), the external-tool solution the card wants to replace with a built-in one. Recorded as "works for the owner via keyd"; the built-in version (no external tool, works on any machine) is still open unless the owner says otherwise.

### 1.14 Three new reports from the owner (2026-12-16, evening). NOT started: recorded for the next work order
| ID | Report (the owner's words, paraphrased) | Pri | What is already known (leads, none verified today) |
|---|---|---|---|
| K-31 | In a terminal, Ctrl+C logged the owner out of the desktop (happened at college, on the owner's own machine). | **Critical** | `HANDOFF-NEMO.md` 4b: on 2026-12-06 the login session once ended while niri kept running; a Ctrl+C reaching tty1 was suspected and `stty -isig` on tty1 was added; "the cause is not proven". Look at: how niri/neri-shell are started (greetd, `tools/neri-session-watch`, the start loop in `niricfg.rs`, `shell-exits.log`), whether a terminal's SIGINT can reach niri or the session leader, the 143 = SIGTERM rule in `crashlog.rs`, journal of that session. Needs the owner's description: which terminal (kitty?), was something running, what the screen did. |
| K-32 | Running `.exe` files is one of Neri's most important features and it did not work today. | **High (headline feature)** | Game layer: `shell/game` crate, `umu-run`/Proton, `.exe` MIME association (card 0.17 mentions fixing "the `.exe` association"), `neri-game`, LATER L11 (installer flow never proven end to end), L15 (`.msi`), `~/.local/share/neri/runners/GE-Proton11-16` exists. Look at: what happens on double-click in Files and on `neri-game run`, whether `umu-run`/Proton/bwrap/Vulkan 32-bit are present (`neri doctor games`), the logs. Needs: which `.exe`, how it was started, what was shown. |
| K-33 | The system monitor app (Neri Monitor, formerly Nemo Monitor) is supposed to be on the system but the owner can never find it. | **High** | Monitor is NOT a component of the installer (`install.json` components: core files view play shot login games look) and it was on hold ("P5 on hold", K-07: it did not build until today). So it is probably simply not installed, and has no launcher entry. Look at: how the installer should offer it (component, `.desktop` file, launcher/app grid entry, bar "vitals" click target), whether an old `nemo-monitor` binary or desktop file is left (`~/.config/nemo-monitor` exists), name consistency. Decide with the owner: install it by default or as an option. |

### 1.15 Size decision (2026-12-16, owner said yes to "reclaim or raise the limit": reclaimed)
Dependencies are built with `opt-level = "s"` (`shell/Cargo.toml`, ADR 0001 addendum): binary 15.33 -> 14.11 MB (13.4 MiB), headroom 0.3 % -> 8 %, idle PSS 9.7 -> 9.3 MB, goldens identical, deck performance unchanged. The limit did not move.

### 1.16 New standing track from the owner (2026-12-16): K-34 general bug hunt
"General bug fixing and looking for bugs or glitches or this type of thing everywhere across the desktop." **Timing (owner, 2026-12-16): it starts when the foundations phase (Phase 3 in `MASTER-PLAN.md`) is complete, not before; until then bugs are only fixed when met on the way.** Then a standing job between feature jobs, not a single item: (1) run the whole e2e suite and the updater scenarios regularly and read every failure; (2) render every surface in every language and scale (`shot --fit`, `--scale 1.25/1.5` now that PR #1 is in) and LOOK at them for clipping, overlap, wrong colours; (3) exercise the bar, notch, dock, launcher, settings pages, popups and widgets in the nested session with odd input (empty, huge, RTL, rapid clicks, two monitors via the nested lab); (4) read `neri doctor`, the journal and `crashes.log` for panics and warnings; (5) fuzz the parsers (themes, import, desktop files); (6) every bug found gets a failing test first, a fix, and a line in `~/neri/FOUND.md`. Findings that are not fixed go to FOUND.md with a repro.

### 1.17 K-31 findings (2026-12-16, evening): the Ctrl+C-proof session was never installed on this machine
- Cause (high confidence, not reproduced by a real Ctrl+C): `niri-session` is the session leader on tty1 and waits in `systemctl --user --wait start niri.service`. A SIGINT/SIGQUIT delivered to tty1's foreground group ends the wait, the script goes on to stop niri and the session closes: a logout (`tools/neri-session-watch` says the same). Neri already has the fix: `neri-session` (wrapper ignoring INT/QUIT, stopping niri on HUP/TERM) started by neri-greet 3.4.3 (`wrap_session`). On this machine `/usr/local/bin/neri-greet` is 3.4.2 from Dec 9 (0 references to the wrapper) and `/usr/local/lib/neri/neri-session` does not exist: the root half of the installer ("the login screen changed ... needs sudo") has been pending since the update.
- Proof the wrapper works: with stubs for niri-session and systemctl, SIGINT+SIGQUIT to the whole process group leave wrapper and child running; SIGTERM calls `systemctl --user stop niri.service` and the wrapper ends.
- Today's journals: seven boots; six ended with a normal systemd shutdown (niri's SIGTERM at those ends is the shutdown), boot -3 ended abruptly at 12:05:35 (no shutdown lines) after a process with a 5.8 GB memory peak: a hang or power loss, unrelated to Ctrl+C. The owner's exact incident time is not known.
- NOT done: the root install. The agent's attempt to run sudo steps was refused by the safety classifier; `tools/install-session-wrapper.sh` does it (backup, atomic binary replace, wrapper, SELinux label, restore line); the OWNER must run it, then log out and in. Not proven end to end (needs a real logout).

### 1.18 K-32 findings and fix (2026-12-16, evening): .exe files did nothing
- Cause (confirmed on this machine): `~/.config/mimeapps.list` mapped all four Windows-executable types to `nemo-game-exe.desktop` (Exec `nemo-game open %f`, a program that no longer exists). `neri-game register` (run by the installer on every update, `installer/build.sh:108`) replaced a default only when it was empty or `neri-game-exe.desktop`, so the Nemo-era default was kept as "the person's choice". `neri-game doctor games` was all green (Proton GE-Proton11-16, umu, gamescope, 32-bit Vulkan): the stack was fine, the double-click went to a dead program.
- Fix: `launch::is_ours_or_stale` (empty, neri-, nemo-, yami-game-exe.desktop are ours; anything else stays), and `register` removes the stale nemo/yami desktop files. Unit tests (the rule; the desktop file's Exec). Applied on this machine with the fresh build (`neri-game register`: 4 types now open with `neri-game-exe.desktop`, stale file gone; mimeapps backup in the agent scratchpad).
- NOT done: a real `.exe` run through Proton as proof (not launched on the owner's screen; try a double-click on e.g. `~/Games/Nivalis Nights/Nivalis Nights.exe`; "Nivalis Nights" is also not in `neri-game list`, only being-a-dik); the installed `~/.local/bin/neri-game` is still the old build until the next update (the association itself does not depend on it); L11 (installer flow end to end) and L15 (.msi) stay open.

### 1.19 K-33 findings and what was done (2026-12-16, evening): Neri Monitor was never installed
- Cause: Monitor is not an installer component. On this machine only `~/.local/bin/nemo-monitor-px` (the old frozen pixel edition, Nemo name) existed, with no launcher entry; the installer only has cleanup code for old Monitor names (`rename.sh`). It also did not build until K-07 (today).
- Done on this machine: the module's own `install.sh` (user level) built and installed `~/.local/bin/neri-monitor` (24.6 MB) and `neri-monitor-px` (11.7 MB) and `~/.local/share/applications/neri-monitor.desktop` (valid; "Neri Monitor", System): it should now appear in the launcher. NOT launched on the owner's screen; not checked that the launcher lists it. The old `nemo-monitor-px` binary and `~/.config/nemo-monitor`, `~/.local/share/nemo-monitor` (old recorder data) are left (K-22 / owner's yes).
- NOT done (the durable fix): a `monitor` installer component (`components.sh`, `modules.sh m_repo/fetch_list`, `modules.lock` needs a SIGNED TAG for neri-monitor: tagging is the owner's call, `build.sh do_install_bins`, `.desktop` and uninstall in `apps.sh`, first-run setup list, an updater scenario). Owner's decision still needed: installed by default, or an option? (the binary is 24.6 MB and builds in about 5 min).
- Found on the way: `neri-game-exe.desktop` had `MimeType=...;;` (an empty, invalid entry): fixed (test asserts the line shape), re-registered here.

### 1.20 K-33 durable fix (2026-12-16, owner: "no signed modules or anything from me, you can do it")
`monitor` is now an installer component: signed tag `v3.4.3` of `neri-monitor` made with the release key and verified against `keys/allowed_signers` (crate versions bumped from 0.1.0 to 3.4.3, commit `191b0fd`, pushed with the tag); `modules.lock`; `components.sh` (id, name, description, user-level), `modules.sh`, `build.sh` (build + install lists), `apps.sh` (`do_monitor`: the launcher entry from the module; drop when unticked), `prebuilt.sh` (optional: older archives have none), `backup.sh`, `uninstall.sh`; the first-run apps page has a `neri-monitor` row (4 goldens looked at); K-01 keeps an installed monitor on update. Default: ON (the owner expected it to be there). Proof: the real updater scenarios `module-monitor` (install, update, rollback, update again; launcher entry present) and `module-files` pass, 46 checks; dry run on this machine shows build + launcher step and no removal. NOT done: release packaging of the monitor (`tools/dist.sh`: deb/rpm/arch per program; prebuilt archives) at the next release; the monitor's own `--version` (it opens the window: never call it from scripts); migration of the old `~/.config/nemo-monitor` data; `neri-monitor-px` is not installed by the installer (the frozen edition).

### 1.21 Doctor checks for K-23 / K-31 / K-32 (2026-12-16)
`neri doctor` has a "what opens what" section (`doctor.rs handlers`): the `.exe` default and the program its entry starts (dead -> ✕ with `neri-game register`), the portal file / file windows (old or not pointing at neri-files -> ✕ with `neri-shell config portals`; a foreign file is left alone), the login screen (the installed greeter must contain the wrapper's name and `/usr/local/lib/neri/neri-session` must exist, else ✕ with `tools/install-session-wrapper.sh`). Pure parts unit-tested (`exec_program`, `judge_handler`, `greeter_knows_wrapper`). On this machine today: .exe ✓, file windows ✓, login ✕ (waiting for the owner to run the script, K-31). Closes the "doctor line" part of card 0.17.

### 1.22 Nivalis Nights froze the machine (owner report 2026-12-16 ~22:27): findings and the memory guard
- What the evidence says: the double-click now reached neri-game (K-32 fix). `umu-run` started the game twice at 22:27 (no game profile: plain `umu-run`, no limits). The game's own `Player.log` (in `~/.local/share/neri/prefixes/default/drive_c/users/steamuser/AppData/LocalLow/ION LANDS/Nivalis Nights/`) shows Unity 2020.3.44, Direct3D 11 on the INTEL iGPU (not the software renderer), "VRAM 11699 MB", and it stops right after `GameSceneManager -> Logo_Screen | LoadAreaRoutine`: the white screen is its logo scene never drawing. The window was mapped fullscreen 1920x1080 through xwayland-satellite at 22:27:55; at 22:29:35 at-spi logged blueman-applet "unresponsive"; the journal ends at 22:29:54 and the kernel logged nothing (no GPU hang, no OOM message). Earlier the same day boot -3 ended abruptly at 12:05:35 right after a shell scope with 12 min CPU and a 5.8 GB peak. So: a user-session-wide stall, most likely memory (the game reports 11.7 GB shared video memory on a 16 GB machine that also ran other apps) or CPU starvation; NOT proven (no kernel log survived).
- Fix (guards the desktop whatever the cause is in the memory family): `shell/game/src/guard.rs`: the game runs under `systemd-run --user --scope -p MemoryMax=<RAM minus max(1.5 GiB, RAM/6)> -p MemorySwapMax=<=2 GiB>`; a killed game is reported ("stopped: went over the memory it may use ..."). Tested: unit tests; an integration test that runs a real hog on a pretend 1 GiB machine (cap 512 MiB): killed in 1.3 s; earlier by hand: MemoryHigh alone does NOT kill a no-swap hog (it crawls forever), a hard MemoryMax kills it at once. `systemd-oomd` is active on this machine but did not save the session.
- NOT done / NOT known: whether memory was the cause (if the game still freezes the desktop with the guard, the cause is CPU/GPU: next steps `CPUWeight`, `PROTON_USE_WINED3D=1`, windowed mode, `DXVK_HUD`, Player.log); the long first start (prefix/shader preparation, no "preparing..." message yet); the owner has not tried the game again (do NOT run it unattended: it froze the machine).

### 1.23 The readability guard became a setting (2026-12-16, owner: "allow me to be lower in opacity than 86, why can't I")
`readabilityGuard` (default true; `config.rs`, `style.json` key, `Theme::new_unguarded`, `Theme.plate_floor`, `bar::plate_alpha(.., guard)`, toggle on the colors page, index entry, docs EN/RU, defaults.json): off = the old ranges (glass 0.15, popup/launcher 0.2) and the palette's own text colours. Floors for the quiet roles raised to 7:1 / 5.6:1 (lab: 96 -> 60 of 535 texts under 4.5:1; was 241). Tests: `the_readability_guard_sets_how_see_through_panels_may_be`, the plate rule. Also fixed a test of mine that failed only inside `tools/test.sh` (throwaway runtime dir, no user bus): the hog test now skips unless a scope can really be made.


### 1.24 Session of 2026-12-17 (owner asleep: "finish these only")
- Readability guard at ANY opacity: panels keep the owner's opacity (sliders back to 15 %); text on a see-through panel gets a backing (`Canvas::scrim`, `theme::scrim_alpha`, `SCRIM_FLOOR` 0.80; `bar::scrim_for_class`, also used by `shot`). Lab at 30 % opacity: 403 failing text runs with the guard off -> 113 with it on (default look 60, unchanged; remaining = desktop widgets, K-13). `tools/readability.py --low [--guard-off]` measures it; sheet `~/neri-previews/readability/compare-30-percent.png`. Plates with no opacity of their own keep 0.9 under the guard, so the golden pictures did not change. Not tried by the owner.
- K-18: `// SAFETY:` on all 45 unsafe blocks; polkit: a broken helper is `Out::Broken` (own message, no retry, not "wrong xN"), 1 test with fake helpers; alignment check before the two shm u32 casts. Still open: fail-closed when PAM cannot start, RT watchdog, aliasing review.
- K-06 done: clippy 12 -> 0 (small structs; baseline file 0). K-11: `wall::size_ok` refuses > 80 Mpx / > 32768 px with its size (unit-tested; picture not looked at). Still open in K-11: per-tile broken marks, notification after a successful set.
- K-05 slice 2: meaningful writes now report (niricfg rollback, kitty include, report files, marks); recolor_tpl no longer overwrites a hand-edited file when its backup failed (NOT unit-tested). About 150 other `let _ =` are cleanup deletes or test cleanup and stay.
- K-30: Russian twins of ADR 0001-0011 + index, in the docs parity check (19 pairs). The other EN-only docs (handbook, GLOSSARY, QUALITY, GAMES, VALIDATION, HEALTH-JSON, INSPIRATION) are still open.

### 1.25 The screen-following keyboard: audit, engine, limits (2026-12-17, the owner away; commit `82f8c89`)
**Hardware and platform (measured here):** ASUS TUF F15 FX507VV, `asus::kbd_backlight`, ONE colour zone; colour goes through asusd (`xyz.ljones.Aura.LedModeData`, readable and writable, 0-14 ms per write, no root). niri on Wayland; capture is `grim` (wlr-screencopy): 61-72 ms per capture whatever the size (the compositor's copy dominates), not reported by niri as a screencast, so the privacy indicator does not flicker. Analysis of a 96x54 picture: 0.26 ms. So the cost of the feature is the capture, and the way to be light is to look less often when nothing changes.

**Audit of the first version (found in my own code, not guessed):**
1. Pale colours were thrown away: a hard HSV cut-off (saturation < 0.22) made a cream or pale-yellow page count as grey/white. Fixed: chroma-weighted votes in OKLab (smooth), regression test `a_pale_yellow_stays_a_pale_yellow`.
2. Hue-only analysis ignored lightness and used HSV, which is not perceptual. Fixed: OKLab/OKLCH throughout.
3. The glide mixed RGB channels (red to green passes through brown). Fixed: glides in OKLab, step count by the size of the change.
4. Sampling was driven by the shell's 1 s tick (really ~2 s). Fixed: its own thread, 0.5 s on AC / 1.5 s on battery, up to 3x slower while the screen is static, a focus change pokes it at once.
5. Brightness followed the screen's mean brightness (swings). Fixed: lightness comes from the colour itself inside a per-profile band; coverage decides how far the colour takes over from the neutral tone (a logo on black stays dark, a chart on white gives a hint).
6. Thresholds were fixed. Fixed: perceptual (delta-E 0.02 = just noticeable); small changes are filtered (gain 0.35-0.6), scene changes pass at once; hue hysteresis (a new hue must be a third stronger).
7. Stale work: one worker thread, instructions read through and only the newest acted on (a restore is never skipped); no queue can grow.
8. The bar and widgets are part of what grim captures (Neri's own purple); the focused-window weighting (x3, or "window only" mode) keeps them from leading. NOT fixed: a "selected region" or "selected window" mode.
9. Pixel format: grim's PPM is RGB, no BGR/stride issue (checked in `ppm_pixels`, with a test).

**Done:** OKLab engine (`kbdlab.rs`, 17 unit tests incl. the Firefox-yellow regression, pale yellow, grey stays grey, tiny red cursor on blue, white page with chart, dark interface, palette with shares, focused window leads, gamut fit keeps hue and lightness); five profiles (accurate/natural/vivid/cinematic/subtle) with a test that they differ as named; settings: one extra button ("light style"); `neri-shell kbd-probe FILE.ppm | --live` prints palette, shares, target and each profile as text (nothing saved); docs (CONFIG rows en/ru, changelog).

**NOT done / not applicable (honest):**
- Per-zone and per-key lighting, a keyboard layout preview, spatial mapping: this keyboard has ONE zone. Needs different hardware to build or test.
- Windows/macOS capture, HDR, display-change handling, capture-permission portal (XDG portal/PipeWire): this is niri + grim; HDR is not in play. A portal-based capture would show a screen-share indicator every second: rejected on purpose.
- LED calibration (white point, gamma, per-channel correction): needs a colourimeter or eyes on the real keys; not guessed.
- Selected-window / selected-region modes, per-application preferences, saveable profiles, per-monitor profiles, a graphical diagnostics page: not built (the owner asked for light settings; they can come if wanted).
- Latency end-to-end and CPU use of the sampler on the live desktop: NOT measured (that needs the owner's screen); analysis (0.26 ms) and device writes (0-14 ms) were measured.
- The static back-off and the focus poke are unit-covered only in their pure parts (delta-E, glide plan, follow gain); the thread loop itself was not exercised against the real screen.

### 1.26 The keyboard feature made light, and its colours improved (2026-12-17, the owner away)
**Measured on the live desktop before (feature on, screen mode):** neri-shell 0.4 % of a core, `grim` (children of the shell) 3.5 %, asusd 0 %, niri 2.9 % (includes its normal work and the screen copies). Cause: a grim process per look (54 ms of CPU each, whatever the scale), polled.
**Done:** `kbdcap.rs` captures in-process with wlr-screencopy v3 (`copy_with_damage`: answered only when the screen changed, so a static screen costs nothing; per-look shm buffer given back at once; ~5000 pixels read); verified against a NESTED throwaway niri (never the live screen): same palette as grim, a whole `kbd-probe --live` process start plus one look = 2.6 ms of CPU. Two threads: the sampler (capture, analysis, filtering) and the animator (the only one talking to asusd; time-based eased fades, interruptible; identical bytes are not re-sent). Settings: update rate (eco 1 s / balanced 0.5 s / fast 0.25 s) and on battery (slower = twice as seldom and stop below 20 % / same / off); the sampler sleeps when nothing is to be looked at.
**Real bug found by measuring:** niri reports `tile_pos_in_workspace_view = null` for every TILED window on this machine, so the focused-window lead never worked for tiled windows. `kbdgeo.rs` now places the focused tile from the column layout (gaps 8, `center-focused-column "never"`, lone column centred, the view offset carried as niri scrolls: least scrolling) - 6 tests. NOT verified against niri's real view offset on screen (only the logic and the config it assumes); if the focused-window lead looks wrong on a scrolled workspace, that offset model is the first suspect. A neri-niri patch exposing the real tile position would remove the guess.
**Colour engine:** dark tinted scenes (a blurred wallpaper behind a translucent terminal) now vote by relative tint and keep their tint when lifted to a visible glow; the scene's brightness shapes the glow; a grey focused window no longer drowns its surroundings (the lead depends on the window's own colourfulness). 21 colour tests.
**Wallpaper palette:** `wall::dominant` now uses `kbdlab::wallpaper_accent` (OKLab palette, scored share^0.65 x chroma x lightness, schemes set in OKLCH); the old tests pass unchanged (cloud beats sky, grey gives none, soft colours give something, scheme matters); checked on 12 real wallpapers by eye (greyscale ones give none); two golden pictures (walls-accent, walls-1080) moved because the accent changed.
**NOT measured:** the new live cost (measured after the install, see below); battery draw (the laptop was on AC; powertop and perf are installed if wanted). **Not installed anything extra:** nothing was needed.
**Measured cost of the whole keyboard chain, final (commit 234af94, live desktop, interleaved A/B, 4 windows of 30 s each, balanced rate, AC):** neri-shell 0.27 % -> 0.37 %, niri 1.97 % -> 2.02 %, asusd 0.00 % -> 0.00 %; total 2.25 % -> 2.40 % of one core, difference +0.15 %, inside the window-to-window noise (single windows 0.7-3.8 %). CORRECTION of earlier numbers in this section: the "grim 3.5 %" figure was a bad baseline (taken while the sampler was probably paused by the idle dim, and grim's own cost is not in niri's counter); a first single A/B (+5.5 % niri) was noise: niri's own load swings 30-70 ms of CPU per second with desktop activity. Per look the compositor spends ~4.8 ms for the full output, ~0.6 ms for a 1280x60 strip, ~0.3 ms for a 96x54 region (cost ~ pixels copied: 0.25 ms + 2.2 ns/pixel). Savings kept: damage-driven waits, tiny-damage frames stretch the next look up to 4x, the window-only mode copies only the focused window's region, a battery policy. NOT measured: battery draw in watts (the laptop was on AC).

### 1.27 The wallpaper palette engine (2026-12-18; the keyboard engine was NOT touched)
**Why the old picker failed (traced):** (1) the theme takes ONE accent: surfaces are fixed warm greys mixed with it by 3-12 %, `blood`/`glow`/`ember` are that accent scaled in value; so Tonal / As in picture / Vivid could only differ in one colour's lightness and chroma clamps (the same single colour, relabelled). (2) The applied wallpaper was analysed from `thumbnail(&src, 64, 64)`, which squashes the aspect; the deck from card thumbnails. (3) ICC profiles are ignored by the `image` crate (wide-gamut photos shift slightly): NOT fixed. (4) The cache key already includes the scheme (checked); the deck's per-card accents were made once at open (a mode change needed a reopen): now recomputed on the mode button.
**Done:** `wallpal.rs` (decode at 384 px, OKLab k-means k=12 with farthest-first seeding on every pixel, spread over 8x6 regions, Material's score with chroma^1.5 and lightness weights, per-mode palettes of 5-8 swatches and roles accent/secondary/neutral); `accent2` setting feeding the theme's `bright` (ember) role through `style_value()` colours; the deck shows the palette strip, hex, a mode button and clickable swatches (the preview = what is committed); `neri-shell wall-palette`; 11 engine tests; the old wallpaper tests now exercise the new engine.
**Measured (316 wallpapers, identical 384 px decode for every engine, `abstudy.rs ab_wall_engines`):** coverage / invented swatches / hue error / accent stability: old picker 0.10 / 5.9 % / 19.7 deg / 91 %; shipped OKLab histogram 0.11 / 13.9 % / 17.1 / 96 %; Material 0.56 / 0 / 26.5 / 66 %; Colorice-style 0.98 / 0 / 36.4 / 74 %; Wallrust-style 0.98 / 0 / 24.5 / 63 %; NEW as in picture 0.98 / 0 / 19.4 / 92 %; NEW tonal accent usable on a dark panel 100 %. Real deck renders for 15 categories before/after: `~/.cache/neri/study/compare-wallpapers-*.png`.
**NOT done / honest limits:** the Theme still derives its neutrals from the accent (`Palette.neutral` is made but not used yet); Tonal uses OKLab with tone = (t+16)/116, not full CAM16/HCT; no Felzenszwalb region segmentation (region importance is the 8x6 spread weight); `visible_crop` and `--aspect` exist and are tested but the app analyses the whole picture; no per-mode palette cards with miniature desktops, no remove/adjust/favourite palette controls, no light-theme-specific palette roles; Colorice is GPL-3.0 and Python: used only as an algorithmic benchmark. The categories "small bright accent on dark" and "dark with a vivid subject" picked the same wallpaper in the test set.
