<div align="center">

<img src=".github/assets/neri-logo.svg" width="128" alt="Neri: a pixel jellyfish">

# Neri

A pixel-art desktop for niri, drawn in whole pixels. A fork of [Yami](https://github.com/Trendorin/yami).

[![Fork of Yami](https://img.shields.io/badge/fork%20of-Trendorin%2Fyami-a8a29c)](https://github.com/Trendorin/yami)
[![License](https://img.shields.io/badge/license-MIT-a8a29c)](LICENSE)
![Rust](https://img.shields.io/badge/rust-1.89%2B-a8a29c)
![niri](https://img.shields.io/badge/niri-26.04-a8a29c)
![Platform](https://img.shields.io/badge/platform-Linux%20%C2%B7%20Wayland-a8a29c)

[About this fork](#about-this-fork) · [Install](#installation) · [Screenshots](#screenshots) · [Settings](docs/CONFIG.md) · [Changelog](CHANGELOG.md) · [Русский](README.ru.md)

</div>


<img src=".github/assets/clean.png" width="100%" alt="The Neri desktop as it is: the bar, the clock, CPU and music widgets on the pixel wallpaper">

**Neri** is a desktop for the [niri](https://github.com/YaLTeR/niri) Wayland compositor: dark graphite, one accent
colour, crisp pixel fonts. It began as a fork of [**Yami**](https://github.com/Trendorin/yami) (闇, "darkness") by
Trendorin, and the credit for that foundation is below. Its shell, **neri-shell**, draws the bar, launcher, dock,
notifications, lock screen, widgets and settings itself, in Rust with no toolkit, and idles at about
**10-12 MB of RAM**. The file manager, image viewer, player, screenshots and login screen are apps of their own:
take the whole desktop, or only the pieces your own setup needs. Every app follows the same palette, and updates
arrive signed (as ready binaries on x86_64).

<img src=".github/assets/features-en.png" width="100%" alt="What is inside: a ~15 MB shell, one accent for everything, our own login screen, made for games, files, viewer and player, screenshots, a curtain for streams, signed updates, any distribution, eight languages">

The installer knows eight distributions (it has been tested on Fedora so far); one command:

```sh
bash <(curl -fsSL https://raw.githubusercontent.com/HamzaAkramv15/neri/main/install.sh)
```

Everything it does and its flags: [Installation](#installation).

## About this fork

Neri began as a fork of [**Yami**](https://github.com/Trendorin/yami) by [Trendorin](https://github.com/Trendorin) and its
contributors, and it exists because of their work. Thank you. Neri keeps their MIT license and copyright line
([LICENSE](LICENSE)) and takes its own name and logo, as their license asks of a fork.

**What we took from Yami** (the foundation, kept and still credited):

- the idea and the architecture of a shell that draws everything itself, in whole pixels, with no toolkit, on top of niri;
- the drawing library (now `neri-px`), the palette system and the pixel look;
- the installer, the signed updater with rollback, and the split into a shell plus separate apps (files, viewer, player,
  screenshots, login screen, the patched niri);
- the settings, bar, launcher and widgets that Neri then grew from.

**What Neri is now, on its own:**

- its own name, logo (a pixel jellyfish that follows the palette) and look, its own repositories (`neri`, `neri-files`, `neri-view`,
  `neri-play`, `neri-shot`, `neri-monitor`, `neri-greet`, `neri-niri`) and its own release key: releases are signed by Neri, from 3.2.0 on;
- notifications as an island in the bar, repeats collapsed into one card, muted apps;
- one launcher search for applications, windows, settings, files (an index plus a scan of your usual folders), a calculator,
  unit conversion, emoji and clipboard history;
- updates that explain themselves (what changes, security mentions, restart, reports from GitHub) with a recorded
  break-glass override, and distribution updates (Fedora holds back what can break the system);
- a 12-hour clock, week numbers, Hijri dates, Arabic shaping and right-to-left text, night light, caffeine that survives a restart,
  power profiles on plug and unplug, a high-contrast theme, a keybinding cheat sheet;
- your distribution's own logo in fastfetch, recoloured from the shell's palette;
- a refinement pass on Files (replacing a file keeps the old one in the trash) and on memory (a file window idles at about 8 MB).

Programs, commands and folders are all called Neri (`neri`, `neri-shell`, `~/.config/neri`). An installation made under the
old name moves over by itself; saved themes and exports in the old format still import.

Updates: the built-in updater installs only releases signed with the key in `keys/allowed_signers`, which is Neri's. To
update from source, pull this repository and run `./install.sh --update` (settings are kept, a rollback point is made
first); see [Updates](#updates). Bugs that come from the Yami foundation are best reported to both projects.

## Features

- **Native and lightweight.** Software rendering into shared memory through layer-shell; no
  GPU context, no toolkit, no JavaScript. Fonts are memory-mapped, and redraws only happen when
  something changes.
- **Complete desktop shell.** Bar, app launcher with clipboard history, power menu, lock screen
  (PAM), notification server with history and do-not-disturb, OSD, system tray (StatusNotifierItem
  with DBusMenu), calendar, sound/music/network/Bluetooth/system popups, a power profile switch
  (power-profiles-daemon), Bluetooth devices paired, connected and forgotten right in settings, and its
  own **polkit password window** instead of a Qt/GTK agent. A privacy light on the bar says which
  program records the microphone, holds the camera or shares the screen. Right-click the bar for a
  control panel: clock, volume and brightness sliders, what is playing, quick tiles and the bar's edge.
  Notification cards and the volume OSD go to whichever corner you click on a screen map.
- **Desktop widgets.** Clock, calendar, weather, Bluetooth devices with their battery, the output of your own script, music card with an
  audio-reactive equalizer, and graphs
  for CPU, RAM, temperature and rx/tx network traffic in five styles (bars, line, blocks, wave,
  dots) and four animations. Drag them into place in edit mode (they stick to a grid, the screen centre and each other; Shift drags freely), hide or resize them. Widgets
  without a frame follow the wallpaper under them: dark text on a light spot, light on a dark one.
- **Pixel dock.** Pinned apps and open windows on any edge, window markers, a hover animation to
  choose (grow, wave, lift or none) that steps in whole pixels, a stepped bounce on launch; never, smart (empty workspace) or always hidden.
- **Screenshots.** `Print` freezes the screen under a pixel overlay: area, window or monitor, a
  loupe, pen, frame, arrow, marker, mosaic and numbered badges, a colour picker that copies hex,
  text recognition (tesseract) and QR codes (zbarimg) from the selection; copies
  and/or saves, the notification has a thumbnail and open / show-in-folder.
- **neri-files.** A file manager in the same pixels: tabs, split view, icons and details, places
  in your order (drag, hide, fold), devices that mount by themselves when plugged in (drives and
  cards through udisks2, encrypted ones with a password, phones and cameras over MTP/PTP, iPhone), network shares
  (smb, sftp, ftp, WebDAV, nfs: «connect to a server», addresses remembered without passwords), freedesktop trash, copy/move with progress and conflicts, undo, drag and
  drop, thumbnails, open with. It is also the **file dialog** of every app that uses the portal
  (Firefox, LibreWolf, Chromium, Telegram, Electron, GTK/KDE apps) and answers **show in folder**.
- **Screen sharing.** OBS, Discord/Equibop and browsers get a pixel «what to share» window from the
  shell (monitors and windows); the stream itself comes from niri, through the Neri portal.
- **neri-view.** A fast image viewer and quick editor (rotate, flip, crop, save as, wallpaper),
  real pixels when zoomed, GIF/WebP animation. Photo viewers open as floating windows.
- **neri-calc.** A plain calculator and unit converter in the same pixels (keyboard first,
  history, copy the answer); a module of its own, off the shell's critical path.
- **neri-play.** A video and music player in the same pixels: every format ffmpeg knows,
  hardware decoding, subtitles and audio tracks, a cell timeline, folder playlist in natural
  order, resume where you stopped, speed, frame step, saving a frame, a «pixel» scaling mode.
  libmpv is loaded at run time (the only dependency); the screen stays on while a video plays.
- **Screens.** Settings → screens: drag monitors into place, pick resolution, refresh rate, scale,
  rotation and VRR; applied through `~/.config/neri/niri/outputs.kdl`, reverted after 15 s unless kept.
- **Login screen.** Our own: neri-greet draws the lock screen's face inside niri, greetd (a 650 KB
  daemon in Rust) checks the password and starts the session. No Qt, no SDDM. It follows the shell:
  palette, wallpaper, language, monitors, keyboard layouts; if it ever cannot start, greetd's text
  login takes that one boot, so the machine always lets you in. Settings → system → login screen:
  its wallpaper, veil, clock, user list, power buttons, a preview and how its last start went.
- **Desk mode.** Toggle niri between tiling and a classic floating desktop with DE-style title
  bars, a resize corner on every window, click to focus and raise, minimize/restore and a task
  list in the bar.
- **neri-niri.** Our niri: upstream 26.04 plus a short patch series, built for your CPU (fat
  LTO, `target-cpu=native`): tearing for fullscreen games (async page flips, less input lag), a
  realtime compositor thread so a game loading every core doesn't make the desktop stutter. The
  packaged niri stays as an automatic fallback. See [neri-niri](https://github.com/HamzaAkramv15/neri-niri).
- **Games.** Settings → games: game windows open fullscreen with VRR (and tearing on neri-niri),
  a big shader cache; while a game has focus notifications wait quietly and the power profile
  switches to «performance»; the shell stops redrawing what the game covers. It finds and uses what
  the system has on any distro: ntsync for Proton, GameMode for the focused game, MangoHud in the
  palette (`neri doctor games` lists it all).
- **Every key rebindable.** Settings → keys: all niri and shell bindings by category, press the
  new keys right there (even ones niri itself uses), conflicts are freed and named, add your own
  commands. Keyboard layouts too: by default they follow the system languages (an English system
  gets `us`, a Russian one `us,ru`), any xkb codes and the switch combination are a choice. Written
  to `~/.config/neri/niri/binds.kdl`.
- **One palette everywhere.** Seven presets or any custom accent recolor the shell, wallpaper,
  niri borders, kitty, foot, cava, starship, btop, fastfetch (the Neri jellyfish), Qt/KDE and GTK apps, the browser's menus (its
  own theme stays yours), the pixel cursor and the login screen at once; your own templates
  (`~/.config/neri/templates`) recolour any other app. App icons in the launcher, dock, file manager and tray are
  redrawn as 16×16 pixel art in the palette tones (can be turned off).
- **Qt and KDE apps look like the shell.** Notched buttons, fields, checkboxes and tabs drawn from
  the palette (qt6ct + QSS, KDE apps kept on Fusion instead of Breeze), and their file dialogs open
  in neri-files through the portal, like GTK apps and browsers (Tor Browser included).
- **A curtain for streams.** Super+Shift+H: viewers of a stream, a Discord demo or an OBS recording
  see the frozen screen blurred (or in big pixels, or just the wallpaper), while you keep your
  desktop and a small «hidden» badge. A single shared window is covered too, and notifications
  never reach a recording (settings → services). Settings → screenshots. Needs neri-niri
  (`show-only-in`, `hide-from`); on other niri the windows turn black in the stream instead.
- **Your wallpaper.** Settings → wallpaper: pick an image from a grid of your wallpaper folder's
  thumbnails (or «set as wallpaper» in neri-files and neri-view), fill or fit, pixel cells, recolour it into the accent or the palette tones, darken
  it, or let the palette follow the image. The login screen gets the same picture. With
  [skwd-wall](https://github.com/liixini/skwd-wall) its picks (videos and Wallpaper Engine scenes
  too) become the wallpaper and its palette recolours the rice; nothing to configure on its side.
- **Your bar, any edge.** Top, bottom, left or right: click an edge on the screen map in settings →
  bar → look. A side bar is a column with every module drawn narrow (the clock as hours over
  minutes, icons instead of labels, windows as icons), and popups, menus, the dock and the widgets
  open beside it. Full-width strip, a centred panel of any length, or a floating pill with a gap and
  a shadow; the centre modules sit dead centre. Windows can get rounded corners and any border
  width (games stay square).
- **Crisp on any screen.** The shell, neri-files and neri-view render at the monitor's real scale
  (fractional-scale + viewporter) and upscale their pixels by nearest neighbour, so a 4K screen at
  scale 2 shows sharp 2×2 pixels instead of a compositor-smeared image. Tiny5 is drawn on its 8 px
  grid with no antialiasing (16/24/32 px by screen size).
- **Your fonts.** Settings → fonts: any font for the shell, separately for neri-files and
  neri-view, for GTK/Qt apps (readable sans by default, or pixel everywhere) and the terminal.
- **Pixel motion.** Panels and windows dissolve in on a Bayer dither grid, matching niri's custom
  window-open shaders. Settings → look offers four more patterns (scanlines, noise, diagonal,
  blocks), the cell size, an instant close and CRT scanlines over the panels.
- **Light or dark.** One switch (settings → color, or `install.sh --theme light`) turns the whole
  rice light: the shell, GTK/Qt/KDE, kitty, the cursor, the lock and login screens.
- **A launcher that does more.** Type `2+2*3` for an answer, an app or a window title, `vrr` to land
  on that setting, `>cmd` to run a command, `/name` to find a file at home.
- **Your own bar modules.** Any script in `~/.config/neri/scripts/` that prints text or JSON
  becomes a module or a desktop widget (crypto, GitHub, anything); weather is built in (Open-Meteo,
  bar module and widget); see [docs/CONFIG.md](docs/CONFIG.md).
- **Small comforts.** Reply to a message right from its notification, a night light (wlsunset),
  the programs of your last session reopened at login (opt-in), your themes one click away
  (settings → color → themes), shared as one file or a link (`neri theme export | import`) and the
  whole setup moved to a new system (`neri export | import`).
- **Eight interface languages.** English, Russian, Brazilian Portuguese, Spanish, German, French, Ukrainian and Polish, switchable live in settings; the modules, the login screen and the installer speak them too. Arabic (العربية) is the ninth, in the shell only so far: letters are joined and ordered right to left, about a quarter of the texts are translated, and the layouts are not mirrored yet.
- **Portable installer.** One script for Arch, Fedora (including atomic), Debian/Ubuntu,
  openSUSE, Void, Alpine, Gentoo and NixOS.

## Screenshots

Drawn by the shell and the apps themselves, with made-up data (`tools/readme-shots-offline.sh`).

**Widgets** · Japanese and newspaper designs, a daily quote, moon, countdown, year progress, notes; any size, your own designs

<img src=".github/assets/widgets-en.png" width="100%" alt="Widget designs and new widgets on the pixel wallpaper">

**Bar shapes and the notch** · hugging, notch or pills; hover the notch for time, music, calendar, system and notifications

<img src=".github/assets/bar-notch-en.png" width="100%" alt="The hugging bar with the notch card open">

**Settings → bar** · your bar designs: built in and your own, named, copied, never overwritten

<img src=".github/assets/settings-bar-en.png" width="100%" alt="Settings → bar: the list of bar designs">

**Login screen** · our own greeter: the lock screen's face, greetd checks the password

<img src=".github/assets/login-en.png" width="100%" alt="The login screen: the big clock, the user and the password field on the pixel wallpaper under the veil">

**neri-files** · thumbnails, places, tabs and split view; the file dialog of every app

<img src=".github/assets/files-en.png" width="100%" alt="neri-files: thumbnails, places, tabs and split view; the file dialog of every app">

**Screenshots** · area, window or screen, then arrows, frames, marker, mosaic and badges

<img src=".github/assets/screenshot-en.png" width="100%" alt="Screenshots: area, window or screen, then arrows, frames, marker, mosaic and badges">

**Settings → colour** · seven palettes or your own accent, the whole desktop follows

<img src=".github/assets/settings-color-en.png" width="100%" alt="Settings → colour: seven palettes or your own accent, the whole desktop follows">

**Settings → keys** · every binding by category, recorded live

<img src=".github/assets/settings-keys-en.png" width="100%" alt="Settings → keys: every binding by category, recorded live">

**neri-view** · real pixels when zoomed, quick edits, set as wallpaper

<img src=".github/assets/view-en.png" width="100%" alt="neri-view: real pixels when zoomed, quick edits, set as wallpaper">

<details>
<summary><b>More screenshots</b></summary>

**Settings → updates** · releases, signatures, rollback

<img src=".github/assets/settings-updates-en.png" width="100%" alt="Settings → updates: releases, signatures, rollback">

**Settings → services** · hand any of them to another program

<img src=".github/assets/settings-agents-en.png" width="100%" alt="Settings → services: hand any of them to another program">

**Sound popup** · outputs, volume, microphone

<img src=".github/assets/popup-sound-en.png" width="560" alt="Sound popup: outputs, volume, microphone">

**The desktop** · bar, widgets and the launcher on the pixel wallpaper

<img src=".github/assets/desktop-en.png" width="100%" alt="The desktop: bar, widgets and the launcher on the pixel wallpaper">

</details>

## Installation

One command on a fresh system (it fetches the repository into `~/.local/share/neri/src` and runs
the installer from there):

```sh
bash <(curl -fsSL https://raw.githubusercontent.com/HamzaAkramv15/neri/main/install.sh)
```

or from a checkout: `git clone https://github.com/HamzaAkramv15/neri neri && neri/install.sh`.

On x86_64 with glibc 2.34 or newer (Ubuntu 22.04, Debian 12, Fedora 35 and everything newer) a release installs
ready binaries with a checked signature: no compiler, a few minutes. Anywhere else it builds from source. Where the
distribution has no niri 26.04 or newer yet (Debian 13, Ubuntu 26.04), niri and xwayland-satellite are built once from source: a
compiler and about half an hour. Packages for
Arch, Debian, Fedora, Gentoo and Nix: [docs/PACKAGING.md](docs/PACKAGING.md).

It installs only the base: niri, the shell, a terminal and what the desktop cannot start without. Run it as
yourself, not with sudo: it asks for the password once, where it is needed, and before anything else it says
how long it will take and how much disk it needs. Then log out and pick the **Niri** session (no login screen
on this system: type `niri-session` in the console). The first-run setup meets you there, one topic per screen with every setting of it a click away: the language and style, colour, wallpaper, look, fonts, bar, dock, widgets, windows, keys, niri,
notifications and services, then which [modules](#modules) to add. Open it again at any time with `neri setup`. Running the
same command again later updates and repairs what is there and keeps your choices.

No flag is needed for a normal install; these are for the rest:

| Flag | Effect |
|---|---|
| `--yes` | no questions |
| `--full` | everything now, no first-run setup at the first login |
| `--apply "files view …"` | install exactly these modules (what the first-run setup runs) |
| `--lang en\|ru\|pt-BR\|es\|de\|fr\|uk\|pl` | language of the installer, the shell and the key hints |
| `--palette ID` | `blood` `ash` `sakura` `amber` `venom` `ice` `dusk` |
| `--look ID` | panels: `matte` `glass` `light` `solid` |
| `--font sans\|pixel` | app font: readable sans (default) or the pixel Tiny5 everywhere |
| `--fetch mini\|full` | fastfetch: who, system and desktop (default) or with the hardware too |
| `--no-ID`, `--ID` | with `--full`: a module off or on |
| `--restyle LIST` | what Neri restyles: `all`, `none` or a list of `gtk` `qt` `cursor` `kitty` `fastfetch` `btop` `firefox` `mangohud` `foot` `cava` `starship`; a program left out is never touched (later: settings → color → apps) |
| `--no-sudo` | home directory only: no packages, no system files |
| `--from-source` | build everything here instead of taking the release's ready binaries |
| `--main` | the head of the development branch instead of the newest release (builds from source) |
| `--prebuilt DIR\|URL` | take the ready binaries from this folder or address |
| `--dry-run` | print the plan, change nothing |
| `--no-count` | do not add this machine to the «installs» badge (one anonymous request, [details](docs/SECURITY.md#install-count)); `DO_NOT_TRACK=1` does the same |
| `--uninstall` | remove Neri and its modules, restore the backups and the previous login manager |
| `--update` | rebuild from this tree keeping every setting, no sudo (what `neri update apply` runs) |
| `--no-anim` | disable the installer animations |

What the base install does:

1. Detects the distribution from `/etc/os-release` and installs niri, portals, polkit, PipeWire,
   NetworkManager, BlueZ, power-profiles-daemon, Noto fonts, cliphist, grim, kitty, btop and the night
   light with its native package manager, in one transaction. Names a repository does not carry are reported, not fatal. Enables Bluetooth
   and power profiles, and NetworkManager when nothing else manages the network.
2. Puts the release's ready binaries into `~/.local/bin` after checking their signature, or builds
   the shell with `cargo build --release --locked` (Rust ≥ 1.89; rustup is used when the
   distribution's toolchain is older) when there are none for this system.
3. Installs the pixel fonts (Tiny5, DotGothic16, Terminess).
4. Connects Neri to niri's config with one include line at its top (your config stays yours, what
   you write below the line wins); without a config, or with niri's own starting one left as it was, it
   writes neri's starting config and keeps the old file as `config.kdl.bak-neri-DATE`.

Neri stays out of your drivers and your boot: no session environment for a driver, no module
options, no initramfs. Everything is logged to `~/.cache/neri/install.log`. On NixOS use the flake
instead: a NixOS module for the system half and a Home Manager module for the home half
([docs/PACKAGING.md](docs/PACKAGING.md#nix)).

### Building the shell by hand

```sh
cd shell
cargo build --release --locked
install -Dm755 target/release/neri-shell ~/.local/bin/neri-shell
```

Runtime libraries: `libxkbcommon`, `libpam`. Optional helpers: `pactl`/`parec` (volume, mixer,
equalizer), `playerctl` (media), `nmcli` (Wi-Fi), BlueZ (Bluetooth), `cliphist` and
`wl-clipboard` (clipboard). Nothing is written in Python any more: the palette export is part of the shell.

## Modules

The programs around the shell are separate, each in its own repository. The first-run setup adds and
removes them, and any of them works without the Neri shell: take one into your own setup with
one file and `./neri-files install`, no root needed. The shell's own services, neri-agents (the polkit
and drive password windows, the screen-share picker and portal, automount), come with the shell from
this repository; they run as their own process, so restarting the shell never stops a stream.

| Module | What | Needs |
|---|---|---|
| [neri-files](https://github.com/HamzaAkramv15/neri-files) | file manager, the file dialog of every app, «show in folder» | any Wayland compositor |
| [neri-view](https://github.com/HamzaAkramv15/neri-view) | image viewer and quick editor | any Wayland compositor |
| [neri-calc](https://github.com/HamzaAkramv15/neri-calc) | calculator and unit converter | any Wayland compositor |
| [neri-play](https://github.com/HamzaAkramv15/neri-play) | video and music player | libmpv |
| [neri-shot](https://github.com/HamzaAkramv15/neri-shot) | screenshots: freeze, select, mark up, read text and QR | layer-shell, grim |
| [neri-monitor](https://github.com/HamzaAkramv15/neri-monitor) | a system monitor that explains itself: processes, memory, disk, network, a check-up | egui |
| [neri-greet](https://github.com/HamzaAkramv15/neri-greet) | the login screen | greetd, niri |
| [neri-niri](https://github.com/HamzaAkramv15/neri-niri) | niri with tearing for games and a realtime thread | a build from source |

Their system packages come with them: drives and phones (udisks2, gvfs) with neri-files and the shell,
text and QR recognition with neri-shot. With Steam on the machine the first-run setup also offers `games`
(GameMode, MangoHud).

Every module draws through [neri-px](shell/px), the drawing library in this repository (a module takes
it by the tag `px-vX.Y.Z`), and reads one look: `~/.config/neri/style.json`
for all of them, `style.<module>.json` for what one does differently. Outside Neri a module is
neutral: the system font, rounded corners, soft shadows. The pixel look of the shell is the preset
`neri`, and the keys go down to every colour: [docs/CONFIG.md](docs/CONFIG.md#the-look-of-every-module).

## Resource usage

Measured on one machine (Fedora 45, 1920×1080, niri, 2026-11-20) with `tools/budget.sh` and `/proc` (PSS: shared library pages
split fairly). Idle means nothing open and the screen unlocked; a locked screen roughly triples the shell's memory and wakes it
ten times a second, so it is not counted.

| What | Measured | Limit in `tools/budget.txt` |
|---|---|---|
| neri-shell, idle (bar, dock, widgets, notifications, tray) | 10.1-11.9 MB | 18 MB |
| neri-agents, idle | 2.6 MB | none |
| neri-files window, empty folder | 7.7 MB | none |
| neri-files window, a folder of 30,300 entries | 17-23 MB (0.2 s of CPU to open) | none |
| shell wakeups per second, CPU, threads | 5, 0%, 20 | 15, 2%, 26 |
| binaries on disk: shell, agents, files | 11.6, 5.3, 6.4 MB | 13, 6 MB (shell, agents) |

Not measured yet: start-up and login time, memory with many windows, growth over a full day, battery use, GPU memory. The
numbers here are what one laptop reported, not a promise for yours; run `tools/budget.sh` on your own.

No GPU context, no toolkit, no interpreter; windows are drawn into shared memory and only when something changes. Code a
program has stopped running (its start-up, a closed settings window) goes back to the kernel.

## Keys

| Keys | Action |
|---|---|
| `Super+Space`, `Super+D` | launcher (`Tab` switches to the clipboard) |
| `Super+V` | clipboard: `Ctrl+P` pin, `Del` delete |
| `Super+S` | shell settings |
| `Super+T` | kitty |
| `Super+Shift+Space` | desk mode ↔ tiling |
| `Super+N`, `Super+Shift+N` | minimize window, restore the last one |
| `Super+Q`, `Alt+F4` | close window |
| `Super+F`, `Super+Shift+F` | maximize column, fullscreen |
| `Super+G` | toggle floating |
| `Super+Tab` | overview |
| `Alt+Tab`, ``Alt+` `` | recent windows, windows of the same app |
| `Super+1…9`, `Super+Shift+1…9` | focus workspace, move column there |
| `Super+arrows`, `Super+HJKL` | focus; with `Ctrl` move |
| `Print`, `Super+Shift+S` | screenshot overlay; `Ctrl+Print` monitor, `Alt+Print` window, `Shift+Print` start or stop screen recording (needs `wf-recorder`) |
| `Super+E` | neri-files |
| `Super+Escape` | lock |
| `Super+Shift+E`, `Ctrl+Alt+Del` | power menu |
| `Super+B` | hide the bar |
| `Super+Shift+/` | all key bindings |
| `Alt+Shift` | next keyboard layout (settings → keys → layout) |

These are the defaults: change any of them in settings → keys (`neri-shell binds list` prints the
current set).

In the bar: right click on an empty spot opens the control panel; left click on a task focuses,
minimizes and restores it, middle click closes, right click opens the window menu; scroll over workspaces to switch, over the volume to change it. The
track opens the player (drag its position bar to seek), right click pauses, middle click skips;
the button in the player's header switches it between the cover with the equalizer, the cover
with lyrics, lyrics alone (the sung line lit when the lyrics have timestamps) and a short view.

## The `neri` command

One command for the whole desktop (`~/.local/bin/neri`, the same binary as `neri-shell`);
`neri help` prints it in the palette's colours, `neri help <command>` explains one.

```sh
neri open settings:keys       # launcher clipboard settings[:tab] power lock walls screenshot cal sound media net bt sys profile tray weather privacy
neri palette ash              # list palettes without an argument; a colour: '#3a9fd0'; or wallpaper
neri wallpaper ~/x.png        # own wallpaper; no path: the palette's pixel art
neri restart                  # restart the shell (waits while a game has focus)
neri status                   # what runs: shell, portal, niri, the last update check
neri doctor                   # which programs and D-Bus services are there, what is missing and what it costs
neri doctor games             # ntsync, gamemode, MangoHud: what is there, how to add the rest
neri report                   # an archive for an issue: versions, doctor, journal, configs without secrets
neri ocr image.png            # text from an image (like «text» in the screenshot overlay)
neri theme export ~/my.neri   # the look as one file (import: neri theme import FILE or https link)
neri theme save night         # keep the current look in your themes (list | apply NAME | remove NAME)
neri templates                # render your templates, show what came out (force NAME overwrites one)
neri icons add ~/Downloads/set.tar.xz   # install an icon or cursor set (neri icons NAME, neri cursor NAME)
neri export ~/all.neri        # every setting as one file for a new system (neri import FILE)
neri version                  # every part, the installed commit, the update channel
neri update                   # what is new; apply | list | to X.Y.Z | rollback | status | log | need
```

## Updates

Settings → updates (or `neri update`) checks the repository at login and every 6 hours and shows a card when a
release is out; installing is always your click. The updater keeps its own clone in
`~/.local/share/neri/src` and installs the new version with `install.sh --update` (ready binaries where they fit, else a build)
(settings kept, no sudo). Nothing changes until every part has built, a failed update puts everything back by
itself, and `neri update rollback` returns the programs and configs from before the last update. Channels:
**releases** (`vX.Y.Z` tags) or **every commit** of `main`. The tab shows a small console with the
update log and a progress bar while it runs. An update needs no sudo, so when a new version wants
packages (a new feature's helper) the tab shows them with an **install** button that runs one
`sudo` command in a terminal (`neri update need`, also in `neri doctor`).

Going back is a choice, not a single click: **roll back** opens a list with the previous build
(instant) and the signed releases (`neri update list`, `neri update to 2.1.0`), and only
**install** starts it. Settings an older version does not know are kept aside and come back
when you update again; after any switch the updater makes sure the shell is running.

Releases are signed: once `keys/allowed_signers` holds the author's key, the installed version
accepts only tags signed with it, so a pushed or rewritten tag without the key does not install.
For maintainers:

```sh
tools/release.sh --keygen     # once: an ssh signing key, trusted in keys/allowed_signers (commit it)
tools/release.sh --check 3.1.0 # is everything ready for it: every problem at once, nothing changed
tools/release.sh 3.1.0        # made and signed here first (changelog, versions, modules, binaries, packages), then «publish now?»
tools/release.sh --undo 3.1.0 # takes back a release made here and not published
```

Updates come from this repository over HTTPS; set `updateRepo` to follow a fork instead.

### Fedora system updates

On Fedora the installer also puts `neri-fedora-update` in `~/.local/bin`: it asks dnf what is new and splits it in two. The safe set is
updated; the risky set (kernel and boot, graphics drivers and Mesa, glibc, systemd, SELinux policy, dnf itself, the pieces of your session such
as niri, PipeWire and NetworkManager, and any package whose major version changes) is listed and left for you. `neri-fedora-update` only
checks; `neri-fedora-update --apply` takes a snapshot first when snapper is installed on btrfs, then updates the safe set in one all-or-nothing
dnf transaction and says if a reboot is advisable. `neri-fedora-update --held` shows the rules; `--hold 'python3*'` holds more for one run.

## Configuration

Everything in settings (`Super+S`) is also a key in `~/.config/neri/shell.json`, reloaded live when
edited by hand; one bad value falls back to its default instead of resetting the file. The full
reference is [docs/CONFIG.md](docs/CONFIG.md). From the terminal:

```sh
neri-shell config list                 # every key, * marks what differs from the default
neri-shell config set dockSide '"left"'
neri-shell config set binds '{"terminal": "Super+Return"}'
neri-shell config check                # bad values and unknown keys
neri-shell binds list                  # keybindings: id, keys, action
```

- **Settings tabs**: color, wallpaper, look, animations, fonts, bar (the screen edge on a map, drag module
  chips and separators; spacing at the edges, between modules and around the windows with arrows), widgets,
  dock, windows (gaps between windows and from the screen edges, floating rules, cursor), screens, keys,
  screenshots, games, system, login screen, Bluetooth, notifications (where the cards and the OSD go, on a
  map), services (tray, polkit, portals, covers: each can be handed to another program), updates.
- **niri**: your `~/.config/niri/config.kdl` stays yours: Neri adds one include line at its top
  (`neri niri connect`, `neri niri disconnect` takes it out), and what you write below it wins. The
  line brings `~/.config/neri/niri/neri.kdl`: the shell's keys (`binds.kdl`), window rules, blur and
  games (`rules.kdl`), colours and cursor, screens (`outputs.kdl`) and Neri's niri look (`base.kdl`),
  each switched in settings → system → niri.
- **IPC**: `neri-shell msg <command>`, where the command is one of `launcher`, `launcher TEXT` (with TEXT typed in; `?`, `/` and `>` too), `clipboard`,
  `power`, `settings`, `lock`, `bar`, `stacking`, `minimize`, `restore`, `edit`, `reload`,
  `restart`, `quit`, `settings TAB`, `profile` (next power profile), `popup cal|sound|media|net|bt|sys|profile|tray`, `screenshot [area|window|screen]`,
  `walls` (the wallpaper picker), `wallpaper [PATH]` (no path: the generated pixel wallpaper), `curtain [on|off]` (privacy curtain), `cast-hide` (click a window: its app turns black in screen sharing, or visible again), `night [on|off|toggle|always|schedule|temp K]` (night light: switch, all day or on a schedule, temperature),
  `media play-pause|next|previous|player` (to the player the bar shows; `player` switches to the next one, as a click on its name in the music popup does).
- **neri-files**: `~/.config/neri/files.json` (also from its ≡ menu → settings). `neri-files
  --pick open|save|dir …` is the dialog the portal runs; `neri-files --portal` is the portal and
  FileManager1 service, started by D-Bus; `neri-files --portal-reload` hands it over to a newly
  installed binary without cutting a recording (the installer runs it).
- **Login screen**: `install-system.sh` of the neri-greet module builds it and installs it on a running
  system (sudo once), greetd from the next boot; the first-run setup does the same.
  `neri login sync` hands it the shell's look at once (the shell does that on every change).

## Repository layout

| Path | Contents |
|---|---|
| `shell/` | neri-shell, the Rust Wayland shell (cargo workspace) |
| `modules.lock` | which version of each module this version of the shell installs |
| `config/portal/` | which portal backend serves what |
| `config/niri/` | niri configuration (keybindings come from the shell) |
| `config/kitty/`, `config/fontconfig/` | terminal and pixel font rendering |
| `shell/px`, `shell/agents` | neri-px, the drawing library every module uses; neri-agents, the shell's services |
| `tools/apply-theme.sh` | fonts and widget style for Qt and GTK |
| `fonts/` | bundled pixel fonts (SIL OFL) |
| `install.sh`, `installer/` | the installer: the entry and the order of its steps, one module per job |
| `flake.nix`, `nix/` | the Nix package and the NixOS and Home Manager modules |
| `docs/` | configuration reference, security notes, packaging and Nix (each also in Russian: `*.ru.md`) |
| `keys/` | release signing keys (`allowed_signers`), read by `neri update` and the installer |
| `VERSION`, `CHANGELOG.md` | the release version and what changed in each release (`CHANGELOG.ru.md` in Russian) |

## neri-niri

Upstream niri v26.04 plus a short patch series, built on your machine. It lives in its own
[repository](https://github.com/HamzaAkramv15/neri-niri); the first-run setup builds and enables it, by hand from a clone of it:

```sh
./neri-niri.sh build     # fetch, patch, build (5–25 min), enable from the next login
./neri-niri.sh status    # which niri the next login starts
./neri-niri.sh off       # back to the packaged niri
```

The session starts it through a wrapper that falls back to the packaged niri when the fork rejects
the config or dies right after the start. If the session still does not come up: `Ctrl+Alt+F3`,
log in, `~/.local/lib/neri-niri/neri-niri.sh off`.

## Development

| Command | Does |
|---|---|
| `tools/check.sh` | build without warnings, i18n checks, the English and Russian docs in step (`neri-dev check-docs`), script syntax, niri config, installer dry run (CI runs it too) |
| `tools/test.sh [ARGS]` | `cargo test` in a throwaway home: no test can touch your real `~/.config/neri` or `~/.local/state/neri` |
| `tools/budget.sh [SECONDS] [--live]` | binary sizes, then idle memory, wakeups, CPU and threads of a fresh shell in a nested niri (two fixtures, throwaway home), each against `tools/budget.txt`; `--live` reports your running shell without failing |
| `tools/golden.sh [--update]` | every screenshot target against its recorded hash; `--update` rebuilds the release shell first so it never records stale pictures |
| `tools/power-bench.sh [--seconds 60 --windows 5 --label NAME]`, `--compare A.json B.json` | battery draw and the processes behind it (no root); a difference inside the noise is reported as noise |
| `tools/map.sh [TEXT]` | every source file with its one-line description |
| `neri-shell shot [TARGET…] --lang en [--transparent] -o DIR` | render panels to PNG without a compositor; fails on untranslated text |
| `neri-agents shot`, `neri-files shot`, `neri-view shot`, `neri-play shot`, `neri-shot shot` | the same for each module (the first-run setup is the shell's `welcome:STEP` targets) |
| `tools/check-modules.sh [NAME…]` | every module next to this repository: no warnings, tests, translations, every state in both looks and every language, every text fits |
| `neri-greet shot -o DIR`, `neri-greet --demo` | the login screen offscreen in each state; `--demo` runs it without greetd (password `neri`) inside a nested niri |
| `neri-dev readme-art`, `tools/readme-shots.sh` | the README's logo and cards; real screenshots of your session (empty workspace, plain device names, everything put back) |
| `tools/release.sh X.Y.Z` | a release: everything made and signed here first (changelog, versions, the changed modules' tags, binaries, packages), then one question before it is published; `--check` first, `--push`, `--status`, `--undo`, `--keygen` once for the key |
| `tools/deploy.sh` | build, install to `~/.local/bin` and restart the running shell (refuses while a game has focus); `--modules` adds the modules next to this repository, `--modules-only` installs only them |

## Thanks

- [Trendorin](https://github.com/Trendorin) and everyone who contributed to
  [Yami](https://github.com/Trendorin/yami): Neri is built on their work.
- [Minish777](https://github.com/Minish777) hunts bugs and gaps and writes them up with fixes to
  pick from: player switching, lyrics, the wallpaper picker, the floating bar, weather, app
  templates and more started as those reports, and so did the template audit (#27), the windows
  module in any bar group (#28) and the palette from the wallpaper (#26).

## Made with Claude

Neri is written with the help of [Claude](https://claude.ai) by Anthropic, through Claude Code:
much of the code, the neri-niri patches and the docs came out of those sessions. Every change is
still built, checked (`tools/check.sh`) and used every day on a real machine before it ships.

## License

Code: MIT, see [LICENSE](LICENSE). You may use, change and share it, in your own projects too,
as long as every copy and every substantial part of it keeps the copyright line and the license
text. Bundled fonts keep their own licenses (SIL Open Font License, texts in `fonts/`). Monocraft
is downloaded from its upstream release at install time (pinned version, checked against its
SHA-256). neri-niri is built from upstream niri (GPL-3.0)
with the patches of the neri-niri repository.

The license is for the code and gives no rights to the project's name: a fork or a rebuild goes
under its own name and logo and does not present itself as Neri or as made by its authors.
