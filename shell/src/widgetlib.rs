// Личная библиотека дизайнов виджетов (WE-T1/T2, specs/WIDGET-ECOSYSTEM.md). Встроенные дизайны (widgetkind::Kind::designs) только читаются; свои
// дизайны лежат отдельными файлами в ~/.config/neri/designs/*.json: «сохранить как новый» никогда не пишет в чужой файл и не заменяет существующий
// (имя файла и имя дизайна всегда новые), оригинал остаётся как был. Файл версионный (schema), помнит, от чего пошёл (parent) и хранит настройки
// виджета целиком — вид, дизайн, размер, цвет, подложку, переключатели; позиция и номер при добавлении на стол берутся новые.

use crate::config::Widget;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const SCHEMA: u32 = 1;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Design {
    pub schema: u32,
    pub id: String,
    pub name: String,
    /// от чего пошёл: «вид:дизайн» (например «clock:washi»); пусто — с нуля
    pub parent: String,
    /// откуда и под какой лицензией (у привезённых дизайнов; у своих пусто)
    pub author: String,
    pub licence: String,
    pub source: String,
    pub widget: Widget,
}

impl Default for Design {
    fn default() -> Self {
        Design { schema: SCHEMA, id: String::new(), name: String::new(), parent: String::new(), author: String::new(), licence: String::new(), source: String::new(), widget: Widget::default() }
    }
}

pub fn dir() -> PathBuf {
    neri_px::paths::config_dir().join("neri").join("designs")
}

/// короткое имя для файла: латиница, цифры и «-»; остальное — в «-»
fn slug(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_matches('-').to_string();
    if out.is_empty() { "design".into() } else { out.chars().take(40).collect() }
}

/// все свои дизайны по порядку имён файлов; битый файл или неизвестный вид пропускаются (и не удаляются)
pub fn all_in(dir: &Path) -> Vec<Design> {
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
    files.sort();
    files
        .into_iter()
        .filter_map(|p| {
            let text = std::fs::read_to_string(&p).ok()?;
            let mut d: Design = serde_json::from_str(&text).ok()?;
            crate::widgetkind::get(&d.widget.kind)?;
            if d.id.is_empty() {
                d.id = p.file_stem()?.to_string_lossy().into_owned();
            }
            if d.name.is_empty() {
                d.name = d.id.clone();
            }
            Some(d)
        })
        .collect()
}

/// образец для картинок (`shot`): библиотека не читается с диска, чтобы эталон не зависел от того, чьи файлы лежат в папке
static MOCK: std::sync::Mutex<Option<Vec<Design>>> = std::sync::Mutex::new(None);

pub fn set_mock(v: Option<Vec<Design>>) {
    if let Ok(mut m) = MOCK.lock() {
        *m = v;
    }
}

pub fn all() -> Vec<Design> {
    if let Some(v) = MOCK.lock().ok().and_then(|m| m.clone()) {
        return v;
    }
    all_in(&dir())
}

/// записать дизайн НОВЫМ файлом: имя файла и имя свободны (при совпадении — «2», «3»…), существующее не трогается
fn store_in(dir: &Path, mut d: Design) -> Result<Design, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let existing = all_in(dir);
    let name = d.name.clone();
    let mut n = 1;
    let (id, shown) = loop {
        let suffix = if n == 1 { String::new() } else { format!(" {n}") };
        let shown = format!("{name}{suffix}");
        let id = format!("{}{}", slug(&name), if n == 1 { String::new() } else { format!("-{n}") });
        if !dir.join(format!("{id}.json")).exists() && !existing.iter().any(|x| x.name == shown) {
            break (id, shown);
        }
        n += 1;
        if n > 999 {
            return Err("too many designs with this name".into());
        }
    };
    d.id = id.clone();
    d.name = shown;
    d.schema = SCHEMA;
    // это образец, а не экземпляр: ни места, ни номера, ни раскладки
    let w = &mut d.widget;
    (w.id, w.x, w.y, w.fx, w.fy, w.on, w.layout) = (0, -1, -1, -1.0, -1.0, true, String::new());
    let text = serde_json::to_string_pretty(&d).map_err(|e| e.to_string())? + "\n";
    // create_new: ни при каких условиях не заменяет файл, который появился между проверкой и записью
    use std::io::Write;
    let path = dir.join(format!("{id}.json"));
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(|e| e.to_string())?;
    f.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    Ok(d)
}

/// сохранить настройки виджета как НОВЫЙ дизайн
pub fn save_new_in(dir: &Path, w: &Widget, name: &str) -> Result<Design, String> {
    let parent = format!("{}:{}", w.kind, w.design);
    store_in(dir, Design { name: name.to_string(), parent, widget: w.clone(), ..Default::default() })
}

/// привезти дизайн из текста файла (чужой пакет): только данные, никакого кода. Проверяется схема, вид, дизайн вида, подложка, размеры; скрипты
/// не принимаются вовсе. Автор, лицензия и источник остаются в файле; без лицензии дизайн всё равно ставится, но помечается «unspecified»
pub fn import_in(dir: &Path, text: &str, source: &str) -> Result<Design, String> {
    if text.len() > 65_536 {
        return Err("the file is too big for a design (64 KB)".into());
    }
    let mut d: Design = serde_json::from_str(text).map_err(|e| format!("not a design file: {e}"))?;
    if d.schema == 0 || d.schema > SCHEMA {
        return Err(format!("a design of schema {} (this neri reads up to {SCHEMA})", d.schema));
    }
    let Some(k) = crate::widgetkind::get(&d.widget.kind) else { return Err(format!("unknown widget kind «{}»", d.widget.kind)) };
    if d.widget.kind == "script" {
        return Err("designs of script widgets are not imported: a script is code".into());
    }
    if !d.widget.design.is_empty() && !crate::widgetchrome::designs_of(k).iter().any(|x| x.0 == d.widget.design) {
        return Err(format!("the widget kind «{}» has no design «{}» in this neri", k.id, d.widget.design));
    }
    if !d.widget.panel.is_empty() && !crate::widgetpanel::valid_style(&d.widget.panel) {
        return Err(format!("unknown background style «{}»", d.widget.panel));
    }
    if !(0..=4000).contains(&d.widget.cw) || !(0..=4000).contains(&d.widget.ch) {
        return Err("an impossible size".into());
    }
    if d.name.trim().is_empty() {
        d.name = format!("{} · imported", k.id);
    }
    if d.licence.trim().is_empty() {
        d.licence = "unspecified".into();
    }
    if d.source.trim().is_empty() {
        d.source = source.to_string();
    }
    d.widget.text.clear();
    store_in(dir, d)
}

pub fn import(text: &str, source: &str) -> Result<Design, String> {
    import_in(&dir(), text, source)
}

pub fn save_new(w: &Widget, name: &str) -> Result<Design, String> {
    save_new_in(&dir(), w, name)
}

/// убрать свой дизайн (только файл с этим id в папке дизайнов; встроенные удалять нечем)
pub fn delete_in(dir: &Path, id: &str) -> bool {
    if id.is_empty() || id.contains(['/', '\\']) || id.starts_with('.') {
        return false;
    }
    std::fs::remove_file(dir.join(format!("{id}.json"))).is_ok()
}

pub fn delete(id: &str) -> bool {
    delete_in(&dir(), id)
}

/// переименовать свой дизайн: меняется только имя внутри файла (id и файл те же). Окно переименования придёт со Студией (WE-T2); пока работает и
/// проверяется тестом
#[cfg_attr(not(test), allow(dead_code))]
pub fn rename_in(dir: &Path, id: &str, name: &str) -> bool {
    let all = all_in(dir);
    let Some(mut d) = all.into_iter().find(|d| d.id == id) else { return false };
    d.name = name.to_string();
    let Ok(text) = serde_json::to_string_pretty(&d) else { return false };
    std::fs::write(dir.join(format!("{id}.json")), text + "\n").is_ok()
}

/// виджет для стола из дизайна: те же настройки, новое место и номер
pub fn instance(d: &Design, id: u32) -> Widget {
    let mut w = d.widget.clone();
    (w.id, w.x, w.y, w.fx, w.fy, w.on, w.layout) = (id, -1, -1, -1.0, -1.0, true, String::new());
    w
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("neri-widgetlib-{tag}-{}", std::process::id()));
        crate::config::rm_dir(&d);
        d
    }

    #[test]
    fn saving_makes_a_new_file_each_time_and_never_replaces() {
        let d = tmp("new");
        let mut w = Widget::new(5, "clock");
        w.design = "washi".into();
        let a = save_new_in(&d, &w, "Japanese clock").unwrap();
        let before = std::fs::read_to_string(d.join(format!("{}.json", a.id))).unwrap();
        w.size = "l".into();
        let b = save_new_in(&d, &w, "Japanese clock").unwrap();
        assert_ne!(a.id, b.id);
        assert_ne!(a.name, b.name);
        // первый файл не изменился ни на байт
        assert_eq!(std::fs::read_to_string(d.join(format!("{}.json", a.id))).unwrap(), before);
        assert_eq!(all_in(&d).len(), 2);
        crate::config::rm_dir(&d);
    }

    #[test]
    fn a_saved_design_keeps_the_choices_and_drops_the_place() {
        let d = tmp("keep");
        let mut w = Widget::new(9, "cal");
        (w.design, w.size, w.x, w.y, w.layout) = ("washi".into(), "l".into(), 300, 200, "aurora".into());
        let s = save_new_in(&d, &w, "Mine").unwrap();
        assert_eq!(s.parent, "cal:washi");
        let back = &all_in(&d)[0];
        assert_eq!((back.widget.design.as_str(), back.widget.size.as_str()), ("washi", "l"));
        let inst = instance(back, 42);
        assert_eq!((inst.id, inst.x, inst.y, inst.layout.as_str(), inst.on), (42, -1, -1, "", true));
        assert_eq!(inst.design, "washi");
        crate::config::rm_dir(&d);
    }

    #[test]
    fn delete_and_rename_touch_only_the_named_design() {
        let d = tmp("ops");
        let w = Widget::new(1, "clock");
        let a = save_new_in(&d, &w, "One").unwrap();
        let b = save_new_in(&d, &w, "Two").unwrap();
        assert!(rename_in(&d, &a.id, "Uno"));
        let names: Vec<String> = all_in(&d).into_iter().map(|x| x.name).collect();
        assert!(names.contains(&"Uno".to_string()) && names.contains(&"Two".to_string()));
        assert!(!delete_in(&d, "../x") && !delete_in(&d, ""));
        assert!(delete_in(&d, &b.id));
        assert_eq!(all_in(&d).len(), 1);
        crate::config::rm_dir(&d);
    }

    #[test]
    fn broken_files_and_unknown_kinds_are_skipped_not_deleted() {
        let d = tmp("bad");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("junk.json"), "not json").unwrap();
        std::fs::write(d.join("alien.json"), r#"{"name":"x","widget":{"kind":"nope"}}"#).unwrap();
        assert!(all_in(&d).is_empty());
        assert!(d.join("junk.json").exists() && d.join("alien.json").exists());
        crate::config::rm_dir(&d);
    }

    #[test]
    fn importing_a_design_checks_it_and_keeps_its_credits() {
        let d = tmp("import");
        let ok = r#"{"schema":1,"name":"Moon dark","author":"A. Person","licence":"MIT","widget":{"kind":"moon","design":"washi","size":"l"}}"#;
        let a = import_in(&d, ok, "https://example.org/moon.json").unwrap();
        assert_eq!((a.author.as_str(), a.licence.as_str(), a.source.as_str()), ("A. Person", "MIT", "https://example.org/moon.json"));
        // второй раз — второй файл, а не замена
        let b = import_in(&d, ok, "x").unwrap();
        assert_ne!(a.id, b.id);
        assert_eq!(all_in(&d).len(), 2);
        // без лицензии — «unspecified»
        let c = import_in(&d, r#"{"schema":1,"name":"x","widget":{"kind":"quote"}}"#, "f").unwrap();
        assert_eq!(c.licence, "unspecified");
        crate::config::rm_dir(&d);
    }

    #[test]
    fn importing_refuses_code_unknown_things_and_oversize() {
        let d = tmp("refuse");
        for bad in [
            r#"{"schema":1,"name":"s","widget":{"kind":"script","source":"evil"}}"#,
            r#"{"schema":1,"widget":{"kind":"nope"}}"#,
            r#"{"schema":1,"widget":{"kind":"clock","design":"missing"}}"#,
            r#"{"schema":1,"widget":{"kind":"clock","panel":"???"}}"#,
            r#"{"schema":1,"widget":{"kind":"clock","cw":99999,"ch":10}}"#,
            r#"{"schema":9,"widget":{"kind":"clock"}}"#,
            "not json",
        ] {
            assert!(import_in(&d, bad, "t").is_err(), "{bad}");
        }
        assert!(import_in(&d, &" ".repeat(70_000), "t").is_err());
        assert!(all_in(&d).is_empty());
        crate::config::rm_dir(&d);
    }

    #[test]
    fn the_library_lives_in_the_neri_config_folder() {
        assert!(dir().ends_with("neri/designs"), "{}", dir().display());
    }
}

/// `neri design list | import FILE|https://… | export ID`
pub fn cli(args: &[&str]) -> i32 {
    match args.first().copied() {
        Some("list") | None => {
            for d in all() {
                let from = if d.author.is_empty() && d.source.is_empty() { String::new() } else { format!("  ({} · {} · {})", d.author, d.licence, d.source) };
                println!("{}  {}{from}", d.id, d.name);
            }
            0
        }
        Some("import") => {
            let Some(src) = args.get(1) else {
                eprintln!("design import: a file or an https:// address");
                return 2;
            };
            let text = if src.starts_with("https://") {
                // только https, до 64 КБ, без перенаправлений на другие схемы; это данные, а не код
                let out = std::process::Command::new("curl").args(["-fsSL", "--proto", "=https", "--proto-redir", "=https", "--max-filesize", "65536", "--max-time", "20", src]).output();
                match out {
                    Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
                    _ => {
                        eprintln!("design import: could not fetch {src}");
                        return 1;
                    }
                }
            } else {
                match std::fs::read_to_string(src) {
                    Ok(t) => t,
                    Err(e) => {
                        eprintln!("design import: {src}: {e}");
                        return 1;
                    }
                }
            };
            match import(&text, src) {
                Ok(d) => {
                    println!("installed «{}» ({}) — author: {}, licence: {}, from {}", d.name, d.id, if d.author.is_empty() { "—" } else { &d.author }, d.licence, d.source);
                    0
                }
                Err(e) => {
                    eprintln!("design import: {e}");
                    1
                }
            }
        }
        Some("export") => {
            let Some(id) = args.get(1) else {
                eprintln!("design export: the id from `neri design list`");
                return 2;
            };
            match all().into_iter().find(|d| d.id == *id) {
                Some(d) => {
                    println!("{}", serde_json::to_string_pretty(&d).unwrap_or_default());
                    0
                }
                None => {
                    eprintln!("design export: no design «{id}»");
                    1
                }
            }
        }
        _ => {
            eprintln!("neri design list | import FILE|https://… | export ID");
            2
        }
    }
}
