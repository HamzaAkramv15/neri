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
    /// a fixed colour for the keyboard now (the program mode); None: back to what the person had
    Colour(Option<[u8; 3]>),
    /// where the screen mode wants the keyboard to be now (already filtered and treated by the sampler): the animator fades there; `true`: the picture
    /// is moving (a video, a scroll) and the fade is quick, so the keyboard keeps up
    Target(Lab, bool),
    /// the machine woke up (or the daemon restarted): the keyboard may have lost the colour although the engine believes it is still there, so
    /// the same bytes are sent again and the daemon is looked for again
    Reapply,
}

/// what the sampler thread is told: whether to look at the screen, which one, and how often (the shell fills it in; the thread keeps its own time,
/// so the pace does not depend on the shell's one-second tick)
#[derive(Clone, Default)]
struct Params {
    screen: bool,
    output: String,
    /// milliseconds between looks at the most
    interval_ms: u64,
    /// the focused window's place on the screen and how much the rest counts (1: once, 0: not at all)
    focus: Option<(Region, f32)>,
    /// how a colour is turned into what the keyboard shows (accurate, natural, vivid, cinematic, subtle)
    profile: Profile,
    /// the output's size in logical pixels, to turn the focused window's fractions into a region to capture (the "window" mode copies only that)
    out_size: (i32, i32),
    /// `kbdAdaptSaturation` and `kbdAdaptBrightness`: the person's taste on top of the profile (1.0, 1.0: none)
    tune: (f32, f32),
}

static PARAMS: std::sync::Mutex<Params> = std::sync::Mutex::new(Params { screen: false, output: String::new(), interval_ms: 500, focus: None, profile: Profile::Natural, out_size: (0, 0), tune: (1.0, 1.0) });

/// the keyboard's response correction (`kbdAdaptGamma`, f32 bits): colour bytes are raised to this power before they are sent, so a keyboard whose
/// LEDs are driven linearly (most are: half the byte is half the light, where a screen gives a fifth) shows a mid-tone as dark as the screen would.
/// 1.0 sends the colour as a screen would show it
static GAMMA: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3f80_0000);

/// bytes for the device: the screen-referred colour, corrected for the keyboard's response
pub fn device_bytes(rgb: [u8; 3], gamma: f32) -> [u8; 3] {
    if (gamma - 1.0).abs() < 0.01 {
        return rgb;
    }
    rgb.map(|b| ((b as f32 / 255.0).powf(gamma) * 255.0).round() as u8)
}

/// the next value of a list of steps after the one nearest to `cur` (a settings button that cycles; a value set by hand between steps moves on from
/// the nearest)
pub fn next_step(steps: &[f32], cur: f32) -> f32 {
    let i = steps.iter().enumerate().min_by(|a, b| (a.1 - cur).abs().total_cmp(&(b.1 - cur).abs())).map(|x| x.0).unwrap_or(0);
    steps[(i + 1) % steps.len()]
}

/// counts every time the shell wants the sampler to look at once (a new focus, a new screen, a new look): the sampler compares it with the one it
/// has seen, so a wait for a change is cut short within a quarter of a second
static POKES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// milliseconds between looks for the chosen update speed, on the charger or on battery, or None: do not look (the battery policy says so, or it
/// is low). `rate`: "eco", "balanced" or "fast"; `policy`: what to do on battery, "slower" (twice as seldom, the default), "same" or "off"
pub fn interval_ms(rate: &str, on_battery: bool, policy: &str, pct: Option<u32>) -> Option<u64> {
    let base = match rate {
        "eco" => 1000,
        "fast" => 200,
        _ => 400,
    };
    if !on_battery {
        return Some(base);
    }
    match policy {
        "off" => None,
        "same" => Some(base),
        // slower, and not at all when the battery is nearly empty
        _ => (!pct.is_some_and(|p| p < 20)).then_some(base * 2),
    }
}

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

/// the fallback when the compositor has no wlr-screencopy: one look with `grim` (a process a time, ~55 ms of CPU: the in-process capture of
/// kbdcap.rs is preferred)
fn grim_look(output: &str) -> Option<(usize, Vec<u8>)> {
    let mut cmd = std::process::Command::new("grim");
    cmd.args(["-s", "0.05", "-t", "ppm"]);
    if !output.is_empty() {
        cmd.args(["-o", output]);
    }
    let out = cmd.arg("-").stderr(std::process::Stdio::null()).output().ok().filter(|o| o.status.success())?;
    let (w, px) = ppm_pixels(&out.stdout)?;
    Some((w, px.to_vec()))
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

/// the keyboard's own thread: the only one that talks to asusd. It fades the keyboard to whatever the newest target is, 25 times a second while a
/// fade runs and not at all otherwise; a target that arrives mid-fade starts the next fade from where the colour is now (no queue, no jump)
fn animator(rx: std::sync::mpsc::Receiver<Job>) {
    let Ok(c) = zbus::blocking::Connection::system() else { return };
    let Some(found) = find_path(&c) else {
        eprintln!("neri: the keyboard colour could not be set: asusd (the ASUS keyboard service) was not found on the system bus");
        return;
    };
    // where the daemon's object is: looked for again after a resume (the daemon may have restarted with the system)
    let path = std::cell::RefCell::new(found);
    struct Fade {
        from: Lab,
        to: Lab,
        t0: std::time::Instant,
        ms: u64,
    }
    impl Fade {
        fn at(&self, now: std::time::Instant) -> (Lab, bool) {
            let t = (now.saturating_duration_since(self.t0).as_secs_f32() * 1000.0 / self.ms.max(1) as f32).min(1.0);
            (lab::anim_at(self.from, self.to, t), t >= 1.0)
        }
    }
    let mut shown: Option<Lab> = None;
    let mut fade: Option<Fade> = None;
    let mut last_rgb: Option<[u8; 3]> = None;
    let kept = std::cell::Cell::new(false);
    let write = |c: &zbus::blocking::Connection, l: Lab, last: &mut Option<[u8; 3]>| -> bool {
        let rgb = device_bytes(lab::to_srgb(l), f32::from_bits(GAMMA.load(std::sync::atomic::Ordering::Relaxed)));
        // the same bytes as before: nothing to send (the daemon writes its settings file at every change)
        if *last == Some(rgb) {
            return true;
        }
        if !kept.get() {
            // keep what the person had, once: the first time only (a file left from before a crash counts)
            kept.set(true);
            if !saved_path().exists() {
                if let Some(line) = get(c, &path.borrow()) {
                    let _ = crate::config::write_state(&saved_path(), &line, "the keyboard colour you had before");
                }
            }
        }
        match set(c, &path.borrow(), static_colour(rgb)) {
            Ok(()) => {
                *last = Some(rgb);
                true
            }
            Err(e) => {
                eprintln!("neri: the keyboard colour was not set: {e}");
                false
            }
        }
    };
    loop {
        let wait = if fade.is_some() { std::time::Duration::from_millis(40) } else { std::time::Duration::from_secs(3600) };
        let mut job = match rx.recv_timeout(wait) {
            Ok(j) => Some(j),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
            Err(_) => return,
        };
        // only the newest instruction counts (a restore is the newest too: it is never skipped for an older target)
        while let Ok(next) = rx.try_recv() {
            job = Some(next);
        }
        let now = std::time::Instant::now();
        // a target from the screen mode, or a fixed colour of the program mode: both are somewhere to fade to
        let (aim, quick) = match &job {
            Some(Job::Target(l, q)) => (Some(*l), *q),
            Some(Job::Colour(Some(rgb))) => (Some(lab::from_srgb(*rgb)), false),
            _ => (None, false),
        };
        match job {
            _ if aim.is_some() => {
                let to = aim.unwrap_or_default();
                // the colour as it is right now, mid-fade or not
                let live = fade.as_ref().map(|f| f.at(now).0).or(shown);
                match live {
                    // the picture is moving: no fade, one write per look (each write costs the keyboard daemon about 0.2 ms of CPU: a video must not
                    // turn into 25 writes a second)
                    Some(_) if quick => {
                        fade = None;
                        if write(&c, to, &mut last_rgb) {
                            shown = Some(to);
                        }
                    }
                    None => {
                        if write(&c, to, &mut last_rgb) {
                            shown = Some(to);
                        }
                        fade = None;
                    }
                    Some(from) => {
                        let d = lab::delta_e(from, to);
                        // a change nobody could see is not a fade, unless one is running: then it only aims at the new end
                        if d >= 0.02 || fade.is_some() {
                            fade = Some(Fade { from, to, t0: now, ms: lab::anim_duration_ms(d) });
                        }
                    }
                }
            }
            Some(Job::Colour(None)) => {
                shown = None;
                fade = None;
                last_rgb = None;
                if let Some(v) = std::fs::read_to_string(saved_path()).ok().and_then(|l| decode(l.trim())) {
                    match set(&c, &path.borrow(), v) {
                        Ok(()) => {
                            crate::config::rm_file(saved_path());
                            kept.set(false);
                        }
                        Err(e) => eprintln!("neri: the keyboard colour you had before could not be put back: {e}"),
                    }
                }
            }
            Some(Job::Reapply) => {
                // the daemon may have restarted with the system: look for its object again, then paint the colour once more
                if let Some(p) = find_path(&c) {
                    *path.borrow_mut() = p;
                }
                last_rgb = None;
                if fade.is_none() {
                    if let Some(l) = shown {
                        let _ = write(&c, l, &mut last_rgb);
                    }
                }
            }
            _ => {}
        }
        if let Some(f) = &fade {
            let (l, done) = f.at(now);
            if write(&c, l, &mut last_rgb) {
                shown = Some(l);
            } else {
                fade = None;
                continue;
            }
            if done {
                shown = Some(f.to);
                fade = None;
            }
        }
    }
}

/// the screen mode's thread: it looks at the screen, works out the colour and hands the animator a target. In-process and damage-driven when the
/// compositor allows (a screen that does not change costs nothing); `grim` otherwise
fn sampler(tx: Sender<Job>, wake: std::sync::mpsc::Receiver<()>) {
    use std::sync::atomic::Ordering;
    let mut cap: Option<crate::kbdcap::Capturer> = None;
    let mut cap_tried = false;
    let mut errors = 0u32;
    let mut smooth: Option<Lab> = None;
    let mut sent: Option<Lab> = None;
    let mut hue: Option<f32> = None;
    let mut last_look = std::time::Instant::now() - std::time::Duration::from_secs(3600);
    let mut seen = POKES.load(Ordering::Relaxed);
    // how many times longer than the update speed the next look waits: a frame that carried next to nothing (a clock ticking) doubles it, up to 4
    let mut stretch = 1u64;
    // a second look a moment after a forced one (a new focus, a new workspace): niri scrolls and fades for a few hundred ms, and the first look may
    // have caught the screen half way
    let mut settle: Option<std::time::Instant> = None;
    // while the colours are changing (a page scrolls, a video plays, a window was just switched) the screen is looked at every 200 ms for a few
    // seconds, so the keyboard keeps up; it then relaxes to the update speed. A screen that holds still is not looked at in a burst at all
    let mut burst_until: Option<std::time::Instant> = None;
    // the picture keeps changing (a video, a scroll): looks every ~100 ms at three thin strips, and quick fades. Entered after two moving looks in a
    // row, left after four still ones
    let mut motion = false;
    let (mut moving_in_a_row, mut still_in_a_row) = (0u32, 0u32);
    let mut prev_out: Option<Lab> = None;
    loop {
        let p = PARAMS.lock().map(|p| p.clone()).unwrap_or_default();
        if !p.screen {
            // nothing to look at: asleep until told
            smooth = None;
            sent = None;
            hue = None;
            if let Err(std::sync::mpsc::RecvTimeoutError::Disconnected) = wake.recv_timeout(std::time::Duration::from_secs(3600)) {
                return;
            }
            seen = POKES.load(Ordering::Relaxed);
            continue;
        }
        // not more often than the update speed says; a poke cuts the wait short
        let bursting = burst_until.is_some_and(|t| std::time::Instant::now() < t);
        let gap = if motion { (p.interval_ms / 4).max(100) } else if bursting { p.interval_ms.min(200) } else { p.interval_ms * stretch };
        let due = settle.unwrap_or(last_look + std::time::Duration::from_millis(gap));
        let now = std::time::Instant::now();
        let mut forced = POKES.load(Ordering::Relaxed) != seen;
        if !forced && now < due {
            match wake.recv_timeout(due - now) {
                Ok(()) => forced = true,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(_) => return,
            }
        }
        while wake.try_recv().is_ok() {
            forced = true;
        }
        // the settle look is due: a look at once, whatever the damage says
        let settling = settle.is_some_and(|t| std::time::Instant::now() >= t);
        if settling {
            forced = true;
            settle = None;
        }
        let p = PARAMS.lock().map(|p| p.clone()).unwrap_or_default();
        if !p.screen {
            continue;
        }
        seen = POKES.load(Ordering::Relaxed);
        // the look: in this process when the compositor has wlr-screencopy
        if cap.is_none() && !cap_tried {
            cap_tried = true;
            match crate::kbdcap::Capturer::new() {
                Ok(c) => cap = Some(c),
                Err(e) => eprintln!("neri: the keyboard looks at the screen with grim ({e})"),
            }
        }
        let mut region_used = false;
        let frame: Option<(usize, Vec<u8>, f32)> = if let Some(c) = cap.as_mut() {
            let stop = || POKES.load(Ordering::Relaxed) != seen;
            // "window only": the compositor copies just the focused window (a fraction of the pixels, a fraction of the work)
            let region = p.focus.filter(|(_, outside)| *outside == 0.0 && p.out_size.0 > 0).map(|(r, _)| {
                let (ow, oh) = (p.out_size.0 as f32, p.out_size.1 as f32);
                // inside the output, whatever the layout estimate said: a region outside it would fail the copy
                let (x, y) = (((r.x * ow) as i32).clamp(0, (ow as i32 - 16).max(0)), ((r.y * oh) as i32).clamp(0, (oh as i32 - 16).max(0)));
                (x, y, ((r.w * ow) as i32).clamp(16, ow as i32 - x), ((r.h * oh) as i32).clamp(16, oh as i32 - y))
            });
            region_used = region.is_some();
            // while the picture moves: three thin strips across the window (or the screen), each a fraction of the compositor's work of a whole look
            let strips = motion && !forced;
            let looked = if strips {
                let (rx, ry, rw, rh) = region.unwrap_or((0, 0, p.out_size.0.max(32), p.out_size.1.max(32)));
                let sh = 28.min(rh / 3).max(8);
                let mut rgb = vec![];
                let mut ok = true;
                for f in [0.2f32, 0.5, 0.8] {
                    let y = ((ry as f32 + rh as f32 * f) as i32 - sh / 2).clamp(ry, (ry + rh - sh).max(ry));
                    match c.grab(&crate::kbdcap::Look { output: &p.output, cols: 96, damage: false, wait_ms: 400, region: Some((rx, y, rw, sh)) }, &stop) {
                        Ok(crate::kbdcap::Got::Frame(fr)) => rgb.extend(fr.rgb),
                        _ => {
                            ok = false;
                            break;
                        }
                    }
                }
                region_used = true;
                if ok { Ok(crate::kbdcap::Got::Frame(crate::kbdcap::Frame { cols: 96, rgb, damage: 1.0 })) } else { Ok(crate::kbdcap::Got::Quiet) }
            } else {
                c.grab(&crate::kbdcap::Look { output: &p.output, cols: 96, damage: !forced, wait_ms: 1500, region }, &stop)
            };
            match looked {
                Ok(crate::kbdcap::Got::Frame(f)) => {
                    errors = 0;
                    Some((f.cols, f.rgb, f.damage))
                }
                // the screen stayed as it was for the whole wait, or the shell asked to look now: go round (the wait costs nothing)
                Ok(crate::kbdcap::Got::Quiet) | Ok(crate::kbdcap::Got::Stopped) => continue,
                Err(e) => {
                    errors += 1;
                    eprintln!("neri: the keyboard could not look at the screen: {e}");
                    if errors >= 3 {
                        cap = None;
                    }
                    std::thread::sleep(std::time::Duration::from_secs(2));
                    continue;
                }
            }
        } else {
            grim_look(&p.output).map(|(w, px)| (w, px, 1.0))
        };
        last_look = std::time::Instant::now();
        if forced && !settling {
            settle = Some(last_look + std::time::Duration::from_millis(350));
        }
        let Some((cols, rgb, damage)) = frame else {
            std::thread::sleep(std::time::Duration::from_secs(2));
            continue;
        };
        // a change of a few pixels (the clock, a blinking cursor) is not worth working out, and the next look can wait longer; a real change, or a
        // poke from the shell (a new focus), brings the pace back
        if damage < 0.003 && !forced {
            stretch = (stretch * 2).min(4);
            continue;
        }
        stretch = 1;
        // a region look is the window itself: everything in it counts; otherwise the focused window's place leads within the whole screen
        let focus = if region_used { None } else { p.focus };
        // a look that was asked for (a new focus, a new workspace) starts from nothing: no hue is held from the old scene, nothing is averaged with it
        if forced {
            smooth = None;
            hue = None;
        }
        let a = lab::analyse(&rgb, cols, focus, hue);
        hue = a.hue;
        let tgt = lab::target(&a);
        // filter: a small change is taken in part (noise, a blinking cursor), a big one at once (a scene change)
        let next = match smooth {
            Some(s) => lab::mix(s, tgt, lab::follow_gain(s, tgt)),
            None => tgt,
        };
        smooth = Some(next);
        let out = lab::tune(lab::treat(next, p.profile), p.tune.0, p.tune.1);
        // is the picture moving (a video, a scroll)? two moving looks in a row turn the quick mode on, four still ones turn it off. A look that was asked
        // for (a new focus) says nothing about motion
        let d = prev_out.map(|q| lab::delta_e(q, out)).unwrap_or(0.0);
        prev_out = Some(out);
        if !forced {
            if motion {
                if d < 0.01 {
                    still_in_a_row += 1;
                    if still_in_a_row >= 4 {
                        motion = false;
                        moving_in_a_row = 0;
                    }
                } else {
                    still_in_a_row = 0;
                }
            } else if damage > 0.2 && d > 0.025 {
                moving_in_a_row += 1;
                if moving_in_a_row >= 2 {
                    motion = true;
                    still_in_a_row = 0;
                }
            } else {
                moving_in_a_row = 0;
            }
        }
        // the colours are moving: look often for a while
        if sent.is_some_and(|s| lab::delta_e(s, out) >= 0.03) {
            burst_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(3));
        }
        // a difference nobody can see is not sent
        if sent.is_none_or(|s| lab::delta_e(s, out) >= 0.02) {
            sent = Some(out);
            let _ = tx.send(Job::Target(out, motion));
        }
    }
}

fn sender() -> &'static Sender<Job> {
    static S: OnceLock<Sender<Job>> = OnceLock::new();
    S.get_or_init(|| {
        let (tx, rx) = channel();
        let tx2 = tx.clone();
        std::thread::spawn(move || animator(rx));
        let (wtx, wrx) = channel();
        let _ = WAKE.set(std::sync::Mutex::new(wtx));
        std::thread::spawn(move || sampler(tx2, wrx));
        tx
    })
}

static WAKE: OnceLock<std::sync::Mutex<Sender<()>>> = OnceLock::new();

/// the system woke up: paint the colour again (the firmware may have reset the LEDs), and let the sampler look at once
pub fn reapply() {
    let _ = sender().send(Job::Reapply);
    poke();
}

/// ask the sampler to look now
fn poke() {
    POKES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let _ = sender();
    if let Some(w) = WAKE.get().and_then(|w| w.lock().ok()) {
        let _ = w.send(());
    }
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

/// can the screen be looked at: a Wayland session (in-process capture) or `grim`? Asked once
pub fn screen_ok() -> bool {
    static P: OnceLock<bool> = OnceLock::new();
    *P.get_or_init(|| std::env::var_os("WAYLAND_DISPLAY").is_some() || neri_px::paths::find_exe("grim").is_some())
}

/// what `State::update` needs to know
pub struct Ctx<'a> {
    /// the setting `kbdAdaptive`
    pub on: bool,
    /// `kbdAdaptMode`: "screen" (what is on the screen), "window" (only the focused window) or "program" (the kind of program in front of you)
    pub mode: &'a str,
    /// the focused program's app id
    pub app_id: &'a str,
    /// the desktop's accent (RGB), for programs that are none of the known kinds
    pub accent: u32,
    /// the focused output, for the screen mode
    pub output: &'a str,
    /// the lock screen is up or the keyboard light is off for idleness: nobody sees it, so nothing is sampled
    pub paused: bool,
    /// on battery
    pub battery: bool,
    /// the battery's charge, percent, if known
    pub battery_pct: Option<u32>,
    /// the focused window's place on the screen (fractions), if it is on the screen now
    pub focus: Option<Region>,
    /// `kbdAdaptProfile`: accurate, natural, vivid, cinematic or subtle
    pub profile: &'a str,
    /// the focused output's size in logical pixels
    pub out_size: (i32, i32),
    /// `kbdAdaptGamma`: the keyboard's response correction (1.0: none)
    pub gamma: f32,
    /// `kbdAdaptSaturation` and `kbdAdaptBrightness` (1.0, 1.0: the look as it is)
    pub tune: (f32, f32),
    /// `kbdAdaptRate`: eco, balanced or fast
    pub rate: &'a str,
    /// `kbdAdaptBattery`: what the screen mode does on battery: slower, same or off
    pub battery_policy: &'a str,
}

/// what the shell remembers between calls: the colour last sent, so the same one is not sent again
#[derive(Default)]
pub struct State {
    last: Option<Option<[u8; 3]>>,
    /// the focused program last time: a different one is a new thing to look at even when nothing else about the request changed
    app: String,
}

impl State {
    /// the system woke up: the colour last sent is not known to be on the keyboard any more, so the next update sends it again
    pub fn forget(&mut self) {
        self.last = None;
    }

    /// call on every focus change and from the tick: the setting may have changed. In screen mode this only tells the sampler thread what to
    /// look at; the looking is its own
    pub fn update(&mut self, c: &Ctx) {
        if !present() {
            return;
        }
        GAMMA.store(c.gamma.clamp(1.0, 3.0).to_bits(), std::sync::atomic::Ordering::Relaxed);
        let interval = interval_ms(c.rate, c.battery, c.battery_policy, c.battery_pct);
        let screen = c.on && c.mode != "program" && screen_ok() && !c.paused && interval.is_some();
        // "window": only the focused window counts; "screen": all of it, the focused window leading
        // only the explicit "window only" mode looks at a region (an estimate from the column layout); the screen mode analyses the whole composited
        // screen, every window counting for its area
        let focus = if c.mode == "window" { c.focus.map(|r| (r, 0.0)) } else { None };
        let profile = Profile::from_name(c.profile);
        let next = Params { screen, output: c.output.to_string(), interval_ms: interval.unwrap_or(500), focus, profile, out_size: c.out_size, tune: c.tune };
        let changed = PARAMS.lock().map(|mut p| {
            let differs = p.screen != next.screen || p.output != next.output || p.interval_ms != next.interval_ms || p.focus != next.focus || p.profile != next.profile || p.out_size != next.out_size || p.tune != next.tune;
            if differs {
                *p = next;
            }
            differs
        });
        // a new window, screen or look shows at once: the sampler is woken; so is a change of the focused program on its own (two windows of the same
        // size lie where each other did, and the request would look unchanged)
        let new_app = self.app != c.app_id;
        self.app = c.app_id.to_string();
        if (changed.unwrap_or(false) || new_app) && screen {
            poke();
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

/// `neri-shell kbd-probe --ramp`: two ramps of white on the keyboard to find how its LEDs respond (run it with the adaptive option off). Each ramp
/// has seven steps meant to look EVENLY spaced in brightness. Ramp A sends the bytes a screen would use for those steps; ramp B sends the light itself
/// (linear: what a linearly driven LED needs). The one that looks even tells the right `kbdAdaptGamma`: B even -> 2.2, A even -> 1.0
fn ramp(which: Option<&str>) -> i32 {
    let Ok(c) = zbus::blocking::Connection::system() else {
        eprintln!("kbd-probe: no system bus");
        return 1;
    };
    let Some(path) = find_path(&c) else {
        eprintln!("kbd-probe: asusd was not found: no keyboard to calibrate");
        return 1;
    };
    let before = get(&c, &path);
    // steps of equal lightness L* = 15 .. 100: their relative luminance Y
    let ys: Vec<f32> = [15.0f32, 30.0, 45.0, 60.0, 75.0, 90.0, 100.0].iter().map(|l| ((l + 16.0) / 116.0).powi(3)).collect();
    let step = |label: &str, rgb: u8| {
        let _ = set(&c, &path, static_colour([rgb, rgb, rgb]));
        println!("  {label}  (byte {rgb})");
        std::thread::sleep(std::time::Duration::from_millis(1400));
    };
    let (do_a, do_b) = (which != Some("B"), which != Some("A"));
    if do_a {
        println!("Ramp A: 7 steps, bytes as a screen would use them");
        for (i, y) in ys.iter().enumerate() {
            step(&format!("A{}", i + 1), lab::to_srgb(Lab { l: y.cbrt(), a: 0.0, b: 0.0 })[0]);
        }
    }
    if do_a && do_b {
        let _ = set(&c, &path, static_colour([0, 0, 0]));
        std::thread::sleep(std::time::Duration::from_millis(2200));
    }
    if do_b {
        println!("Ramp B: the same 7 steps, as linear light");
        for (i, y) in ys.iter().enumerate() {
            step(&format!("B{}", i + 1), (y * 255.0).round() as u8);
        }
    }
    // put back what was there
    if let Some(v) = before.and_then(|l| decode(&l)) {
        let _ = set(&c, &path, v);
    }
    println!("Which ramp looked like seven EVEN steps of brightness, A or B? (A: gamma 1.0, B: gamma 2.2; in between: 1.6)");
    0
}

/// `neri-shell kbd-probe [FILE.ppm | --live [OUTPUT]]`: what the colour engine makes of one picture, as text: the palette with shares, the target,
/// and what each profile would show. With a file it never touches the screen; `--live` takes ONE sample of the screen (the person asked for it by
/// typing it), prints the numbers and keeps no image. Nothing is written to the keyboard
pub fn probe(args: &[&str]) -> i32 {
    if args.first().copied() == Some("--ramp") {
        // "--ramp A" or "--ramp B": one ramp at a time (so the person can be told when each starts); no letter: both
        return ramp(args.get(1).copied());
    }
    let (data, label) = match args.first().copied() {
        Some("--live") => {
            let output = args.get(1).copied().unwrap_or("");
            // one look in-process (the same code the keyboard uses), made into a PPM here so the rest of the probe is one path
            let look = crate::kbdcap::Capturer::new().ok().and_then(|mut c| match c.grab(&crate::kbdcap::Look { output, cols: 96, damage: false, wait_ms: 1500, region: None }, &|| false) {
                Ok(crate::kbdcap::Got::Frame(f)) => Some((f.cols, f.rgb)),
                _ => None,
            });
            match look.or_else(|| grim_look(output)) {
                Some((w, px)) => {
                    let mut d = format!("P6\n{w} {}\n255\n", px.len() / 3 / w.max(1)).into_bytes();
                    d.extend(px);
                    (d, "one look at the screen".to_string())
                }
                None => {
                    eprintln!("kbd-probe: the screen could not be captured (is this a Wayland session? is grim installed?)");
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
    fn the_update_speed_and_the_battery_policy_decide_how_often_it_looks() {
        // on the charger: the speed alone
        assert_eq!(interval_ms("eco", false, "slower", None), Some(1000));
        assert_eq!(interval_ms("balanced", false, "slower", None), Some(400));
        assert_eq!(interval_ms("fast", false, "slower", None), Some(200));
        assert_eq!(interval_ms("nonsense", false, "slower", None), Some(400));
        // on battery: slower (twice as seldom), the same, or not at all
        assert_eq!(interval_ms("balanced", true, "slower", Some(80)), Some(800));
        assert_eq!(interval_ms("balanced", true, "same", Some(80)), Some(400));
        assert_eq!(interval_ms("balanced", true, "off", Some(80)), None);
        // nearly empty: slower stops looking altogether, "same" is the person's word
        assert_eq!(interval_ms("balanced", true, "slower", Some(15)), None);
        assert_eq!(interval_ms("balanced", true, "same", Some(15)), Some(400));
    }

    #[test]
    fn the_response_correction_darkens_mid_tones_and_keeps_the_ends() {
        let mid = [128u8, 128, 128];
        assert_eq!(device_bytes(mid, 1.0), mid, "1.0 sends the colour as it is");
        let g = device_bytes(mid, 2.2);
        assert!(g[0] < 70 && g[0] > 40, "a mid grey becomes about a fifth of the light: {g:?}");
        assert_eq!(device_bytes([0, 0, 0], 2.2), [0, 0, 0]);
        assert_eq!(device_bytes([255, 255, 255], 2.2), [255, 255, 255]);
        // monotonic: a brighter colour is never sent darker
        let mut last = 0;
        for v in 0..=255u8 {
            let b = device_bytes([v, v, v], 1.8)[0];
            assert!(b >= last);
            last = b;
        }
    }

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
        let c = |on| Ctx { on, mode: "screen", app_id: "kitty", accent: 0xa78bfa, output: "", paused: false, battery: false, focus: None, profile: "natural", out_size: (1920, 1080), gamma: 2.2, tune: (1.0, 1.0), battery_pct: None, rate: "balanced", battery_policy: "slower" };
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

    /// the sampler against a compositor playing a clip (run by hand inside a nested niri, see the study notes): prints when each target arrives
    #[test]
    #[ignore]
    fn sampler_trace() {
        use std::sync::atomic::Ordering;
        let (tx, rx) = channel::<Job>();
        let (wtx, wrx) = channel::<()>();
        let _ = WAKE.set(std::sync::Mutex::new(wtx));
        if let Ok(mut p) = PARAMS.lock() {
            *p = Params { screen: true, output: String::new(), interval_ms: 400, focus: None, profile: Profile::Natural, out_size: (944, 1022), tune: (1.0, 1.0) };
        }
        POKES.fetch_add(1, Ordering::Relaxed);
        std::thread::spawn(move || sampler(tx, wrx));
        let t0 = std::time::Instant::now();
        let secs: u64 = std::env::var("NERI_TRACE_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(20);
        let mut n = 0;
        while t0.elapsed() < std::time::Duration::from_secs(secs) {
            if let Ok(Job::Target(l, q)) = rx.recv_timeout(std::time::Duration::from_millis(200)) {
                n += 1;
                let c = lab::to_srgb(l);
                println!("TRACE {:6.2}s  #{:02x}{:02x}{:02x}  hue {:5.0}  {}", t0.elapsed().as_secs_f32(), c[0], c[1], c[2], l.hue(), if q { "quick (motion)" } else { "" });
            }
        }
        println!("TRACE {n} targets in {secs} s");
    }

    /// asusd's cost of a stream of colour writes (run by hand: the caller measures asusd's CPU around it): NERI_RATE writes a second for NERI_SECS
    #[test]
    #[ignore]
    fn kbd_hardware_write_rate() {
        let c = zbus::blocking::Connection::system().expect("system bus");
        let path = find_path(&c).expect("asusd aura object");
        let before = get(&c, &path).expect("read the effect");
        let rate: u64 = std::env::var("NERI_RATE").ok().and_then(|v| v.parse().ok()).unwrap_or(20);
        let secs: u64 = std::env::var("NERI_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(10);
        let n = rate * secs;
        for i in 0..n {
            let h = (i as f32 * 7.0) % 360.0;
            set(&c, &path, static_colour(lab::to_srgb(Lab::lch(0.7, 0.15, h)))).expect("set");
            std::thread::sleep(std::time::Duration::from_millis(1000 / rate));
        }
        set(&c, &path, decode(&before).expect("decodes")).expect("put back");
    }
}
