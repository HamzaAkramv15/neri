//! Progress of a running update, as a small file the page reads: the updater writes it while it works, the shell shows a bar. Pure helpers are
//! tested; the file lives in the state folder (`updates-progress.json`) and is ignored when it is older than two minutes (a crashed updater must
//! not leave a bar standing).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Progress {
    /// "apps", "system", "done" or "failed"
    pub phase: String,
    /// 0..=100 over the whole job
    pub percent: u8,
    /// what is happening, in English (the shell translates the phase, not this text)
    pub text: String,
    pub at: u64,
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn path() -> PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state"));
    base.join("neri/updates-progress.json")
}

pub fn write(phase: &str, percent: u8, text: &str) {
    let p = Progress { phase: phase.into(), percent: percent.min(100), text: text.into(), at: now() };
    let path = path();
    if let Some(d) = path.parent() {
        if let Err(e) = std::fs::create_dir_all(d) {
            eprintln!("neri-updates: could not create {}: {e}", d.display());
            return;
        }
    }
    let tmp = path.with_extension("json.new");
    let ok = std::fs::write(&tmp, serde_json::to_string(&p).unwrap_or_default()).and_then(|_| std::fs::rename(&tmp, &path));
    if let Err(e) = ok {
        eprintln!("neri-updates: could not write the progress: {e}");
    }
}

/// the last progress, unless it is stale
pub fn read() -> Option<Progress> {
    let p: Progress = serde_json::from_str(&std::fs::read_to_string(path()).ok()?).ok()?;
    (now().saturating_sub(p.at) <= 120).then_some(p)
}

pub fn clear() {
    let _ = std::fs::remove_file(path()); // ignore-ok: nothing to clear is fine
}

/// Flatpak prints «Updating 2/5…» (or «Installing 2/5…») for each ref: (current, total)
pub fn flatpak_step(line: &str) -> Option<(u32, u32)> {
    let l = line.trim();
    if !(l.starts_with("Updating") || l.starts_with("Installing")) {
        return None;
    }
    let frac = l.split_whitespace().find(|w| w.contains('/') && w.chars().next().is_some_and(|c| c.is_ascii_digit()))?;
    let (a, b) = frac.trim_end_matches(['…', '.']).split_once('/')?;
    let (a, b) = (a.parse::<u32>().ok()?, b.parse::<u32>().ok()?);
    (b > 0 && a <= b).then_some((a, b))
}

/// a stage's own percent mapped into its share [from, to] of the whole job
pub fn within(from: u8, to: u8, inner: u32) -> u8 {
    let (f, t) = (from as u32, to.max(from) as u32);
    (f + (t - f) * inner.min(100) / 100) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flatpak_progress_lines_are_read() {
        assert_eq!(flatpak_step("Updating 2/5…"), Some((2, 5)));
        assert_eq!(flatpak_step("  Installing 1/1…"), Some((1, 1)));
        assert_eq!(flatpak_step("Updating app/org.gnome.Calculator/x86_64/stable"), None, "a ref name is not a step");
        assert_eq!(flatpak_step("Nothing to do."), None);
        assert_eq!(flatpak_step("Updating 7/5…"), None, "more done than total is not believed");
        assert_eq!(flatpak_step("Updating 0/0…"), None);
    }

    #[test]
    fn a_stage_is_mapped_into_its_share_of_the_whole_job() {
        assert_eq!(within(0, 40, 0), 0);
        assert_eq!(within(0, 40, 50), 20);
        assert_eq!(within(40, 100, 100), 100);
        assert_eq!(within(40, 100, 150), 100, "never past the end of the stage");
        assert_eq!(within(10, 5, 50), 10, "a backwards range cannot go back");
    }

    #[test]
    fn the_progress_file_round_trips_and_stale_ones_are_ignored() {
        let d = std::env::temp_dir().join(format!("neri-progress-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::env::set_var("XDG_STATE_HOME", &d);
        write("apps", 42, "Updating 2/5");
        let p = read().expect("fresh");
        assert_eq!((p.phase.as_str(), p.percent), ("apps", 42));
        let old = Progress { at: now() - 500, ..p };
        std::fs::write(path(), serde_json::to_string(&old).unwrap()).unwrap();
        assert!(read().is_none(), "older than two minutes: no bar");
        write("system", 250, "x");
        assert_eq!(read().unwrap().percent, 100, "capped");
        clear();
        assert!(read().is_none());
        std::fs::remove_dir_all(&d).ok();
    }
}
