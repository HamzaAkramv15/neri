// Модули бара в одной таблице: идентификатор, название в настройках, группа (между группами бар ставит разделитель). Её читают вкладка
// «бар» (названия, список «добавить»), нормализация раскладки (config.rs) и проверки; рисуют модули две функции в bar.rs (горизонтальный и
// боковой бар): тест ниже следит, чтобы у каждого модуля из таблицы было и то и другое, а таблица не разъезжалась с кодом.
// Новый модуль — строка здесь и ветка в обеих функциях bar.rs.

pub struct Module {
    pub id: &'static str,
    /// название — русская строка, переводится при показе
    pub name: &'static str,
    pub group: i32,
}

pub const MODULES: &[Module] = &[
    Module { id: "launcher", name: "меню программ", group: 0 },
    Module { id: "workspaces", name: "столы", group: 1 },
    Module { id: "mode", name: "стол / лента", group: 2 },
    Module { id: "tasks", name: "окна", group: 7 },
    Module { id: "media", name: "музыка", group: 5 },
    Module { id: "tray", name: "трей", group: 3 },
    Module { id: "net", name: "сеть", group: 4 },
    Module { id: "netspeed", name: "скорость сети", group: 4 },
    Module { id: "bt", name: "bluetooth", group: 4 },
    Module { id: "kb", name: "раскладка", group: 4 },
    Module { id: "cpu", name: "процессор", group: 4 },
    Module { id: "ram", name: "память", group: 4 },
    Module { id: "temp", name: "температура", group: 4 },
    Module { id: "gpu", name: "видеокарта", group: 7 },
    Module { id: "disk", name: "диск", group: 7 },
    Module { id: "weather", name: "погода", group: 7 },
    Module { id: "vol", name: "звук", group: 5 },
    Module { id: "bat", name: "батарея", group: 4 },
    Module { id: "profile", name: "профиль питания", group: 4 },
    Module { id: "night", name: "ночной свет", group: 4 },
    Module { id: "caffeine", name: "кофе", group: 4 },
    Module { id: "privacy", name: "приватность", group: 4 },
    Module { id: "health", name: "здоровье", group: 4 },
    Module { id: "clock", name: "часы", group: 6 },
    Module { id: "notif", name: "уведомления", group: 6 },
    Module { id: "control", name: "панель управления", group: 6 },
    Module { id: "settings", name: "настройки", group: 6 },
    Module { id: "power", name: "питание", group: 6 },
    Module { id: "notchdyn", name: "живая часть выемки", group: 6 },
    Module { id: "sep", name: "разделитель", group: 7 },
];

/// название модуля для настроек; неизвестный (скрипт «x:имя» и т. п.) — как есть
pub fn name(id: &str) -> &str {
    MODULES.iter().find(|m| m.id == id).map_or(id, |m| m.name)
}

/// группа модуля: соседние модули разных групп разделяет разделитель; скриптам и неизвестным — последняя
pub fn group(id: &str) -> i32 {
    MODULES.iter().find(|m| m.id == id).map_or(7, |m| m.group)
}

/// the name a person sees for a module in the current language. A script's module is its file name followed by "script": a script called
/// "clock" or "weather" is not mistaken for the built-in module of that name
pub fn shown(id: &str) -> String {
    match id.strip_prefix("x:") {
        Some(n) => format!("{n} · {}", crate::i18n::tr("скрипт")),
        None => crate::i18n::tr(name(id)).to_string(),
    }
}

/// a letter without its mark, in lower case: «Ç» and «c», «É» and «e», «ł» and «l», «ё» and «е» sort together, so the order of a list
/// follows how a person reads it, not the code points (Latin accents of the languages Neri has: pt, es, de, fr, pl; Cyrillic; Arabic as is)
fn fold_char(c: char) -> char {
    let c = c.to_lowercase().next().unwrap_or(c);
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ą' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ę' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ł' => 'l',
        'ñ' | 'ń' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => 'o',
        'ś' | 'š' | 'ß' => 's',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ý' | 'ÿ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        'ё' => 'е',
        'й' => 'и',
        'ґ' => 'г',
        // Arabic: the letter forms with hamza or a mark sort as the plain one; the tashkeel marks are dropped by the caller
        'أ' | 'إ' | 'آ' => 'ا',
        'ة' => 'ه',
        'ى' => 'ي',
        c => c,
    }
}

/// the key a list is sorted by: folded letters, without marks and spaces' weight (a space sorts before any letter)
pub fn sort_key(name: &str) -> String {
    name.chars().filter(|c| !('\u{064B}'..='\u{065F}').contains(c) && !('\u{0300}'..='\u{036F}').contains(c)).map(fold_char).collect()
}

/// module ids in the alphabetical order of their shown names (case-insensitive, accents ignored); the same name keeps the given order
pub fn sort_by_name<S: AsRef<str>>(ids: &mut [S]) {
    ids.sort_by_cached_key(|m| sort_key(&shown(m.as_ref())));
}

/// any list sorted by a name taken from each item, in the same order as the module lists
pub fn sort_by_name_with<T>(items: &mut [T], name: impl Fn(&T) -> String) {
    items.sort_by_cached_key(|i| sort_key(&name(i)));
}

/// a zone of the bar in alphabetical order: separators stay where they are and each run of modules between them is sorted, so the
/// groups a person made stay groups
pub fn sort_zone(list: &mut Vec<String>) {
    let mut out: Vec<String> = Vec::with_capacity(list.len());
    let mut run: Vec<String> = vec![];
    for m in list.drain(..) {
        if m == "sep" {
            sort_by_name(&mut run);
            out.append(&mut run);
            out.push(m);
        } else {
            run.push(m);
        }
    }
    sort_by_name(&mut run);
    out.append(&mut run);
    *list = out;
}

/// the three zones of the bar sorted (the setting `barSortAlpha`)
pub fn sort_bar(s: &mut crate::config::Settings) {
    sort_zone(&mut s.bar_left);
    sort_zone(&mut s.bar_center);
    sort_zone(&mut s.bar_right);
}

pub fn ids() -> impl Iterator<Item = &'static str> {
    MODULES.iter().map(|m| m.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// модуль рисуется веткой `"id" =>` в обеих функциях bar.rs (горизонтальной и боковой); разделитель — не модуль, а рамка между ними
    #[test]
    fn every_module_has_a_branch_in_both_bars() {
        let src = include_str!("bar.rs");
        // «tasks» растягивается на свободное место и рисуется отдельной ветвью (tasks_width), не обычным модулем
        for m in MODULES.iter().filter(|m| !matches!(m.id, "sep" | "tasks")) {
            let n = src.matches(&format!("\"{}\" =>", m.id)).count() + src.matches(&format!("\"{}\" |", m.id)).count();
            assert!(n >= 2, "module «{}» is drawn {} time(s) in bar.rs, the horizontal and the side bar both need it", m.id, n);
        }
    }

    /// the order follows how a person reads: case and accents do not matter, ё sorts with е, a separator keeps its place and splits runs
    #[test]
    fn zones_sort_by_the_shown_name() {
        assert_eq!(sort_key("Çay"), sort_key("cay"));
        assert!(sort_key("Écran") < sort_key("fenêtre"));
        assert!(sort_key("Łódź") < sort_key("mapa"));
        assert!(sort_key("ёлка") > sort_key("еж") && sort_key("ёлка") < sort_key("жук"), "e-diaeresis sorts with e"); // i18n-ok
        let mut z: Vec<String> = ["weather", "net", "sep", "vol", "clock", "bat"].iter().map(|s| s.to_string()).collect();
        sort_zone(&mut z);
        // the Russian names: погода < сеть, батарея < звук < часы
        assert_eq!(z, ["weather", "net", "sep", "bat", "vol", "clock"]);
        let mut again = z.clone();
        sort_zone(&mut again);
        assert_eq!(again, z, "sorting twice changes nothing");
    }

    #[test]
    fn ids_are_unique_and_names_filled() {
        let mut seen = std::collections::HashSet::new();
        for m in MODULES {
            assert!(seen.insert(m.id), "duplicate module id {}", m.id);
            assert!(!m.name.is_empty());
        }
    }

    #[test]
    fn the_defaults_only_name_known_modules() {
        let d = crate::config::Settings::default();
        for id in d.bar_left.iter().chain(&d.bar_center).chain(&d.bar_right) {
            assert!(MODULES.iter().any(|m| m.id == id) || id.starts_with("x:"), "default bar has unknown module {id}");
        }
    }
}
