# Handbook

How the project is laid out and why. The reasons matter more than the rules: when a rule gets in the way, change the rule with a record in
[`adr/`](adr/README.md), do not step around it. Words used here are explained in the [glossary](GLOSSARY.md).

## Where things go

| What | Where | Why there |
|---|---|---|
| The desktop shell (bar, dock, popups, launcher, settings, lock, notifications) | `shell/src/` (one module per surface or service) | one binary, `neri-shell`, also the `neri` command line |
| The drawing library every program shares | `shell/px/` (`neri-px`) | one look; released with its own tag `px-vX.Y.Z` |
| Background services (polkit agent, automount, screencast, notifications bridge) | `shell/agents/` (`neri-agents`) | they run apart from the shell and must survive its restart |
| Developer tools (docs checks, i18n checks, snapshots, flake lock) | `shell/dev/` (`neri-dev`) | not shipped to users |
| Apps (files, view, calc, play, shot, greet, minnow) | their own repositories, pinned in `modules.lock` | they release and break independently of the shell |
| niri configuration Neri writes | `config/niri/` (templates), the user's `~/.config/neri/niri/` (output) | written files are generated, never edited by hand |
| Install, update, release, packaging | `install.sh`, `installer/`, `tools/release.sh`, `packaging/`, `nix/`, `flake.nix` | the installer stays bash with an install receipt |
| Checks and measurements | `tools/` (`check.sh`, `golden.sh`, `budget.sh`, `e2e.sh`, `widget-audit.sh`, `lint.sh`) | one command before every commit: `tools/check.sh --fast` |
| Reference pictures | `tools/golden.txt` (hashes), made by `tools/golden.sh --update` | a visual change must be looked at before it is accepted |
| Design tokens (colour, type, shape, motion) | `docs/design/README.md` | one place to check before writing a colour or a size |
| Documents | `docs/` (EN and RU twins), `README.md`, `CHANGELOG.md` and `.ru.md` | the twins are checked to be in step |
| Plans | outside the repository (`~/neri/plans/`); decisions that last go to `docs/adr/` | plans change daily, decisions should not |

A new surface is a module in `shell/src/`, registered in the registry, with a shot target in `shell/src/shot.rs`, a golden picture, a settings
page and a row in `docs/CONFIG.md` for every key it adds.

## Naming

- Settings keys are camelCase in `shell.json` (`gameNtsync`), snake_case fields in `config.rs`. Every key has a default and a row in
  `docs/CONFIG.md` and `docs/CONFIG.ru.md`; a test fails when one is missing (`neri config example` is generated from the same table).
- Commands are `neri <noun> <verb>` and read like the thing they do (`neri update check`, `neri doctor games`). Every command has help text.
- Shot targets are `surface:state` (`settings:games-eco`), pictures are named by them.
- Files are lower-case with underscores, one module per file; a module that grows past what one person can hold is split by responsibility.

## Errors and exit codes

Rule 1 of the project: never fail silently. An error says **what happened**, **why** when it is known, and **what to do**; an empty state has
an icon, a sentence and an action. In code, an error path ends in a sentence a person can act on (`explain_fetch`, `charge_error`, `nm_reason`
are examples), not in a raw message from a library or a program.

Exit codes of the command line: `0` done or nothing to do, `1` the work failed or a check found a problem, `2` the command was used wrongly
(help is printed). Output for people goes to stdout; machine-readable output is a flag, never the default.

## Text and languages

- Strings in the source are Russian (the source language) with English in `PAIRS`; Brazilian Portuguese is required for every string
  (`i18n_pt_br.rs`); the other languages fall back to English and are listed in `neri-dev check-i18n`.
- Texts with values use `tf!(ru, en, pt, args…)` so the order of words can differ per language.
- A string that is intentionally Russian in a test or a data table carries `// i18n-ok`.
- Every picture is also rendered in English and in every language to check that text fits (`shot --fit`).

## Tests and the gate

`tools/check.sh --fast` builds without warnings and runs: i18n and docs checks, every panel rendered in English, text fitting, the widget audit,
the golden pictures, clippy (a ratchet: warnings may only go down), `cargo deny`, the size and idle budget, unit tests, shell syntax, the niri
configuration, and the installer dry run. `tools/e2e.sh` clicks the real shell in a nested niri. Both must be green before a commit; CI runs the
first one on every push.

**Pictures must not depend on the machine.** The golden run fixes the clock (`NERI_FROZEN_NOW`), the time zone (UTC), the fonts (only the ones
in the repository), the icons (none), the programs found (none) and the system state (the mock in `shot.rs`: Wi-Fi, battery, graphs). Anything
that reads the real machine inside a picture shows up as a difference on CI; fix it at the source, never by loosening the check.

## Adding a setting

A yes/no or a whole number is one row of the schema (`shell/src/schema.rs`): the field and its default in `config.rs`, the row (label, hint,
search words, page, level, kind), and the rows in `docs/CONFIG.md` and `.ru.md`. The page shows it with `schema::toggle` or `schema::slider`,
the click needs no handler, settings search finds it, and the tests check that the row names a real setting with a default on its grid, that
the document rows exist, and that the default matches the record (`shell/data/defaults.json`: a default changes on purpose or not at all;
regenerate with `neri-shell config example | grep -v '^\s*//' > shell/data/defaults.json`). The games page and the dock size are on the schema;
other pages move over one at a time with identical pictures.

## Changing things

1. Change the code and its tests. If the change is visible, `tools/golden.sh` lists the pictures; look at them, then `--update`.
2. Add a row to `docs/CONFIG.md` and `.ru.md` for a new key; add an entry to `CHANGELOG.md` and `.ru.md` under *Unreleased*.
3. `tools/check.sh --fast`, then `tools/e2e.sh` for anything with a window.
4. Commit with a message that says what changed and why. Deploy to the live desktop with `tools/deploy.sh --modules`; the previous commit is
   the rollback.

## Releases

`tools/release.sh X.Y.Z` makes the version bump, the module tags (signed with the release key), the binaries and the signed tag, then asks before
it publishes. `tools/release.sh --check X.Y.Z` lists everything that is missing without changing anything. A published tag is never moved
(see [ADR 0006](adr/0006-update-trust.md)).

## Using Neri: pages and commands added lately

Short notes for people, not for the code. Each says what it is, where it is, how to use it and what it never does.

### Settings > Network
What: Wi-Fi and the other links in one page. Where: settings, group Connections. How: five sections. **Wi-Fi** has the radio switch, an airplane-mode switch, a scan button and the networks in range; type the password under the network you join. **Saved** networks can connect by themselves or not, and can be forgotten (one confirmation). **Hotspot** is one button: the name is made for you and the password is made by NetworkManager; both show while it runs. **VPN** lists your NetworkManager VPN and WireGuard profiles with connect and disconnect. **Cable** lists each link with its address and speed and has a metered-connection switch. Never: it does not read or show a VPN secret, and a failure is said in a plain sentence, not a raw message.

### Settings > Sound
What: the volume page. Where: settings, group Connections. How: output volume and mute, the output device and connector (speakers or headphones), the microphone with its level and mute, the input device, and a volume and mute for every program that is making sound, with a link to the full mixer. It is the same code as the bar's sound popup. Never: when the sound server does not answer, the page says so; `neri doctor` names the server (PipeWire, PulseAudio or none).

### Settings > Privacy
What: the list of everything Neri sends over the network, and the consent screen for scripts. Where: settings, group System. How: each network use (update check, lyrics, covers, weather) has where it goes and a switch; each script of yours shows what it may do. Never: nothing is switched on for a script by this page unless you press it. See «Script sandbox» below.

### Settings > History
What: the journal of changes as a page. Where: settings, group System. How: it shows when, what, and how reversible each change is. A settings change that can still be undone has an **undo** button; it refuses, and says why, when something newer changed the same value. Never: log out, restart and shut down are listed but never offered for undo.

### `neri history` and `neri undo`
Neri keeps one private journal (`~/.local/state/neri/journal.jsonl`, readable only by you) of changes you could regret: power actions, settings changes (before and after), what the niri config guard did, screen layout changes and updates. `neri history` lists them with numbers. `neri undo` takes back the newest, `neri undo N` takes back number N. Never: it does not undo a change when a newer change touched the same setting (it names the setting and stops), and it does not offer power actions.

### Shortcuts for applications
Where: settings > keys > custom > **add an application**. How: the launcher's own search opens; pick an application and it becomes a shortcut «Launch NAME», and the key recorder opens on it. Every row in settings > keys also has a **second key** field beside the first (for example Super+E and Ctrl+Alt+E for Files); both work. Backspace clears one field, the arrow resets both. A key that another shortcut already has is not taken silently: the first press names who has it, the same keys again replace it, Esc cancels. The shortcut runs `neri-shell msg launch ID [action]`, the same code as a click in the launcher; if the application is gone a card says so. If the application has desktop actions (new window, private window), the next list offers "Launch NAME" and each action. Each row shows a chip, "default" or "yours", and the arrow resets that row; the **grouped** view folds the groups; **add a command** opens a form (name, command, keys) for commands that are not applications; a shortcut whose application was uninstalled is marked "app missing" with a delete button.

### Updates: three buttons and the progress bar
Where: settings > updates. **System** downloads the kernel and system packages and sets them to install at the restart you choose. **Apps** updates the Flatpak apps only. **Everything** does apps first, then the system, then Neri's own release when one is ready. A bar shows how far the whole job is and what it is doing; the buttons are off while it runs. From a terminal: `neri-updates system`, `all`, `apply-apps`. Never: nothing is installed under your open windows; system packages wait for the restart.

### Snooze a notification
`neri-shell msg notif snooze [minutes]` (default 10) takes the newest card off the screen and out of the history and shows it again as a new card when the time is up. There is a key action «Snooze notification» in settings > keys, unbound until you give it a key. Never: it does not delete the notification. On a card, the clock button opens a small menu (10 min, 30 min, 1 hour, 3 hours, until 9:00 tomorrow); right click snoozes for 1 hour, middle click until 9:00 tomorrow, and the card that comes up says when it will be back. With the island a notification is the pill first: its card drops on hover or click (`neri-shell msg notif expand` does it from the keyboard) and folds back 400 ms after the pointer leaves; see `notifStyle`, `notifDropOn`, `notifQuiet`, `notifAlwaysDrop`.

### Keyboard colour modes
For ASUS keyboards, settings > devices > power, off by default. Three modes say what the keys follow: **window** (the default) follows the window you are working in, as it looks on screen, with blur and transparency counted; **screen** follows the whole picture on the screen; **program** follows the kind of program (terminal green, browser blue, game red, and so on). A second choice, the look (accurate, natural, vivid, cinematic, subtle), says how the colour is made, and the update rate and the on-battery choice say how often it looks. `neri-shell msg kbd-repaint` sends the colour again by hand; it is also sent after the machine wakes. Never: nothing is stored or sent anywhere; it is off on the lock screen.

### Script sandbox
What: a script for the bar or a widget can say what it needs, and then it runs with only that. Where: the first lines of the script carry `# neri-needs: net, sys, read:/path, write:~/path`; what is allowed is switched on at settings > Privacy. How: inside bubblewrap the script has no network, no home folder, no session bus and no display unless you allow it. `neri sandbox check NAME` shows what a script asks and what it may do; `neri sandbox run NAME` runs it inside. NAME is a file in `~/.config/neri/scripts`. Never: secrets such as `~/.ssh` can never be granted; permissions belong to the script's text, so a replaced or edited script has none until you allow them again; a sandboxed script cannot name a `click` command. Limit: a script with no `neri-needs:` line keeps running as before, unrestricted, and the Privacy page lists it as such; the sandbox needs the `bubblewrap` package.

### The config safety net
What: a bad niri config cannot take the desktop away. How: every write of a part of neri's niri config (`~/.config/neri/niri`) is checked with `niri validate` as a whole; if it would break the config, the file is put back and the reason is kept in `~/.local/state/neri/niri-rejected.txt`. After every good write a last good copy is kept. `neri niri guard` brings that copy back when a hand edit broke the config, keeping the broken one beside it; the login screen runs it before niri starts, with a time limit. Limit: it checks with the `niri` program; where that is not found nothing is checked.

### Widgets with a plate only where needed
settings > widgets > without a plate > «a plate where it is needed» (`widgetAutoPlate`, off by default: a widget you left bare stays bare). The shell looks at the wallpaper under each bare widget; where neither light nor dark text would reach 4.5:1 contrast, that widget gets its plate and padding by itself. Calm wallpapers keep the clean bare look. Never: a widget that already has a plate is left alone.

### Keep what plays opaque
`keepPlayingOpaque` (on; a key in `shell.json`, no switch on a settings page, see `docs/CONFIG.md`): the fade of windows you are not looking at skips any program that is making sound, such as a video in a browser tab or a game. The shell writes a window rule while the sound plays and removes it when it stops. Never: it does not change windows that are silent.

## Budgets

The shell's size and idle cost are limits in `tools/budget.txt`; they change only by a recorded decision
([ADR 0001](adr/0001-binary-size-budget.md)). A feature that costs idle time is on demand, not always on.

## Ratchets

A ratchet is a number that may only go down, kept in a file next to its script: clippy warnings (`tools/lint-baseline`), colours written into
the code instead of the theme (`tools/exposure-baseline`). When you fix some, lower the number with the script's `--update`; raising it to make
a check pass is never the answer.
