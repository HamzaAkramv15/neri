English · [Русский](DEFAULTS.ru.md)

# What a fresh install does by default (the smart-defaults audit, T7)

Reviewed 2026-12-09 against the shipped example settings (`shell/data/config-golden/`, 226 keys). The rule: nothing leaves the machine
without a reason the person can read, nothing interrupts without need, and every default can be changed on a page of the settings.

## Things that touch the network

| Default | What is sent, to whom | Why it is on | Where to change it |
|---|---|---|---|
| `updateCheck` on, every 6 hours | a request for the release tags of the project's GitHub repository; nothing about the machine | updates are the main safety feature; off in package-managed builds | settings → updates |
| `lyricsNet` off | (when turned on) the artist and title of the playing track, to lrclib.net | nothing leaves the machine until you say so; **asked in the first-run setup** with the switch next to the sentence; the player's own text and `.lrc` files still show | settings → apps (agents), first-run setup |
| `mediaArtNet` on | nothing of ours: the cover address that the player itself published is fetched (http/https only, size-limited) | covers would be empty otherwise | settings → apps (agents) |
| `weatherCity` auto | no address lookup: the city comes from the system time zone; the weather request carries that city's coordinates only | the weather widget works at once | settings → desktop → widgets |
| install counter | one anonymous request when installing (no identifier) | the maintainer's only count of installs | `./install.sh --no-count` |

Nothing else is online by default. The wallpaper deck's online sources (planned) will be off until switched on, and say what they send.

## Things that interrupt, protect or wake

| Default | Value | Note |
|---|---|---|
| notifications | stay 7 s, critical ones stay until dismissed; 50 in history | `gameDnd` on: while a game or a full-screen window runs, cards go to the history only |
| privacy indicators | camera, microphone and screen sharing show in the bar | `privacyCam/Mic/Screen` |
| lock | after 10 minutes idle; suspend waits until every screen is locked (`lockSleep`) | |
| do not disturb | off, schedule 22:00–07:00 only when switched on | |
| night light | off; 4000 K when switched on, 20:00–07:00 | |
| caffeine | off; no automatic keep-awake except when asked | `caffeineAuto` |
| widgets without a plate | `widgetAutoPlate` off: a bare widget stays bare unless you switch this on (then a plate appears only where the wallpaper makes the text unreadable) | settings → widgets |
| windows that make sound | `keepPlayingOpaque` on: they do not fade when unfocused | `shell.json` key, no settings page |
| second keys | `bindsAlt` empty: no action has a second key until you record one | settings → keys |
| keyboard colour from the screen | `kbdAdaptive` off; when switched on, follows the focused window (`kbdAdaptMode` `window`) | settings → devices → power |
| shutdown, restart, log out | need a second press within four seconds | |

## Comfort

Animations on («less motion» and lite mode switch them off, also automatically in a virtual machine), 24-hour clock, week starts on
Monday, English or the system language, the colours of the chosen palette (the wallpaper does not recolour the desktop unless asked).

## Result

No default was changed by this audit: each one is either needed for the feature to work (and said so where it is chosen) or is the
protective choice. Open for later: a single «privacy» page that lists the network rows above in one place (the rows are on three pages now).
