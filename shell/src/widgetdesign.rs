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
fn progress(ui: &mut Ui, st: &State, id: u32, slot: u8, key: u32, ms: f32) -> f32 {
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
    m.ease(p)
}

/// a ring of outer radius `ro` and thickness `th` centred on whole pixel (cx, cy), `frac` of it filled clockwise from the top; antialiased
/// by coverage on whole pixels (no half-pixel strokes: the centre is the middle of pixel (cx, cy))
fn ring(ui: &mut Ui, (cx, cy): (i32, i32), ro: i32, th: i32, frac: f32, on: C, off: C) {
    let mid = ro as f32 - th as f32 / 2.0;
    for py in -ro..=ro {
        for px in -ro..=ro {
            let (fx, fy) = (px as f32, py as f32);
            let d = ((fx * fx + fy * fy).sqrt() - mid).abs() - th as f32 / 2.0;
            let cover = (0.5 - d).clamp(0.0, 1.0);
            if cover <= 0.0 {
                continue;
            }
            let mut a = fx.atan2(-fy);
            if a < 0.0 {
                a += std::f32::consts::TAU;
            }
            let c = if a / std::f32::consts::TAU <= frac { on } else { off };
            ui.cv.fill(R::new(cx + px, cy + py, 1, 1), c.alpha(c.a() as f32 / 255.0 * cover));
        }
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

/// «большая дата»: огромное число дня бледным фоном, справа месяц, время с чертой и день недели
pub(crate) fn bigdate(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let tm = local_now();
    let pad = if w.frame { PAD_CARD } else { 4 };
    let big = font::px(match w.size.as_str() {
        "s" => 80,
        "l" => 160,
        _ => 112,
    });
    let p = progress(ui, st, w.id, 0, tm.day, neri_px::motion::FAST);
    let day = format!("{}", tm.day);
    let dw = ui.f.width(big, &day);
    let dy = centre(0, r.h, ui.f.line(big));
    ui.text(big, pad, dy, &day, t.text.alpha(0.22 * p));
    let x = pad + dw + GAP_INNER * 2;
    let face = font::px(if w.size == "s" { 20 } else { 28 });
    let mon = upper(RU_MON[(tm.mon - 1) as usize]);
    let lh = ui.f.line(face);
    let block = lh + GAP_INNER + 2 + GAP_INNER + 18;
    let y0 = centre(0, r.h, block);
    ui.text_in(face, R::new(x, y0, r.right() - x - pad, lh), &mon, t.text);
    ui.cv.fill(R::new(x, y0 + lh + GAP_INNER, (r.right() - x - pad).min(96), 2), c);
    let tmx = format!("{}:{:02}", crate::clock::hour_text(&tm), tm.min);
    ui.text_in(PX, R::new(x, y0 + lh + GAP_INNER * 2 + 2, r.right() - x - pad, 18), &tmx, t.text_dim);
    if w.date {
        let wd = upper(RU_DAY_FULL[tm.wday as usize]);
        let tx = x + ui.w(PX, &tmx) + GAP_INNER * 2;
        ui.text_in(PX, R::new(tx, y0 + lh + GAP_INNER * 2 + 2, r.right() - x - pad, 18), &wd, t.text_faint);
    }
}

/// «плита»: тяжёлое крупное время, под ним день и дата
pub(crate) fn slab(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let tm = local_now();
    let pad = if w.frame { PAD_CARD } else { 4 };
    let face = font::px(match w.size.as_str() {
        "s" => 56,
        "l" => 104,
        _ => 80,
    });
    let p = progress(ui, st, w.id, 0, tm.min, neri_px::motion::FAST);
    let hm = format!("{}:{:02}", crate::clock::hour_text(&tm), tm.min);
    let tw = ui.text(face, pad, pad, &hm, t.text.alpha(p));
    if let Some(ap) = crate::clock::ampm(&tm) {
        ui.text(PX, pad + tw + GAP_INNER, pad + 8, ap, t.text_dim);
    }
    if w.date {
        let y = pad + ui.f.line(face) + GAP_INNER;
        let s = neri_px::i18n::long_date(crate::i18n::tr(RU_DAY_FULL[tm.wday as usize]), tm.day, (tm.mon - 1) as usize, crate::i18n::tr(RU_MON[(tm.mon - 1) as usize]));
        let w1 = ui.text(font::px(20), pad, y, &s, c);
        let iso = format!("{}.{:02}.{:02}", tm.year, tm.mon, tm.day);
        if pad + w1 + GAP_INNER * 2 + ui.w(PX, &iso) <= r.w - pad {
            ui.text(PX, pad + w1 + GAP_INNER * 2, y + 4, &iso, t.text_faint);
        }
    }
}

/// «табло»: рамка, подпись на кромке, цифры крупно с разрядкой и дата
pub(crate) fn hud(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let tm = local_now();
    let pad = if w.frame { PAD_CARD } else { 6 };
    let box_r = R::new(2, 0, r.w - 4, r.h - 2);
    boxed(ui, box_r, &upper("часы"), pad, c);
    // the digits take most of the box: the biggest face whose two groups and the gap fit
    let mut face = font::px(24);
    for sz in [96u16, 88, 80, 72, 64, 56, 48, 40, 32, 24] {
        face = font::px(sz);
        if ui.f.width(face, "00") * 2 + GAP_INNER * 4 <= box_r.w - 2 * pad && ui.f.line(face) + ui.f.line(PX) * 2 + GAP_INNER * 3 <= box_r.h {
            break;
        }
    }
    let p = progress(ui, st, w.id, 0, tm.min, neri_px::motion::FAST);
    let (h, m) = (format!("{:02}", tm.hour), format!("{:02}", tm.min));
    let gap = GAP_INNER * 4;
    let total = ui.f.width(face, &h) + gap + ui.f.width(face, &m);
    let x = centre_x(0, r.w, total);
    let y = box_r.y + ui.f.line(PX) + GAP_INNER;
    let hw = ui.text(face, x, y, &h, c.alpha(p));
    ui.text(face, x + hw + gap, y, &m, t.text.alpha(p));
    if w.date {
        let s = format!("{} {} {}", upper(RU_DAY_FULL[tm.wday as usize]).chars().take(3).collect::<String>(), tm.day, upper(RU_MON[(tm.mon - 1) as usize]).chars().take(3).collect::<String>());
        let yy = y + ui.f.line(face) + GAP_INNER;
        let sw = ui.w(PX, &s) + s.chars().count() as i32;
        crate::clockdesign::spaced(ui, PX, centre_x(0, r.w, sw), yy, &s, t.text_dim, 1);
    }
}

/// «терминал»: строка приглашения, время, дата и мигающий курсор
pub(crate) fn terminal(ui: &mut Ui, st: &State, w: &Widget, _r: R, c: C) {
    let t = ui.t;
    let tm = local_now();
    let pad = if w.frame { PAD_CARD } else { 4 };
    let lh = ui.f.line(PX);
    ui.text(PX, pad, pad, "$ date +%H:%M", t.text_faint);
    let face = font::px(match w.size.as_str() {
        "s" => 40,
        "l" => 72,
        _ => 56,
    });
    let p = progress(ui, st, w.id, 0, tm.min, neri_px::motion::FAST);
    let hm = format!("{}:{:02}", crate::clock::hour_text(&tm), tm.min);
    let y = pad + lh + GAP_INNER;
    let tw = ui.text(face, pad, y, &hm, c.alpha(p));
    // курсор — клетка высотой с цифры; мигает с общим миганием шелла
    if ui.blink {
        let ch = ui.f.line(face) / 2;
        ui.cv.fill(R::new(pad + tw + GAP_INNER, y + centre(0, ui.f.line(face), ch), 10, ch), c);
    }
    if w.date {
        let s = format!("{} {}-{:02}-{:02}", crate::i18n::tr(RU_DAY_FULL[tm.wday as usize]).chars().take(3).collect::<String>().to_lowercase(), tm.year, tm.mon, tm.day);
        ui.text(PX, pad, y + ui.f.line(face) + GAP_INNER, &s, t.text_dim);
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
    let p = progress(ui, st, w.id, 0, 0, neri_px::motion::SLOW);
    for (i, (name, share, val)) in meters(st).iter().take(n).enumerate() {
        let cx = r.x + spread(r.w, 2 * ro, n as i32, i as i32) + ro;
        let cy = top + ro;
        let hot = *share >= 0.8;
        ring(ui, (cx, cy), ro, (ro * 2 / 7).max(4), share * p, if hot { crate::widgets::color(&t, "warn") } else { c }, t.text_faint.alpha(0.28));
        // the glyph of the meter in the middle (one pixel row for icon and ring centre), the value under the ring in the ring's colour
        let cell = if ro >= 28 { 2 } else { 1 };
        ui.cv.icon(icon_of(name), cx - cell * 7 / 2, cy - cell * 7 / 2, cell, t.text_dim);
        let col = if hot { crate::widgets::color(&t, "warn") } else { c };
        let tw = ui.w(PX, val);
        ui.text(PX, cx - tw / 2, cy + ro + GAP_INNER, val, col);
        let _ = col_w;
    }
}

/// «тонкие линии»: имя слева, число справа, под ними тонкая шкала (как в списке показателей на образце)
pub(crate) fn lines(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let n = match w.size.as_str() {
        "s" => 2,
        _ => 4,
    };
    let rh = r.h / n as i32;
    let p = progress(ui, st, w.id, 0, 0, neri_px::motion::SLOW);
    for (i, (name, share, val)) in meters(st).iter().take(n).enumerate() {
        let y = r.y + i as i32 * rh;
        ui.cv.icon(icon_of(name), r.x, y + centre(0, ui.f.line(PX), 14), 2, t.text_dim);
        ui.text_in(PX, R::new(r.x + 22, y, r.w / 2, 18), name, t.text_dim);
        let vw = ui.w(PX, val);
        ui.text(PX, r.right() - vw, y, val, t.text);
        let bar = R::new(r.x, y + 22, r.w, 3);
        ui.cv.fill(bar, t.text_faint.alpha(0.22));
        ui.cv.fill(R::new(bar.x, bar.y, (bar.w as f32 * share * p).round() as i32, bar.h), if *share >= 0.8 { crate::widgets::color(&t, "warn") } else { c });
    }
}

/// «крупная» погода: большой градус, значок, слово и город
pub(crate) fn weather_big(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let Some(wt) = crate::weather::ready(st) else {
        crate::widgets::weather(ui, st, w, r, c);
        return;
    };
    let face = font::px(if w.size == "s" { 48 } else { 72 });
    let cell = if w.size == "s" { 4 } else { 6 };
    let icon = cell * 7;
    let lh = ui.f.line(face);
    let y = centre(r.y, r.h, lh);
    ui.cv.icon(crate::weather::icon(wt.code, wt.day), r.x, centre(y, lh, icon), cell, c);
    let x = r.x + icon + GAP_INNER * 2;
    let tw = ui.text(face, x, y, &crate::weather::deg(wt.temp), t.text);
    let tx = x + tw + GAP_INNER * 2;
    ui.text_in(PX, R::new(tx, y + 4, r.right() - tx, 18), crate::weather::text(wt.code), t.text);
    if let Some(d) = wt.days.first() {
        ui.text_in(PX, R::new(tx, y + 26, r.right() - tx, 18), &format!("{} {}", crate::i18n::tr("ночью"), crate::weather::deg(d.lo)), t.text_dim);
    }
    ui.text_in(PX, R::new(tx, y + 48, r.right() - tx, 18), &wt.place, t.text_faint);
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
