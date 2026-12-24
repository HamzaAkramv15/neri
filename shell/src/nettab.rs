// Settings -> network: the Wi-Fi page that was missing (the bar popup had it, Settings did not). The radio, the networks in range with signal,
// lock and the connected one marked, a password field under the network being joined, a scan button, the active connections, and a way into the
// full connection editor (VPN, ethernet, hotspot). Data and actions are the popup's (`st.net`, net.rs, Act::Wifi*): one source of truth.
// i18n: pairs

use crate::app::State;
use crate::font::PX;
use crate::gfx::R;
use crate::settings::title;
use crate::netx::NetOp;
use crate::ui::{Act, Tone, Ui};
use crate::tf;

/// the sections of the page: name, icon, the SCycle key that opens it (setclick.rs)
const PAGES: [(&str, &str, &str); 5] = [("wi-fi", "net", "net_page_wifi"), ("сохранённые", "pin", "net_page_known"), ("точка доступа", "cloud", "net_page_hotspot"), ("vpn", "lock", "net_page_vpn"), ("кабель", "gauge", "net_page_wired")];

pub fn tab(ui: &mut Ui, st: &State, b: R) {
    let mut x = b.x;
    for (i, (name, icon, act)) in PAGES.into_iter().enumerate() {
        let bw = ui.w(PX, name) + 36;
        ui.button(R::new(x, b.y, bw, 24), name, icon, Tone::Ghost, st.net_page == i as u8, true, Act::SCycle(act));
        x += bw + 6;
    }
    let b = R::new(b.x, b.y + 34, b.w, b.h - 34);
    match st.net_page {
        1 => known_page(ui, st, b),
        2 => hotspot_page(ui, st, b),
        3 => vpn_page(ui, st, b),
        4 => wired_page(ui, st, b),
        _ => wifi_page(ui, st, b),
    }
}

/// the plain sentence of the last action, under the section's switches
fn note(ui: &mut Ui, st: &State, b: R, y: i32) -> i32 {
    let t = ui.t;
    if st.net.msg.is_empty() {
        return y;
    }
    ui.wrap(PX, R::new(b.x, y, b.w, 40), crate::i18n::tr(&st.net.msg), if st.net.busy { t.text_dim } else { t.warn }, 2);
    y + 42
}

fn wifi_page(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let s = &st.net;
    let half = (b.w - 20) / 2;
    let mut y = title(ui, b.x, b.y, b.w, "wi-fi");
    if !s.loaded {
        ui.text_in(PX, R::new(b.x, y, b.w, 20), "читаю сети…", t.text_faint);
        return;
    }
    ui.toggle(R::new(b.x, y, b.w, 40), "режим «в самолёте»", "wi-fi и мобильная сеть выключены (bluetooth не затрагивает)", s.airplane, Act::Net(NetOp::Airplane(!s.airplane)));
    y += 46;
    if !s.wifi_present {
        ui.wrap(PX, R::new(b.x, y, b.w, 60), "адаптера wi-fi не видно: в машине его нет или NetworkManager не запущен (systemctl enable --now NetworkManager)", t.text_faint, 3);
        y += 70;
    } else {
        ui.toggle(R::new(b.x, y, half, 40), "wi-fi", if s.wifi_on { "включён" } else { "выключен" }, s.wifi_on, Act::Wifi(!s.wifi_on));
        if s.wifi_on {
            ui.button(R::new(b.x + half + 20, y + 6, 180, 28), if s.scanning { "ищу сети…" } else if s.busy { "работаю…" } else { "искать сети" }, "search", Tone::Plain, s.busy || s.scanning, !(s.busy || s.scanning), Act::WifiRescan);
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

/// saved Wi-Fi profiles: connect automatically, forget (asks once)
fn known_page(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let s = &st.net;
    let mut y = title(ui, b.x, b.y, b.w, "сохранённые сети");
    y = note(ui, st, b, y);
    if !s.loaded {
        ui.text_in(PX, R::new(b.x, y, b.w, 20), "читаю сети…", t.text_faint);
        return;
    }
    if s.saved.is_empty() {
        ui.wrap(PX, R::new(b.x, y, b.w, 40), "сохранённых сетей нет: сеть сохраняется, когда ты к ней подключился", t.text_faint, 2);
        return;
    }
    for k in &s.saved {
        let r = R::new(b.x, y, b.w, 34);
        ui.cv.fill(R::new(r.x, r.bottom() - 1, r.w, 1), t.border);
        if st.net_forget == k.uuid {
            ui.text_in(PX, R::new(r.x, r.y, r.w - 250, r.h), &tf!("забыть «{}»?", "forget “{}”?", "esquecer “{}”?", k.name), t.warn);
            ui.button(R::new(r.right() - 240, r.y + 3, 130, 28), "да, забыть", "trash", Tone::Danger, false, !s.busy, Act::Net(NetOp::Forget(k.uuid.clone())));
            ui.button(R::new(r.right() - 104, r.y + 3, 104, 28), "отмена", "close", Tone::Plain, false, true, Act::NetForgetCancel);
        } else {
            let name = if k.active { tf!("{} · подключена", "{} · connected", "{} · conectada", k.name) } else { k.name.clone() };
            ui.text_in(PX, R::new(r.x, r.y, r.w - 370, r.h), &name, if k.active { t.text_hi } else { t.text });
            ui.toggle(R::new(r.right() - 360, r.y + 5, 250, 24), "подключаться сама", "", k.auto, Act::Net(NetOp::Auto(k.uuid.clone(), !k.auto)));
            ui.button(R::new(r.right() - 100, r.y + 3, 100, 28), "забыть", "trash", Tone::Plain, false, !s.busy, Act::NetForgetAsk(k.uuid.clone()));
        }
        y += 38;
    }
}

/// a hotspot: one switch, the generated name and password while it runs
fn hotspot_page(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let s = &st.net;
    let mut y = title(ui, b.x, b.y, b.w, "точка доступа");
    y = note(ui, st, b, y);
    if !s.loaded {
        ui.text_in(PX, R::new(b.x, y, b.w, 20), "читаю сети…", t.text_faint);
        return;
    }
    if !s.wifi_present {
        ui.wrap(PX, R::new(b.x, y, b.w, 60), "адаптера wi-fi не видно: в машине его нет или NetworkManager не запущен (systemctl enable --now NetworkManager)", t.text_faint, 3);
        return;
    }
    ui.wrap(PX, R::new(b.x, y, b.w, 40), "раздай интернет другим устройствам: имя и пароль придумаются сами. Адаптер на это время отключается от обычной сети wi-fi", t.text_dim, 2);
    y += 46;
    match &s.hotspot {
        Some(h) => {
            ui.text_in(PX, R::new(b.x, y, 200, 24), "имя сети", t.text_dim);
            ui.text_in(PX, R::new(b.x + 200, y, b.w - 200, 24), &h.ssid, t.text_hi);
            y += 28;
            ui.text_in(PX, R::new(b.x, y, 200, 24), "пароль", t.text_dim);
            ui.text_in(PX, R::new(b.x + 200, y, b.w - 200, 24), &h.pass, t.text_hi);
            y += 40;
            ui.button(R::new(b.x, y, 260, 30), if s.busy { "работаю…" } else { "выключить точку доступа" }, "close", Tone::Danger, false, !s.busy, Act::Net(NetOp::HotspotOff));
        }
        None => {
            ui.button(R::new(b.x, y, 260, 30), if s.busy { "работаю…" } else { "включить точку доступа" }, "cloud", Tone::Primary, false, !s.busy && s.wifi_on, Act::Net(NetOp::HotspotOn));
            if !s.wifi_on {
                ui.text_in(PX, R::new(b.x + 276, y, b.w - 276, 30), "wi-fi выключен: включи его на первой вкладке", t.text_faint);
            }
        }
    }
}

/// VPN profiles that NetworkManager has; a secret is never read or shown
fn vpn_page(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let s = &st.net;
    let mut y = title(ui, b.x, b.y, b.w, "vpn");
    y = note(ui, st, b, y);
    if !s.loaded {
        ui.text_in(PX, R::new(b.x, y, b.w, 20), "читаю сети…", t.text_faint);
        return;
    }
    if s.vpns.is_empty() {
        ui.wrap(PX, R::new(b.x, y, b.w, 40), "vpn-подключений нет: добавь одно в «все подключения» (OpenVPN, WireGuard и другие)", t.text_faint, 2);
        y += 46;
    }
    for v in &s.vpns {
        let r = R::new(b.x, y, b.w, 34);
        ui.cv.fill(R::new(r.x, r.bottom() - 1, r.w, 1), t.border);
        ui.text_in(PX, R::new(r.x, r.y, r.w - 330, r.h), &v.name, if v.active { t.text_hi } else { t.text });
        let kind = if v.kind == "wireguard" { "WireGuard" } else { "VPN" };
        ui.text_right(PX, R::new(r.x, r.y, r.w - 170, r.h), &if v.active { tf!("{kind} · подключён", "{kind} · connected", "{kind} · conectado") } else { kind.to_string() }, if v.active { t.ok } else { t.text_dim });
        let (label, icon) = if v.active { ("отключить", "close") } else { ("подключить", "check") };
        ui.button(R::new(r.right() - 150, r.y + 3, 150, 28), label, icon, if v.active { Tone::Plain } else { Tone::Primary }, false, !s.busy, Act::Net(NetOp::Vpn(v.uuid.clone(), !v.active)));
        y += 38;
    }
    ui.button(R::new(b.x, y + 10, 400, 30), "все подключения: vpn, кабель, точка доступа", "gear", Tone::Plain, false, true, Act::NetEditor);
}

/// the cable and the other links: address, speed, the metered switch
fn wired_page(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let s = &st.net;
    let mut y = title(ui, b.x, b.y, b.w, "кабель и другие подключения");
    y = note(ui, st, b, y);
    if !s.loaded {
        ui.text_in(PX, R::new(b.x, y, b.w, 20), "читаю сети…", t.text_faint);
        return;
    }
    if s.links.is_empty() {
        ui.text_in(PX, R::new(b.x, y, b.w, 20), "сетевых устройств не видно", t.text_faint);
        y += 28;
    }
    for l in &s.links {
        let up = l.state == "connected";
        let name = if l.conn.is_empty() { l.dev.clone() } else { l.conn.clone() };
        ui.text_in(PX, R::new(b.x, y, b.w - 20, 22), &format!("{name} · {}", l.dev), if up { t.text_hi } else { t.text });
        y += 24;
        let line = if up {
            let mut v = vec![if l.ip.is_empty() { crate::i18n::tr("адрес не получен").to_string() } else { tf!("адрес {}", "address {}", "endereço {}", l.ip) }];
            if !l.speed.is_empty() {
                v.push(tf!("скорость {}", "speed {}", "velocidade {}", l.speed));
            }
            v.join(" · ")
        } else if l.kind == "ethernet" && l.state == "unavailable" {
            crate::i18n::tr("кабель не подключён").to_string()
        } else {
            crate::i18n::tr("не подключено").to_string()
        };
        ui.text_in(PX, R::new(b.x + 14, y, b.w - 14, 20), &line, t.text_dim);
        y += 26;
        if up && !l.uuid.is_empty() {
            ui.toggle(R::new(b.x + 14, y, b.w - 14, 24), "лимитное подключение", "", l.metered, Act::Net(NetOp::Metered(l.uuid.clone(), l.dev.clone(), !l.metered)));
            y += 28;
        }
        y += 10;
    }
    ui.wrap(PX, R::new(b.x, y, b.w, 40), "лимитное: система и программы реже качают большие обновления", t.text_faint, 2);
    y += 46;
    ui.button(R::new(b.x, y, 400, 30), "все подключения: vpn, кабель, точка доступа", "gear", Tone::Plain, false, true, Act::NetEditor);
}
