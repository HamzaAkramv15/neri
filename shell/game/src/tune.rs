// Per-game settings (GX4): what a person can change for one game, the presets that set several at once, and how the settings become a command line
// and variables (gamescope for the window, scale, upscaling and frame cap; MangoHud for the overlay; GameMode; the sync and shader-cache variables).
// Pure: the tools that exist and the screen size are parameters, so it is tested without any of them.

use crate::registry::Game;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Balanced,
    Performance,
    Quality,
    Compatibility,
}

impl Preset {
    pub const ALL: [Preset; 4] = [Preset::Balanced, Preset::Performance, Preset::Quality, Preset::Compatibility];
    pub fn parse(s: &str) -> Option<Preset> {
        Some(match s.trim().to_lowercase().as_str() {
            "balanced" => Preset::Balanced,
            "performance" => Preset::Performance,
            "quality" => Preset::Quality,
            "compatibility" => Preset::Compatibility,
            _ => return None,
        })
    }
    pub fn name(self) -> &'static str {
        match self {
            Preset::Balanced => "balanced",
            Preset::Performance => "performance",
            Preset::Quality => "quality",
            Preset::Compatibility => "compatibility",
        }
    }
}

/// set the fields a preset owns; the card, the runner, the person's own variables, the saves and everything else are left as they are
pub fn apply_preset(g: &mut Game, p: Preset) {
    let (window, scale, upscale, fps, sync, cache, overlay, gm) = match p {
        // the default: nothing special, GameMode on, a shader cache of its own so that one game cannot evict another's
        Preset::Balanced => ("", 0, "", 0, "", "game", "", true),
        // more frames: drawn at 85 % and sharpened, NT sync, fullscreen so the compositor steps aside
        Preset::Performance => ("fullscreen", 85, "fsr", 0, "ntsync", "game", "", true),
        // the picture as the game makes it, nothing in the way
        Preset::Quality => ("", 0, "", 0, "", "game", "", true),
        // for a game that will not start or behaves oddly: a window, no tricks, the old sync, no overlay, no GameMode
        Preset::Compatibility => ("windowed", 0, "", 0, "none", "", "", false),
    };
    g.window = window.into();
    g.scale = scale;
    g.upscale = upscale.into();
    g.fps = fps;
    g.sync = sync.into();
    g.shader_cache = cache.into();
    g.overlay = overlay.into();
    g.gamemode = gm;
    g.preset = p.name().into();
}

/// every key `set_field` takes, with its allowed values
pub const KEYS: &[(&str, &str)] = &[
    ("gpu", "auto | integrated | discrete"),
    ("window", "default | fullscreen | borderless | windowed"),
    ("scale", "0 (off) or 25..100 (percent of the screen)"),
    ("upscale", "off | fsr | nis | integer"),
    ("fps", "0 (no cap) or 10..500"),
    ("sync", "auto | ntsync | fsync | esync | none"),
    ("shader_cache", "system | game"),
    ("overlay", "off | fps | full"),
    ("gamemode", "on | off"),
    ("backup_saves", "on | off"),
    ("dnd", "default | on | off (notifications while it runs)"),
    ("kbd", "default | accurate | natural | vivid | cinematic | subtle (keyboard light style while it runs)"),
    ("options", "launch options: NAME=value words, then arguments; empty clears (not for Steam games: Steam has its own)"),
    ("runner", "a runner folder name, or empty for the newest"),
];

/// change one setting from words (a person's, or a settings page's); Err names what is allowed
pub fn set_field(g: &mut Game, key: &str, value: &str) -> Result<(), String> {
    let v = value.trim();
    let one_of = |allowed: &[&str]| -> Result<String, String> {
        let l = v.to_lowercase();
        allowed.contains(&l.as_str()).then_some(l.clone()).ok_or_else(|| format!("{key}: one of {}", allowed.join(", ")))
    };
    let onoff = || -> Result<bool, String> {
        match v.to_lowercase().as_str() {
            "on" | "true" | "yes" | "1" => Ok(true),
            "off" | "false" | "no" | "0" => Ok(false),
            _ => Err(format!("{key}: on or off")),
        }
    };
    match key {
        "gpu" => g.gpu = one_of(&["auto", "integrated", "discrete"]).map(|x| if x == "auto" { String::new() } else { x })?,
        "window" => g.window = one_of(&["default", "fullscreen", "borderless", "windowed"]).map(|x| if x == "default" { String::new() } else { x })?,
        "scale" => {
            let n: u32 = v.parse().map_err(|_| "scale: a number".to_string())?;
            if n != 0 && !(25..=100).contains(&n) {
                return Err("scale: 0 or 25..100".into());
            }
            g.scale = n;
        }
        "upscale" => g.upscale = one_of(&["off", "fsr", "nis", "integer"]).map(|x| if x == "off" { String::new() } else { x })?,
        "fps" => {
            let n: u32 = v.parse().map_err(|_| "fps: a number".to_string())?;
            if n != 0 && !(10..=500).contains(&n) {
                return Err("fps: 0 or 10..500".into());
            }
            g.fps = n;
        }
        "sync" => g.sync = one_of(&["auto", "ntsync", "fsync", "esync", "none"]).map(|x| if x == "auto" { String::new() } else { x })?,
        "shader_cache" => g.shader_cache = one_of(&["system", "game"]).map(|x| if x == "system" { String::new() } else { x })?,
        "overlay" => g.overlay = one_of(&["off", "fps", "full"]).map(|x| if x == "off" { String::new() } else { x })?,
        "gamemode" => g.gamemode = onoff()?,
        "backup_saves" => g.backup_saves = onoff()?,
        "dnd" => g.dnd = one_of(&["default", "on", "off"]).map(|x| if x == "default" { String::new() } else { x })?,
        "kbd" => g.kbd = one_of(&["default", "accurate", "natural", "vivid", "cinematic", "subtle"]).map(|x| if x == "default" { String::new() } else { x })?,
        "options" => {
            if g.kind == crate::registry::Kind::Steam {
                return Err("options: Steam keeps the launch options of its own games (Library, the game's Properties)".into());
            }
            let w = if matches!(v.to_lowercase().as_str(), "none" | "off") { "" } else { v };
            parse_options(w)?;
            g.options = w.to_string();
        }
        "runner" => {
            if v.contains('/') || v.contains("..") {
                return Err("runner: a folder name, not a path".into());
            }
            g.runner = v.to_string();
        }
        _ => return Err(format!("no setting {key}; the settings: {}", KEYS.iter().map(|k| k.0).collect::<Vec<_>>().join(", "))),
    }
    // a hand-made change is no longer the preset
    g.preset.clear();
    Ok(())
}

/// the settings a page can cycle through: (key, the values to go through)
pub const CYCLES: &[(&str, &[&str])] = &[
    ("gpu", &["auto", "integrated", "discrete"]),
    ("window", &["default", "fullscreen", "borderless", "windowed"]),
    ("scale", &["0", "50", "75", "85", "100"]),
    ("upscale", &["off", "fsr", "nis", "integer"]),
    ("fps", &["0", "30", "60", "90", "120", "144", "165", "240"]),
    ("sync", &["auto", "ntsync", "fsync", "esync", "none"]),
    ("shader_cache", &["system", "game"]),
    ("overlay", &["off", "fps", "full"]),
    ("gamemode", &["off", "on"]),
    ("backup_saves", &["off", "on"]),
    ("dnd", &["default", "on", "off"]),
    ("kbd", &["default", "accurate", "natural", "vivid", "cinematic", "subtle"]),
];

/// launch options as words: leading NAME=value words are variables, the rest arguments. Plain words, "double" or 'single' quotes and a backslash
/// are understood; nothing else (no `$`, backticks, `;`, `|`, `&`, `>`: there is no shell, and an option that needs one is refused, not guessed).
/// Err: a sentence for the person.
pub type Options = (Vec<(String, String)>, Vec<String>);

pub fn parse_options(text: &str) -> Result<Options, String> {
    if text.len() > 1024 {
        return Err("options: at most 1024 characters".into());
    }
    if text.chars().any(|c| c.is_control() && c != ' ' && c != '\t') {
        return Err("options: no control characters".into());
    }
    let mut words: Vec<String> = vec![];
    let (mut cur, mut have, mut quote) = (String::new(), false, None::<char>);
    let mut it = text.chars();
    while let Some(c) = it.next() {
        match (c, quote) {
            ('\'', None) | ('"', None) => {
                quote = Some(c);
                have = true;
            }
            (q, Some(open)) if q == open => quote = None,
            ('\\', _) if quote != Some('\'') => match it.next() {
                Some(n) => {
                    cur.push(n);
                    have = true;
                }
                None => return Err("options: a backslash at the end".into()),
            },
            (c, None) if c.is_whitespace() => {
                if have {
                    words.push(std::mem::take(&mut cur));
                    have = false;
                }
            }
            (c, None) if matches!(c, '$' | '`' | ';' | '|' | '&' | '<' | '>' | '(' | ')' | '*' | '?' | '~' | '{' | '}') => {
                return Err(format!("options: {c} needs a shell, and none is used: write the plain words"));
            }
            (c, _) => {
                cur.push(c);
                have = true;
            }
        }
    }
    if quote.is_some() {
        return Err("options: a quote is not closed".into());
    }
    if have {
        words.push(cur);
    }
    let (mut env, mut args) = (vec![], vec![]);
    for w in words {
        let var = args.is_empty().then(|| w.split_once('=')).flatten().filter(|(k, _)| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !k.starts_with(|c: char| c.is_ascii_digit()));
        match var {
            Some((k, v)) => env.push((k.to_string(), v.to_string())),
            None => args.push(w),
        }
    }
    Ok((env, args))
}

/// the value of a setting as words (the empty default is its name)
pub fn value_of(g: &Game, key: &str) -> String {
    let or = |s: &str, d: &str| if s.is_empty() { d.to_string() } else { s.to_string() };
    match key {
        "gpu" => or(&g.gpu, "auto"),
        "window" => or(&g.window, "default"),
        "scale" => g.scale.to_string(),
        "upscale" => or(&g.upscale, "off"),
        "fps" => g.fps.to_string(),
        "sync" => or(&g.sync, "auto"),
        "shader_cache" => or(&g.shader_cache, "system"),
        "overlay" => or(&g.overlay, "off"),
        "gamemode" => if g.gamemode { "on" } else { "off" }.to_string(),
        "backup_saves" => if g.backup_saves { "on" } else { "off" }.to_string(),
        "dnd" => or(&g.dnd, "default"),
        "kbd" => or(&g.kbd, "default"),
        "options" => g.options.clone(),
        "runner" => g.runner.clone(),
        _ => String::new(),
    }
}

/// the value after the current one for `key` (a value that is not in the cycle, such as scale 70 set by hand, goes to the first)
pub fn next_value(g: &Game, key: &str) -> Option<String> {
    let list = CYCLES.iter().find(|c| c.0 == key)?.1;
    let cur = value_of(g, key);
    Some(list[list.iter().position(|v| *v == cur).map(|i| (i + 1) % list.len()).unwrap_or(0)].to_string())
}

/// the programs that exist, and the screen the game is shown on
#[derive(Clone, Copy, Debug, Default)]
pub struct Tools {
    pub gamescope: bool,
    pub mangohud: bool,
    pub gamemoderun: bool,
    /// the output's size in pixels (0: unknown)
    pub out: (u32, u32),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Launch {
    pub argv: Vec<String>,
    pub env: Vec<(String, String)>,
    /// what was asked for and could not be done (a tool is missing): sentences for doctor and the notification
    pub notes: Vec<String>,
}

/// the command line and variables for a game's settings around `argv` (the program and its arguments). `cache_dir`: where a per-game shader cache lives
pub fn build_launch(g: &Game, argv: &[String], tools: &Tools, cache_dir: &std::path::Path, log_dir: &std::path::Path) -> Launch {
    let mut l = Launch::default();
    let mut inner: Vec<String> = argv.to_vec();
    // the person's launch options: arguments after the program's own, variables before everything (a Steam game has none here: Steam owns them)
    if g.kind != crate::registry::Kind::Steam {
        match parse_options(&g.options) {
            Ok((env, args)) => {
                l.env.extend(env);
                inner.extend(args);
            }
            Err(e) => l.notes.push(format!("the launch options were ignored: {e}")),
        }
    }
    if g.gamemode {
        if tools.gamemoderun {
            inner.insert(0, "gamemoderun".into());
        } else {
            l.notes.push("GameMode is not installed: ignored".into());
        }
    }
    if !g.overlay.is_empty() {
        if tools.mangohud {
            inner.insert(0, "mangohud".into());
            let cfg = match g.overlay.as_str() {
                "full" => "full".to_string(),
                _ => "fps,frametime=0,cpu_stats=0,gpu_stats=0,position=top-left".to_string(),
            };
            // the log the hub reads the frame rate from (mangolog.rs): in the runtime folder, started with the game, twice a second
            let cfg = format!("{cfg},output_folder={},autostart_log=1,log_interval=500", log_dir.display());
            let cfg = if g.fps > 0 && !wants_gamescope(g) { format!("{cfg},fps_limit={}", g.fps) } else { cfg };
            l.env.push(("MANGOHUD_CONFIG".into(), cfg));
        } else {
            l.notes.push("MangoHud is not installed: no overlay".into());
        }
    } else if g.fps > 0 && !wants_gamescope(g) {
        // a frame cap without gamescope: MangoHud can cap with its overlay hidden
        if tools.mangohud {
            inner.insert(0, "mangohud".into());
            l.env.push(("MANGOHUD_CONFIG".into(), format!("no_display,fps_limit={}", g.fps)));
        } else {
            l.notes.push("a frame cap needs gamescope or MangoHud: ignored".into());
        }
    }
    if wants_gamescope(g) {
        if tools.gamescope {
            let mut gs: Vec<String> = vec!["gamescope".into()];
            match g.window.as_str() {
                "fullscreen" => gs.push("-f".into()),
                "borderless" => gs.push("-b".into()),
                _ => {}
            }
            let (ow, oh) = tools.out;
            if ow > 0 && oh > 0 {
                gs.extend(["-W".into(), ow.to_string(), "-H".into(), oh.to_string()]);
                if g.scale > 0 && g.scale < 100 {
                    gs.extend(["-w".into(), (ow * g.scale / 100).to_string(), "-h".into(), (oh * g.scale / 100).to_string()]);
                }
            } else if g.scale > 0 {
                l.notes.push("the screen size is unknown: the scale is ignored".into());
            }
            match g.upscale.as_str() {
                "fsr" => gs.extend(["-F".into(), "fsr".into()]),
                "nis" => gs.extend(["-F".into(), "nis".into()]),
                "integer" => gs.extend(["-S".into(), "integer".into()]),
                _ => {}
            }
            if g.fps > 0 {
                gs.extend(["-r".into(), g.fps.to_string()]);
            }
            gs.push("--".into());
            gs.extend(inner);
            inner = gs;
        } else {
            l.notes.push("gamescope is not installed: window mode, scale and upscaling are ignored".into());
        }
    }
    match g.sync.as_str() {
        "ntsync" => l.env.push(("PROTON_USE_NTSYNC".into(), "1".into())),
        "fsync" => l.env.push(("PROTON_USE_NTSYNC".into(), "0".into())),
        "esync" => l.env.extend([("PROTON_USE_NTSYNC".to_string(), "0".to_string()), ("PROTON_NO_FSYNC".to_string(), "1".to_string())]),
        "none" => l.env.extend([("PROTON_USE_NTSYNC".to_string(), "0".to_string()), ("PROTON_NO_FSYNC".to_string(), "1".to_string()), ("PROTON_NO_ESYNC".to_string(), "1".to_string())]),
        _ => {}
    }
    if g.shader_cache == "game" {
        let d = cache_dir.join(&g.id).to_string_lossy().to_string();
        for k in ["MESA_SHADER_CACHE_DIR", "__GL_SHADER_DISK_CACHE_PATH", "DXVK_STATE_CACHE_PATH", "VKD3D_SHADER_CACHE_PATH"] {
            l.env.push((k.into(), d.clone()));
        }
    }
    l.argv = inner;
    l
}

fn wants_gamescope(g: &Game) -> bool {
    matches!(g.window.as_str(), "fullscreen" | "borderless") || g.scale > 0 || !g.upscale.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::Kind;
    use std::path::Path;

    const ALL: Tools = Tools { gamescope: true, mangohud: true, gamemoderun: true, out: (1920, 1080) };
    fn argv() -> Vec<String> {
        vec!["umu-run".into(), "/g/game.exe".into()]
    }
    fn game() -> Game {
        Game::new("T", Kind::Windows)
    }

    #[test]
    fn launch_options_are_words_not_shell() {
        let (e, a) = parse_options("DXVK_HUD=fps  \"-w 1280\" -novid 'a b' c\\ d").unwrap();
        assert_eq!(e, [("DXVK_HUD".to_string(), "fps".to_string())]);
        assert_eq!(a, ["-w 1280", "-novid", "a b", "c d"]);
        // a NAME=value after the first argument is an argument, not a variable
        assert_eq!(parse_options("-x A=1").unwrap().1, ["-x", "A=1"]);
        assert_eq!(parse_options("").unwrap(), (vec![], vec![]));
        for bad in ["$HOME", "a; rm x", "a | b", "`x`", "a > b", "\"open", "end\\", "a\u{1}b", "~/x", "*.exe"] {
            assert!(parse_options(bad).is_err(), "{bad:?}");
        }
        assert!(parse_options(&"a ".repeat(600)).is_err());
        // inside quotes the special characters are plain text
        assert_eq!(parse_options("'$HOME;x'").unwrap().1, ["$HOME;x"]);
    }

    #[test]
    fn options_go_after_the_program_and_never_to_a_steam_game() {
        let mut g = game();
        set_field(&mut g, "options", "WINEDEBUG=-all -windowed").unwrap();
        let l = build_launch(&g, &argv(), &ALL, Path::new("/c"), Path::new("/l"));
        assert_eq!(l.argv, ["umu-run", "/g/game.exe", "-windowed"]);
        assert!(l.env.contains(&("WINEDEBUG".to_string(), "-all".to_string())));
        assert!(set_field(&mut g, "options", "$x").is_err());
        set_field(&mut g, "options", "none").unwrap();
        assert!(g.options.is_empty());
        let mut s = Game::new("S", Kind::Steam);
        assert!(set_field(&mut s, "options", "-x").is_err(), "Steam owns its launch options");
        s.options = "-x".into();
        assert_eq!(build_launch(&s, &argv(), &ALL, Path::new("/c"), Path::new("/l")).argv, argv());
    }

    #[test]
    fn dnd_and_keyboard_style_cycle_and_reject_the_unknown() {
        let mut g = game();
        assert_eq!(value_of(&g, "dnd"), "default");
        assert_eq!(next_value(&g, "dnd").as_deref(), Some("on"));
        set_field(&mut g, "dnd", "off").unwrap();
        assert_eq!(g.dnd, "off");
        set_field(&mut g, "dnd", "default").unwrap();
        assert!(g.dnd.is_empty());
        set_field(&mut g, "kbd", "cinematic").unwrap();
        assert_eq!(value_of(&g, "kbd"), "cinematic");
        assert!(set_field(&mut g, "kbd", "rainbow").is_err());
        assert!(set_field(&mut g, "dnd", "maybe").is_err());
    }

    #[test]
    fn the_overlay_writes_a_log_for_the_hub_and_a_cap_alone_does_not() {
        let mut g = game();
        set_field(&mut g, "overlay", "fps").unwrap();
        let l = build_launch(&g, &argv(), &ALL, Path::new("/c"), Path::new("/run/m/t"));
        let cfg = &l.env.iter().find(|(k, _)| k == "MANGOHUD_CONFIG").unwrap().1;
        assert!(cfg.contains("output_folder=/run/m/t") && cfg.contains("autostart_log=1") && cfg.contains("log_interval=500"), "{cfg}");
        let mut c = game();
        set_field(&mut c, "fps", "60").unwrap();
        let l = build_launch(&c, &argv(), &ALL, Path::new("/c"), Path::new("/run/m/t"));
        assert!(!l.env.iter().any(|(_, v)| v.contains("output_folder")), "a hidden cap writes no log");
    }

    #[test]
    fn a_plain_game_is_not_wrapped_at_all() {
        let l = build_launch(&game(), &argv(), &ALL, Path::new("/c"), Path::new("/l"));
        assert_eq!(l, Launch { argv: argv(), env: vec![], notes: vec![] });
    }

    #[test]
    fn performance_wraps_in_gamescope_with_the_scale_and_the_upscaler() {
        let mut g = game();
        apply_preset(&mut g, Preset::Performance);
        let l = build_launch(&g, &argv(), &ALL, Path::new("/c"), Path::new("/l"));
        assert_eq!(l.argv.join(" "), "gamescope -f -W 1920 -H 1080 -w 1632 -h 918 -F fsr -- gamemoderun umu-run /g/game.exe");
        assert!(l.env.contains(&("PROTON_USE_NTSYNC".to_string(), "1".to_string())));
        assert!(l.env.iter().any(|(k, v)| k == "MESA_SHADER_CACHE_DIR" && v == "/c/t"), "a cache folder of the game's own");
    }

    #[test]
    fn compatibility_turns_the_tricks_off() {
        let mut g = game();
        apply_preset(&mut g, Preset::Performance);
        apply_preset(&mut g, Preset::Compatibility);
        assert_eq!((g.window.as_str(), g.scale, g.upscale.as_str(), g.sync.as_str(), g.gamemode, g.preset.as_str()), ("windowed", 0, "", "none", false, "compatibility"));
        let l = build_launch(&g, &argv(), &ALL, Path::new("/c"), Path::new("/l"));
        assert_eq!(l.argv, argv(), "a window needs no gamescope; no GameMode");
        assert!(l.env.contains(&("PROTON_NO_ESYNC".to_string(), "1".to_string())));
    }

    #[test]
    fn a_presets_leave_the_card_the_runner_and_the_persons_variables_alone() {
        let mut g = game();
        g.gpu = "discrete".into();
        g.runner = "GE-Proton10-4".into();
        g.env.insert("X".into(), "1".into());
        g.backup_saves = true;
        for p in Preset::ALL {
            apply_preset(&mut g, p);
            assert_eq!((g.gpu.as_str(), g.runner.as_str(), g.env.len(), g.backup_saves), ("discrete", "GE-Proton10-4", 1, true), "{p:?}");
        }
    }

    #[test]
    fn the_overlay_and_the_frame_cap_work_with_and_without_gamescope() {
        let mut g = game();
        g.overlay = "fps".into();
        g.fps = 60;
        let l = build_launch(&g, &argv(), &ALL, Path::new("/c"), Path::new("/l"));
        assert_eq!(l.argv[0], "mangohud");
        assert!(l.env.iter().any(|(k, v)| k == "MANGOHUD_CONFIG" && v.contains("fps_limit=60")), "no gamescope: MangoHud caps");
        g.window = "borderless".into();
        let l = build_launch(&g, &argv(), &ALL, Path::new("/c"), Path::new("/l"));
        assert!(l.argv.join(" ").starts_with("gamescope -b -W 1920 -H 1080 -r 60 -- mangohud "), "{:?}", l.argv);
        assert!(l.env.iter().all(|(_, v)| !v.contains("fps_limit")), "gamescope caps, MangoHud does not");
        // a cap alone, overlay hidden
        let mut g = game();
        g.fps = 30;
        let l = build_launch(&g, &argv(), &ALL, Path::new("/c"), Path::new("/l"));
        assert_eq!(l.argv[0], "mangohud");
        assert!(l.env[0].1.contains("no_display") && l.env[0].1.contains("fps_limit=30"));
    }

    #[test]
    fn a_missing_tool_is_said_not_silently_dropped_or_a_failure() {
        let mut g = game();
        apply_preset(&mut g, Preset::Performance);
        g.overlay = "full".into();
        let none = Tools { out: (1920, 1080), ..Tools::default() };
        let l = build_launch(&g, &argv(), &none, Path::new("/c"), Path::new("/l"));
        assert_eq!(l.argv, argv(), "the game still starts, plain");
        assert_eq!(l.notes.len(), 3, "GameMode, MangoHud, gamescope: {:?}", l.notes);
        let unknown = Tools { out: (0, 0), ..ALL };
        assert!(build_launch(&g, &argv(), &unknown, Path::new("/c"), Path::new("/l")).notes.iter().any(|n| n.contains("screen size")));
    }

    #[test]
    fn every_cycle_value_is_accepted_by_set_field_and_a_cycle_comes_back_to_where_it_began() {
        let mut g = game();
        for (key, list) in CYCLES {
            for v in *list {
                set_field(&mut g, key, v).unwrap_or_else(|e| panic!("{key}={v}: {e}"));
                assert_eq!(value_of(&g, key), *v, "{key}: what is set is what is read");
            }
            let start = value_of(&g, key);
            let mut n = 0;
            loop {
                let nx = next_value(&g, key).unwrap();
                set_field(&mut g, key, &nx).unwrap();
                n += 1;
                if value_of(&g, key) == start || n > 20 {
                    break;
                }
            }
            assert_eq!(n, list.len(), "{key}: a full turn takes as many steps as there are values");
        }
        // a value set by hand that is not in the cycle goes to the first
        set_field(&mut g, "scale", "70").unwrap();
        assert_eq!(next_value(&g, "scale").as_deref(), Some("0"));
        assert!(next_value(&g, "runner").is_none() && next_value(&g, "options").is_none(), "free text has no cycle");
        // every key a person can type, except the free text, can be cycled on a page
        for (k, _) in KEYS {
            assert!(matches!(*k, "runner" | "options") || CYCLES.iter().any(|c| c.0 == *k), "{k} has no cycle");
        }
    }

    #[test]
    fn settings_are_changed_from_words_and_bad_words_are_refused_with_the_allowed_ones() {
        let mut g = game();
        apply_preset(&mut g, Preset::Quality);
        set_field(&mut g, "window", "fullscreen").unwrap();
        set_field(&mut g, "scale", "75").unwrap();
        set_field(&mut g, "upscale", "FSR").unwrap();
        set_field(&mut g, "fps", "144").unwrap();
        set_field(&mut g, "sync", "fsync").unwrap();
        set_field(&mut g, "overlay", "full").unwrap();
        set_field(&mut g, "gamemode", "off").unwrap();
        set_field(&mut g, "gpu", "discrete").unwrap();
        assert_eq!((g.window.as_str(), g.scale, g.upscale.as_str(), g.fps, g.sync.as_str(), g.overlay.as_str(), g.gamemode, g.gpu.as_str()), ("fullscreen", 75, "fsr", 144, "fsync", "full", false, "discrete"));
        assert!(g.preset.is_empty(), "a change by hand is no longer the preset");
        set_field(&mut g, "window", "default").unwrap();
        set_field(&mut g, "gpu", "auto").unwrap();
        assert!(g.window.is_empty() && g.gpu.is_empty(), "the default is stored as nothing");
        for (k, v) in [("scale", "10"), ("scale", "x"), ("fps", "5"), ("fps", "9999"), ("window", "maximised"), ("gamemode", "maybe"), ("runner", "../x"), ("nonsense", "1")] {
            assert!(set_field(&mut g, k, v).is_err(), "{k}={v}");
        }
        assert!(set_field(&mut g, "nonsense", "1").unwrap_err().contains("window"), "the error lists the settings");
        assert_eq!(Preset::parse("Performance"), Some(Preset::Performance));
        assert_eq!(Preset::parse("nope"), None);
        for k in KEYS {
            assert!(set_field(&mut g, k.0, "definitely not a value").is_err() || matches!(k.0, "runner" | "options"), "{} accepted nonsense", k.0);
        }
    }
}
