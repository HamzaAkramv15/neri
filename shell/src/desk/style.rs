// Стили режима «стол» как ДАННЫЕ: набор значений существующих настроек (кнопки окна, высота заголовка, край и группировка панели
// задач), записанный в json под shell/data/desk-styles. Код не знает, чем «Windows» отличается от «macOS»: он читает файл, проверяет
// версию и записывает значения в настройки. Новый стиль — новый файл, а не новый код; неизвестные ключи пропускаются, недостающие
// берут значение по умолчанию, старые файлы продолжают читаться (правило версии).

use crate::config::Settings;
use serde::{Deserialize, Serialize};

/// версия формата: растёт, только когда ключ меняет смысл; новые ключи версию не поднимают
pub const VERSION: u32 = 1;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Chrome {
    pub buttons_left: bool,
    pub compact: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shelf {
    pub edge: String,
    pub grouping: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeskStyle {
    pub version: u32,
    pub id: String,
    pub name: String,
    pub chrome: Chrome,
    pub shelf: Shelf,
    /// где живёт каждый модуль (place::MODULES: модуль → значение); чего нет — не трогаем; неизвестное пропускается
    pub place: std::collections::BTreeMap<String, String>,
}

impl Default for Shelf {
    fn default() -> Self {
        Shelf { edge: "bottom".into(), grouping: "never".into() }
    }
}
impl Default for DeskStyle {
    fn default() -> Self {
        DeskStyle { version: VERSION, id: String::new(), name: String::new(), chrome: Chrome::default(), shelf: Shelf::default(), place: Default::default() }
    }
}

const FILES: &[&str] = &[include_str!("../../data/desk-styles/windows.json"), include_str!("../../data/desk-styles/macos.json"), include_str!("../../data/desk-styles/gnome.json"), include_str!("../../data/desk-styles/orbit.json")];

/// действия кнопок-наборов в настройках (по порядку файлов в FILES): `SCycle` держит `&'static str`, поэтому имена здесь
pub const ACTS: &[&str] = &["desk_preset:0", "desk_preset:1", "desk_preset:2", "desk_preset:3"];

/// стили в порядке показа; файл с чужой (новее известной) версией или с ошибкой пропускается, остальные работают
pub fn all() -> Vec<DeskStyle> {
    FILES.iter().filter_map(|t| parse(t)).collect()
}

pub fn parse(text: &str) -> Option<DeskStyle> {
    let s: DeskStyle = serde_json::from_str(text).ok()?;
    (s.version >= 1 && s.version <= VERSION && !s.id.is_empty()).then_some(s)
}

pub fn find(id: &str) -> Option<DeskStyle> {
    all().into_iter().find(|s| s.id == id)
}

/// список для кнопки выбора: (id, название)
pub fn names() -> Vec<(String, String)> {
    all().into_iter().map(|s| (s.id, s.name)).collect()
}

impl DeskStyle {
    /// стоят ли сейчас в настройках ровно значения этого стиля (кнопка набора светится, даже если его не выбирали, а так вышло)
    pub fn matches(&self, set: &Settings) -> bool {
        let mut b = set.clone();
        self.apply(&mut b);
        b.desk_style = set.desk_style.clone();
        [b.title_left == set.title_left, b.desk_title_compact == set.desk_title_compact, b.desk_taskbar_edge == set.desk_taskbar_edge, b.desk_group == set.desk_group, b.desk_taskbar == set.desk_taskbar, b.desk_start == set.desk_start, b.desk_tray == set.desk_tray, b.desk_icons == set.desk_icons, b.desk_place == set.desk_place].iter().all(|x| *x)
    }

    /// записать значения стиля в настройки; дальше каждое можно поменять отдельно (стиль в настройках — только «с какого начали»)
    pub fn apply(&self, set: &mut Settings) {
        set.title_left = self.chrome.buttons_left;
        set.desk_title_compact = self.chrome.compact;
        set.desk_taskbar_edge = self.shelf.edge.clone();
        set.desk_group = self.shelf.grouping.clone();
        for (module, value) in &self.place {
            super::place::put(set, module, value);
        }
        set.desk_style = self.id.clone();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_install_is_orbit_and_a_set_matches_only_itself() {
        let mut s = Settings::default();
        let hit: Vec<String> = all().into_iter().filter(|x| x.matches(&s)).map(|x| x.id).collect();
        assert_eq!(hit, ["orbit"]);
        find("macos").unwrap().apply(&mut s);
        let hit: Vec<String> = all().into_iter().filter(|x| x.matches(&s)).map(|x| x.id).collect();
        assert_eq!(hit, ["macos"]);
        crate::desk::place::put(&mut s, "bar", "hidden");
        assert!(all().into_iter().all(|x| !x.matches(&s)), "a changed module is nobody's set");
    }

    #[test]
    fn a_button_exists_for_every_shipped_style() {
        assert_eq!(ACTS.len(), FILES.len());
        for (i, a) in ACTS.iter().enumerate() {
            assert_eq!(*a, format!("desk_preset:{i}"));
        }
    }

    #[test]
    fn every_shipped_style_loads_and_has_known_values() {
        let v = all();
        assert_eq!(v.len(), FILES.len(), "no file is skipped");
        for s in &v {
            assert!(!s.name.is_empty(), "{}: a name", s.id);
            assert!(crate::desk::taskbar::EDGES.iter().any(|(k, _)| *k == s.shelf.edge), "{}: edge {}", s.id, s.shelf.edge);
            assert!(crate::desk::taskbar::GROUPS.iter().any(|(k, _)| *k == s.shelf.grouping), "{}: grouping {}", s.id, s.shelf.grouping);
        }
        let ids: Vec<&str> = v.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["windows", "macos", "gnome", "orbit"]);
        for s in &v {
            for (m, val) in &s.place {
                assert!(crate::desk::place::module(m).is_some_and(|x| x.2.iter().any(|y| y.0 == val)), "{}: {m}={val} is a real placement", s.id);
            }
        }
    }

    #[test]
    fn a_style_survives_a_round_trip_and_old_or_partial_files_still_load() {
        for s in all() {
            assert_eq!(parse(&serde_json::to_string(&s).unwrap()), Some(s));
        }
        // a file with only an id: every other key takes its default; an unknown key is skipped
        let p = parse(r#"{"version":1,"id":"mine","future_key":{"x":1}}"#).unwrap();
        assert_eq!(p.shelf, Shelf::default());
        // a newer format than we know is skipped, not half-read
        assert_eq!(parse(r#"{"version":99,"id":"later"}"#), None);
        assert_eq!(parse("not json"), None);
        assert_eq!(parse(r#"{"version":1}"#), None, "no id");
    }

    #[test]
    fn applying_a_style_sets_exactly_its_settings() {
        let mut s = Settings::default();
        let before = s.to_json();
        find("macos").unwrap().apply(&mut s);
        assert!(s.title_left && !s.desk_title_compact);
        assert_eq!(s.desk_group, "always");
        assert_eq!(s.desk_style, "macos");
        assert_eq!((s.desk_taskbar, s.desk_start, s.desk_tray), (false, false, false), "the Mac-like set has no taskbar");
        assert_eq!(s.desk_place.get("calendar").map(String::as_str), Some("bar"));
        find("gnome").unwrap().apply(&mut s);
        assert_eq!((s.desk_taskbar_edge.as_str(), s.desk_title_compact, s.title_left, s.desk_icons), ("left", true, false, false));
        // Orbit (current) is the factory desk: applying it to a changed desk brings every placement back
        find("orbit").unwrap().apply(&mut s);
        let mut fresh = Settings::default();
        fresh.desk_style = "orbit".into();
        assert_eq!(s.to_json(), fresh.to_json(), "Orbit (current) is what a fresh install has");
        // Classic: the Windows-like desk
        find("windows").unwrap().apply(&mut s);
        assert_eq!((s.desk_taskbar, s.desk_taskbar_edge.as_str(), s.desk_start, s.desk_tray), (true, "bottom", true, true));
        assert_eq!((s.desk_place.get("bar").map(String::as_str), s.desk_place.get("dock").map(String::as_str)), (Some("hidden"), Some("off")));
        // nothing outside the desk keys changed
        let after: serde_json::Value = serde_json::from_str(&s.to_json()).unwrap();
        let was: serde_json::Value = serde_json::from_str(&before).unwrap();
        for (k, v) in was.as_object().unwrap() {
            if !["titleLeft", "deskTitleCompact", "deskTaskbarEdge", "deskGroup", "deskStyle", "deskPlace", "deskTaskbar", "deskStart", "deskTray", "deskIcons"].contains(&k.as_str()) {
                assert_eq!(after.get(k), Some(v), "{k} changed");
            }
        }
    }
}
