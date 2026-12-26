// Где что живёт в режиме «стол»: у каждого модуля (бар, док, панель задач, «пуск», трей, значки, виджеты, календарь, панель управления)
// своё место или выключатель. Все решения проходят здесь: потребители спрашивают `bar_hidden`, `dock_off`, `widgets_hidden`,
// `cal_in_tray`, `control_in_tray`, и только про монитор, где сейчас «стол» (вне «стола» бар, док и виджеты как были — ни пикселя иначе).
// Панель задач, «пуск», трей и значки хранят свои прежние настройки (deskTaskbar, deskTaskbarEdge, deskStart, deskTray, deskIcons);
// остальное — в `deskPlace` (модуль → значение). Набор значений для кнопки «стиль» — готовые наборы (desk/style.rs, раздел `place`).
// i18n: подписи — русские ключи таблицы

use crate::app::State;
use crate::config::Settings;

/// модуль, его подпись и значения (значение, подпись): первое значение — то, что без записи
pub type Module = (&'static str, &'static str, &'static [(&'static str, &'static str)]);

const ON_OFF: &[(&str, &str)] = &[("on", "включён"), ("off", "выключен")];

pub const MODULES: &[Module] = &[
    ("taskbar", "панель задач", &[("bottom", "снизу"), ("top", "сверху"), ("left", "слева"), ("right", "справа"), ("off", "выключена")]),
    ("start", "меню «пуск»", ON_OFF),
    ("tray", "трей и часы", ON_OFF),
    ("icons", "значки на столе", ON_OFF),
    ("bar", "бар", &[("shown", "виден"), ("hidden", "скрыт")]),
    ("dock", "док", &[("float", "плавает у края"), ("taskbar", "закреплённые — на панели задач"), ("off", "выключен")]),
    ("widgets", "виджеты", &[("shown", "видны"), ("hidden", "скрыты")]),
    ("clipboard", "буфер обмена", &[("window", "окно у курсора"), ("tray", "кнопка на панели задач")]),
    ("notifications", "уведомления", &[("bar", "на баре"), ("tray", "колокольчик на панели задач")]),
    ("calendar", "календарь", &[("tray", "часы на панели задач"), ("bar", "часы на баре")]),
    ("control", "панель управления", &[("tray", "значки на панели задач"), ("bar", "значки на баре")]),
];

/// действия кнопок настроек по порядку MODULES (`SCycle` держит `&'static str`)
pub const ACTS: &[&str] = &["desk_pl:taskbar", "desk_pl:start", "desk_pl:tray", "desk_pl:icons", "desk_pl:bar", "desk_pl:dock", "desk_pl:widgets", "desk_pl:clipboard", "desk_pl:notifications", "desk_pl:calendar", "desk_pl:control"];

/// модули, чьё значение лежит в `deskPlace` (остальные — в своих прежних настройках)
fn stored(id: &str) -> bool {
    !matches!(id, "taskbar" | "start" | "tray" | "icons")
}

pub fn module(id: &str) -> Option<&'static Module> {
    MODULES.iter().find(|m| m.0 == id)
}

/// годится ли запись для `deskPlace` (санитайзер выбрасывает остальные)
pub fn valid(id: &str, v: &str) -> bool {
    stored(id) && module(id).is_some_and(|m| m.2.iter().any(|x| x.0 == v))
}

/// текущее значение модуля
pub fn get(s: &Settings, id: &str) -> String {
    match id {
        "taskbar" if !s.desk_taskbar => "off".into(),
        "taskbar" => s.desk_taskbar_edge.clone(),
        "start" => on_off(s.desk_start),
        "tray" => on_off(s.desk_tray),
        "icons" => on_off(s.desk_icons),
        _ => s.desk_place.get(id).cloned().or_else(|| module(id).map(|m| m.2[0].0.to_string())).unwrap_or_default(),
    }
}

fn on_off(b: bool) -> String {
    if b { "on" } else { "off" }.into()
}

/// задать значение; false — такого модуля или значения нет
pub fn put(s: &mut Settings, id: &str, v: &str) -> bool {
    let Some(m) = module(id) else { return false };
    if !m.2.iter().any(|x| x.0 == v) {
        return false;
    }
    match id {
        "taskbar" => {
            s.desk_taskbar = v != "off";
            if v != "off" {
                s.desk_taskbar_edge = v.into();
            }
        }
        "start" => s.desk_start = v == "on",
        "tray" => s.desk_tray = v == "on",
        "icons" => s.desk_icons = v == "on",
        _ => {
            // значение по умолчанию записью не храним: «нет записи» и «как по умолчанию» — одно и то же
            if m.2[0].0 == v {
                s.desk_place.remove(id);
            } else {
                s.desk_place.insert(id.into(), v.into());
            }
        }
    }
    true
}

/// следующее значение по кругу (для кнопки в настройках)
pub fn next(s: &Settings, id: &str) -> Option<&'static str> {
    let m = module(id)?;
    let cur = get(s, id);
    let i = m.2.iter().position(|x| x.0 == cur).unwrap_or(0);
    Some(m.2[(i + 1) % m.2.len()].0)
}

/// подпись значения
pub fn label(id: &str, v: &str) -> &'static str {
    module(id).and_then(|m| m.2.iter().find(|x| x.0 == v)).map_or("?", |x| x.1)
}

/// на мониторе `out` сейчас рабочий стол в режиме «стол»
pub fn out_desk(st: &State, out: &str) -> bool {
    st.niri.active_ws(out).is_some_and(|w| st.niri.desk_on_ws(Some(w.id)))
}

/// бар на этом мониторе скрыт «столом»
pub fn bar_hidden(st: &State, out: &str) -> bool {
    get(&st.set, "bar") == "hidden" && out_desk(st, out)
}

/// док (он один, на мониторе в фокусе) выключен «столом»
pub fn dock_off(st: &State, out: &str) -> bool {
    let v = get(&st.set, "dock");
    (v == "off" || (v == "taskbar" && pins_in_taskbar(&st.set))) && out_desk(st, out)
}

/// закреплённые программы дока стоят на панели задач (значок запуска и значок открытой программы в одном): нужна сама панель
pub fn pins_in_taskbar(set: &Settings) -> bool {
    get(set, "dock") == "taskbar" && set.desk_taskbar && set.dock
}

/// виджеты (на мониторе в фокусе) скрыты «столом»
pub fn widgets_hidden(st: &State, out: &str) -> bool {
    get(&st.set, "widgets") == "hidden" && out_desk(st, out)
}

/// часы с календарём стоят на панели задач (иначе их место — бар); без панели задач и трея их там нет в любом случае
pub fn cal_in_tray(set: &Settings) -> bool {
    get(set, "calendar") == "tray"
}

/// колокольчик уведомлений на панели задач (иначе центр уведомлений — на баре, как был)
pub fn notif_in_tray(set: &Settings) -> bool {
    get(set, "notifications") == "tray"
}

/// кнопка буфера обмена на панели задач: окно встаёт у панели
pub fn clip_in_tray(set: &Settings) -> bool {
    get(set, "clipboard") == "tray"
}

/// значки сети, звука и батареи на панели задач (иначе — на баре)
pub fn control_in_tray(set: &Settings) -> bool {
    get(set, "control") == "tray"
}

impl crate::app::App {
    /// бар, док и виджеты по настройкам «стола»: что-то из них на мониторе появилось или ушло (смена стола, режима, набора) — досинхронизировать.
    /// Зовётся из sync_titles на каждое событие niri; ничего не делает, пока картина не изменилась
    pub fn sync_desk_places(&mut self) {
        let key: String = self.output_names().iter().map(|o| format!("{o}:{}{}{};", bar_hidden(&self.st, o) as u8, dock_off(&self.st, o) as u8, widgets_hidden(&self.st, o) as u8)).collect();
        if key == self.desk_places_seen {
            return;
        }
        self.desk_places_seen = key;
        self.sync_bar_outputs();
        self.sync_widgets();
        self.sync_dock();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_module_round_trips_through_its_settings_and_the_default_is_the_first_value() {
        for (id, _, vals) in MODULES {
            for (v, _) in vals.iter() {
                let mut s = Settings::default();
                assert!(put(&mut s, id, v), "{id}={v}");
                assert_eq!(get(&s, id), *v, "{id}={v} reads back");
            }
            assert!(!put(&mut Settings::default(), id, "nonsense"), "{id}: an unknown value is refused");
        }
        assert!(!put(&mut Settings::default(), "nonsense", "on"));
    }

    #[test]
    fn the_defaults_change_nothing_outside_the_desk_and_a_stored_default_is_not_kept() {
        let mut s = Settings::default();
        assert_eq!((get(&s, "taskbar").as_str(), get(&s, "start").as_str(), get(&s, "bar").as_str(), get(&s, "dock").as_str()), ("bottom", "on", "shown", "float"));
        assert!(s.desk_place.is_empty());
        put(&mut s, "bar", "hidden");
        assert_eq!(s.desk_place.get("bar").map(String::as_str), Some("hidden"));
        put(&mut s, "bar", "shown");
        assert!(s.desk_place.is_empty(), "back to the default: no entry");
        // the taskbar edge survives switching the taskbar off and on
        put(&mut s, "taskbar", "left");
        put(&mut s, "taskbar", "off");
        assert!(!s.desk_taskbar);
        assert_eq!(next(&s, "taskbar"), Some("bottom"), "off is followed by the first value");
        assert_eq!(s.desk_taskbar_edge, "left");
    }

    #[test]
    fn every_module_has_a_settings_action_of_its_own_name() {
        assert_eq!(ACTS.len(), MODULES.len());
        for (a, m) in ACTS.iter().zip(MODULES) {
            assert_eq!(*a, format!("desk_pl:{}", m.0));
        }
    }

    #[test]
    fn the_sanitiser_drops_what_it_does_not_know() {
        let mut s = Settings::default();
        s.desk_place.insert("bar".into(), "hidden".into());
        s.desk_place.insert("bar2".into(), "hidden".into());
        s.desk_place.insert("dock".into(), "sideways".into());
        s.desk_place.insert("taskbar".into(), "left".into());
        s.sanitize();
        assert_eq!(s.desk_place.len(), 1, "{:?}", s.desk_place);
        assert!(s.desk_place.contains_key("bar"));
    }

    #[test]
    fn the_cycle_visits_every_value_once() {
        for (id, _, vals) in MODULES {
            let mut s = Settings::default();
            let mut seen = vec![get(&s, id)];
            for _ in 0..vals.len() {
                let n = next(&s, id).unwrap();
                put(&mut s, id, n);
                seen.push(get(&s, id));
            }
            assert_eq!(seen.first(), seen.last(), "{id}: a full turn is back at the start");
            seen.pop();
            seen.sort();
            seen.dedup();
            assert_eq!(seen.len(), vals.len(), "{id}: every value once");
        }
    }
}
