// Режим «стол» по рабочим столам: таблица «имя стола → стол или лента». Ключ — имя стола niri: номера и id меняются при каждом
// запуске и с динамическими столами, имя — нет. Безымянный стол следует общему режиму (настройка «окна плавают, как в DE»); когда
// режим столу задают, шелл сперва даёт ему имя. Чистая логика без niri, чтобы её можно было проверить.

use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Scroll,
    Desk,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Modes {
    by_name: BTreeMap<String, Mode>,
}

impl Modes {
    /// файл таблицы: {"имя": "desk" | "scroll"}; всё непонятное молча пропускается
    pub fn parse(text: &str) -> Self {
        let mut m = Modes::default();
        if let Some(o) = serde_json::from_str::<serde_json::Value>(text).ok().and_then(|v| v.as_object().cloned()) {
            for (k, v) in o {
                match v.as_str() {
                    Some("desk") if !k.is_empty() => m.by_name.insert(k, Mode::Desk),
                    Some("scroll") if !k.is_empty() => m.by_name.insert(k, Mode::Scroll),
                    _ => None,
                };
            }
        }
        m
    }

    pub fn to_json(&self) -> String {
        let o: serde_json::Map<String, serde_json::Value> = self.by_name.iter().map(|(k, m)| (k.clone(), (if *m == Mode::Desk { "desk" } else { "scroll" }).into())).collect();
        serde_json::Value::Object(o).to_string()
    }

    pub fn load() -> Self {
        std::fs::read_to_string(path()).map(|t| Self::parse(&t)).unwrap_or_default()
    }

    pub fn save(&self) {
        let _ = crate::config::write_state(&path(), &self.to_json(), "the desk-mode table");
    }

    pub fn get(&self, name: &str) -> Option<Mode> {
        self.by_name.get(name).copied()
    }

    /// записать режим стола; None — вернуть его к общему
    pub fn set(&mut self, name: &str, m: Option<Mode>) {
        match m {
            Some(m) => self.by_name.insert(name.to_string(), m),
            None => self.by_name.remove(name),
        };
    }

    pub fn any_desk(&self) -> bool {
        self.by_name.values().any(|m| *m == Mode::Desk)
    }

    /// стол переименовали: запись переезжает за ним
    pub fn rename(&mut self, from: &str, to: &str) {
        if let Some(m) = self.by_name.remove(from) {
            self.by_name.insert(to.to_string(), m);
        }
    }

    /// режим с учётом общего: что делает стол с таким именем (None — безымянный)
    pub fn effective(&self, name: Option<&str>, global_desk: bool) -> Mode {
        match name.and_then(|n| self.get(n)) {
            Some(m) => m,
            None if global_desk => Mode::Desk,
            None => Mode::Scroll,
        }
    }

    /// следующее имя для стола, которому задают режим: «Стол 1», «Стол 2»… первое свободное
    pub fn fresh_name(taken: &[&str]) -> String {
        (1..).map(|i| format!("Desk {i}")).find(|n| !taken.contains(&n.as_str())).unwrap_or_default()
    }
}

fn path() -> std::path::PathBuf {
    crate::config::state_dir().join("desk-modes.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_named_workspace_overrides_the_global_mode_and_an_unnamed_one_follows_it() {
        let mut m = Modes::default();
        assert_eq!(m.effective(Some("web"), false), Mode::Scroll);
        assert_eq!(m.effective(None, true), Mode::Desk);
        m.set("web", Some(Mode::Desk));
        assert_eq!(m.effective(Some("web"), false), Mode::Desk);
        m.set("code", Some(Mode::Scroll));
        assert_eq!(m.effective(Some("code"), true), Mode::Scroll);
        assert_eq!(m.effective(None, true), Mode::Desk, "unnamed follows the global mode");
        m.set("web", None);
        assert_eq!(m.effective(Some("web"), false), Mode::Scroll, "cleared goes back to the global mode");
    }

    #[test]
    fn rename_keeps_the_mode_and_survives_a_round_trip() {
        let mut m = Modes::default();
        m.set("a", Some(Mode::Desk));
        m.set("b", Some(Mode::Scroll));
        m.rename("a", "z");
        m.rename("missing", "q");
        assert_eq!(m.get("z"), Some(Mode::Desk));
        assert_eq!(m.get("a"), None);
        assert!(m.any_desk());
        assert_eq!(Modes::parse(&m.to_json()), m);
    }

    #[test]
    fn garbage_in_the_file_is_skipped() {
        let m = Modes::parse(r#"{"ok":"desk","bad":3,"":"desk","x":"weird"}"#);
        assert_eq!(m.get("ok"), Some(Mode::Desk));
        assert_eq!(m.get("bad"), None);
        assert_eq!(m.get("x"), None);
        assert_eq!(Modes::parse("not json"), Modes::default());
    }

    #[test]
    fn a_fresh_name_is_the_first_free_one() {
        assert_eq!(Modes::fresh_name(&[]), "Desk 1");
        assert_eq!(Modes::fresh_name(&["Desk 1", "Desk 3"]), "Desk 2");
    }
}

impl crate::app::App {
    /// стол в фокусе: «стол» ↔ «лента» (запись по имени стола; безымянному даём имя)
    pub fn desk_mode_toggle(&mut self) {
        let n = &self.st.niri;
        let ws = n.focused_win().and_then(|w| w.ws).or_else(|| n.ws.iter().find(|w| w.focused).map(|w| w.id)).or_else(|| n.active_ws(&n.focused_output()).map(|w| w.id));
        let Some(ws) = ws else { return };
        let to = if self.st.niri.desk_on_ws(Some(ws)) { Mode::Scroll } else { Mode::Desk };
        self.st.niri.set_ws_mode(ws, Some(to));
        crate::keys::write(&self.st.set);
        self.sync_titles();
        self.dirty_all();
    }
}
