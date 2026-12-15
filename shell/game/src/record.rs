// Recording (GX6a): the backend is chosen by what is installed. gpu-screen-recorder can keep the last minute in memory (an instant replay: one key
// saves it, nothing is written until then); wf-recorder can only record from the start to a stop. The state is one file in the runtime folder, and the
// same file the shell reads to show the red dot of a recording. A recording of the screen is a recording of whatever is on it: starting one is
// always the person's own act, and the shell shows the dot for as long as it runs.

use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    /// a plain recording with gpu-screen-recorder (pause works, there is no replay to save)
    GpuScreenRecorder,
    /// gpu-screen-recorder in replay mode (`-r`): save works, pause does not (its manual: SIGUSR2 is "not for streaming/replay")
    GsrReplay,
    WfRecorder,
}

pub fn detect(on_path: &dyn Fn(&str) -> bool) -> Option<Backend> {
    if on_path("gpu-screen-recorder") {
        Some(Backend::GpuScreenRecorder)
    } else if on_path("wf-recorder") {
        Some(Backend::WfRecorder)
    } else {
        None
    }
}

/// what is shown: `portal` asks the person which screen or window through the desktop's own picker; `screen` is the whole screen
pub fn start_argv(b: Backend, dir: &Path, replay_secs: u32, source: &str, stamp: &str) -> Vec<String> {
    let d = dir.to_string_lossy().to_string();
    match b {
        Backend::GpuScreenRecorder | Backend::GsrReplay => {
            let src = if source == "screen" { "screen" } else { "portal" };
            let mut v: Vec<String> = ["gpu-screen-recorder", "-w", src, "-f", "60", "-a", "default_output", "-c", "mp4"].iter().map(|s| s.to_string()).collect();
            if replay_secs > 0 {
                v.extend(["-r".into(), replay_secs.to_string()]);
            }
            v.extend(["-o".into(), if replay_secs > 0 { d } else { format!("{d}/{stamp}.mp4") }]);
            v
        }
        Backend::WfRecorder => vec!["wf-recorder".into(), "-f".into(), format!("{d}/{stamp}.mp4")],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    /// write the last seconds to a file (instant replay)
    Save,
    /// pause or resume
    Pause,
    Stop,
}

/// the signal gpu-screen-recorder takes for each; None where the backend cannot (wf-recorder has no replay and no pause)
/// (from the manual of gpu-screen-recorder 6.2: SIGINT stops, SIGUSR1 saves the replay, SIGUSR2 pauses a recording)
pub fn signal_for(b: Backend, op: Op) -> Option<i32> {
    match (b, op) {
        (Backend::GsrReplay, Op::Save) => Some(libc::SIGUSR1),
        (Backend::GpuScreenRecorder, Op::Pause) => Some(libc::SIGUSR2),
        (_, Op::Stop) => Some(libc::SIGINT),
        _ => None,
    }
}

/// the state: "pid backend dir" in the runtime folder
pub fn state_file(runtime: &Path) -> PathBuf {
    runtime.join("neri-game-record")
}

pub fn parse_state(t: &str) -> Option<(i32, Backend, String)> {
    let mut it = t.split_whitespace();
    let pid: i32 = it.next()?.parse().ok()?;
    let b = match it.next()? {
        "gsr" => Backend::GpuScreenRecorder,
        "gsr-replay" => Backend::GsrReplay,
        "wf" => Backend::WfRecorder,
        _ => return None,
    };
    Some((pid, b, it.collect::<Vec<_>>().join(" ")))
}

pub fn alive(pid: i32) -> bool {
    // SAFETY: signal 0 only asks whether the process exists
    pid > 1 && unsafe { libc::kill(pid, 0) } == 0
}

/// send `op` to the running recorder; Err: a sentence (nothing running, or the backend cannot do it)
pub fn send(runtime: &Path, op: Op) -> Result<(), String> {
    let t = std::fs::read_to_string(state_file(runtime)).map_err(|_| "no recording is running".to_string())?;
    let (pid, b, _) = parse_state(&t).ok_or("the recording state is not readable")?;
    if !alive(pid) {
        let _ = std::fs::remove_file(state_file(runtime));
        return Err("no recording is running".into());
    }
    let sig = signal_for(b, op).ok_or_else(|| match (b, op) {
        (Backend::GpuScreenRecorder, Op::Save) => "this is a plain recording, not a replay: nothing to save (neri-game record stop writes it)".to_string(),
        (Backend::WfRecorder, Op::Save) => "this recorder keeps no replay: start it with gpu-screen-recorder installed".to_string(),
        (Backend::GsrReplay, Op::Pause) => "a replay buffer cannot be paused (stop it instead)".to_string(),
        _ => "this recorder cannot pause".to_string(),
    })?;
    // SAFETY: a signal to a process we started and just checked
    if unsafe { libc::kill(pid, sig) } != 0 {
        return Err("the recorder did not take the signal".into());
    }
    if op == Op::Stop {
        let _ = std::fs::remove_file(state_file(runtime));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    #[test]
    fn the_backend_is_the_better_one_installed() {
        assert_eq!(detect(&|_| true), Some(Backend::GpuScreenRecorder));
        assert_eq!(detect(&|p| p == "wf-recorder"), Some(Backend::WfRecorder));
        assert_eq!(detect(&|_| false), None);
    }

    #[test]
    fn the_command_lines_for_a_replay_a_plain_recording_and_the_other_backend() {
        let d = Path::new("/v");
        let r = start_argv(Backend::GpuScreenRecorder, d, 60, "portal", "t").join(" ");
        assert_eq!(r, "gpu-screen-recorder -w portal -f 60 -a default_output -c mp4 -r 60 -o /v", "a replay buffer writes into a folder");
        let p = start_argv(Backend::GpuScreenRecorder, d, 0, "screen", "2026-12-02").join(" ");
        assert!(p.ends_with("-o /v/2026-12-02.mp4") && !p.contains("-r "), "{p}");
        assert!(start_argv(Backend::GpuScreenRecorder, d, 0, "anything-else", "t").contains(&"portal".to_string()), "an unknown source is the portal: the person picks");
        assert_eq!(start_argv(Backend::WfRecorder, d, 60, "portal", "t"), ["wf-recorder", "-f", "/v/t.mp4"], "no replay on wf-recorder");
    }

    #[test]
    fn what_each_backend_can_do_is_said() {
        assert_eq!(signal_for(Backend::GsrReplay, Op::Save), Some(libc::SIGUSR1));
        assert_eq!(signal_for(Backend::GsrReplay, Op::Pause), None, "the manual: pause is not for replay");
        assert_eq!(signal_for(Backend::GpuScreenRecorder, Op::Pause), Some(libc::SIGUSR2));
        assert_eq!(signal_for(Backend::GpuScreenRecorder, Op::Save), None, "a plain recording has no replay to save");
        assert_eq!(signal_for(Backend::WfRecorder, Op::Save), None);
        assert_eq!(signal_for(Backend::WfRecorder, Op::Pause), None);
        assert_eq!(signal_for(Backend::WfRecorder, Op::Stop), Some(libc::SIGINT));
        assert_eq!(parse_state("123 gsr /home/me/Videos"), Some((123, Backend::GpuScreenRecorder, "/home/me/Videos".into())));
        assert_eq!(parse_state("123 gsr-replay /v").map(|x| x.1), Some(Backend::GsrReplay));
        assert_eq!(parse_state("123 wf /a b"), Some((123, Backend::WfRecorder, "/a b".into())));
        assert!(parse_state("x gsr").is_none() && parse_state("1 other /d").is_none() && parse_state("").is_none());
    }

    #[test]
    fn save_pause_and_stop_reach_a_running_recorder_and_nothing_running_is_said() {
        let rt = neri_px::paths::private_tmp("neri-rec").unwrap();
        assert_eq!(send(&rt, Op::Save).unwrap_err(), "no recording is running");
        // a stand-in for the recorder: it notes each signal it gets in a file
        let mark = rt.join("got");
        let script = format!("trap 'echo save >> {m}' USR1; trap 'echo pause >> {m}' USR2; trap 'echo stop >> {m}; exit 0' INT; while :; do sleep 0.05; done", m = mark.display());
        // a shell cannot trap a signal that was ignored when it started, and a test run from a background job or `nohup` inherits SIGINT
        // as ignored (the stand-in would then never stop and `wait()` below would hang for ever): start it with the default action
        let mut cmd = Command::new("sh");
        cmd.args(["-c", &script]).stdin(Stdio::null());
        {
            use std::os::unix::process::CommandExt;
            // SAFETY: between fork and exec only signal() is called
            unsafe {
                cmd.pre_exec(|| {
                    libc::signal(libc::SIGINT, libc::SIG_DFL);
                    Ok(())
                })
            };
        }
        let mut child = cmd.spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        std::fs::write(state_file(&rt), format!("{} gsr-replay /v", child.id())).unwrap();
        send(&rt, Op::Save).unwrap();
        // pause is for plain recordings: the replay buffer says no, and nothing is sent
        assert!(send(&rt, Op::Pause).unwrap_err().contains("replay buffer cannot be paused"));
        std::fs::write(state_file(&rt), format!("{} gsr /v", child.id())).unwrap();
        send(&rt, Op::Pause).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        send(&rt, Op::Stop).unwrap();
        let _ = child.wait();
        let got = std::fs::read_to_string(&mark).unwrap_or_default();
        assert_eq!(got.lines().collect::<Vec<_>>(), ["save", "pause", "stop"], "each signal reached it, in order");
        assert!(!state_file(&rt).exists(), "stop clears the state");
        // a recorder that cannot do it says so without sending anything
        let mut c2 = Command::new("sleep").arg("5").spawn().unwrap();
        std::fs::write(state_file(&rt), format!("{} wf /v", c2.id())).unwrap();
        assert!(send(&rt, Op::Save).unwrap_err().contains("no replay"));
        assert!(send(&rt, Op::Pause).unwrap_err().contains("cannot pause"));
        let _ = c2.kill();
        let _ = c2.wait();
        // a state file for a process that is gone is cleaned up
        std::fs::write(state_file(&rt), "999999 gsr /v").unwrap();
        assert!(send(&rt, Op::Save).is_err() && !state_file(&rt).exists());
        let _ = std::fs::remove_dir_all(&rt);
    }
}
