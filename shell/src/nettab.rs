// Settings -> network: the Wi-Fi page that was missing (the bar popup had it, Settings did not). The radio, the networks in range with signal,
// lock and the connected one marked, a password field under the network being joined, a scan button, the active connections, and a way into the
// full connection editor (VPN, ethernet, hotspot). Data and actions are the popup's (`st.net`, net.rs, Act::Wifi*): one source of truth.
// i18n: pairs

use crate::app::State;
use crate::font::PX;
use crate::gfx::R;
use crate::settings::title;
use crate::ui::{Act, Tone, Ui};

pub fn tab(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let s = &st.net;
    let half = (b.w - 20) / 2;
    let mut y = title(ui, b.x, b.y, b.w, "wi-fi");
    if !s.loaded {
        ui.text_in(PX, R::new(b.x, y, b.w, 20), "читаю сети…", t.text_faint);
        return;
    }
    if !s.wifi_present {
        ui.wrap(PX, R::new(b.x, y, b.w, 60), "адаптера wi-fi не видно: в машине его нет или NetworkManager не запущен (systemctl enable --now NetworkManager)", t.text_faint, 3);
        y += 70;
    } else {
        ui.toggle(R::new(b.x, y, half, 40), "wi-fi", if s.wifi_on { "включён" } else { "выключен" }, s.wifi_on, Act::Wifi(!s.wifi_on));
        if s.wifi_on {
            ui.button(R::new(b.x + half + 20, y + 6, 180, 28), if s.busy { "работаю…" } else { "искать сети" }, "search", Tone::Plain, s.busy, !s.busy, Act::WifiRescan);
        }
        y += 46;
        if !s.msg.is_empty() {
            let c = if s.busy { t.text_dim } else { t.warn };
            ui.text_in(PX, R::new(b.x, y, b.w, 20), crate::i18n::tr(&s.msg), c);
            y += 26;
        }
        if s.wifi_on {
            y = title(ui, b.x, y, b.w, "сети рядом");
            if s.nets.is_empty() {
                ui.text_in(PX, R::new(b.x, y, b.w, 20), "сетей не видно: нажми «искать сети»", t.text_faint);
                y += 28;
            }
            for n in &s.nets {
                let r = R::new(b.x, y, b.w, 30);
                ui.button(r, "", "", Tone::Ghost, n.active, !s.busy, Act::WifiNet(n.ssid.clone()));
                // the signal as four bars
                for k in 0..4 {
                    let on = n.signal as i32 > k * 25;
                    ui.cv.fill(R::new(r.x + 8 + k * 5, r.y + 21 - k * 3, 4, 4 + k * 3), if on { if n.active { t.ember } else { t.red } } else { t.border });
                }
                let name = if n.ssid.is_empty() { crate::i18n::tr("скрытая сеть").to_string() } else { n.ssid.clone() };
                ui.text_in(PX, R::new(r.x + 40, r.y, r.w - 200, r.h), &name, if n.active { t.text_hi } else { t.text });
                let note = if n.active {
                    crate::i18n::tr("подключено")
                } else if n.known {
                    crate::i18n::tr("сохранена")
                } else if n.secure {
                    crate::i18n::tr("нужен пароль")
                } else {
                    crate::i18n::tr("открытая")
                };
                ui.text_right(PX, R::new(r.x, r.y, r.w - 44, r.h), note, if n.active { t.text_hi } else { t.text_dim });
                if n.secure {
                    ui.cv.icon("lock", r.right() - 30, r.cy() - 7, 2, if n.active { t.text_hi } else if n.known { t.text_dim } else { t.text_faint });
                }
                y += 34;
                if st.wifi_target == n.ssid {
                    let focused = st.field_focus == Some("wifi");
                    ui.field(R::new(b.x + 40, y, b.w - 160, 32), &st.wifi_pass, "пароль", focused, true, Act::SField("wifi"));
                    ui.button(R::new(b.right() - 108, y + 2, 108, 28), "войти", "check", Tone::Primary, false, true, Act::WifiNet(n.ssid.clone()));
                    y += 46;
                }
            }
        }
    }
    if !s.active.is_empty() {
        y = title(ui, b.x, y + 6, b.w, "подключения сейчас");
        for (name, kind, dev) in &s.active {
            ui.text_in(PX, R::new(b.x, y, b.w - 200, 20), name, t.text);
            ui.text_right(PX, R::new(b.x, y, b.w, 20), &format!("{kind} · {dev}"), t.text_dim);
            y += 24;
        }
    }
    y += 10;
    ui.button(R::new(b.x, y, 400, 30), "все подключения: vpn, кабель, точка доступа", "gear", Tone::Plain, false, true, Act::NetEditor);
}
