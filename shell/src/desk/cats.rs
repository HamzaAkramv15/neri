// Разделы списка «все программы» меню «пуск»: по Categories из .desktop программа попадает в один из знакомых разделов
// (Интернет, Офис, Медиа, Игры, Разработка, Система, Утилиты). Правило одно на всех: порядок разделов задаёт и порядок побед —
// игра, у которой есть ещё и «Network», остаётся игрой. Без Categories или с чужими — «Утилиты».
// i18n: названия разделов — русские ключи таблицы

/// раздел: id и название; порядок — порядок показа
pub const CATS: &[(&str, &str)] = &[("internet", "Интернет"), ("office", "Офис"), ("media", "Медиа"), ("games", "Игры"), ("dev", "Разработка"), ("system", "Система"), ("utils", "Утилиты")];

/// какие значения Categories относятся к разделу; проверяются сверху вниз, первое совпадение побеждает
const RULES: &[(&str, &[&str])] = &[
    ("games", &["Game"]),
    ("dev", &["Development", "IDE", "Debugger", "WebDevelopment"]),
    ("office", &["Office", "WordProcessor", "Spreadsheet", "Presentation", "Calendar", "ContactManagement", "Finance"]),
    ("internet", &["Network", "WebBrowser", "Email", "InstantMessaging", "Chat", "FileTransfer", "P2P", "Telephony"]),
    ("media", &["AudioVideo", "Audio", "Video", "Player", "Recorder", "Music", "Graphics", "Photography", "2DGraphics", "3DGraphics", "Viewer"]),
    ("system", &["System", "Settings", "PackageManager", "Monitor", "TerminalEmulator", "Security", "HardwareSettings"]),
];

/// id раздела программы по её Categories
pub fn of(categories: &[String]) -> &'static str {
    RULES.iter().find(|(_, keys)| categories.iter().any(|c| keys.contains(&c.as_str()))).map_or("utils", |r| r.0)
}

/// место раздела в порядке показа
pub fn rank(id: &str) -> usize {
    CATS.iter().position(|c| c.0 == id).unwrap_or(CATS.len())
}

pub fn name(id: &str) -> &'static str {
    CATS.iter().find(|c| c.0 == id).map_or("?", |c| c.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_program_lands_in_the_first_section_that_claims_it() {
        assert_eq!(of(&c(&["Network", "Game"])), "games", "a game that talks to the network is a game");
        assert_eq!(of(&c(&["Network", "WebBrowser"])), "internet");
        assert_eq!(of(&c(&["Qt", "Development", "IDE"])), "dev");
        assert_eq!(of(&c(&["AudioVideo", "Player"])), "media");
        assert_eq!(of(&c(&["Office", "Spreadsheet"])), "office");
        assert_eq!(of(&c(&["System", "TerminalEmulator"])), "system");
        assert_eq!(of(&c(&["Utility", "TextEditor"])), "utils");
        assert_eq!(of(&[]), "utils", "no categories: utilities");
        assert_eq!(of(&c(&["X-Unknown"])), "utils");
    }

    #[test]
    fn every_rule_names_a_known_section_and_every_section_has_a_rank() {
        for (id, _) in RULES {
            assert!(CATS.iter().any(|c| c.0 == *id), "{id}");
        }
        for (i, (id, _)) in CATS.iter().enumerate() {
            assert_eq!(rank(id), i);
        }
    }
}
