// The colour kinds of the wallpaper palette, shown as what they will give: under "scheme of the palette from the wallpaper" each of the five kinds is a tile
// with its swatches computed from the CURRENT wallpaper (the video's Themes and palette pages do the same). The swatches are made on a quiet thread from the
// cached thumbnail (the same one the deck uses) when the colour page opens, and answer with Msg::SchemePrev; until they arrive, or when the wallpaper has no
// colour to show, the page keeps its old single button. Nothing here runs on the UI thread and nothing runs while the page is closed.
// i18n: none (the names are wall::SCHEMES, translated where they are drawn)

use crate::app::{App, Msg, SKind, State};
use crate::gfx::{BoxStyle, C, R};
use crate::ui::{Act, Cur, Ui};
use neri_px::font::PX;
use std::os::unix::fs::MetadataExt;

/// the swatches of every kind in `wall::SCHEMES` order (an empty list for a kind that found no colour)
pub type Kinds = Vec<Vec<[u8; 3]>>;

const TILE_H: i32 = 46;
const GAP: i32 = 8;
const COLS: i32 = 3;

/// the five kinds' swatches of one picture (reads the thumbnail; None: unreadable)
pub fn kinds_of(path: &std::path::Path) -> Option<Kinds> {
    let md = std::fs::metadata(path).ok()?;
    let t = crate::icons::thumb(path, md.mtime(), 192)?;
    let img = crate::icons::from_rgba(&t);
    Some(crate::wall::SCHEMES.iter().map(|(id, _)| crate::wallpal::palette_of_img(&img, id).swatches).collect())
}

impl App {
    /// called when the colour page opens: read the swatches of the wallpaper in use
    pub fn scheme_prev_load(&mut self) {
        let Some(p) = crate::wall::source(&self.st) else {
            self.st.scheme_prev.clear();
            return;
        };
        let tx = self.tx.clone();
        let _ = std::thread::Builder::new().name("scheme-preview".into()).spawn(move || {
            crate::wall::idle_priority();
            let _ = tx.send(Msg::SchemePrev(kinds_of(&p).unwrap_or_default()));
        });
    }

    pub fn scheme_prev_ready(&mut self, k: Kinds) {
        if self.st.scheme_prev != k {
            self.st.scheme_prev = k;
            self.dirty(&SKind::Modal);
        }
    }
}

/// the tiles; returns the height used (0: nothing to show yet, the caller draws its button)
pub fn tiles(ui: &mut Ui, st: &State, b: R, y: i32) -> i32 {
    let kinds = &st.scheme_prev;
    if kinds.len() != crate::wall::SCHEMES.len() || kinds.iter().all(|k| k.is_empty()) {
        return 0;
    }
    let t = ui.t;
    let n = crate::wall::SCHEMES.len() as i32;
    ui.text_in(PX, R::new(b.x, y, b.w, 18), "схема палитры из обоев", t.text);
    let top = y + 22;
    let w = (b.w - (COLS - 1) * GAP) / COLS;
    for (i, ((id, name), sw)) in crate::wall::SCHEMES.iter().zip(kinds).enumerate() {
        let (col, row) = (i as i32 % COLS, i as i32 / COLS);
        let r = R::new(b.x + col * (w + GAP), top + row * (TILE_H + GAP), w, TILE_H);
        let sel = st.set.wall_scheme == *id;
        let hov = ui.hover(r);
        ui.cv.pxbox(r, &BoxStyle::new(if sel { t.selection } else { t.surface }, if sel { t.ember } else if hov { t.red } else { t.border }).bevel(true).shadow(2));
        // the chips: equal widths on whole pixels, the remainder spread from the left
        let strip = R::new(r.x + 8, r.y + 7, r.w - 16, 16);
        let k = sw.len().max(1) as i32;
        let (cw, extra) = (strip.w / k, strip.w % k);
        let mut x = strip.x;
        for (j, c) in sw.iter().enumerate() {
            let cw = cw + i32::from((j as i32) < extra);
            ui.cv.fill(R::new(x, strip.y, cw, strip.h), C(0xff000000 | crate::wallpal::pack_rgb(*c)));
            x += cw;
        }
        ui.cv.pxbox(strip, &BoxStyle::new(crate::theme::CLEAR, t.border));
        ui.text_center(PX, R::new(r.x + 4, r.y + 25, r.w - 8, 18), name, if sel { t.text_hi } else { t.text_dim });
        ui.zone(r, Act::SWall(ACTS[i.min(ACTS.len() - 1)]), Cur::Pointer);
    }
    let rows = (n + COLS - 1) / COLS;
    22 + rows * (TILE_H + GAP) + 4
}

/// one action per kind, same order as wall::SCHEMES
const ACTS: [&str; 5] = ["scheme_tonal", "scheme_vibrant", "scheme_content", "scheme_muted", "scheme_mono"];

/// the kind a `scheme_*` action names
pub fn kind_of(act: &str) -> Option<&'static str> {
    let i = ACTS.iter().position(|a| *a == act)?;
    Some(crate::wall::SCHEMES[i].0)
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_kind_has_its_action() {
        assert_eq!(super::ACTS.len(), crate::wall::SCHEMES.len());
        for (a, (id, _)) in super::ACTS.iter().zip(crate::wall::SCHEMES.iter()) {
            assert_eq!(super::kind_of(a), Some(*id));
            assert_eq!(a.strip_prefix("scheme_"), Some(*id));
        }
        assert_eq!(super::kind_of("scheme"), None);
    }
}
