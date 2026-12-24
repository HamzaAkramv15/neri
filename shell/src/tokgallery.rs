// The token gallery: one picture of the Orbit look's design tokens (shot target `tokens`, `tokens:light`; docs/DESIGN-TOKENS.md). Colour roles with
// their contrast, the glass tiers over a colourful ground, the radius scale, the controls' sizes, the motion curves. It always draws the ORBIT
// tokens, whatever look the settings have, so the picture is the same for everyone and is a golden picture: a change to a token shows as a change here.
// The colours come only from the tokens; the words are interface text in every language (shot --fit checks they fit).

use crate::app::State;
use crate::font::PX;
use crate::gfx::{BoxStyle, C, R};
use crate::ui::Ui;
use neri_px::motion;
use neri_px::style::Style;
use neri_px::theme::contrast;
use neri_px::tokens::{self, Plate, Roles, Tokens};

pub const W: i32 = 920;
pub const H: i32 = 720;

fn caption(ui: &mut Ui, t: &Tokens, x: i32, y: i32, w: i32, text: &str) -> i32 {
    let r = &t.roles;
    ui.cv.fill(R::new(x, y + 6, 6, 6), r.accent);
    ui.text_in(PX, R::new(x + 14, y, w - 14, 18), text, r.text);
    ui.cv.fill(R::new(x, y + 20, w, 1), t.border.soft);
    y + 30
}

fn plate(ui: &mut Ui, t: &Tokens, r: R, kind: Plate) {
    let p = t.plate(kind);
    ui.cv.style.radius = p.radius.clamp(0, 255) as u8;
    let mut b = BoxStyle::new(p.fill, p.border);
    if let Some(s) = p.shadow {
        b = b.shadow((s.blur / 4).max(1));
    }
    ui.cv.pxbox(r, &b);
}

pub fn draw(ui: &mut Ui, st: &State, variant: &str, w: i32, h: i32) {
    let light = variant == "light" || (variant.is_empty() && ui.t.light);
    let accent = C::hex(st.set.accent_rgb());
    let roles = Roles::from_accent(accent, None, light);
    let t = Tokens::derive(roles, tokens::ORBIT_OPACITY, tokens::ORBIT_RADIUS);
    let r = t.roles;
    ui.cv.style = Style::ORBIT;
    ui.cv.clear(r.background);
    let m = 24;
    let cw = w - 2 * m;
    let mut y = 16;

    // title
    ui.text_in(PX, R::new(m, y, cw, 20), &crate::tf!("токены вида Orbit", "Orbit look tokens", "tokens do visual Orbit"), r.text);
    ui.text_right(PX, R::new(m, y, cw, 20), &if light { crate::tf!("светлая", "light", "claro") } else { crate::tf!("тёмная", "dark", "escuro") }, r.text_sub);
    y += 30;

    // colour roles, with the contrast of each on the ground (text roles need 4.5, icons 3)
    y = caption(ui, &t, m, y, cw, &crate::tf!("роли цвета и контраст на фоне", "colour roles and contrast on the ground", "papéis de cor e contraste no fundo"));
    let roles_list: [(&str, C); 10] = [("bg", r.background), ("surface", r.surface), ("accent", r.accent), ("accent2", r.accent2), ("text", r.text), ("text_sub", r.text_sub), ("border", r.border), ("success", r.success), ("warning", r.warning), ("error", r.error)];
    let sw = (cw - 9 * 8) / 10;
    ui.cv.style.radius = t.radii.md as u8;
    for (i, (name, c)) in roles_list.iter().enumerate() {
        let x = m + i as i32 * (sw + 8);
        ui.cv.pxbox(R::new(x, y, sw, 40), &BoxStyle::new(*c, t.border.glass));
        ui.text_in(PX, R::new(x, y + 44, sw, 16), name, r.text_sub);
        let ratio = format!("{:.1}:1", contrast(*c, r.background));
        ui.text_in(PX, R::new(x, y + 60, sw, 16), &ratio, r.text);
    }
    y += 88;

    // glass tiers over a colourful ground: the density is the design's, the blur is the compositor's (one global strength)
    y = caption(ui, &t, m, y, cw, &crate::tf!("стекло: плотность плит (размытие делает композитор)", "glass tiers (the blur is the compositor's)", "níveis de vidro (o desfoque é do compositor)"));
    let ground = R::new(m, y, cw, 150);
    let steps = 24;
    for i in 0..steps {
        let c = r.accent.lerp(r.accent2, i as f32 / (steps - 1) as f32).lerp(C::hex(0x000000), if light { 0.0 } else { 0.35 });
        ui.cv.fill(R::new(ground.x + i * ground.w / steps, ground.y, ground.w / steps + 1, ground.h), c);
    }
    ui.cv.fill(R::new(ground.x, ground.y + 70, ground.w, 6), r.text.alpha(0.4));
    let cell = (cw - 20) / 6;
    let kinds: [(&str, Plate, i32); 6] = [("bar", Plate::Bar, 34), ("popup", Plate::Popup, 90), ("popup_solid", Plate::PopupSolid, 90), ("card", Plate::Card, 90), ("window", Plate::Window, 90), ("toast", Plate::Toast, 90)];
    for (i, (name, kind, ph)) in kinds.iter().enumerate() {
        let x = ground.x + 10 + i as i32 * cell;
        let pr = R::new(x, ground.y + 12, cell - 10, *ph);
        plate(ui, &t, pr, *kind);
        ui.text_in(PX, R::new(pr.x + 8, pr.y + 8, pr.w - 16, 16), name, r.text);
        let a = format!("{}%", (t.plate(*kind).fill.a() as f32 / 2.55).round() as i32);
        ui.text_right(PX, R::new(pr.x + 8, pr.y + 8, pr.w - 16, 16), &a, r.text_sub);
    }
    y += 150 + 14;

    // radii follow the global radius; the controls' sizes
    y = caption(ui, &t, m, y, cw, &crate::tf!("радиусы (по общему радиусу) и размеры", "radii (follow the global radius) and sizes", "raios (seguem o raio global) e tamanhos"));
    let radii = [("sm", t.radii.sm), ("md", t.radii.md), ("lg", t.radii.lg), ("xl", t.radii.xl), ("pill", tokens::pill(tokens::size::BUTTON_H))];
    for (i, (name, rad)) in radii.iter().enumerate() {
        let x = m + i as i32 * 84;
        ui.cv.style.radius = (*rad).clamp(0, 255) as u8;
        ui.cv.pxbox(R::new(x, y, 76, 44), &BoxStyle::new(t.glass.card, t.border.glass));
        ui.text_in(PX, R::new(x + 8, y + 14, 64, 16), &format!("{name} {rad}"), r.text);
    }
    // a switch, a slider, an "on" tile, a button, a chip
    let cx = m + 5 * 84 + 12;
    let sy = y + 4;
    ui.cv.style.radius = 9;
    ui.cv.pxbox(R::new(cx, sy, tokens::size::SWITCH_W, tokens::size::SWITCH_H), &BoxStyle::new(r.accent, r.accent));
    ui.cv.pxbox(R::new(cx + tokens::size::SWITCH_W - tokens::size::SWITCH_H + 2, sy + 2, tokens::size::SWITCH_H - 4, tokens::size::SWITCH_H - 4), &BoxStyle::new(t.on_accent, t.on_accent));
    let tx = cx + 50;
    ui.cv.style.radius = 3;
    ui.cv.pxbox(R::new(tx, sy + 6, 100, tokens::size::TRACK_H), &BoxStyle::new(t.glass.card_active, t.border.soft));
    ui.cv.pxbox(R::new(tx, sy + 6, 60, tokens::size::TRACK_H), &BoxStyle::new(r.accent, r.accent));
    ui.cv.style.radius = 8;
    ui.cv.pxbox(R::new(tx + 52, sy + 2, tokens::size::THUMB, tokens::size::THUMB), &BoxStyle::new(r.accent, t.on_accent));
    ui.cv.style.radius = t.radii.lg as u8;
    ui.cv.pxbox(R::new(tx + 124, y, 118, 44), &BoxStyle::new(t.tile_on_fill, t.tile_on_border));
    ui.text_in(PX, R::new(tx + 136, y + 14, 100, 16), &crate::tf!("плитка вкл", "tile on", "bloco ligado"), r.accent);
    ui.cv.style.radius = t.radii.sm as u8;
    ui.cv.pxbox(R::new(tx + 250, y, 96, tokens::size::BUTTON_H), &BoxStyle::new(r.accent, r.accent));
    ui.text_center(PX, R::new(tx + 250, y, 96, tokens::size::BUTTON_H), &crate::tf!("кнопка", "button", "botão"), t.on_accent);
    ui.cv.style.radius = 11;
    let chip_y = y + tokens::size::BUTTON_H + 6;
    let mut chip_x = tx + 250;
    for (name, c) in [("ok", r.success), ("warn", r.warning), ("err", r.error)] {
        ui.cv.pxbox(R::new(chip_x, chip_y, 40, tokens::size::CHIP_H), &BoxStyle::new(c.alpha(0.18), c));
        ui.text_center(PX, R::new(chip_x, chip_y, 40, tokens::size::CHIP_H), name, c);
        chip_x += 44;
    }
    y += 62;
    // the spacing scale
    let mut x = m;
    for s in tokens::SPACE {
        ui.cv.fill(R::new(x, y + 24 - s, s.max(2), s), r.accent2);
        x += s + 8;
    }
    ui.text_in(PX, R::new(x + 6, y + 8, 320, 16), &format!("{:?}", tokens::SPACE), r.text_sub);
    y += 40;

    // motion: the three curves and the duration tokens
    y = caption(ui, &t, m, y, cw, &crate::tf!("движение: кривые и длительности", "motion: curves and durations", "movimento: curvas e durações"));
    let curves: [(&str, fn(f32) -> f32); 3] = [("out_cubic", motion::ease_out_cubic), ("out_back 1.1", |t| motion::out_back(t, motion::OVERSHOOT_BUTTON)), ("spring", |t| motion::spring_unit(t, motion::SPRING_STIFFNESS, motion::SPRING_DAMPING))];
    let (pw, ph) = (150, 80);
    for (i, (name, f)) in curves.iter().enumerate() {
        let px = m + i as i32 * (pw + 40);
        ui.cv.style.radius = t.radii.sm as u8;
        ui.cv.pxbox(R::new(px, y, pw, ph + 20), &BoxStyle::new(t.glass.card, t.border.soft));
        let base = y + 10 + ph * 3 / 4;
        ui.cv.fill(R::new(px + 8, base, pw - 16, 1), t.border.soft);
        for k in 0..(pw - 16) {
            let v = f(k as f32 / (pw - 17) as f32);
            ui.cv.fill(R::new(px + 8 + k, base - (v * (ph as f32 * 0.6)).round() as i32, 2, 2), r.accent);
        }
        ui.text_in(PX, R::new(px + 8, y + ph + 2, pw - 16, 16), name, r.text_sub);
    }
    let tx = m + 3 * (pw + 40);
    for (i, (name, ms)) in [("FAST", motion::FAST), ("NORMAL", motion::NORMAL), ("SLOW", motion::SLOW)].iter().enumerate() {
        let ry = y + i as i32 * 30;
        ui.text_in(PX, R::new(tx, ry, 70, 16), name, r.text_sub);
        ui.cv.style.radius = 3;
        ui.cv.pxbox(R::new(tx + 70, ry + 4, (*ms / 2.0) as i32, 8), &BoxStyle::new(r.accent, r.accent));
        ui.text_in(PX, R::new(tx + 80 + (*ms / 2.0) as i32, ry, 70, 16), &format!("{} ms", *ms as i32), r.text);
    }
    let _ = h;
}
