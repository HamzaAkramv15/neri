# Apps in the Orbit look: where each one is derived from

The apps are not shown in the video, so every one is derived from the shell surfaces that are. Branches `orbit-look` in `~/neri-<app>-orbit`; shared kit in `shell/px/src/orbit.rs` (branch `apps-orbit`). Every Orbit path is gated by `neri_px::orbit::on()`; hybrid, pixel and plain draw as before.

| App | Derived from | What it got |
|---|---|---|
| neri-files | Settings sidebar and cards, selection pill, tile icons; Control Center glass cards | cards on a window plate, pill toolbar island, tinted line-icon tiles, rounded selection, menus and dialogs as dense popups, Window reveal |
| neri-calc | Control Center quick tiles (keys), Settings cards | glass display card, round keys (accent for equals), pill tabs and chips, toast pill, Window reveal |
| neri-view | bar island capsule, popups | capsule top bar and tool bar, glass strip/info/crop plates, rounded compare panes, Window reveal |
| neri-play | bar island capsule, popups, Settings selection pill | capsule title bar, floating control capsule, round line-icon buttons, accent play disc, round seek and volume tracks with knob, tinted list rows, Window reveal |
| neri-shot | bar island capsule, popups | capsule mode bar and edit bar, round line-icon buttons, pill hints, round loupe and colour sheet |
| neri-shot keyboard (not shown in the video) | the Settings key-chip rows and popups; hint pill from the bar island | every action reachable by key: `?` cheat sheet card with key chips in four groups, hint line per state, keyboard area (Space, arrows, Space), window cycling, letters for modes and tools, `[ ]` colour, `- =` size, Ctrl+P pointer. Key map in `src/keys.rs`, pure and unit-tested (no Alt/Super, so no clash with the compositor binds). Pictures `shot-orbit/help.png`, `anchor.png` |
| neri-monitor | palette and corner style only | no code change: the egui window already reads the look (palette, glass, corner radius). Not restyled further |

Shared: tokens from `neri_px::tokens`, motion from `neri_px::motion` (no ad-hoc timings), integer coordinates, one centring helper (`vicon::centre`), HiDPI drawn straight into the physical buffer (`Canvas::scaled`) so text is sharp at 1.25 / 1.5 / 2.

## Not shown in the video, so a guess
Every layout above (the apps are not in the video). Menu and dialog reveal fades only (no scale).

## Tested / not tested
- Tested here: pictures per app (hybrid vs orbit in this folder), 4x zoom at scales 1.0/1.25/1.5/2.0 for files and calc (zoom/), unit tests of every module (files 97, calc 498, view 12, play 62, shot 53, px 136), px orbit tests (glyph centring, equal gaps).
- Not tested: live Wayland run, light-theme and `--fit` language sweeps, 4x zoom for view/play/shot, neri-monitor under Orbit, the shell gate (`tools/check.sh --fast`, px changes are additive).
- Known: the "root" key in calc shows a pixel-font fallback glyph (pre-existing).
- Integration needs a new px tag; the modules build against it only through a local untracked `.cargo/config.toml` patch.
