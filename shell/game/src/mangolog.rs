// The frame rate of a running game, read from the log MangoHud writes (read-only). When a game's in-game stats are on, neri-game starts MangoHud
// with `output_folder` in the runtime folder (tmpfs, nothing reaches the disk), `autostart_log=1` and a log interval of half a second; this module
// reads the newest log back. The log is a CSV: a few lines about the machine (os, cpu, gpu...), then a header row holding the columns (`fps`,
// `frametime`, ...: the columns are found by name, since the order differs between MangoHud versions) and one row per sample. With
// `log_versioning` there are more header lines before it; the reader looks for the header row, not for a line number.
// Source of the format: MangoHud's README (Logging) and the sample MangoHud.conf (output_folder, autostart_log, log_interval).

use std::path::{Path, PathBuf};

/// what the last seconds of a game's log say
#[derive(Clone, Debug, PartialEq)]
pub struct Fps {
    /// the newest sample
    pub now: f32,
    /// the average over the samples read (the tail of the log)
    pub avg: f32,
    /// the frame rate the slowest 1% of the samples fell to
    pub low1: f32,
    pub samples: usize,
}

/// the folder the logs of one game go to
pub fn dir_for(runtime: &Path, id: &str) -> PathBuf {
    runtime.join("neri-mangohud").join(id)
}

/// the samples (fps column) of a log's text, newest last; None when there is no header row with an `fps` column
pub fn samples(text: &str) -> Option<Vec<f32>> {
    let mut col = None;
    let mut out = vec![];
    for l in text.lines() {
        let cells: Vec<&str> = l.split(',').map(str::trim).collect();
        match col {
            None => {
                if let Some(i) = cells.iter().position(|c| c.eq_ignore_ascii_case("fps")) {
                    // the header row holds a frametime column too: a row of the machine's description does not
                    if cells.iter().any(|c| c.eq_ignore_ascii_case("frametime")) {
                        col = Some(i);
                    }
                }
            }
            Some(i) => {
                if let Some(v) = cells.get(i).and_then(|c| c.parse::<f32>().ok()).filter(|v| v.is_finite() && *v >= 0.0) {
                    out.push(v);
                }
            }
        }
    }
    col.map(|_| out)
}

/// the figures of the last `tail` samples
pub fn summarise(all: &[f32], tail: usize) -> Option<Fps> {
    let v = &all[all.len().saturating_sub(tail)..];
    if v.is_empty() {
        return None;
    }
    let avg = v.iter().sum::<f32>() / v.len() as f32;
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let k = ((s.len() as f32 * 0.01).ceil() as usize).clamp(1, s.len());
    let low1 = s[..k].iter().sum::<f32>() / k as f32;
    Some(Fps { now: *v.last()?, avg, low1, samples: v.len() })
}

/// the newest log under the runtime folder that was written to in the last `fresh` seconds (a game that ended leaves a log that is not a reading),
/// as (game id, path)
pub fn newest(runtime: &Path, fresh: u64) -> Option<(String, PathBuf)> {
    let root = runtime.join("neri-mangohud");
    let now = std::time::SystemTime::now();
    let mut best: Option<(std::time::SystemTime, String, PathBuf)> = None;
    for g in std::fs::read_dir(&root).ok()?.flatten() {
        let Ok(rd) = std::fs::read_dir(g.path()) else { continue };
        for f in rd.flatten() {
            let p = f.path();
            if p.extension().is_none_or(|e| e != "csv") || p.file_name().is_some_and(|n| n.to_string_lossy().contains("summary")) {
                continue;
            }
            let Some(m) = f.metadata().ok().and_then(|m| m.modified().ok()) else { continue };
            if now.duration_since(m).map_or(false, |d| d.as_secs() > fresh) {
                continue;
            }
            if best.as_ref().is_none_or(|b| m > b.0) {
                best = Some((m, g.file_name().to_string_lossy().to_string(), p));
            }
        }
    }
    best.map(|(_, id, p)| (id, p))
}

/// read only the end of a log (a long session writes a long file)
pub fn read_tail(path: &Path, bytes: u64) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let start = len.saturating_sub(bytes);
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut b = vec![];
    f.take(bytes).read_to_end(&mut b).ok()?;
    let mut t = String::from_utf8_lossy(&b).to_string();
    if start > 0 {
        // the first line is cut in the middle
        t = t.split_once('\n').map(|x| x.1.to_string()).unwrap_or_default();
    }
    Some(t)
}

/// the reading for the Games hub: (game id, figures) of a game whose log is being written now
pub fn current(runtime: &Path) -> Option<(String, Fps)> {
    let (id, p) = newest(runtime, 10)?;
    // the header row is at the top of the file: a long log is read as its head (for the header) plus its tail
    let head = read_tail_head(&p)?;
    let tail = read_tail(&p, 16 * 1024)?;
    let text = if tail.contains("fps") && tail.lines().next().is_some_and(|l| l.split(',').any(|c| c.trim().eq_ignore_ascii_case("fps"))) { tail } else { format!("{head}\n{tail}") };
    let s = samples(&text)?;
    Some((id, summarise(&s, 120)?))
}

fn read_tail_head(path: &Path) -> Option<String> {
    use std::io::Read;
    let mut b = vec![];
    std::fs::File::open(path).ok()?.take(4096).read_to_end(&mut b).ok()?;
    let t = String::from_utf8_lossy(&b).to_string();
    // the header block only: up to and including the row with the columns
    let mut keep = vec![];
    for l in t.lines() {
        keep.push(l);
        let cells: Vec<&str> = l.split(',').map(str::trim).collect();
        if cells.iter().any(|c| c.eq_ignore_ascii_case("fps")) && cells.iter().any(|c| c.eq_ignore_ascii_case("frametime")) {
            return Some(keep.join("\n"));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = "os,cpu,gpu,ram,kernel,driver,cpuscheduler\nFedora,AMD,Radeon,16384,7.3,Mesa,schedutil\nfps,frametime,cpu_load,gpu_load,cpu_temp,gpu_temp,elapsed\n60,16.6,30,70,55,60,1\n58,17.2,31,71,55,60,2\n30,33.3,50,99,56,61,3\n";

    #[test]
    fn the_fps_column_is_found_by_name_and_the_description_rows_are_skipped() {
        assert_eq!(samples(LOG), Some(vec![60.0, 58.0, 30.0]));
        // another order of columns, and a versioning block above
        let v = "v1\nMangoHud 0.7\n--------\nframetime,elapsed,fps\n16.6,1,60\n20,2,50\n";
        assert_eq!(samples(v), Some(vec![60.0, 50.0]));
        assert_eq!(samples("a,b\n1,2\n"), None, "no header row: no reading");
        assert_eq!(samples("fps,frametime\n60,1\nx,y\n,\n"), Some(vec![60.0]));
    }

    #[test]
    fn the_figures_are_the_newest_the_average_and_the_slow_one_percent() {
        let s = summarise(&[60.0, 60.0, 30.0], 10).unwrap();
        assert_eq!((s.now, s.samples), (30.0, 3));
        assert!((s.avg - 50.0).abs() < 0.01);
        assert_eq!(s.low1, 30.0);
        assert!(summarise(&[], 5).is_none());
        let t = summarise(&[1.0, 2.0, 3.0, 4.0], 2).unwrap();
        assert_eq!((t.avg, t.samples), (3.5, 2));
    }

    #[test]
    fn only_a_log_being_written_counts_and_the_summary_file_is_not_one() {
        let rt = std::env::temp_dir().join(format!("neri-mango-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&rt); // ignore-ok: test cleanup
        let d = dir_for(&rt, "tidebreak");
        std::fs::create_dir_all(&d).unwrap();
        assert!(current(&rt).is_none(), "no log yet");
        std::fs::write(d.join("game_2026.csv"), LOG).unwrap();
        std::fs::write(d.join("game_2026_summary.csv"), "0.1%,1%,97%,Average FPS\n1,2,3,4\n").unwrap();
        let (id, f) = current(&rt).unwrap();
        assert_eq!((id.as_str(), f.samples), ("tidebreak", 3));
        // a long log: the header is at the top, the reading from the end
        let mut big = LOG.to_string();
        for i in 0..3000 {
            big.push_str(&format!("{},16.6,1,1,1,1,{i}\n", 100 + i % 3));
        }
        std::fs::write(d.join("game_2026.csv"), big).unwrap();
        let (_, f) = current(&rt).unwrap();
        assert!(f.now >= 100.0 && f.samples == 120, "{f:?}");
        let _ = std::fs::remove_dir_all(&rt); // ignore-ok: test cleanup
    }
}
