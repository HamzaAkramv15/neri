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
    /// look at this screen (an output name) and take its colour
    Screen(String),
}

/// a sample is under way (the worker clears it): the shell does not queue another
static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn hsv(c: [u8; 3]) -> (f32, f32, f32) {
    let (r, g, b) = (c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let d = mx - mn;
    let h = if d == 0.0 {
        0.0
    } else if mx == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if mx == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0, if mx == 0.0 { 0.0 } else { d / mx }, mx)
}

fn from_hsv(h: f32, s: f32, v: f32) -> [u8; 3] {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h.rem_euclid(360.0) / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [((r + m) * 255.0).round() as u8, ((g + m) * 255.0).round() as u8, ((b + m) * 255.0).round() as u8]
}

/// the colour that stands for a picture (`rgb`: tightly packed red, green, blue bytes): the dominant HUE, weighted by how colourful and bright
/// the pixels are, made vivid enough for LEDs; a grey or black picture gives grey or black (never below a faint glow, so the keys can be found)
pub fn dominant(rgb: &[u8]) -> [u8; 3] {
    const BUCKETS: usize = 12;
    let n = rgb.len() / 3;
    if n == 0 {
        return [24, 24, 24];
    }
    let mut weight = [0f32; BUCKETS];
    let (mut sum_v, mut colourful) = (0f32, 0f32);
    let mut px = Vec::with_capacity(n);
    for p in rgb.as_chunks::<3>().0 {
        let (h, s, v) = hsv([p[0], p[1], p[2]]);
        sum_v += v;
        // a pixel counts for its hue by how colourful and bright it is; greys and darks barely vote
        let w = if s < 0.2 || v < 0.12 { 0.0 } else { s * v };
        colourful += w;
        weight[((h / (360.0 / BUCKETS as f32)) as usize).min(BUCKETS - 1)] += w;
        px.push((h, s, v, w));
    }
    let mean_v = sum_v / n as f32;
    const FLOOR: f32 = 0.1;
    if colourful / (n as f32) < 0.02 {
        // grey, black or white: the brightness is the colour
        let g = (mean_v.max(FLOOR) * 255.0).round() as u8;
        return [g, g, g];
    }
    // the strongest hue, counting its two neighbours so a hue on a bucket edge is not split
    let best = (0..BUCKETS).max_by(|a, b| {
        let t = |i: usize| weight[i] + 0.5 * (weight[(i + 1) % BUCKETS] + weight[(i + BUCKETS - 1) % BUCKETS]);
        t(*a).total_cmp(&t(*b))
    });
    let best = best.unwrap_or(0);
    let near = |h: f32| {
        let d = (h - (best as f32 + 0.5) * (360.0 / BUCKETS as f32)).abs();
        d.min(360.0 - d) <= 360.0 / BUCKETS as f32 * 1.5
    };
    // the circular mean hue of the pixels in that hue band, and their mean saturation
    let (mut x, mut y, mut ws, mut wsum) = (0f32, 0f32, 0f32, 0f32);
    for (h, s, _, w) in px.iter().filter(|p| p.3 > 0.0 && near(p.0)) {
        x += w * h.to_radians().cos();
        y += w * h.to_radians().sin();
        ws += w * s;
        wsum += w;
    }
    if wsum == 0.0 {
        return [24, 24, 24];
    }
    let hue = y.atan2(x).to_degrees().rem_euclid(360.0);
    // LEDs wash out: more saturation than the picture has; and the screen's overall brightness sets the glow (a dim picture, a dim keyboard)
    let sat = (ws / wsum * 1.25 + 0.1).min(1.0);
    let val = (0.3 + 0.7 * (mean_v * 2.0).min(1.0)).clamp(0.3, 1.0);
    from_hsv(hue, sat, val)
}

/// the pixels of a binary PPM (`P6`), as `rgb` for `dominant`
fn ppm_pixels(data: &[u8]) -> Option<&[u8]> {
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
    data.get(pos..pos + w * h * 3)
}

/// look at the screen once: a small copy of the output (3 % of its size: ~60 ms), reduced to one colour
fn sample_screen(output: &str) -> Option<[u8; 3]> {
    let mut cmd = std::process::Command::new("grim");
    cmd.args(["-s", "0.03", "-t", "ppm"]);
    if !output.is_empty() {
        cmd.args(["-o", output]);
    }
    let out = cmd.arg("-").stderr(std::process::Stdio::null()).output().ok().filter(|o| o.status.success())?;
    Some(dominant(ppm_pixels(&out.stdout)?))
}

fn near_enough(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).map(|(x, y)| (*x as i32 - y as i32).abs()).sum::<i32>() < 30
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
    // the colour the keyboard shows now (None: not ours yet): changes glide there in a few steps instead of jumping
    let mut cur: Option<[u8; 3]> = None;
    let keep_original = |c: &zbus::blocking::Connection, path: &str| {
        // keep what the person had, once: the first time only (a file left from before a crash counts)
        if !saved_path().exists() {
            if let Some(line) = get(c, path) {
                let _ = crate::config::write_state(&saved_path(), &line, "the keyboard colour you had before");
            }
        }
    };
    let glide = |c: &zbus::blocking::Connection, path: &str, cur: &mut Option<[u8; 3]>, to: [u8; 3]| {
        let from = cur.unwrap_or(to);
        let steps = if cur.is_some() && !near_enough(from, to) { 3 } else { 1 };
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let mix = |k: usize| (from[k] as f32 + (to[k] as f32 - from[k] as f32) * t).round() as u8;
            if let Err(e) = set(c, path, static_colour([mix(0), mix(1), mix(2)])) {
                eprintln!("neri: the keyboard colour was not set: {e}");
                return;
            }
            if i < steps {
                std::thread::sleep(std::time::Duration::from_millis(110));
            }
        }
        *cur = Some(to);
    };
    for job in rx {
        match job {
            Job::Colour(Some(col)) => {
                keep_original(&c, &path);
                glide(&c, &path, &mut cur, col);
            }
            Job::Screen(output) => {
                if let Some(col) = sample_screen(&output) {
                    // the same colour again, or a hair's difference: nothing is sent (the daemon writes its settings at every change)
                    if !cur.is_some_and(|c0| near_enough(c0, col)) {
                        keep_original(&c, &path);
                        glide(&c, &path, &mut cur, col);
                    }
                }
                BUSY.store(false, std::sync::atomic::Ordering::Relaxed);
            }
            Job::Colour(None) => {
                cur = None;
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
}

/// what the shell remembers between calls: the colour last sent, so the same one is not sent again, and when the screen was last looked at
#[derive(Default)]
pub struct State {
    last: Option<Option<[u8; 3]>>,
    looked: Option<std::time::Instant>,
}

impl State {
    /// call on every focus change and from the tick: the setting may have changed, and the screen is looked at again after a second or two
    pub fn update(&mut self, c: &Ctx) {
        if !present() {
            return;
        }
        if c.on && c.mode != "program" && screen_ok() {
            if c.paused || BUSY.load(std::sync::atomic::Ordering::Relaxed) {
                return;
            }
            let every = std::time::Duration::from_millis(if c.battery { 3000 } else { 1500 });
            if self.looked.is_some_and(|t| t.elapsed() < every) {
                return;
            }
            self.looked = Some(std::time::Instant::now());
            self.last = Some(Some([0, 0, 0]));
            BUSY.store(true, std::sync::atomic::Ordering::Relaxed);
            let _ = sender().send(Job::Screen(c.output.to_string()));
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
        let c = |on| Ctx { on, mode: "screen", app_id: "kitty", accent: 0xa78bfa, output: "", paused: false, battery: false };
        s.update(&c(true));
        s.update(&c(false));
    }

    fn flat(rgb: [u8; 3], n: usize) -> Vec<u8> {
        rgb.iter().copied().cycle().take(n * 3).collect()
    }

    #[test]
    fn a_green_screen_makes_green_a_red_one_red_a_black_one_dark() {
        let g = dominant(&flat([20, 200, 40], 400));
        assert!(g[1] > 150 && g[0] < 90 && g[2] < 90, "green: {g:?}");
        let r = dominant(&flat([210, 30, 30], 400));
        assert!(r[0] > 150 && r[1] < 90 && r[2] < 90, "red: {r:?}");
        let k = dominant(&flat([0, 0, 0], 400));
        assert!(k.iter().all(|c| *c <= 30), "black stays dark: {k:?}");
        let w = dominant(&flat([250, 250, 250], 400));
        assert!(w.iter().all(|c| *c > 200), "white stays bright: {w:?}");
    }

    #[test]
    fn red_and_green_do_not_average_to_brown() {
        let mut px = flat([200, 20, 20], 300);
        px.extend(flat([20, 200, 20], 100));
        let c = dominant(&px);
        // the bigger area wins, and the result is a clear colour, not a muddy mix
        assert!(c[0] > 150 && c[1] < 100, "red should win: {c:?}");
        let low = *c.iter().min().unwrap_or(&0) as f32;
        let high = *c.iter().max().unwrap_or(&1) as f32;
        assert!(low < 0.5 * high, "muddy: {c:?}");
    }

    #[test]
    fn a_dim_picture_gives_a_dimmer_keyboard_than_a_bright_one() {
        let dim = dominant(&flat([10, 60, 10], 400));
        let bright = dominant(&flat([40, 255, 40], 400));
        assert!(dim[1] < bright[1], "{dim:?} vs {bright:?}");
        assert!(dim[1] >= 60, "the glow keeps a floor so the keys can be found: {dim:?}");
    }

    #[test]
    fn a_small_logo_on_black_does_not_light_the_keyboard_like_a_red_wall() {
        let mut px = flat([0, 0, 0], 970);
        px.extend(flat([255, 0, 0], 30));
        let c = dominant(&px);
        assert!(c.iter().all(|x| *x < 120), "mostly black stays dim: {c:?}");
    }

    #[test]
    fn ppm_output_of_grim_is_read() {
        let mut d = b"P6\n2 1\n255\n".to_vec();
        d.extend([1, 2, 3, 4, 5, 6]);
        assert_eq!(ppm_pixels(&d), Some(&[1u8, 2, 3, 4, 5, 6][..]));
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
}
