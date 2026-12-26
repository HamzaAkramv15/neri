// Play time and the last start of the games Neri starts itself (a Windows program, a Linux program, a wrapped one): Steam, Heroic, Lutris
// and Bottles keep their own figures, these games had none. One small file in Neri's own folder, written whole by a rename; a broken or
// missing file is "nothing played yet".

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Played {
    /// unix seconds of the last start
    pub last: i64,
    /// seconds played, all runs together
    pub secs: u64,
}

pub fn file(home: &Path) -> PathBuf {
    crate::registry::dir(home).join("playtime.json")
}

pub fn load(home: &Path) -> BTreeMap<String, Played> {
    std::fs::read(file(home)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// adds one run of `secs` seconds that began at `started` (unix seconds); a run under five seconds (a game that did not start) counts for nothing
pub fn add(home: &Path, id: &str, started: i64, secs: u64) -> std::io::Result<()> {
    if secs < 5 || id.is_empty() {
        return Ok(());
    }
    let mut all = load(home);
    let p = all.entry(id.to_string()).or_default();
    p.last = p.last.max(started);
    p.secs += secs;
    let path = file(home);
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec(&all).unwrap_or_default())?;
    std::fs::rename(&tmp, &path)
}

/// runs `run` (the game) and keeps its play time: `clock` gives unix seconds (a fake one in tests); what `run` returns passes through
pub fn timed<T>(home: &Path, id: &str, clock: &dyn Fn() -> i64, run: impl FnOnce() -> T) -> T {
    let began = clock();
    let out = run();
    let secs = (clock() - began).max(0) as u64;
    if let Err(e) = add(home, id, began, secs) {
        eprintln!("neri-game: could not keep the play time: {e}");
    }
    out
}

/// the figures of the library entry: (last start, minutes), none when never played
pub fn figures(all: &BTreeMap<String, Played>, id: &str) -> (Option<i64>, Option<u32>) {
    match all.get(id) {
        Some(p) => (Some(p.last).filter(|t| *t > 0), Some(((p.secs + 30) / 60) as u32)),
        None => (None, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("neri-playlog-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d); // ignore-ok: a scratch folder of the test
        d
    }

    #[test]
    fn runs_add_up_and_a_failed_start_counts_for_nothing() {
        let h = tmp("add");
        add(&h, "a", 1000, 3).unwrap();
        assert!(load(&h).is_empty(), "three seconds is not a run");
        add(&h, "a", 1000, 600).unwrap();
        add(&h, "a", 5000, 90).unwrap();
        let all = load(&h);
        assert_eq!(all["a"], Played { last: 5000, secs: 690 });
        assert_eq!(figures(&all, "a"), (Some(5000), Some(12)), "690 s is 11.5 minutes, shown as 12");
        assert_eq!(figures(&all, "zz"), (None, None));
        let _ = std::fs::remove_dir_all(&h); // ignore-ok: a scratch folder of the test
    }

    // a fake runner and a fake clock: no game, no waiting
    #[test]
    fn a_run_is_timed_by_the_clock_and_its_result_passes_through() {
        let h = tmp("timed");
        let t = std::cell::Cell::new(1000);
        let clock = || t.get();
        let r = timed(&h, "g", &clock, || {
            t.set(1000 + 125);
            "ran"
        });
        assert_eq!(r, "ran");
        assert_eq!(load(&h)["g"], Played { last: 1000, secs: 125 });
        // a game that did not start (two seconds) and a clock that went back leave nothing
        timed(&h, "h", &clock, || t.set(1127));
        timed(&h, "i", &clock, || t.set(100));
        assert!(!load(&h).contains_key("h") && !load(&h).contains_key("i"));
        let _ = std::fs::remove_dir_all(&h); // ignore-ok: a scratch folder of the test
    }

    #[test]
    fn a_broken_file_is_nothing_played() {
        let h = tmp("broken");
        std::fs::create_dir_all(crate::registry::dir(&h)).unwrap();
        std::fs::write(file(&h), b"{not json").unwrap();
        assert!(load(&h).is_empty());
        add(&h, "b", 10, 100).unwrap();
        assert_eq!(load(&h)["b"].secs, 100);
        let _ = std::fs::remove_dir_all(&h); // ignore-ok: a scratch folder of the test
    }
}
