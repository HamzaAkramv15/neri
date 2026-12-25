// The Orbit look for the modules (files, viewer, player, screenshot, calculator): glass cards on one plate, pill toolbars and fields, tinted
// line-icon tiles, round menus. Everything is derived from the Settings window of the shell (sidebar card, tinted selection pill with an
// accent bar, card anatomy, tile icons) with the same tokens (`tokens`), so the programs read as one system with the desktop. `on()` is false
// for hybrid, pixel and plain: modules keep their old branches for those.

use crate::gfx::{BoxStyle, Canvas, C, R};
use crate::motion::{Frame, Group, Reveal};
use crate::theme::Theme;
use crate::tokens::{self, Plate, Tokens};
use crate::ui::{Action, Cur, Ui};
use crate::vicon::{self, St};

pub fn on() -> bool {
    crate::style::is_orbit()
}

thread_local! {
    /// the tokens of the last theme asked for: deriving them walks lightness steps, a frame asks hundreds of times
    static TOK: std::cell::RefCell<Option<([u32; 6], Tokens)>> = const { std::cell::RefCell::new(None) };
}

/// the tokens of the theme in force (same colours as the shell: the theme is derived from the same ten roles)
pub fn tok<A: Action>(ui: &Ui<'_, '_, A>) -> Tokens {
    tok_of(&ui.t, ui.cv.style.radius as i32)
}

pub fn tok_of(t: &Theme, radius: i32) -> Tokens {
    let key = [t.red.premul(), t.bg.premul(), t.surface.premul(), t.text.premul(), t.panel.premul(), radius as u32 | (t.light as u32) << 8];
    TOK.with(|c| {
        let mut c = c.borrow_mut();
        if let Some((k, v)) = c.as_ref() {
            if *k == key {
                return *v;
            }
        }
        let v = Tokens::of_theme(t, radius);
        *c = Some((key, v));
        v
    })
}

/// a glass card: fill, 1 px border, 1 px highlight along the top; rows inside are clipped by the caller
pub fn card<A: Action>(ui: &mut Ui<'_, '_, A>, r: R, fill: C) {
    let k = tok(ui);
    let rad = k.radii.lg.min(r.h / 2);
    ui.cv.glass(r, rad, fill, k.border.glass, k.border.highlight, 0);
}

pub fn card_fill<A: Action>(ui: &Ui<'_, '_, A>) -> C {
    tok(ui).glass.card
}

/// the plate of the whole window: dense, so the files read on any wallpaper
pub fn plate<A: Action>(ui: &Ui<'_, '_, A>) -> C {
    let c = tok(ui).glass.popup_solid;
    c.alpha((c.a() as f32 / 255.0).max(0.86))
}

/// the capsule of the toolbar (an island of the bar: pill, glass at the bar tier)
pub fn island<A: Action>(ui: &mut Ui<'_, '_, A>, r: R) {
    let k = tok(ui);
    ui.cv.glass(r, tokens::pill(r.h), k.glass.bar, k.border.glass, k.border.highlight, 0);
}

/// a pill (fields, chips): `fill` and `line` from the tokens
pub fn pill<A: Action>(ui: &mut Ui<'_, '_, A>, r: R, fill: C, line: C) {
    // drawn round whatever the person's corner setting is (a notched box of this size would be a 64 px square cut)
    let rad = tokens::pill(r.h).min(r.w / 2).max(0);
    ui.cv.rounded(r, rad, fill);
    if line.a() > 0 {
        ui.cv.round_outline(r, rad, line);
    }
}

/// the selection pill of the Settings sidebar: accent tint, 3 px accent bar on the left edge, centred on the row
pub fn select<A: Action>(ui: &mut Ui<'_, '_, A>, r: R, bar: bool) {
    let k = tok(ui);
    let rad = k.radii.md.min(r.h / 2);
    ui.cv.rounded(r, rad, k.tile_on_fill);
    if bar {
        let h = (r.h - 12).max(6);
        ui.cv.rounded(R::new(r.x, r.y + (r.h - h) / 2, 3, h), 1, k.roles.accent);
    }
}

/// hover plate under a row
pub fn hover<A: Action>(ui: &mut Ui<'_, '_, A>, r: R) {
    let k = tok(ui);
    ui.cv.rounded(r, k.radii.md.min(r.h / 2), k.glass.card_hover.alpha(0.55));
}

/// the colour family of a kind of file: accent for folders, the other roles for the rest, so a folder of mixed things reads at a glance
pub fn tone(k: &Tokens, name: &str) -> C {
    let r = &k.roles;
    match name {
        "folder" | "home" | "star" | "screen" => r.accent,
        "image" => r.success,
        "video" | "camera" => r.accent2,
        "music" => r.warning,
        "code" | "term" => r.accent2,
        "trash" => r.error,
        "disk" | "usb" | "phone" | "globe" => r.accent,
        _ => r.text_sub,
    }
}

/// a line icon of `size` px in the cell, in its ink (lifted to 3:1 on both grounds)
pub fn glyph<A: Action>(ui: &mut Ui<'_, '_, A>, name: &str, cell: R, size: i32, c: C) {
    let k = tok(ui);
    glyph_on(&mut ui.cv, &k, name, cell, size, c);
}

/// a line icon in exactly this ink, for a glyph that sits ON a filled shape (the accent button, a check in its box): the caller judged the ink
/// against that fill; `glyph` lifts it against the window grounds instead (that turned the white pause mark on the accent lilac in a light theme)
pub fn glyph_fill<A: Action>(ui: &mut Ui<'_, '_, A>, name: &str, cell: R, size: i32, ink: C) {
    if !ui.cv.icon_st(name, cell, size, ink, St::FULL) {
        let x = cell.x + vicon::centre(cell.w, size);
        let y = cell.y + vicon::centre(cell.h, size);
        ui.cv.icon_px(name, x, y, size, ink);
    }
}

pub fn glyph_on(cv: &mut Canvas, k: &Tokens, name: &str, cell: R, size: i32, c: C) {
    let ink = k.roles.icon_ink(c);
    if !cv.icon_st(name, cell, size, ink, St::FULL) {
        let x = cell.x + vicon::centre(cell.w, size);
        let y = cell.y + vicon::centre(cell.h, size);
        cv.icon_px(name, x, y, size, ink);
    }
}

/// the tile of a file icon: a tinted rounded square with the line glyph centred in it (the Settings sidebar tile: 24 px tile, 14 px glyph).
/// `box_px` is the size the caller reserved (16 x the zoom); a small box gets its tile 6 px larger so the glyph keeps its air
pub fn file_tile(cv: &mut Canvas, k: &Tokens, name: &str, at: R, c: C, strong: bool) -> R {
    let (x, y, box_px) = (at.x, at.y, at.w);
    if !crate::frames::my_icons() {
        // no frame (the program's icon-frames setting): the bare glyph in the colour of its kind, as big as the box leaves room for
        let g = bare_size(box_px);
        glyph_on(cv, k, name, at, g, c);
        return at;
    }
    let side = if box_px < 24 { box_px + 6 } else { box_px };
    let r = R::new(x + (box_px - side).div_euclid(2), y + (box_px - side).div_euclid(2), side, side);
    let rad = (side / 3).clamp(k.radii.sm.min(side / 2), k.radii.lg);
    cv.rounded(r, rad, c.alpha(if strong { 0.28 } else { 0.15 }));
    cv.round_outline(r, rad, c.alpha(0.5));
    glyph_on(cv, k, name, r, glyph_size(side), c);
    r
}

/// the size of a glyph that has no tile: it takes 3/4 of its box (an even number, at least 12 px) so a folder in a grid cell reads as a folder
pub fn bare_size(box_px: i32) -> i32 {
    ((box_px * 3 / 4 + 1) / 2 * 2).max(12).min(box_px.max(12))
}

/// the glyph is 14 px in a small tile, else 5/8 of its tile, an even number so the gaps around it are equal
pub fn glyph_size(tile: i32) -> i32 {
    if tile <= 24 {
        // the Settings sidebar tile: 24 px tile, 14 px glyph
        14
    } else {
        (tile * 5 / 8 + 1) / 2 * 2
    }
}

/// an icon-only button of the toolbar: round, a hover tint, the accent tile when selected, the press shrinks it through the shared follow
/// motion, the line glyph is centred by the shared helper (so it sits on the same pixel at every scale)
pub fn icon_btn<A: Action>(ui: &mut Ui<'_, '_, A>, r: R, icon: &str, sel: bool, enabled: bool, act: A) -> bool {
    
    let k = tok(ui);
    ui.note(crate::a11y::Role::Button, icon, "", r, false, sel, enabled, 0.0);
    let hov = enabled && ui.hover(r);
    let down = hov && ui.down;
    let (p, run) = crate::motion::follow((r.x, r.y + 1_000_000), if down { 1.0 } else { 0.0 });
    ui.anim |= run;
    let pr = r.inset((p * 2.0).round() as i32);
    if sel {
        pill(ui, pr, k.tile_on_fill, k.tile_on_border);
    } else if hov {
        pill(ui, pr, k.glass.card_hover, C(0));
    }
    let ink = if !enabled {
        k.text_muted
    } else if sel {
        k.roles.accent
    } else if hov {
        k.roles.text
    } else {
        k.roles.icon()
    };
    let g = if r.h >= 28 { 16 } else { 12 };
    glyph(ui, menu_icon(icon), pr, g, ink);
    if enabled {
        ui.zone(r, act, Cur::Pointer);
    }
    hov
}

/// the look of a text button in the Orbit look
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// glass card tier with a soft border
    Plain,
    /// the accent fill, text on accent
    Primary,
    /// the error tint (tile anatomy: fill 0.15, border 0.5)
    Danger,
    /// no plate until hovered (the chips of a tool bar); selected is the accent tile
    Ghost,
}

/// a text button (and a text pill that can be selected): `radius` of 0 means a pill. A selected plain button is the "on" tile (accent tint,
/// accent border, accent text); hover brightens the fill; the press shrinks it 2 px through the shared follow motion
#[allow(clippy::too_many_arguments)]
pub fn button<A: Action>(ui: &mut Ui<'_, '_, A>, r: R, text: &str, face: crate::font::Face, kind: Kind, sel: bool, enabled: bool, radius: i32, act: A) -> bool {
    button_i(ui, r, text, "", face, kind, sel, enabled, radius, act)
}

/// `button` with a line glyph before the label (the glyph yields to a long label, as the old button did)
#[allow(clippy::too_many_arguments)]
pub fn button_i<A: Action>(ui: &mut Ui<'_, '_, A>, r: R, text: &str, icon: &str, face: crate::font::Face, kind: Kind, sel: bool, enabled: bool, radius: i32, act: A) -> bool {
    let k = tok(ui);
    ui.note(crate::a11y::Role::Button, if text.is_empty() { icon } else { text }, "", r, false, sel, enabled, 0.0);
    let hov = enabled && ui.hover(r);
    let down = hov && ui.down;
    let (p, run) = crate::motion::follow((r.x, r.y + 1_000_000), if down { 1.0 } else { 0.0 });
    ui.anim |= run;
    let pr = r.inset((p * 2.0).round() as i32);
    let rad = if radius <= 0 { tokens::pill(pr.h) } else { radius.min(pr.h / 2) };
    let (fill, line, fg) = match kind {
        Kind::Primary => (if hov { k.roles.accent.lerp(crate::theme::WHITE, 0.18) } else { k.roles.accent }, C(0), k.on_accent),
        Kind::Danger => (k.roles.error.alpha(if hov { 0.28 } else { 0.15 }), k.roles.error.alpha(0.5), k.roles.error),
        Kind::Plain | Kind::Ghost if sel => (k.tile_on_fill, k.tile_on_border, k.roles.accent),
        Kind::Ghost => (if hov { k.glass.card_hover } else { C(0) }, C(0), if hov { k.roles.text } else { k.roles.text_sub }),
        Kind::Plain => (if hov { k.glass.card_hover } else { k.glass.card }, if hov { k.border.glass_hover } else { k.border.soft }, k.roles.text),
    };
    let (fill, fg) = if enabled { (fill, fg) } else { (fill.alpha(0.5), k.text_muted) };
    if fill.a() > 0 {
        ui.cv.rounded(pr, rad, fill);
    }
    if line.a() > 0 {
        ui.cv.round_outline(pr, rad, line);
    }
    let mut face = face;
    let shown = (ui.tr)(text);
    while face.px > 11 && ui.f.width(face, shown) > pr.w - 8 {
        face = crate::font::px(face.px - 1);
    }
    let tw = ui.f.width(face, shown);
    // the glyph yields to a long label
    let gw = if icon.is_empty() || (tw > 0 && tw + 14 + 6 + 16 > pr.w) { 0 } else { 14 };
    let gap = if gw > 0 && tw > 0 { 6 } else { 0 };
    let x0 = pr.x + (pr.w - (gw + gap + tw)) / 2;
    if gw > 0 {
        glyph(ui, menu_icon(icon), R::new(x0, pr.y, gw, pr.h), gw, fg);
    }
    if tw > 0 {
        ui.cv.text_in(ui.f, face, R::new(x0 + gw + gap, pr.y, tw + 2, pr.h), shown, fg);
    }
    if enabled {
        ui.zone(r, act, Cur::Pointer);
    }
    hov
}

/// the drop-in for `Ui::button` in the Orbit look: an icon-only button is the round line-icon one (the Primary one an accent disc), a button with
/// a label is a pill of its tone (Ghost: no plate until hovered). In the other looks it is `Ui::button` itself
#[allow(clippy::too_many_arguments)]
pub fn btn<A: Action>(ui: &mut Ui<'_, '_, A>, r: R, text: &str, icon: &str, tone: crate::ui::Tone, sel: bool, enabled: bool, act: A) -> bool {
    use crate::ui::Tone;
    if !on() {
        return ui.button(r, text, icon, tone, sel, enabled, act);
    }
    if text.is_empty() {
        if tone == Tone::Primary {
            let k = tok(ui);
            let hov = enabled && ui.hover(r);
            let (p, run) = crate::motion::follow((r.x, r.y + 1_000_000), if hov && ui.down { 1.0 } else { 0.0 });
            ui.anim |= run;
            let d = r.inset((p * 2.0).round() as i32);
            let fill = if !enabled { k.roles.accent.alpha(0.4) } else if hov { k.roles.accent.lerp(crate::theme::WHITE, 0.18) } else { k.roles.accent };
            ui.cv.rounded(d, d.h / 2, fill);
            glyph_fill(ui, menu_icon(icon), d, if r.h >= 28 { 16 } else { 12 }, k.on_accent);
            if enabled {
                ui.zone(r, act, Cur::Pointer);
            }
            return hov;
        }
        return icon_btn(ui, r, icon, sel, enabled, act);
    }
    let kind = match tone {
        Tone::Primary => Kind::Primary,
        Tone::Danger => Kind::Danger,
        Tone::Ghost => Kind::Ghost,
        Tone::Plain => Kind::Plain,
    };
    button_i(ui, r, text, icon, crate::font::PX, kind, sel, enabled, 0, act)
}

/// a floating plate (bars, hints, tool strips): glass at the dense popup tier with its soft shadow, round (`pill`: a capsule); `old` is the box that
/// the other looks draw
pub fn panel<A: Action>(ui: &mut Ui<'_, '_, A>, r: R, pill: bool, old: &BoxStyle) {
    if on() {
        let k = tok(ui);
        let fill = k.glass.popup_solid;
        let fill = fill.alpha((fill.a() as f32 / 255.0).max(0.9));
        let rad = if pill { tokens::pill(r.h) } else { k.radii.lg.min(r.h / 2) };
        ui.cv.glass(r, rad, fill, k.border.glass, k.border.highlight, 6);
    } else {
        ui.cv.pxbox(r, old);
    }
}

/// the frame of a reveal through the shared motion module (the same kinds the shell uses: dropdown/popup = Pop, window = Window, toast = Side);
/// the second value is true while it still runs. With animations off or reduced motion the duration is 0 and it is over at once
pub fn frame(m: &crate::motion::Motion, kind: Reveal, group: Group, born: std::time::Instant, opening: bool) -> (Frame, bool) {
    let dur = if opening { m.normal(group) } else { m.close(group) };
    let el = born.elapsed().as_secs_f32() * 1000.0;
    (m.reveal(kind, el, dur, opening, 0.0), dur > 0.0 && el < dur)
}

/// the line glyph for a menu item's old icon name (the menus name their icons from the pixel set)
pub fn menu_icon(name: &str) -> &str {
    match name {
        "down" => "clipboard",
        "up" => "arrow-up",
        "min" => "minus",
        "right" => "chevron-right",
        n => n,
    }
}

/// the popup plate of the look for menus: glass at the popup tier with its soft shadow
pub fn popup<A: Action>(ui: &mut Ui<'_, '_, A>, r: R) {
    let k = tok(ui);
    let p = k.plate(Plate::Popup);
    let spread = p.shadow.map_or(0, |s| s.blur.min(8));
    // a menu holds text over any picture: the dense tier of the popup plate, never thinner than the plate floor of the window
    let fill = k.glass.popup_solid;
    let fill = fill.alpha((fill.a() as f32 / 255.0).max(0.97));
    ui.cv.glass(r, p.radius.min(k.radii.md + 4), fill, p.border, k.border.highlight, spread);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_glyph_is_centred_in_its_tile_with_equal_gaps() {
        for tile in [22, 24, 32, 48, 64, 96, 128] {
            let g = glyph_size(tile);
            let o = vicon::centre(tile, g);
            assert_eq!(o, tile - g - o, "tile {tile} glyph {g}");
        }
        assert_eq!(glyph_size(22), 14);
        assert_eq!(glyph_size(24), 14);
    }

    #[test]
    fn a_file_tile_keeps_its_box_centre() {
        let mut buf = vec![0u32; 80 * 80];
        let mut cv = Canvas::new(&mut buf, 80, 80);
        let k = Tokens::of_theme(&Theme::new(0x89b4fa, 1.0, 1.0, 0.0, 1.0, false), 16);
        let r = file_tile(&mut cv, &k, "folder", R::new(10, 10, 16, 16), k.roles.accent, false);
        // a small box gets a tile 6 px larger, 3 px on every side
        assert_eq!((r.x, r.y, r.w, r.h), (7, 7, 22, 22));
        let r = file_tile(&mut cv, &k, "folder", R::new(10, 10, 48, 48), k.roles.accent, false);
        assert_eq!((r.x, r.y, r.w, r.h), (10, 10, 48, 48));
    }

    #[test]
    fn the_reveal_is_instant_with_motion_off() {
        let m = crate::motion::Motion::off();
        let (f, running) = frame(&m, Reveal::Window, Group::Window, std::time::Instant::now(), true);
        assert!(!running);
        assert_eq!(f.alpha, 1.0);
    }
}
