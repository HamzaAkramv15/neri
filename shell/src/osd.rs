// Volume, brightness, microphone, layout and screen-cover feedback in the Orbit look: a 34 px capsule (the spec's OSD: icon tile, label,
// 6 px track, value). One content drawing serves the floating OSD (notif::draw_osd) and the island's pill (island.rs), so the two are the
// same picture at different sizes. The old looks keep their own drawing.
// i18n: none

use crate::app::State;
use crate::gfx::R;
use crate::orbitkit::{self as ok, Own};
use crate::ui::Ui;
use neri_px::tokens::Plate;

/// the capsule of the floating OSD: the spec's 200 x 34
pub const W: i32 = 280;
pub const H: i32 = 34;
/// the width of the capsule in the island for a bar of this thickness: the spec's 280 at the usual 40, derived from the bar (a thin bar gets a
/// shorter capsule, a thick one a longer), never below room for the tile and a short track
pub fn width_for(bar_h: i32) -> i32 {
    (bar_h * 7).clamp(196, 420)
}

/// the tile inside the capsule is this much smaller than the capsule on every side
const INSET: i32 = 3;

/// what an OSD shows: the glyph (or two letters), the label, a value for the track (None: no track), the value as text and a warning
pub struct Model {
    pub icon: &'static str,
    pub short: Option<String>,
    pub label: String,
    pub value: Option<f32>,
    pub text: String,
    pub warn: bool,
}

pub fn model(st: &State, kind: &str) -> Model {
    let tr = |s: &str| crate::i18n::tr(s).to_string();
    match kind {
        "volume" => {
            let a = &st.audio;
            let (muted, v) = (a.muted, a.volume as f32);
            Model { icon: if muted { "mute" } else if v < 0.34 { "volume-low" } else if v < 0.67 { "volume-mid" } else { "speaker" }, short: None, label: tr("звук"), value: Some(if muted { 0.0 } else { v.min(1.0) }), text: if muted { tr("тишина") } else { format!("{}%", (v * 100.0).round()) }, warn: !muted && v > 1.0 }
        }
        "bright" => {
            let v = st.bright.unwrap_or(0.0);
            Model { icon: "sun", short: None, label: tr("яркость"), value: Some(v), text: format!("{}%", (v * 100.0).round()), warn: false }
        }
        "media" => {
            let me = &st.media;
            let label = if me.artist.is_empty() { me.title.clone() } else { format!("{} — {}", me.artist, me.title) };
            Model { icon: "music", short: None, label, value: (me.length > 0.0).then(|| (me.now_pos() / me.length).clamp(0.0, 1.0) as f32), text: String::new(), warn: false }
        }
        "curtain" => {
            let on = st.curtain.is_some();
            Model { icon: if on { "lock" } else { "eye" }, short: None, label: tr(if on { "экран скрыт в трансляции" } else { "экран снова виден" }), value: None, text: String::new(), warn: false }
        }
        _ => Model { icon: "keys", short: Some(st.niri.kb_short()), label: st.niri.kb_names.get(st.niri.kb_idx).cloned().unwrap_or_default(), value: None, text: String::new(), warn: false },
    }
}

/// the content of a capsule `r`: the round tile on the left, then the label and the value on one row and the 6 px track under them
/// (a capsule without a value: the label alone, centred on the tile's middle)
pub fn content(ui: &mut Ui, st: &State, r: R, m: &Model) {
    let t = ui.t;
    let tk = ok::tok(ui, st);
    let tile = R::new(r.x + INSET, r.y + INSET, r.h - 2 * INSET, r.h - 2 * INSET);
    let ink = if m.warn { tk.roles.warning } else { tk.roles.accent };
    crate::widgetpanel::round_fill(ui, tile, tile.h / 2, ink.alpha(0.16));
    match &m.short {
        Some(s) => {
            ui.text_center(ok::caption(), tile, s, ink);
        }
        None => ok::glyph(ui, m.icon, tile, if tile.h >= 30 { 16 } else { 14 }, ink),
    }
    let (x0, x1) = (tile.right() + 10, r.right() - 14);
    // too narrow for text and a track (the island pill): the tile alone says it, no negative widths
    if x1 - x0 < 24 {
        return;
    }
    let face = ok::small();
    let lh = ui.f.line(face);
    match m.value {
        Some(v) => {
            let total = lh + 4 + 6;
            let top = ok::centre(r, 0, total).y;
            // the track and the number glide to a new value (a key held down is one smooth run, not steps of 5)
            let key = if m.icon == "sun" { "osd-bright" } else { "osd-vol" };
            let v = crate::iconmotion::level(ui, st, key, v);
            let shown;
            let text: &str = if m.text.ends_with('%') && !m.warn {
                shown = format!("{}%", (v * 100.0).round());
                &shown
            } else {
                &m.text
            };
            let vw = ui.w(face, "100%").max(ui.w(face, text));
            ui.text_in(face, R::new(x0, top, (x1 - x0 - vw - 8).max(0), lh), &m.label, tk.roles.text_sub);
            ui.text_right(face, R::new(x1 - vw, top, vw, lh), text, t.text_hi);
            ok::track(ui, R::new(x0, top + lh + 4, x1 - x0, 6), v, ink, tk.roles.border.alpha(0.45));
        }
        None => {
            ui.text_in(face, R::new(x0, r.y, (x1 - x0).max(0), r.h), &m.label, t.text_hi);
        }
    }
}

/// the OSD surface beside a vertical rail: the capsule's width and height, and the room for the fillets above and under it
pub fn side_size(st: &State) -> (i32, i32) {
    let bar_h = st.set.num("bar_height");
    (crate::island::metrics(bar_h).osd_w + crate::island::SEAM, crate::island::side_h(bar_h) + 2 * crate::toast::EAR)
}

/// where the capsule stands inside the OSD surface (`w` x `h`): by the side the person chose (osdPos), centred in height; beside a vertical
/// rail it is flush on the rail's side of the surface
pub fn place(st: &State, w: i32, h: i32) -> R {
    if crate::island::side(st) && st.osd.is_some_and(|(k, _)| k == "media" || st.set.island_osd) {
        let ch = crate::island::side_h(st.set.num("bar_height"));
        return R::new(0, ok::centre(R::new(0, 0, w, h), 0, ch).y, w, ch);
    }
    let p = st.set.osd_pos.as_str();
    let x = if p.ends_with("left") {
        crate::toast::MARGIN
    } else if p.ends_with("right") {
        w - crate::toast::MARGIN - W
    } else {
        ok::centre(R::new(0, 0, w, h), W, H).x
    };
    R::new(x, ok::centre(R::new(0, 0, w, h), W, H).y, W, H)
}

pub fn draw(ui: &mut Ui, st: &State, w: i32, h: i32) {
    let Some((kind, _)) = st.osd else { return };
    let m = model(st, kind);
    let r = place(st, w, h);
    if crate::island::side(st) && (kind == "media" || st.set.island_osd) {
        // the capsule hangs on the rail like the cards: the same plate, flat on the rail, fillets above and under
        let flat_l = crate::island::flat_left(&st.set.bar_pos, ui.cv.mirror);
        let r = R::new(r.x + if flat_l { crate::island::SEAM } else { 0 }, r.y, r.w - crate::island::SEAM, r.h);
        crate::toast::hang_capsule(ui, st, r, flat_l);
        let inner = if flat_l { R::new(r.x + 6, r.y, r.w - 6, r.h) } else { R::new(r.x, r.y, r.w - 2, r.h) };
        content(ui, st, inner, &m);
        return;
    }
    let (alpha, o) = crate::notifcentre::plate(&st.set);
    // the capsule is a pill unless the person gave notifications a radius of their own
    let own = Own { radius: if o.radius >= 0 { o.radius.min(H / 2) } else { H / 2 }, alpha, border: o.border, shadow: o.shadow, blur: crate::notifcentre::blur_on(&st.set), room: r.x.min(r.y).max(1) };
    ok::plate(ui, st, r, Plate::Toast, &own);
    content(ui, st, r, &m);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_island_capsule_is_derived_from_the_bar() {
        assert_eq!(width_for(40), W, "the usual bar keeps the spec width");
        assert!(width_for(24) < width_for(40) && width_for(40) < width_for(72));
        assert!((196..=420).contains(&width_for(8)) && (196..=420).contains(&width_for(200)));
    }

    #[test]
    fn the_tile_is_a_circle_centred_in_the_capsule() {
        let r = R::new(0, 0, W, H);
        let tile = R::new(r.x + INSET, r.y + INSET, r.h - 2 * INSET, r.h - 2 * INSET);
        assert_eq!(tile.w, tile.h);
        assert_eq!(tile.y - r.y, r.bottom() - tile.bottom(), "equal gaps above and below the tile");
        assert_eq!(tile.x - r.x, INSET);
    }

    #[test]
    fn label_row_and_track_stand_in_the_middle_of_the_capsule() {
        for lh in [12, 13, 14, 15] {
            let total = lh + 4 + 6;
            let top = ok::centre(R::new(0, 0, 10, H), 0, total).y;
            let below = H - (top + total);
            assert!(top <= below && below - top <= 1, "{lh}: {top} {below}");
        }
    }
}
