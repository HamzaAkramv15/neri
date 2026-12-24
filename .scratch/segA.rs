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

/// coverage 0..1 of a pixel centre at signed distance `d` (negative inside): a one pixel antialiased edge
fn cover(d: f32) -> f32 {
    (0.5 - d).clamp(0.0, 1.0)
}

/// paints `dist(x, y)` (signed distance in px from the glyph centre, negative inside) over the square of side `size` centred on (cx, cy)
fn sdf(ui: &mut Ui, (cx, cy): (i32, i32), size: i32, c: C, dist: impl Fn(f32, f32) -> f32) {
    let h = size / 2 + 1;
    for py in -h..=h {
        for px in -h..=h {
            let k = cover(dist(px as f32, py as f32));
            if k > 0.0 {
                ui.cv.fill(R::new(cx + px, cy + py, 1, 1), c.alpha(c.a() as f32 / 255.0 * k));
            }
        }
    }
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

/// the rounded frame of a boxed card (radius `rad`, one pixel line) with the span [gap.0, gap.1) of its top edge left open for a caption
fn rframe(ui: &mut Ui, r: R, rad: i32, c: C, gap: Option<(i32, i32)>) {
    let (hw, hh) = (r.w as f32 / 2.0, r.h as f32 / 2.0);
    let rad = rad as f32;
    for py in 0..r.h {
        for px in 0..r.w {
            let (x, y) = (px as f32 + 0.5 - hw, py as f32 + 0.5 - hh);
            let (qx, qy) = (x.abs() - (hw - rad), y.abs() - (hh - rad));
            let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - rad;
            let k = cover(d.abs() - 0.5);
            if k <= 0.0 || (py <= 1 && gap.is_some_and(|(a, b)| px >= a && px < b)) {
                continue;
            }
            ui.cv.fill(R::new(r.x + px, r.y + py, 1, 1), c.alpha(c.a() as f32 / 255.0 * k));
        }
    }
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
        let sw = with_font(ui, serif, |ui| ui.text(font::px(30), pad, yy, &s, t.text));
        let iso = format!("{}.{:02}.{:02}", tm.year, tm.mon, tm.day);
        with_font(ui, mono, |ui| {
            if pad + sw + GAP_INNER * 3 + ui.f.width(font::px(12), &iso) <= r.w - pad {
                ui.text(font::px(12), r.w - pad - ui.f.width(font::px(12), &iso), yy + 12, &iso, t.text_faint);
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
    let gap = with_font(ui, mono, |ui| ui.f.width(face, " ") * 2);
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
fn yday(tm: &neri_px::time::Tm) -> u32 {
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

