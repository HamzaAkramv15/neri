// A log of the shell's own panics, and the safe mode that follows repeated ones. A crash that leaves a report is the cheap case:
// Rust prints a message, the shell dies, niri restarts it. If it does that three times in ten minutes the cause is probably something
// the person added (a script, a widget), so the next start leaves their scripts out and says so, and the desktop stays usable.
// (A crash by signal leaves no line here: `neri health` also asks coredumpctl.)
// i18n: none (log lines are for developers)

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

static SAFE: AtomicBool = AtomicBool::new(false);

pub fn path() -> PathBuf {
    crate::config::state_dir().join("crashes.log")
}

/// the shell started in safe mode: the person's scripts are left out until a start that is not preceded by crashes
pub fn safe() -> bool {
    SAFE.load(Ordering::Relaxed)
}

/// how many panics lie within `window` seconds before `now` (a line is `<unix time>\t<message>`)
pub fn recent(log: &str, now: u64, window: u64) -> u32 {
    log.lines().filter_map(|l| l.split('\t').next()?.parse::<u64>().ok()).filter(|t| *t <= now && now - *t <= window).count() as u32
}

/// exits that were not clean, from the log niri's start loop keeps (`<unix time> <status>` per line; 0 is a quit by the person)
pub fn recent_exits(log: &str, now: u64, window: u64) -> u32 {
    log.lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let t: u64 = it.next()?.parse().ok()?;
            let rc: i32 = it.next()?.parse().ok()?;
            // 143 is SIGTERM: somebody asked the shell to stop (a logout, a restart); that is not a crash
            (rc != 0 && rc != 143 && t <= now && now - t <= window).then_some(())
        })
        .count() as u32
}

pub fn exits_path() -> PathBuf {
    crate::config::state_dir().join("shell-exits.log")
}

/// panics and bad exits in `window` seconds: a panic usually ends in an exit too, so the larger of the two, not their sum
pub fn crashes_within(window: u64) -> u32 {
    let n = now();
    let p = recent(&std::fs::read_to_string(path()).unwrap_or_default(), n, window);
    let e = recent_exits(&std::fs::read_to_string(exits_path()).unwrap_or_default(), n, window);
    p.max(e)
}

/// a marker the running shell keeps while it is in safe mode, so a command line (`neri health`) can see it too
pub fn marker_path() -> PathBuf {
    crate::config::state_dir().join("safe-mode")
}

/// is the running shell in safe mode? (for processes other than the shell)
pub fn safe_marker() -> bool {
    marker_path().exists()
}

pub const LIMIT: u32 = 3;
pub const WINDOW: u64 = 600;

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// at the start of the shell: look at the log, decide on safe mode, and keep writing panics to it from now on
pub fn start() {
    if crashes_within(WINDOW) >= LIMIT {
        SAFE.store(true, Ordering::Relaxed);
        crate::config::mkdirs(marker_path().parent().unwrap_or(std::path::Path::new(".")));
        let _ = std::fs::write(marker_path(), now().to_string()); // ignore-ok: the crash log must never fail loudly: it is what tells about failures
        eprintln!("neri: the shell panicked {LIMIT} times in the last {} minutes: starting in safe mode (your scripts are left out)", WINDOW / 60);
    }
    if !safe() {
        crate::config::rm_file(marker_path());
    }
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = info.to_string().replace(['\n', '\t'], " ");
        let mut log = std::fs::read_to_string(path()).unwrap_or_default();
        log.push_str(&format!("{}\t{}\n", now(), msg.chars().take(300).collect::<String>()));
        // keep it short: the last 100 lines
        let keep: Vec<&str> = log.lines().collect();
        let tail = keep[keep.len().saturating_sub(100)..].join("\n") + "\n";
        crate::config::mkdirs(path().parent().unwrap_or(std::path::Path::new(".")));
        let _ = std::fs::write(path(), tail); // ignore-ok: the crash log must never fail loudly: it is what tells about failures
        prev(info);
    }));
}

/// panics recorded in the last day
pub fn last_day() -> u32 {
    crashes_within(86400)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_panics_in_ten_minutes_are_a_loop() {
        let log = "1000\tboom\n1100\tboom\n1200\tboom\n";
        assert_eq!(recent(log, 1300, WINDOW), 3);
        assert!(recent(log, 1300, WINDOW) >= LIMIT);
    }

    #[test]
    fn only_bad_exits_count_and_a_quit_does_not() {
        let log = "1000 0\n1100 137\n1200 101\n1250 1\n";
        assert_eq!(recent_exits(log, 1300, WINDOW), 3, "a kill (137), a panic exit (101) and a failure (1); the quit (0) is not a crash");
        assert_eq!(recent_exits("junk\n1000 x\n", 1300, WINDOW), 0);
        assert_eq!(recent_exits("1000 143\n1001 143\n1002 143\n", 1300, WINDOW), 0, "being asked to stop is not a crash");
        assert_eq!(recent_exits("100 9\n", 5000, WINDOW), 0, "old");
    }

    #[test]
    fn old_panics_and_garbage_do_not_count() {
        let log = "100\told\nnot a time\tx\n\n5000\trecent\n";
        assert_eq!(recent(log, 5200, WINDOW), 1);
        assert_eq!(recent("", 5200, WINDOW), 0);
        assert_eq!(recent("9999999999\tfuture\n", 5200, WINDOW), 0, "a line from the future is not a crash");
    }
}
