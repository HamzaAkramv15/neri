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
}

impl Default for Shelf {
    fn default() -> Self {
        Shelf { edge: "bottom".into(), grouping: "never".into() }
    }
}
impl Default for DeskStyle {
    fn default() -> Self {
        DeskStyle { version: VERSION, id: String::new(), name: String::new(), chrome: Chrome::default(), shelf: Shelf::default() }
    }
}

const FILES: &[&str] = &[include_str!("../../data/desk-styles/windows.json"), include_str!("../../data/desk-styles/macos.json"), include_str!("../../data/desk-styles/gnome.json")];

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
    /// записать значения стиля в настройки; дальше каждое можно поменять отдельно (стиль в настройках — только «с какого начали»)
    pub fn apply(&self, set: &mut Settings) {
        set.title_left = self.chrome.buttons_left;
        set.desk_title_compact = self.chrome.compact;
        set.desk_taskbar_edge = self.shelf.edge.clone();
        set.desk_group = self.shelf.grouping.clone();
        set.desk_style = self.id.clone();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(ids, ["windows", "macos", "gnome"]);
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
        find("gnome").unwrap().apply(&mut s);
        assert_eq!((s.desk_taskbar_edge.as_str(), s.desk_title_compact, s.title_left), ("left", true, false));
        // nothing outside the desk keys changed
        let after: serde_json::Value = serde_json::from_str(&s.to_json()).unwrap();
        let was: serde_json::Value = serde_json::from_str(&before).unwrap();
        for (k, v) in was.as_object().unwrap() {
            if !["titleLeft", "deskTitleCompact", "deskTaskbarEdge", "deskGroup", "deskStyle"].contains(&k.as_str()) {
                assert_eq!(after.get(k), Some(v), "{k} changed");
            }
        }
    }
}
