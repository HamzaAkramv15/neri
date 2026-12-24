// The card of the Orbit pages (SPEC.md C7): an icon tile, a bold name, a coloured category tag, a short description, a size line and a
// full-width outlined button. One helper draws it for every gallery (widgets, themes, cursors, modules); callers give translated text.

use crate::gfx::{BoxStyle, C, R};
use crate::setchrome::icon_tile;
use crate::ui::{Act, Cur, Ui};
use neri_px::font::{bold, PX};

pub const CARD_H: i32 = 184;
pub const GAP: i32 = 12;
const PAD: i32 = 14;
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
    let hov = ui.hover(r);
    ui.cv.pxbox(r, &BoxStyle { notch: 2, ..BoxStyle::new(t.surface.alpha(if hov { 0.8 } else { 0.6 }), if hov { t.red.alpha(0.5) } else { t.border.alpha(0.45) }) });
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
