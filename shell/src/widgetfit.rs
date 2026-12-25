// Cards of a custom size (the resize handles): the classic clock, vitals and sky lay themselves out by the real sides of the card instead of
// drawing a set copy and scaling it, so the text stays at its real size (never below the 16 px line) and the card is filled, not centred in space.

use crate::app::State;
use crate::clock::{local_now, RU_DAY_FULL, RU_MON};
use crate::config::Widget;
use crate::font::{self, Face, PX};
use crate::gfx::{C, R};
use crate::ui::Ui;

/// the largest time face (px, step 2) between `lo` and `hi` whose line fits `max_h` and the text fits `max_w`
pub(crate) fn fit_face(ui: &mut Ui, text: &str, max_w: i32, max_h: i32, lo: u16, hi: u16) -> Face {
    let mut s = hi;
    while s > lo {
        let f = font::px(s);
        if ui.f.line(f) <= max_h && ui.f.width(f, text) <= max_w {
            return f;
        }
        s -= 2;
    }
    font::px(lo)
}

fn long_date(tm: &neri_px::time::Tm) -> String {
    neri_px::i18n::long_date(crate::i18n::tr(RU_DAY_FULL[tm.wday as usize]), tm.day, (tm.mon - 1) as usize, crate::i18n::tr(RU_MON[(tm.mon - 1) as usize]))
}

/// the date line that fits `max_w`: the long form, the short one (no weekday) when the long one does not fit
fn date_fit(ui: &mut Ui, tm: &neri_px::time::Tm, max_w: i32) -> String {
    let long = long_date(tm);
    if ui.f.width(PX, &long) <= max_w {
        return long;
    }
    let short = format!("{} {}", tm.day, crate::i18n::tr(RU_MON[(tm.mon - 1) as usize]));
    ui.f.elide(PX, &short, max_w)
}

/// the time as drawn by the clock and the sky: hours, the blinking colon, minutes, the small AM/PM; returns the width
fn time_at(ui: &mut Ui, face: Face, x: i32, y: i32, c: C, blink: bool) -> i32 {
    let t = ui.t;
    let tm = local_now();
    let mut dx = ui.text(face, x, y, &crate::clock::hour_text(&tm), t.text);
    dx += ui.text(face, x + dx, y, ":", if blink && tm.sec % 2 == 1 { t.dim } else { c });
    dx += ui.text(face, x + dx, y, &format!("{:02}", tm.min), t.text);
    if let Some(p) = crate::clock::ampm(&tm) {
        ui.text(PX, x + dx + 6, y + 6, p, t.text_dim);
        dx += 6 + ui.w(PX, p);
    }
    dx
}

fn time_text() -> String {
    let tm = local_now();
    format!("{}:{:02}{}", crate::clock::hour_text(&tm), tm.min, crate::clock::ampm(&tm).map_or(String::new(), |p| format!(" {p}")))
}

fn seconds_bar(ui: &mut Ui, x: i32, y: i32, w: i32, c: C) {
    let t = ui.t;
    let sec = local_now().sec as i32;
    let cw = ((w + 2) / 12 - 2).clamp(4, 44);
    for i in 0..12 {
        let on = i < sec / 5 + 1;
        ui.cv.fill(R::new(x + i * (cw + 2), y, cw, 4), if on { c } else { t.border.fade(0.7) });
    }
}

/// the classic clock in a card of any size. A wide, low card puts the time on the left and the date over the seconds bar on the right; any other
/// card stacks them, the time as large as the card allows
pub(crate) fn clock(ui: &mut Ui, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let tm = local_now();
    let pad = if w.frame { if r.h < 140 { 12 } else { 16 } } else { 4 };
    let inner = R::new(pad, pad, r.w - 2 * pad, r.h - 2 * pad);
    let probe = time_text();
    let extra = (if w.date { 24 } else { 0 }) + (if w.seconds { 10 } else { 0 });
    if inner.w >= inner.h * 2 + 40 && extra > 0 {
        // side by side: the time takes the left, as much as the height allows, but not more than 55 % of the width
        let face = fit_face(ui, &probe, inner.w * 55 / 100, inner.h, 28, 120);
        let tw = time_at(ui, face, inner.x, inner.y + (inner.h - ui.f.line(face)) / 2, c, w.seconds);
        let col = R::new(inner.x + tw + 20, inner.y, inner.right() - inner.x - tw - 20, inner.h);
        let lh = ui.f.line(PX);
        let bar_h = if w.seconds { 4 } else { 0 };
        let block = (if w.date { lh } else { 0 }) + (if w.date && w.seconds { 8 } else { 0 }) + bar_h;
        let mut y = col.y + (col.h - block) / 2;
        if w.date {
            let s = date_fit(ui, &tm, col.w);
            ui.text(PX, col.x, y, &s, t.text_dim);
            y += lh + 8;
        }
        if w.seconds {
            seconds_bar(ui, col.x, y, col.w, c);
        }
        return;
    }
    let face = fit_face(ui, &probe, inner.w, inner.h - extra - 6, 28, 160);
    let lh = ui.f.line(face);
    let block = lh + if extra > 0 { 6 + extra } else { 0 };
    let mut y = inner.y + ((inner.h - block) / 2).max(0);
    time_at(ui, face, inner.x, y, c, w.seconds);
    y += lh + 6;
    if w.date {
        let s = date_fit(ui, &tm, inner.w);
        ui.text(PX, inner.x, y, &s, t.text_dim);
        y += 24;
    }
    if w.seconds {
        seconds_bar(ui, inner.x, y, inner.w, c);
    }
}

/// sky (the time, the date, the weather) in a card of any size. A low card puts the weather to the right of the time; a taller one stacks
/// time, date, a rule and the weather line
pub(crate) fn sky(ui: &mut Ui, st: &State, r: R, c: C) {
    let t = ui.t;
    let tm = local_now();
    let wt = crate::weather::ready(st);
    let probe = time_text();
    if r.h < 140 {
        let pad = if r.h < 80 { 8 } else { 12 };
        let inner = R::new(r.x + pad, r.y + pad, r.w - 2 * pad, r.h - 2 * pad);
        let want_w = if wt.is_some() { inner.w * 58 / 100 } else { inner.w };
        // the date under the time when the card is high enough for a second line
        let with_date = inner.h >= 60;
        let face = fit_face(ui, &probe, want_w, inner.h - if with_date { 24 } else { 0 }, 24, 72);
        let block = ui.f.line(face) + if with_date { 24 } else { 0 };
        let ty = inner.y + (inner.h - block) / 2;
        let tw = time_at(ui, face, inner.x, ty, c, true);
        if with_date {
            let s = date_fit(ui, &tm, want_w);
            ui.text(PX, inner.x, ty + ui.f.line(face) + 4, &s, t.text_dim);
        }
        if let Some(wt) = wt {
            let x = inner.x + tw + 12;
            let room = inner.right() - x;
            if room >= 34 {
                // the weather: a drawn glyph over the degrees (room for a word too only when it is wide enough)
                let deg = crate::weather::deg(wt.temp);
                let big = room >= 90;
                let (g, df) = if big { (34, font::px(28)) } else { (22, PX) };
                let dw = ui.f.width(df, &deg);
                let col_h = g + 4 + ui.f.line(df);
                let y = inner.y + (inner.h - col_h) / 2;
                let name = crate::weather::icon(wt.code, wt.day);
                let cx = x + room / 2;
                if !crate::widgetdesign::weather_glyph(ui, name, (cx, y + g / 2), g, c) {
                    ui.cv.icon(name, cx - 7, y + 4, 2, c);
                }
                ui.cv.text(ui.f, df, cx - dw / 2, y + g + 4, &deg, t.text);
            }
        }
        return;
    }
    let pad = 16;
    let inner = R::new(r.x + pad, r.y + pad - 2, r.w - 2 * pad, r.h - 2 * pad + 2);
    // time, date and (with the weather) the rule and the weather line; the face shrinks until all of it fits the height
    let below = 24 + if wt.is_some() { 10 + 40 } else { 0 };
    let face = fit_face(ui, &probe, inner.w, inner.h - below - 4, 32, 96);
    let lh = ui.f.line(face);
    let block = lh + 4 + below;
    let mut y = inner.y + ((inner.h - block) / 2).max(0);
    time_at(ui, face, inner.x, y, c, true);
    y += lh + 4;
    let s = date_fit(ui, &tm, inner.w);
    ui.text(PX, inner.x, y, &s, t.text_dim);
    y += 24;
    let Some(wt) = wt else { return };
    ui.cv.fill(R::new(inner.x, y, inner.w, 1), t.border);
    y += 10;
    let name = crate::weather::icon(wt.code, wt.day);
    if !crate::widgetdesign::weather_glyph(ui, name, (inner.x + 14, y + 14), 26, c) {
        ui.cv.icon(name, inner.x, y + 1, 3, c);
    }
    let f32_ = font::px(32);
    let tw = ui.cv.text(ui.f, f32_, inner.x + 34, y - 2, &crate::weather::deg(wt.temp), t.text);
    let tx = inner.x + 34 + tw + 12;
    ui.text_in(PX, R::new(tx, y, inner.right() - tx, 18), crate::weather::text(wt.code), t.text_dim);
    ui.cv.text_in(ui.f, PX, R::new(tx, y + 18, inner.right() - tx, 18), &wt.place, t.text_faint);
}

/// weather in a card that is taller than wide: the headline stacked and centred, then the forecast days as rows (as many as fit)
pub(crate) fn weather_tall(ui: &mut Ui, wt: &crate::weather::Weather, r: R, c: C) {
    let t = ui.t;
    let lh = ui.f.line(PX);
    let g = (r.w * 40 / 100).clamp(28, 64) / 2 * 2;
    let face = fit_face(ui, &crate::weather::deg(wt.temp), r.w - 24, 64, 32, 64);
    let fl = ui.f.line(face);
    let row = 26;
    let head_h = g + 8 + fl + 4 + 2 * lh + 2;
    let free = r.h - 2 * 12 - head_h;
    let n = if free >= row + 14 { ((free - 14) / row).min(wt.days.len() as i32).max(0) } else { 0 };
    let block = head_h + if n > 0 { 14 + n * row } else { 0 };
    let mut y = r.y + ((r.h - block) / 2).max(10);
    let cx = r.x + r.w / 2;
    let name = crate::weather::icon(wt.code, wt.day);
    if !crate::widgetdesign::weather_glyph(ui, name, (cx, y + g / 2), g, c) {
        ui.cv.icon(name, cx - 14, y + g / 2 - 14, 4, c);
    }
    y += g + 8;
    let deg = crate::weather::deg(wt.temp);
    let dw = ui.f.width(face, &deg);
    ui.cv.text(ui.f, face, cx - dw / 2, y, &deg, t.text);
    y += fl + 4;
    ui.text_center(PX, R::new(r.x + 8, y, r.w - 16, lh), crate::weather::text(wt.code), t.text_dim);
    ui.cv.text_center(ui.f, PX, R::new(r.x + 8, y + lh + 2, r.w - 16, lh), &wt.place, t.text_faint);
    y += 2 * lh + 2;
    if n > 0 {
        y += 14;
        ui.cv.fill(R::new(r.x + 14, y - 8, r.w - 28, 1), t.border);
        for (i, d) in wt.days.iter().take(n as usize).enumerate() {
            let b = R::new(r.x + 14, y + i as i32 * row, r.w - 28, row);
            // a narrow card: the name and the high only; the glyph and the low come with width
            let wide = b.w >= 260;
            let hl = if wide { format!("{} {}", crate::weather::deg(d.hi), crate::weather::deg(d.lo)) } else { crate::weather::deg(d.hi) };
            let hw = ui.w(PX, &hl);
            let name_w = b.w - hw - 8 - if wide { 28 } else { 0 };
            ui.text_in(PX, R::new(b.x, b.y + (row - lh) / 2, name_w, lh), crate::weather::day_name(i, d), t.text_dim);
            if wide {
                let dn = crate::weather::icon(d.code, true);
                let gx = b.right() - hw - 22;
                if !crate::widgetdesign::weather_glyph(ui, dn, (gx, b.y + row / 2), 16, c) {
                    ui.cv.icon(dn, gx - 7, b.y + row / 2 - 7, 2, c);
                }
            }
            ui.cv.text(ui.f, PX, b.right() - hw, b.y + (row - lh) / 2, &hl, t.text_faint);
        }
    }
}

/// the music card in a tall card: the cover as large as the height allows, the title (a step larger) and the artist beside it, under both the
/// buttons with the position bar and times, at the bottom the visualiser
pub(crate) fn media_tall(ui: &mut Ui, st: &State, r: R, style: &str, c: C, times: bool, art: Option<&crate::gfx::Img>) {
    use crate::ui::{Act, Cur, Tone};
    let t = ui.t;
    let m = &st.media;
    let lh = ui.f.line(PX);
    let viz_h = if style != "off" { 30 } else { 0 };
    let ctrl_h = 24;
    let gap = 12;
    let area_h = r.h - viz_h - ctrl_h - gap;
    let side = area_h.clamp(64, 200).min(r.w * 45 / 100).max(48);
    let a = R::new(r.x, r.y + (area_h - side) / 2, side, side);
    match art {
        Some(img) => {
            ui.cv.image_scaled(img, a, 1.0);
            ui.cv.outline(a, t.border, 1);
        }
        None => {
            ui.cv.fill(a, t.surface.lerp(c, 0.16));
            ui.cv.outline(a, c.alpha(0.35), 1);
            let g = ((side * 2 / 5) & !1).max(16);
            ui.cv.icon_px("music", a.x + (a.w - g) / 2, a.y + (a.h - g) / 2, g, c);
        }
    }
    let x = a.right() + 16;
    let tw = r.right() - x;
    let tf = font::px(if tw >= 180 { 24 } else { 20 });
    let tl = ui.f.line(tf);
    let who = if m.artist.is_empty() { &m.player } else { &m.artist };
    let block = tl + 4 + lh;
    let ty = r.y + (area_h - block) / 2;
    ui.cv.text_in(ui.f, tf, R::new(x, ty, tw, tl), &m.title, t.text_hi);
    ui.text_in(PX, R::new(x, ty + tl + 4, tw, lh), who, t.text);
    let by = r.y + area_h + gap;
    ui.button(R::new(r.x, by, 28, 22), "", "prev", Tone::Ghost, false, true, Act::MediaPrev);
    ui.button(R::new(r.x + 32, by, 34, 22), "", if m.playing() { "pause" } else { "play" }, Tone::Primary, false, true, Act::MediaPlay);
    ui.button(R::new(r.x + 70, by, 28, 22), "", "next", Tone::Ghost, false, true, Act::MediaNext);
    if m.length > 0.0 {
        let mut px0 = r.x + 112;
        let mut pw = r.right() - px0;
        if times && pw > 150 {
            let (ea, eb) = (crate::widgets::mmss(m.now_pos()), crate::widgets::mmss(m.length));
            let (wa, wb) = (ui.f.width(PX, &ea), ui.f.width(PX, &eb));
            ui.cv.text_in(ui.f, PX, R::new(px0, by, wa, 22), &ea, t.text);
            ui.cv.text_in(ui.f, PX, R::new(r.right() - wb, by, wb, 22), &eb, t.text);
            px0 += wa + 8;
            pw = r.right() - wb - 8 - px0;
        }
        if pw > 40 {
            let k = st.seek.unwrap_or((m.now_pos() / m.length) as f32).clamp(0.0, 1.0);
            let zr = R::new(px0, by, pw, 22);
            let hov = ui.hover(zr) || st.seek.is_some();
            ui.cv.fill(R::new(px0, by + 10, pw, 2), if hov { t.text_faint } else { t.border });
            ui.cv.fill(R::new(px0, by + 10, (pw as f32 * k) as i32, 2), c);
            ui.cv.fill(R::new(px0 + (pw as f32 * k) as i32 - 2, by + if hov { 7 } else { 8 }, 4, if hov { 8 } else { 6 }), t.ember);
            ui.zone(zr, Act::MediaSeek, Cur::Pointer);
            if m.playing() {
                ui.anim = false;
            }
        }
    }
    if viz_h > 0 {
        crate::widgets::viz(ui, R::new(r.x, r.bottom() - viz_h + 6, r.w, viz_h - 6), &st.viz, style, c, st.viz.is_empty() || !m.playing());
    }
}
