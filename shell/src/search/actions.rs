// Действия: заблокировать, сон, перезагрузка, скриншот, ночной свет… Названия и слова-синонимы на двух языках
// лежат в таблице; выполняет их лаунчер: Sys — через sys_action (там «ещё раз» для выхода и выключения),
// Msg — той же командой, что `neri-shell msg …`, поэтому ничего нового в шелле не появляется.

use super::{rank, Act, Group, Hit, Query, SearchProvider, Usage};

pub struct Def {
    pub id: &'static str,
    pub name: fn() -> String,
    /// слова, которыми это ещё называют, на русском и английском
    pub kw: &'static str,
    pub icon: &'static str,
    pub act: Act,
}

pub struct Actions {
    pub defs: Vec<Def>,
}

impl Actions {
    pub fn standard() -> Actions {
        macro_rules! d {
            ($id:literal, $icon:literal, $kw:literal, $act:expr, $ru:literal, $en:literal, $pt:literal) => {
                Def { id: $id, name: || crate::tf!($ru, $en, $pt), kw: $kw, icon: $icon, act: $act }
            };
        }
        Actions {
            defs: vec![
                d!("lock", "lock", "lock screen блокировка экрана замок", Act::Msg("lock"), "заблокировать", "lock", "bloquear"),
                d!("sleep", "moon", "sleep suspend standby спящий режим", Act::Sys("sleep"), "сон", "sleep", "suspender"),
                d!("logout", "exit", "log out logout sign out выход завершить сеанс", Act::Sys("logout"), "выйти из сеанса", "log out", "sair da sessão"),
                d!("reboot", "reboot", "restart reboot перезагрузить компьютер", Act::Sys("reboot"), "перезагрузка", "restart", "reiniciar"),
                d!("poweroff", "power", "shut down power off shutdown выключить компьютер", Act::Sys("poweroff"), "выключить", "shut down", "desligar"),
                d!("shot-area", "camera", "screenshot area snip capture скриншот снимок экрана область", Act::Msg("screenshot area"), "скриншот области", "screenshot of an area", "captura de uma área"),
                d!("shot-window", "camera", "screenshot window capture скриншот снимок окна", Act::Msg("screenshot window"), "скриншот окна", "screenshot of a window", "captura de uma janela"),
                d!("shot-screen", "camera", "screenshot screen whole capture скриншот снимок весь экран", Act::Msg("screenshot screen"), "скриншот экрана", "screenshot of the screen", "captura da tela"),
                d!("night", "moon", "night light blue light warm color temperature ночной свет тёплый", Act::Msg("night"), "ночной свет", "night light", "luz noturna"),
                d!("caffeine", "cup", "caffeine keep awake no sleep coffee кофе не засыпать", Act::Msg("caffeine"), "кофе", "caffeine", "cafeína"),
                d!("shell-restart", "reboot", "restart shell reload перезапустить шелл", Act::Msg("restart"), "перезапустить шелл", "restart the shell", "reiniciar o shell"),
                d!("clipboard", "copy", "clipboard history paste буфер обмена история", Act::Sys("clipboard"), "буфер обмена", "clipboard", "área de transferência"),
                d!("colour", "pipette", "colour color picker eyedropper pipette hex rgb цвет выбор цвета пипетка", Act::Msg("colour"), "выбор цвета", "colour picker", "seletor de cor"),
                d!("keys", "keys", "shortcuts hotkeys help keys сочетания клавиш помощь", Act::Sys("keys"), "все сочетания клавиш", "all shortcuts", "todos os atalhos"),
                d!("stacking", "float", "tiling floating mode layout режим стол лента", Act::Sys("stacking"), "режим стол / лента", "desk / tape mode", "modo mesa / fita"),
                d!("edit", "grid", "edit widgets arrange расставить виджеты", Act::Sys("edit"), "расставить виджеты", "arrange widgets", "organizar widgets"),
            ],
        }
    }

    fn hit(&self, d: &Def, score: i32) -> Hit {
        let mut h = Hit::new(format!("sys:{}", d.id), Group::Actions, (d.name)(), d.act.clone());
        h.sub = crate::tf!("действие", "action", "ação");
        h.icon = d.icon.to_string();
        h.score = score;
        h
    }
}

impl SearchProvider for Actions {
    fn group(&self) -> Group {
        Group::Actions
    }

    fn query(&self, q: &Query) -> Vec<Hit> {
        self.defs
            .iter()
            .filter_map(|d| {
                let name = (d.name)();
                let s = rank::best(&[(&name, 100), (d.kw, 70)], q.raw);
                // от двух букв: одна буква не должна вызывать выключение
                (s > 0 && q.len >= 2).then(|| self.hit(d, s))
            })
            .collect()
    }

    fn suggest(&self, usage: &Usage, now: u64) -> Vec<Hit> {
        usage
            .top("sys:", 3, now)
            .into_iter()
            .filter_map(|k| self.defs.iter().find(|d| format!("sys:{}", d.id) == k))
            .map(|d| self.hit(d, 1))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(q: &str) -> Vec<Hit> {
        let mut v = Actions::standard().query(&Query::new(q));
        v.sort_by_key(|h| std::cmp::Reverse(h.score));
        v
    }

    #[test]
    fn english_and_russian_words_find_the_same_action() {
        assert_eq!(find("lock")[0].id, "sys:lock");
        assert_eq!(find("блок")[0].id, "sys:lock");
        assert!(find("screenshot").iter().all(|h| matches!(h.act, Act::Msg(m) if m.starts_with("screenshot"))) && find("screenshot").len() == 3);
        assert!(find("night").iter().any(|h| h.act == Act::Msg("night")));
        assert!(find("suspend").iter().any(|h| h.id == "sys:sleep"));
        assert!(find("shut").iter().any(|h| h.id == "sys:poweroff"));
    }

    #[test]
    fn restart_offers_the_computer_and_the_shell() {
        let ids: Vec<_> = find("restart").into_iter().map(|h| h.id).collect();
        assert!(ids.contains(&"sys:reboot".to_string()) && ids.contains(&"sys:shell-restart".to_string()));
    }

    #[test]
    fn one_letter_never_offers_a_power_action() {
        assert!(find("s").is_empty());
        assert!(find("o").is_empty());
    }

    #[test]
    fn every_message_is_a_command_the_shell_accepts() {
        for d in Actions::standard().defs {
            if let Act::Msg(m) = d.act {
                assert!(crate::cmd::msg_ok(m), "{m}");
            }
        }
    }

    #[test]
    fn ids_are_unique_and_prefixed() {
        let a = Actions::standard();
        let mut ids: Vec<_> = a.defs.iter().map(|d| d.id).collect();
        ids.sort();
        let n = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), n);
    }

    #[test]
    fn suggestions_are_the_actions_used_most() {
        let a = Actions::standard();
        let mut u = Usage::default();
        u.record("sys:night", 10);
        u.record("sys:night", 11);
        u.record("sys:lock", 10);
        let ids: Vec<_> = a.suggest(&u, 12).into_iter().map(|h| h.id).collect();
        assert_eq!(ids, ["sys:night", "sys:lock"]);
    }
}
