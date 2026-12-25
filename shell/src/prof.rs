// NERI_PROFILE=1: time of every surface draw, kept per surface kind and printed to stderr every 3 seconds (p50, p95, count, megapixels
// drawn). Off by default: one relaxed atomic read per draw. Measurement only; it never changes a picture.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("NERI_PROFILE").is_some())
}

#[derive(Default)]
struct Acc {
    ms: Vec<f32>,
    px: u64,
}

struct State {
    by: HashMap<String, Acc>,
    since: Instant,
}

fn state() -> &'static Mutex<State> {
    static S: OnceLock<Mutex<State>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(State { by: HashMap::new(), since: Instant::now() }))
}

/// p-th percentile (0..1) of a sorted list
pub fn pct(v: &[f32], p: f32) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    v[(((v.len() - 1) as f32) * p).round() as usize]
}

fn line(l: &str) {
    use std::io::Write;
    // NERI_PROFILE=1 prints to stderr, NERI_PROFILE=/some/file appends there (a compositor child has no stderr)
    match std::env::var("NERI_PROFILE") {
        Ok(p) if p.starts_with('/') => {
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
                let _ = f.write_all(l.as_bytes()); // ignore-ok: measurement output only
            }
        }
        _ => eprint!("{l}"),
    }
}

pub fn start() -> Option<Instant> {
    on().then(Instant::now)
}

pub fn record(kind: &str, t: Option<Instant>, px: u64) {
    let Some(t) = t else { return };
    let ms = t.elapsed().as_secs_f32() * 1000.0;
    let Ok(mut s) = state().lock() else { return };
    let a = s.by.entry(kind.to_string()).or_default();
    a.ms.push(ms);
    a.px += px;
    if s.since.elapsed() >= Duration::from_secs(3) {
        let secs = s.since.elapsed().as_secs_f32();
        let mut rows: Vec<_> = s.by.drain().collect();
        rows.sort_by(|a, b| a.0.cmp(&b.0));
        for (k, mut a) in rows {
            a.ms.sort_by(|x, y| x.total_cmp(y));
            let tot: f32 = a.ms.iter().sum();
            line(&format!("PROF {k:<14} n={:<4} {:>5.1}/s p50={:.2}ms p95={:.2}ms max={:.2}ms busy={:.1}% Mpx/s={:.1}\n", a.ms.len(), a.ms.len() as f32 / secs, pct(&a.ms, 0.5), pct(&a.ms, 0.95), pct(&a.ms, 1.0), tot / secs / 10.0, a.px as f32 / secs / 1e6));
        }
        s.since = Instant::now();
    }
}

/// one line of a memory finding (a pool created, a pool grown) when NERI_PROFILE is on
pub fn note(l: &str) {
    if on() {
        line(&format!("{l}\n"));
    }
}
