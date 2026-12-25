// neri-game: the game list and the launcher.
//   neri-game list                       the games on the list
//   neri-game list --json                every game of every launcher it reads (Steam with times and covers, added, native), read-only
//   neri-game fps                        the frame rate of the running game, from MangoHud's log (in-game stats on)
//   neri-game scan                       add the games of Steam's library to the list
//   neri-game add NAME PROGRAM [--windows|--native]   add a program (default: by its ending: .exe is Windows)
//   neri-game info ID                    the game's file, the variables it would start with, what is missing
//   neri-game run ID                     start it (a failure with a known cause is retried with the fix and the fix is kept)
//   neri-game wrap -- COMMAND…           Steam's launch option: `neri-game wrap %command%` (the card, the fixes, the log, the retry)
//   neri-game open FILE.exe              run a Windows program through Proton (what double-clicking it in the file manager does)
//   neri-game register                   make Windows programs open with it from the file manager and the browser
//   neri-game prepare                    fetch the Proton-GE runner once (checksum-checked) if there is none
//   neri-game set ID KEY VALUE           change a setting of one game (neri-game set ID help: the keys)
//   neri-game preset ID balanced|performance|quality|compatibility
//   neri-game check ID | doctor          the steps of a start and the first that fails (doctor: every game)
//   neri-game install SETUP.exe [NAME] [--net] [--no-sandbox] [--force] [-- ARGS…]   run an installer in a sandbox, checksums first (ARGS go to the installer)
//   neri-game saves ID backup|restore|list      copy the game's saves with Ludusavi
//   neri-game record start [SECS]|save|pause|toggle|stop|status     instant replay and recording (gpu-screen-recorder, else wf-recorder)
//   neri-game diagnose LOGFILE           what the table of failures says about a log
// The log of each game is ~/.local/state/neri/games/ID.log.

use neri_game::{library, check, env_for, install, launch, record, registry, rules, run_with_retry, saves, slug, tune, Game, Kind};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

fn lang() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).unwrap_or_default()
}

fn on_path(p: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|v| std::env::split_paths(&v).any(|d| d.join(p).is_file()))
}

fn log_of(id: &str) -> PathBuf {
    let state = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/state"));
    state.join("neri/games").join(format!("{id}.log"))
}

fn show_findings(f: &[rules::Finding]) {
    let l = lang();
    for x in f {
        eprintln!("neri-game: {}", rules::text(x.id, &l));
        if !x.evidence.is_empty() {
            eprintln!("           › {}", x.evidence);
        }
    }
}

/// the size of the first output in pixels, from niri; (0, 0) when niri does not say
fn output_size() -> (u32, u32) {
    let Ok(o) = std::process::Command::new("niri").args(["msg", "--json", "outputs"]).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output() else { return (0, 0) };
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap_or_default();
    let first = v.as_object().and_then(|m| m.values().next().cloned()).or_else(|| v.as_array().and_then(|a| a.first().cloned())).unwrap_or_default();
    let cur = first.get("current_mode").and_then(|i| i.as_u64()).unwrap_or(0) as usize;
    let mode = first.get("modes").and_then(|m| m.as_array()).and_then(|m| m.get(cur)).cloned().unwrap_or_default();
    (mode.get("width").and_then(|x| x.as_u64()).unwrap_or(0) as u32, mode.get("height").and_then(|x| x.as_u64()).unwrap_or(0) as u32)
}

fn tools() -> tune::Tools {
    tune::Tools { gamescope: on_path("gamescope"), mangohud: on_path("mangohud"), gamemoderun: on_path("gamemoderun"), out: output_size() }
}

fn runtime_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_else(|| "/tmp".into()))
}

/// run `argv` as the game `g`: the card, the fixes, a log, the retry; remembers the variables that made a failed start work
fn start(mut g: Game, argv: Vec<String>, extra: Vec<(String, String)>, cwd: Option<&Path>) -> ExitCode {
    let report = neri_gpu::scan(Path::new("/"));
    let sw = neri_gpu::switcheroo();
    let mut env = env_for(&g, &report, sw.as_deref());
    for (k, v) in extra {
        env.retain(|(x, _)| *x != k);
        env.push((k, v));
    }
    let log = log_of(&g.id);
    // the game's own settings: gamescope, MangoHud, GameMode, the sync and cache variables; a tool that is not there is said, not fatal
    let cache = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".cache")).join("neri/shaders");
    let l = tune::build_launch(&g, &argv, &tools(), &cache, &neri_game::mangolog::dir_for(&runtime_dir(), &g.id));
    for n in &l.notes {
        eprintln!("neri-game: {n}");
    }
    for (k, v) in &l.env {
        env.retain(|(x, _)| x != k);
        env.push((k.clone(), v.clone()));
    }
    // the memory guard: the game runs in its own cgroup with a hard memory cap that leaves the desktop a reserve (guard.rs)
    let (argv, cap) = neri_game::guard::wrap_here(&l.argv);
    // the frame-rate logs of this game are one run's: the last run's are cleared before, ours after (tmpfs, but nothing is left behind)
    let mango = neri_game::mangolog::dir_for(&runtime_dir(), &g.id);
    let _ = std::fs::remove_dir_all(&mango); // ignore-ok: none yet
    let now = neri_game::now::Now { pid: std::process::id(), id: g.id.clone(), dnd: g.dnd.clone(), kbd: g.kbd.clone() };
    neri_game::now::write(&runtime_dir(), &now);
    let began = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64, std::time::Instant::now());
    let result = run_with_retry(&argv, &env, cwd, &log, Duration::from_secs(25), 2);
    // play time and the last start of the games Neri starts itself (Steam and the other launchers keep their own)
    if let Err(e) = neri_game::playlog::add(&home(), &g.id, began.0, began.1.elapsed().as_secs()) {
        eprintln!("neri-game: could not keep the play time: {e}");
    }
    neri_game::now::clear(&runtime_dir(), now.pid);
    let _ = std::fs::remove_dir_all(&mango); // ignore-ok: none written
    if let Ok(o) = &result {
        launch::Last::from_outcome(o).write(&log);
    }
    // the saves, after the game ended, when the game asks for it and Ludusavi is there
    if g.backup_saves {
        if let Some(t) = saves::tool(&on_path, saves::flatpak_has()) {
            let cmd = saves::command(&t, saves::Op::Backup, &g.name, &saves::dir(&home()));
            let _ = std::process::Command::new(&cmd[0]).args(&cmd[1..]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
        }
    }
    match result {
        Ok(o) => {
            if o.code == Some(0) && !o.added.is_empty() {
                for (k, v) in &o.added {
                    g.fixes.insert(k.clone(), v.clone());
                }
                if g.save(&home()).is_ok() {
                    eprintln!("neri-game: it started with {} — kept for the next start", o.added.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(" "));
                }
            } else if o.code.is_none() && cap.is_some() {
                // killed by a signal inside the capped scope: the memory guard (or someone's kill -9): say so, the desktop stayed alive
                let why = neri_game::guard::stopped_text(cap.unwrap_or(0), &lang());
                eprintln!("neri-game: {why}");
                eprintln!("neri-game: the log: {}", o.log.display());
                neri_game::notify::stopped(&g.name, &why, &lang());
            } else if o.code != Some(0) {
                show_findings(&o.findings);
                eprintln!("neri-game: the log: {}", o.log.display());
                // the desktop too: from the launcher or a shortcut nobody reads a terminal
                neri_game::notify::failed(&g.name, &o.findings, &lang(), &o.log.to_string_lossy());
            }
            ExitCode::from(o.code.unwrap_or(1).clamp(0, 255) as u8)
        }
        Err(e) => {
            eprintln!("neri-game: could not start {}: {e}", argv[0]);
            ExitCode::from(127)
        }
    }
}

fn main() -> ExitCode {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let h = home();
    match a.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        // the frame rate of the game that is running with the in-game stats on: `ID<TAB>now<TAB>avg<TAB>1% low<TAB>samples`, or nothing
        ["fps"] => {
            if let Some((id, f)) = neri_game::mangolog::current(&runtime_dir()) {
                println!("{id}\t{:.0}\t{:.0}\t{:.0}\t{}", f.now, f.avg, f.low1, f.samples);
            }
            ExitCode::SUCCESS
        }
        ["list", "--json"] => {
            println!("{}", serde_json::to_string(&library::all(&h)).unwrap_or_else(|_| "[]".into()));
            ExitCode::SUCCESS
        }
        ["list"] => {
            for g in registry::load_all(&h) {
                println!("{:<28}{:<8}{}", g.id, format!("{:?}", g.kind).to_lowercase(), g.name);
            }
            ExitCode::SUCCESS
        }
        ["find"] | ["find", "--add"] | ["find", "--json"] => {
            let found = neri_game::gamesdir::find(&h, &registry::load_all(&h));
            if a.get(1).map(String::as_str) == Some("--json") {
                let v: Vec<serde_json::Value> = found.iter().map(|f| serde_json::json!({"name": f.name, "exe": f.exe, "kind": format!("{:?}", f.kind).to_lowercase()})).collect();
                println!("{}", serde_json::to_string(&v).unwrap_or_else(|_| "[]".into()));
                return ExitCode::SUCCESS;
            }
            let add = a.get(1).map(String::as_str) == Some("--add");
            for f in &found {
                if add {
                    let mut g = Game::new(&f.name, f.kind);
                    g.exe = Some(f.exe.clone());
                    match g.save(&h) {
                        Ok(()) => println!("added {} ({})", g.name, g.id),
                        Err(e) => eprintln!("neri-game: {}: {e}", f.name),
                    }
                } else {
                    println!("found {:<30}{}", f.name, f.exe.display());
                }
            }
            if found.is_empty() {
                println!("nothing new in ~/Games");
            } else if !add {
                println!("{} game(s) in ~/Games are not on the list: neri-game find --add", found.len());
            }
            ExitCode::SUCCESS
        }
        ["scan"] | ["scan", "--games"] => {
            let mut n = 0;
            for g in registry::scan_steam(&h) {
                if registry::find(&h, &g.id).is_none() && g.save(&h).is_ok() {
                    n += 1;
                    println!("added {}", g.name);
                }
            }
            println!("{n} new game(s) from Steam");
            // the scan button of the hub says "look for games": the Games folder too (the person asked for the look; `find` alone only lists)
            if a.get(1).map(String::as_str) == Some("--games") {
                for f in neri_game::gamesdir::find(&h, &registry::load_all(&h)) {
                    let mut g = Game::new(&f.name, f.kind);
                    g.exe = Some(f.exe.clone());
                    if g.save(&h).is_ok() {
                        println!("added {} from ~/Games", g.name);
                    }
                }
            } else {
                let more = neri_game::gamesdir::find(&h, &registry::load_all(&h)).len();
                if more > 0 {
                    println!("{more} more in ~/Games: neri-game find");
                }
            }
            ExitCode::SUCCESS
        }
        ["add", name, exe, rest @ ..] => {
            let kind = if rest.contains(&"--native") { Kind::Native } else if rest.contains(&"--windows") || exe.to_lowercase().ends_with(".exe") { Kind::Windows } else { Kind::Native };
            let mut g = Game::new(name, kind);
            if g.id.is_empty() {
                eprintln!("neri-game: the name needs letters or digits");
                return ExitCode::from(2);
            }
            g.exe = Some(PathBuf::from(exe));
            match g.save(&h) {
                Ok(()) => {
                    println!("added {} ({})", g.name, g.id);
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("neri-game: {e}");
                    ExitCode::from(1)
                }
            }
        }
        ["info", id] => {
            let Some(g) = registry::find(&h, id) else { eprintln!("neri-game: no game {id}"); return ExitCode::from(1) };
            println!("{}", serde_json::to_string_pretty(&g).unwrap_or_default());
            let r = neri_gpu::scan(Path::new("/"));
            let sw = neri_gpu::switcheroo();
            println!("starts with:");
            for (k, v) in env_for(&g, &r, sw.as_deref()) {
                println!("  {k}={v}");
            }
            match launch::command_for(&g, &h, &on_path) {
                Ok((argv, e)) => {
                    let cache = h.join(".cache/neri/shaders");
                    let l = tune::build_launch(&g, &argv, &tools(), &cache, &neri_game::mangolog::dir_for(&runtime_dir(), &g.id));
                    println!("command: {}{}", e.iter().chain(l.env.iter()).map(|(k, v)| format!("{k}={v} ")).collect::<String>(), l.argv.join(" "));
                    for n in l.notes {
                        println!("note: {n}");
                    }
                }
                Err(why) => println!("cannot start: {why}"),
            }
            ExitCode::SUCCESS
        }
        ["run", id] => {
            let Some(g) = registry::find(&h, id) else { eprintln!("neri-game: no game {id}"); return ExitCode::from(1) };
            match launch::command_for(&g, &h, &on_path) {
                Ok((argv, extra)) => {
                    let cwd = g.exe.as_ref().and_then(|e| e.parent()).map(Path::to_path_buf);
                    start(g, argv, extra, cwd.as_deref())
                }
                Err(why) => {
                    eprintln!("neri-game: {} cannot start: {why}", g.name);
                    neri_game::notify::cannot_start(&g.name, &why);
                    ExitCode::from(1)
                }
            }
        }
        // Steam's launch option: `neri-game wrap %command%`; Steam sets SteamAppId for the game it starts
        ["wrap", "--", cmd @ ..] | ["wrap", cmd @ ..] if !cmd.is_empty() => {
            let appid: Option<u64> = std::env::var("SteamAppId").ok().and_then(|v| v.parse().ok());
            let g = appid
                .and_then(|id| registry::scan_steam(&h).into_iter().find(|g| g.appid == Some(id)))
                .map(|s| registry::find(&h, &s.id).unwrap_or(s))
                .unwrap_or_else(|| Game { id: format!("wrapped-{}", slug(cmd[0]).chars().take(24).collect::<String>()), name: cmd[0].to_string(), kind: Kind::Native, ..Game::default() });
            start(g, cmd.iter().map(|s| s.to_string()).collect(), vec![], None)
        }
        // a Windows program that is not on the list: the shared prefix, no entry written
        ["open", file] => {
            let exe = match Path::new(file).canonicalize() {
                Ok(p) if p.is_file() => p,
                _ => {
                    eprintln!("neri-game: {file} is not a file");
                    neri_game::notify::cannot_start(file, "this is not a file");
                    return ExitCode::from(1);
                }
            };
            let stem = exe.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            // an installer, or something that came from the internet, is not run with all your rights: the sandboxed install flow
            // (network on, because many installers fetch their parts; the home folder is still hidden)
            if registry::scan_listed(&h, &exe).is_none() && launch::looks_like_installer(&exe, &h) {
                eprintln!("neri-game: this looks like an installer or a download: running it in the sandbox");
                return install_cmd(&[file, "--net"], &h);
            }
            let mut g = registry::scan_listed(&h, &exe).unwrap_or_else(|| Game::new(&stem, Kind::Windows));
            g.kind = Kind::Windows;
            g.exe = Some(exe.clone());
            if g.id.is_empty() {
                g.id = "program".into();
            }
            match launch::command_for(&g, &h, &on_path) {
                Ok((argv, mut extra)) => {
                    // a program that was never added shares one prefix: a prefix per double-click would fill the disk
                    if registry::find(&h, &g.id).is_none() {
                        extra.retain(|(k, _)| k != "WINEPREFIX");
                        extra.push(("WINEPREFIX".into(), h.join(".local/share/neri/prefixes/default").to_string_lossy().to_string()));
                    }
                    start(g, argv, extra, exe.parent())
                }
                Err(why) => {
                    eprintln!("neri-game: {} cannot start: {why}", exe.display());
                    neri_game::notify::cannot_start(&stem, &why);
                    ExitCode::from(1)
                }
            }
        }
        // started with no file (from a menu): there is nothing to run, say how it is meant to be used
        ["open"] => {
            eprintln!("neri-game: open a Windows program from the file manager (double-click the .exe) or: neri-game open FILE.exe");
            neri_game::notify::cannot_start("Windows program", "open a .exe from the file manager: double-click it");
            ExitCode::from(2)
        }
        ["register"] => match launch::register(&h) {
            Ok(n) => {
                println!("{n} file type(s) now open with neri-game");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("neri-game: {e}");
                ExitCode::from(1)
            }
        },
        ["prepare"] => {
            let cache = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| h.join(".cache"));
            match neri_game::runner::prepare(&h.join(".local/share/neri/runners"), &cache.join("neri/game-download")) {
                Ok(p) => {
                    println!("runner ready: {}", p.display());
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("neri-game: {e}");
                    ExitCode::from(1)
                }
            }
        }
        // what a settings page shows: key, value, the values it cycles through
        ["show", id] => {
            let Some(g) = registry::find(&h, id) else { eprintln!("neri-game: no game {id}"); return ExitCode::from(1) };
            for (k, vals) in tune::CYCLES {
                println!("{k}\t{}\t{}", tune::value_of(&g, k), vals.join(","));
            }
            // the runner and the launch options are text, not a cycle (the third column is empty); a Steam game's belong to Steam: "@steam"
            let steam = g.kind == Kind::Steam;
            println!("runner\t{}\t", if steam { "@steam".to_string() } else { g.runner.clone() });
            println!("options\t{}\t", if steam { "@steam".to_string() } else { g.options.clone() });
            ExitCode::SUCCESS
        }
        ["next", id, key] => {
            let Some(mut g) = registry::find(&h, id) else { eprintln!("neri-game: no game {id}"); return ExitCode::from(1) };
            if *key == "runner" && g.kind != Kind::Steam {
                // the installed runners in turn: the newest (empty) first
                let mut names = vec![String::new()];
                names.extend(launch::runner_names(&h));
                let at = names.iter().position(|n| *n == g.runner).map_or(0, |i| (i + 1) % names.len());
                let v = names[at].clone();
                return match tune::set_field(&mut g, key, &v).and_then(|_| g.save(&h).map_err(|e| e.to_string())) {
                    Ok(()) => {
                        println!("{} · runner = {}", g.name, if v.is_empty() { "newest" } else { &v });
                        ExitCode::SUCCESS
                    }
                    Err(e) => {
                        eprintln!("neri-game: {e}");
                        ExitCode::from(2)
                    }
                };
            }
            let Some(v) = tune::next_value(&g, key) else { eprintln!("neri-game: {key} has no cycle"); return ExitCode::from(2) };
            match tune::set_field(&mut g, key, &v).and_then(|_| g.save(&h).map_err(|e| e.to_string())) {
                Ok(()) => {
                    println!("{} · {key} = {v}", g.name);
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("neri-game: {e}");
                    ExitCode::from(2)
                }
            }
        }
        ["set", id, "help"] => {
            for (k, v) in tune::KEYS {
                println!("{k:<14}{v}");
            }
            let _ = id;
            ExitCode::SUCCESS
        }
        ["set", id, key, value] => {
            let Some(mut g) = registry::find(&h, id) else { eprintln!("neri-game: no game {id}"); return ExitCode::from(1) };
            match tune::set_field(&mut g, key, value).and_then(|_| g.save(&h).map_err(|e| e.to_string())) {
                Ok(()) => {
                    println!("{} · {key} = {value}", g.name);
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("neri-game: {e}");
                    ExitCode::from(2)
                }
            }
        }
        ["preset", id, name] => {
            let Some(mut g) = registry::find(&h, id) else { eprintln!("neri-game: no game {id}"); return ExitCode::from(1) };
            let Some(p) = tune::Preset::parse(name) else { eprintln!("neri-game: presets: balanced, performance, quality, compatibility"); return ExitCode::from(2) };
            tune::apply_preset(&mut g, p);
            match g.save(&h) {
                Ok(()) => {
                    println!("{} · preset {}", g.name, p.name());
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("neri-game: {e}");
                    ExitCode::from(1)
                }
            }
        }
        ["check", id] => {
            let Some(g) = registry::find(&h, id) else { eprintln!("neri-game: no game {id}"); return ExitCode::from(1) };
            if print_check(&g, &h) { ExitCode::SUCCESS } else { ExitCode::from(1) }
        }
        ["doctor"] => {
            let all = registry::load_all(&h);
            if all.is_empty() {
                println!("no games on the list: neri-game scan, or neri-game add");
            }
            let mut bad = false;
            for g in all {
                bad |= !print_check(&g, &h);
            }
            if bad { ExitCode::from(1) } else { ExitCode::SUCCESS }
        }
        ["saves", id, op] => {
            let Some(g) = registry::find(&h, id) else { eprintln!("neri-game: no game {id}"); return ExitCode::from(1) };
            let op = match *op { "backup" => saves::Op::Backup, "restore" => saves::Op::Restore, "list" => saves::Op::List, _ => { eprintln!("neri-game: saves ID backup|restore|list"); return ExitCode::from(2) } };
            let Some(t) = saves::tool(&on_path, saves::flatpak_has()) else {
                eprintln!("neri-game: Ludusavi is not installed: flatpak install flathub com.mtkennerly.ludusavi (or the program from github.com/mtkennerly/ludusavi)");
                return ExitCode::from(1);
            };
            let cmd = saves::command(&t, op, &g.name, &saves::dir(&h));
            match std::process::Command::new(&cmd[0]).args(&cmd[1..]).status() {
                Ok(s) => ExitCode::from(s.code().unwrap_or(1).clamp(0, 255) as u8),
                Err(e) => { eprintln!("neri-game: {e}"); ExitCode::from(127) }
            }
        }
        ["record", rest @ ..] => record_cmd(rest, &h),
        ["install", rest @ ..] if !rest.is_empty() => install_cmd(rest, &h),
        ["diagnose", file] => {
            let log = std::fs::read_to_string(file).unwrap_or_default();
            let f = rules::diagnose(&log, Some(1), 1000.0);
            if f.is_empty() {
                println!("nothing known in this log");
            }
            show_findings(&f);
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("usage: neri-game list | scan | find [--add] | add NAME PROGRAM [--windows|--native] | info ID | run ID | wrap -- COMMAND… | diagnose LOGFILE");
            ExitCode::from(2)
        }
    }
}

/// the steps of a start for one game, one line each; true when every step is fine
fn print_check(g: &Game, h: &Path) -> bool {
    let report = neri_gpu::scan(Path::new("/"));
    let lib32 = ["usr/lib/libvulkan.so.1", "usr/lib32/libvulkan.so.1", "usr/lib/i386-linux-gnu/libvulkan.so.1"].iter().any(|p| Path::new("/").join(p).exists());
    let last = launch::Last::read(&log_of(&g.id));
    let m = check::Machine { home: h, on_path: &on_path, rt: &report, x_display: std::env::var_os("DISPLAY").is_some(), lib32_vulkan: lib32, last: last.as_ref() };
    let steps = check::check(g, &m);
    match check::first_failure(&steps) {
        None => {
            println!("✓ {}\t{}\tcan start ({} steps checked)", g.id, g.name, steps.len());
            true
        }
        Some(s) => {
            println!("✗ {}\t{}\tstops at «{}»: {}", g.id, g.name, s.name, s.detail);
            false
        }
    }
}

fn record_cmd(rest: &[&str], h: &Path) -> ExitCode {
    let rt = runtime_dir();
    let fail = |e: String| {
        eprintln!("neri-game: {e}");
        ExitCode::from(1)
    };
    match rest {
        ["start", secs @ ..] => {
            if let Some((pid, _, _)) = std::fs::read_to_string(record::state_file(&rt)).ok().and_then(|t| record::parse_state(&t)) {
                if record::alive(pid) {
                    return fail("a recording is already running".into());
                }
            }
            let Some(b) = record::detect(&on_path) else { return fail("no recorder: sudo dnf install gpu-screen-recorder (or wf-recorder)".into()) };
            let secs: u32 = secs.first().and_then(|s| s.parse().ok()).unwrap_or(60);
            let dir = h.join("Videos/neri-replays");
            let _ = std::fs::create_dir_all(&dir);
            let stamp = std::process::Command::new("date").arg("+%Y-%m-%d_%H-%M-%S").output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_else(|_| "recording".into());
            let argv = record::start_argv(b, &dir, if b == record::Backend::GpuScreenRecorder { secs } else { 0 }, "portal", &stamp);
            match std::process::Command::new(&argv[0]).args(&argv[1..]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn() {
                Ok(c) => {
                    let name = match (b, secs > 0) { (record::Backend::GpuScreenRecorder, true) => "gsr-replay", (record::Backend::GpuScreenRecorder, false) => "gsr", _ => "wf" };
                    let _ = std::fs::write(record::state_file(&rt), format!("{} {name} {}", c.id(), dir.display()));
                    // the shell's red dot looks at this file (pid and the folder)
                    let dot = rt.join("neri-record.pid");
                    if !dot.exists() {
                        let _ = std::fs::write(dot, format!("{} {}", c.id(), dir.display()));
                    }
                    println!("recording ({name}) → {}{}", dir.display(), if b == record::Backend::GpuScreenRecorder { format!(" · the last {secs} s are kept; `neri-game record save` writes them") } else { String::new() });
                    ExitCode::SUCCESS
                }
                Err(e) => fail(format!("could not start {}: {e}", argv[0])),
            }
        }
        ["toggle"] => {
            let running = std::fs::read_to_string(record::state_file(&rt)).ok().and_then(|t| record::parse_state(&t)).is_some_and(|(p, _, _)| record::alive(p));
            record_cmd(&[if running { "stop" } else { "start" }], h)
        }
        ["save"] => record::send(&rt, record::Op::Save).map(|_| println!("saving the replay")).map_or_else(fail, |_| ExitCode::SUCCESS),
        ["pause"] => record::send(&rt, record::Op::Pause).map(|_| println!("paused / resumed")).map_or_else(fail, |_| ExitCode::SUCCESS),
        ["stop"] => {
            // the red-dot file is neri-shot's too: take it away only when it names the recorder we stopped
            let ours = std::fs::read_to_string(record::state_file(&rt)).ok().and_then(|t| record::parse_state(&t)).map(|(p, _, _)| p);
            let r = record::send(&rt, record::Op::Stop);
            if let (Some(p), Ok(dot)) = (ours, std::fs::read_to_string(rt.join("neri-record.pid"))) {
                if dot.split_whitespace().next().and_then(|x| x.parse::<i32>().ok()) == Some(p) {
                    let _ = std::fs::remove_file(rt.join("neri-record.pid"));
                }
            }
            r.map(|_| println!("stopped")).map_or_else(fail, |_| ExitCode::SUCCESS)
        }
        ["status"] => {
            match std::fs::read_to_string(record::state_file(&rt)).ok().and_then(|t| record::parse_state(&t)).filter(|(p, _, _)| record::alive(*p)) {
                Some((pid, b, dir)) => println!("recording ({b:?}, pid {pid}) → {dir}"),
                None => println!("not recording"),
            }
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("usage: neri-game record start [SECONDS] | save | pause | toggle | stop | status");
            ExitCode::from(2)
        }
    }
}

fn install_cmd(all: &[&str], h: &Path) -> ExitCode {
    // everything after `--` goes to the installer itself (a silent install: -- /S)
    let (rest, inst_args): (&[&str], &[&str]) = match all.iter().position(|a| *a == "--") {
        Some(i) => (&all[..i], &all[i + 1..]),
        None => (all, &[]),
    };
    let flags: Vec<&&str> = rest.iter().filter(|a| a.starts_with("--")).collect();
    let args: Vec<&&str> = rest.iter().filter(|a| !a.starts_with("--")).collect();
    let (net, no_sandbox, force) = (flags.contains(&&"--net"), flags.contains(&&"--no-sandbox"), flags.contains(&&"--force"));
    let Some(setup) = args.first().and_then(|f| Path::new(f).canonicalize().ok()).filter(|p| p.is_file()) else {
        eprintln!("neri-game: install SETUP.exe [NAME] [--net] [--no-sandbox] [--force] [-- INSTALLER ARGS]");
        return ExitCode::from(2);
    };
    let src = setup.parent().map(Path::to_path_buf).unwrap_or_default();
    let stem = setup.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let name = args.get(1).map(|s| s.to_string()).unwrap_or(stem);
    // 1. what can be checked is checked before anything runs
    match install::fingerprint(&setup) {
        Some(f) => println!("sha256 {f}  {}", setup.file_name().unwrap_or_default().to_string_lossy()),
        None => println!("could not read the installer"),
    }
    match install::verify_dir(&src) {
        install::Integrity::NoList => println!("no checksum list next to it (SHA256SUMS, *.sha256, MD5SUMS): compare the sha256 above with the publisher's"),
        install::Integrity::Ok(n) => println!("✓ {n} file(s) match their checksums"),
        install::Integrity::Mismatch(v) => {
            eprintln!("✗ changed or broken files: {}", v.join(", "));
            if !force {
                eprintln!("neri-game: not run. If you know why they differ, --force");
                return ExitCode::from(1);
            }
        }
        install::Integrity::Missing(v) => {
            eprintln!("✗ listed files that are not there: {}", v.join(", "));
            if !force {
                eprintln!("neri-game: not run: the download is incomplete (--force to run anyway)");
                return ExitCode::from(1);
            }
        }
    }
    // 2. a prefix of its own and the sandbox
    let mut g = Game::new(&name, Kind::Windows);
    g.exe = Some(setup.clone());
    let prefix = h.join(".local/share/neri/prefixes").join(&g.id);
    g.prefix = Some(prefix.clone());
    let (mut argv, mut extra) = match launch::command_for(&g, h, &on_path) {
        Ok(x) => x,
        Err(why) => {
            eprintln!("neri-game: cannot install: {why}");
            neri_game::notify::cannot_start(&name, &why);
            return ExitCode::from(1);
        }
    };
    let _ = std::fs::create_dir_all(&prefix);
    argv.extend(inst_args.iter().map(|s| s.to_string()));
    if no_sandbox {
        eprintln!("neri-game: --no-sandbox: the installer runs with all your rights");
    } else if !on_path("bwrap") {
        eprintln!("neri-game: no sandbox tool (bwrap): sudo dnf install bubblewrap; or --no-sandbox to run it with all your rights");
        return ExitCode::from(1);
    } else {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
        let wayland = runtime.as_ref().zip(std::env::var_os("WAYLAND_DISPLAY")).map(|(r, w)| r.join(w));
        let sb = install::Sandbox { home: h, prefix: &prefix, source: &src, umu: h.join(".local/share/umu"), runners: h.join(".local/share/neri/runners"), net, wayland, runtime_dir: runtime, x11: true };
        let mut full = install::bwrap_argv(&sb);
        full.append(&mut argv);
        argv = full;
        println!("sandbox: your home folder is hidden, only the prefix is writable, network {}", if net { "on" } else { "off" });
    }
    extra.retain(|(k, _)| k != "WINEPREFIX");
    extra.push(("WINEPREFIX".into(), prefix.to_string_lossy().to_string()));
    let log = log_of(&format!("install-{}", g.id));
    let report = neri_gpu::scan(Path::new("/"));
    let mut env = env_for(&g, &report, None);
    env.extend(extra);
    let result = run_with_retry(&argv, &env, Some(&src), &log, Duration::from_secs(0), 0);
    if let Ok(o) = &result {
        launch::Last::from_outcome(o).write(&log);
    }
    match result {
        Ok(o) if o.code == Some(0) => {
            let found = install::find_programs(&prefix);
            if found.is_empty() {
                println!("the installer finished; no program found in the prefix yet ({})", prefix.display());
            } else {
                println!("installed. programs found:");
                for p in found.iter().take(5) {
                    println!("  {}", p.display());
                }
                println!("add one: neri-game add \"{name}\" \"{}\" --windows   (then: neri-game set {} prefix is already {})", found[0].display(), g.id, prefix.display());
                // the first one goes on the list at once, with the prefix the installer made
                let mut listed = Game::new(&name, Kind::Windows);
                listed.exe = Some(found[0].clone());
                listed.prefix = Some(prefix.clone());
                if registry::find(h, &listed.id).is_none() && listed.save(h).is_ok() {
                    println!("on the list as {} ({})", listed.name, listed.id);
                }
            }
            ExitCode::SUCCESS
        }
        Ok(o) => {
            show_findings(&o.findings);
            eprintln!("neri-game: the installer ended with {:?}; the log: {}", o.code, o.log.display());
            neri_game::notify::failed(&name, &o.findings, &lang(), &o.log.to_string_lossy());
            ExitCode::from(1)
        }
        Err(e) => {
            eprintln!("neri-game: {e}");
            ExitCode::from(127)
        }
    }
}
