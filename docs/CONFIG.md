# Configuration reference

English · [Русский](CONFIG.ru.md)

Everything the settings window changes is a key in a plain JSON file; editing the file by hand
works the same and is picked up live. A key with a bad value falls back to its default (the rest
of the file is kept), unknown keys are ignored: `neri-shell config check` lists both.

| File | Owner | Edit by hand |
|---|---|---|
| `~/.config/neri/shell.json` | the shell; neri-files, neri-view and `neri recolor` read the look from it | yes, live |
| `~/.config/neri/files.json` | neri-files | yes (read at start) |
| `~/.config/neri/style.json`, `style.<module>.json` | the look of every module (the shell writes it from settings → look) | yes |
| `~/.config/neri/scripts/` | **you**: bar modules and widgets from scripts | yes |
| `~/.config/neri/layouts/` | **you**: widget layouts (`*.json`), saved by settings → widgets → layouts → save the current one | yes |
| `~/.config/neri/themes/`, `templates/` | **you**: saved themes, recolouring templates | yes |
| `~/.config/niri/config.kdl` | **you**: Neri only adds one include line at its top (`neri niri connect`), what you write below it wins | yes |
| `~/.config/neri/niri/neri.kdl` | the shell: what that line brings, the parts below that are on in settings → system → niri | no, rewritten |
| `~/.config/neri/niri/base.kdl` | the shell: neri's niri look (input, layout, animations, window rules, environment) | no, rewritten |
| `~/.config/neri/niri/binds.kdl` | the shell (settings → keys) | no, rewritten |
| `~/.config/neri/niri/rules.kdl` | the shell (windows, look, games) | no, rewritten |
| `~/.config/neri/niri/colors.kdl`, `cursor.kdl` | `neri recolor` | no, rewritten |
| `~/.config/neri/niri/outputs.kdl` | the shell (settings → screens) | no, rewritten |
| `/var/lib/neri-greet/look/` | the shell: what the login screen is drawn from (`look.json`: palette, language, monitors, layouts; `wall.png`: the wallpaper), yours since the install | no, rewritten |
| `/var/lib/neri-greet/log/` | the login screen: `greet.log` (its starts, niri's messages), `last` (how the last start went) | no, read with `neri login status` / `log` |
| `~/.local/state/neri/palette.json` | the shell: the derived palette other apps are coloured from | no |
| `~/.config/xdg-desktop-portal/niri-portals.conf` | the shell (settings → services); kept as is once it no longer starts with `# neri:` | through the settings |
| `~/.local/state/neri/install.json` | the installer and `tools/deploy.sh`: version, commit, source, components | no |
| `~/.local/state/neri/update.json` | the last update check | no |

## The terminal

`neri` is the same binary as `neri-shell` (a link in `~/.local/bin`): without a command it
prints the help instead of starting the shell. `neri help <command>` explains one command.

```sh
neri open settings:updates                # a panel: launcher clipboard settings[:tab] power lock walls screenshot cal sound media net bt sys profile tray weather privacy
neri palette | neri palette ash | neri palette '#3a9fd0' | neri palette wallpaper
neri palette show | neri palette export NAME   # every colour with its hex (the {{names}} of templates); the palette as a saved theme
neri wallpaper ~/Pictures/x.png           # no path: the palette's pixel wallpaper
neri restart                              # restart the shell (refuses while a game has focus; --force)
neri caffeine [on|off|toggle|MINUTES|Nh]            # caffeine: no idle lock, no dimming, no sleep by itself, for N minutes or until you turn it off
neri night [on|off|toggle|always|schedule|temp K]   # night light: switch it, keep it on all day (always) or back on its schedule, set the temperature (2500-6000 K); saved in shell.json, so it survives restarts and reboots
neri status                               # shell, portal, niri, last update check
neri doctor                               # programs, D-Bus services, config: what is missing and what it costs
neri doctor games                         # ntsync, gamemode, MangoHud: what is there, one command for the rest
neri report [-o FILE]                     # versions, doctor, this boot's journal, configs in a tar.gz for an issue (secrets scrubbed)
neri setup [STEP]                         # the first-run setup again: language, look, bar, keys, niri, modules (STEP: niri, modules…)
neri ocr FILE                             # text from an image, the same recognition as «text» in the screenshot overlay (needs tesseract)
neri theme export FILE | import FILE|URL  # the look as one file: palette, effects, fonts, bar, widgets, wallpaper (never commands); an imported theme is kept in your themes, a URL must be https
neri theme save [NAME] | list | apply NAME | remove NAME   # your themes in ~/.config/neri/themes; `Neri` is built in (the pixel/normal balance, keeps your palette and wallpaper) (settings → color → themes); save with no name names it after the palette
neri templates [force NAME]                # render your templates and print what came out of each (force overwrites one changed by hand)
neri icons [NAME | auto | add PATH]        # icon sets: list them, switch (auto: the system's), install your own from an archive or a folder into ~/.local/share/icons
neri cursor [NAME | Neri | system | size N | add PATH]   # cursors: the Neri pixel one, any installed set, system (leave alone); the size; your own set
neri export FILE | import FILE [--yes]    # every setting as one file; niri/user.kdl, custom keys and bar scripts only with --yes; before an import the current state goes to ~/.local/state/neri/before-import-*.json (undo: neri import that file --yes)
neri login sync                           # give the login screen the shell's look now (the shell does it on every change)
neri login status | log | preview         # the login screen: installed, greetd enabled, its last start; its log; it over the desktop (password neri or Esc)
neri clean [--dry-run]                    # remove the build cache (neri-niri sources, the shell's target: gigabytes); --force also drops a tree with your patch work
neri version                              # every part with the installed commit
neri update [check|apply|list|to X.Y.Z|rollback|status|log|need]
neri msg <command>                        # raw shell command (neri help msg)
neri msg launcher TEXT                    # the launcher with the text typed in: ?setting, /file, >command (for a key)
neri-shell config list                    # every key = value; * marks what differs from the default
neri-shell config get dockPins
neri-shell config set dockSide '"left"'   # VALUE is JSON; a bare word is taken as a string
neri-shell config set animSpeed 0.7
neri-shell config reset dockSide          # one key back to its default
neri-shell config reset                   # the whole file (the old one is kept as .json.bak)
neri-shell config check                   # bad values and unknown keys
neri-shell config schema                  # the settings the UI is generated from, as JSON: key, page, range, default, current value
neri-shell config kdl                     # what the shell writes to ~/.config/neri/niri/rules.kdl
neri-shell config lite-auto               # lite mode on if this machine is weak or virtual (the installer runs it)
neri-shell binds list | print | write     # keybindings
```

## The look of every module

Every module reads `~/.config/neri/style.json`; the Neri shell writes that file from its settings
(settings → look), without the shell it is yours. `~/.config/neri/style.<module>.json` (`files`
`view` `play` `shot` `agents` `setup`) holds only what one module does differently. Without any of
them a module is neutral and follows the system's light or dark theme. `NERI_STYLE` names another
file for one run. The files are reread when they change.

| Key | Values | Meaning |
|---|---|---|
| `preset` | `plain`, `neri` | the base: neutral or the pixel look; everything below overrides it |
| `accent`, `palette` | `#rrggbb`, a preset id | the colour every tone is derived from |
| `light` | `true`, `false` | absent: as the system |
| `corners` | `notch`, `round`, `square` | panel and button corners |
| `radius` | pixels | panel corner radius with `round` |
| `shadow` | `hard`, `soft`, `none` | shadow under panels |
| `reveal` | `fade`, `none`, `dither`, `scan`, `noise`, `wipe`, `blocks` | how panels appear |
| `font` | a font family | empty: `sans` with `plain`, Tiny5 with `neri` |
| `iconPixel`, `iconTheme` | `true`, `false`; a theme name | app icons |
| `animations`, `animSpeed` | `true`, `false`; a number | on or off, speed |
| `wallpaperCmd` | a command with `{}` | «set as wallpaper» outside the Neri shell, e.g. `swww img {}` |
| `lang` | `ru`, `en`, `pt-BR`, `es`, `de`, `fr`, `uk`, `pl` | empty: as the system |
| `colors` | an object of `#rrggbb` | any of `bg` `panel` `surface` `surfaceHi` `codeBg` `border` `dim` `accent` `deep` `glow` `bright` `selection` `text` `textDim` `textFaint` `onAccent` `textHi` `ok` `warn` |

## The safety net

Whatever you change, the settings file as it was is kept: a snapshot is made before a write (at most one in ten minutes, the last 30 are kept) in
`~/.local/state/neri/config-snapshots/`, and the configuration the shell has run well with for 90 seconds is kept as `last-good.json`.

| Command | What it does |
|---|---|
| `neri config snapshots` | the list, newest first (1 is the newest), and `last-good` |
| `neri config snapshot` | make one now |
| `neri config restore N` or `last-good` | put it back; what was there before is kept as the snapshot `before_restore`, so a restore can be undone |
| `neri config reset` | everything back to Neri's defaults; a snapshot (`before_reset`) is made first |

If `shell.json` is not valid JSON, the shell copies it aside (`broken-<time>.json` in the same folder), starts with the defaults and
`neri health` says where the damaged file is. After three shell crashes in ten minutes the shell starts in safe mode: the default look, your
bar and widget scripts left out, the file untouched.

## shell.json

### Colour and look

| Key | Default | Meaning |
|---|---|---|
| `profileBattery`, `profileAc` | `""` | power profile to set on battery and on AC: `power-saver`, `balanced`, `performance`; empty leaves it alone |
| `weekNumbers` | `false` | week numbers (ISO 8601) in the calendar |
| `caffeineAuto` | `false` | turn the coffee on while a window is fullscreen, off when it leaves |
| `kbdAdaptive` | `false` | the RGB keyboard follows what is on your screen or the kind of program you are in (see `kbdAdaptMode`). ASUS laptops with `asusd` only; shown in settings → devices → power only where it works. What the keyboard showed before is kept and put back when the option is switched off |
| `kbdAdaptMode` | `"window"` | what the adaptive keyboard follows: `window` (the default: the focused window's own visible pixels, which the compositor has already blended: a translucent or blurred terminal shows the wallpaper through it; the window's place is worked out from niri's column layout, which niri does not report for tiled windows, and was checked against a real niri to within 16 px; with no focused window, the whole screen), `screen` (the whole composited screen, every window counting for its area), or `program` (the kind of program: terminal green, browser blue, editor purple, game red, media pink, files amber, chat cyan, documents white, anything else the accent). While the picture moves (a video, a scroll) it looks about ten times a second at three thin strips and updates the keyboard at once; otherwise at most as often as `kbdAdaptRate` says, and a change is an eased half-second crossfade. Nothing is stored or sent |
| `kbdAdaptProfile` | `"natural"` | how the keyboard colour is made from the picture: `accurate` (as close to the picture as an LED allows), `natural` (slightly lifted for comfortable light), `vivid` (more colour, same hue), `cinematic` (richer and a little darker), `subtle` (softer, less distracting). The colour is worked out in the perceptual OKLab space: a pale yellow stays a pale yellow, grey stays grey, red and green do not blend to brown, a colour too strong for the LEDs loses chroma, never its hue |
| `kbdAdaptRate` | `"balanced"` | how often the adaptive keyboard looks at the screen at the most: `eco` (once a second), `balanced` (2.5 times a second), `fast` (five times a second). The look is damage-driven (the compositor answers only when the screen changed), so a screen that stays the same costs nothing whatever the speed. While a video plays the keyboard looks about ten times a second regardless (half as often on battery with `kbdAdaptBattery` at `slower`) |
| `kbdAdaptGamma` | `2.2` | the keyboard's response correction, 1.0 to 3.0: the colour bytes are raised to this power before they are sent, so a keyboard whose LEDs are driven linearly (half the byte is half the light, where a screen shows a fifth) shows a mid-tone as dark as the screen would. 2.2 (the default) suits a linearly driven keyboard, as most are, and was confirmed on the ASUS TUF F15's; 1.0 sends the colour as a screen shows it. `neri-shell kbd-probe --ramp` flashes two ramps of white on the keyboard (`--ramp A` or `--ramp B` for one): if the second looks like seven even steps of brightness, keep 2.2; if the first does, use 1.0 |
| `kbdAdaptBattery` | `"slower"` | what the screen mode does on battery: `slower` (looks half as often, and stops below 20 % charge), `same`, or `off` (the keyboard keeps its colour until you plug in) |
| `kbdAdaptSaturation` | `1.0` | your own taste on top of `kbdAdaptProfile`: how colourful the adaptive keyboard is, 0.0 (grey) to 2.0; 1.0 leaves the look exactly as it is. Scales chroma in OKLab, so the hue is never changed, and a colour too strong for the LEDs still loses chroma, not hue. The settings button steps through 100 / 125 / 150 / 200 / 50 / 75 % |
| `kbdAdaptBrightness` | `1.0` | the same for brightness, 0.3 to 1.5: scales the lightness of what the keyboard shows (it never lifts black); 1.0 leaves the look as it is |
| `saverCalm` | `true` | animations stand still while the power profile is power-saver (settings → devices → power) |
| `notifMuted` | `""` | apps whose notifications skip the popup and go to history (comma separated) |
| `islandMedia` | `true` | with `island`: a new track shows artist, title and a position line on the island for a moment (play/pause and next under the pointer) |
| `notifStyle` | `"pill"` | with `island`: `pill` shows a notification as the pill only (its card drops on hover, click or the `notif expand` command, or at once for an urgent message or an app in `notifAlwaysDrop`); `card` drops long messages at once (the old way); `both` adds the hover drop to that |
| `notifDropOn` | `"hover"` | what drops the card from the pill: `hover`, `click` or `never` (the card folds back 400 ms after the pointer leaves) |
| `notifQuiet` | `true` | urgent messages do not drop by themselves while typing, in a full-screen app or a game, or in do not disturb: they wait as the pill |
| `notifAlwaysDrop` | `""` | apps (comma-separated, like `notifMuted`) whose card always drops at once |
| `islandCalm` | `true` | with `island`: a message of urgency 0 without a progress value goes to the history without a pill or card |
| `islandHover` | `true` | with `island`: buttons for remind later and close (pause and next for a track) under the pointer |
| `islandStyle` | `"plate"` | `plate`, `notch` or `capsule`: the shape of the island pill (flat bar plate, dark notch body, round capsule) |
| `islandAlpha` | `0` | own opacity of the island plate, `0.3`..`1`; `0` follows the bar |
| `islandRadius` | `-1` | own corner radius of the island in px (`0`..`30`); `-1` follows the style |
| `islandShadow` | `-1` | own shadow strength of the island in percent (`0`..`100`); `-1` follows the bar |
| `islandBlur` | `-1` | blur under the island: `-1` like the bar, `0` off, `1` on |
| `islandSpeed` | `1` | animation speed of the island (`0.25`..`3`) |
| `islandOsd` | `true` | with `island`: volume, brightness and layout show on the island (off: the usual pop-up) |
| `island` | `false` | notifications and volume popups as pills at the top centre under the bar |
| `personality` | `"quiet"` | the fish speaks on charger, caffeine and update events: `off` (never), `quiet` (system events only), `playful` (also a hello when you unlock the screen and a word when you clear all notifications). Each event has two or three phrases that take turns |
| `palette` | `"neri"` | preset: `neri` (lavender on graphite) `blood` `ash` `sakura` `amber` `venom` `ice` `dusk` |
| `accent` | `""` | own accent `#rrggbb`; empty: the preset's |
| `settingsLook` | `"orbit"` | the design of the Settings window itself: `orbit` (sidebar sections with icon tiles, header, glass cards, Orbit controls, whatever the look is), `auto` (Orbit pages only while the look is flat) or `classic` (the old pages). Settings → effects → «settings design» |
| `look` | `"orbit"` | the look: `orbit` (the new look: tokens, glass, round corners), `hybrid` (what Neri was before: pixel icons, notched corners), `pixel` (kept as a name, draws as hybrid for now), `plain` (neutral). Changing it also sets `preset`, `reveal`, `iconPixel` and `glass` to what the look needs; your colours, corners, radius and shadow stay. An old file without `look` moves to the shipped default look only if it never set any look key (`preset`, `palette`, `accent`, `colors`, `corners`, `radius`, `shadow`, `glass`, ...); otherwise it keeps what you see. Settings → look → "go back to the previous look" returns to hybrid. See [design tokens](DESIGN-TOKENS.md) |
| `lookV` | `1` | the version of the look migration (written by the shell; do not edit) |
| `motionSpring` | `false` | movement uses a spring (stiffness 150, damping 18) instead of the out-cubic ease (settings → animations) |
| `preset` | `"plain"` | the style of every module: `neri` (pixel) or `plain` (neutral), [details](#the-look-of-every-module) |
| `corners`, `shadow` | `""`, `"soft"` | `notch` `round` `square`; `hard` `soft` `none`; empty: from the style |
| `radius` | `-1` | corner radius in pixels; `-1`: from the style |
| `colors` | `{}` | your colours over those derived from the accent |
| `tint` | `1.0` | how strongly the graphite takes the accent's hue |
| `readabilityGuard` | `true` | the readability guard: at any panel opacity (the sliders go down to 15 %) text on a see-through panel gets a backing so the density behind it is at least 80 %, and the quieter text colours keep at least 6:1 and 4.5:1 contrast. Panels with no opacity of their own stay at 86 % / 90 %. Off: no backing, the palette's own colours |
| `glass` | `0.86` | panel opacity, 0.86 (the most see-through that stays readable on any wallpaper) … 1 (solid); lower values, also from older files, are raised to 0.86 |
| `lift` | `0.0` | panel brightness: 0 near-black graphite, 1 noticeably lighter |
| `inner` | `1.0` | opacity of cards, graphs and fields inside panels |
| `dim` | `0.5` | dim behind menus and settings |
| `blurShell`, `blurTerm` | `true` | niri blur under the shell's panels / terminals |
| `iconStyle` | `""` | the icons of the shell's panels, bar and control panel: `""` follows the look (line icons for Orbit and plain, pixel for the others), `line` the line set (about 130 drawn glyphs, 1.5 px stroke at 16 px; `normal` is its old name and is read as `line`), `pixel` the 7×7 bitmaps. See [ICONS.md](ICONS.md). Settings → look |
| `blurXray` | `true` | niri's default: blur only the wallpaper behind a panel, so an app window behind it stays sharp (cheap). `false` blurs everything behind panels and terminals, windows too, so a panel looks the same with or without an app behind it (heavier for the GPU). Settings → look |
| `blurStrength` | `3` | how strong that blur is, 1–8 (niri `passes` and `offset`: 1 is a light haze, 8 is frosted glass and costs the GPU more); 3 is what it was before this setting. Settings → look |
| `animations` | `true` | Bayer dissolve, panel motion; off everywhere when false |
| `lite` | `false` | lite mode for weak and virtual machines (old laptops, VMs, software rendering): no blur, no shell or niri animations, opaque inactive windows; the settings above stay as they are and come back when it is off. A fresh install turns it on by itself on a VM, without GPU acceleration, on pre-2011 Intel graphics or with ≤ 4 GB and ≤ 4 threads (`config lite-auto`); `neri doctor` says why |
| `animSpeed` | `1.0` | duration multiplier: 0.5 faster, 2 slower |
| `light` | `false` | light theme: paper instead of graphite, the accent deepened until it reads; `neri recolor` switches GTK (adw-gtk3, `prefer-light`), Qt, KDE, kitty, btop, the cursor and the light icon variant with it |
| `reveal` | `"dither"` | how panels appear: `dither` (Bayer 4×4), `scan` (interlaced lines), `noise`, `wipe` (diagonal with a dithered edge), `blocks` (Bayer, double cells) |
| `revealGrain` | `1` | cell size of the reveal, 1–4 |
| `animClose` | `true` | panels close with the reveal backwards; off: they vanish at once |
| `windowAnim` | `"look"` | how niri opens and closes windows: `look` (the look decides: Orbit fades in while growing from 93 % over 270 ms and fades out over 165 ms; hybrid and pixel keep the 4 px Bayer dissolve; plain fades), `dissolve`, `fade`, `off`. Animations off, lite mode and reduce-motion also mean no window animation |
| `anims` | `{}` | each group of panels its own animation (settings → animations): keys `windows`, `popups`, `menus`, `notifs`, `widgets`, `dock`, each `{"open": "", "close": "", "speed": 1.0, "motion": true}`; `open`/`close` = a `reveal` pattern or `none`, empty = as everywhere |
| `scanlines` | `false` | every second line of the shell's panels a little darker, like an old monitor |
| `crtStrength` | `22` | CRT: how dark the lines are, 5-60 percent (the classic look is 22; on a light theme it is scaled down) |
| `crtPitch` | `1` | CRT: rows in one line, 1-4 |
| `crtGrille` | `0` | CRT: the red, green and blue columns of an old tube, 0-40 percent (0 is off) |
| `crtVignette` | `0` | CRT: darker corners of a panel, 0-60 percent (0 is off) |
| `crtVertical` | `false` | CRT: vertical lines instead of horizontal ones |
| `crtBar` | `true` | CRT effect on the bar (needs `scanlines`) |
| `crtPanels` | `true` | CRT effect on windows, menus, popups, the dock and widgets (needs `scanlines`) |
| `crtAuto` | `true` | CRT lines are much weaker on a light theme, so text stays readable |
| `wallpaper` | `""` | path to your own image (PNG, JPEG, WebP); empty: the generated pixel wallpaper |
| `wallDir` | `""` | the folder the wallpaper deck shows as cards (settings → wallpaper → pick, `neri open walls`; set by settings → wallpaper → folder, by a folder typed into the path field or by the picker's «folder…» button); empty: `~/Pictures/Wallpapers` (or `wallpapers`), else the folder of the current wallpaper, else `~/Pictures`. Thumbnails share neri-files' cache `~/.cache/neri/thumbs` |
| `wallFavs` | `[]` | wallpapers marked as favourites in the deck (F, or the heart): a heart on the card and a mark on the colour ribbon |
| `wallSort` | `""` | the order of the wallpaper deck: `""` by name, `"new"` newest first, `"hue"` round the colour wheel (S in the deck, or its button) |
| `wallFit` | `"fill"` | `fill`: cover the screen, crop the rest; `fit`: the whole image, margins in the background colour |
| `wallPixel` | `1` | pixel cells of your image: 1 as is, 2…8 → cells of 2, 3, 4, 6, 8, 12, 16 px |
| `wallTone` | `""` | colouring of your image: `""` as is, `tint` the accent's shades, `palette` palette tones with Bayer dithering |
| `wallDim` | `0.0` | darken the wallpaper towards the background colour, 0…0.8 |
| `wallHand` | `4` | the wallpaper deck: cards each side of the front one, 2…6 (settings → wallpaper → wallpaper deck) |
| `wallCard` | `1.0` | the wallpaper deck: size of the cards, 0.6…1.4 |
| `wallDeckDim` | `0.0` | the wallpaper deck: darken the picture behind the cards, 0…0.8, so the header and cards read on any picture |
| `wallSlide` | `260` | the wallpaper deck: how long the hand takes to slide to the next card, in ms (0 = at once); no sliding with «reduce motion» |
| `wallRadius` | `-1` | the wallpaper deck: corner radius of the cards in px, 0…24; -1 follows the look (pixel: square, plain: rounded) |
| `wallCardAlpha` | `1.0` | the wallpaper deck: opacity of the cards, 0.5…1 (the floor keeps the colour rows readable) |
| `wallShadow` | `40` | the wallpaper deck: strength of the shadow under the cards, 0…100 (0: none) |
| `wallAccent` | `false` | take the accent from your image, again with every new one; the whole palette follows it (background, panels, borders, the 16 terminal colours, every recoloured program and template). Settings → color → «palette from the wallpaper» or `neri palette wallpaper`; picking a colour by hand (also `neri config set accent`) turns it off |
| `accent2` | `""` | the second colour of a wallpaper palette (hex), set together with `accent` when the colours follow the wallpaper (`wallAccent`): it becomes the theme's `bright` role (focus rings, on-states), so a palette can show more than one colour. Empty: the role is derived from the accent as always. Ignored while `wallAccent` is off; a `bright` colour you set yourself in `colors` wins |
| `wallScheme` | `tonal` | how the wallpaper's colour becomes the accent: `tonal`, `vibrant` (the most saturated hue), `content` (as in the picture), `muted`, `mono` |
| `templatesOff` | `[]` | your templates that are switched off (file names in `~/.config/neri/templates`) |
| `themeGtk4` | `true` | GTK 4 / libadwaita apps (Nautilus, GNOME apps) in the palette too; off: their own look, the rest of GTK still recoloured |
| `wallKanji` | `true` | the 闇 glyph in the wallpaper corner |
| `wallSkwd` | `false` | the wallpaper comes from [skwd-wall](https://github.com/liixini/skwd-wall): the shell reads what it writes (`~/.cache/skwd-wall-v2/last-wallpaper.json`, `colors.json`; `SKWD_WALL_V2_CACHE` and `paths.cache` respected) and changes nothing in its config. On a monitor where skwd-wall draws (pictures by skwd-paper, videos and scenes by skwd-wall-vk, transitions; seen from its niri layer) the shell hides its own wallpaper; otherwise (skwd-wall's pick-only mode) the shell draws the picked image itself in its cells and tones, a video or scene by its preview frame. The lock and login screens show the same picture. `rules.kdl` gets the layer rule that puts skwd-paper's overview backdrop behind the workspaces |
| `wallSkwdColors` | `true` | with `wallSkwd`: the accent is skwd-wall's `primary` and the theme follows its background (light or dark), so a palette made in its theme designer recolours the whole rice |
| `iconTheme` | `"Neri"` | the icon set (settings → look → app icons, `neri icons`): the shell and neri's apps use it, and so do GTK and Qt when they are restyled; empty: the one the system already uses |
| `iconPixel` | `true` | app icons as clean pixel art: the icon is drawn large, averaged down to a grid of 16–30 cells (2 px cells in the dock), in 5–10 of its own colours with a dark outline, no dithering |
| `iconTint` | `false` | pixel icons in four tones of the palette instead of their own colours |
| `iconFrames` | `"auto"` | the frame (a rounded tinted tile) around icons, for the whole desktop: `auto` (as each surface was designed: a tile where it is big, a bare glyph in small states, bare folders and files in Files), `on` or `off`. Settings → look → icon frames; `neri set iconFrames off` |
| `iconFrameApps` | `{}` | the same choice for one program or place, id → `auto`/`on`/`off`: `files`, `view`, `play`, `shot`, `calc`, `monitor`, `bar` (also the ring buttons, container shapes and disc or tile designs of the bar icons), `settings`, `games`, `notif`, `clipboard`. A program beats the global choice. `neri set iconFrames.files on` |
| `iconFrameKinds` | `{}` | the same for one kind of state or alert: `empty`, `error`, `warn` (also offline), `unavailable`, `success`, `hint`, `loading` (the avatar blocks of the placeholder rows), `danger` (the confirm card), `info`, `critical` (notification cards). The narrowest wins: a kind beats the program, the program beats the global choice. `neri set iconFrames.error off` |
| `fetchFull` | `false` | fastfetch with the hardware (kernel, packages, CPU, GPU, memory, disk, display); off: who, OS, wm, shell, terminal, uptime |
| `lang` | `""` | `ru`, `en`, `pt-BR`, `es`, `de`, `fr`, `uk`, `pl`, or empty to follow `LC_ALL`, `LC_MESSAGES`, then `$LANG`; locale names such as `pt_BR.UTF-8`, `pt` or `de_AT` are also accepted; a line not translated yet shows in English |
| `themeApps` | all of them | the other programs `neri recolor` recolours (settings → color → apps, the installer's `--restyle`): `gtk` (gtk.css, settings.ini, gsettings), `qt` (qt6ct, the KDE colour scheme, kdeglobals), `kitty` (its colours and font; off takes the `include neri.conf` line out of `kitty.conf`), `fastfetch` (its `config.jsonc` while that is neri's; your own one is kept and neri's look goes to `neri.jsonc` next to it), `btop`, `firefox` (menus), `mangohud` (only a config neri wrote), `foot` (`foot/neri-colors.ini` and an `include=~/…` line at the end of `foot.ini` under its own `[main]`, so it wins over colours set above; new windows), `cava` (a gradient in the `[color]` section of its config, open cava reloads at once), `starship` (a `[palettes.neri]` table that also retints `red`, `green` and the other names, and `palette = "neri"` unless you chose another palette). A program left out is not touched. Up to 2.6 it was `appThemes` (foot, cava and starship only), read once and carried over |

GTK and Qt on demand: `neri toolkit apply [--accent #rrggbb [--light]]` (Settings → Colour → apps → "write to GTK and Qt") writes the palette into GTK 3/4, libadwaita, qt5ct, qt6ct and KDE, and also names the scheme, `style=Fusion` and the stylesheet in `qt5ct.conf` and `qt6ct.conf`. The first run keeps the originals in `~/.local/state/neri/toolkit-backup`; `neri toolkit restore` puts them and the old gsettings values back. It adds no settings key.

### Apps in the palette colours

niri's borders, the login screen and your templates always follow the palette; GTK, Qt and KDE,
kitty, fastfetch, btop, Firefox-family menus, MangoHud, foot, cava and starship do when they are
in `themeApps` (all of them unless you untick some). For any other
app write a template: a file in `~/.config/neri/templates` that is the app's colour config with
`{{accent}}`, `{{bg}}`, `{{text}}`, `{{color0}}`…`{{color15}}` and the other palette names
(`.strip` drops the `#`, `.rgb` gives `r, g, b`), plus a line saying where it goes and, if the app
can reload, whom to signal. Every palette change renders it again, and so does any change in the
templates folder (the shell looks every 5 s). It is written only under `~/.config`,
`~/.local/share` or `~/.cache`, never over a file you changed by hand, and not at all while it
names a colour the palette does not have (a typo would break the app's config); files ending in
`.md` are skipped.

Ready templates come with the shell for Ghostty, Alacritty, WezTerm, Helix, Neovim, zathura, tmux,
fuzzel, Vesktop and Equibop (settings → color → apps → «ready templates»): «add» puts a copy among
your templates, and the app needs one line of its own config that the list shows (`theme = neri`,
`include neri`…). Each writes only its own file next to the app's config.

Settings → color → apps lists what came out of each template: written, changed by hand (an
«overwrite» button renders it over your edit and keeps that as `*.bak-neri`), an unknown colour, no
`neri-output` line or a target outside those folders. In a terminal, `neri templates` renders them
and prints the same, `neri templates force NAME` overwrites one; the record is
`~/.local/state/neri/restyle.json`.

```ini
# neri-output: ~/.config/mako/config
# neri-reload: USR1 mako
background-color={{bg}}
border-color={{accent}}
text-color={{text}}
```

### Fonts

Settings → look → «pixel look» moves these keys, `iconPixel` and `cursor` (unless it names a cursor set of your own) together in four steps: smooth (the system sans and cursor everywhere), softer (pixel shell panels only), Neri only (GTK and Qt apps smooth, the installer's default) and all pixel.

| Key | Default | Meaning |
|---|---|---|
| `fontShell` | `"sans"` | the shell's font (any fontconfig family); `"sans"` the system sans, empty: Tiny5 (the pixel look). Non-pixel fonts are sized to Tiny5's cap height so layouts hold |
| `fontFiles`, `fontView` | `"sans"` | neri-files / neri-view; empty: as the shell |
| `fontShell` | `"sans"` | the shell's font (any fontconfig family); `"sans"` the system sans, empty: Tiny5 (the pixel look). Settings → fonts opens the list of every installed family with a search, and `neri-shell config set fontShell "Name"` refuses a name the system does not have. Non-pixel fonts are sized to Tiny5's cap height so layouts hold; on a fractional screen scale text is drawn in the screen's own pixels, so it stays sharp |
| `fontFiles`, `fontView` | `"sans"` | neri-files / neri-view; empty: as the shell |
| `fontUi` | `"sans"` | GTK/Qt apps: empty Tiny5 on its grid, `"sans"` the system sans, or a family |
| `fontPt` | `0` | size of a non-pixel `fontUi`, pt; 0: 11 |
| `fontSize` | `0` | size of the pixel `fontUi`: 16, 24, 32 px, or 0 by screen height |
| `terminalFish` | `true` | kitty starts fish when it is installed (suggestions from history as you type, highlighting); only the terminal, your login shell stays. `false`: kitty starts your usual shell. Settings → fonts → terminal |
| `fontMono` | `""` | terminal (kitty) and Qt fixed font; empty: Monocraft, else Terminess |
| `browserMenus` | `true` | Firefox-family browsers: right-click menus, dropdowns and tooltips in the palette (nothing else of the browser is touched) |
| `browserFont` | `false` | and the pixel font in the browser's menus and toolbars (never on web pages) |

### Bar

| Key | Default | Meaning |
|---|---|---|
| `barLeft`, `barCenter`, `barRight` | see `config list` | module ids in order: `launcher` `workspaces` `mode` `tasks` `media` `tray` `net` `netspeed` `bt` `kb` `cpu` `ram` `temp` `gpu` `disk` `weather` `bat` `vol` `profile` `night` `caffeine` `privacy` `clock` `notif` `settings` `power` `sep` (`bat`: laptop battery, hidden without one; `gpu`: graphics load from amdgpu or `nvidia-smi` every 3 s, hidden without either, «sleep» while a laptop's discrete card sleeps; `disk`: how full `/` is; `privacy`: lights up while a program records the microphone, holds the camera or shares the screen, and is hidden otherwise; a click says who and can mute the microphone or stop the sharing) |
| `cpuStyle` | `"gauge"` | `gauge` `graph` `number`, for `cpu` `ram` `gpu` `disk` (`disk` has no history: `graph` draws a gauge) |
| `tempStyle` | `"full"` | the `temp` module: `full` like `cpu` and `ram` (label and `cpuStyle`), `compact` a small thermometer column and the number |
| `trayMode` | `"icons"` | `icons`: every tray icon on the bar; `arrow`: one arrow that opens them as a list (clicks work as on the bar; a dot when an app asks for attention). A network applet (`nm-applet` and the like) is left out while the bar has `net` |
| `trayPixel` | `false` | tray icons (on the bar and in the arrow's list) redrawn in pixel cells like the dock and the launcher with `iconPixel`: own colours, or palette tones with `iconTint` (#19) |
| `batHideFull` | `false` | the `bat` module hides while the laptop is on power and not charging: full, or held at a charge limit (#21) |
| `barBatPct` | `"always"` | the battery number in the bar: `always`, `never`, `unplugged` (only while on battery) or `low` (20 % or less, not charging) |
| `barBatSign` | `true` | the % sign after the battery number |
| `barVolPct` | `true` | the volume number beside the speaker in the bar (off: the icon alone) |
| `barBatPctColor` | `false` | the battery number takes the state colour while charging or plugged in |
| `controlTiles` | `["wifi", "bt", "dnd", "night", "mic", "theme"]` | the tiles of the control panel (right-click an empty spot on the bar, `neri msg popup control`), in order, up to 6: `wifi` `bt` `dnd` `night` `mic` `mute` `theme` `curtain` `settings` `lock` `power`. The panel also has the clock on the wallpaper (click: the wallpaper picker), upright volume and brightness sliders, what is playing (with back, play and next) and a bar row: the screen edge in one click and «bar settings» |
| `privacyMic`, `privacyCam`, `privacyScreen` | `true` | what the `privacy` module watches: the microphone (PulseAudio/PipeWire recordings that are not of a sound output), the camera (who holds `/dev/video*`), screen sharing (niri's casts; the shell's own screenshots do not count); watched only while the module is on the bar |
| `mediaViz` | `"bars"` | the equalizer of the `media` module and the music popup: `bars` `line` `blocks` `wave` `dots`, or `off` (no equalizer, and no audio capture for it) |
| `mediaView` | `"cover"` | what the music popup shows (the button in its header switches it): `cover` (cover, buttons, equalizer), `both` (cover and lyrics), `lyrics`, `minimal` (title and buttons) |
| `clockSeconds`, `clockDate` | `false`, `true` | |
| `clock12` | `false` | 12-hour clock with AM/PM (`3:05 PM`; the hour has no leading zero) in the bar, side bar, control panel, calendar popup, clock widget and lock screen. Settings → bar → clock and calendar. The login screen follows once neri-greet reads it |
| `dateStyle` | `"dm"` | the short date in the bar: `dm` (`Tu 17.11`), `md` (`Tu 11/17`), `iso` (`2026-11-17`) |
| `hijri` | `false` | show the Hijri date in the calendar popup (tabular calendar; may differ by a day from the announced one) |
| `arabicDigits` | `false` | draw all digits as Eastern Arabic (٠١٢٣) |
| `weekend` | `"satsun"` | which days the calendar marks as the weekend: `satsun` (Saturday, Sunday) or `frisat` (Friday, Saturday) |
| `weekStart` | `"mon"` | the first day of the week in the calendar popup and widget: `mon`, `sun`, `sat` |
| `taskWidth` | `190` | width of a task button, px (60–400); `tasks` works in any group and is the one module that narrows when the bar runs out of room |
| `barTaskGap` | `4` | gap between task buttons, px (0–16) |
| `barSep` | `"gap"` | separator look: `dots` `line` `blocks` `gap` |
| `barSepW`, `barSepColor` | `10`, `"border"` | separator width, px (2–32); colour `border` `accent` `dim` |
| `barPillUnit` | `"group"` | with `barPills`: one capsule per `group` between separators, or per `module` (every module its own capsule; the gap between modules widens to fit) |
| `barBlur` | `true` | blur behind the bar and the pop-ups that follow it; niri decides the strength for the whole desktop, this only switches it per surface |
| `barHighlight` | `true` | the light line along the top edge of the plate (and the gloss of the `frost` style) |
| `barRing` | `true` | Wi-Fi, Bluetooth and sound as round ring buttons (a ring in the state colour, a faint fill when active) |
| `barSortAlpha` | `false` | keep every zone of the bar in alphabetical order of the shown module names (case and accents ignored, the order of the language); a separator stays where it is and each run of modules between separators is sorted. Off: the order you place. Settings → bar → modules |
| `barModuleStyle` | `""` | what stands behind every bar module: `""`/`none` (the bar's hover setting only), `pill`, `outline`, `square`, `accent`, `glass`, `underline`, `dot`, `bracket`, `tag`, `hatch`; each reacts to hover and press. Settings → bar → look |
| `barModuleStyles` | `{}` | a plate design for single modules: module id → one of the designs above; a module without an entry uses `barModuleStyle` |
| `barDensity` | `""` | the space between bar modules: `compact`, `""` (standard) or `roomy` |
| `barIconStyle` | `""` | the icon design of the bar's modules: `""` follows `iconStyle`; `line`, `bold`, `filled`, `capsule` (in a ring), `badge` (cut out of a disc), `tile` (cut out of a rounded square), `tinted` (a colour for each kind of glyph), `dot` (a status dot at the corner), `pixel`. See [ICONS.md](ICONS.md). Settings → bar → look |
| `barIconStyles` | `{}` | a design for single modules: module id → one of the ids above (`launcher`, `net`, `bt`, `vol`, `bat`, `profile`, `night`, `caffeine`, `media`, `weather`, `clock`, `notif`, `power`, `control`); a module without an entry uses `barIconStyle` |
| `barIconShape` | `""` | the container behind each bar icon: `""`/`none`, `circle`, `ring`, `squircle`, `rounded`, `capsule`, `square`, `hexagon`; combines with any icon design (not with `capsule`, `badge`, `tile`, which draw their own). Settings → bar → look |
| `barIconShapes` | `{}` | a container shape for single icons: module id → shape; an icon without an entry uses `barIconShape` |
| `barIconFill` | `""` | the fill of the icon containers: `""`/`none` (no frame: the glyph alone in an invisible container), `outline`, `soft`, `accent`, `glass` |
| `barIconFills` | `{}` | a container fill for single icons: module id → fill; an icon without an entry uses `barIconFill` |
| `barClockGlyph` | `true` | a small clock glyph before the time and a thin divider before the date |
| `barShadow`, `barShadowSize`, `barShadowDy` | `70`, `8`, `4` | the plate's shadow: strength in % of the style's own (0–150, 0 = none), spread (0–24 px) and offset downward (0–12 px); the bar surface grows to make room for it |
| `barWsStyle` | `"orbs"` | workspaces in the bar: `boxes`, `dots` (a long active one), `orbs` (round, the active one bigger), `numbers`, `circles` |
| `barHover` | `"module"` | what a module does under the pointer: `module` its own, `soft` a soft highlight behind it, `line` an accent line under it, `none` |
| `popupRadius`, `popupBorder` | `-1`, `-1` | corner radius (0–24 px) and border width (0–5 px) of the drop-downs from the bar and the dock; `-1` follows the bar |
| `popupShadow`, `popupBlur` | `100`, `true` | the drop-downs' shadow strength in % (0–150, 0 = none) and whether the blur is requested behind them |
| `barGap` | `8` | gap between modules, px (0–32) |
| `barPadL`, `barPadR` | `6`, `6` | from the left and right edge of the bar to the outermost modules, px (0–64); on a side bar, from the top and the bottom |
| `barMid` | `12` | from the side modules to the window list (and the centre modules), px (0–64) |
| `barFloat` | `true` | the bar as a separate panel: `barMargin` from the screen edges, a border all round, a hard shadow; windows keep clear of it |
| `barWidthPc` | `40` | bar length, % of the monitor (30–100): its width, or its height on a side bar; below 100 the panel is centred (`barFloat` off: it hangs from its edge) |
| `barMargin` | `6` | gap between a floating bar and the screen edges, px (0–32) |
| `barHeight` | `40` | thickness of the bar, px (28–56; the width of a side bar): modules, plates, the notch and the island follow it |
| `barOutputs` | `[]` | the screens with a bar, by niri name (`["eDP-1"]`; `niri msg outputs`); empty: every screen. When none of them is connected (a laptop away from its monitor) every screen gets one. Settings → screens → «bar on this screen» |
| `barCenterAlign` | `"center"` | `barCenter` modules: `center` at the middle of the bar (a long left group only pushes them as far as needed), `after-left` right after the left group (the windows of `tasks` sat there before 2.7) |
| `barPos` | `"top"` | screen edge with the bar: `top`, `bottom`, `left` or `right` (settings → bar → look: click an edge on the screen map). A side bar is a column: the left modules on top, the centre ones in the middle, the right ones at the bottom, each drawn narrow (the clock as hours over minutes, numbers without units, icons instead of labels, windows as icons). Popups, tray and window menus, the OSD, the dock and widgets keep clear of the bar at any edge |

### Windows, dock, screenshots, system

`niriLook`, `niriKeys`, `niriRules`, `niriColors`, `niriScreens` (default `true`): which parts of the niri configuration Neri writes into `neri.kdl` (niri look, keys, window rules, colours and cursor, outputs). A part you switch off is left out, so your own `config.kdl` decides it. `mouseSpeed`, `touchpadSpeed` (default `0`, from `-1` to `1`): pointer speed of the mouse and of the touchpad; `mouseAccel` (default `false`: the pointer moves exactly as the hand does) and `touchpadAccel` (default `true`): pointer acceleration; `touchpadTap` (default `true`): tap to click; `touchpadNatural` (default `true`): phone-style scrolling. They are written into `input.kdl` and apply at once (settings → devices → mouse and touchpad). A widget can also carry its own card size `cw` and `ch` in pixels (drag the corner in edit mode); without them it uses the preset size. At a custom size the classic clock, vitals, sky, weather, music and quote cards are laid out by the real sides (text stays at 16 px or more); the other designs scale their preset layout.

`barFree` (default `false`), `barDx`, `barDy` (pixels per module id): free hand mode of the bar: modules can be dragged anywhere on the bar and keep their offsets (settings → bar → designs); off, the bar is laid out as designed and the offsets are kept for later.

`barShape` (empty, `hug` or `notch`; only for a bar at the top) and `barNotchFit` (default `true`): the shape of the bar. `hug` is a full-width strip whose lower corners curve into the screen corners; `notch` is a plate hanging from the middle of the top edge with flared sides, as wide as its modules or, with `barNotchFit` off, as wide as `barWidthPc` (the free space inside is where the dynamic island opens). Only the shape itself takes clicks.

`barNotch` (default `false`): puts the notch inside any top bar (full-width, floating, split, pills, hug) in place of the centre group, and `barNotchMods`: the notch's own module list (default `["notchdyn"]`), edited as a fourth row on settings → bar → modules. The notch opens and closes with a short animation: the plate grows, the card fades in, tabs slide.

`barNotchShow` (`auto`, `clock`, `music`): what the notch's live part shows (it looks like the bar's own clock and media modules). `barNotchPlate` (`auto`, `always`, `never`): whether the closed notch in a bar has its own plate (`auto`: yes in split and pills bars, where every group has one; no in a continuous bar), `barNotchWidth` (minimum width in px, `0` = fit the content) and `barNotchPad` (inner padding, px). Closed, the notch is invisible in a continuous bar: the bar looks exactly as it would without it (same clock, date and modules); only behaviour is added. Open, it never repeats the date in its top row. The notch's look: `barNotchAlpha` (`0` = like the bar, else `0.2`–`1`), `barNotchBlur`, `barNotchBorder`, `barNotchShadow` (booleans, default `true`), `barNotchColor` (`""` = like the bar, using its panel style; `dark`; `accent`), `barNotchSpeed` (`off`, `fast`, `normal`, `slow`), `barNotchRadius` (0–16 px). Like the bar, the notch follows the theme, the panel style (`barPanel`), the border and the opacity unless you override them: `barNotchPanel` (a panel style, `""` = the bar's), `barNotchInk` (text colour, `""` = the bar's), `barNotchAccent` (accent colour) and `barNotchColor` also takes any widget colour or `#rrggbb`.

`popupFollowBar` (default `false`): everything opened from the bar (network, sound, calendar and the other drop-downs, menus, tooltips, notifications, the volume pill, launcher, power menu) and the dock take the bar's panel style, rounding, border, opacity, colours and font, once the bar has any of its own. `popupAlpha` (`0` = like the bar but not below 60 %, else `0.2`–`1`): their own opacity. The launcher, the cheat sheet and the power menu are windows, not drop-downs: `popupAlpha` does not touch them. `windowAlpha` (colors → launcher opacity; `0` = same as `glass`, else `0.2`–`1`) is their own.

`barNotchDynamic` (default `true`) and `barNotchOpen` (`hover` or `click`): the dynamic notch. Closed, the clock slot shows what is going on (music with cover, title and bars; a notification, volume or brightness as the island pill); open, on hover or on click, a card below the plate has tabs: overview, music, calendar, system, notifications. Off, the notch is just the plate.

`barFont` (a font family; empty: the shell's font), `barInk` and `barAccent` (`#rrggbb`; empty: from the theme), `barAlpha` (plate opacity, `0` by the plate style, else `0.2` to `1`): the look of the bar (settings → bar → plate).

`barV` (internal): the version of the bar layout, used once to migrate old separators; leave it alone.

`highContrast` (default `false`): high contrast over any palette: text at least 10:1 (second text 7:1, faint 4.5:1), accent and status colours 4.5:1, borders 3:1 against the surfaces, opaque panels, no frosting. Applies to the shell and to every module that reads `style.json` after it is rebuilt against the new neri-px. `reduceMotion` (default `false`): no animations anywhere (the same as `animations: false`, kept separate so that turning it off restores your own choice). Settings → accessibility has both. `dndSchedule` (default `false`), `dndFrom` (default `22`) and `dndTo` (default `7`): quiet hours for do not disturb, from the hour `dndFrom` up to (not including) `dndTo`, past midnight too; `dndFrom` equal to `dndTo` is an empty window. The manual `dnd` switch always wins.

| Key | Default | Meaning |
|---|---|---|
| `stacking` | `false` | «desk» mode: every window floats, the shell draws title bars |
| `titlebars` | `true` | title bars and the resize corner in desk mode. Desk mode focuses a window on click (and raises it); focus follows the mouse only in tiling |
| `deskSnap` | `true` | desk mode: a title bar let go at a screen edge snaps the window (left or right edge: half, corner: quarter, top edge: the whole work area); a soft frame shows the place while you drag |
| `titleLeft` | `false` | desk mode: the window buttons sit left of the title (close first, as on macOS and Ubuntu) instead of on the right |
| `deskTaskbar` | `true` | desk mode: a taskbar along the bottom edge with one entry per window (click: focus, minimize or restore; middle click: close; right click: window menu) |
| `deskTitleCompact` | `false` | desk mode: low title bars, 24 px instead of 30 (snap zones and the hint follow the height) |
| `deskTaskbarEdge` | `"bottom"` | desk mode: the screen edge of the taskbar: `bottom`, `top`, `left`, `right` (a side taskbar shows icons only; snap zones keep clear of it) |
| `deskGroup` | `"never"` | desk mode: windows of one app as one taskbar entry with a count: `never`, `when-full` (only when the entries have no room for names), `always`; a click walks through the group |
| `deskStyle` | `""` | desk mode: the style the desk settings started from (`windows` Classic, `macos` Mac-like, `gnome` GNOME-like, `orbit` Orbit as it is now, empty = custom). A style is a json file in `shell/data/desk-styles` (`version`, `id`, `name`, `chrome`, `shelf`, `place`); picking one writes its values into `titleLeft`, `deskTitleCompact`, `deskTaskbarEdge`, `deskGroup`, `deskTaskbar`, `deskStart`, `deskTray`, `deskIcons` and `deskPlace`, each of which can then be changed alone |
| `deskPlace` | `{}` | desk mode: where a module lives (module id → value); no entry means the first value. Modules: `bar` (`shown`, `hidden`), `dock` (`float`; `taskbar` the dock's pinned apps stand at the start of the taskbar as quick-launch icons with an open mark and a window count, their windows are no longer separate entries, and the floating dock goes; `off`), `widgets` (`shown`, `hidden`), `clipboard` (`window` at the pointer, `tray` a taskbar button that opens the history at the taskbar), `notifications` (`bar`, `tray` a bell with the unread count on the taskbar that opens the centre), `calendar` and `control` (`tray` or `bar`: where the clock and the network / sound / battery glyphs stand). Only the workspaces that are in desk mode follow it: the others keep their bar, dock and widgets. The taskbar, start menu, tray and desktop icons keep their own keys (`deskTaskbar` with `deskTaskbarEdge`, `deskStart`, `deskTray`, `deskIcons`) and appear in the same Settings list |
| `deskTaskbarList` | `true` | desk mode: resting the pointer on a taskbar entry opens a list of the titles of its windows next to it (click a row: that window comes forward; the cross closes it) |
| `deskTaskLabels` | `true` | desk mode: taskbar entries show the window title next to the icon (when there is room); off: icons only, narrow entries |
| `deskStart` | `true` | desk mode: the taskbar start button opens the start menu (search on top, pinned apps from the dock, recent apps, an A-Z list of all apps, user and lock, sleep, power below). Off: the launcher's list of apps as before. `Super+Alt+Space` or `neri-shell msg start` opens it (the launcher's list when there is no taskbar) |
| `deskTray` | `true` | desk mode: the right end of the taskbar: an arrow for the tray icons, Wi-Fi / sound / battery glyphs (one click: the control panel), the clock (the calendar) and a thin «show desktop» strip (minimizes the windows of this workspace; again brings the same ones back). The bar keeps its own tray |
| `deskIcons` | `true` | desk mode: the files and folders of your Desktop folder (`XDG_DESKTOP_DIR`, else `~/Desktop`; never created without asking) as icons on the desktop, between the wallpaper and the windows. Click selects, double click opens (a `.desktop` file starts through `gio launch`; nothing starts by itself), F2 or the menu renames (an empty name, `/`, `.`, `..` and a taken name are refused; nothing is overwritten), Delete moves to the trash, right click on empty desktop: new folder, order, size. Drag an icon to another cell of the grid (it turns the order to `manual`). Dragging files in or out of the desktop is not built yet. Widgets on the desktop stay clickable |
| `deskIconSize` | `"medium"` | desk mode: the size of the desktop icons: `small`, `medium`, `large` |
| `deskIconsTrash` | `false` | desk mode: a trash icon among the desktop icons (the last cell of the order): double click opens the trash (`gio open trash:///`), the menu offers «empty trash». It cannot be renamed or trashed |
| `deskIconSort` | `"name"` | desk mode: the order of the desktop icons: `name` (folders first), `type`, `date` (newest first) or `manual` (the cells you dragged them to; kept in `~/.local/state/neri/desk-icons.json`, not a setting) |
| `deskStartOrder` | `"alpha"` | desk mode: the order of the start menu's «all apps» list: `alpha` (A-Z with a letter per group) or `category` (sections taken from the `Categories` of the `.desktop` files: Internet, Office, Media, Games, Development, System, Utilities; a program with none or unknown ones is under Utilities). A button in the list's header flips it too |
| `deskSwitcher` | `false` | Alt+Tab drawn by the shell instead of niri's own: cards with icon and title, MRU order; hold Alt and press Tab / Shift+Tab (or the arrows, Enter, Esc; mouse hover and click; middle click closes a window); Alt+grave shows the windows of the focused app. Off: niri's built-in switcher is untouched. No thumbnails (see CHANGELOG) |
| `deskSwitcherMode` | `"windows"` | what Alt+Tab lists: `windows` (one card per window) or `apps` (one card per program, its windows together); the switcher itself toggles it with the G key |
| (state, not a setting) `~/.local/state/neri/desk-modes.json` | `{}` | desk mode per workspace: `{"name": "desk" or "scroll"}`. Only a NAMED workspace keeps its own mode (ids and numbers change between runs); an unnamed one follows `stacking`. Setting a mode on an unnamed workspace names it "Desk N" first. Switch with Settings > Windows or `Super+Shift+D`. Super+arrows move focus as before on a scrolling workspace. |
| `floatMedia`, `floatPip` | `true` | photo/video viewers and picture-in-picture open floating |
| `floatApps` | `""` | more app-ids to open floating, comma separated |
| `castHide` | `""` | app-ids that viewers of a screen share never see: niri paints them black in the stream (`block-out-from "screencast"`), on your screen they stay as they are; screenshots still show them. Settings → windows, or `neri msg cast-hide` and a click on the window |
| `floatW`, `floatH` | `0.62`, `0.78` | their size, share of the screen |
| `winGap` | `8` | gap between tiled windows, px (0–64): niri `gaps` in `rules.kdl` |
| `winLeft`, `winRight`, `winTop`, `winBottom` | `8` each | from the screen edge to the windows, px (0–128; the top one from the bar): niri `struts` = edge − gap. Struts in your niri `config.kdl` replace these whole |
| `winRadius` | `0` | window corner radius, px (0–24; 0 square, like pixels): niri `geometry-corner-radius` with `clip-to-geometry`, the border follows it. Games stay square; fullscreen and maximized windows are square anyway; in desk mode with title bars only the bottom corners of floating windows round, so the shell's title bar joins without a gap |
| `winBorder` | `2` | window border width, px (0–8; 0: none); its colours come from the palette |
| `cursor`, `cursorSize` | `"neri"`, `24` | `neri` (pixel, in the palette), the name of any installed cursor set (settings → look → cursor, `neri cursor`), or `system` (Neri leaves the cursor alone) |
| `dock` | `true` | show the dock |
| `dockSide` | `"bottom"` | `bottom` `top` `left` `right` |
| `dockHide` | `"smart"` | `never` `smart` (visible on an empty desk) `always` |
| `dockSize`, `dockAnim` | `40`, `"wave"` | icon size; hover: `grow` `wave` `lift` `none` |
| `dockMargin` | `6` | the gap between the dock and the screen edge, 0–24 px in steps of 2 (settings → dock) |
| `dockBounce`, `dockLabels`, `dockRunning`, `dockLauncher`, `dockTrash` | `true` | |
| `dockBadges` | `false` | numbers and progress bars on the dock icons: what apps report themselves (Telegram, Firefox downloads, Thunderbird… over the Unity LauncherEntry interface) or, failing that, the number of that app's notifications in the history |
| `dockZoom` | `8` | how many pixels an icon grows under the cursor, 0 to 32 (0: it does not grow); the wave setting (`dockAnim`) lets the neighbours grow too |
| `dockRadius`, `dockBorder` | `-1` | corner radius (0 to 32) and border (0 to 6) of the dock plate in the Orbit look, px; `-1` follows the global `radius` and the theme |
| `dockShadow` | `-1` | shadow strength of the dock plate, % (`0` none; `-1` follows the theme) |
| `dockAlpha` | `0` | opacity of the dock plate, % (`0` follows the popup opacity; otherwise 20 to 100) |
| `dockBlur` | `true` | the compositor's blur behind the dock plate (its strength is global, `blurStrength`) |
| `dockPins` | | app ids (desktop file names) pinned to the dock |
| `curtainStyle` | `"blur"` | what stream viewers see while the screen is hidden (Super+Shift+H), no labels: `blur` the frozen screen blurred, `pixels` in big pixels, `wall` the wallpaper |
| `curtainCell` | `24` | pixel size of `pixels` |
| `lockAfter`, `screenOffAfter` | `10`, `15` | idle minutes; 0: never |
| `lockSleep` | `true` | lock the screen before any sleep: the lid, `systemctl suspend`, the system's own timer; the shell holds a logind delay lock and lets the sleep go on once niri confirms the lock (at most 3 s) |
| `sessionRestore` | `false` | at login, start the programs that were open last time and put their first window back on its monitor and workspace (snapshot in `~/.local/state/neri/session.json`; games stay out) |
| `night` | `false` | night light through wlsunset |
| `caffeineMinutes` | `0` | how many minutes caffeine (the coffee cup in the bar, a control-panel tile, `neri caffeine`) lasts after a click; 0 until you turn it off. While it is on the screen is not dimmed or locked by idle and logind does not suspend the machine on its own; closing the lid still does. Settings → system |
| `fetchLogo` | `"distro"` | the fastfetch logo: `distro` (your distribution's own fastfetch logo, Fedora on Fedora, in the palette colours: the small one in the short layout, the large one in the extended layout), `pixel` (the distribution's logo icon redrawn as chunky pixels), `image` (the Neri fish as a picture, in kitty), `blocks` (the Neri fish as terminal half-blocks). The old value `auto` means `distro` |
| `nightTemp` | `4000` | evening colour temperature, K (2500–6000, steps of 250) |
| `nightAlways` | `false` | night light with no schedule: warm colours all day while `night` is on (wlsunset is run with the temperature and one Kelvin more, since it refuses equal ones). `neri night always` / `schedule` |
| `nightGeo` | `""` | `"lat, lon"`: from sunset to sunrise there; `"auto"`: the same for the place the system time zone names (see `weatherCity`); empty: by the clock |
| `nightOnH`, `nightOffH` | `20`, `7` | the clock: warm from / until this hour |
| `dnd`, `notifTimeout` | `false`, `7` | do not disturb; seconds a notification stays |

### Login screen

Settings → system → login screen. The shell publishes these keys with its palette, language and
monitors to `/var/lib/neri-greet/look`; the login screen reads them at its next start.

| Key | Default | Meaning |
|---|---|---|
| `greetWall` | `"desktop"` | its wallpaper: `desktop` the same picture as the desktop, `pixel` the palette's pixel wallpaper, `image` its own picture (`greetWallFile`), `plain` none (the theme colour) |
| `greetWallFile` | `""` | the picture for `greetWall: "image"`; choose it in settings → wallpaper → "login screen wallpaper…" (or "apply to: login" in the picker). A missing file falls back to the desktop picture |
| `greetDim` | `0.55` | the veil over the wallpaper (0.2–0.9) |
| `greetClock`, `greetHost` | `true` | the big clock and date; the machine name in the corner |
| `greetUsers` | `"list"` | `list`: the users to pick from with arrows (and «another user»); `name`: no list, the name is typed |
| `greetPower` | `true` | sleep, reboot and power off buttons (where logind or elogind allows them) |
| `greetOff` | `2` | minutes before the screens go off; 0: never |
| `greetNumlock` | `true` | numlock on |
| `greetHour` | `""` | the clock format on the login screen: empty follows the desktop (`clock12`), `12` or `24` |
| `greetNight` | `true` | night light on the login screen too, with the desktop's settings (`night`, `nightTemp`, `nightAlways`, the place or hours), when it is on there |

### Games

| Key | Default | Meaning |
|---|---|---|
| `gameFullscreen` | `true` | game windows (Steam/Proton `steam_app_*`, `gamescope`, `gameApps`) open fullscreen |
| `gameVrr` | `true` | VRR while a game is on screen (the output's VRR set to «in games», settings → screens) |
| `gameTearing` | `false` | tearing: frames shown at once, not at vblank (neri-niri only) |
| `gameWorkspace` | `false` | games open on a workspace of their own named `games`, so the desk you work on stays as it is (settings → games) |
| `gameCache` | `true` | big NVIDIA/Mesa shader caches without cleanup (from the next login) |
| `gameDnd` | `true` | notifications wait in the history while a game or any fullscreen window has focus |
| `gameProfile` | `true` | «performance» power profile while a game has focus, the previous one after |
| `gameApps` | `""` | your games' app-ids, comma separated; `name*` matches the start |
| `gameNtsync` | `true` | `PROTON_USE_NTSYNC=1` for Proton when the kernel has `/dev/ntsync` (from the next login) |
| `gameGpuEcoOk` | `false` | the dedicated graphics card is switched off by the laptop on purpose (battery): the games page stops treating it as a problem and says so quietly |
| `clipWidth` | `420` | width of the clipboard history window in pixels |
| `clipRows` | `8` | how many history entries are visible at once; this sets the height of the window |
| `clipMaxItems` | `500` | how many entries the clipboard history keeps; the oldest are dropped first (applies when the watchers next start) |
| `clipAutoClearDays` | `0` | erase history entries older than this many days (0 = never); pinned items always stay |
| `clipCompact` | `false` | use shorter rows in the clipboard history |
| `clipKindTiles` | `true` | show a tile with the kind icon (text, link, code, image, colour, path) at the left of each row |
| `clipShowSource` | `true` | show the app a copy came from under each row (nothing is shown when it is not known) |
| `clipShowAge` | `true` | show how long ago an entry was copied |
| `clipShowBadges` | `true` | show the numbers 1 to 9 at the right of the first rows |
| `clipShowFooter` | `true` | show the line of key hints at the bottom of the clipboard window |
| `clipPreview` | `true` | let Space open a large preview of the selected entry (image zoom, find in text) |
| `clipDigitsPlain` | `false` | 1 to 9 copy the Nth entry without Alt while the search field is empty |
| `clipSkipPasswords` | `true` | never store a copy that a password manager marks as secret (x-kde-passwordManagerHint); on by default. Applies when the watchers next start |
| `clipTabPinned` | `true` | show the Pinned tab in the clipboard filter strip |
| `clipTabText` | `true` | show the Text tab in the clipboard filter strip |
| `clipTabLinks` | `true` | show the Links tab in the clipboard filter strip |
| `clipTabCode` | `true` | show the Code tab in the clipboard filter strip |
| `clipTabImages` | `true` | show the Images tab in the clipboard filter strip |
| `clipAtPointer` | `true` | the clipboard history window opens next to the mouse pointer, on the monitor the pointer is on (needs the rebased compositor's pointer query; otherwise it is centred) |
| `clipAlpha` | `0` | opacity of the clipboard window's plate in percent; `0` = like the other windows (`windowAlpha`); below 35 % it is held at 35 % so the text stays readable |
| `clipRadius`, `clipBorder` | `-1` | corner radius (0 to 32) and border (0 to 6) of the clipboard window in the Orbit look, px; `-1` follows the global `radius` and the theme |
| `clipShadow` | `-1` | shadow strength of the clipboard window, % (`0` none; `-1` follows the theme) |
| `clipBlur` | `true` | glass blur behind the clipboard window (needs the global blur on) |
| `clipDim` | `false` | darken the screen behind the clipboard window like a dialog; off = a popup over the desktop, a click outside still closes it |
| `clipExclude` | `""` | app-ids (comma separated) whose copies are never kept in the clipboard history; `neri clip exclude add|remove|list` |
| `sessionUnits` | `false` | the shell is started by systemd as a user service (`neri session enable`) instead of niri's start loop: restart on failure, a watchdog, the reason of every exit in `journalctl --user -u neri-shell` (from the next login) |
| `gameGamemode` | `true` | the focused game is registered with gamemoded (no `gamemoderun %command%` needed) |

MangoHud gets a config in the palette and the pixel font (`~/.config/MangoHud/MangoHud.conf`) as
long as its first line is neri's; delete that line and `neri recolor` never touches it again.

### Services

What on D-Bus and in the portals Neri does itself. Turned off, it is left to another program
(mako or dunst, waybar's tray, polkit-gnome, the GTK/GNOME portals). Notifications and the
tray change after a shell restart (`neri restart`), portals from the next login. The polkit window,
the screen-share picker and automount belong to [neri-agents](#neri-agents).

| Key | Default | Meaning |
|---|---|---|
| `agentNotif` | `true` | the notification server (`org.freedesktop.Notifications`) |
| `agentTray` | `true` | the tray (`org.kde.StatusNotifierWatcher`, at most 64 items) |
| `notifMax`, `notifHistory` | `4`, `50` | cards on screen at once; how many the history keeps |
| `notifPos` | `"top-right"` | where the cards appear: `top-right`, `top-left`, `top`, `bottom-right`, `bottom-left`, `bottom` (settings → notifications: click a spot on the screen map, a sample card shows there); they keep clear of the bar and the dock |
| `osdPos` | `"bottom"` | the volume and brightness OSD: `bottom`, `top`, `center`, `left`, `right` or a corner (`top-left`, `top-right`, `bottom-left`, `bottom-right`); it keeps clear of the bar |
| `osdBright` | `true` | show the OSD when the laptop backlight changes (keys, `brightnessctl`, the firmware); a desktop monitor has no backlight and nothing runs for it |
| `notifOffset`, `osdOffset` | `10`, `64` | distance of the notification cards and of the OSD from their screen edge, px (0–400); next to the bar it is counted from the bar |
| `notifImages` | `true` | pictures in cards (icons and previews; at most 1024², files ≤ 16 MB) |
| `notifOverride` | `"surface"` | who wins for cards and the centre: `surface` (the own values below) or `global` (the global radius, opacity and blur are forced; own values are kept but do nothing) |
| `notifRadius` | `-1` | corner radius of cards and the centre, px (0 to 24; -1 = as the global `radius`) |
| `notifAlpha` | `0` | opacity of cards (0.2 to 1; 0 = as intended by the theme) |
| `notifBorder` | `-1` | border width of cards (0 to 4; -1 = as intended) |
| `notifShadow` | `-1` | shadow strength of cards, % (0 to 100; -1 = as intended) |
| `notifBlur` | `-1` | blur behind cards: -1 as the global `blurShell`, 0 off, 1 on |
| `notifPersist` | `true` | the history survives a restart: `notifications.json` in the state folder, mode 600, at most `notifHistory` entries and 256 KB; texts never go to a log; off deletes the file |
| `notifBadge` | `true` | the bar bell shows the unread count (arrived while the centre was closed) instead of the history size |
| `notifCast` | `false` | notifications show in recordings and streams; off: viewers never see them (neri-niri ≥ `.5` simply leaves them out, other niri blacks them out) |
| `audioNames` | `{}` | your names for sound devices (outputs and microphones): PipeWire name (`pactl list short sinks`, `pactl list short sources`) → label, e.g. `{"alsa_output.usb-…-00.analog-stereo": "Headphones"}` |
| `mediaArtNet` | `true` | album covers from the player's web links (`curl`, https after redirects, ≤ 16 MB); off: only local files |
| `lyricsNet` | `false` | lyrics from lrclib.net (artist, title and length are sent) when the player has none and there is no `.lrc` or `.txt` file next to the track; asked only while the music popup shows lyrics, answers cached in `~/.cache/neri/lyrics` |
| `btReconnect` | `true` | when Bluetooth turns on (and once per login), connect the paired and trusted headphones, speakers, keyboards and mice that are not connected yet; phones and computers connect by themselves. Settings → bluetooth |
| `weatherCity`, `weatherUnits` | `"auto"`, `"c"` | the `weather` bar module and widget: a city (`Berlin`), `latitude, longitude`, or `auto`: the city that the system time zone names (`Africa/Cairo` → Cairo), checked against the geocoder's answer for that time zone so it is the right Cairo; that one city name is all that leaves the machine. Asked from open-meteo.com every 20 minutes while one of them is shown; `f` gives °F and mph. Settings → services → network |
| `portalFiles` | `true` | file dialogs from neri-files (else GTK) |

### Updates

`neri update` and settings → updates work on their own clone, `~/.local/share/neri/src` (your
working copy is never touched). A release is the newest `vX.Y.Z` tag; with `updateChannel`
`main` every commit of the branch is offered. Installing runs `install.sh --update` from the
new tree: it rebuilds from source, keeps every setting and needs no sudo. Nothing is replaced until every part has
built, and a module whose source did not change is not rebuilt. Before it starts, a rollback point goes to
`~/.local/state/neri/snapshots` (the last three are kept, `neri update snapshots` lists them): the programs and every
file the installer rewrites. A run that fails after it began changing things puts it all back by itself;
`neri update rollback` goes back to the newest point (your settings, screens and niri config are left as they are now). `neri update list` shows the last
eight releases with their signatures, `neri update to X.Y.Z` builds and installs one of them (only
what passes `updateVerify`). Before switching to an older version the settings are copied to
`~/.local/state/neri/settings-newer.json`; keys the older version dropped come back from it on the
next switch to a version at least as new. A switch to a whole version also rebuilds neri-niri at
that version's level (from the next login).

An update runs without sudo. When the components chosen at install time (`shot`, `games`, …)
want packages the system lacks — a new version brought a feature with a helper program — the
installer writes them to `~/.local/state/neri/packages-needed`; `neri update need` prints one
`sudo` command (`--run` runs it), `neri doctor` and settings → updates show it too, the tab with an
**install** button that opens it in a terminal. Only package names the repositories have go there.

| Key | Default | Meaning |
|---|---|---|
| `widgetAutoPlate` | `false` | opt-in (replaces the old `widgetAutoBack`, which is ignored): a bare widget whose wallpaper is too uneven for readable text (neither the light nor the dark ink would reach 4.5:1) gets a soft plate by itself; calm wallpapers keep the clean bare look |
| `keepPlayingOpaque` | `true` | a program that is making sound keeps full opacity while it is not focused (no fade over a browser video or a game); the shell writes a generated window rule while it plays |
| `updateCheck`, `updateEvery` | `true`, `6` | check by itself at login and every N hours (only a check and a card: installing is your click) |
| `updateChannel` | `"release"` | `release` (tags) or `main` (every commit) |
| `updateVerify` | `"auto"` | `auto`: once the installed version has keys in `keys/allowed_signers`, only tags signed by them install; `require`: never unsigned; `off`: no check |
| `searchFiles` | `false` | the launcher also looks for files by name in Documents, Downloads and Desktop (on top of `searchFolders`); never over the network |
| `searchLabels` | `true` | the group names (Apps, Windows, Files...) in a column at the left of the launcher results |
| `searchLearn` | `true` | what you pick often and lately comes higher in the launcher; the counts stay in the state folder of this computer |
| `searchPerGroup` | `5` | rows each result group shows (1 to 10) |
| `searchTotal` | `20` | rows in all groups together (4 to 30) |
| `searchIcon` | `16` | size of program icons in the launcher results, px (12 to 32) |
| `searchWidth` | `732` | width of the search window, px (480 to 1104; 732 is KRunner's) |
| `searchRows` | `10` | rows shown before the list scrolls (4 to 16); the window grows with the results up to this |
| `searchRowH` | `36` | height of a result row, px (24 to 48) |
| `searchTop` | `33` | where the top of the window stands, % of the screen height (5 to 60; a third, like KRunner) |
| `searchLeft` | `50` | horizontal position of the search window, % of the screen width (0 to 100; 50 is the centre) |
| `launcherRadius`, `launcherBorder` | `-1` | corner radius (0 to 24) and border (0 to 6) of the search window, px; `-1` follows the theme and the global `radius` |
| `launcherShadow` | `-1` | shadow strength of the search window, % (`0` none; `-1` follows the theme) |
| `launcherAlpha` | `0` | opacity of the search window, % (`0` follows `windowAlpha`; otherwise 20 to 100, and never below the readable minimum) |
| `launcherBlur` | `true` | the compositor's blur behind the search window (its strength is global, `blurStrength`) |
| `overrideMode` | `"surface"` | who is in charge when a surface (launcher, clipboard, drop-downs...) has its own corner radius, opacity, blur or shadow next to the global one: `surface` (its own value wins; not set means follow the global) or `global` (the global value is forced on every surface; the own values are kept but ignored) |
| `overrideRadius`, `overrideOpacity`, `overrideBlur`, `overrideShadow` | `""` | the same choice for one group of settings; empty follows `overrideMode` |
| `searchFolders` | `[]` | folders inside your home where the launcher may look for files by name (at most 8, for example `["~/Documents","~/Downloads"]`); empty: file search is off. The folders are walked on demand with a time limit, never over the network, and no indexer runs in the background |
| `updateRepo` | `""` | another repository URL; empty: where the install came from |

### Keys

| Key | Default | Meaning |
|---|---|---|
| `bindsAlt` | `{}` | a second key for the same action: binding id → keys (the same ids as `binds`); written as a second line of the same action in `binds.kdl`, skipped when invalid or taken |
| `binds` | `{}` | binding id → keys, e.g. `{"terminal": "Super+Return", "launcher-2": ""}` (`""` turns it off). Ids: `neri-shell binds list` |
| `customBinds` | `[]` | your commands: `[{"key": "Super+Shift+B", "cmd": "kitty -e btop"}]` (run with `sh -c`) |
| `kbLayout` | `""` | keyboard layouts, xkb codes separated by commas (`"us,ru"`, `"de"`, `"us,ara"`); empty: the keyboard layouts and variants the system itself is set up with (`localectl`: `/etc/vconsole.conf`, `00-keyboard.conf`), else from the system languages (LANG and LC_*: English gives `us`, every other language adds its layout, non-Latin ones after `us`) |
| `kbSwitch` | `"grp:alt_shift_toggle"` | the xkb option that switches layouts (`grp:ctrl_shift_toggle`, `grp:caps_toggle`, `grp:alt_space_toggle`); empty: no switch |

Keys are written as niri does: `Super` (the logo key; the old name `Mod` still works in config files), `Ctrl`, `Alt`, `Shift`, then a key name (`Q`,
`Slash`, `Page_Up`, `Print`, `XF86AudioMute`, `WheelScrollDown`). Anything the table cannot
express goes into your `~/.config/niri/config.kdl` below neri's line, in plain niri syntax, and wins.

### Bar modules from scripts

An executable file in `~/.config/neri/scripts/<name>` becomes the bar module `x:<name>` (settings
→ bar lists it with the built-in ones). The script prints a line on every update, plain text or
JSON; a script that keeps running streams lines, one that exits is run again after `interval`
seconds (60 by default; `"interval": 0` runs it once and never again). The same script can also be a desktop widget (settings → widgets →
script), where `\n` in the JSON `text` starts a new line; the bar shows the first line.

```sh
#!/bin/sh
# ~/.config/neri/scripts/weather: a 7×7 icon, the text, a theme colour, a click, every 10 minutes
t=$(curl -fs 'https://wttr.in/?format=%t' || echo '?')
printf '{"text":"%s","icon":"temp","color":"accent","click":"xdg-open https://wttr.in","interval":600}\n' "$t"
```

Twenty ready scripts come with the shell (settings → widgets has a «ready scripts: add them all» button; `neri scripts` lists them, `neri scripts add NAME` or
`add all` puts a copy in your folder; yours are never overwritten): `uptime` `load` `disk`
`memtop` `cpufreq` `power` `kernel` `vpn` `docker` `flatpak` `swap` `cputemp` `ipaddr` `wifi`
`yearprogress` `utc` `processes` `fan` `gitdir` `moon`. They use no network and no account (they
only read `/proc`, `/sys` and the tools already on the machine); each is a short `sh` file you
can read and change, and the few that take a setting (`disk`, `utc`, `gitdir`) say so at the top.

`color` is a theme role: `accent` `bright` `ok` `warn` `text` `dim`. `icon` is one of the shell's
7×7 icons, e.g. `cpu` `ram` `temp` `net` `wifi` `bt` `bell` `clock` `cal` `music` `play` `power`
`bolt` `leaf` `moon` `sun` `gauge` `chart` `drop` `folder` `image` `camera` `lock` `user` `gear`.

### Integrations: actions for the launcher

A program or script tells Neri what it can do with a manifest instead of code inside the shell. Today a manifest adds **actions to the launcher search** (type two or more letters: a title or a keyword finds it); the same file will later carry indicators and settings pages. The launcher also finds the **actions of `.desktop` files** (`[Desktop Action …]`: "New private window") and the actions of Neri's own apps, which ship in the same format inside the shell.

A manifest is a JSON file in `~/.config/neri/integrations/` (or `$XDG_DATA_DIRS/neri/integrations/`):

```json
{ "api": 1, "id": "my-tool", "name": "My Tool", "requires": "my-tool",
  "actions": [ { "title": "Do it", "keywords": "go run", "icon": "gear", "command": ["my-tool", "--do-it"] } ] }
```

`command` is a list of arguments, run without a shell: nothing typed in the search ever reaches it. `requires` is a program that must be in `PATH`, otherwise the manifest stays silent. `api` must be `1`; unknown fields are ignored, so a newer manifest does not break an older shell. Limits: a title of at most 80 characters, at most 64 actions and 32 arguments, a file of at most 64 KB. A manifest with the same `id` as a built-in one replaces it. `neri-shell integrations check` lists what was found and what is wrong.

Bar scripts have a **safe mode**: a script that fails within 3 seconds five times in a row is switched off, the bar shows `!` in its place, and `neri scripts check` says so. `neri scripts reset NAME` turns it back on.

### Widgets

`widgetContrast` (default `true`): widgets without a frame follow the wallpaper under them: on a light

Widget layouts: settings → desktop → widgets → **layouts** places several widgets at once (four ship with Neri: Aurora, Reef, Minimal, Focus; yours come from `~/.config/neri/layouts/*.json`, and a file with the name of a shipped one replaces it).
Applying one switches your other widgets off instead of deleting them and remembers the whole set and the panel look first; **put it back as it was** restores them. A layout file:
`{"name": "…", "about": "…", "about_ru": "…", "look": "plain|reef", "panel": "glass|solid|outline", "widgets": [{"kind": "sky", "size": "m", "fx": 0.70, "fy": 0.06, "frame": true}]}`;
`fx`, `fy` are the position as fractions of the monitor (so a layout fits any resolution), and a widget may also carry `source`, `style`, `anim`, `color`, `frame`, `label`, `seconds`, `date`. Widgets placed by a layout carry its id in `layout` and are replaced when another layout is applied.

`widgetPanel` (default `"glass"`): the style of widget panels: `glass`, `frost` (denser, with a sheen), `solid`, `pixel` (notched corners, a hard shadow on the pixel grid, a 2 px border), `outline` (transparent, corner brackets), `glow` (dark with a coloured halo). A widget can have its own (`panel` in its options). Every style is a complete recipe (corners, border, shadow, fill) that does not depend on the global corner and shadow settings. `widgetAlpha` (default `0`, as the style intends; 0.2 to 1): how opaque the fill is. `widgetLook` (default `"plain"`): the trim: `plain`, `accent` (a tag in the corner), `reef` (a highlighted top edge and bubbles that rise above the corner and stay for a widget without a panel), `hud` (corner sights). `widgetRadius` (default `-1` = as the style intends; 0 to 24, px): corner radius of every widget panel. `widgetBorder` (default `-1`; 0 to 4): border width. `widgetShadow` (default `-1`; 0 to 100, %): shadow strength. `widgetBlur` (default `true`): glass blur behind each widget plate (still needs the global blur on); only the widget's own rectangle is blurred. `widgetOverrideMode` (default `"surface"`; `surface` or `global`): who wins when a widget has its own radius, border, shadow, opacity or blur (set in its Settings page): `surface` keeps the widget's own value, `global` makes the shared `widget*` values rule every widget. Per widget (inside `widgets`): `radius`, `border`, `shadow`, `alpha`, `blur` (-1 follow, 0 off, 1 on) and `refresh` (seconds between redraws of the live parts, 0 = every second).

`barPanel` (default `"glass"`; empty = the classic look of the theme): the style of the floating and split bar plates (the same names as `widgetPanel`). `barRadius` and `barBorder` (default `20` and `1`; `-1` = by style): their corner radius and border width. `barSplitGap` (default `6`; 2 to 32, px): the smallest gap between the plates of the split bar.

`barSplit` (default `false`): split bar: three separate plates (left group, middle, right) with gaps instead of one strip; the island is the middle one. `barPills` (default `false`; only with `barSplit`): every group between separators gets its own capsule (workspaces · stats · clock · weather · toggles · battery), the separators become gaps of `barSplitGap`. `kbdLight` (default `"idle_battery"`; `keep` or `idle`): the keyboard backlight goes out when idle (by default only on battery) and comes back with the first key; `kbdIdleSecs` (default `20`): after how many seconds. It goes through logind, no root; on an ASUS TUF the backlight drew about 1.5 W.

`widgets` is a list of `{"id", "kind", "on", "x", "y", "source", "style", "anim", "size",
"color", "frame", "label", "seconds", "date", "text"}`: `kind` is `clock` `graph` `net` `media`
`cal` `weather` `bt` `script` `note` (`bt`: the connected Bluetooth devices with their battery, a click opens settings → bluetooth); graphs take `source` `cpu` `ram` `temp` `gpu` `swap` and
`style` `bars` `line` `blocks` `wave` `dots`; a `script` widget takes the script's file name as
`source`. `x`/`y` of -1 means the default place. Easier to arrange with the
mouse: settings → widgets, edit mode.

## Widget files

Four things you can write yourself, next to `shell.json`. None of them is ever overwritten by neri.

| File | What it is |
|---|---|
| `~/.config/neri/designs/*.json` | your saved widget designs: «save as a new design» in a widget's menu writes a new file (never over an existing one); the gallery lists them under «my designs» |
| `~/.config/neri/quotes.txt` | your quotes for the quote widget, one per line as `text — author`; lines starting with `#` are ignored; while the file has any, they replace the built-in ones |
| `~/.config/neri/note.txt` | the text of the note widget; edit it in any editor, the widget follows the file |
| `~/.config/neri/countdown.txt` | dates for the countdown widget, one per line as `YYYY-MM-DD label`; past dates are skipped; with none, it counts down to the next New Year |
| `~/.config/neri/agenda.ics`, `~/.config/neri/agenda/*.ics` | calendar files for the agenda widget (start time and title of every event; times in UTC are shown in local time; recurrence rules are not expanded) |
| `~/.config/neri/todo.txt` | the to-do widget: one task per line, `[x] text` or `x text` is done, anything else is open |

Bar designs you save (settings → bar → designs → «save this bar as a new design») are files in `~/.config/neri/bar-designs/*.json`; the built-in designs are never written to, «copy» makes an editable copy of any of them, and «update» writes the bar as it is now into one of yours.

Designs of other people can be installed as data: `neri design import FILE` or `neri design import https://…` (a JSON file naming a widget kind, one of its designs, size and colours; no code, scripts are refused, 64 KB at most). The author, licence and source stay in the file and show in `neri design list`; `neri design export ID` prints one to share.

The quote changes once a day (at midnight) and the countdown once a day: neither polls anything. The widget `design` field is written to `shell.json` only when it is not the classic one.

## files.json

| Key | Default | Meaning |
|---|---|---|
| `view` | `"grid"` | `grid` or `list` |
| `zoom` | `2` | icon size in the grid, 0…4 |
| `hidden`, `foldersFirst` | `false`, `true` | |
| `sort`, `desc` | `"name"`, `false` | `name` `size` `time` `type` |
| `thumbs`, `thumbMaxMb` | `true`, `40` | thumbnails, and the largest image to thumbnail, MB. The cache `~/.cache/neri/thumbs` (shared with the wallpaper picker) tidies itself once a day: thumbnails not opened for 120 days go, and it stays under 512 MB |
| `sidebar`, `info` | `true`, `false` | places on the left, details on the right |
| `devices` | `true` | drives, USB sticks, phones and cameras in the sidebar |
| `network` | `true` | the «network» section: mounted shares and «connect…» |
| `servers` | `[]` | addresses you connected to (`smb://nas/media`, `sftp://me@host/`), never with a password; one click mounts them again |
| `placesOrder` | `[]` | your order of the places: `home`, `desktop`, `documents`, `downloads`, `music`, `pictures`, `videos`, `trash` and bookmark paths; drag a place along the sidebar to set it |
| `placesHidden`, `devsHidden` | `[]`, `[]` | places and devices you hid (right click → hide; right click → show hidden brings them back) |
| `collapsed` | `[]` | folded sidebar sections: `places`, `devices`, `network` (a click on the section title) |
| `terminal` | `"kitty"` | «open terminal here» |
| `confirmTrash`, `singleClick`, `split` | `false` | |
| `width`, `height` | `1060`, `660` | window size at start |

Phones, cameras and network shares go through gvfs (`gio mount`): the packages `gvfs-mtp`
(Android), `gvfs-gphoto2` (cameras), `gvfs-afc` (iPhone) and `gvfs-smb` (Windows shares) add the
backends; sftp, ftp and WebDAV are in gvfs itself. A password is asked in the window and handed
to `gio` over a pipe; it is not stored. Kernel mounts (cifs, nfs, sshfs, rclone) show up too.
A phone shows in the sidebar as soon as file transfer is on (neri-agents mounts it by
itself). An encrypted drive (LUKS, BitLocker) asks for its password on a click (`neri-files
--unlock /dev/…` opens that window); udisks opens it, and «eject» locks it again before the
drive is powered off. A right click on a place or a drive opens it in a new tab or the other pane.

Its shortcuts are the usual ones (Ctrl+C/X/V, F2, Delete, Ctrl+T, Ctrl+L, Ctrl+H …) and match by
key position, so they work in any keyboard layout.

## neri-play

`neri-play [FILE|DIR|URL…]` plays every format ffmpeg knows through libmpv (the `mpv` package,
loaded at run time). One file opens its folder as a playlist in natural order. The position is
remembered in `~/.local/state/neri/play/` and frames are saved to the Pictures folder.
Keys: space pause, ←/→ 5 s (Shift 1 s, Ctrl 30 s), ↑/↓ or the wheel volume, F fullscreen, M mute,
N/P next/previous, [ ] speed, A audio track, S subtitles, L repeat, X pixel scaling, C save a
frame, `,` `.` frame step, 1…9 jump to 10…90 %, I details, Q quit. `NERI_PLAY_OPTS="hwdec=no,…"`
passes extra mpv options. The look (palette, language, font) is the viewer's (`fontView`).

## neri-shot

`~/.config/neri/shot.json`, also edited by settings → screenshots.

| Key | Default | Meaning |
|---|---|---|
| `dir` | `""` | screenshot folder; empty: Pictures/Screenshots |
| `copy`, `save`, `loupe`, `notify` | `true` | copy, save, magnifier, notification |
| `delay` | `3` | timer, seconds |
| `confirm` | `space` | `space`: select, then Space or Enter takes the shot; `instant`: the shot is taken as soon as the mouse is released (area, window), and a full-screen shot at once, without the overlay |
| `prefix` | `neri` | the start of the file name |
| `recordAudio` | `off` | sound of screen recordings: `off`, `mic` (default microphone), `system` (what is playing) |
| `recordDir` | `""` | folder of screen recordings; empty: the Videos folder of your home (separate from the screenshot folder) |
| `recordFps` | `0` | frames per second of recordings: `0` as the screen, or `30` / `60` |
| `recordQuality` | `normal` | recording quality: `normal`, `high` (larger files), `small` |
| `recordShare` | `false` | also make a copy under 16 MB for WhatsApp after every recording (`name-share.mp4`) |

## neri-agents

`~/.config/neri/agents.json`, also edited by settings → services and by `neri-agents enable|disable PART`.
`neri-agents status` says what is on and who does the job.

| Key | Default | Meaning |
|---|---|---|
| `polkit` | `true` | the polkit password window; off: another agent |
| `screencast` | `true` | the screen-share picker and portal backend (niri); off: GNOME's window |
| `automount` | `true` | drives, memory cards, discs, phones (Android file transfer), cameras and iPhones mount by themselves when plugged in |
| `automountOpen` | `false` | open what was mounted at once; off: a notification with «open» |
