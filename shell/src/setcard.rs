// The card of the Orbit pages (SPEC.md C7): an icon tile, a bold name, a coloured category tag, a short description, a size line and a
// full-width outlined button. One helper draws it for every gallery (widgets, themes, cursors, modules); callers give translated text.

use crate::gfx::{BoxStyle, C, R};
use crate::setchrome::icon_tile;
use crate::ui::{Act, Cur, Ui};
use neri_px::font::{bold, PX};

pub const CARD_H: i32 = 184;
pub const GAP: i32 = 12;
const PAD: i32 = 14;
/// how far a hovered card rises
const LIFT: i32 = 2;
/// odd on purpose: the icon is 21 px (cell 3) and an odd tile centres it on whole pixels
pub const TILE: i32 = 43;

pub struct Spec<'a> {
    pub icon: &'a str,
    pub name: &'a str,
    pub tag: &'a str,
    pub tag_ink: C,
    pub text: &'a str,
    pub meta: &'a str,
    pub button: &'a str,
    pub act: Act,
    /// a small count chip in the corner (how many are already on the desktop)
    pub badge: Option<String>,
}

/// columns and card width for a body of width `w` (three columns from 640 px, else two)
pub fn grid(w: i32) -> (i32, i32) {
    let cols = if w >= 640 { 3 } else { 2 };
    (cols, (w - (cols - 1) * GAP) / cols)
}

/// the rectangle of card number `i` in a grid starting at (x, y)
pub fn slot(x: i32, y: i32, w: i32, i: i32) -> R {
    let (cols, cw) = grid(w);
    R::new(x + (i % cols) * (cw + GAP), y + (i / cols) * (CARD_H + GAP), cw, CARD_H)
}

/// height of a grid of `n` cards
pub fn grid_h(n: i32, w: i32) -> i32 {
    let (cols, _) = grid(w);
    let rows = (n + cols - 1) / cols;
    if rows == 0 { 0 } else { rows * (CARD_H + GAP) - GAP }
}

pub fn card(ui: &mut Ui, r: R, s: &Spec) {
    let t = ui.t;
    // hover lifts the card by 2 px and brightens its plate and rim (shared motion: FOLLOW_MS, out-cubic)
    let (h, run) = neri_px::motion::follow_hover((r.x, r.y), if ui.hover(r) { 1.0 } else { 0.0 });
    ui.anim |= run;
    let r = R::new(r.x, r.y - (h * LIFT as f32).round() as i32, r.w, r.h);
    ui.cv.pxbox(r, &BoxStyle { notch: 2, ..BoxStyle::new(t.surface.alpha(0.6 + 0.2 * h), t.border.alpha(0.45 + 0.1 * h).lerp(t.red.alpha(0.6), h)) });
    let tile = R::new(r.x + PAD, r.y + PAD, TILE, TILE);
    icon_tile(ui, tile, s.icon, t.red.alpha(0.16), t.red);
    let tx = tile.right() + 10;
    let tw = r.right() - PAD - tx;
    ui.cv.text_in(ui.f, bold(18), R::new(tx, r.y + PAD + 1, tw, 22), s.name, t.text_hi);
    ui.cv.text_in(ui.f, PX, R::new(tx, r.y + PAD + 23, tw, 18), s.tag, s.tag_ink);
    ui.cv.text_wrap(ui.f, PX, R::new(r.x + PAD, r.y + PAD + TILE + 10, r.w - 2 * PAD, 40), s.text, t.text_dim, 2);
    let btn = R::new(r.x + PAD, r.bottom() - PAD - 32, r.w - 2 * PAD, 32);
    ui.cv.text_in(ui.f, PX, R::new(r.x + PAD, btn.y - 24, r.w - 2 * PAD, 18), s.meta, t.text_faint);
    let bh = ui.hover(btn);
    ui.cv.pxbox(btn, &BoxStyle { notch: 1, ..BoxStyle::new(if bh { t.red.alpha(0.2) } else { t.red.alpha(0.06) }, t.red.alpha(if bh { 0.9 } else { 0.6 })) });
    ui.cv.text_center(ui.f, PX, btn, s.button, t.red);
    ui.note(neri_px::a11y::Role::Button, s.button, s.name, btn, false, false, true, 0.0);
    ui.zone(btn, s.act.clone(), Cur::Pointer);
    if let Some(b) = &s.badge {
        let bw = ui.f.width(PX, b) + 14;
        let br = R::new(r.right() - PAD - bw, r.y + PAD + 2, bw, 20);
        ui.cv.pxbox(br, &BoxStyle { notch: 32, ..BoxStyle::new(t.red.alpha(0.18), crate::theme::CLEAR) });
        ui.cv.text_center(ui.f, PX, br, b, t.red);
    }
}

/// a theme as a small window: three dots, a sidebar block, text bars and a button in the theme's own colours (the preview tile of the libraries)
pub const TILE_H: i32 = 112;

pub fn theme_tile(ui: &mut Ui, r: R, accent: u32, light: bool, name: &str, sel: bool) {
    let t = ui.t;
    let th = neri_px::theme::Theme::new(accent, 1.0, 1.0, 0.0, 1.0, light);
    let ac = C(0xff000000 | accent);
    let (h, run) = neri_px::motion::follow_hover((r.x, r.y), if ui.hover(r) { 1.0 } else { 0.0 });
    ui.anim |= run;
    let r = R::new(r.x, r.y - (h * LIFT as f32).round() as i32, r.w, r.h);
    let line = if sel { ac } else { t.border.alpha(0.5).lerp(ac.alpha(0.7), h) };
    ui.cv.pxbox(r, &BoxStyle { notch: 2, stroke: if sel { 2 } else { 1 }, ..BoxStyle::new(t.surface.alpha(0.6), line) });
    // the window
    let w = R::new(r.x + 10, r.y + 10, r.w - 20, r.h - 44);
    ui.cv.pxbox(w, &BoxStyle { notch: 1, ..BoxStyle::new(th.panel, th.border) });
    for (i, c) in [th.err, th.warn, th.ok].into_iter().enumerate() {
        ui.cv.pxbox(R::new(w.x + 8 + i as i32 * 9, w.y + 7, 6, 6), &BoxStyle { notch: 32, ..BoxStyle::new(c, crate::theme::CLEAR) });
    }
    ui.cv.pxbox(R::new(w.x + 8, w.y + 20, 22, w.h - 28), &BoxStyle { notch: 1, ..BoxStyle::new(th.surface_hi, crate::theme::CLEAR) });
    let bx = w.x + 38;
    let bw = w.right() - 8 - bx;
    for (i, (f, c)) in [(0.9, ac), (0.65, th.text_dim), (0.8, th.text_dim), (0.45, th.text_dim)].into_iter().enumerate() {
        ui.cv.pxbox(R::new(bx, w.y + 21 + i as i32 * 9, (bw as f32 * f) as i32, 4), &BoxStyle { notch: 32, ..BoxStyle::new(c, crate::theme::CLEAR) });
    }
    ui.cv.pxbox(R::new(w.right() - 8 - 26, w.bottom() - 13, 26, 6), &BoxStyle { notch: 32, ..BoxStyle::new(ac, crate::theme::CLEAR) });
    ui.cv.text_center(ui.f, PX, R::new(r.x + 8, r.bottom() - 30, r.w - 16, 24), name, if sel { t.text_hi } else { t.text_dim });
}

/// height of a metric card
pub const STAT_H: i32 = 104;

/// a metric card of the reference (System > Graphics): a coloured tick, a caption, the value large and bold, a helper line and a thin bar.
/// `value` is None when the reading is not available: it then says so instead of showing 0
pub fn stat(ui: &mut Ui, r: R, tick: C, caption: &str, value: Option<&str>, sub: &str, frac: Option<f32>) {
    let t = ui.t;
    ui.cv.pxbox(r, &BoxStyle { notch: 2, ..BoxStyle::new(t.surface.alpha(0.6), t.border.alpha(0.45)).shadow(1) });
    ui.cv.pxbox(R::new(r.x + PAD, r.y + PAD, 3, 16), &BoxStyle { notch: 32, ..BoxStyle::new(tick, crate::theme::CLEAR) });
    ui.cv.text_in(ui.f, PX, R::new(r.x + PAD + 10, r.y + PAD - 2, r.w - 2 * PAD - 10, 20), caption, t.text);
    let na = crate::tf!("Нет данных", "Not available", "Indisponível");
    match value {
        Some(v) => ui.cv.text(ui.f, neri_px::font::bold(28), r.x + PAD, r.y + 36, v, t.text_hi),
        None => ui.cv.text(ui.f, neri_px::font::bold(22), r.x + PAD, r.y + 40, &na, t.text_faint),
    };
    ui.cv.text_in(ui.f, PX, R::new(r.x + PAD, r.y + 72, r.w - 2 * PAD, 18), sub, t.text_faint);
    if let Some(f) = frac {
        let tr = R::new(r.x + PAD, r.bottom() - 12, r.w - 2 * PAD, 4);
        ui.cv.pxbox(tr, &BoxStyle { notch: 32, ..BoxStyle::new(t.surface_hi, crate::theme::CLEAR) });
        let w = ((tr.w as f32 * f.clamp(0.0, 1.0)).round() as i32).max(if f > 0.0 { 4 } else { 0 });
        if w > 0 {
            ui.cv.pxbox(R::new(tr.x, tr.y, w, tr.h), &BoxStyle { notch: 32, ..BoxStyle::new(tick, crate::theme::CLEAR) });
        }
    }
}

/// height of one row of a radio list
pub const RADIO_H: i32 = 36;

/// a "one of" list as radio cards (output devices, ports, inputs): a muted 14 px title, then one card per choice with a round radio mark, the
/// chosen card tinted with the accent and its label bold. Returns the y under the list. Lists of fewer than two rows draw nothing.
pub fn radio_list(ui: &mut Ui, at: (i32, i32, i32), title: &str, rows: &[(String, String)], cur: &str, act: impl Fn(String) -> Act) -> i32 {
    let (x, mut y, w) = at;
    if rows.len() < 2 {
        return y;
    }
    let t = ui.t;
    ui.cv.text_in(ui.f, PX, R::new(x, y, w, 20), (ui.tr)(title), t.text_dim);
    y += 26;
    for (name, label) in rows.iter().take(8) {
        let on = name == cur;
        let r = R::new(x, y, w, RADIO_H - 4);
        let hov = ui.hover(r);
        let (hk, run) = neri_px::motion::follow_hover((r.x, r.y + 3_000_000), if hov { 1.0 } else { 0.0 });
        ui.anim |= run;
        let fill = if on { t.red.alpha(0.14) } else { t.surface_hi.alpha(0.18 + 0.3 * hk) };
        let line = if on { t.red.alpha(0.6) } else { t.border.alpha(0.35 + 0.3 * hk) };
        ui.cv.pxbox(r, &BoxStyle { notch: 2, ..BoxStyle::new(fill, line) });
        // the radio mark: a ring, with a filled dot inside when chosen
        let m = R::new(r.x + 12, r.cy() - 8, 16, 16);
        ui.cv.pxbox(m, &BoxStyle { notch: 32, stroke: 2, ..BoxStyle::new(crate::theme::CLEAR, if on { t.red } else { t.text_faint }) });
        if on {
            ui.cv.pxbox(R::new(m.x + 4, m.y + 4, 8, 8), &BoxStyle { notch: 32, ..BoxStyle::new(t.red, crate::theme::CLEAR) });
        }
        let f = if on { neri_px::font::PXB } else { PX };
        let label = ui.f.elide(f, label, r.w - 52);
        ui.cv.text_in(ui.f, f, R::new(r.x + 40, r.y, r.w - 52, r.h), &label, if on { t.text_hi } else { t.text });
        ui.note(neri_px::a11y::Role::Button, &label, "", r, on, on, true, 0.0);
        ui.zone(r, act(name.clone()), Cur::Pointer);
        y += RADIO_H;
    }
    y + 6
}
