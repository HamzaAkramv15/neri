// Settings → colour → studio: the Appearance Studio of the Orbit look in one place. The look switch (three cards with a small picture of
// each look's shape), the global glass, corner, blur and shadow values, and "who wins": for each of the four groups and for the surfaces
// that keep values of their own, whether the window's own value or the shared one is used (overrides.rs).

use crate::app::State;
use crate::font::PX;
use crate::gfx::{BoxStyle, R};
use crate::settings::opt_btn;
use crate::ui::{Act, Cur, Ui};
use neri_px::look::LookId;
use neri_px::style::Style;

const CARD_H: i32 = 72;

/// the three looks a person can pick here, with the style each draws its picture in
const LOOKS: [(LookId, &str, &str, Style); 3] = [
    (LookId::Orbit, "орбита", "look_orbit", Style::ORBIT),
    (LookId::Hybrid, "гибрид", "look_hybrid", Style::PIXEL),
    (LookId::Plain, "нейтральный", "look_plain", Style::PLAIN),
];

fn who(v: &str) -> &'static str {
    match v {
        "surface" => "своё",
        "global" => "общее",
        _ => "как общее",
    }
}

fn who_global(v: &str) -> &'static str {
    if v == "global" {
        "общее"
    } else {
        "своё"
    }
}

pub fn tab(ui: &mut Ui, st: &State, b: R, head_w: i32) {
    let t = ui.t;
    let s = &st.set;
    let flat = crate::settings::flat();
    let pad = if flat { crate::settings::CARD_PAD } else { 0 };
    let (ix, iw) = (b.x + pad, b.w - 2 * pad);
    let half = (iw - 20) / 2;
    let x2 = ix + half + 20;
    let now = s.look_id();
    let gap = if flat { 12 } else { 0 };
    // 1. the look switch: a card per look, the picture is drawn in that look's own shape
    let h1 = 36 + CARD_H + 12 + if now != LookId::Hybrid { 34 } else { 0 } + 4;
    let top = if flat { 30 } else { 0 };
    let mut y = crate::settings::card(ui, R::new(b.x, b.y + top, if flat { b.w } else { head_w }, h1), "вид рабочего стола");
    let cw = (iw - 2 * 10) / 3;
    for (i, (id, name, key, style)) in LOOKS.iter().enumerate() {
        let r = R::new(ix + i as i32 * (cw + 10), y, cw, CARD_H);
        let on = now == *id;
        let hov = ui.hover(r);
        ui.cv.pxbox(r, &BoxStyle::new(if on { t.red.alpha(0.14) } else { t.surface.alpha(0.6) }, if on { t.red } else if hov { t.text_dim } else { t.border }));
        let keep = ui.cv.style;
        ui.cv.style = *style;
        let pic = R::new(r.x + 10, r.y + 10, 52, r.h - 20);
        ui.cv.pxbox(pic, &BoxStyle::new(t.bg, t.border).shadow(1));
        ui.cv.pxbox(R::new(pic.x + 6, pic.y + 6, pic.w - 12, 8), &BoxStyle::new(t.surface_hi, t.border));
        ui.cv.pxbox(R::new(pic.x + 6, pic.y + 18, 22, pic.h - 24), &BoxStyle::new(if on { t.red } else { t.surface }, t.border));
        ui.cv.style = keep;
        ui.text_in(PX, R::new(r.x + 70, r.y, r.w - 78, r.h), name, if on { t.text_hi } else { t.text });
        ui.note(neri_px::a11y::Role::Button, name, "", r, false, on, true, 0.0);
        ui.zone(r, Act::SCycle(key), Cur::Pointer);
    }
    y += CARD_H + 10;
    if now != LookId::Hybrid {
        ui.button(R::new(ix, y, half, 26), "вернуть прежний вид", "", crate::ui::Tone::Plain, false, true, Act::SCycle("look_back"));
    }
    y = b.y + top + h1 + gap;
    // 2. glass, corners, shadow
    let h2 = 36 + 50 + 36 + 30 + 4;
    let c2 = y;
    let mut y = crate::settings::card(ui, R::new(b.x, c2, b.w, h2), "стекло, углы, тень");
    let pct = |v: f32| format!("{:.0}%", v * 100.0);
    ui.slider(R::new(ix, y, half, 40), "плотность панелей", (s.glass - 0.15) / 0.85, &pct(s.glass), 12, Act::SSlider("glass", 0.15, 1.0, 17));
    ui.slider(R::new(x2, y, half, 40), "сила размытия", (s.blur_strength - 1) as f32 / 7.0, &format!("{}/8", s.blur_strength), 7, Act::SSlider("blur_strength", 1.0, 8.0, 7));
    y += 50;
    let rad = if s.radius < 0 { "как у стиля".to_string() } else { format!("{} px", s.radius) };
    opt_btn(ui, R::new(ix, y, half, 26), "радиус углов", &rad, Act::SCycle("radius"));
    opt_btn(ui, R::new(x2, y, half, 26), "тень", crate::settabs::shadow_name(&s.shadow), Act::SCycle("shadow"));
    y += 36;
    ui.toggle(R::new(ix, y, half, 26), "размытие под панелями", "", s.blur_shell, Act::SBool("blur_shell"));
    ui.toggle(R::new(x2, y, half, 26), "размытие под терминалами", "", s.blur_term, Act::SBool("blur_term"));
    // 3. who wins
    let h3 = 36 + 24 + 36 + 3 * 34 + 6;
    let c3 = c2 + h2 + gap + if flat { 0 } else { 40 };
    let mut y = crate::settings::card(ui, R::new(b.x, c3, b.w, h3), "окно или общее");
    ui.text_in(PX, R::new(ix, y - 4, iw, 18), "общее навязано окнам, свои значения хранятся, но не действуют", t.text_faint);
    y += 20;
    ui.toggle(R::new(ix, y, iw, 26), "общее главнее своего везде", "", s.override_mode == "global", Act::SCycle("override_mode"));
    y += 36;
    for (i, (label, v, key)) in [("скругление", &s.override_radius, "override_radius"), ("непрозрачность", &s.override_opacity, "override_opacity"), ("размытие", &s.override_blur, "override_blur"), ("тень", &s.override_shadow, "override_shadow")].into_iter().enumerate() {
        let r = R::new(if i % 2 == 0 { ix } else { x2 }, y, half, 26);
        opt_btn(ui, r, label, who(v), Act::SCycle(key));
        if i % 2 == 1 {
            y += 34;
        }
    }
    opt_btn(ui, R::new(ix, y, half, 26), "виджеты", who_global(&s.widget_override_mode), Act::SCycle("widget_override"));
    opt_btn(ui, R::new(x2, y, half, 26), "уведомления", who_global(&s.notif_override), Act::SCycle("notif_override"));
}
