// Питание: столбик кнопок.
// Стрелки/Tab — выбор, Enter — выполнить, буква — сразу, Esc — закрыть.

use crate::app::{App, SKind, State};
use crate::font::PX;
use crate::gfx::R;
use crate::ui::{Act, Tone, Ui};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};

pub const SIZE: (i32, i32) = (306, 272);

pub const ACTIONS: &[(&str, &str, &str, &str)] = &[
    ("lock", "заблокировать", "L", "lock"),
    ("moon", "сон", "S", "sleep"),
    ("exit", "выйти", "E", "logout"),
    ("reboot", "перезагрузка", "R", "reboot"),
    ("power", "выключить", "P", "poweroff"),
];

pub fn draw(ui: &mut Ui, st: &State, w: i32, h: i32) {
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

/// действия, которые делаются только вторым нажатием (DH13)
pub fn confirm_needed(a: &str) -> bool {
    matches!(a, "logout" | "reboot" | "poweroff")
}

/// K-35: every power action that really runs is written down with the time (`~/.local/state/neri/power.log`, 64 KB at most), so the next
/// time the owner finds themselves on a text terminal the log says whether the power menu had logged them out, put the machine to sleep or
/// done nothing at all
pub fn log_action(a: &str) {
    use std::io::Write;
    let p = crate::config::state_dir().join("power.log");
    let big = std::fs::metadata(&p).map(|m| m.len() > 64 << 10).unwrap_or(false);
    if big {
        crate::config::rm_file(&p);
    }
    // seconds since 1970: `date -d @N` shows the time
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let line = format!("{secs} {a}\n");
    match std::fs::OpenOptions::new().create(true).append(true).open(&p).and_then(|mut f| f.write_all(line.as_bytes())) {
        Ok(()) => crate::config::chmod(&p, 0o600),
        Err(e) => eprintln!("neri: could not write the power log: {e}"),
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
