// Службы: что из D-Bus и порталов делает сам шелл (сервер уведомлений, трей, обложки музыки из сети)
// и модули: окно пароля polkit, выбор экрана, автоподключение (neri-agents, его файл agents.json),
// диалог файлов (neri-files). Каждую можно выключить и отдать другой программе (mako, waybar,
// polkit-gnome, GTK-портал).
// Порталы пишутся в ~/.config/xdg-desktop-portal/niri-portals.conf (только если файл наш).

use crate::app::{App, State};
use crate::config::Settings;
use crate::gfx::R;
use crate::settings::{step_in, title};
use crate::ui::{Act, Tone, Ui};

const PORTALS_HEAD: &str = "# neri: written by neri-shell (settings → services); edit it there or in ~/.config/neri/shell.json";

/// niri-portals.conf: файлы и показ экрана — neri или GTK/GNOME, остальное — как в niri
pub fn portals_conf(s: &Settings) -> String {
    let fc = if s.portal_files && crate::proc::have("neri-files") { "neri;gtk;" } else { "gtk;" };
    let sc = if AgentsCfg::load().screencast && crate::proc::have("neri-agents") { "neri-agents;gnome;" } else { "gnome;" };
    format!(
        "{PORTALS_HEAD}\n# file dialogs come from neri-files, the screen-share picker from neri-agents;\n# the rest as niri ships it\n[preferred]\ndefault=gnome;gtk;\norg.freedesktop.impl.portal.Access=gtk;\norg.freedesktop.impl.portal.Notification=gtk;\norg.freedesktop.impl.portal.Secret=gnome-keyring;\norg.freedesktop.impl.portal.FileChooser={fc}\norg.freedesktop.impl.portal.ScreenCast={sc}\n"
    )
}

/// переписать, если файла нет или он наш; свой (без «# neri:») — не трогаем
pub fn write_portals(s: &Settings) {
    let p = crate::config::config_dir().join("xdg-desktop-portal/niri-portals.conf");
    // файл без нашей метки — свой у человека, не трогаем; тот же текст write_atomic не пишет (а зовут
    // сюда каждое изменение настроек, каждый шаг ползунка)
    // без наших бэкендов свой файл не заводим (порталы — как их отдаёт niri)
    let mine = match std::fs::read_to_string(&p) {
        Ok(t) => is_ours(&t),
        Err(_) => crate::proc::have("neri-files") || crate::proc::have("neri-agents"),
    };
    if mine {
        let _ = crate::config::write_state(&p, &portals_conf(s), "the portal settings");
    }
}

/// is this portal file one that this shell (under any of its names) wrote? Before the renames the mark was «# yami:», then «# nemo:»:
/// a file with an old mark is taken over (K-23: a «# nemo:» file kept asking for a file window that no longer exists). A file without a mark
/// is the person's own and is never touched
pub fn is_ours(text: &str) -> bool {
    ["# neri:", "# nemo:", "# yami:"].iter().any(|m| text.starts_with(m))
}

/// переключатели вкладки; true — ключ наш
pub fn toggle(s: &mut Settings, k: &str) -> bool {
    let v = match k {
        "agent_notif" => &mut s.agent_notif,
        "agent_tray" => &mut s.agent_tray,
        "notif_images" => &mut s.notif_images,
        "notif_cast" => &mut s.notif_cast,
        "notif_persist" => &mut s.notif_persist,
        "notif_badge" => &mut s.notif_badge,
        "media_art_net" => &mut s.media_art_net,
        "lyrics_net" => &mut s.lyrics_net,
        "bt_reconnect" => &mut s.bt_reconnect,
        "portal_files" => &mut s.portal_files,
        _ => return false,
    };
    *v = !*v;
    true
}

impl App {
    pub fn agents_cycle(&mut self, k: &str) -> bool {
        let s = &mut self.st.set;
        match k {
            "notif_max" => s.notif_max = step_in(&[1, 2, 3, 4, 5, 6], s.notif_max as i32) as u32,
            "notif_history" => s.notif_history = step_in(&[20, 50, 100, 200], s.notif_history as i32) as u32,
            "notif_override" => s.notif_override = if s.notif_override == "global" { "surface" } else { "global" }.into(),
            "notif_blur" => s.notif_blur = if s.notif_blur >= 1 { -1 } else { s.notif_blur + 1 },
            "restart_shell" => {
                self.save_now();
                self.restart = true;
                return true;
            }
            _ => return false,
        }
        self.settings_changed();
        true
    }
}

/// служба жива: её замок (flock в XDG_RUNTIME_DIR) держит процесс. Нет файла или замок свободен — службы нет
pub fn alive() -> bool {
    use std::os::fd::AsRawFd;
    let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") else { return true };
    let Ok(f) = std::fs::File::open(std::path::PathBuf::from(dir).join("neri-agents.lock")) else { return false };
    // замок общий и без ожидания: получили — значит, исключительного держателя нет; не получили — держит служба
    // SAFETY: flock on a file descriptor that `f` owns and keeps open for the call; it touches no memory.
    let got = unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_SH | libc::LOCK_NB) } == 0;
    !got
}

/// файл настроек neri-agents: шелл только правит его и просит службу перечитать
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct AgentsCfg {
    pub polkit: bool,
    pub screencast: bool,
    pub automount: bool,
    pub automount_open: bool,
}

impl Default for AgentsCfg {
    fn default() -> AgentsCfg {
        AgentsCfg { polkit: true, screencast: true, automount: true, automount_open: false }
    }
}

impl AgentsCfg {
    fn path() -> std::path::PathBuf {
        crate::config::config_dir().join("neri/agents.json")
    }

    pub fn load() -> AgentsCfg {
        std::fs::read_to_string(Self::path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    /// переключить часть; служба перечитает настройки, когда освободится
    pub fn flip(k: &str) {
        let mut c = AgentsCfg::load();
        match k {
            "agent_polkit" => c.polkit = !c.polkit,
            "agent_cast" => c.screencast = !c.screencast,
            "automount" => c.automount = !c.automount,
            "automount_open" => c.automount_open = !c.automount_open,
            _ => return,
        }
        let _ = crate::config::write_state(&Self::path(), &(serde_json::to_string_pretty(&c).unwrap_or_default() + "\n"), "the agents settings");
        App::spawn(&["neri-agents".to_string(), "--reload".to_string()]);
    }
}

pub fn tab(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let ag = AgentsCfg::load();
    let t = ui.t;
    let half = (b.w - 20) / 2;
    let x2 = b.x + half + 20;
    // части модулей (neri-agents, neri-files) — только если модуль стоит
    let here = st.mods_here;
    let mut y = title(ui, b.x, b.y, b.w, if here.agents { "трей и пароли" } else { "трей" });
    ui.toggle(R::new(b.x, y, half, 40), "трей", "значки программ в баре", s.agent_tray, Act::SBool("agent_tray"));
    if here.agents {
        ui.toggle(R::new(x2, y, half, 40), "окно пароля polkit", "выкл — другой агент", ag.polkit, Act::SBool("agent_polkit"));
    }
    y += 46;
    if here.agents {
        y = title(ui, b.x, y, b.w, "флешки и телефоны");
        ui.toggle(R::new(b.x, y, half, 40), "подключать сами", "флешки, телефоны, камеры", ag.automount, Act::SBool("automount"));
        ui.toggle(R::new(x2, y, half, 40), "сразу открывать в файлах", "иначе — карточка «открыть»", ag.automount_open, Act::SBool("automount_open"));
        y += 46;
    }
    if here.files || here.agents {
        y = title(ui, b.x, y, b.w, "порталы");
        let mut x = b.x;
        if here.files {
            ui.toggle(R::new(x, y, half, 40), "диалог файлов neri-files", "выкл — диалог GTK", s.portal_files, Act::SBool("portal_files"));
            x = x2;
        }
        if here.agents {
            ui.toggle(R::new(x, y, half, 40), "выбор экрана для трансляций", "выкл — окно GNOME", ag.screencast, Act::SBool("agent_cast"));
        }
        y += 46;
    }
    y = title(ui, b.x, y, b.w, "сеть");
    ui.toggle(R::new(b.x, y, half, 40), "обложки музыки из сети", "ссылки плеера; выкл — с диска", s.media_art_net, Act::SBool("media_art_net"));
    ui.toggle(R::new(x2, y, half, 40), "тексты песен из сети", "lrclib.net; выкл — плеер и .lrc", s.lyrics_net, Act::SBool("lyrics_net"));
    y += 46;
    // погода (#6): город или координаты для open-meteo.com, единицы
    let gf = st.field_focus == Some("weather_city");
    ui.field(R::new(b.x, y, half, 26), &st.weather_field, if s.weather_city.is_empty() { "погода: город, координаты, auto" } else { &s.weather_city }, gf, false, Act::SField("weather_city"));
    let units = if s.weather_units == "f" { "°F, mph" } else { "°C, км/ч" };
    crate::settings::opt_btn(ui, R::new(x2, y, half, 26), "погода", units, Act::SCycle("weather_units"));
    y += 44;
    ui.text_in(crate::font::PX, R::new(b.x, y, b.w, 20), "трей и пароли — после перезапуска; порталы — после входа", t.text_faint);
    y += 26;
    ui.button(R::new(b.x, y, 220, 28), "перезапустить шелл", "reboot", Tone::Plain, false, true, Act::SCycle("restart_shell"));
}

#[cfg(test)]
mod alive_tests {
    use std::os::fd::AsRawFd;

    #[test]
    fn a_held_lock_means_the_service_is_alive_and_a_free_one_means_it_is_gone() {
        let dir = neri_px::paths::private_tmp("agents-alive").unwrap();
        let old = std::env::var_os("XDG_RUNTIME_DIR");
        std::env::set_var("XDG_RUNTIME_DIR", &dir);
        assert!(!super::alive(), "no lock file: not running");
        let f = std::fs::File::create(dir.join("neri-agents.lock")).unwrap();
        assert!(!super::alive(), "a file nobody holds: not running (a crashed service leaves one behind)");
        assert_eq!(unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) }, 0);
        assert!(super::alive(), "held exclusively: running");
        drop(f);
        assert!(!super::alive(), "released when the process dies");
        match old {
            Some(v) => std::env::set_var("XDG_RUNTIME_DIR", v),
            None => std::env::remove_var("XDG_RUNTIME_DIR"),
        }
        crate::config::rm_dir(dir);
    }
}

#[cfg(test)]
mod portal_tests {
    use super::*;

    #[test]
    fn a_portal_file_of_any_of_our_names_is_taken_over_and_a_foreign_one_is_not() {
        assert!(is_ours(&portals_conf(&Settings::default())));
        assert!(is_ours("# nemo: written by nemo-shell (settings → services)\n[preferred]\n"));
        assert!(is_ours("# yami: written by yami-shell\n"));
        assert!(!is_ours("[preferred]\ndefault=gtk;\n"), "the person's own file has no mark");
        assert!(!is_ours("# my portals\n# neri: mentioned later\n"), "only the first line counts");
        assert!(!is_ours(""));
    }
}
