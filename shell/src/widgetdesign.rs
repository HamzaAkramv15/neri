// Designs of the desktop widgets taken from the owner's reference pictures (~/CLAUDE/WIDGET-DESIGNS.md): a big outlined date, a slab
// clock, a HUD time card, a terminal clock, ring gauges, a plain list of meters, a boxed calendar and a large weather line. Drawn with our
// own code, no art copied. They are designs of existing kinds (clock, vitals, cal, weather): the plate, radius, opacity, blur, shadow,
// border and "who wins" come from the widget itself (widgets::panel), the sizes and gaps from the token scales, so they read as one family.
// Motion (J0 tokens): the rings and bars sweep in when a widget appears, a changed number fades in (motion::FAST); with animations
// off or reduced motion everything is drawn at once.

use crate::app::State;
use crate::clock::{local_now, RU_DAY_FULL, RU_MON};
use crate::config::Widget;
use crate::font::{self, PX};
use crate::gfx::{C, R};
use crate::ui::Ui;
use neri_px::tokens::{GAP_INNER, PAD_CARD};

pub const VITALS: &[(&str, &str)] = &[("", "строки клеток"), ("rings", "кольца"), ("lines", "тонкие линии")];
pub const WEATHER: &[(&str, &str)] = &[("", "классическая"), ("big", "крупная")];

/// the top of a line of `h` px that sits in the middle of a row `row_h` px high starting at `row_y` (whole pixels: the odd pixel goes below)
pub fn centre(row_y: i32, row_h: i32, h: i32) -> i32 {
    row_y + (row_h - h).div_euclid(2)
}

/// x of the left edge of something `w` wide centred in `[x, x + total)`
pub fn centre_x(x: i32, total: i32, w: i32) -> i32 {
    x + (total - w).div_euclid(2)
}

/// equal gaps: the `n` items of width `w` laid out across `total`; returns the x offset of item `i`
pub fn spread(total: i32, w: i32, n: i32, i: i32) -> i32 {
    let gap = if n > 1 { (total - n * w) / (n - 1) } else { 0 };
    i * (w + gap)
}

thread_local! {
    /// (widget id, slot) -> (key, when it started): the progress of an appear or change animation
    static CLOCKS: std::cell::RefCell<std::collections::HashMap<(u32, u8), (u32, std::time::Instant)>> = std::cell::RefCell::new(Default::default());
}

/// 0..1 progress of an animation that starts when the widget is first drawn and again whenever `key` changes (a new minute, a new value)
pub(crate) fn progress(ui: &mut Ui, st: &State, id: u32, slot: u8, key: u32, ms: f32) -> f32 {
    progress_with(ui, st, id, slot, key, ms, false)
}

/// the same with the shared spring (neri_px::motion SPRING_*): the value overshoots a little and settles; reduce motion draws the end state
pub(crate) fn progress_spring(ui: &mut Ui, st: &State, id: u32, slot: u8, key: u32, ms: f32) -> f32 {
    progress_with(ui, st, id, slot, key, ms, true)
}

fn progress_with(ui: &mut Ui, st: &State, id: u32, slot: u8, key: u32, ms: f32, spring: bool) -> f32 {
    // id 0 is a sample in the settings, 900 the picture tool: both are drawn finished
    // the shared motion module: the global speed, the optional spring, reduce motion (`anim()`) all apply as for panels and dropdowns
    let m = neri_px::motion::Motion::new(st.set.anim(), st.set.anim_speed, st.set.motion_spring);
    let dur = m.ms(ms, neri_px::motion::Group::Element);
    if dur <= 0.0 || id == 0 || id >= 900 {
        return 1.0;
    }
    let started = CLOCKS.with(|c| {
        let mut m = c.borrow_mut();
        let e = m.entry((id, slot)).or_insert((key, std::time::Instant::now()));
        if e.0 != key {
            *e = (key, std::time::Instant::now());
        }
        e.1
    });
    let p = (started.elapsed().as_secs_f32() * 1000.0 / dur).min(1.0);
    if p < 1.0 {
        ui.anim = true;
    }
    if spring {
        neri_px::motion::spring_unit(p, neri_px::motion::SPRING_STIFFNESS, neri_px::motion::SPRING_DAMPING)
    } else {
        m.ease(p)
    }
}

thread_local! {
    /// widget id -> (hovered now, lift when that changed, when it changed)
    static LIFT: std::cell::RefCell<std::collections::HashMap<u32, (bool, f32, std::time::Instant)>> = std::cell::RefCell::new(Default::default());
}

/// how many pixels (0..=2) a card is lifted by the pointer: eased with the shared fast motion, whole pixels, nothing with reduce motion
pub(crate) fn hover_lift(ui: &mut Ui, st: &State, id: u32, r: R) -> i32 {
    let m = neri_px::motion::Motion::new(st.set.anim(), st.set.anim_speed, st.set.motion_spring);
    let dur = m.ms(neri_px::motion::FAST, neri_px::motion::Group::Element);
    let over = ui.hover(r) && !st.editing;
    if id == 0 || id >= 900 || dur <= 0.0 {
        return 0;
    }
    let (now, k) = LIFT.with(|l| {
        let mut l = l.borrow_mut();
        let e = l.entry(id).or_insert((false, 0.0, std::time::Instant::now()));
        let cur = |e: &(bool, f32, std::time::Instant)| {
            let to = if e.0 { 1.0 } else { 0.0 };
            let p = (e.2.elapsed().as_secs_f32() * 1000.0 / dur).min(1.0);
            e.1 + (to - e.1) * m.ease(p)
        };
        if e.0 != over {
            *e = (over, cur(e), std::time::Instant::now());
        }
        (e.2, cur(e))
    });
    if now.elapsed().as_secs_f32() * 1000.0 < dur {
        ui.anim = true;
    }
    (k * 2.0).round() as i32
}

/// a ring of outer radius `ro` and thickness `th` centred on whole pixel (cx, cy), `frac` of it filled clockwise from the top; antialiased
/// by coverage on whole pixels (no half-pixel strokes: the centre is the middle of pixel (cx, cy))
fn ring(ui: &mut Ui, (cx, cy): (i32, i32), ro: i32, th: i32, frac: f32, on: C, off: C) {
    let mid = ro as f32 - th as f32 / 2.0;
    let half = th as f32 / 2.0;
    let r = R::new(cx - ro - 1, cy - ro - 1, 2 * ro + 3, 2 * ro + 3);
    let k = ro as f32 + 1.5;
    for (col, lo, hi) in [(off, frac, 1.0), (on, 0.0, frac)] {
        if hi <= lo {
            continue;
        }
        ui.cv.shape(r, col, move |x, y| {
            let (fx, fy) = (x - k, y - k);
            let mut a = fx.atan2(-fy);
            if a < 0.0 {
                a += std::f32::consts::TAU;
            }
            let t = a / std::f32::consts::TAU;
            if t < lo || t > hi {
                return 10.0;
            }
            ((fx * fx + fy * fy).sqrt() - mid).abs() - half
        });
    }
}

/// a frame with its caption set into the top edge (the line is broken, not covered: it works on any ground)
fn boxed(ui: &mut Ui, r: R, label: &str, pad: i32, c: C) {
    let lw = ui.w(PX, label);
    let (x0, x1) = (pad + GAP_INNER - 4, pad + GAP_INNER + lw + 4);
    let top = r.y + ui.f.line(PX) / 2;
    let line = c.alpha(0.55);
    ui.cv.fill(R::new(r.x, top, x0 - r.x, 1), line);
    ui.cv.fill(R::new(x1, top, r.right() - x1, 1), line);
    ui.cv.fill(R::new(r.x, top, 1, r.h - (top - r.y)), line);
    ui.cv.fill(R::new(r.right() - 1, top, 1, r.h - (top - r.y)), line);
    ui.cv.fill(R::new(r.x, r.bottom() - 1, r.w, 1), line);
    ui.text(PX, pad + GAP_INNER, r.y, label, c);
}

/// the icon of a meter (names as in `meters`)
fn icon_of(name: &str) -> &'static str {
    match name {
        "память" => "ram",
        "темп." => "temp",
        "диск" => "gauge",
        _ => "cpu",
    }
}

fn upper(s: &str) -> String {
    crate::i18n::tr(s).to_uppercase()
}

/// draws `f` with the widget font `family` (a bundled "Neri ..." cut, or any family) in place of the widget's own; the faces are cached per family
pub(crate) fn with_font<T>(ui: &mut Ui, family: &str, f: impl FnOnce(&mut Ui) -> T) -> T {
    let mut own = crate::widgets::widget_fonts(family);
    std::mem::swap(&mut *ui.f, &mut *own);
    let out = f(ui);
    std::mem::swap(&mut *ui.f, &mut *own);
    crate::widgets::return_widget_fonts(family, own);
    out
}

/// the family a design draws with: the widget's own choice (Settings, widget, font) wins, else the design's
fn pick<'a>(w: &'a Widget, design: &'a str) -> &'a str {
    if w.font.is_empty() {
        design
    } else {
        &w.font
    }
}

/// the largest size from `sizes` (descending) at which `s` is at most `max_w` wide and one line is at most `max_h` high
fn fit(ui: &mut Ui, s: &str, max_w: i32, max_h: i32, sizes: &[u16]) -> font::Face {
    let mut face = font::px(*sizes.last().unwrap_or(&16));
    for &sz in sizes {
        face = font::px(sz);
        if ui.f.width(face, s) <= max_w && ui.f.line(face) <= max_h {
            break;
        }
    }
    face
}

/// paints `dist(x, y)` (signed distance in px from the glyph centre, negative inside) over the square of side `size` centred on (cx, cy); sharp at any scale
fn sdf(ui: &mut Ui, (cx, cy): (i32, i32), size: i32, c: C, dist: impl Fn(f32, f32) -> f32) {
    let h = size / 2 + 1;
    ui.cv.shape(R::new(cx - h, cy - h, 2 * h + 1, 2 * h + 1), c, |x, y| dist(x - h as f32 - 0.5, y - h as f32 - 0.5));
}

fn circle(x: f32, y: f32, cx: f32, cy: f32, r: f32) -> f32 {
    ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() - r
}

fn capsule(x: f32, y: f32, a: (f32, f32), b: (f32, f32), r: f32) -> f32 {
    let (px, py, dx, dy) = (x - a.0, y - a.1, b.0 - a.0, b.1 - a.1);
    let k = ((px * dx + py * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
    ((px - dx * k).powi(2) + (py - dy * k).powi(2)).sqrt() - r
}

/// a sun: a full disc with eight short round rays, centred on (cx, cy), `size` px wide
pub(crate) fn sun_glyph(ui: &mut Ui, at: (i32, i32), size: i32, c: C) {
    let s = size as f32;
    let (core, r0, r1, rr) = (s * 0.26, s * 0.37, s * 0.46, (s * 0.04).max(1.0));
    sdf(ui, at, size, c, move |x, y| {
        let mut d = circle(x, y, 0.0, 0.0, core);
        for i in 0..8 {
            let a = i as f32 * std::f32::consts::FRAC_PI_4;
            d = d.min(capsule(x, y, (a.cos() * r0, a.sin() * r0), (a.cos() * r1, a.sin() * r1), rr));
        }
        d
    });
}

/// a crescent moon: a disc with a bite taken out of the upper right
pub(crate) fn moon_glyph(ui: &mut Ui, at: (i32, i32), size: i32, c: C) {
    let s = size as f32;
    sdf(ui, at, size, c, move |x, y| circle(x, y, 0.0, 0.0, s * 0.4).max(-circle(x, y, s * 0.2, -s * 0.16, s * 0.33)));
}

/// a cloud (three discs on a flat base), optionally with rain streaks, snow dots or a bolt under it
fn cloud_distance(x: f32, y: f32, s: f32, dy: f32) -> f32 {
    let y = y - dy;
    let base = capsule(x, y, (-s * 0.22, s * 0.1), (s * 0.22, s * 0.1), s * 0.17);
    base.min(circle(x, y, -s * 0.12, -s * 0.02, s * 0.18)).min(circle(x, y, s * 0.1, -s * 0.1, s * 0.22))
}

pub(crate) fn cloud_glyph(ui: &mut Ui, at: (i32, i32), size: i32, c: C, under: &str) {
    let s = size as f32;
    let shift = if under.is_empty() { 0.0 } else { -s * 0.12 };
    let under = under.to_string();
    sdf(ui, at, size, c, move |x, y| {
        let mut d = cloud_distance(x, y, s, shift);
        let w = (s * 0.035).max(0.8);
        match under.as_str() {
            "rain" | "storm" => {
                for i in -1..=1 {
                    let x0 = i as f32 * s * 0.2;
                    d = d.min(capsule(x, y, (x0 + s * 0.05, s * 0.28), (x0 - s * 0.03, s * 0.42), w));
                }
            }
            "snow" => {
                for i in -1..=1 {
                    d = d.min(circle(x, y, i as f32 * s * 0.2, s * 0.35 + (i & 1) as f32 * s * 0.05, w * 1.3));
                }
            }
            "fog" => {
                d = d.min(capsule(x, y, (-s * 0.3, s * 0.3), (s * 0.3, s * 0.3), w)).min(capsule(x, y, (-s * 0.2, s * 0.42), (s * 0.3, s * 0.42), w));
            }
            _ => {}
        }
        d
    });
}

/// the vector glyph of a weather icon name (as `weather::icon` gives); false: no vector drawing, use the pixel icon
pub(crate) fn weather_glyph(ui: &mut Ui, name: &str, at: (i32, i32), size: i32, c: C) -> bool {
    match name {
        "sun" => sun_glyph(ui, at, size, c),
        "moon" => moon_glyph(ui, at, size, c),
        "cloud" => cloud_glyph(ui, at, size, c, ""),
        "rain" | "snow" | "storm" | "fog" => cloud_glyph(ui, at, size, c, name),
        "cloudsun" => {
            let (dx, dy) = (size / 5, size / 6);
            sun_glyph(ui, (at.0 - dx, at.1 - dy), size * 3 / 4, c);
            cloud_glyph(ui, (at.0 + dx / 2, at.1 + dy / 2), size * 3 / 4, c.lerp(ui.t.bg, 0.0), "");
        }
        _ => return false,
    }
    true
}

/// a filled disc of radius `r` centred on (cx, cy), antialiased
pub(crate) fn disc(ui: &mut Ui, at: (i32, i32), r: i32, c: C) {
    sdf(ui, at, 2 * r, c, move |x, y| circle(x, y, 0.0, 0.0, r as f32 - 0.5));
}

/// a filled rounded rectangle, radius `rad`, antialiased on whole pixels
pub(crate) fn rrect(ui: &mut Ui, r: R, rad: i32, c: C) {
    let (hw, hh, rad) = (r.w as f32 / 2.0, r.h as f32 / 2.0, rad as f32);
    ui.cv.shape(r, c, move |x, y| {
        let (qx, qy) = ((x - hw).abs() - (hw - rad), (y - hh).abs() - (hh - rad));
        (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - rad
    });
}

/// the one pixel outline of a rounded rectangle
pub(crate) fn rframe_plain(ui: &mut Ui, r: R, rad: i32, c: C) {
    rframe(ui, r, rad, c, None);
}

/// the rounded frame of a boxed card (radius `rad`, one pixel line) with the span [gap.0, gap.1) of its top edge left open for a caption
fn rframe(ui: &mut Ui, r: R, rad: i32, c: C, gap: Option<(i32, i32)>) {
    let (hw, hh, rad) = (r.w as f32 / 2.0, r.h as f32 / 2.0, rad as f32);
    ui.cv.shape(r, c, move |x, y| {
        if y < 2.0 && gap.is_some_and(|(a, b)| x >= a as f32 && x < b as f32) {
            return 10.0;
        }
        let (qx, qy) = ((x - hw).abs() - (hw - rad), (y - hh).abs() - (hh - rad));
        let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - rad;
        d.abs() - 0.5
    });
}

/// «большая дата»: огромное число дня, вертикально день недели, справа тонкий месяц, время и черта (Neri Condensed / Neri Thin)
pub(crate) fn bigdate(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let tm = local_now();
    let pad = if w.frame { PAD_CARD } else { 4 };
    let p = progress(ui, st, w.id, 0, tm.day, neri_px::motion::FAST);
    let day = format!("{}", tm.day);
    let (day_font, thin) = (pick(w, "Neri Condensed"), pick(w, "Neri Thin"));
    let small = w.size == "s";
    // the weekday runs up the left edge, one column
    let wd = upper(RU_DAY_FULL[tm.wday as usize]);
    let wface = font::px(if small { 12 } else { 14 });
    let (col_w, wlen) = with_font(ui, thin, |ui| (ui.f.line(wface), ui.f.width(wface, &wd) + wd.chars().count() as i32 * 3));
    let big_max = (r.h - 2 * pad).max(40);
    let (dw, big, dlh) = with_font(ui, day_font, |ui| {
        let sizes: &[u16] = match w.size.as_str() {
            "s" => &[88, 80, 72, 64, 56, 48],
            "l" => &[240, 200, 176, 160, 144, 128, 112, 96],
            _ => &[176, 160, 144, 128, 112, 96, 80, 64],
        };
        let face = fit(ui, &day, r.w * 2 / 5, big_max + big_max / 3, sizes);
        (ui.f.width(face, &day), face, ui.f.line(face))
    });
    let top = centre(0, r.h, dlh);
    let day_x = pad + col_w + GAP_INNER * 2;
    with_font(ui, day_font, |ui| ui.text(big, day_x, top, &day, t.text.alpha(0.3 * p)));
    // weekday, centred on the number's height, tops of the letters to the left
    let wy = centre(0, r.h, wlen);
    with_font(ui, thin, |ui| {
        let mut yy = wy + wlen;
        for ch in wd.chars() {
            let cw = ui.f.width(wface, &ch.to_string());
            ui.cv.text_up(ui.f, wface, pad, yy - cw, &ch.to_string(), t.text_dim);
            yy -= cw + 3;
        }
    });
    let x = day_x + dw + GAP_INNER * 3;
    let avail = r.right() - x - pad;
    let mon = upper(RU_MON[(tm.mon - 1) as usize]);
    let (mface, mlh) = with_font(ui, thin, |ui| {
        let f = fit(ui, &mon, avail, 80, if small { &[24, 22, 20, 18, 16] } else { &[44, 40, 36, 32, 28, 24, 20, 16] });
        (f, ui.f.line(f))
    });
    let tmx = format!("{}:{:02}{}", crate::clock::hour_text(&tm), tm.min, crate::clock::ampm(&tm).map(|a| format!(" {a}")).unwrap_or_default());
    let tface = font::px(14);
    let tlh = with_font(ui, thin, |ui| ui.f.line(tface));
    let block = mlh + GAP_INNER + 1 + GAP_INNER + tlh;
    let y0 = centre(0, r.h, block);
    with_font(ui, thin, |ui| {
        ui.text_in(mface, R::new(x, y0, avail, mlh), &mon, t.text);
        ui.cv.fill(R::new(x, y0 + mlh + GAP_INNER, ui.f.width(mface, &mon).min(avail).min(120), 1), t.text.alpha(0.85));
        ui.text_in(tface, R::new(x, y0 + mlh + GAP_INNER * 2 + 1, avail, tlh), &tmx, t.text_dim);
    });
    let _ = c;
}

/// «плита»: тяжёлое крупное время на всю ширину, под ним курсивная дата и ISO-дата (Neri Slab / Neri Serif Italic / Neri Space Mono)
pub(crate) fn slab(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let tm = local_now();
    let pad = if w.frame { PAD_CARD } else { 4 };
    let p = progress(ui, st, w.id, 0, tm.min, neri_px::motion::FAST);
    let hm = format!("{}:{:02}", crate::clock::hour_text(&tm), tm.min);
    let (slab_font, serif, mono) = (pick(w, "Neri Slab"), "Neri Serif Italic", "Neri Space Mono");
    let ap = crate::clock::ampm(&tm);
    let ap_w = if ap.is_some() { 26 } else { 0 };
    let sizes: &[u16] = match w.size.as_str() {
        "s" => &[72, 64, 56, 48, 40],
        "l" => &[200, 176, 160, 144, 128, 112, 96, 80],
        _ => &[144, 128, 112, 104, 96, 88, 80, 72, 64],
    };
    let date_h = if w.date { 34 } else { 0 };
    let (face, tw, lh) = with_font(ui, slab_font, |ui| {
        let f = fit(ui, &hm, r.w - 2 * pad - ap_w, r.h - 2 * pad - date_h, sizes);
        (f, ui.f.width(f, &hm), ui.f.line(f))
    });
    let total = lh + if w.date { GAP_INNER + 24 } else { 0 };
    let y = centre(0, r.h, total.min(r.h));
    with_font(ui, slab_font, |ui| ui.text(face, pad, y, &hm, t.text.alpha(p)));
    if let Some(ap) = ap {
        with_font(ui, mono, |ui| ui.text(font::px(12), pad + tw + GAP_INNER, y + lh - 40.min(lh / 2), ap, t.text_dim));
    }
    if w.date {
        let yy = y + lh + GAP_INNER - 6;
        let s = neri_px::i18n::long_date(crate::i18n::tr(RU_DAY_FULL[tm.wday as usize]), tm.day, (tm.mon - 1) as usize, crate::i18n::tr(RU_MON[(tm.mon - 1) as usize]));
        let sw = with_font(ui, serif, |ui| {
            // the long date at the biggest size that fits the card (names are longer in some languages)
            let face = [30u16, 26, 22, 20, 18].iter().map(|z| font::px(*z)).find(|f| ui.f.width(*f, &s) <= r.w - 2 * pad).unwrap_or(font::px(18));
            ui.text_in(face, R::new(pad, yy, r.w - 2 * pad, ui.f.line(face)), &s, t.text)
        });
        let iso = format!("{}.{:02}.{:02}", tm.year, tm.mon, tm.day);
        with_font(ui, mono, |ui| {
            let iw = ui.f.width(font::px(12), &iso);
            if pad + sw + GAP_INNER * 3 + iw <= r.w - pad {
                ui.text(font::px(12), r.w - pad - iw, yy + 12, &iso, t.text_faint);
            }
        });
    }
    let _ = c;
}

/// «табло»: скруглённая рамка с подписью на кромке, цифры моноширинным шрифтом с разрядкой, дата с разрядкой (Neri Mono)
pub(crate) fn hud(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let tm = local_now();
    let pad = if w.frame { PAD_CARD } else { 6 };
    let mono = pick(w, "Neri Mono");
    let box_r = R::new(1, 6, r.w - 2, r.h - 8);
    let cap = font::px(12);
    let capw = with_font(ui, mono, |ui| ui.f.width(cap, "time"));
    rframe(ui, box_r, 12, c.lerp(t.text, 0.15).alpha(0.55), Some((pad + GAP_INNER - 5, pad + GAP_INNER + capw + 5)));
    with_font(ui, mono, |ui| ui.text(cap, pad + GAP_INNER, 6 - ui.f.line(cap) / 2, "time", c));
    let (h, m) = (format!("{:02}", tm.hour), format!("{:02}", tm.min));
    let date_h = if w.date { 24 } else { 0 };
    let (face, hw, mw, lh) = with_font(ui, mono, |ui| {
        let mut face = font::px(24);
        for sz in [104u16, 96, 88, 80, 72, 64, 56, 48, 40, 32, 24] {
            face = font::px(sz);
            if ui.f.width(face, "00") * 2 + ui.f.width(face, " ") * 2 <= box_r.w - 2 * pad - 8 && ui.f.line(face) + date_h + GAP_INNER * 3 <= box_r.h - 8 {
                break;
            }
        }
        (face, ui.f.width(face, &h), ui.f.width(face, &m), ui.f.line(face))
    });
    let p = progress(ui, st, w.id, 0, tm.min, neri_px::motion::FAST);
    let gap = with_font(ui, mono, |ui| ui.f.width(face, " "));
    let x = centre_x(0, r.w, hw + gap + mw);
    let block = lh + if w.date { GAP_INNER + 16 } else { 0 };
    let y = centre(box_r.y, box_r.h, block);
    with_font(ui, mono, |ui| {
        ui.text(face, x, y, &h, c.alpha(p));
        ui.text(face, x + hw + gap, y, &m, t.text.alpha(p));
    });
    if w.date {
        let s = format!("{} {} {}", upper(RU_DAY_FULL[tm.wday as usize]).chars().take(3).collect::<String>(), tm.day, upper(RU_MON[(tm.mon - 1) as usize]).chars().take(3).collect::<String>());
        let sp = 5;
        let sw = with_font(ui, mono, |ui| ui.f.width(font::px(14), &s)) + (s.chars().count() as i32 - 1) * sp;
        with_font(ui, mono, |ui| {
            crate::clockdesign::spaced(ui, font::px(14), centre_x(0, r.w, sw), y + lh + GAP_INNER, &s, t.text_dim, sp);
        });
    }
}

/// day of the year, 1-based
pub(crate) fn yday(tm: &neri_px::time::Tm) -> u32 {
    let leap = (tm.year % 4 == 0 && tm.year % 100 != 0) || tm.year % 400 == 0;
    let months = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    months.iter().take(tm.mon as usize - 1).sum::<u32>() + tm.day
}

/// «терминал»: строка приглашения, тяжёлое моноширинное время, дата и мигающий курсор (Neri Mono Bold)
pub(crate) fn terminal(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let tm = local_now();
    let pad = if w.frame { PAD_CARD } else { 4 };
    let mono = pick(w, "Neri Mono Bold");
    let small = font::px(12);
    let user = std::env::var("USER").unwrap_or_else(|_| "user".into());
    let host = "neri";
    let hm = format!("{}:{:02}", crate::clock::hour_text(&tm), tm.min);
    let ap = crate::clock::ampm(&tm);
    let (lh_small, face, tw, lh) = with_font(ui, mono, |ui| {
        let sizes: &[u16] = match w.size.as_str() {
            "s" => &[44, 40, 36, 32, 28],
            "l" => &[96, 88, 80, 72, 64, 56],
            _ => &[72, 64, 56, 52, 48, 44, 40],
        };
        let f = fit(ui, &hm, r.w - 2 * pad - 30, r.h / 2, sizes);
        (ui.f.line(small), f, ui.f.width(f, &hm), ui.f.line(f))
    });
    let lines = 1 + if w.date { 2 } else { 0 };
    let total = lh_small + GAP_INNER + lh + if w.date { GAP_INNER + lh_small * 2 + GAP_INNER } else { 0 };
    let _ = lines;
    let y0 = centre(0, r.h, total.min(r.h));
    let prompt = format!("{user}@{host}:~$ date +\"%H:%M\"");
    with_font(ui, mono, |ui| ui.text_in(small, R::new(pad, y0, r.w - 2 * pad, lh_small), &prompt, t.text_dim));
    let p = progress(ui, st, w.id, 0, tm.min, neri_px::motion::FAST);
    let y = y0 + lh_small + GAP_INNER;
    with_font(ui, mono, |ui| ui.text(face, pad, y, &hm, c.alpha(p)));
    if let Some(ap) = ap {
        with_font(ui, mono, |ui| ui.text(small, pad + tw + GAP_INNER, y + lh - lh_small * 2, ap, c));
    }
    if w.date {
        let yd = y + lh + GAP_INNER;
        let wd = crate::i18n::tr(RU_DAY_FULL[tm.wday as usize]).chars().take(3).collect::<String>().to_lowercase();
        let s = format!("{wd} {}-{:02}-{:02}  ·  {}", tm.year, tm.mon, tm.day, crate::tf!("день {}", "day {}", "dia {}", yday(&tm)));
        with_font(ui, mono, |ui| ui.text_in(small, R::new(pad, yd, r.w - 2 * pad, lh_small), &s, t.text_faint));
        let yp = yd + lh_small + GAP_INNER;
        let pr = format!("{user}@{host}:~$");
        let pw = with_font(ui, mono, |ui| ui.text_in(small, R::new(pad, yp, r.w - 2 * pad, lh_small), &pr, t.text_dim));
        if ui.blink {
            ui.cv.fill(R::new(pad + pw + 6, yp + 1, 8, lh_small - 2), c);
        }
    } else if ui.blink {
        ui.cv.fill(R::new(pad + tw + GAP_INNER, y + lh / 4, (lh / 6).max(8), lh / 2), c);
    }
}

/// the four meters of the state card as (name, share 0..1, text)
fn meters(st: &State) -> [(&'static str, f32, String); 4] {
    let s = &st.sys;
    [
        ("процессор", s.cpu, format!("{:.0}%", s.cpu * 100.0)),
        ("память", s.mem, format!("{:.0}%", s.mem * 100.0)),
        ("темп.", ((s.temp - 30.0) / 60.0).clamp(0.0, 1.0), format!("{:.0}°", s.temp)),
        ("диск", s.disk, format!("{:.0}%", s.disk * 100.0)),
    ]
}

/// «кольца»: у каждого показателя кольцо с числом в середине и подписью снизу; кольца заполняются по часовой, когда виджет появляется
pub(crate) fn rings(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let n = if w.size == "s" { 2 } else { 4 };
    let lh = ui.f.line(PX);
    let ro = (((r.w / n as i32) - GAP_INNER * 2) / 2).min((r.h - GAP_INNER - lh) / 2).clamp(14, 48);
    let top = centre(r.y, r.h, 2 * ro + GAP_INNER + lh);
    let col_w = r.w / n as i32;
    let p = progress_spring(ui, st, w.id, 0, 0, neri_px::motion::SLOW);
    for (i, (name, share, val)) in meters(st).iter().take(n).enumerate() {
        let cx = r.x + spread(r.w, 2 * ro, n as i32, i as i32) + ro;
        let cy = top + ro;
        let hot = *share >= 0.8;
        ring(ui, (cx, cy), ro, (ro * 2 / 7).max(4), (share * p).clamp(0.0, 1.0), if hot { crate::widgets::color(&t, "warn") } else { c }, t.text_faint.alpha(0.28));
        // the glyph of the meter in the middle (one pixel row for icon and ring centre), the value under the ring in the ring's colour
        let cell = if ro >= 28 { 2 } else { 1 };
        ui.cv.icon(icon_of(name), cx - cell * 7 / 2, cy - cell * 7 / 2, cell, t.text_dim);
        let col = if hot { crate::widgets::color(&t, "warn") } else { c };
        let tw = ui.w(PX, val);
        ui.text(PX, cx - tw / 2, cy + ro + GAP_INNER, val, col);
        let _ = col_w;
    }
}

/// used and total GiB of the root file system; None when it cannot be read
fn disk_gib() -> Option<(f64, f64)> {
    let c = std::ffi::CString::new("/").ok()?;
    // SAFETY: an all-zero statvfs is a valid value of the C struct (integers).
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: `c` is a NUL-terminated path that lives for the call; statvfs writes only into `s`.
    if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 || s.f_blocks == 0 {
        return None;
    }
    let unit = s.f_frsize as f64 / 1073741824.0;
    Some(((s.f_blocks - s.f_bfree) as f64 * unit, s.f_blocks as f64 * unit))
}

/// «тонкие линии»: на строку значок, имя, подробности справа и тонкая шкала под ними (как список показателей на образце)
pub(crate) fn lines(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let s = &st.sys;
    let gib = |v: f64| format!("{v:.1}");
    let mut rows: Vec<(&str, &str, Option<f32>, String, String)> = vec![];
    let cpu = if s.temp > 0.0 { format!("{:.0}% · {:.0}°C", s.cpu * 100.0, s.temp) } else { format!("{:.0}%", s.cpu * 100.0) };
    rows.push(("cpu", "процессор", Some(s.cpu), String::new(), cpu));
    let swap = if s.swap > 0.0 { format!("{} {:.0}%", crate::i18n::tr("подкачка"), s.swap * 100.0) } else { String::new() };
    rows.push(("ram", "память", Some(s.mem), swap, format!("{} / {:.0} GiB", gib(s.mem_used), s.mem_total)));
    let disk = if w.id == 0 || w.id >= 900 { Some((s.disk as f64 * 512.0, 512.0)) } else { disk_gib() }.map(|(u, t)| format!("{} / {:.0} GiB", gib(u), t)).unwrap_or_else(|| format!("{:.0}%", s.disk * 100.0));
    rows.push(("gauge", "диск", Some(s.disk), String::new(), disk));
    if s.has_gpu && !s.gpu_sleep {
        rows.push(("grid", "видеокарта", Some(s.gpu_load), String::new(), format!("{:.0}% · {:.0}°C", s.gpu_load * 100.0, s.gpu_temp)));
    }
    rows.push(("net", "сеть", None, String::new(), format!("↓ {}/s  ↑ {}/s", crate::sys::rate(s.rx), crate::sys::rate(s.tx))));
    let up = neri_px::time::uptime_secs();
    rows.push(("clock", "работает", None, String::new(), if up >= 86400 { format!("{} {} {} {}", up / 86400, crate::i18n::tr("д"), up % 86400 / 3600, crate::i18n::tr("ч")) } else { format!("{} {} {} {}", up / 3600, crate::i18n::tr("ч"), up % 3600 / 60, crate::i18n::tr("мин")) }));
    let n = if w.cw > 0 && w.ch > 0 {
        // a custom card: as many rows as its height holds at a readable size (32 px a row, two at least)
        ((r.h / 32).max(2) as usize).min(rows.len())
    } else {
        match w.size.as_str() {
            "s" => 3,
            "l" => 6,
            _ => 4,
        }
        .min(rows.len())
    };
    let rh = r.h / n as i32;
    let lh = ui.f.line(PX);
    let p = progress(ui, st, w.id, 0, 0, neri_px::motion::SLOW);
    for (i, (icon, name, share, mid, val)) in rows.iter().take(n).enumerate() {
        let y = r.y + i as i32 * rh;
        let top = centre(y, rh, lh + GAP_INNER + 3);
        ui.cv.icon(icon, r.x, centre(top, lh, 14), 2, t.text_dim);
        let tx = r.x + 14 + GAP_INNER * 2;
        let vw = ui.w(PX, val);
        ui.text(PX, r.right() - vw, top, val, t.text_dim);
        let nw = ui.text_in(PX, R::new(tx, top, (r.right() - vw - tx - GAP_INNER).max(0), lh), name, t.text);
        if !mid.is_empty() {
            let mw = ui.w(PX, mid);
            let mx = r.right() - vw - GAP_INNER * 2 - mw;
            if mx > tx + nw + GAP_INNER {
                ui.text(PX, mx, top, mid, t.text_faint);
            }
        }
        let bar = R::new(r.x, top + lh + GAP_INNER, r.w, 3);
        if *icon == "clock" {
            continue;
        }
        ui.cv.fill(bar, t.text_faint.alpha(0.2));
        if let Some(share) = share {
            let fw = (bar.w as f32 * share.clamp(0.0, 1.0) * p).round() as i32;
            ui.cv.fill(R::new(bar.x, bar.y, fw, bar.h), if *share >= 0.8 { crate::widgets::color(&t, "warn") } else { c });
        }
    }
}

/// «крупная» погода: полоска из трёх частей — векторный значок, большой градус, слово и «ночью» (Neri Medium / Neri Thin)
pub(crate) fn weather_big(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let Some(wt) = crate::weather::ready(st) else {
        crate::widgets::weather(ui, st, w, r, c);
        return;
    };
    let med = pick(w, "Neri Medium");
    let pad = if w.frame { PAD_CARD } else { 4 };
    let sizes: &[u16] = if w.size == "s" { &[44, 40, 36, 32] } else { &[80, 72, 64, 56, 48] };
    let temp = crate::weather::deg(wt.temp);
    let (face, tw, lh) = with_font(ui, med, |ui| {
        let f = fit(ui, &temp, r.w / 3, r.h - 2 * pad, sizes);
        (f, ui.f.width(f, &temp), ui.f.line(f))
    });
    let glyph = (lh * 7 / 8).max(24);
    let cond = crate::i18n::tr(crate::weather::text(wt.code)).to_string();
    let low = wt.days.first().map(|d| format!("{} {}", crate::i18n::tr("ночью"), crate::weather::deg(d.lo)));
    let (cf, sf) = (font::px(if w.size == "s" { 16 } else { 20 }), font::px(14));
    let (cw, sw, cl, sl) = with_font(ui, med, |ui| {
        let a = ui.f.width(cf, &cond);
        let b = low.as_ref().map(|l| ui.f.width(sf, l)).unwrap_or(0).max(ui.f.width(sf, &wt.place));
        (a.max(b), b, ui.f.line(cf), ui.f.line(sf))
    });
    let _ = sw;
    let free = r.w - 2 * pad - glyph - tw - cw;
    let gap = (free / 2).max(GAP_INNER);
    let (gx, tx, cx) = (pad, pad + glyph + gap, pad + glyph + gap + tw + gap);
    let cy = r.y + centre(0, r.h, lh);
    let icon = crate::weather::icon(wt.code, wt.day);
    if !weather_glyph(ui, icon, (r.x + gx + glyph / 2, r.y + centre(0, r.h, glyph) + glyph / 2), glyph, t.text) {
        let cell = (glyph / 7).max(1);
        ui.cv.icon(icon, r.x + gx, r.y + centre(0, r.h, cell * 7), cell, t.text);
    }
    with_font(ui, med, |ui| ui.text(face, r.x + tx, cy, &temp, t.text));
    let block = cl + GAP_INNER + sl;
    let by = r.y + centre(0, r.h, block);
    with_font(ui, med, |ui| ui.text_in(cf, R::new(r.x + cx, by, r.right() - r.x - cx, cl), &cond, t.text));
    let sub = low.unwrap_or_else(|| wt.place.clone());
    with_font(ui, pick(w, "Neri Thin"), |ui| ui.text_in(sf, R::new(r.x + cx, by + cl + GAP_INNER, r.right() - r.x - cx, sl), &sub, t.text_dim));
}

/// «в рамке» календарь: подпись на кромке и месяц внутри
pub(crate) fn cal_boxed(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let pad = if w.frame { PAD_CARD } else { 4 };
    boxed(ui, R::new(2, 0, r.w - 4, r.h - 2), &upper("календарь"), pad, c);
    crate::widgets::calendar(ui, st, R::new(pad, 22, r.w - 2 * pad, r.h - 22 - pad), 0, c, false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centring_uses_whole_pixels_and_the_odd_pixel_goes_below() {
        assert_eq!(centre(10, 20, 8), 16);
        assert_eq!(centre(10, 21, 8), 16, "13 spare px: 6 above, 7 below");
        assert_eq!(centre_x(0, 101, 21), 40);
        // the margin above and below differs by at most one pixel for every size
        for row in 10..60 {
            for h in 1..row {
                let top = centre(0, row, h);
                assert!((row - h - top) - top <= 1 && (row - h - top) >= top, "{row} {h}");
            }
        }
    }

    #[test]
    fn items_are_spread_with_equal_gaps() {
        for total in [200, 201, 257] {
            for n in 2..6 {
                let w = 20;
                let xs: Vec<i32> = (0..n).map(|i| spread(total, w, n, i)).collect();
                let gaps: Vec<i32> = xs.windows(2).map(|p| p[1] - p[0] - w).collect();
                assert!(gaps.iter().all(|g| *g == gaps[0]), "{total} {n}: {gaps:?}");
                assert!(xs[0] == 0 && xs[n as usize - 1] + w <= total);
            }
        }
    }
}

/// «кольцо»: тонкое кольцо часа с точкой на конце дуги, время внутри, справа дата и тонкая шкала года («год на N % вокруг солнца»).
/// Дуга — минуты текущего часа (идёт по часовой, перерисовка раз в минуту: простоя нет); входит плавно при появлении.
pub(crate) fn ring_clock(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let tm = local_now();
    let pad = if w.frame { PAD_CARD } else { 4 };
    let p = progress(ui, st, w.id, 0, tm.min, neri_px::motion::SLOW);
    let ro = ((r.h - 2 * pad) / 2).min((r.w - 2 * pad) / 2).clamp(20, 70);
    let th = (ro / 9).clamp(2, 5);
    let side = r.w - 2 * pad - 2 * ro >= 96;
    let cx = if side { pad + ro } else { centre_x(0, r.w, 2 * ro) + ro };
    let cy = centre(0, r.h, 2 * ro) + ro;
    let frac = (tm.min as f32 / 60.0 * p).clamp(0.0, 1.0);
    ring(ui, (cx, cy), ro, th, frac, c, t.text_faint.alpha(0.28));
    // the dot at the head of the arc
    let a = (frac - 0.25) * std::f32::consts::TAU;
    let mid = ro as f32 - th as f32 / 2.0;
    let (dx, dy) = (cx + (a.cos() * mid).round() as i32, cy + (a.sin() * mid).round() as i32);
    ring(ui, (dx, dy), th + 1, th + 1, 1.0, t.text, t.text);
    let hm = format!("{}:{:02}", crate::clock::hour_text(&tm), tm.min);
    let inner = 2 * ro - 6 * th;
    let face = [56u16, 48, 40, 34, 30, 26, 22, 18, 16, 14].iter().map(|z| font::px(*z)).find(|f| ui.f.width(*f, &hm) <= inner).unwrap_or(font::px(12));
    let (tw, lh) = (ui.f.width(face, &hm), ui.f.line(face));
    ui.text(face, cx - tw / 2, centre(cy - ro, 2 * ro, lh), &hm, t.text.alpha(p));
    if !side {
        return;
    }
    let x = pad + 2 * ro + 2 * GAP_INNER + 4;
    let room = r.w - x - pad;
    let leap = (tm.year % 4 == 0 && tm.year % 100 != 0) || tm.year % 400 == 0;
    let pct = (yday(&tm) * 100 / if leap { 366 } else { 365 }).min(100);
    let mut day = neri_px::i18n::long_date(crate::i18n::tr(RU_DAY_FULL[tm.wday as usize]), tm.day, (tm.mon - 1) as usize, crate::i18n::tr(RU_MON[(tm.mon - 1) as usize]));
    let mut year = crate::tf!("год: {}% пути вокруг солнца", "year: {}% round the sun", "ano: {}% ao redor do sol", pct);
    if ui.w(PX, &year) > room {
        year = crate::tf!("год: {}%", "year: {}%", "ano: {}%", pct);
    }
    let (hh, lh2) = (ui.f.line(font::px(16)), ui.f.line(PX));
    let block = if w.date { hh + GAP_INNER + lh2 + GAP_INNER + 4 } else { lh2 + GAP_INNER + 4 };
    let mut y = centre(0, r.h, block);
    if w.date {
        // a long name that fits at no size: the day and the month only
        if ui.w(font::px(12), &day) > room {
            day = format!("{} {}", tm.day, crate::i18n::tr(RU_MON[(tm.mon - 1) as usize]));
        }
        let face = [16u16, 14, 12].iter().map(|z| font::px(*z)).find(|f| ui.f.width(*f, &day) <= room).unwrap_or(font::px(12));
        ui.text(face, x, y, &day, t.text);
        y += hh + GAP_INNER;
    }
    ui.text(PX, x, y, &year, t.text_dim);
    y += lh2 + GAP_INNER;
    // the year as a thin bar, as long as the text column
    let bar = R::new(x, y, ui.w(PX, &year).min(room).max(60), 2);
    ui.cv.fill(bar, t.text_faint.alpha(0.28));
    ui.cv.fill(R::new(bar.x, bar.y, bar.w * pct as i32 / 100, bar.h), c);
}
