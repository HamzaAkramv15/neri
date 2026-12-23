# Glossary

| Word | Meaning |
|---|---|
| **Neri** | the desktop: a shell for niri written in Rust, with its own apps; a fork of Yami |
| **niri** | the Wayland compositor Neri runs on (scrollable tiling) |
| **neri-niri** | the small niri fork with the patches Neri needs (tearing, screencast-only layers) |
| **shell** (`neri-shell`) | the program that draws the bar, dock, popups, launcher, settings, lock screen and notifications; also the `neri` command line |
| **agents** (`neri-agents`) | background services next to the shell: polkit agent, automount, screencast portal, notification bridge |
| **module** | an app or component with its own repository, pinned in `modules.lock` (`neri-files`, `neri-view`, `neri-calc`, `neri-play`, `neri-shot`, `neri-greet`, `neri-niri`, `neri-minnow`) |
| **neri-px** | the drawing library (canvas, fonts, icons, `Ui`, themes) every Neri program uses |
| **surface** | anything the shell draws: a bar, a popup, a widget, the lock screen |
| **registry** | the one list of actions and providers that the bar, dock, launcher, search and settings share |
| **provider** | something that supplies data to be shown (a weather widget, a script) |
| **widget** | a small surface on the desktop; one surface per widget |
| **golden picture** | a reference screenshot (stored as a hash) of a shot target; a change must be looked at before it is accepted |
| **shot** | `neri-shell shot`: renders a surface to a PNG without a display |
| **gate** | `tools/check.sh --fast`, the one command before every commit |
| **budget** | a measured limit (binary size, idle memory, wakeups per second) kept as a test |
| **doctor** | `neri doctor`: explains what is wrong on this machine and what to do |
| **frozen picture environment** | the settings of the golden run (clock, time zone, fonts, icons, system state) that make pictures identical on every machine |
| **lite mode** | the mode for weak or virtual machines: no blur, no animations |
| **Eco / Hybrid** | the laptop's graphics mode: dedicated GPU off (battery) or available |
| **Keep/Revert** | the 15-second confirmation after a display change; no answer reverts |
| **ADR** | architecture decision record, in `docs/adr/` |
| **Minnow** | the desk companion (an ESP32 with a small screen) that reacts to the desktop; its own repository and plan |
