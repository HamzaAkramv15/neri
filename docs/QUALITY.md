# Quality: what is tested, how, and what is open

## Layers
| Layer | Where | Runs |
|---|---|---|
| Unit and property tests (`proptest`) of parsers and text matching | `shell/src/*`, `shell/px/src/*` | `cargo test`, the gate |
| Golden pictures (205), deterministic: fixed time zone, repo fonts only, no system icons | `tools/golden.sh` | the gate, CI |
| Readability lab: every surface's text against what lies behind it (bright, dark, busy, two-tone wallpapers; blurred and not); a ratchet, text under 4.5:1 may only go down | `tools/readability.py` | the gate |
| D-Bus on a private bus (`dbus-daemon`): the notification service, the tray watcher with a fake item, the music code with a fake MPRIS player | `shell/src/dbus.rs` (`bus_tests`, `tray_bus_tests`), `shell/src/media.rs` (`bus_tests`) | `cargo test` (skips with a note when `dbus-daemon` or `playerctl` is missing) |
| Ratchets: clippy, hard-coded colours, hard-coded numbers, detail audit, binary size | `tools/check.sh` | the gate, CI |
| Kill-the-shell and soak | `tools/resilience.sh`, `tools/soak.sh` | by hand, before a release |
| Smoke test: a real shell on a headless sway, every window opened and closed | `tools/smoke.sh` | CI (`smoke` workflow), by hand in a container |
| Real shell in a nested niri | `tools/e2e.sh` | by hand (niri has no headless mode, so not in CI) |
| Coverage-guided fuzzing (libFuzzer) of the ini, style-file and text-matching code | `shell/px/fuzz` | weekly in CI (`fuzz` workflow, nightly compiler) |
| The same property tests with 50000 cases | `tools/fuzz.sh` | weekly in CI, by hand |

## Notification hint compliance (Desktop Notifications spec 1.2)
| Item | State |
|---|---|
| `GetCapabilities`: actions, body, body-markup, icon-static, persistence, inline-reply | answered, tested |
| `GetServerInformation` (name, vendor, version, spec 1.2) | answered, tested |
| `Notify`: new id; replacing one's own id keeps it; another sender's id gives a new one | tested |
| actions as key/label pairs, an odd tail dropped, at most 8 | tested |
| hint `urgency` (0, 1, 2; default 1) | tested |
| hints `image-data`, `image_data`, `icon_data`, `image-path`, `image_path` | supported (decoded to a 48 px image) |
| markup in summary and body | stripped to text, never rendered; tested |
| a very long body | cut to 8192 characters with an ellipsis; tested |
| `expire_timeout` (-1 default, 0 never) | passed through; tested |
| `NotificationClosed`, `ActionInvoked` signals | sent to the sender only |
| hint `desktop-entry` | the sender's window is found when the card is clicked; tested |
| hint `x-neri-open` (Neri's own) | a click opens a web address, or a plain file or folder in your home (a picture in the viewer); never a program or a hidden folder; tested |
| hints `category`, `sound-file`, `suppress-sound`, `resident`, `transient`, `x`/`y` | **not interpreted** (ignored without error) |

## Open findings, with an owner
| # | Finding | Owner (card) | State |
|---|---|---|---|
| 7 | two version numbering schemes | T5 | done (one version number) |
| 8 | screen reader in the apps | D4 (the bridge is in `neri-px` now), X1 (each app adopts it) | library done; apps open |
| 9 | Arabic about 40 % translated, mirrored layouts in the apps | D4 + a native reviewer | open (shell sheet mirrored and pictured) |
| 18 | battery defaults | B1 | open |
| 19 | the battery picture | PW1 | open |

## Screen reader in the apps
`neri-px` 3.3.0 carries the AT-SPI bridge (`a11y_bridge::Reader`: three calls in an app) and `Ui::note` for hand-drawn rows.
Verified against a real AT-SPI client (`pyatspi`) in a headless sway: the tree has the right roles and names, a press through AT-SPI acts like a click
(in `neri-files` it selects the file and the new state reaches the reader), and every change of state is republished.

| App | State |
|---|---|
| neri-shell (settings window) | done, with keyboard walk and focus ring |
| neri-files | merged to main: toolbar and side buttons, every file row (name, selected); verified with a reader |
| neri-minnow | merged to main; verified with a reader (tree, roles, names, selected state, press delivered) |
| neri-view, neri-play, neri-shot | merged to main; build and pass their tests against `px-v3.3.0`, not run against a reader (view hides its toolbar when idle, so its tree is empty then; shot has its toolbar on one output only) |
| neri-monitor | already has it: it is built on egui, whose AccessKit support is on in its build (not checked with a reader) |
| neri-greet | left alone on purpose (the login screen) |

The apps build against `neri-px` 3.3.0 (signed tag `px-v3.3.0`, `Cargo.lock` updated in each app). `tools/release.sh` meets an existing tag at the next release.
Known weakness: icon-only buttons are named by their icon (`left`, `menu`); real labels come with the tooltips.

## Not done yet
- A check of `neri-view`, `neri-play`, `neri-shot` and `neri-monitor` with a real reader.
- niri itself in CI (no headless mode); `tools/smoke.sh` runs the shell on sway instead.
