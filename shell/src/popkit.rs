// The shared language of the bar's drop-downs and the Control Center in the Orbit look (video: QuickShellUA). One plate (glass popup token,
// large radius, 1 px glass border, top highlight, soft shadow), one header (icon tile, title, sub text), one caption for sections, one row
// (card with a state), one tile, one slider with a 6 px track. Every popup uses these, so the gaps, radii and centring are the same
// everywhere. Whole pixels only; every icon is centred by `vicon::centre`. The other looks do not call this file: they keep their drawing.

use crate::app::State;
use crate::config::Settings;
use crate::font::{self, PX};
use crate::gfx::{BoxStyle, C, R};
use crate::ui::{Act, Cur, Ui};
use neri_px::tokens::{self, Plate, Tokens};
use neri_px::vicon::{self, St};

/// the popup drawn in the Orbit look (hybrid, pixel and plain keep their own drawing)
pub fn on(st: &State) -> bool {
    st.set.look_id() == neri_px::look::LookId::Orbit
}

pub fn tokens(ui: &Ui, s: &Settings) -> Tokens {
    Tokens::of_theme(&ui.t, if s.radius >= 0 { s.radius } else { tokens::ORBIT_RADIUS })
}

/// the popup's corner radius: its own setting wins over the global one unless the person chose otherwise (overrides.rs)
fn radius_of(s: &Settings, base: i32) -> i32 {
    crate::overrides::effective(s.popup_radius, base, crate::overrides::mode_of(s, crate::overrides::Group::Radius)).max(0)
}

/// the plate of a drop-down: `fr` is the plate itself, the shadow falls outside it
pub fn plate(ui: &mut Ui, st: &State, fr: R, solid: bool) {
    plate_of(ui, st, fr, if solid { Plate::PopupSolid } else { Plate::Popup });
}

/// the same for any plate kind (menus and tooltips use the toast plate: the medium radius)
pub fn plate_of(ui: &mut Ui, st: &State, fr: R, kind: Plate) {
    let s = &st.set;
    let t = tokens(ui, s);
    let p = t.plate(kind);
    let rad = radius_of(s, p.radius);
    if s.popup_blur {
        ui.cv.blur_round(fr, rad);
    }
    let fill = if s.popup_alpha > 0.0 { p.fill.alpha(s.popup_alpha) } else { p.fill };
    ui.cv.style.radius = rad.clamp(0, 255) as u8;
    let mut b = BoxStyle::new(fill, p.border);
    if let (Some(sh), true) = (p.shadow, s.popup_shadow > 0) {
        b = b.shadow(((sh.blur / 4) * s.popup_shadow / 100).max(1));
    }
    ui.cv.pxbox(fr, &b);
    // the 1 px light line along the top edge, inside the corners
    ui.cv.fill(R::new(fr.x + rad, fr.y + 1, (fr.w - 2 * rad).max(0), 1), t.border.highlight);
}

/// an icon of `size` px centred in `cell` (line icon when it exists, the pixel glyph otherwise)
pub fn icon_in(ui: &mut Ui, name: &str, cell: R, size: i32, c: C) {
    if !ui.cv.icon_st(name, cell, size, c, St::FULL) {
        ui.cv.icon_in(name, cell, (size / 7).max(1), c);
    }
}

/// the hover amount of a control, 0..1, gliding over the shared fast token (140 ms; at once with reduce motion), and whether it is pressed
pub fn hot(ui: &mut Ui, st: &State, r: R, enabled: bool) -> (f32, bool) {
    let hov = enabled && ui.hover(r);
    let ms = neri_px::motion::Motion::new(true, st.set.anim_speed.max(0.1), false).fast(neri_px::motion::Group::Hover);
    let k = crate::panel_look::tween(ui, st, (900_000 + r.x, r.y * 8 + r.w), if hov { 1.0 } else { 0.0 }, ms.max(1.0));
    (k.clamp(0.0, 1.0), hov && ui.down)
}

/// a card fill that follows hover and press
pub fn card_fill(t: &Tokens, base: C, (k, down): (f32, bool)) -> C {
    if down { t.glass.card_active } else { base.lerp(t.glass.card_hover, k) }
}

/// a colour used for small text on a see-through plate: lifted until it reaches the guard's contrast against the worst backdrop that can show
/// through (the same rule that lifts the text roles; off with the readability guard)
pub fn safe(ui: &Ui, st: &State, c: C) -> C {
    safe_to(ui, st, c, 7.5)
}

/// `safe` with its own target: tiny faces (the 10 px micro text) lose more contrast to antialiasing
pub fn safe_to(ui: &Ui, st: &State, c: C, min: f32) -> C {
    if !st.set.readability_guard {
        return c;
    }
    let bg = C(0xff00_0000 | (ui.t.bg.0 & 0x00ff_ffff)).lerp(crate::bar::worst_backdrop(&ui.t), 1.0 - crate::theme::SCRIM_FLOOR);
    crate::widgets::readable(c, bg, min)
}

/// a rounded fill (any radius, whole pixels)
pub fn fill(ui: &mut Ui, r: R, rad: i32, c: C) {
    crate::widgetpanel::round_fill(ui, r, rad, c);
}

pub fn ring(ui: &mut Ui, r: R, rad: i32, c: C) {
    crate::widgetpanel::round_ring(ui, r, rad, 1, c);
}

/// height of the header block: the first content starts this far below the top of the body
pub const HEAD_H: i32 = 36;
/// the icon tile of a header
pub const TILE: i32 = 28;

/// header: an accent tile with the icon, the title, a muted sub text and a soft line. Returns the y where the content starts
pub fn head(ui: &mut Ui, st: &State, r: R, icon: &str, title: &str, sub: &str) -> i32 {
    let t = tokens(ui, &st.set);
    let c = t.roles;
    let tile = R::new(r.x, r.y, TILE, TILE);
    fill(ui, tile, t.radii.sm.min(TILE / 2), t.tile_on_fill);
    ring(ui, tile, t.radii.sm.min(TILE / 2), t.tile_on_border);
    icon_in(ui, icon, tile, tokens::size::GLYPH, c.accent);
    let tx = r.x + TILE + 8;
    let w = ui.text_in(PX, R::new(tx, r.y, r.w - TILE - 8, TILE), title, c.text);
    if !sub.is_empty() {
        let sx = tx + w + 8;
        ui.text_in(PX, R::new(sx, r.y, (r.right() - sx).max(0), TILE), sub, t.roles.text_sub);
    }
    ui.cv.fill(R::new(r.x, r.y + TILE + 4, r.w, 1), t.border.soft);
    r.y + HEAD_H
}

/// a section caption: small capitals in the muted colour. Returns the y below it
pub fn caption(ui: &mut Ui, st: &State, x: i32, y: i32, w: i32, text: &str) -> i32 {
    let t = tokens(ui, &st.set);
    let up = crate::i18n::tr(text).to_uppercase();
    ui.text_in(font::px(14), R::new(x, y, w, 20), &up, safe(ui, st, t.roles.text_sub));
    y + 24
}

/// a card behind a block: the card glass, the soft border, the medium radius; the hovered one is lighter
pub fn card(ui: &mut Ui, st: &State, r: R, hover: bool) {
    let t = tokens(ui, &st.set);
    let rad = t.radii.md.min(r.h / 2);
    let h = if hover { 1.0 } else { 0.0 };
    fill(ui, r, rad, t.glass.card.lerp(t.glass.card_hover, h));
    ring(ui, r, rad, t.border.soft.lerp(t.border.glass_hover, h));
}

/// one choice of a list (output, port, input device): a card row with a dot that is filled for the chosen one. `CHOICE_H` high, 2 px between
pub fn choice(ui: &mut Ui, st: &State, r: R, label: &str, on_: bool, act: Act) {
    let t = tokens(ui, &st.set);
    let c = t.roles;
    let hv = hot(ui, st, r, true);
    let rad = t.radii.sm.min(r.h / 2);
    if on_ {
        fill(ui, r, rad, t.tile_on_fill);
        ring(ui, r, rad, t.tile_on_border);
    } else if hv.0 > 0.0 || hv.1 {
        let c0 = if hv.1 { t.glass.card_active } else { t.glass.card_hover };
        fill(ui, r, rad, c0.alpha(c0.a() as f32 / 255.0 * if hv.1 { 1.0 } else { hv.0 }));
    }
    let dot = R::new(r.x + 10, r.y + vicon::centre(r.h, 10), 10, 10);
    if on_ {
        fill(ui, dot, 5, c.accent);
    } else {
        ring(ui, dot, 5, t.border.glass);
    }
    ui.text_in(PX, R::new(r.x + 28, r.y, r.w - 34, r.h), label, if on_ { safe(ui, st, c.accent) } else { c.text });
    ui.zone(r, act, Cur::Pointer);
}

/// a slider with a 6 px track and a 14 px thumb (18 when held), the whole bar a zone for the drag. `v` 0..1; the label and value above
pub fn slider(ui: &mut Ui, st: &State, r: R, label: &str, v: f32, vtext: &str, act: Act) {
    let t = tokens(ui, &st.set);
    let c = t.roles;
    ui.note(neri_px::a11y::Role::Slider, label, vtext, R::new(r.x, r.y, r.w, 40), false, false, true, v);
    ui.text_in(PX, R::new(r.x, r.y, (r.w - 80).max(0), 20), label, c.text);
    ui.text_right(PX, R::new(r.x, r.y, r.w, 20), vtext, safe(ui, st, c.accent));
    let tr = track(R::new(r.x, r.y + 20, r.w, 20));
    bar(ui, &t, tr, v, ui.hover(R::new(r.x, r.y + 18, r.w, 22)));
    ui.zone(R::new(tr.x, r.y + 18, tr.w, 22), act, Cur::Pointer);
}

/// the 6 px track centred in a row of 14+ px
pub fn track(row: R) -> R {
    let h = tokens::size::TRACK_H;
    let th = tokens::size::THUMB;
    R::new(row.x + th / 2, row.y + vicon::centre(row.h, h), (row.w - th).max(0), h)
}

/// the track filled up to `v`, the thumb on the end of the fill
pub fn bar(ui: &mut Ui, t: &Tokens, tr: R, v: f32, hot: bool) {
    let v = v.clamp(0.0, 1.0);
    let th = tokens::size::THUMB;
    fill(ui, tr, tr.h / 2, t.glass.card_active);
    let fw = (tr.w as f32 * v).round() as i32;
    if fw > 0 {
        fill(ui, R::new(tr.x, tr.y, fw.max(tr.h), tr.h), tr.h / 2, t.roles.accent);
    }
    let cx = tr.x + fw;
    let thumb = R::new(cx - th / 2, tr.y + vicon::centre(tr.h, th), th, th);
    fill(ui, thumb, th / 2, if hot { t.accent_hover } else { t.roles.accent });
    ring(ui, thumb, th / 2, t.on_accent.alpha(0.9));
}

/// a quick tile: 30 px icon holder, title, sub line; the lit one has the accent fill and border. `r` is the whole tile (58 high)
#[allow(clippy::too_many_arguments)]
pub fn tile(ui: &mut Ui, st: &State, r: R, icon: &str, title: &str, sub: &str, lit: bool, edge: Option<C>, act: Act) {
    let t = tokens(ui, &st.set);
    let c = t.roles;
    let hv = hot(ui, st, r, true);
    let rad = t.radii.lg.min(r.h / 2);
    fill(ui, r, rad, if lit { t.tile_on_fill.lerp(c.accent.alpha(0.24), hv.0 * 0.5) } else { card_fill(&t, t.glass.card, hv) });
    ring(ui, r, rad, edge.unwrap_or(if lit { t.tile_on_border } else { t.border.soft.lerp(t.border.glass_hover, hv.0) }));
    let holder = R::new(r.x + 12, r.y + vicon::centre(r.h, 30), 30, 30);
    fill(ui, holder, 10, if lit { c.accent } else { c.surface.alpha(0.70) });
    icon_in(ui, icon, holder, tokens::size::ICON, if lit { t.on_accent } else { c.text });
    let tx = holder.right() + 10;
    let tw = (r.right() - tx - 10).max(0);
    let (hi, lo) = (PX, font::px(14));
    let (h1, h2) = (ui.f.line(hi), ui.f.line(lo));
    let ty = r.y + vicon::centre(r.h, h1 + 2 + h2);
    ui.text_in(hi, R::new(tx, ty, tw, h1), title, if lit { safe(ui, st, c.accent) } else { c.text });
    ui.text_in(lo, R::new(tx, ty + h1 + 2, tw, h2), sub, t.roles.text_sub);
    ui.zone(r, act, Cur::Pointer);
}

/// a switch (34 x 18) with its label to the right; `r` is the row (26 high), the switch centred in it
pub fn switch(ui: &mut Ui, st: &State, r: R, label: &str, on_: bool, act: Act) {
    let t = tokens(ui, &st.set);
    let c = t.roles;
    ui.note(neri_px::a11y::Role::Toggle, label, "", r, on_, false, true, 0.0);
    let hov = ui.hover(r);
    let (w, h) = (tokens::size::SWITCH_W, tokens::size::SWITCH_H);
    let sw = R::new(r.x, r.y + vicon::centre(r.h, h), w, h);
    fill(ui, sw, h / 2, if on_ { c.accent } else { t.glass.card_active });
    ring(ui, sw, h / 2, if on_ { c.accent } else if hov { t.border.glass_hover } else { t.border.glass });
    let k = h - 6;
    let kx = if on_ { sw.right() - 3 - k } else { sw.x + 3 };
    fill(ui, R::new(kx, sw.y + 3, k, k), k / 2, if on_ { t.on_accent } else { c.text_sub });
    ui.text_in(PX, R::new(r.x + w + 10, r.y, (r.w - w - 10).max(0), r.h), label, c.text);
    ui.zone(r, act, Cur::Pointer);
}

/// a list row: a card with a 26 px icon holder, the name, a muted note at the right; `on_` = the connected / chosen one (accent card)
#[allow(clippy::too_many_arguments)]
pub fn row(ui: &mut Ui, st: &State, r: R, icon: &str, name: &str, note: &str, on_: bool, enabled: bool, act: Act) {
    let t = tokens(ui, &st.set);
    let c = t.roles;
    let hv = hot(ui, st, r, enabled);
    let rad = t.radii.md.min(r.h / 2);
    fill(ui, r, rad, if on_ { t.tile_on_fill } else { card_fill(&t, t.glass.card, hv) });
    ring(ui, r, rad, if on_ { t.tile_on_border } else { t.border.soft.lerp(t.border.glass_hover, hv.0) });
    let hd = (r.h - 8).min(26);
    let holder = R::new(r.x + 4, r.y + vicon::centre(r.h, hd), hd, hd);
    if !icon.is_empty() {
        fill(ui, holder, 8, if on_ { c.accent } else { c.surface.alpha(0.70) });
        icon_in(ui, icon, holder, tokens::size::GLYPH, if on_ { t.on_accent } else { c.text_sub });
    }
    let nx = holder.right() + 8;
    let nw = ui.w(PX, note);
    ui.text_right(PX, R::new(r.x, r.y, r.w - 10, r.h), note, t.roles.text_sub);
    ui.text_in(PX, R::new(nx, r.y, (r.right() - nx - nw - 18).max(0), r.h), name, if on_ { safe(ui, st, c.accent) } else { c.text });
    ui.zone(r, act, Cur::Pointer);
}

/// two pills side by side (a segmented switch): the active one is the accent card. `r` is the whole control (24 high)
pub fn segmented(ui: &mut Ui, st: &State, r: R, labels: [&str; 2], active: usize, acts: [Act; 2]) {
    let t = tokens(ui, &st.set);
    let c = t.roles;
    fill(ui, r, r.h / 2, t.glass.card);
    ring(ui, r, r.h / 2, t.border.soft);
    for (i, cell) in cells(r.x + 2, r.y + 2, r.w - 4, r.h - 4, 2, 0).into_iter().enumerate() {
        let on_ = i == active;
        let hv = hot(ui, st, cell, !on_);
        if on_ {
            fill(ui, cell, cell.h / 2, c.accent);
        } else if hv.0 > 0.0 {
            fill(ui, cell, cell.h / 2, t.glass.card_hover.alpha(t.glass.card_hover.a() as f32 / 255.0 * hv.0));
        }
        ui.text_center(font::px(14), cell, crate::i18n::tr(labels[i]), if on_ { t.on_accent } else { c.text });
        if !on_ {
            ui.zone(cell, acts[i].clone(), Cur::Pointer);
        }
    }
}

/// a planet of the orbit view
pub struct Planet {
    pub label: String,
    pub icon: &'static str,
    pub ink: C,
    pub on: bool,
    pub act: Act,
}

/// where planet `i` of `n` stands on a ring of radius `rad` about (cx, cy): whole pixels, the first one straight up, evenly spread
pub fn orbit_at(cx: i32, cy: i32, rad: i32, i: usize, n: usize, phase: f32) -> (i32, i32) {
    let a = -std::f32::consts::FRAC_PI_2 + phase + std::f32::consts::TAU * i as f32 / n.max(1) as f32;
    (cx + (rad as f32 * a.cos()).round() as i32, cy + (rad as f32 * a.sin()).round() as i32)
}

/// the orbit view (video: the "solar system" window): a centre planet, up to 6 + 10 + 14 others on three rings, names under them. `r` is the
/// field; a click on a planet runs its action. Rings are 1 px strokes, the connected planets glow in the success colour
pub fn orbits(ui: &mut Ui, st: &State, r: R, centre: (&str, &str), planets: &[Planet]) {
    let t = tokens(ui, &st.set);
    let c = t.roles;
    fill(ui, r, t.radii.md, c.background.alpha(0.55));
    ring(ui, r, t.radii.md, t.border.soft);
    let (cx, cy) = (r.x + r.w / 2, r.y + r.h / 2 - 8);
    let rings = [(70, 6usize), (112, 10), (150, 14)];
    for (rad, _) in rings {
        if rad * 2 + 40 <= r.w.min(r.h + 30) {
            ring(ui, R::new(cx - rad, cy - rad, 2 * rad, 2 * rad), rad, t.border.soft);
        }
    }
    let big = R::new(cx - 26, cy - 26, 52, 52);
    fill(ui, R::new(big.x - 4, big.y - 4, 60, 60), 30, c.accent.alpha(0.14));
    fill(ui, big, 26, c.accent);
    icon_in(ui, centre.0, big, 22, t.on_accent);
    ui.text_center(font::px(14), R::new(cx - 60, big.bottom() + 5, 120, 18), centre.1, c.text_sub);
    let mut i = 0;
    for (ri, (rad, cap)) in rings.iter().enumerate() {
        if rad * 2 + 40 > r.w.min(r.h + 30) {
            break;
        }
        let n = (planets.len() - i).min(*cap);
        for k in 0..n {
            let p = &planets[i + k];
            let (px, py) = orbit_at(cx, cy, *rad, k, n, ri as f32 * 0.35);
            let pr = R::new(px - 17, py - 17, 34, 34);
            let hv = hot(ui, st, pr, true);
            let ink = if p.on { c.success } else { p.ink };
            fill(ui, R::new(pr.x - 3, pr.y - 3, 40, 40), 20, ink.alpha(0.10 + 0.10 * hv.0 + if p.on { 0.08 } else { 0.0 }));
            fill(ui, pr, 17, ink.alpha(0.22));
            ring(ui, pr, 17, ink);
            icon_in(ui, p.icon, pr, 14, ink);
            let w = (ui.w(font::px(14), &p.label) + 6).min(96);
            ui.text_center(font::px(14), R::new(px - w / 2, pr.bottom() + 2, w, 18), &p.label, c.text_sub);
            ui.zone(R::new(px - 22, py - 20, 44, 50), p.act.clone(), Cur::Pointer);
        }
        i += n;
    }
}

/// `n` equal cells across `w` with a gap: returns their rects of height `h` at (x, y). The widths differ by at most one pixel and the gaps are exact
pub fn cells(x: i32, y: i32, w: i32, h: i32, n: i32, gap: i32) -> Vec<R> {
    let n = n.max(1);
    let each = (w - gap * (n - 1)) / n;
    let used = each * n + gap * (n - 1);
    let mut x0 = x + (w - used) / 2;
    (0..n)
        .map(|_| {
            let r = R::new(x0, y, each, h);
            x0 += each + gap;
            r
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_have_equal_gaps_and_sizes() {
        for (w, n, gap) in [(450, 2, 8), (448, 4, 8), (301, 3, 6), (7, 1, 8)] {
            let c = cells(10, 0, w, 58, n, gap);
            assert_eq!(c.len(), n as usize);
            assert!(c.iter().all(|r| r.w == c[0].w), "equal widths {w} {n}");
            for p in c.windows(2) {
                assert_eq!(p[1].x - p[0].right(), gap, "gap {w} {n}");
            }
            // centred in the span to the pixel (the odd leftover pixel goes right)
            let (l, r) = (c[0].x - 10, 10 + w - c.last().unwrap().right());
            assert!((0..=1).contains(&(r - l)), "{l} {r}");
        }
    }

    #[test]
    fn the_track_is_centred_and_the_thumb_sits_on_it() {
        let row = R::new(16, 100, 300, 20);
        let tr = track(row);
        assert_eq!(tr.h, 6);
        // the same space above and below (a 20 px row and a 6 px track leave 7 and 7)
        assert_eq!(tr.y - row.y, row.bottom() - tr.bottom());
        // the thumb's ends stay inside the row at both ends
        assert_eq!(tr.x - row.x, row.right() - tr.right());
        let th = tokens::size::THUMB;
        assert_eq!(tr.y + vicon::centre(tr.h, th) + th / 2, tr.y + tr.h / 2, "thumb centre on the track centre");
    }

    #[test]
    fn icons_centre_in_the_holders() {
        // a 14 px icon in a 24 px tile and a 17 px icon in a 30 px holder: the leftover is split with the odd pixel right/down
        assert_eq!(vicon::centre(24, 14), 5);
        assert_eq!(vicon::centre(30, 17), 6);
        assert_eq!(30 - 17 - vicon::centre(30, 17), 7);
    }
}
