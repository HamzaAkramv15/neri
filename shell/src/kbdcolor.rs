// Adaptive keyboard colour: the RGB keyboard follows what is on the screen (mode "screen": a green wallpaper makes it green, a black image dark,
// Chrome's colours make it Chrome's) or the kind of program you are in (mode "program": a terminal is green, a browser blue, a game red…).
// Screen mode samples a tiny downscaled copy of the focused screen with `grim` every second or two (60 ms; nothing is stored or sent), takes the
// dominant colour by hue (red and green do not average to brown), and glides to it.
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
    /// look at the screen now (the focus moved, the setting changed): do not wait for the timer
    Poke,
}

/// what the sampler thread is told: whether to look at the screen, which one, and how often (the shell fills it in; the thread keeps its own time,
/// so the pace does not depend on the shell's one-second tick)
#[derive(Clone, Default)]
struct Params {
    screen: bool,
    output: String,
    battery: bool,
    /// the focused window's place on the screen and how much the rest counts (1: once, 0: not at all)
    focus: Option<(Region, f32)>,
    /// how a colour is turned into what the keyboard shows (accurate, natural, vivid, cinematic, subtle)
    profile: Profile,
}

static PARAMS: std::sync::Mutex<Params> = std::sync::Mutex::new(Params { screen: false, output: String::new(), battery: false, focus: None, profile: Profile::Natural });

pub use crate::kbdlab::Region;
use crate::kbdlab::{self as lab, Lab, Profile};

/// the pixels of a binary PPM (`P6`), as `rgb` for `dominant`
fn ppm_pixels(data: &[u8]) -> Option<(usize, &[u8])> {
    // "P6\nW H\n255\n" (grim writes exactly that); comments are not expected
    let mut pos = 0;
    let mut fields = vec![];
    while fields.len() < 4 && pos < data.len() {
        while pos < data.len() && data[pos].is_ascii_whitespace() {
            pos += 1;
        }
        let start = pos;
        while pos < data.len() && !data[pos].is_ascii_whitespace() {
            pos += 1;
        }
        fields.push(std::str::from_utf8(&data[start..pos]).ok()?);
    }
    pos += 1;
    let (w, h): (usize, usize) = (fields.get(1)?.parse().ok()?, fields.get(2)?.parse().ok()?);
    (*fields.first()? == "P6" && *fields.get(3)? == "255").then_some(())?;
    data.get(pos..pos + w * h * 3).map(|d| (w, d))
}

/// look at the screen once: a small copy of the output (5 % of its size; the cost is the compositor's copy, ~65 ms whatever the size), analysed
fn sample_screen(output: &str, region: Option<(Region, f32)>, prev_hue: Option<f32>) -> Option<lab::Analysis> {
    let mut cmd = std::process::Command::new("grim");
    cmd.args(["-s", "0.05", "-t", "ppm"]);
    if !output.is_empty() {
        cmd.args(["-o", output]);
    }
    let out = cmd.arg("-").stderr(std::process::Stdio::null()).output().ok().filter(|o| o.status.success())?;
    let (w, px) = ppm_pixels(&out.stdout)?;
    Some(lab::analyse(px, w, region, prev_hue))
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
    // what the keyboard shows now (None: not ours yet); the filtered target before the profile; the hue chosen last; how many looks in a row saw nothing change
    let mut shown: Option<Lab> = None;
    let mut smooth: Option<Lab> = None;
    let mut hue: Option<f32> = None;
    let mut quiet = 0u32;
    let keep_original = |c: &zbus::blocking::Connection, path: &str| {
        // keep what the person had, once: the first time only (a file left from before a crash counts)
        if !saved_path().exists() {
            if let Some(line) = get(c, path) {
                let _ = crate::config::write_state(&saved_path(), &line, "the keyboard colour you had before");
            }
        }
    };
    // a glide in OKLab (no muddy middle between two hues), as many steps as the size of the change deserves
    let glide = |c: &zbus::blocking::Connection, path: &str, shown: &mut Option<Lab>, to: Lab| {
        let from = shown.unwrap_or(to);
        let (steps, pause) = if shown.is_some() { lab::glide_plan(from, to) } else { (1, 0) };
        for i in 1..=steps {
            let rgb = lab::to_srgb(lab::mix(from, to, i as f32 / steps as f32));
            if let Err(e) = set(c, path, static_colour(rgb)) {
                eprintln!("neri: the keyboard colour was not set: {e}");
                return;
            }
            if i < steps {
                std::thread::sleep(std::time::Duration::from_millis(pause));
            }
        }
        *shown = Some(to);
    };
    let mut poke = false;
    loop {
        let p = PARAMS.lock().map(|p| p.clone()).unwrap_or_default();
        // while the screen is followed the thread wakes by itself: twice a second on the charger, every 1.5 s on battery; a screen that has not changed
        // for a while is looked at less and less (up to three times as rarely), and a focus change brings it back at once
        let base = if p.battery { 1500 } else { 500 };
        let wait = if p.screen { std::time::Duration::from_millis(base * (1 + (quiet / 4).min(2)) as u64) } else { std::time::Duration::from_secs(3600) };
        let mut job = if poke {
            poke = false;
            None
        } else {
            match rx.recv_timeout(wait) {
                Ok(j) => Some(j),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
                Err(_) => return,
            }
        };
        // only the newest instruction counts: what piled up while a glide ran is read through, the last one acted on (a restore is never skipped)
        while let Ok(next) = rx.try_recv() {
            job = match (job, next) {
                (_, Job::Poke) => Some(Job::Poke),
                (_, n) => Some(n),
            };
        }
        match job {
            Some(Job::Colour(Some(col))) => {
                keep_original(&c, &path);
                smooth = None;
                glide(&c, &path, &mut shown, lab::from_srgb(col));
            }
            Some(Job::Colour(None)) => {
                shown = None;
                smooth = None;
                hue = None;
                if let Some(v) = std::fs::read_to_string(saved_path()).ok().and_then(|l| decode(l.trim())) {
                    match set(&c, &path, v) {
                        Ok(()) => {
                            let _ = std::fs::remove_file(saved_path());
                        }
                        Err(e) => eprintln!("neri: the keyboard colour you had before could not be put back: {e}"),
                    }
                }
            }
            Some(Job::Poke) | None => {
                if !p.screen {
                    continue;
                }
                let Some(a) = sample_screen(&p.output, p.focus, hue) else { continue };
                hue = a.hue;
                let tgt = lab::target(&a);
                // filter: a small change is taken in part (noise, a blinking cursor), a big one at once (a scene change)
                let was = smooth;
                let next = match was {
                    Some(s) => lab::mix(s, tgt, lab::follow_gain(s, tgt)),
                    None => tgt,
                };
                quiet = if was.is_some_and(|s| lab::delta_e(s, tgt) < 0.015) { quiet.saturating_add(1) } else { 0 };
                smooth = Some(next);
                let out = lab::treat(next, p.profile);
                // a difference nobody can see is not sent (the daemon writes its settings at every change)
                if shown.is_none_or(|s| lab::delta_e(s, out) >= 0.02) {
                    keep_original(&c, &path);
                    glide(&c, &path, &mut shown, out);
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

/// is `grim` here (screen mode needs it)? Asked once
pub fn screen_ok() -> bool {
    static P: OnceLock<bool> = OnceLock::new();
    *P.get_or_init(|| neri_px::paths::find_exe("grim").is_some())
}

/// what `State::update` needs to know
pub struct Ctx<'a> {
    /// the setting `kbdAdaptive`
    pub on: bool,
    /// `kbdAdaptMode`: "screen" (what is on the screen) or "program" (the kind of program in front of you)
    pub mode: &'a str,
    /// the focused program's app id
    pub app_id: &'a str,
    /// the desktop's accent (RGB), for programs that are none of the known kinds
    pub accent: u32,
    /// the focused output, for the screen mode
    pub output: &'a str,
    /// the lock screen is up or the keyboard light is off for idleness: nobody sees it, so nothing is sampled
    pub paused: bool,
    /// on battery: the screen is looked at less often
    pub battery: bool,
    /// the focused window's place on the screen (fractions), if it is on the screen now
    pub focus: Option<Region>,
    /// `kbdAdaptProfile`: accurate, natural, vivid, cinematic or subtle
    pub profile: &'a str,
}

/// what the shell remembers between calls: the colour last sent, so the same one is not sent again
#[derive(Default)]
pub struct State {
    last: Option<Option<[u8; 3]>>,
}

impl State {
    /// call on every focus change and from the tick: the setting may have changed. In screen mode this only tells the sampler thread what to
    /// look at; the looking is its own
    pub fn update(&mut self, c: &Ctx) {
        if !present() {
            return;
        }
        let screen = c.on && c.mode != "program" && screen_ok() && !c.paused;
        // "window": only the focused window counts; "screen": all of it, the focused window three times as much
        let focus = c.focus.map(|r| (r, if c.mode == "window" { 0.0 } else { 1.0 }));
        let profile = Profile::from_name(c.profile);
        if let Ok(mut p) = PARAMS.lock() {
            if p.screen != screen || p.output != c.output || p.battery != c.battery || p.focus != focus || p.profile != profile {
                *p = Params { screen, output: c.output.to_string(), battery: c.battery, focus, profile };
                // the thread may be asleep with the old pace (or long between looks): wake it, so a new window, screen or profile shows at once
                if screen {
                    let _ = sender().send(Job::Poke);
                }
            }
        }
        if c.on && c.mode != "program" && screen_ok() {
            self.last = Some(Some([0, 0, 0]));
            return;
        }
        let want = if c.on { Some(colour_of(place_of(c.app_id), c.accent)) } else { None };
        if self.last == Some(want) {
            return;
        }
        // off and never on in this run: only a file left by an earlier run needs putting back
        if !c.on && self.last.is_none() && !saved_path().exists() {
            self.last = Some(want);
            return;
        }
        self.last = Some(want);
        let _ = sender().send(Job::Colour(want));
    }
}

/// `neri-shell kbd-probe [FILE.ppm | --live [OUTPUT]]`: what the colour engine makes of one picture, as text: the palette with shares, the target,
/// and what each profile would show. With a file it never touches the screen; `--live` takes ONE sample of the screen (the person asked for it by
/// typing it), prints the numbers and keeps no image. Nothing is written to the keyboard
pub fn probe(args: &[&str]) -> i32 {
    let (data, label) = match args.first().copied() {
        Some("--live") => {
            let output = args.get(1).copied().unwrap_or("");
            let mut cmd = std::process::Command::new("grim");
            cmd.args(["-s", "0.05", "-t", "ppm"]);
            if !output.is_empty() {
                cmd.args(["-o", output]);
            }
            match cmd.arg("-").output() {
                Ok(o) if o.status.success() => (o.stdout, "one sample of the screen".to_string()),
                _ => {
                    eprintln!("kbd-probe: grim could not capture the screen (is it installed? is this a Wayland session?)");
                    return 1;
                }
            }
        }
        Some(f) if !f.starts_with('-') => match std::fs::read(f) {
            Ok(d) => (d, f.to_string()),
            Err(e) => {
                eprintln!("kbd-probe: {f}: {e}");
                return 1;
            }
        },
        _ => {
            eprintln!("usage: neri-shell kbd-probe FILE.ppm | --live [OUTPUT]   (a P6 PPM: grim -s 0.05 -t ppm FILE)");
            return 2;
        }
    };
    let Some((w, px)) = ppm_pixels(&data) else {
        eprintln!("kbd-probe: not a binary PPM (P6, 8 bits)");
        return 1;
    };
    let hex = |c: [u8; 3]| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
    let t0 = std::time::Instant::now();
    let a = lab::analyse(px, w, None, None);
    let took = t0.elapsed();
    println!("{label}: {w}x{} pixels, analysed in {:.2} ms", px.len() / 3 / w.max(1), took.as_secs_f64() * 1000.0);
    println!("coloured part of the picture: {:.0} %", a.coverage * 100.0);
    println!("neutral tone: lightness {:.2} ({})", a.neutral.l, hex(lab::to_srgb(a.neutral)));
    for (i, s) in a.palette.iter().enumerate() {
        println!("colour {}: {}  hue {:.0}°  chroma {:.2}  lightness {:.2}  {:.0} % of the colour", i + 1, hex(lab::to_srgb(s.lab)), s.lab.hue(), s.lab.chroma(), s.lab.l, s.share * 100.0);
    }
    if a.palette.is_empty() {
        println!("no colour worth naming: the picture is grey (the keyboard follows its lightness)");
    }
    let t = lab::target(&a);
    println!("target: {}  (the dominant colour, mixed towards the neutral tone by how much of the picture is coloured)", hex(lab::to_srgb(t)));
    for (n, p) in [("accurate", Profile::Accurate), ("natural", Profile::Natural), ("vivid", Profile::Vivid), ("cinematic", Profile::Cinematic), ("subtle", Profile::Subtle)] {
        println!("  {n:<10} {}", hex(lab::to_srgb(lab::treat(t, p))));
    }
    0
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
        let c = |on| Ctx { on, mode: "screen", app_id: "kitty", accent: 0xa78bfa, output: "", paused: false, battery: false, focus: None, profile: "natural" };
        s.update(&c(true));
        s.update(&c(false));
    }

    fn flat(rgb: [u8; 3], n: usize) -> Vec<u8> {
        rgb.iter().copied().cycle().take(n * 3).collect()
    }

    #[test]
    fn ppm_output_of_grim_is_read() {
        let mut d = b"P6\n2 1\n255\n".to_vec();
        d.extend([1, 2, 3, 4, 5, 6]);
        assert_eq!(ppm_pixels(&d), Some((2, &[1u8, 2, 3, 4, 5, 6][..])));
        assert!(ppm_pixels(b"P6\n2 1\n255\n\x01").is_none(), "a short file is refused");
        assert!(ppm_pixels(b"P5\n1 1\n255\n\x01").is_none());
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

    /// how long the daemon takes to accept a colour (run by hand): prints the times
    #[test]
    #[ignore]
    fn kbd_hardware_timing() {
        let c = zbus::blocking::Connection::system().expect("system bus");
        let path = find_path(&c).expect("asusd aura object");
        let before = get(&c, &path).expect("read the effect");
        let mut t = vec![];
        for col in [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 0]] {
            let t0 = std::time::Instant::now();
            set(&c, &path, static_colour(col)).expect("set");
            t.push(t0.elapsed().as_millis());
        }
        set(&c, &path, decode(&before).expect("decodes")).expect("put back");
        eprintln!("SET TIMES ms: {t:?}");
    }
}
