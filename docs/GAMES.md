# Games

`neri-game` is the game list and the launcher (P2 of the plan). It never downloads or installs anything by itself; what is missing is shown by
`neri doctor games`, with the command that adds it.

## The list
One file per game in `~/.local/share/neri/games/ID.json`:

```json
{ "id": "being-a-dik", "name": "Being a DIK", "kind": "native", "exe": "/home/me/Games/BeingADIK/BeingADIK.sh",
  "gpu": "discrete", "env": { "MANGOHUD": "1" } }
```

| Field | Meaning |
|---|---|
| `kind` | `steam` (Steam starts it), `windows` (umu-launcher and a Proton runner, a prefix of its own), `native` (a Linux program) |
| `gpu` | `auto` (the system's way), `integrated` (kept off the dedicated card), `discrete` (the dedicated card; if it is off or without a driver the game runs on what works, and doctor says why) |
| `env` | variables you set for this game; they win over everything else |
| `fixes` | variables that made a failed start work; written by the launcher, not by hand |
| `runner` | a Proton runner by folder name; empty means the newest found |

```
neri-game list                                  the games on the list
neri-game scan                                  add the games of Steam's library
neri-game add "Name" /path/to/program [--windows|--native]
neri-game info ID                               the file, the variables it starts with, the command, or why it cannot start
neri-game run ID                                start it
neri-game wrap %command%                        Steam's launch option for a Steam game (card, fixes, log, retry)
neri-game diagnose LOGFILE                      what the table of failures says about a log
```

The log of each game is `~/.local/state/neri/games/ID.log`.

## Settings per game, and presets
`neri-game set ID KEY VALUE` (or the games page in settings: click a game's name to open all its settings, play, preset and card on its row) changes one game; `neri-game set ID help` lists the keys.

| Key | Values | What it does |
|---|---|---|
| `gpu` | auto, integrated, discrete | the card (see `neri doctor games`) |
| `window` | default, fullscreen, borderless, windowed | through gamescope |
| `scale`, `upscale` | 25..100 %, fsr / nis / integer | drawn smaller and scaled up |
| `fps` | 0, 10..500 | frame cap (gamescope; MangoHud when there is no gamescope) |
| `sync` | auto, ntsync, fsync, esync, none | the Proton synchronisation variables |
| `shader_cache` | system, game | a cache folder of the game's own |
| `overlay` | off, fps, full | MangoHud |
| `gamemode`, `backup_saves` | on, off | GameMode; copy the saves after the game ends |
| `runner` | a folder name | which Proton runner |

`neri-game preset ID NAME` sets several at once and leaves the card, the runner, your own variables and the saves alone:
**balanced** (GameMode on, a cache of its own), **performance** (fullscreen through gamescope at 85 % with FSR, NT sync),
**quality** (the picture as the game makes it), **compatibility** (a window, no tricks, the old sync, no GameMode: for a game that will not start).
A tool that is not installed (gamescope, MangoHud, GameMode) is said, never fatal: the game starts plain.

## Why a game will not start
`neri-game check ID` runs the steps of a start one by one and names the first that fails (program, permission, umu, runner, 32-bit Vulkan, display,
the dedicated card, what the last log said); `neri-game doctor` does it for every game, and the games page shows the failing step under the game.

## Installers
`neri-game install SETUP.exe [NAME]` runs an installer in a sandbox (bubblewrap): the system is read-only, your home folder is hidden, only a prefix
of its own is writable, the network is off unless `--net`, and the window is shown through the Wayland socket only (no session bus, no sound server,
no keyring). Before it runs, the SHA-256 of the installer is shown and any checksum list next to it (`SHA256SUMS`, `*.sha256`, `MD5SUMS`) is checked:
a changed or missing file stops it (`--force` to run anyway). When it ends well, the programs it left in the prefix are listed and the biggest is put
on the game list with that prefix. A sandbox limits the harm a bad installer can do; it does not make a bad one good.

## Stopping a game
A stop signal to `neri-game` (SIGTERM, Ctrl-C, hangup) is passed to the game's own process group as SIGTERM; a game still alive after 3 seconds gets SIGKILL, the group only, nothing else on the machine. Unit-tested with a child that ignores SIGTERM; not tested with a real Unity game.

## Recording, saves, a desk for games
- `neri-game record start [SECONDS]|save|pause|toggle|stop|status`: with gpu-screen-recorder an instant replay (the last seconds are kept in memory;
  `save` writes them to `~/Videos/neri-replays`; a replay buffer cannot be paused, per the program's manual), with only wf-recorder a plain recording.
  The shell shows its red dot while one runs and stops it when the screen locks. Starting is always your own act. Keys: `Super+Alt+R` saves the
  replay, `Super+Alt+Shift+R` starts or stops it (settings → keys). The flags and signals were taken from `gpu-screen-recorder`'s manual and tested
  against a stand-in process; a real recording was not made on this machine, because it would record the live screen.
- `neri-game saves ID backup|restore|list` and `backup_saves`: Ludusavi copies the saves (it knows where thousands of games keep them). Not installed
  by Neri: `flatpak install flathub com.mtkennerly.ludusavi`.
- settings → games → «games on a desk of their own»: games open on a workspace named `games`; do-not-disturb and the performance profile already
  follow the focused game.

## Any Windows program: just click it
A `.exe` opens with `neri-game open` from the file manager, the browser's download list and the launcher, with no question asked. A Windows
program cannot run natively on Linux: something has to translate it. Neri uses Proton (Wine with the graphics and compatibility fixes games need)
through umu-launcher, and hides all of it: one shared hidden Windows folder (`~/.local/share/neri/prefixes/default`) for programs you only click, a
folder of its own for each program you add to the list. If it fails you get a notification with the cause.

```
neri-game prepare      once: fetches the Proton-GE runner (about 600 MB, checked against the release's checksum, which shows the file is whole
                       but not who made it) and installs nothing else; umu fetches its own small runtime the first time it runs
neri-game register     makes .exe open with neri-game (the installer does it; a program you chose yourself for them is left alone)
```

**What runs with which rights.** A program you click that lives in your own folders (your games, your tools) runs with all your rights, in the shared
prefix: Wine can read your files, as any program you start can. A program that **looks like an installer or came from the internet** (its name says
`setup` or `install`, it is a `.msi`, or it lies in `~/Downloads`) is sent through the sandboxed install flow instead: your home folder hidden, a prefix of
its own, checksums checked. `.msi` files are not claimed by Neri yet (no one has seen `umu-run` run one here).
`neri-game install SETUP.exe NAME -- /S` runs an installer silently (everything after `--` goes to it) and, when it ends well, puts what it installed
on the game list with its prefix.

## When a game does not start
The launcher reads the log. A game that dies within 25 seconds with a known cause is started again (at most twice) with that cause's fix, and the fix
that works is kept in the game's file. Causes with no fix of their own get a sentence that says what to do.

| Cause (the log says…) | What happens |
|---|---|
| Direct3D 11 could not start on Vulkan | again with `PROTON_USE_WINED3D=1` (OpenGL) |
| no usable Vulkan (the 32-bit loader is the usual reason) | again with `PROTON_USE_WINED3D=1` |
| ntsync failed | again with `PROTON_USE_NTSYNC=0` |
| Direct3D 12 device failed | advice: choose the dedicated card |
| a Windows library is missing | advice: `protontricks vcrun2022` / `dotnet` |
| the prefix is damaged | advice: rename its folder |
| no X display | advice: start xwayland-satellite |
| the 32-bit OpenGL driver is missing | advice: install 32-bit Mesa |
| too few memory maps | advice: `sysctl vm.max_map_count` |
| an anti-cheat that Linux does not run | advice |
| the game crashed / closed at once with no cause / was killed | advice: another runner, the log |

A new failure is one row in `shell/game/src/rules.rs` and one line in its test.

## What the desktop does when a game fails
- the terminal gets the sentence and the log's path;
- the desktop gets a notification (critical urgency, so it is not lost behind a full-screen game): «GAME: did not start» with up to three causes and the log;
- a game that cannot even be started (no program, no Proton runner, Steam missing) says so the same way;
- the shell is not involved in the failure and keeps running.

`tools/game-faults.sh` proves this: fake games fail in every way of the table while a real shell runs on a headless sway, and it checks each exit
code, the sentence, the fix and the notification, and that the shell still answers (`tools/game-faults.sh` needs sway, dbus and the release builds).

## What Neri does not do
No cracks, no key generators, no patched executables, and no help with taking a repacked installer apart. A game you own runs through Steam or its
own installer.

## The Games hub
`neri msg games` opens one window for all of it: your games as covers, a profile drawer per game (the settings above), a performance page and a
couch layout (F1). It only reads libraries and starts programs. A launcher that does not say when or how long you played shows "Not available";
nothing is shown as 0 when it is only unknown. Esc closes the drawer, then the window (keys below). Design and screens: the Orbit look; the same window
draws in the other looks without a change of layout.

### Keys
The whole hub works without a mouse, and a line of key caps at the foot of the window always shows the keys of the pane that has the keyboard.
Four panes: the rail (left), the shelf of covers, the profile drawer and the search box. `Tab` / `Shift+Tab` walk the rail, the shelf and the
drawer; `/` (or `Ctrl+F`) goes to the search, `p` opens the profile of the chosen game and moves into it, `f` is the performance page (and back),
`c` or `F1` the couch layout. On the shelf the arrows move (`Left` on the first column goes to the rail, `Home`/`End`/`PageUp`/`PageDown` jump),
`Enter` plays, `Ctrl+Enter` plays from any pane. On the rail the arrows skip a launcher that is not on this machine and `Enter` opens the row. In the
drawer the first stop is the Play button, then each profile row (a row Steam owns is skipped); `Enter` or `Space` changes it, a text row opens for
typing (`Enter` saves, `Esc` drops). `Esc` is always one step back: the text, the search, the couch layout, the drawer, the performance page, then the window.

### Motion
The window opens and closes with the shared window reveal. The profile drawer slides in from the right and a page switch fades the new page in
(the shared "side" and "page" tokens of `shell/px/src/motion.rs`, scaled by the Animations page); with reduce motion or lite mode there is none.
Nothing animates while the window is shut or still: a frame is asked for only until the move is over.

### More in the hub
* **Libraries.** Steam, native games, the games you added, and (read from their own files, read-only) Heroic (Epic, GOG, sideloaded), Lutris and
  Bottles. None of the three launchers was installed where this was written, so those readers are tested on made-up home folders built from the
  formats they document (Heroic's JSON stores, Lutris's `pga.db`, Bottles' `bottle.yml`); if a launcher changes its files, its games simply do not
  show. Heroic's play times are read from `store/timestamp.json` when it exists (unverified against a real install). Games of these three start
  through the launcher's own command (`heroic://launch`, `lutris:rungameid`, `bottles-cli run`); their settings stay in the launcher.
* **Profile rows.** Beside the older ones: notifications while it runs (as set / silent / shown), the keyboard light style while it runs
  (as set or one of the five styles), launch options and the Proton version. Launch options are words, never a shell: leading `NAME=value` words
  are variables, the rest are arguments after the program's own; `$ ; | & > ( ) * ? ~` and backticks are refused outside quotes with the reason.
  A Steam game's launch options and Proton version belong to Steam ("Set in Steam"). The notification and keyboard choices apply to games that
  `neri-game run` keeps going (a Steam game started through its steam:// address has no Neri process around it, so they do not apply to it). The
  keyboard style only matters when the adaptive keyboard light is on. A game Neri has not listed yet shows what to do instead of an empty drawer.
* **Frame rate.** With "In-game stats" on, Neri starts MangoHud with a log in the runtime folder (memory, not disk; removed when the game ends) and
  the Performance page reads it every two seconds while it is open: the newest value, the average and the slowest 1%. `neri-game fps` prints the
  same line. Nothing is read when the page is closed.
* **Recording.** The switch starts the instant replay (last 30 seconds; it asks which screen or window), "Save the replay" needs
  gpu-screen-recorder, the screenshot button needs the neri-shot module. A missing piece is greyed and says "Not available".
