// More widget kinds drawn after the owner's pictures (~/CLAUDE/WIDGET-DESIGNS.md): agenda (day list from calendar files), fetch (system
// information with the distro mark and colour dots), heatmap (a year of commits), world clocks, to-do, synced lyrics, uptime, and the
// riveted "wasteland" plate clock. Same rules as widgetdesign.rs: whole pixels, token gaps (GAP_INNER, PAD_CARD), the centring helpers, the
// shared motion for sweeps and fades, the plate comes from the widget itself. Files are read from ~/.config/neri (like the note); a widget
// with id 0 (the settings sample) or >= 900 (pictures) shows sample data instead of reading anything.

use crate::app::State;
use crate::clock::{local_now, RU_DAY_FULL, RU_MON};
use crate::config::Widget;
use crate::font::{self, PX};
use crate::gfx::{C, R};
use crate::ui::Ui;
use crate::widgetdesign::{centre, centre_x, with_font};
use neri_px::tokens::{GAP_INNER, PAD_CARD};

/// the widget shows invented data (settings sample, pictures) and reads no file
fn sample(w: &Widget) -> bool {
    w.id == 0 || w.id >= 900
}

fn pad(w: &Widget) -> i32 {
    if w.frame {
        PAD_CARD
    } else {
        4
    }
}

/// a small spaced caption in capitals (translated first; the letters are drawn one by one without a second lookup)
fn small_caps(ui: &mut Ui, x: i32, y: i32, s: &str, c: C) -> i32 {
    let s = crate::i18n::tr(s).to_uppercase();
    let mut xx = x;
    for ch in s.chars() {
        xx += ui.cv.text(ui.f, font::px(12), xx, y, &ch.to_string(), c) + 2;
    }
    xx - x
}

fn config_file(name: &str) -> std::path::PathBuf {
    neri_px::paths::config_dir().join("neri").join(name)
}

// ── agenda ──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────



#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    /// civil day as (year, month, day)
    pub day: (i32, u32, u32),
    /// minutes since midnight; None: all day
    pub at: Option<u32>,
    pub title: String,
}

fn unfold(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for l in text.lines() {
        if let (Some(rest), Some(last)) = (l.strip_prefix([' ', '\t']), out.last_mut()) {
            last.push_str(rest);
        } else {
            out.push(l.trim_end_matches('\r').to_string());
        }
    }
    out
}

fn num(s: &str) -> Option<i32> {
    s.parse().ok()
}

/// the events of an iCalendar text (DTSTART and SUMMARY of every VEVENT; no recurrence rules); times in UTC are turned into local time
pub fn parse_ics(text: &str) -> Vec<Event> {
    let mut out = vec![];
    let (mut inside, mut start, mut title) = (false, None::<Event>, String::new());
    for l in unfold(text) {
        let (key, val) = l.split_once(':').unwrap_or((&l, ""));
        let name = key.split(';').next().unwrap_or("");
        match name {
            "BEGIN" if val == "VEVENT" => (inside, start, title) = (true, None, String::new()),
            "END" if val == "VEVENT" => {
                if let Some(mut e) = start.take() {
                    e.title = std::mem::take(&mut title);
                    out.push(e);
                }
                inside = false;
            }
            "DTSTART" if inside => {
                let v = val.trim();
                if v.len() >= 8 {
                    let (y, mo, d) = (num(&v[0..4]), num(&v[4..6]), num(&v[6..8]));
                    if let (Some(y), Some(mo), Some(d)) = (y, mo, d) {
                        let time = (v.len() >= 15 && v.as_bytes()[8] == b'T').then(|| (num(&v[9..11]), num(&v[11..13]))).and_then(|(h, m)| Some((h?, m?)));
                        start = Some(match time {
                            None => Event { day: (y, mo as u32, d as u32), at: None, title: String::new() },
                            Some((h, m)) if v.ends_with('Z') => {
                                // SAFETY: an all-zero `tm` is a valid value of the C struct; timegm reads and normalises only it.
                                let mut tm: libc::tm = unsafe { std::mem::zeroed() };
                                (tm.tm_year, tm.tm_mon, tm.tm_mday, tm.tm_hour, tm.tm_min) = (y - 1900, mo - 1, d, h, m);
                                // SAFETY: `tm` is ours and alive for the call.
                                let t = unsafe { libc::timegm(&mut tm) } as i64;
                                let l = neri_px::time::local_tm(t);
                                Event { day: (l.year, l.mon, l.day), at: Some(l.hour * 60 + l.min), title: String::new() }
                            }
                            Some((h, m)) => Event { day: (y, mo as u32, d as u32), at: Some((h * 60 + m) as u32), title: String::new() },
                        });
                    }
                }
            }
            "SUMMARY" if inside => title = val.replace("\\,", ",").replace("\\;", ";").replace("\\n", " "),
            _ => {}
        }
    }
    out
}

fn events(w: &Widget) -> Vec<Event> {
    let tm = local_now();
    if sample(w) {
        let d = (tm.year, tm.mon, tm.day);
        let n = next_day(d);
        let e = |day, h: u32, m: u32, t: &str| Event { day, at: Some(h * 60 + m), title: t.into() };
        return vec![e(d, 10, 0, "Design review"), e(d, 13, 30, "Lunch with Sam"), e(d, 16, 0, "Release call"), e(n, 9, 30, "Dentist"), Event { day: n, at: None, title: "Mum's birthday".into() }];
    }
    let dir = config_file("agenda");
    let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "ics")).collect();
    files.push(config_file("agenda.ics"));
    files.sort();
    let mut all: Vec<Event> = files.iter().filter_map(|f| std::fs::metadata(f).ok().filter(|m| m.len() < (4 << 20)).and_then(|_| std::fs::read_to_string(f).ok())).flat_map(|t| parse_ics(&t)).collect();
    all.sort_by_key(|e| (e.day, e.at));
    all
}

fn next_day((y, m, d): (i32, u32, u32)) -> (i32, u32, u32) {
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let dim = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][m as usize - 1];
    if d < dim {
        (y, m, d + 1)
    } else if m < 12 {
        (y, m + 1, 1)
    } else {
        (y + 1, 1, 1)
    }
}

pub(crate) fn agenda(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    crate::widgets::card(ui, st, w, r, c);
    let t = ui.t;
    let tm = local_now();
    let (today, tomorrow) = ((tm.year, tm.mon, tm.day), next_day((tm.year, tm.mon, tm.day)));
    let ev = events(w);
    let p = pad(w);
    let lh = ui.f.line(PX);
    let mut y = r.y + p;
    let bottom = r.bottom() - p;
    let tcol = ui.w(PX, "00:00") + GAP_INNER * 2;
    let mut any = false;
    for (head, day) in [("сегодня", today), ("завтра", tomorrow)] {
        let list: Vec<&Event> = ev.iter().filter(|e| e.day == day).collect();
        if list.is_empty() && day == tomorrow {
            continue;
        }
        if y + 14 > bottom {
            break;
        }
        small_caps(ui, r.x + p, y, head, t.text_faint);
        y += 14 + GAP_INNER;
        for e in list {
            if y + lh > bottom {
                break;
            }
            any = true;
            let past = day == today && e.at.is_some_and(|m| m + 30 < tm.hour * 60 + tm.min);
            let (tc, hc) = if past { (t.text_faint, t.text_faint) } else { (t.text_dim, t.text) };
            let stamp = e.at.map(|m| format!("{:02}:{:02}", m / 60, m % 60)).unwrap_or_else(|| crate::i18n::tr("весь день").to_string());
            ui.text_in(PX, R::new(r.x + p, y, tcol, lh), &stamp, tc);
            ui.cv.fill(R::new(r.x + p + tcol, y + 1, 1, lh - 2), c.alpha(if past { 0.25 } else { 0.8 }));
            let x = r.x + p + tcol + GAP_INNER * 2;
            ui.text_in(PX, R::new(x, y, r.right() - p - x, lh), &e.title, hc);
            y += lh + GAP_INNER;
        }
        y += GAP_INNER;
    }
    if !any {
        let msg = crate::i18n::tr("на сегодня ничего нет").to_string();
        let hint = config_file("agenda.ics").to_string_lossy().replace(&std::env::var("HOME").unwrap_or_default(), "~");
        let top = centre(r.y, r.h, lh * 2 + GAP_INNER);
        ui.text_center(PX, R::new(r.x, top, r.w, lh), &msg, t.text_dim);
        ui.text_center(PX, R::new(r.x + p, top + lh + GAP_INNER, r.w - 2 * p, lh), &hint, t.text_faint);
    }
}

// ── fetch ───────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────

fn os_name() -> String {
    std::fs::read_to_string("/etc/os-release").ok().and_then(|t| t.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=").map(|v| v.trim_matches('"').to_string()))).unwrap_or_else(|| "Linux".into())
}

pub(crate) fn fetch(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    crate::widgets::card(ui, st, w, r, c);
    let t = ui.t;
    let p = pad(w);
    let mono = if w.font.is_empty() { "Neri Mono" } else { &w.font };
    let s = &st.sys;
    let up = neri_px::time::uptime_secs();
    let (os, kernel) = if sample(w) { ("Neri Linux".to_string(), "7.3.0".to_string()) } else { (os_name(), std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default().trim().to_string()) };
    let upt = if up >= 86400 { format!("{}d {}h", up / 86400, up % 86400 / 3600) } else { format!("{}h {:02}m", up / 3600, up % 3600 / 60) };
    let rows = [("os", os), ("kernel", kernel), ("wm", "niri".to_string()), ("shell", format!("neri {}", env!("CARGO_PKG_VERSION"))), ("mem", format!("{:.1} / {:.0} GiB", s.mem_used, s.mem_total)), ("up", upt)];
    let face = font::px(14);
    let (lh, kw) = with_font(ui, mono, |ui| (ui.f.line(face), rows.iter().map(|(k, _)| ui.f.width(face, crate::i18n::tr(k))).max().unwrap_or(0)));
    let line = lh + GAP_INNER / 2;
    // the distro mark on the left as cells of the accent, if the system has one
    let logo = crate::distro_logo::current(14);
    let cell = ((r.h - 2 * p - line - 4) / 14).clamp(2, 4);
    let mark_w = if logo.is_some() { 14 * cell + GAP_INNER * 2 } else { 0 };
    let top = centre(r.y, r.h, line * rows.len() as i32 + line);
    if let Some(l) = &logo {
        let y0 = centre(r.y, r.h, 14 * cell);
        for (i, tone) in l.tone.iter().enumerate() {
            let col = match *tone {
                0 => continue,
                1 => c,
                2 => t.text,
                _ => t.text_faint,
            };
            ui.cv.fill(R::new(r.x + p + (i as i32 % 14) * cell, y0 + (i as i32 / 14) * cell, cell, cell), col);
        }
    }
    let x = r.x + p + mark_w;
    with_font(ui, mono, |ui| {
        for (i, (k, v)) in rows.iter().enumerate() {
            let y = top + i as i32 * line;
            ui.text(face, x, y, k, c);
            ui.text_in(face, R::new(x + kw + GAP_INNER * 2, y, r.right() - p - x - kw - GAP_INNER * 2, lh), v, t.text);
        }
    });
    // six colour dots, the palette of the theme
    let dots = [t.red, t.warn, t.ok, t.accent2, t.ember, t.text];
    let y = top + rows.len() as i32 * line + (line - 8) / 2;
    for (i, d) in dots.iter().enumerate() {
        crate::widgetdesign::disc(ui, (x + 4 + i as i32 * 14, y + 4), 4, *d);
    }
}

// ── heatmap ─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────

type Counts = std::collections::HashMap<i64, u32>;
/// (when read, counts, reading now)
static BEATS: std::sync::Mutex<(Option<std::time::Instant>, Option<Counts>, bool)> = std::sync::Mutex::new((None, None, false));

/// days since 1970-01-01 of a civil date (the same count as `day_number` of its midnight in UTC)
fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let (y, m) = if m <= 2 { (y as i64 - 1, m as i64 + 9) } else { (y as i64, m as i64 - 3) };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * m + 2) / 5 + d as i64 - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}

fn day_number(t: i64) -> i64 {
    t.div_euclid(86400)
}

fn find_repos(roots: &[std::path::PathBuf]) -> Vec<std::path::PathBuf> {
    let mut out = vec![];
    for root in roots {
        if root.join(".git").exists() {
            out.push(root.clone());
            continue;
        }
        for e in std::fs::read_dir(root).into_iter().flatten().flatten().take(400) {
            let p = e.path();
            if e.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            if p.join(".git").exists() {
                out.push(p);
            } else if p.is_dir() {
                for e2 in std::fs::read_dir(&p).into_iter().flatten().flatten().take(200) {
                    let q = e2.path();
                    if !e2.file_name().to_string_lossy().starts_with('.') && q.join(".git").exists() {
                        out.push(q);
                    }
                }
            }
        }
    }
    out.truncate(40);
    out
}

fn read_commits(roots: Vec<std::path::PathBuf>) -> Counts {
    let mut counts = Counts::new();
    for repo in find_repos(&roots) {
        let Ok(o) = std::process::Command::new("git").arg("-C").arg(&repo).args(["log", "--since=1 year ago", "--no-merges", "--format=%at"]).stdin(std::process::Stdio::null()).output() else { continue };
        for l in String::from_utf8_lossy(&o.stdout).lines() {
            if let Ok(t) = l.trim().parse::<i64>() {
                *counts.entry(day_number(t)).or_insert(0) += 1;
            }
        }
    }
    counts
}

/// the commits per day of the last year: read in a thread (git is run once per repository, at most every ten minutes); None while it has not finished
fn commits(w: &Widget) -> Option<Counts> {
    let now = std::time::Instant::now();
    let Ok(mut b) = BEATS.lock() else { return None };
    let stale = b.0.is_none_or(|t| now.duration_since(t).as_secs() > 600);
    if stale && !b.2 {
        b.2 = true;
        let home = std::env::var("HOME").map(std::path::PathBuf::from).unwrap_or_default();
        let roots: Vec<std::path::PathBuf> = if w.text.trim().is_empty() { vec![home] } else { w.text.lines().map(|l| std::path::PathBuf::from(l.trim().replacen('~', &home.to_string_lossy(), 1))).collect() };
        std::thread::spawn(move || {
            let c = read_commits(roots);
            if let Ok(mut b) = BEATS.lock() {
                *b = (Some(std::time::Instant::now()), Some(c), false);
            }
        });
    }
    b.1.clone()
}

/// the level 0..4 of a day's commit count against the busiest day
fn level(n: u32, max: u32) -> usize {
    if n == 0 || max == 0 {
        0
    } else {
        1 + ((n - 1) * 4 / max.max(4)).min(3) as usize
    }
}

pub(crate) fn heatmap(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    crate::widgets::card(ui, st, w, r, c);
    let t = ui.t;
    let p = pad(w);
    let now = local_now();
    let today = days_from_civil(now.year, now.mon, now.day);
    let counts: Option<Counts> = if sample(w) {
        // a fixed pattern: the same picture every time
        Some((0..365).filter(|i| (i * 7 + i / 5) % 11 < 6).map(|i| (today - i, ((i * 13) % 9) as u32 + 1)).collect())
    } else {
        commits(w)
    };
    if counts.is_none() {
        ui.anim = true;
    }
    let head = r.y + p;
    small_caps(ui, r.x + p, head, "коммиты", t.text_faint);
    let total: u32 = counts.as_ref().map(|c| c.values().sum()).unwrap_or(0);
    let sum = if counts.is_some() { format!("{total}") } else { "…".to_string() };
    let sw = ui.w(PX, &sum);
    ui.text(PX, r.right() - p - sw, head - 2, &sum, t.text);
    let grid = R::new(r.x + p, head + 14 + GAP_INNER, r.w - 2 * p, r.bottom() - p - (head + 14 + GAP_INNER));
    // 53 weeks by 7 days: the square side from the width, the gap one pixel (two on big cells)
    let cols = 53;
    let gap = if grid.w / cols >= 10 { 2 } else { 1 };
    let side = ((grid.w - gap * (cols - 1)) / cols).min((grid.h - gap * 6) / 7).max(2);
    let gw = cols * side + (cols - 1) * gap;
    let gx = centre_x(grid.x, grid.w, gw);
    let gy = centre(grid.y, grid.h, 7 * side + 6 * gap);
    let wd = (today + 4).rem_euclid(7); // 0 = Monday... of today's column
    let max = counts.as_ref().map(|c| c.values().copied().max().unwrap_or(0)).unwrap_or(0);
    let sweep = crate::widgetdesign::progress(ui, st, w.id, 1, 0, neri_px::motion::SLOW);
    for col in 0..cols {
        if (col as f32) > cols as f32 * sweep {
            break;
        }
        for row in 0..7i64 {
            let back = (cols as i64 - 1 - col as i64) * 7 + (wd - row);
            if back < 0 {
                continue;
            }
            let n = counts.as_ref().and_then(|c| c.get(&(today - back)).copied()).unwrap_or(0);
            let col_c = match level(n, max) {
                0 => t.text_faint.alpha(0.16),
                l => c.alpha(0.25 + 0.2 * l as f32),
            };
            let cell = R::new(gx + col * (side + gap), gy + row as i32 * (side + gap), side, side);
            crate::widgetdesign::rrect(ui, cell, if side >= 8 { 2 } else { 1 }, col_c);
        }
    }
}

// ── world clocks ────────────────────────────────────────────────────────────────────────────────────────────────────────────────────

const DEFAULT_ZONES: &str = "Asia/Tokyo\nEurope/London\nAmerica/New_York";

fn zone_ok(z: &str) -> bool {
    !z.is_empty() && z.len() < 48 && !z.contains("..") && z.chars().all(|c| c.is_ascii_alphanumeric() || "/_+-".contains(c))
}

thread_local! {
    static ZONES: std::cell::RefCell<std::collections::HashMap<String, (u32, String)>> = std::cell::RefCell::new(Default::default());
}

/// (hour, minute, day offset against here) of a zone now; cached for the minute
fn zone_time(z: &str, here: &neri_px::time::Tm) -> Option<(u32, u32, i32)> {
    let key = here.hour * 60 + here.min;
    let text = ZONES.with(|m| m.borrow().get(z).filter(|e| e.0 == key).map(|e| e.1.clone())).or_else(|| {
        let o = std::process::Command::new("date").env("TZ", z).arg("+%H:%M %j").stdin(std::process::Stdio::null()).output().ok()?;
        let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
        ZONES.with(|m| m.borrow_mut().insert(z.to_string(), (key, s.clone())));
        Some(s)
    })?;
    let (hm, doy) = text.split_once(' ')?;
    let (h, m) = hm.split_once(':')?;
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    let doy: i32 = doy.parse().ok()?;
    let mine = crate::widgetdesign::yday(here) as i32;
    let off = match doy - mine {
        d if d == 1 || d < -300 => 1,
        d if d == -1 || d > 300 => -1,
        _ => 0,
    };
    Some((h, m, off))
}

pub(crate) fn world(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    crate::widgets::card(ui, st, w, r, c);
    let t = ui.t;
    let here = local_now();
    let p = pad(w);
    let list: Vec<String> = if w.text.trim().is_empty() { DEFAULT_ZONES.lines().map(str::to_string).collect() } else { w.text.lines().map(|l| l.trim().to_string()).filter(|l| zone_ok(l)).collect() };
    let n = match w.size.as_str() {
        "s" => 2,
        "l" => 5,
        _ => 3,
    }
    .min(list.len().max(1));
    let rh = (r.h - 2 * p) / n as i32;
    let lh = ui.f.line(PX);
    let mono = if w.font.is_empty() { "Neri Mono" } else { &w.font };
    let big = font::px(22);
    for (i, z) in list.iter().take(n).enumerate() {
        let y = r.y + p + i as i32 * rh;
        let tz = if sample(w) {
            let off = [9, 0, -5, 1, 5][i % 5];
            let h = (here.hour as i32 + off).rem_euclid(24) as u32;
            Some((h, here.min, 0))
        } else {
            zone_time(z, &here)
        };
        let name = z.rsplit('/').next().unwrap_or(z).replace('_', " ");
        let Some((h, m, off)) = tz else {
            ui.text_in(PX, R::new(r.x + p, centre(y, rh, lh), r.w - 2 * p, lh), &format!("{name}: {}", crate::i18n::tr("нет данных")), t.text_faint);
            continue;
        };
        let day = (6..18).contains(&h);
        let g = 16;
        let gy = centre(y, rh, g) + g / 2;
        if day {
            crate::widgetdesign::sun_glyph(ui, (r.x + p + g / 2, gy), g, c);
        } else {
            crate::widgetdesign::moon_glyph(ui, (r.x + p + g / 2, gy), g, t.text_dim);
        }
        let x = r.x + p + g + GAP_INNER * 2;
        let (tw, bh) = with_font(ui, mono, |ui| (ui.f.width(big, "00:00"), ui.f.line(big)));
        let tx = r.right() - p - tw;
        with_font(ui, mono, |ui| ui.text(big, tx, centre(y, rh, bh), &format!("{h:02}:{m:02}"), t.text));
        let rel = match off {
            1 => crate::i18n::tr("завтра"),
            -1 => crate::i18n::tr("вчера"),
            _ => crate::i18n::tr("сегодня"),
        };
        let block = lh * 2;
        let ty = centre(y, rh, block);
        ui.text_in(PX, R::new(x, ty, (tx - x - GAP_INNER).max(0), lh), &name, t.text);
        ui.text_in(PX, R::new(x, ty + lh, (tx - x - GAP_INNER).max(0), lh), rel, t.text_faint);
        if i + 1 < n {
            ui.cv.fill(R::new(r.x + p, y + rh - 1, r.w - 2 * p, 1), t.text_faint.alpha(0.18));
        }
    }
}

// ── to-do ───────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────

/// (done, text) of every line of todo.txt: "[x] text", "x text", "- [x] text" are done, "[ ] text", "- text", plain lines are open
pub fn parse_todo(text: &str) -> Vec<(bool, String)> {
    text.lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .map(|l| {
            let l = l.strip_prefix("- ").unwrap_or(l);
            if let Some(r) = l.strip_prefix("[x]").or_else(|| l.strip_prefix("[X]")).or_else(|| l.strip_prefix("x ")) {
                (true, r.trim().to_string())
            } else if let Some(r) = l.strip_prefix("[ ]") {
                (false, r.trim().to_string())
            } else {
                (false, l.to_string())
            }
        })
        .collect()
}

pub(crate) fn todo(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    crate::widgets::card(ui, st, w, r, c);
    let t = ui.t;
    let p = pad(w);
    let items = if sample(w) { parse_todo("[x] Reply to Sam\n[ ] Finish the widgets\n[ ] Buy coffee\n[x] Pay the rent\n[ ] Call the dentist\n[ ] Water the plants") } else { parse_todo(&std::fs::read_to_string(config_file("todo.txt")).unwrap_or_default()) };
    let done = items.iter().filter(|i| i.0).count();
    let lh = ui.f.line(PX);
    let head = r.y + p;
    small_caps(ui, r.x + p, head, "дела", t.text_faint);
    let cnt = format!("{done}/{}", items.len());
    let cw = ui.w(PX, &cnt);
    ui.text(PX, r.right() - p - cw, head - 2, &cnt, t.text_dim);
    if items.is_empty() {
        let hint = config_file("todo.txt").to_string_lossy().replace(&std::env::var("HOME").unwrap_or_default(), "~");
        let top = centre(r.y + 14, r.h - 14, lh * 2 + GAP_INNER);
        ui.text_center(PX, R::new(r.x, top, r.w, lh), "дел нет", t.text_dim);
        ui.text_center(PX, R::new(r.x + p, top + lh + GAP_INNER, r.w - 2 * p, lh), &hint, t.text_faint);
        return;
    }
    let row = lh + GAP_INNER + 2;
    let mut y = head + 14 + GAP_INNER;
    for (is_done, text) in items.iter() {
        if y + row > r.bottom() - p + GAP_INNER {
            break;
        }
        let bx = R::new(r.x + p, centre(y, row, 14), 14, 14);
        if *is_done {
            crate::widgetdesign::rrect(ui, bx, 4, c);
            ui.cv.icon("check", bx.x + 3, bx.y + 3, 1, t.bg);
        } else {
            crate::widgetdesign::rframe_plain(ui, bx, 4, t.text_dim);
        }
        let x = bx.right() + GAP_INNER * 2;
        let wd = r.right() - p - x;
        let col = if *is_done { t.text_faint } else { t.text };
        let tw = ui.text_in(PX, R::new(x, centre(y, row, lh), wd, lh), text, col);
        if *is_done {
            ui.cv.fill(R::new(x, centre(y, row, lh) + lh / 2, tw.min(wd), 1), t.text_faint);
        }
        y += row;
    }
}

// ── lyrics ──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────

pub(crate) fn lyrics(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    crate::widgets::card(ui, st, w, r, c);
    let t = ui.t;
    let p = pad(w);
    let m = &st.media;
    let (title, artist, lines, now): (String, String, Vec<String>, Option<usize>) = if sample(w) {
        ("Slow Dancing".into(), "Nova".into(), ["the night is a river", "and we are the light on it", "slow, slow, take my hand", "nothing here is hurrying", "stay a little longer"].map(String::from).to_vec(), Some(2))
    } else if m.title.is_empty() {
        (String::new(), String::new(), vec![], None)
    } else {
        let ly = &st.lyrics;
        let ok = ly.key == crate::lyrics::key(m);
        (m.title.clone(), m.artist.clone(), if ok { ly.lines.iter().map(|l| l.text.clone()).collect() } else { vec![] }, if ok { ly.now(m.now_pos()) } else { None })
    };
    let lh = ui.f.line(PX);
    if title.is_empty() {
        let top = centre(r.y, r.h, lh * 2 + GAP_INNER);
        ui.text_center(PX, R::new(r.x, top, r.w, lh), "тишина — ничего не играет", t.text_dim);
        return;
    }
    let head = r.y + p;
    small_caps(ui, r.x + p, head, if lines.is_empty() { "музыка" } else { "текст песни" }, t.text_faint);
    // the art orb: a ring in the accent with the note inside
    let orb = 36;
    let oy = head + 14 + GAP_INNER;
    crate::widgetdesign::disc(ui, (r.x + p + orb / 2, oy + orb / 2), orb / 2, c.alpha(0.22));
    ui.cv.icon("music", r.x + p + (orb - 14) / 2, oy + (orb - 14) / 2, 2, c);
    let x = r.x + p + orb + GAP_INNER * 2;
    let wd = r.right() - p - x;
    let block = lh * 2;
    let ty = centre(oy, orb, block);
    ui.text_in(PX, R::new(x, ty, wd, lh), &title, t.text);
    ui.text_in(PX, R::new(x, ty + lh, wd, lh), &artist, t.text_dim);
    let ly = oy + orb + GAP_INNER * 2;
    let avail = r.bottom() - p - ly;
    let big = font::px(20);
    let bl = ui.f.line(big);
    if lines.is_empty() {
        ui.text_in(PX, R::new(r.x + p, ly + (avail - lh) / 2, r.w - 2 * p, lh), "текста нет", t.text_faint);
        return;
    }
    let cur = now.unwrap_or(0);
    // previous line, the current one large and bright, the next two
    let get = |i: i32| usize::try_from(cur as i32 + i).ok().and_then(|k| lines.get(k));
    let total = lh + GAP_INNER + bl + GAP_INNER + lh + GAP_INNER + lh;
    let mut y = ly + ((avail - total) / 2).max(0);
    if let Some(s) = get(-1) {
        ui.text_in(PX, R::new(r.x + p, y, r.w - 2 * p, lh), s, t.text_faint);
    }
    y += lh + GAP_INNER;
    if let Some(s) = get(0) {
        ui.text_in(big, R::new(r.x + p, y, r.w - 2 * p, bl), s, if now.is_some() { t.text } else { t.text_dim });
    }
    y += bl + GAP_INNER;
    for i in 1..=2 {
        if let Some(s) = get(i) {
            ui.text_in(PX, R::new(r.x + p, y, r.w - 2 * p, lh), s, t.text_dim.lerp(t.text_faint, 0.5 * i as f32 - 0.25));
        }
        y += lh + GAP_INNER;
    }
}

// ── uptime ──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────

pub(crate) fn uptime(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    crate::widgets::card(ui, st, w, r, c);
    let t = ui.t;
    let p = pad(w);
    let up = neri_px::time::uptime_secs();
    let mono = if w.font.is_empty() { "Neri Mono Bold" } else { &w.font };
    let clock = format!("{:02}:{:02}:{:02}", up % 86400 / 3600, up % 3600 / 60, up % 60);
    small_caps(ui, r.x + p, r.y + p, "работает", t.text_faint);
    let sizes: &[u16] = match w.size.as_str() {
        "s" => &[32, 28, 24],
        "l" => &[64, 56, 48, 44, 40, 36],
        _ => &[48, 44, 40, 36, 32],
    };
    let top = r.y + p + 14;
    let (face, lh) = with_font(ui, mono, |ui| {
        let f = sizes.iter().map(|s| font::px(*s)).find(|f| ui.f.width(*f, &clock) <= r.w - 2 * p).unwrap_or(font::px(24));
        (f, ui.f.line(f))
    });
    let lines_h = if w.date { PX.px as i32 + GAP_INNER } else { 0 };
    let y = centre(top, r.bottom() - p - top, lh + lines_h);
    with_font(ui, mono, |ui| ui.text(face, r.x + p, y, &clock, c));
    if w.date {
        // the boot time from the clock of the widget (frozen in pictures): minutes back from now, the weekday follows
        let now = local_now();
        let mins = (now.hour * 60 + now.min) as i64 - (up / 60) as i64;
        let (back, hm) = (mins.div_euclid(1440), mins.rem_euclid(1440));
        let (wday, hour, min) = ((now.wday as i64 + back).rem_euclid(7) as usize, hm / 60, hm % 60);
        let days = up / 86400;
        let s = format!("{}{}  ·  {}", days, crate::i18n::tr("д"), crate::tf!("с {} {:02}:{:02}", "since {} {:02}:{:02}", "desde {} {:02}:{:02}", crate::i18n::tr(neri_px::time::RU_DAY[wday]), hour, min));
        ui.text_in(PX, R::new(r.x + p, y + lh + GAP_INNER, r.w - 2 * p, ui.f.line(PX)), &s, t.text_dim);
    }
}

// ── wasteland plate ─────────────────────────────────────────────────────────────────────────────────────────────────────────────────

/// «пустошь»: a riveted metal plate with the heavy time, the day count and a hazard-stripe band
pub(crate) fn wasteland(ui: &mut Ui, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let tm = local_now();
    let p = if w.frame { PAD_CARD } else { 6 };
    let cond = if w.font.is_empty() { "Neri Condensed" } else { &w.font };
    // the plate: a darker inner rectangle with a bevel line, a rivet in each corner
    let plate = R::new(r.x + 1, r.y + 1, r.w - 2, r.h - 2);
    ui.cv.fill(plate, t.bg.lerp(t.text, 0.06));
    ui.cv.fill(R::new(plate.x, plate.y, plate.w, 1), t.text.alpha(0.22));
    ui.cv.fill(R::new(plate.x, plate.bottom() - 1, plate.w, 1), t.bg.alpha(0.6));
    ui.cv.outline(plate, t.text_faint.alpha(0.5), 1);
    for (x, y) in [(plate.x + 8, plate.y + 8), (plate.right() - 9, plate.y + 8), (plate.x + 8, plate.bottom() - 9), (plate.right() - 9, plate.bottom() - 9)] {
        crate::widgetdesign::disc(ui, (x, y), 3, t.text_faint);
        ui.cv.fill(R::new(x - 1, y - 2, 2, 1), t.text.alpha(0.5));
    }
    // hazard band along the bottom: diagonal stripes of the accent and dark
    let band = R::new(plate.x + p, plate.bottom() - p - 8, plate.w - 2 * p, 8);
    for x in 0..band.w {
        for y in 0..band.h {
            if ((x + y) / 6) % 2 == 0 {
                ui.cv.fill(R::new(band.x + x, band.y + y, 1, 1), c);
            }
        }
    }
    let hm = format!("{}:{:02}", crate::clock::hour_text(&tm), tm.min);
    let ap = crate::clock::ampm(&tm);
    let area_h = band.y - plate.y - 2 * p;
    let (face, lh, tw) = with_font(ui, cond, |ui| {
        let sizes: &[u16] = if w.size == "s" { &[56, 48, 40, 32] } else if w.size == "l" { &[128, 112, 96, 88, 80, 72] } else { &[96, 88, 80, 72, 64, 56, 48] };
        let f = sizes.iter().map(|s| font::px(*s)).find(|f| ui.f.line(*f) <= area_h - 18 && ui.f.width(*f, &hm) <= plate.w - 2 * p - 36).unwrap_or(font::px(32));
        (f, ui.f.line(f), ui.f.width(f, &hm))
    });
    let y = plate.y + p + centre(0, area_h, lh + 18);
    with_font(ui, cond, |ui| ui.text(face, plate.x + p + 8, y, &hm, t.text));
    if let Some(ap) = ap {
        ui.text(PX, plate.x + p + 8 + tw + GAP_INNER, y + lh - 24, ap, t.text_dim);
    }
    if w.date {
        let day = crate::tf!("ДЕНЬ {}", "DAY {}", "DIA {}", crate::widgetdesign::yday(&tm));
        let wd = crate::i18n::tr(RU_DAY_FULL[tm.wday as usize]).to_uppercase();
        let s = format!("{day}  ·  {wd}  ·  {} {}", tm.day, crate::i18n::tr(RU_MON[(tm.mon - 1) as usize]).to_uppercase());
        let room = plate.w - 2 * p - 16;
        let s = if ui.w(font::px(12), &s) + s.chars().count() as i32 > room { format!("{day}  ·  {wd}") } else { s };
        crate::clockdesign::spaced(ui, font::px(12), plate.x + p + 8, y + lh + GAP_INNER / 2, &s, c, 1);
    }
}
