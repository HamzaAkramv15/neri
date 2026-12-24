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
    let s = &st.set;
    let t = tokens(ui, s);
    let p = t.plate(if solid { Plate::PopupSolid } else { Plate::Popup });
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
pub const TILE: i32 = 24;

/// header: an accent tile with the icon, the title, a muted sub text and a soft line. Returns the y where the content starts
pub fn head(ui: &mut Ui, st: &State, r: R, icon: &str, title: &str, sub: &str) -> i32 {
    let t = tokens(ui, &st.set);
    let c = t.roles;
    let tile = R::new(r.x, r.y, TILE, TILE);
    fill(ui, tile, t.radii.sm.min(TILE / 2), t.tile_on_fill);
    ring(ui, tile, t.radii.sm.min(TILE / 2), t.tile_on_border);
    icon_in(ui, icon, tile, 14, c.accent);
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
    ui.text_in(font::px(12), R::new(x, y, w, 18), &up, t.roles.text_sub);
    y + 22
}

/// a card behind a block: the card glass, the soft border, the medium radius; the hovered one is lighter
pub fn card(ui: &mut Ui, st: &State, r: R, hover: bool) {
    let t = tokens(ui, &st.set);
    let rad = t.radii.md.min(r.h / 2);
    fill(ui, r, rad, if hover { t.glass.card_hover } else { t.glass.card });
    ring(ui, r, rad, if hover { t.border.glass_hover } else { t.border.soft });
}

/// one choice of a list (output, port, input device): a card row with a dot that is filled for the chosen one. 26 px steps, 24 px high
pub fn choice(ui: &mut Ui, st: &State, r: R, label: &str, on_: bool, act: Act) {
    let t = tokens(ui, &st.set);
    let c = t.roles;
    let hov = ui.hover(r);
    let rad = t.radii.sm.min(r.h / 2);
    if on_ {
        fill(ui, r, rad, t.tile_on_fill);
        ring(ui, r, rad, t.tile_on_border);
    } else if hov {
        fill(ui, r, rad, t.glass.card_hover);
    }
    let dot = R::new(r.x + 8, r.y + vicon::centre(r.h, 8), 8, 8);
    if on_ {
        fill(ui, dot, 4, c.accent);
    } else {
        ring(ui, dot, 4, t.border.glass);
    }
    ui.text_in(PX, R::new(r.x + 24, r.y, r.w - 30, r.h), label, if on_ { c.accent } else { c.text });
    ui.zone(r, act, Cur::Pointer);
}

/// a slider with a 6 px track and a 14 px thumb (18 when held), the whole bar a zone for the drag. `v` 0..1; the label and value above
pub fn slider(ui: &mut Ui, st: &State, r: R, label: &str, v: f32, vtext: &str, act: Act) {
    let t = tokens(ui, &st.set);
    let c = t.roles;
    ui.note(neri_px::a11y::Role::Slider, label, vtext, R::new(r.x, r.y, r.w, 40), false, false, true, v);
    ui.text_in(PX, R::new(r.x, r.y, (r.w - 80).max(0), 20), label, c.text);
    ui.text_right(PX, R::new(r.x, r.y, r.w, 20), vtext, c.accent);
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
    let hov = ui.hover(r);
    let rad = t.radii.lg.min(r.h / 2);
    fill(ui, r, rad, if lit { t.tile_on_fill } else if hov { t.glass.card_hover } else { t.glass.card });
    ring(ui, r, rad, edge.unwrap_or(if lit { t.tile_on_border } else if hov { t.border.glass_hover } else { t.border.soft }));
    let holder = R::new(r.x + 12, r.y + vicon::centre(r.h, 30), 30, 30);
    fill(ui, holder, 10, if lit { c.accent } else { c.surface.alpha(0.70) });
    icon_in(ui, icon, holder, tokens::size::ICON, if lit { t.on_accent } else { c.text });
    let tx = holder.right() + 10;
    let tw = (r.right() - tx - 10).max(0);
    let (hi, lo) = (PX, font::px(13));
    let (h1, h2) = (ui.f.line(hi), ui.f.line(lo));
    let ty = r.y + vicon::centre(r.h, h1 + 2 + h2);
    ui.text_in(hi, R::new(tx, ty, tw, h1), title, if lit { c.accent } else { c.text });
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
    let hov = enabled && ui.hover(r);
    let rad = t.radii.md.min(r.h / 2);
    fill(ui, r, rad, if on_ { t.tile_on_fill } else if hov { t.glass.card_hover } else { t.glass.card });
    ring(ui, r, rad, if on_ { t.tile_on_border } else if hov { t.border.glass_hover } else { t.border.soft });
    let hd = (r.h - 8).min(26);
    let holder = R::new(r.x + 4, r.y + vicon::centre(r.h, hd), hd, hd);
    if !icon.is_empty() {
        fill(ui, holder, 8, if on_ { c.accent } else { c.surface.alpha(0.70) });
        icon_in(ui, icon, holder, 14, if on_ { t.on_accent } else { c.text_sub });
    }
    let nx = holder.right() + 8;
    let nw = ui.w(PX, note);
    ui.text_right(PX, R::new(r.x, r.y, r.w - 10, r.h), note, t.roles.text_sub);
    ui.text_in(PX, R::new(nx, r.y, (r.right() - nx - nw - 18).max(0), r.h), name, if on_ { c.accent } else { c.text });
    ui.zone(r, act, Cur::Pointer);
}

/// the room a search field gives its magnifier on the left (icon 16, a gap each side) and its text from there on
pub const FIELD_ICON: i32 = 16;
pub const FIELD_PAD: i32 = 12;

/// where the text of a search field of `r` starts: after the magnifier, with equal space around it
pub fn field_text_x(r: R) -> i32 {
    r.x + FIELD_PAD + FIELD_ICON + 8
}

/// the search field of the clipboard and the search window (video: a rounded field, the magnifier at the left, a muted key hint at the right):
/// card glass, a soft ring that turns to the focus colour, the magnifier, the typed text with a slim cursor, and `chip` ("Ctrl F") when it is not empty
pub fn search(ui: &mut Ui, st: &State, r: R, f: &neri_px::ui::Field, hint: &str, chip: &str, act: Act) {
    let t = tokens(ui, &st.set);
    ui.note(neri_px::a11y::Role::TextInput, hint, &f.text, r, false, true, true, 0.0);
    let rad = t.radii.md.min(r.h / 2);
    fill(ui, r, rad, t.glass.card);
    ring(ui, r, rad, t.border.focus);
    let mag = R::new(r.x + FIELD_PAD, r.y, FIELD_ICON, r.h);
    icon_in(ui, "search", mag, FIELD_ICON, t.roles.accent);
    let cw = if chip.is_empty() { 0 } else { keycap_w(ui, chip) + FIELD_PAD / 2 };
    let tx = field_text_x(r);
    ui.field_text(R::new(tx, r.y, (r.right() - FIELD_PAD - cw - tx).max(0), r.h), f, hint, true, false, Some((t.roles.text_sub, t.roles.accent)));
    if cw > 0 {
        let kw = cw - FIELD_PAD / 2;
        keycap(ui, st, R::new(r.right() - FIELD_PAD / 2 - kw, r.y + vicon::centre(r.h, KEY_H), kw, KEY_H), chip);
    }
    ui.zone(r, act, Cur::Text);
}

/// a key hint ("Ctrl F", "SUPER + C", the number of a row): small capitals in a ring, the height `KEY_H`
pub const KEY_H: i32 = 18;

pub fn keycap_w(ui: &mut Ui, text: &str) -> i32 {
    ui.w(crate::orbitkit::small(), text) + 12
}

pub fn keycap(ui: &mut Ui, st: &State, r: R, text: &str) {
    let t = tokens(ui, &st.set);
    ring(ui, r, t.radii.sm.min(r.h / 2), t.border.glass);
    let face = crate::orbitkit::small();
    let tw = ui.w(face, text);
    ui.text_in(face, crate::orbitkit::centre(r, tw, r.h), text, t.roles.text_sub);
}

/// the filter chips of a list: "All 99", "Text 81": a pill each, equal gaps, the chosen one in the accent tile colours. `act(i)` is the click
pub fn chips(ui: &mut Ui, st: &State, r: R, labels: &[(String, String)], chosen: usize, act: impl Fn(usize) -> Act) {
    let t = tokens(ui, &st.set);
    let (face, small) = (crate::orbitkit::title(), crate::orbitkit::small());
    let mut x = r.x;
    for (i, (name, count)) in labels.iter().enumerate() {
        let (nw, cw) = (ui.w(face, name), if count.is_empty() { 0 } else { ui.w(small, count) });
        let w = nw + 20 + if cw > 0 { cw + 6 } else { 0 };
        let c = R::new(x, r.y, w.min((r.right() - x).max(0)), r.h);
        let on_ = i == chosen;
        let hov = ui.hover(c);
        if on_ || hov {
            fill(ui, c, c.h / 2, if on_ { t.tile_on_fill } else { t.glass.card_hover });
        }
        if on_ {
            ring(ui, c, c.h / 2, t.tile_on_border);
        }
        let ink = if on_ { t.roles.accent } else { t.roles.text_sub };
        let content = crate::orbitkit::centre(c, nw + if cw > 0 { cw + 6 } else { 0 }, c.h);
        ui.text_in(face, R::new(content.x, c.y, nw + 2, c.h), name, ink);
        if cw > 0 {
            ui.text_in(small, R::new(content.x + nw + 6, c.y, cw + 2, c.h), count, if on_ { ink } else { t.text_muted });
        }
        ui.zone(c, act(i), Cur::Pointer);
        x += w + 6;
    }
}

/// the background of a list row: the chosen one lifted (the card fill, a soft ring) with an accent bar at its left edge when `bar`; the one under
/// the pointer a lighter fill
pub fn list_row(ui: &mut Ui, st: &State, r: R, chosen: bool, hover: bool, bar: bool) {
    let t = tokens(ui, &st.set);
    let rad = t.radii.md.min(r.h / 2);
    if chosen {
        fill(ui, r, rad, t.glass.card_active);
        ring(ui, r, rad, t.border.soft);
        if bar {
            fill(ui, R::new(r.x + 2, r.y + 8, 2, (r.h - 16).max(2)), 1, t.roles.accent);
        }
    } else if hover {
        fill(ui, r, rad, t.glass.card_hover);
    }
}

/// the tile of a kind (text, image, link): a rounded holder with the glyph centred
pub fn kind_tile(ui: &mut Ui, st: &State, r: R, icon: &str, ink: C) {
    let t = tokens(ui, &st.set);
    fill(ui, r, t.radii.sm.min(r.h / 2), t.glass.card);
    icon_in(ui, icon, r, 16, ink);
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
    fn the_search_field_spaces_its_parts_equally() {
        let r = R::new(10, 20, 300, 34);
        // magnifier: the same space to the left edge and to the text as the field's padding on the other side
        assert_eq!(field_text_x(r) - (r.x + FIELD_PAD + FIELD_ICON), 8);
        assert_eq!(vicon::centre(r.h, KEY_H) * 2 + KEY_H, r.h, "the key hint is centred vertically (even leftover)");
        assert_eq!(vicon::centre(r.h, FIELD_ICON) * 2 + FIELD_ICON, r.h);
    }

    #[test]
    fn icons_centre_in_the_holders() {
        // a 14 px icon in a 24 px tile and a 17 px icon in a 30 px holder: the leftover is split with the odd pixel right/down
        assert_eq!(vicon::centre(24, 14), 5);
        assert_eq!(vicon::centre(30, 17), 6);
        assert_eq!(30 - 17 - vicon::centre(30, 17), 7);
    }
}
