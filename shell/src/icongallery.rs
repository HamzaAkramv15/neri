// The line-icon gallery: one picture of the whole line set (shot target `icons:line`, `icons:line-light`; docs/ICONS.md). Every glyph at 22 px
// with the shell's small sizes (12, 14, 16 px) under it, a strip of sizes and a strip that compares the line and the pixel styles. Always the
// Orbit tokens and always the line style, whatever the settings are, so it is the same for everyone and a golden picture: a change to a glyph
// shows as a change here. The names are identifiers, the words are interface text in every language (shot --fit checks they fit).

use crate::app::State;
use crate::font::PX;
use crate::gfx::{BoxStyle, C, R};
use crate::ui::Ui;
use neri_px::style::Style;
use neri_px::theme::contrast;
use neri_px::tokens::{self, Roles, Tokens};

pub const W: i32 = 960;
const COLS: i32 = 14;
const CELL: i32 = 64;
const CELL_H: i32 = 72;
const HEAD: i32 = 70;
const FOOT: i32 = 214;

/// the picture of the scales (`icons:scales`): key glyphs at 14 and 16 px as 1.0, 1.25, 1.5 and 2.0 make them, 1:1 in device pixels, so a 4x zoom shows the real edges
pub const SCALES: [&str; 48] = ["clock", "wifi", "wifi-off", "bt", "bell", "bell-off", "speaker", "volume-mid", "volume-low", "mute", "mic", "mic-off", "brightness", "battery", "battery-charging", "power", "sleep", "reboot", "lock", "logout", "chevron-right", "chevron-down", "search", "close", "plus", "check", "copy", "trash", "gear", "folder", "image", "clipboard", "activity", "palette", "layout", "music", "keys", "screen", "mouse-pointer", "wallpaper", "braces", "zap", "translate", "about", "play", "pause", "next", "cpu"];
pub const SC_W: i32 = 8 * 54 + 140;
pub const SC_ROW: i32 = 36;

pub fn scales_height() -> i32 {
    28 + SCALES.len() as i32 * SC_ROW + 8
}

pub fn draw_scales(ui: &mut Ui, st: &State, variant: &str) {
    let light = variant == "light";
    let accent = C::hex(st.set.accent_rgb());
    let r = Roles::from_accent(accent, None, light);
    ui.cv.style = Style::ORBIT;
    ui.cv.clear(r.background);
    let was = neri_px::gfx::vector_icons();
    neri_px::gfx::set_vector_icons(true);
    ui.text_in(PX, R::new(8, 6, SC_W - 16, 18), "14: x1 1.25 1.5 2   16: x1 1.25 1.5 2", r.text_sub);
    for (i, name) in SCALES.iter().enumerate() {
        let y = 28 + i as i32 * SC_ROW;
        ui.cv.text(ui.f, PX, 8, y + 12, name, r.text_sub);
        for (k, size) in [14, 18, 21, 28, 16, 20, 24, 32].into_iter().enumerate() {
            let cell = R::new(140 + k as i32 * 54, y, 54, SC_ROW);
            ui.cv.icon_st(name, cell, size, r.text, neri_px::vicon::St::FULL);
        }
    }
    neri_px::gfx::set_vector_icons(was);
}

pub fn height() -> i32 {
    let n = neri_px::vicon::primary().count() as i32;
    HEAD + ((n + COLS - 1) / COLS) * CELL_H + FOOT
}

pub fn draw(ui: &mut Ui, st: &State, variant: &str, w: i32, _h: i32) {
    let light = variant == "light" || (variant.is_empty() && ui.t.light);
    let accent = C::hex(st.set.accent_rgb());
    let roles = Roles::from_accent(accent, None, light);
    let t = Tokens::derive(roles, tokens::ORBIT_OPACITY, tokens::ORBIT_RADIUS);
    let r = t.roles;
    ui.cv.style = Style::ORBIT;
    ui.cv.clear(r.background);
    let was = neri_px::gfx::vector_icons();
    neri_px::gfx::set_vector_icons(true);
    let m = (w - COLS * CELL) / 2;
    ui.text_in(PX, R::new(m, 16, 520, 20), &crate::tf!("линейные значки", "line icons", "ícones de linhas"), r.text);
    ui.text_right(PX, R::new(m, 16, COLS * CELL, 20), &format!("{} · {}", "22 / 16 / 14 / 12 px", if light { crate::tf!("светлая", "light", "claro") } else { crate::tf!("тёмная", "dark", "escuro") }), r.text_sub);
    ui.cv.fill(R::new(m, 42, COLS * CELL, 1), t.border.soft);
    let ink = r.icon();
    for (i, name) in neri_px::vicon::primary().enumerate() {
        let (cx, cy) = (m + (i as i32 % COLS) * CELL, HEAD + (i as i32 / COLS) * CELL_H);
        ui.cv.style.radius = t.radii.sm as u8;
        ui.cv.pxbox(R::new(cx + 3, cy + 2, CELL - 6, CELL_H - 4), &BoxStyle::new(t.glass.card, t.border.soft));
        ui.cv.icon_px(name, cx + (CELL - 22) / 2, cy + 7, 22, r.text);
        let mut x = cx + (CELL - 12 - 14 - 16 - 8) / 2;
        for s in [12, 14, 16] {
            ui.cv.icon_px(name, x, cy + 34 + (16 - s) / 2, s, ink);
            x += s + 4;
        }
        ui.cv.text(ui.f, PX, cx + 5, cy + CELL_H - 14, &name.chars().take(7).collect::<String>(), r.text_sub);
    }
    let mut y = HEAD + ((neri_px::vicon::primary().count() as i32 + COLS - 1) / COLS) * CELL_H + 12;

    // the sizes the shell uses, and what a fractional scale makes of them (15, 17, 21: 1.25 x 12/14/17)
    ui.cv.fill(R::new(m, y, COLS * CELL, 1), t.border.soft);
    ui.text_in(PX, R::new(m, y + 6, 400, 18), &crate::tf!("размеры", "sizes", "tamanhos"), r.text);
    y += 30;
    let mut x = m + 6;
    for name in ["gear", "wifi", "bell", "moon", "folder", "search"] {
        for s in [12, 14, 16, 17, 22, 32] {
            ui.cv.icon_px(name, x, y + (32 - s) / 2, s, r.text);
            x += s + 8;
        }
        x += 14;
    }
    y += 50;

    // line next to pixel, tinted from the roles; the ratio on the worst ground is printed
    ui.cv.fill(R::new(m, y, COLS * CELL, 1), t.border.soft);
    ui.text_in(PX, R::new(m, y + 6, 500, 18), &crate::tf!("линейные и пиксельные; цвет из ролей", "line next to pixel; the ink comes from the roles", "linhas ao lado de pixels; a cor vem dos papéis"), r.text);
    y += 30;
    let mut x = m + 6;
    for (label, c) in [("text", r.text), ("icon", r.icon()), ("accent", r.icon_active()), ("ok", r.icon_ink(r.success)), ("warn", r.icon_ink(r.warning)), ("err", r.icon_ink(r.error))] {
        ui.cv.style.radius = t.radii.sm as u8;
        ui.cv.pxbox(R::new(x, y, 150, 56), &BoxStyle::new(t.glass.card, t.border.soft));
        for (k, name) in ["gear", "bell", "wifi", "clock"].into_iter().enumerate() {
            neri_px::gfx::set_vector_icons(true);
            ui.cv.icon_px(name, x + 10 + k as i32 * 34, y + 8, 16, c);
            neri_px::gfx::set_vector_icons(false);
            ui.cv.icon(name, x + 10 + k as i32 * 34 + 1, y + 32, 2, c);
        }
        neri_px::gfx::set_vector_icons(true);
        ui.cv.text(ui.f, PX, x + 6, y + 70, &format!("{label} {:.1}:1", r.on_grounds(c).min(contrast(c, r.background))), r.text_sub);
        x += 158;
    }
    neri_px::gfx::set_vector_icons(was);
}
