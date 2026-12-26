use crate::registry::{Game, Kind};
use crate::rules::{diagnose, Finding, Fix};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::os::unix::process::CommandExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// set by the signal handler when neri-game itself is asked to stop (SIGTERM from the hub or the session, Ctrl-C, hangup)
static STOP_ASKED: AtomicBool = AtomicBool::new(false);

extern "C" fn on_stop_signal(_: libc::c_int) {
    STOP_ASKED.store(true, Ordering::SeqCst);
}

/// from now on a stop signal to neri-game ends the game properly (SIGTERM to the game's group, SIGKILL after `GRACE`) instead of leaving it behind
pub fn catch_stop_signals() {
    for sig in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
        // SAFETY: the handler only stores into an atomic, which is async-signal-safe
        unsafe { libc::signal(sig, on_stop_signal as extern "C" fn(libc::c_int) as libc::sighandler_t) };
    }
}

/// how long a game gets to close after SIGTERM before its group is killed
pub const GRACE: Duration = Duration::from_secs(3);

/// wait for `child` (it leads its own process group). When `stop` turns true: SIGTERM to the group, `grace` to leave, then SIGKILL to the
/// group (and only that group). Returns the status.
pub fn wait_or_stop(child: &mut std::process::Child, stop: &AtomicBool, grace: Duration) -> std::io::Result<std::process::ExitStatus> {
    let pgid = child.id() as i32;
    loop {
        if let Some(st) = child.try_wait()? {
            return Ok(st);
        }
        if stop.load(Ordering::SeqCst) {
            // SAFETY: a signal to the group of a child we started and made the leader of its own group
            unsafe { libc::killpg(pgid, libc::SIGTERM) };
            let t0 = Instant::now();
            while t0.elapsed() < grace {
                if let Some(st) = child.try_wait()? {
                    return Ok(st);
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            // SAFETY: as above; the game ignored SIGTERM
            unsafe { libc::killpg(pgid, libc::SIGKILL) };
            return child.wait();
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// the variables a game is started with, later ones winning: the card it was told to run on, what worked for it before, then the person's own
pub fn env_for(g: &Game, report: &neri_gpu::Report, sw: Option<&[neri_gpu::SwGpu]>) -> Vec<(String, String)> {
    let verdict = neri_gpu::verdict(report, None);
    let mut v: Vec<(String, String)> = neri_gpu::launch_env(report, &verdict, neri_gpu::Choice::parse(&g.gpu), sw).vars;
    for (k, val) in g.fixes.iter().chain(g.env.iter()) {
        v.retain(|(x, _)| x != k);
        v.push((k.clone(), val.clone()));
    }
    v
}

/// the names of the runner folders there are (a folder with a `proton` file), oldest first
pub fn runner_names(home: &Path) -> Vec<String> {
    let mut v: Vec<(Vec<u32>, String)> = vec![];
    for d in [".local/share/neri/runners", ".local/share/Steam/compatibilitytools.d", ".steam/root/compatibilitytools.d"] {
        let Ok(rd) = std::fs::read_dir(home.join(d)) else { continue };
        for e in rd.flatten() {
            if e.path().join("proton").exists() {
                let n = e.file_name().to_string_lossy().to_string();
                if !v.iter().any(|(_, x)| *x == n) {
                    v.push((n.split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse().ok()).collect(), n));
                }
            }
        }
    }
    v.sort();
    v.into_iter().map(|(_, n)| n).collect()
}

/// the newest runner folder (one with a `proton` file) in Steam's and Neri's runner folders; None when there is none
pub fn find_runner(home: &Path, wanted: &str) -> Option<PathBuf> {
    let mut found: Vec<(Vec<u32>, PathBuf)> = vec![];
    for d in [".local/share/neri/runners", ".local/share/Steam/compatibilitytools.d", ".steam/root/compatibilitytools.d"] {
        let Ok(rd) = std::fs::read_dir(home.join(d)) else { continue };
        for e in rd.flatten() {
            if !e.path().join("proton").exists() {
                continue;
            }
            let n = e.file_name().to_string_lossy().to_string();
            if !wanted.is_empty() && n == wanted {
                return Some(e.path());
            }
            found.push((n.split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse().ok()).collect(), e.path()));
        }
    }
    if !wanted.is_empty() {
        return None;
    }
    found.sort();
    found.pop().map(|(_, p)| p)
}

/// the program and arguments that start a game, and the variables only this kind needs. Err: why it cannot be started (a sentence for a person).
/// A Steam game is started by Steam itself: its own variables come from the launch option `neri-game wrap %command%`, not from here.
/// the program with its arguments, and the variables only this kind needs
pub type Command2 = (Vec<String>, Vec<(String, String)>);

pub fn command_for(g: &Game, home: &Path, on_path: &dyn Fn(&str) -> bool) -> Result<Command2, String> {
    match g.kind {
        Kind::Steam => {
            let id = g.appid.ok_or("a Steam game with no number")?;
            if !on_path("steam") {
                return Err("Steam is not installed".into());
            }
            Ok((vec!["steam".into(), format!("steam://rungameid/{id}")], vec![]))
        }
        Kind::Native => {
            let exe = g.exe.clone().ok_or("no program set for this game")?;
            Ok((vec![exe.to_string_lossy().to_string()], vec![]))
        }
        Kind::Windows => {
            let exe = g.exe.clone().ok_or("no program set for this game")?;
            if !on_path("umu-run") {
                return Err("umu-launcher is not installed (neri-game prepare)".into());
            }
            // umu would download a runner on its own when none is named: that is the person's call, so it is never left to umu
            let runner = find_runner(home, &g.runner).ok_or("no Proton runner found (neri-game prepare)")?;
            let prefix = g.prefix.clone().unwrap_or_else(|| home.join(".local/share/neri/prefixes").join(&g.id));
            Ok((
                vec!["umu-run".into(), exe.to_string_lossy().to_string()],
                vec![
                    ("WINEPREFIX".into(), prefix.to_string_lossy().to_string()),
                    ("PROTONPATH".into(), runner.to_string_lossy().to_string()),
                    ("GAMEID".into(), format!("umu-{}", g.appid.map(|a| a.to_string()).unwrap_or_else(|| "0".into()))),
                ],
            ))
        }
    }
}

/// the file types a Windows program has; a desktop file makes the file manager and the browser open them with `neri-game open`
/// (.msi is not here: `umu-run` has never been seen to run one on this system, so it is not claimed)
pub const EXE_TYPES: &[&str] = &["application/x-ms-dos-executable", "application/x-msdownload", "application/vnd.microsoft.portable-executable", "application/x-dosexec"];

/// a clicked program that looks like an installer, or came from the internet: it goes through the sandboxed install flow (home hidden, a prefix
/// of its own, checksums checked), not straight to your files. The name says "setup" or "install", it is a .msi, or it lies in Downloads.
pub fn looks_like_installer(file: &Path, home: &Path) -> bool {
    let name = file.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    name.contains("setup") || name.contains("install") || name.ends_with(".msi") || file.starts_with(home.join("Downloads"))
}

pub fn desktop_file() -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=Windows program (Proton)\nComment=Run a Windows program through Proton\nExec=neri-game open %f\nIcon=applications-games\nTerminal=false\nCategories=Utility;\nMimeType={}\n",
        EXE_TYPES.iter().map(|t| format!("{t};")).collect::<String>()
    )
}

/// the desktop file names this program has had; a default that is one of them is ours, not the person's choice. The Nemo-era one points at
/// `nemo-game`, which no longer exists: left as the default, double-clicking a .exe did nothing (K-32)
const OUR_DESKTOP_FILES: &[&str] = &["neri-game-exe.desktop", "nemo-game-exe.desktop", "yami-game-exe.desktop"];

/// may the default for a type be replaced? Empty, or one of our own names (old ones included). A program the person chose stays
pub fn is_ours_or_stale(current: &str) -> bool {
    let c = current.trim();
    c.is_empty() || OUR_DESKTOP_FILES.contains(&c)
}

/// write the desktop file and make it the default for the types; returns how many types. Only a default that is not set (or is ours) is
/// replaced: a program the person chose for .exe files stays.
pub fn register(home: &Path) -> Result<usize, String> {
    let apps = home.join(".local/share/applications");
    std::fs::create_dir_all(&apps).map_err(|e| e.to_string())?;
    std::fs::write(apps.join("neri-game-exe.desktop"), desktop_file()).map_err(|e| e.to_string())?;
    let mut n = 0;
    for t in EXE_TYPES {
        let cur = Command::new("xdg-mime").args(["query", "default", t]).stdin(Stdio::null()).stderr(Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        if is_ours_or_stale(&cur) {
            let st = Command::new("xdg-mime").args(["default", "neri-game-exe.desktop", t]).stdin(Stdio::null()).status().map_err(|e| format!("xdg-mime: {e}"))?;
            if st.success() {
                n += 1;
            }
        }
    }
    // the old files of this program are removed (their Exec names a program that is gone); a file the person made is not named like this
    for old in ["nemo-game-exe.desktop", "yami-game-exe.desktop"] {
        let _ = std::fs::remove_file(apps.join(old));
    }
    let _ = Command::new("update-desktop-database").arg(&apps).stdin(Stdio::null()).stderr(Stdio::null()).status();
    Ok(n)
}

#[derive(Debug)]
pub struct Outcome {
    pub code: Option<i32>,
    /// how many times it was started
    pub attempts: u32,
    /// the findings of the last run
    pub findings: Vec<Finding>,
    /// variables a retry added; when the last run then went well, these are what to remember in the game's file
    pub added: Vec<(String, String)>,
    pub log: PathBuf,
}

/// how the last start of a game ended: kept in a small file next to its log, so that `check` does not have to read logs
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Last {
    pub code: Option<i32>,
    pub findings: Vec<String>,
    pub at: u64,
}

impl Last {
    pub fn path(log: &Path) -> PathBuf {
        log.with_extension("last")
    }
    pub fn write(&self, log: &Path) {
        let line = format!("{} {} {}\n", self.code.map(|c| c.to_string()).unwrap_or_else(|| "signal".into()), self.at, self.findings.join(","));
        let _ = std::fs::write(Self::path(log), line);
    }
    pub fn read(log: &Path) -> Option<Last> {
        let t = std::fs::read_to_string(Self::path(log)).ok()?;
        let mut it = t.split_whitespace();
        let code = it.next()?;
        let at = it.next()?.parse().ok()?;
        Some(Last { code: code.parse().ok(), at, findings: it.next().map(|f| f.split(',').filter(|x| !x.is_empty()).map(str::to_string).collect()).unwrap_or_default() })
    }
    pub fn from_outcome(o: &Outcome) -> Last {
        let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        Last { code: o.code, findings: o.findings.iter().map(|f| f.id.to_string()).collect(), at }
    }
}

fn read_from(path: &Path, offset: u64) -> String {
    use std::io::{Read, Seek};
    let Ok(mut f) = std::fs::File::open(path) else { return String::new() };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    // the part of this attempt, and at most its last 512 kB: a game's log can be huge
    let start = offset.max(len.saturating_sub(512 * 1024));
    let _ = f.seek(std::io::SeekFrom::Start(start));
    let mut b = Vec::new();
    let _ = f.read_to_end(&mut b);
    String::from_utf8_lossy(&b).to_string()
}

/// start `argv` with `env` (and `cwd`), the output of both streams going to `log`; when it dies within `quick` with a finding whose fix is a
/// variable not yet set, start it again with that variable, up to `retries` more times. Returns what happened.
pub fn run_with_retry(argv: &[String], env: &[(String, String)], cwd: Option<&Path>, log: &Path, quick: Duration, retries: u32) -> std::io::Result<Outcome> {
    if let Some(d) = log.parent() {
        std::fs::create_dir_all(d)?;
    }
    // every start has a log of its own: the last one is kept beside it as .1, so an old failure is never read as the state of this start
    if std::fs::metadata(log).map(|m| m.len() > 0).unwrap_or(false) {
        let _ = std::fs::rename(log, log.with_extension("log.1"));
    }
    let mut env: Vec<(String, String)> = env.to_vec();
    let mut added: Vec<(String, String)> = vec![];
    let mut attempts = 0;
    loop {
        attempts += 1;
        let offset = std::fs::metadata(log).map(|m| m.len()).unwrap_or(0);
        let out = std::fs::OpenOptions::new().create(true).append(true).open(log)?;
        let err = out.try_clone()?;
        let mut c = Command::new(&argv[0]);
        c.args(&argv[1..]).stdin(Stdio::null()).stdout(out).stderr(err);
        if let Some(d) = cwd {
            c.current_dir(d);
        }
        for (k, v) in &env {
            c.env(k, v);
        }
        let t0 = Instant::now();
        // its own process group: a stop reaches the game and what it started, and nothing else
        c.process_group(0);
        let status = wait_or_stop(&mut c.spawn()?, &STOP_ASKED, GRACE)?;
        if STOP_ASKED.load(Ordering::SeqCst) {
            return Ok(Outcome { code: status.code(), attempts, findings: vec![], added, log: log.to_path_buf() });
        }
        let secs = t0.elapsed().as_secs_f64();
        let findings = diagnose(&read_from(log, offset), status.code(), secs);
        let again = if status.success() || t0.elapsed() > quick || attempts > retries {
            None
        } else {
            findings.iter().find_map(|f| match &f.fix {
                Fix::Env(k, v) if !env.iter().any(|(x, y)| x == k && y == v) => Some((k.to_string(), v.to_string())),
                _ => None,
            })
        };
        match again {
            Some((k, v)) => {
                env.retain(|(x, _)| *x != k);
                env.push((k.clone(), v.clone()));
                added.push((k, v));
            }
            None => return Ok(Outcome { code: status.code(), attempts, findings, added, log: log.to_path_buf() }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::slug;

    fn sh(script: &str) -> Vec<String> {
        vec!["sh".into(), "-c".into(), script.into()]
    }
    fn tmp(tag: &str) -> PathBuf {
        neri_px::paths::private_tmp(tag).unwrap()
    }

    #[test]
    fn a_game_that_ignores_sigterm_is_killed_after_the_grace_and_its_group_with_it() {
        let flag = AtomicBool::new(false);
        // the shell ignores TERM and starts a child that does too: both must be gone after the escalation
        let mut c = Command::new("sh");
        c.args(["-c", "trap '' TERM; sleep 30 & wait"]).stdin(Stdio::null()).process_group(0);
        let mut child = c.spawn().unwrap();
        let pgid = child.id() as i32;
        std::thread::sleep(Duration::from_millis(200));
        flag.store(true, Ordering::SeqCst);
        let t0 = Instant::now();
        let st = wait_or_stop(&mut child, &flag, Duration::from_millis(400)).unwrap();
        let took = t0.elapsed();
        assert!(took >= Duration::from_millis(400), "it was given the whole grace: {took:?}");
        assert!(took < Duration::from_secs(5), "and then killed: {took:?}");
        assert_eq!(std::os::unix::process::ExitStatusExt::signal(&st), Some(libc::SIGKILL));
        std::thread::sleep(Duration::from_millis(100));
        // SAFETY: signal 0 only asks whether the group has a member
        assert_ne!(unsafe { libc::killpg(pgid, 0) }, 0, "no process of the group is left");
    }

    #[test]
    fn a_game_that_closes_on_sigterm_is_not_killed_and_a_running_one_is_left_alone() {
        let flag = AtomicBool::new(false);
        let mut child = Command::new("sleep").arg("30").process_group(0).spawn().unwrap();
        flag.store(true, Ordering::SeqCst);
        let t0 = Instant::now();
        let st = wait_or_stop(&mut child, &flag, Duration::from_secs(3)).unwrap();
        assert!(t0.elapsed() < Duration::from_secs(2), "it left at once, no waiting out the grace");
        assert_eq!(std::os::unix::process::ExitStatusExt::signal(&st), Some(libc::SIGTERM));
        // no stop asked: the exit status comes as it is
        let mut quick = Command::new("sh").args(["-c", "exit 3"]).process_group(0).spawn().unwrap();
        assert_eq!(wait_or_stop(&mut quick, &AtomicBool::new(false), Duration::from_secs(3)).unwrap().code(), Some(3));
    }

    #[test]
    fn the_environment_is_card_then_fixes_then_the_persons_own() {
        let mut g = Game::new("T", Kind::Native);
        g.fixes.insert("PROTON_USE_WINED3D".into(), "1".into());
        g.env.insert("PROTON_USE_WINED3D".into(), "0".into());
        g.env.insert("MANGOHUD".into(), "1".into());
        let r = neri_gpu::Report::default();
        let mut e = env_for(&g, &r, None);
        e.sort();
        assert_eq!(e, vec![("MANGOHUD".to_string(), "1".to_string()), ("PROTON_USE_WINED3D".to_string(), "0".to_string())], "the person's setting beats a remembered fix");
        // a dedicated card that is not there adds nothing
        g.gpu = "discrete".into();
        assert_eq!(env_for(&g, &r, None).len(), 2);
    }

    #[test]
    fn a_game_that_dies_with_a_known_cause_is_started_again_with_the_fix() {
        let d = tmp("neri-game-retry");
        let log = d.join("g.log");
        // fails unless the OpenGL backend is asked for, and says why the way DXVK does
        let script = r#"if [ "$PROTON_USE_WINED3D" = 1 ]; then echo started; exit 0; fi; echo "DXVK: Failed to create D3D11 device" >&2; exit 1"#;
        let o = run_with_retry(&sh(script), &[], None, &log, Duration::from_secs(30), 2).unwrap();
        assert_eq!((o.code, o.attempts), (Some(0), 2));
        assert_eq!(o.added, vec![("PROTON_USE_WINED3D".to_string(), "1".to_string())], "this is what the caller keeps in the game's file");
        assert!(o.findings.is_empty(), "the last run was clean");
        let text = std::fs::read_to_string(&log).unwrap();
        assert!(text.contains("Failed to create D3D11 device") && text.contains("started"), "both attempts are in the log: {text}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn each_start_has_its_own_log_and_the_last_outcome_is_kept_apart() {
        let d = tmp("neri-game-last");
        let log = d.join("g.log");
        let bad = r#"echo "DXVK: Failed to create D3D11 device" >&2; exit 1"#;
        let o = run_with_retry(&sh(bad), &[], None, &log, Duration::from_secs(30), 0).unwrap();
        Last::from_outcome(&o).write(&log);
        let l = Last::read(&log).unwrap();
        assert_eq!((l.code, l.findings.as_slice()), (Some(1), &["d3d11-device".to_string()][..]));
        // the next start works: its log has no trace of the old failure, and the old one is kept as .1
        let o = run_with_retry(&sh("echo fine; exit 0"), &[], None, &log, Duration::from_secs(30), 0).unwrap();
        Last::from_outcome(&o).write(&log);
        let l = Last::read(&log).unwrap();
        assert_eq!((l.code, l.findings.len()), (Some(0), 0), "a game that worked is not marked as failing");
        assert!(!std::fs::read_to_string(&log).unwrap().contains("Failed to create"), "the new log is clean");
        assert!(std::fs::read_to_string(log.with_extension("log.1")).unwrap().contains("Failed to create"), "the old one is kept");
        // a signal is not a number
        Last { code: None, findings: vec!["killed".into()], at: 5 }.write(&log);
        assert_eq!(Last::read(&log).unwrap().code, None);
        assert!(Last::read(&d.join("never.log")).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_failure_with_no_fix_or_a_fix_already_tried_is_not_retried_forever() {
        let d = tmp("neri-game-noretry");
        // advice only: one attempt
        let o = run_with_retry(&sh(r#"echo "err:module:import_dll Library X.dll (which is needed by y) not found" >&2; exit 1"#), &[], None, &d.join("a.log"), Duration::from_secs(30), 2).unwrap();
        assert_eq!((o.attempts, o.code), (1, Some(1)));
        assert_eq!(o.findings[0].id, "missing-dll");
        // a fix that does not help: tried once, then given up (not a loop)
        let o = run_with_retry(&sh(r#"echo "DXVK: Failed to create D3D11 device" >&2; exit 1"#), &[], None, &d.join("b.log"), Duration::from_secs(30), 5).unwrap();
        assert_eq!(o.attempts, 2, "the first start and one with the variable");
        assert_eq!(o.findings[0].id, "d3d11-device");
        // a clean exit is never retried; a game that lived longer than `quick` is not retried either
        let o = run_with_retry(&sh("exit 0"), &[], None, &d.join("c.log"), Duration::from_secs(30), 2).unwrap();
        assert_eq!(o.attempts, 1);
        let o = run_with_retry(&sh(r#"sleep 0.3; echo "DXVK: Failed to create D3D11 device" >&2; exit 1"#), &[], None, &d.join("d.log"), Duration::from_millis(100), 2).unwrap();
        assert_eq!(o.attempts, 1, "it ran longer than the quick window: a crash in the middle of play is not a start failure");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_command_of_each_kind_and_why_one_cannot_start() {
        let h = tmp("neri-game-cmd");
        let have = |_: &str| true;
        let none = |_: &str| false;
        let mut steam = Game::new("Portal 2", Kind::Steam);
        steam.appid = Some(620);
        assert_eq!(command_for(&steam, &h, &have).unwrap().0, ["steam", "steam://rungameid/620"]);
        assert!(command_for(&steam, &h, &none).is_err());
        let mut nat = Game::new("Dik", Kind::Native);
        assert!(command_for(&nat, &h, &have).is_err(), "no program");
        nat.exe = Some("/g/run.sh".into());
        assert_eq!(command_for(&nat, &h, &have).unwrap().0, ["/g/run.sh"]);
        let mut win = Game::new("Win Game", Kind::Windows);
        win.exe = Some("/g/game.exe".into());
        assert!(command_for(&win, &h, &none).unwrap_err().contains("umu"));
        assert!(command_for(&win, &h, &have).unwrap_err().contains("runner"), "umu is never left to download a runner on its own");
        // with a runner on disk it works, in a prefix of the game's own
        let rd = h.join(".local/share/neri/runners/GE-Proton10-4");
        std::fs::create_dir_all(&rd).unwrap();
        std::fs::write(rd.join("proton"), "").unwrap();
        let (argv, env) = command_for(&win, &h, &have).unwrap();
        assert_eq!(argv, ["umu-run", "/g/game.exe"]);
        assert!(env.iter().any(|(k, v)| k == "WINEPREFIX" && v.ends_with(&format!("prefixes/{}", slug("Win Game")))));
        assert!(env.iter().any(|(k, v)| k == "PROTONPATH" && v.ends_with("GE-Proton10-4")));
        assert!(env.contains(&("GAMEID".to_string(), "umu-0".to_string())));
        // a runner named in the game's file that is not there is an error, not a silent other one
        win.runner = "GE-Proton9-1".into();
        assert!(command_for(&win, &h, &have).is_err());
        let _ = std::fs::remove_dir_all(&h);
    }

    #[test]
    fn installers_and_downloads_are_told_from_programs_you_keep() {
        let h = Path::new("/home/me");
        for yes in ["/x/Setup.exe", "/x/game_installer.exe", "/x/INSTALL-me.EXE", "/x/a.msi", "/home/me/Downloads/tool.exe", "/home/me/Downloads/sub/tool.exe"] {
            assert!(looks_like_installer(Path::new(yes), h), "{yes}");
        }
        for no in ["/home/me/Games/BeingADIK/BeingADIK.exe", "/home/me/Documents/tool.exe", "/home/me/Downloads2/x.exe"] {
            assert!(!looks_like_installer(Path::new(no), h), "{no}");
        }
    }

    #[test]
    fn the_desktop_file_opens_windows_programs_with_neri_game() {
        let d = desktop_file();
        assert!(d.contains("Exec=neri-game open %f"));
        assert!(!d.contains("NoDisplay"), "the file manager looks for the default among the programs it lists: a hidden one is never found and it asks «open with»");
        assert!(d.contains("application/x-ms-dos-executable;") && d.contains("application/vnd.microsoft.portable-executable;"));
        assert!(d.lines().all(|l| l.is_empty() || l.starts_with('[') || l.contains('=')), "a well-formed file");
    }

    #[test]
    fn the_newest_runner_wins_by_number() {
        let h = tmp("neri-game-runner");
        for n in ["GE-Proton9-27", "GE-Proton10-4", "GE-Proton10-10"] {
            let d = h.join(".local/share/Steam/compatibilitytools.d").join(n);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("proton"), "").unwrap();
        }
        assert!(find_runner(&h, "").unwrap().ends_with("GE-Proton10-10"));
        assert!(find_runner(&h, "GE-Proton9-27").unwrap().ends_with("GE-Proton9-27"));
        assert!(find_runner(&h, "nope").is_none());
        let _ = std::fs::remove_dir_all(&h);
    }
}

#[cfg(test)]
mod default_tests {
    use super::*;

    #[test]
    fn a_default_of_ours_under_any_of_our_names_is_replaced_and_a_foreign_one_is_not() {
        assert!(is_ours_or_stale(""));
        assert!(is_ours_or_stale("neri-game-exe.desktop"));
        assert!(is_ours_or_stale("nemo-game-exe.desktop\n"), "the Nemo-era name (its Exec is a program that is gone)");
        assert!(is_ours_or_stale("yami-game-exe.desktop"));
        assert!(!is_ours_or_stale("wine.desktop"), "a program the person chose stays");
        assert!(!is_ours_or_stale("org.winehq.Wine.desktop"));
    }

    #[test]
    fn the_desktop_file_runs_the_program_that_exists() {
        let d = desktop_file();
        assert!(d.contains("Exec=neri-game open %f"), "{d}");
        assert!(!d.contains("nemo-game"));
        // every type ends with one ';' and the list does not end with an empty entry (desktop-file-validate: «"" is an invalid MIME type»)
        let line = d.lines().find(|l| l.starts_with("MimeType=")).unwrap();
        assert!(line.ends_with(';') && !line.ends_with(";;"), "{line}");
    }
}
