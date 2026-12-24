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
    let disk = disk_gib().map(|(u, t)| format!("{} / {:.0} GiB", gib(u), t)).unwrap_or_else(|| format!("{:.0}%", s.disk * 100.0));
    rows.push(("gauge", "диск", Some(s.disk), String::new(), disk));
    if s.has_gpu && !s.gpu_sleep {
        rows.push(("grid", "видеокарта", Some(s.gpu_load), String::new(), format!("{:.0}% · {:.0}°C", s.gpu_load * 100.0, s.gpu_temp)));
    }
    rows.push(("net", "сеть", None, String::new(), format!("↓ {}/s  ↑ {}/s", crate::sys::rate(s.rx), crate::sys::rate(s.tx))));
    let up = neri_px::time::uptime_secs();
    rows.push(("clock", "работает", None, String::new(), if up >= 86400 { format!("{} {} {} {}", up / 86400, crate::i18n::tr("д"), up % 86400 / 3600, crate::i18n::tr("ч")) } else { format!("{} {} {} {}", up / 3600, crate::i18n::tr("ч"), up % 3600 / 60, crate::i18n::tr("мин")) }));
    let n = match w.size.as_str() {
        "s" => 3,
        "l" => 6,
        _ => 5,
    }
    .min(rows.len());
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

