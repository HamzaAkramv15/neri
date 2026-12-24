// Питание: столбик кнопок.
// Стрелки/Tab — выбор, Enter — выполнить, буква — сразу, Esc — закрыть.

use crate::app::{App, SKind, State};
use crate::font::PX;
use crate::gfx::R;
use crate::ui::{Act, Tone, Ui};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};

pub const SIZE: (i32, i32) = (306, 272);

/// the Orbit window: a row of five cards (the spec's 620 wide) with the room the shadow needs around it
const ORBIT_PLATE: (i32, i32) = (740, 164);
const ORBIT_ROOM: i32 = 12;

/// the size of the window for the look in use
pub fn size(set: &crate::config::Settings) -> (i32, i32) {
    if set.look_id() == neri_px::look::LookId::Orbit { (ORBIT_PLATE.0 + 2 * ORBIT_ROOM, ORBIT_PLATE.1 + 2 * ORBIT_ROOM) } else { SIZE }
}

pub const ACTIONS: &[(&str, &str, &str, &str)] = &[
    ("lock", "заблокировать", "L", "lock"),
    ("moon", "сон", "S", "sleep"),
    ("exit", "выйти", "E", "logout"),
    ("reboot", "перезагрузка", "R", "reboot"),
    ("power", "выключить", "P", "poweroff"),
];

pub fn draw(ui: &mut Ui, st: &State, w: i32, h: i32) {
    if crate::orbitkit::on(st) {
        return draw_orbit(ui, st, w, h);
    }
    let t = ui.t;
    let fr = R::new(0, 0, w - 6, h - 6);
    if crate::bar::window_plate(ui, st, fr) {
        ui.zone(fr, Act::Block, crate::ui::Cur::Default);
    } else {
        ui.frame(fr, false);
    }
    ui.header(R::new(1, 1, fr.w - 2, 30), "power", "питание", "");
    for (i, (icon, text, key, _)) in ACTIONS.iter().enumerate() {
        let r = R::new(16, 44 + i as i32 * 38, fr.w - 32, 32);
        let danger = i == ACTIONS.len() - 1;
        let cur = st.power_cur == i;
        let arm = armed(st, ACTIONS[i].3);
        if arm {
            // до конца ожидания перерисовываться, чтобы надпись вернулась сама
            ui.anim = true;
        }
        let label = if arm { "нажми ещё раз" } else { text };
        ui.button(r, label, icon, if danger || arm { Tone::Danger } else { Tone::Plain }, arm, true, Act::PowerDo(i));
        if cur {
            ui.cv.outline(r, t.ember, 1);
        }
        // K-12: on the filled danger button (and the armed one) the hint is drawn in the on-fill colour: the faint role on red was 1.8:1
        let hint = if danger || arm { t.text_hi } else { t.text_faint };
        ui.text_right(PX, R::new(r.x, r.y, r.w - 10, r.h), key, hint);
    }
}

/// the Orbit window: a glass plate, a header (power glyph, title, live uptime) and five equal cards in a row: a round icon holder, the label,
/// the key hint in the corner. The chosen card (keys, pointer) has the accent border; an armed one is red and asks for a second press
fn draw_orbit(ui: &mut Ui, st: &State, w: i32, h: i32) {
    use crate::orbitkit as ok;
    let t = ui.t;
    let tk = ok::tok(ui, st);
    let fr = R::new(ORBIT_ROOM, ORBIT_ROOM, w - 2 * ORBIT_ROOM, h - 2 * ORBIT_ROOM);
    let own = ok::Own { radius: -1, alpha: st.set.window_alpha, border: -1, shadow: -1, blur: st.set.blur_shell && !st.set.lite, room: ORBIT_ROOM };
    ok::plate(ui, st, fr, neri_px::tokens::Plate::Window, &own);
    ui.zone(fr, Act::Block, crate::ui::Cur::Default);
    let m = ok::motion(st, "windows", neri_px::motion::Group::Hover);
    let pad = 16;
    // header: a 24 px tile with the glyph, the title, the uptime at the right end
    let head = R::new(fr.x + pad, fr.y + pad, fr.w - 2 * pad, 24);
    let tile = R::new(head.x, head.y, 24, 24);
    crate::widgetpanel::round_fill(ui, tile, tk.radii.sm, tk.roles.accent.alpha(0.16));
    ok::glyph(ui, "power", tile, 14, tk.roles.accent);
    ui.note(neri_px::a11y::Role::Heading, "питание", "", head, false, false, true, 0.0);
    ui.text_in(ok::title(), R::new(tile.right() + 8, head.y, head.w / 2, head.h), "питание", t.text_hi);
    let s = neri_px::time::uptime_secs();
    let up = if s >= 86400 { crate::tf!("работает {} д {} ч {} мин", "up {} d {} h {} min", "ligado há {} d {} h {} min", s / 86400, s / 3600 % 24, s / 60 % 60) } else { crate::tf!("работает {} ч {} мин", "up {} h {} min", "ligado há {} h {} min", s / 3600, s / 60 % 60) };
    ui.text_right(ok::small(), R::new(head.x + head.w / 2, head.y, head.w / 2, head.h), &up, tk.roles.text_sub);
    // the cards
    let n = ACTIONS.len() as i32;
    let gap = 8;
    let area = R::new(fr.x + pad, head.bottom() + 12, fr.w - 2 * pad, fr.bottom() - pad - (head.bottom() + 12));
    let cell = (area.w - (n - 1) * gap) / n;
    for (i, x) in ok::equal_cells(area, n, cell, gap).into_iter().enumerate() {
        let (icon, text, key, act) = ACTIONS[i];
        let r = R::new(x, area.y, cell, area.h);
        let danger = act == "poweroff";
        let arm = armed(st, act);
        if arm {
            ui.anim = true;
        }
        let hot = ui.hover(r) || st.power_cur == i;
        let k = crate::panel_look::tween(ui, st, (7000, i as i32), if hot { 1.0 } else { 0.0 }, m.fast(neri_px::motion::Group::Hover));
        let ink = if danger || arm { t.err } else { tk.roles.accent };
        let base = if arm { t.err.alpha(0.18) } else { tk.glass.card };
        let fill = base.lerp(if arm { t.err.alpha(0.28) } else { tk.glass.card_hover }, k.clamp(0.0, 1.0));
        let rad = tk.radii.md;
        crate::widgetpanel::round_fill(ui, r, rad, fill);
        let edge = if arm { t.err.alpha(0.85) } else if st.power_cur == i { tk.border.focus } else { tk.border.soft.lerp(tk.border.glass_hover, k.clamp(0.0, 1.0)) };
        crate::widgetpanel::round_ring(ui, r, rad, 1, edge);
        let holder = R::new(r.x + ok::centre(r, 36, 36).x - r.x, r.y + 14, 36, 36);
        crate::widgetpanel::round_fill(ui, holder, 18, ink.alpha(0.16));
        ok::glyph(ui, icon, holder, 20, ink);
        let label = if arm { "нажми ещё раз" } else { text };
        ui.note(neri_px::a11y::Role::Button, label, "", r, false, st.power_cur == i, true, 0.0);
        let lr = R::new(r.x + 6, holder.bottom() + 8, r.w - 12, 16);
        ui.text_center(ok::small(), lr, label, if arm { t.err } else { t.text_hi });
        // the key: a small caption under the label, the number of the card is a second way to it
        ui.text_center(ok::micro(), R::new(r.x + 6, lr.bottom() + 2, r.w - 12, 12), &format!("{key} · {}", i + 1), tk.roles.text_sub);
        ui.zone(r, Act::PowerDo(i), crate::ui::Cur::Pointer);
    }
}

/// действия, которые делаются только вторым нажатием (DH13)
pub fn confirm_needed(a: &str) -> bool {
    matches!(a, "logout" | "reboot" | "poweroff")
}

/// K-35 and ADR 0012: every power action that really runs is written to the journal (`neri history`) with its time and how reversible it is, so
/// the next time the owner finds themselves on a text terminal the history says whether the power menu had logged them out, put the machine
/// to sleep or done nothing at all
pub fn log_action(a: &str) {
    use crate::txlog::Class;
    let (what, class) = match a {
        "lock" => ("lock the screen", Class::Partly),
        "sleep" => ("lock the screen and sleep", Class::Partly),
        "logout" => ("log out", Class::Never),
        "reboot" => ("restart the computer", Class::Never),
        "poweroff" => ("shut the computer down", Class::Never),
        _ => return,
    };
    if let Err(e) = crate::txlog::default().record("power menu", what, class, serde_json::Value::Null) {
        eprintln!("neri: could not write the journal: {e}");
    }
}

/// сколько ждать второго нажатия
pub const ARM: std::time::Duration = std::time::Duration::from_secs(4);

/// первое нажатие этого действия было только что
pub fn armed(st: &State, a: &str) -> bool {
    st.power_arm.as_ref().is_some_and(|(k, t)| k == a && t.elapsed() < ARM)
}

impl App {
    pub fn power_do(&mut self, i: usize) {
        let Some(a) = ACTIONS.get(i) else { return };
        // первое нажатие опасного действия только взводит его: меню остаётся, кнопка просит нажать ещё раз
        if confirm_needed(a.3) && !armed(&self.st, a.3) {
            self.st.power_cur = i;
            self.sys_action(a.3);
            return;
        }
        self.close_modal();
        self.sys_action(a.3);
    }

    pub fn power_key(&mut self, e: &KeyEvent) {
        let n = ACTIONS.len();
        match e.keysym {
            Keysym::Escape => self.close_modal(),
            Keysym::Down | Keysym::Right | Keysym::Tab => self.st.power_cur = (self.st.power_cur + 1) % n,
            Keysym::Up | Keysym::Left | Keysym::ISO_Left_Tab => self.st.power_cur = (self.st.power_cur + n - 1) % n,
            Keysym::Return | Keysym::KP_Enter | Keysym::space => {
                let c = self.st.power_cur;
                self.power_do(c);
            }
            Keysym::_1 | Keysym::_2 | Keysym::_3 | Keysym::_4 | Keysym::_5 if self.st.set.look_id() == neri_px::look::LookId::Orbit => {
                // the Orbit cards are numbered: 1..5 do what a press on the card does
                let i = (e.keysym.raw() - Keysym::_1.raw()) as usize;
                self.power_do(i);
            }
            _ => {
                // буква — и в русской раскладке (по месту клавиши), и в AZERTY (по подписи)
                if let Some(c) = crate::keys::latin_letter(e) {
                    if let Some(i) = ACTIONS.iter().position(|a| a.2.starts_with(c)) {
                        self.power_do(i);
                    }
                }
            }
        }
        self.dirty(&SKind::Modal);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// DH13: выход, перезагрузка и выключение — только вторым нажатием, в течение ARM; сон и блокировка — сразу
    #[test]
    fn only_the_harmful_actions_wait_for_a_second_press() {
        for a in ["logout", "reboot", "poweroff"] {
            assert!(confirm_needed(a));
        }
        for a in ["lock", "sleep", "settings"] {
            assert!(!confirm_needed(a));
        }
        assert!(ARM.as_secs() >= 3, "long enough to read the label");
    }
}
