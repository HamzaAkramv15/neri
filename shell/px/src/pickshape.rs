// The one place where the colour picker, the loupe and the eyedropper draw round things (discs, rings, pills, rounded pictures). Everything
// else in those files calls these functions, so when the shared shape API of neri_px lands this file alone is switched over to it.
// i18n: none

use crate::gfx::{C, R};
use crate::ui::{Action, Ui};

/// a filled rounded rectangle (a pill when `rad` is half the height)
pub fn fill<A: Action>(ui: &mut Ui<A>, r: R, rad: i32, c: C) {
    ui.cv.rounded(r, rad.min(r.w / 2).min(r.h / 2).max(0), c);
}

/// a filled disc
pub fn disc<A: Action>(ui: &mut Ui<A>, r: R, c: C) {
    fill(ui, r, r.w.min(r.h) / 2, c);
}

/// a ring of `bw` px inside `r`
pub fn ring<A: Action>(ui: &mut Ui<A>, r: R, rad: i32, bw: i32, c: C) {
    ui.cv.round_ring(r, rad.min(r.w / 2).min(r.h / 2), bw, c);
}

/// a soft drop shadow under a rounded shape
pub fn shadow<A: Action>(ui: &mut Ui<A>, r: R, rad: i32, c: C) {
    fill(ui, R::new(r.x - 1, r.y + 2, r.w + 2, r.h + 1), rad + 1, c);
}

/// a picture (premultiplied ARGB, `r.w` x `r.h`) put on the canvas as it is
pub fn picture<A: Action>(ui: &mut Ui<A>, px: &[u32], r: R) {
    ui.cv.image_smooth(px, r.w, r.h, r);
}
