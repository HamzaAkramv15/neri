// Adaptive keyboard colour: the RGB keyboard takes the colour of the kind of program you are in (a terminal is green, a browser blue, a game red…).
// ASUS laptops only for now: the colour goes through asusd (D-Bus `xyz.ljones.Asusd`, interface `xyz.ljones.Aura`, property `LedModeData`), no root.
// What the person had before (the effect, colours, speed) is read first and kept in a file, and put back when the option is switched off,
// also after a restart or a crash of the shell. Setting `kbdAdaptive` (default off). Nothing is written to the keyboard until it is switched on.

use std::sync::mpsc::{channel, Sender};
use std::sync::OnceLock;
use zbus::zvariant::{OwnedValue, Value};

const DEST: &str = "xyz.ljones.Asusd";
const IFACE: &str = "xyz.ljones.Aura";
const PROP: &str = "LedModeData";

/// the kinds of place a person can be in, by the program in front of them
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Terminal,
    Browser,
    Code,
    Game,
    Media,
    Files,
    Chat,
    Office,
    /// nothing focused, or a program that is none of the above
    Other,
}

/// which place a program (its `app_id`) belongs to
pub fn place_of(app_id: &str) -> Place {
    let a = app_id.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| a.contains(w));
    if a.is_empty() {
        Place::Other
    } else if has(&["kitty", "alacritty", "foot", "wezterm", "konsole", "gnome-terminal", "xterm", "ptyxis", "terminal", "tilix", "st-256color"]) {
        Place::Terminal
    } else if has(&["steam_app", "steam", "lutris", "heroic", "umu-", "gamescope", "minecraft", "prismlauncher", ".exe", "bottles", "wine"]) {
        Place::Game
    } else if has(&["firefox", "librewolf", "chrome", "chromium", "brave", "vivaldi", "zen", "epiphany", "falkon", "qutebrowser", "floorp", "waterfox", "opera"]) {
        Place::Browser
    } else if has(&["code", "codium", "zed", "neovide", "nvim", "emacs", "jetbrains", "idea", "pycharm", "clion", "rustrover", "sublime", "kate", "gedit", "helix", "lapce", "kdevelop", "godot"]) {
        Place::Code
    } else if has(&["mpv", "vlc", "neri-play", "spotify", "celluloid", "totem", "rhythmbox", "elisa", "amberol", "strawberry", "jellyfin", "kodi", "youtube", "obs"]) {
        Place::Media
    } else if has(&["neri-files", "dolphin", "nautilus", "thunar", "pcmanfm", "nemo", "caja", "ranger", "yazi", "spacefm"]) {
        Place::Files
    } else if has(&["telegram", "discord", "vesktop", "element", "signal", "slack", "thunderbird", "evolution", "geary", "mail", "whatsapp", "teams", "zoom", "kmail", "fractal", "dino", "hexchat", "irc"]) {
        Place::Chat
    } else if has(&["libreoffice", "soffice", "onlyoffice", "okular", "evince", "zathura", "calligra", "abiword", "gnumeric", "obsidian", "logseq", "xournal", "papers"]) {
        Place::Office
    } else {
        Place::Other
    }
}

/// the colour of a place (red, green, blue); `Other` uses the desktop's accent so an unknown program still looks like Neri
pub fn colour_of(p: Place, accent: u32) -> [u8; 3] {
    match p {
        Place::Terminal => [0, 210, 90],
        Place::Browser => [50, 130, 255],
        Place::Code => [150, 80, 255],
        Place::Game => [255, 30, 30],
        Place::Media => [255, 50, 160],
        Place::Files => [255, 170, 20],
        Place::Chat => [20, 215, 225],
        Place::Office => [235, 235, 255],
        Place::Other => [(accent >> 16) as u8, (accent >> 8) as u8, accent as u8],
    }
}

/// the effect that is on now, as one line of numbers, so it can be kept in a file and put back: mode zone r g b r2 g2 b2 speed direction
fn encode(v: &Value) -> Option<String> {
    let Value::Structure(s) = v else { return None };
    let f = s.fields();
    let num = |x: &Value| -> Option<u32> { u32::try_from(x).ok() };
    let rgb = |x: &Value| -> Option<[u8; 3]> {
        let Value::Structure(t) = x else { return None };
        let b = t.fields();
        Some([u8::try_from(&b[0]).ok()?, u8::try_from(&b[1]).ok()?, u8::try_from(&b[2]).ok()?])
    };
    let text = |x: &Value| -> Option<String> { String::try_from(x.try_clone().ok()?).ok() };
    if f.len() != 6 {
        return None;
    }
    let (c1, c2) = (rgb(&f[2])?, rgb(&f[3])?);
    Some(format!("{} {} {} {} {} {} {} {} {} {}", num(&f[0])?, num(&f[1])?, c1[0], c1[1], c1[2], c2[0], c2[1], c2[2], text(&f[4])?, text(&f[5])?))
}

fn decode(line: &str) -> Option<Value<'static>> {
    let p: Vec<&str> = line.split_whitespace().collect();
    if p.len() != 10 {
        return None;
    }
    let n = |i: usize| p[i].parse::<u32>().ok();
    let b = |i: usize| p[i].parse::<u8>().ok();
    Some(Value::from((n(0)?, n(1)?, (b(2)?, b(3)?, b(4)?), (b(5)?, b(6)?, b(7)?), p[8].to_string(), p[9].to_string())))
}

fn saved_path() -> std::path::PathBuf {
    neri_px::paths::state_dir().join("kbd-colour-before")
}

/// the static effect in a colour, keeping the speed and direction fields the daemon wants
fn static_colour(c: [u8; 3]) -> Value<'static> {
    Value::from((0u32, 0u32, (c[0], c[1], c[2]), (0u8, 0u8, 0u8), "Med".to_string(), "Right".to_string()))
}

enum Job {
    /// colour for the keyboard now (None: back to what the person had)
    Colour(Option<[u8; 3]>),
}

/// where the Aura object lives (the child of /xyz/ljones/aura that has the interface): found once per connection
fn find_path(c: &zbus::blocking::Connection) -> Option<String> {
    let r = c.call_method(Some(DEST), "/xyz/ljones/aura", Some("org.freedesktop.DBus.Introspectable"), "Introspect", &()).ok()?;
    let xml: String = r.body().deserialize().ok()?;
    xml.split("<node name=\"").skip(1).filter_map(|s| s.split('"').next()).map(|n| format!("/xyz/ljones/aura/{n}")).find(|p| {
        c.call_method(Some(DEST), p.as_str(), Some("org.freedesktop.DBus.Properties"), "Get", &(IFACE, PROP)).is_ok()
    })
}

fn get(c: &zbus::blocking::Connection, path: &str) -> Option<String> {
    let r = c.call_method(Some(DEST), path, Some("org.freedesktop.DBus.Properties"), "Get", &(IFACE, PROP)).ok()?;
    let v: OwnedValue = r.body().deserialize().ok()?;
    let inner: &Value = &v;
    let inner = if let Value::Value(x) = inner { x.as_ref() } else { inner };
    encode(inner)
}

fn set(c: &zbus::blocking::Connection, path: &str, v: Value<'_>) -> Result<(), String> {
    c.call_method(Some(DEST), path, Some("org.freedesktop.DBus.Properties"), "Set", &(IFACE, PROP, v)).map(|_| ()).map_err(|e| e.to_string())
}

fn worker(rx: std::sync::mpsc::Receiver<Job>) {
    let Ok(c) = zbus::blocking::Connection::system() else { return };
    let Some(path) = find_path(&c) else {
        eprintln!("neri: the keyboard colour could not be set: asusd (the ASUS keyboard service) was not found on the system bus");
        return;
    };
    for job in rx {
        let Job::Colour(want) = job;
        match want {
            Some(col) => {
                // keep what the person had, once: the first time only (a file left from before a crash counts)
                if !saved_path().exists() {
                    if let Some(line) = get(&c, &path) {
                        let _ = crate::config::write_state(&saved_path(), &line, "the keyboard colour you had before");
                    }
                }
                if let Err(e) = set(&c, &path, static_colour(col)) {
                    eprintln!("neri: the keyboard colour was not set: {e}");
                }
            }
            None => {
                if let Some(v) = std::fs::read_to_string(saved_path()).ok().and_then(|l| decode(l.trim())) {
                    match set(&c, &path, v) {
                        Ok(()) => {
                            let _ = std::fs::remove_file(saved_path());
                        }
                        Err(e) => eprintln!("neri: the keyboard colour you had before could not be put back: {e}"),
                    }
                }
            }
        }
    }
}

fn sender() -> &'static Sender<Job> {
    static S: OnceLock<Sender<Job>> = OnceLock::new();
    S.get_or_init(|| {
        let (tx, rx) = channel();
        std::thread::spawn(move || worker(rx));
        tx
    })
}

/// is there a keyboard whose colour can be set this way (asusd running)? Asked once, from a thread, so a slow bus never stalls the shell
pub fn present() -> bool {
    static P: OnceLock<bool> = OnceLock::new();
    *P.get_or_init(|| {
        if std::env::var_os("NERI_NO_KBD").is_some() || !crate::kbdlight::present() {
            return false;
        }
        std::path::Path::new("/usr/bin/asusctl").exists() || std::path::Path::new("/usr/local/bin/asusctl").exists()
    })
}

/// what the shell remembers between calls: the colour last sent, so the same one is not sent again
#[derive(Default)]
pub struct State {
    last: Option<Option<[u8; 3]>>,
}

impl State {
    /// call on every focus change and when the setting changes: `on` is the setting, `app_id` the focused program's, `accent` the desktop's
    pub fn update(&mut self, on: bool, app_id: &str, accent: u32) {
        if !present() {
            return;
        }
        let want = if on { Some(colour_of(place_of(app_id), accent)) } else { None };
        if self.last == Some(want) {
            return;
        }
        // off and never on in this run: only a file left by an earlier run needs putting back
        if !on && self.last.is_none() && !saved_path().exists() {
            self.last = Some(want);
            return;
        }
        self.last = Some(want);
        let _ = sender().send(Job::Colour(want));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_land_in_their_places() {
        assert_eq!(place_of("kitty"), Place::Terminal);
        assert_eq!(place_of("org.mozilla.firefox"), Place::Browser);
        assert_eq!(place_of("librewolf"), Place::Browser);
        assert_eq!(place_of("code"), Place::Code);
        assert_eq!(place_of("steam_app_1091500"), Place::Game);
        assert_eq!(place_of("Nivalis Nights.exe"), Place::Game);
        assert_eq!(place_of("mpv"), Place::Media);
        assert_eq!(place_of("neri-files"), Place::Files);
        assert_eq!(place_of("org.telegram.desktop"), Place::Chat);
        assert_eq!(place_of("libreoffice-writer"), Place::Office);
        assert_eq!(place_of(""), Place::Other);
        assert_eq!(place_of("some-unknown-thing"), Place::Other);
    }

    #[test]
    fn every_place_has_its_own_colour_and_other_follows_the_accent() {
        let places = [Place::Terminal, Place::Browser, Place::Code, Place::Game, Place::Media, Place::Files, Place::Chat, Place::Office];
        let cols: Vec<[u8; 3]> = places.iter().map(|p| colour_of(*p, 0x112233)).collect();
        for (i, a) in cols.iter().enumerate() {
            assert!(cols.iter().skip(i + 1).all(|b| a != b), "two places share a colour");
        }
        assert_eq!(colour_of(Place::Other, 0xa78bfa), [0xa7, 0x8b, 0xfa]);
    }

    #[test]
    fn the_effect_you_had_survives_a_round_trip_through_the_file() {
        let line = "0 0 133 98 145 0 0 0 Med Right";
        let v = decode(line).expect("decodes");
        assert_eq!(encode(&v).as_deref(), Some(line));
        assert!(decode("0 0 1 2").is_none(), "a damaged file is refused, not guessed");
        assert!(decode("0 0 300 98 145 0 0 0 Med Right").is_none(), "a colour byte over 255 is refused");
    }

    #[test]
    fn no_keyboard_means_nothing_is_sent() {
        // NERI_NO_KBD (set by the test runner's environment in the gate) or no asusd: update() must not panic or spawn work
        let mut s = State::default();
        s.update(true, "kitty", 0xa78bfa);
        s.update(false, "", 0xa78bfa);
    }

    /// on a machine with asusd: flashes the keyboard red for a second and puts the effect back (run by hand: cargo test -- --ignored kbd_hardware)
    #[test]
    #[ignore]
    fn kbd_hardware_round_trip() {
        let c = zbus::blocking::Connection::system().expect("system bus");
        let path = find_path(&c).expect("asusd aura object");
        let before = get(&c, &path).expect("read the effect");
        set(&c, &path, static_colour([255, 0, 0])).expect("set red");
        let during = get(&c, &path).expect("read again");
        assert!(during.starts_with("0 0 255 0 0"), "the colour did not take: {during}");
        std::thread::sleep(std::time::Duration::from_millis(1200));
        set(&c, &path, decode(&before).expect("decodes")).expect("put back");
        assert_eq!(get(&c, &path).as_deref(), Some(before.as_str()), "the effect was not restored exactly");
    }
}
