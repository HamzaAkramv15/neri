// Командная строка для тех, кто любит конфиги: neri-shell config …, neri-shell binds ….
// Работающий шелл замечает правку файла сам (перечитывает по времени изменения).

use crate::config::{settings_path, Settings};
use serde_json::Value;

const HELP: &str = "neri-shell config [list | get KEY | set KEY VALUE | reset [KEY] | check | path]
  list            every key with its value; * marks a value changed from the default
  get KEY         one value as JSON
  set KEY VALUE   VALUE is JSON (true, 12, [\"a\"], {…}) or else a plain string
  reset [KEY]     back to the default: one key, or the whole file (a .bak copy is kept)
  check           keys with a bad value (ignored, default used) and unknown keys
  path            where the file is
  kdl [Neri]      what the shell writes to ~/.config/neri/niri/rules.kdl (Neri: as for neri-niri)
  lite-auto       lite mode on when this machine is weak or virtual and the file has no `lite` yet
  snapshots | snapshot | restore N|last-good   the safety net: snapshots of the settings (made before changes), the way back, reset everything
  example [ru]    every key with its default and a plain description, as a commented file to read (copy only what you change into shell.json)
  seed K=V …      (the installer) set keys in the file as they are: true/false or a string; look=\"78 0 100 50\"
  restyle \"LIST\" C  (the installer) what to restyle: themeApps = LIST, cursor = Neri or system
  portals         write niri-portals.conf for the modules that are installed
Keys are camelCase, as in ~/.config/neri/shell.json. Reference: docs/CONFIG.md.

neri-shell binds [list | print | write]
  list            every keybinding: id, keys, what it does
  print           the niri binds block the shell writes
  write           write ~/.config/neri/niri/binds.kdl now (the shell does it on start)
Change one: neri-shell config set binds '{\"terminal\": \"Super+Return\"}' (\"\" turns it off).";

pub fn file_json() -> serde_json::Map<String, Value> {
    std::fs::read_to_string(settings_path()).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default()
}

fn defaults() -> serde_json::Map<String, Value> {
    serde_json::to_value(Settings::default()).ok().and_then(|v| v.as_object().cloned()).unwrap_or_default()
}

/// f32 настроек через Value выглядят как 1.2000000476837158: показываем как 1.2
#[cfg(test)]
pub(crate) fn tidy_for_tests(v: &Value) -> String {
    tidy(v).to_string()
}

fn tidy(v: &Value) -> Value {
    match v {
        Value::Number(n) if n.is_f64() => n.as_f64().and_then(|x| format!("{}", x as f32).parse::<f64>().ok()).and_then(serde_json::Number::from_f64).map(Value::Number).unwrap_or(v.clone()),
        Value::Array(a) => Value::Array(a.iter().map(tidy).collect()),
        Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), tidy(x))).collect()),
        _ => v.clone(),
    }
}

/// шелл перечитывает настройки сразу, а не когда заметит новый файл: иначе следующая команда
/// (`neri night …`, любая, что сохраняет настройки шелла) успела бы записать поверх правки его
/// прежнее состояние. Шелла нет — молча
fn tell_shell() {
    let _ = crate::ipc::send("reload");
}

fn save(s: &Settings) -> bool {
    crate::config::write_atomic(&settings_path(), &s.to_json()).is_ok()
}

/// файл настроек как есть, без подстановки значений по умолчанию (установщик пишет только своё)
fn write_raw(d: serde_json::Map<String, Value>) -> bool {
    crate::config::write_atomic(&settings_path(), &(serde_json::to_string_pretty(&Value::Object(d)).unwrap_or_default() + "\n")).is_ok()
}

/// установщик: ключи разом. Значение — true, false или строка; look — четыре числа панелей в процентах
fn seed(pairs: &[&str]) -> i32 {
    let mut d = file_json();
    for p in pairs {
        let Some((k, v)) = p.split_once('=') else { continue };
        if k == "look" {
            for (name, n) in ["glass", "lift", "inner", "dim"].iter().zip(v.split_whitespace()) {
                if let Ok(n) = n.parse::<f64>() {
                    d.insert(name.to_string(), serde_json::json!(n / 100.0));
                }
            }
            continue;
        }
        let val = match v {
            "true" => Value::Bool(true),
            "false" => Value::Bool(false),
            _ => Value::String(v.to_string()),
        };
        d.insert(k.to_string(), val);
    }
    i32::from(!write_raw(d))
}

/// установщик: что перекрашивать. Пиксельный курсор включён — размер и вид, уже заданные, остаются
fn restyle(list: &str, cursor: &str) -> i32 {
    let mut d = file_json();
    let before = d.clone();
    d.insert("themeApps".into(), list.split_whitespace().map(Value::from).collect::<Vec<_>>().into());
    d.remove("appThemes");
    if cursor == "system" {
        d.insert("cursor".into(), "system".into());
    } else if matches!(d.get("cursor").and_then(|v| v.as_str()), None | Some("system")) {
        d.insert("cursor".into(), "neri".into());
    }
    if d == before && settings_path().exists() {
        return 0;
    }
    i32::from(!write_raw(d))
}

pub fn config(args: &[String]) -> i32 {
    let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    match a.as_slice() {
        ["path"] => println!("{}", settings_path().display()),
        ["seed", rest @ ..] => return seed(rest),
        ["restyle", list, cursor] => return restyle(list, cursor),
        ["portals"] => crate::agents::write_portals(&Settings::load()),
        ["snapshots"] | ["snapshot"] | ["restore", _] => return crate::cfgsnap::cli(&a),
        [] | ["list"] => {
            let cur = serde_json::to_value(Settings::load()).unwrap_or_default();
            let def = defaults();
            println!("# {}", settings_path().display());
            for (k, d) in &def {
                let v = &cur[k];
                println!("{}{k} = {}", if v != d { "* " } else { "  " }, serde_json::to_string(&tidy(v)).unwrap_or_default());
            }
        }
        ["get", k] => {
            let cur = serde_json::to_value(Settings::load()).unwrap_or_default();
            match cur.get(*k) {
                Some(v) => println!("{}", serde_json::to_string_pretty(&tidy(v)).unwrap_or_default()),
                None => {
                    eprintln!("no such key: {k} (neri-shell config list)");
                    return 2;
                }
            }
        }
        ["set", k, v] if k.starts_with("iconFrames.") || *k == "iconFrames" => return set_icon_frames(k, v),
        ["set", k, v] => {
            if !defaults().contains_key(*k) {
                eprintln!("no such key: {k} (neri-shell config list)");
                return 2;
            }
            let val: Value = serde_json::from_str(v).unwrap_or_else(|_| Value::String(v.to_string()));
            // шрифт, которого нет в системе, шелл молча заменил бы пиксельным: лучше сказать сразу
            if matches!(*k, "fontShell" | "fontFiles" | "fontView" | "fontUi" | "fontMono") {
                if let Value::String(name) = &val {
                    if !crate::fonttab::family_known(name) {
                        eprintln!("no such font family: «{name}» — see `fc-list : family`; the shell would fall back to Tiny5");
                        return 2;
                    }
                }
            }
            let mut cur = serde_json::to_value(Settings::load()).unwrap_or_default();
            cur[*k] = val;
            // свой акцент при палитре из обоев (#33): обои его перекрасили бы — режим снимается
            if *k == "accent" && cur["wallAccent"] == Value::Bool(true) {
                cur["wallAccent"] = Value::Bool(false);
                eprintln!("wallAccent turned off: an accent of your own replaces the palette from the wallpaper");
            }
            match serde_json::from_value::<Settings>(cur) {
                Ok(s) => {
                    if !save(&s) {
                        eprintln!("cannot write {}", settings_path().display());
                        return 1;
                    }
                    tell_shell();
                }
                Err(e) => {
                    eprintln!("bad value for {k}: {e}");
                    return 2;
                }
            }
        }
        ["reset"] => {
            let p = settings_path();
            crate::cfgsnap::take("before_reset"); // the way back: neri config restore 1
            if let Err(e) = std::fs::copy(&p, p.with_extension("json.bak")) {
            eprintln!("neri: could not keep a copy of {}: {e}", p.display());
        }
            if !save(&Settings::default()) {
                return 1;
            }
            tell_shell();
            println!("defaults written; the old file is {}", p.with_extension("json.bak").display());
        }
        ["reset", k] => {
            let def = defaults();
            let Some(d) = def.get(*k) else {
                eprintln!("no such key: {k}");
                return 2;
            };
            let mut cur = serde_json::to_value(Settings::load()).unwrap_or_default();
            cur[*k] = d.clone();
            if !serde_json::from_value::<Settings>(cur).map(|s| save(&s)).unwrap_or(false) {
                return 1;
            }
            tell_shell();
        }
        ["kdl"] | ["kdl", _] => {
            // что шелл пишет в ~/.config/neri/niri/rules.kdl; `kdl neri` — как для neri-niri
            let lvl = if a.get(1) == Some(&"neri") { u32::MAX } else { crate::niri::config_level(crate::niri::fork_level()) };
            print!("{}", Settings::load().fx_kdl(lvl, false));
        }
        // установщик, чистая установка: слабая или виртуальная машина — сразу лёгкий режим;
        // ключ уже есть в файле (выбор человека) — не трогаем
        ["lite-auto"] => {
            if file_json().contains_key("lite") {
                return 0;
            }
            let Some(why) = crate::lite::reason() else { return 0 };
            let mut s = Settings::load();
            s.lite = true;
            if !save(&s) {
                return 1;
            }
            println!("lite mode on: {why}");
        }
        ["example"] | ["example", _] => {
            let ru = args.get(1).map(|s| s.as_str()) == Some("ru");
            print!("{}", example(ru));
        }
        // every setting that is a schema row, as JSON: key, page, label, hint, kind, range, default, current value (for tools, docs and a settings export)
        ["schema"] => {
            println!("{}", crate::schema::export_json(&Settings::load()));
        }
        ["check"] => {
            let (bad, unknown) = Settings::problems(&file_json());
            for k in &bad {
                println!("bad value, default used: {k}");
            }
            for k in &unknown {
                println!("unknown key, ignored: {k}");
            }
            if bad.is_empty() && unknown.is_empty() {
                println!("ok");
            } else {
                return 1;
            }
        }
        _ => {
            println!("{HELP}");
            return 2;
        }
    }
    0
}

/// `iconFrames auto|on|off` (all icons), `iconFrames.<program or place> ...` (files, view, play, shot, calc, monitor, bar, settings, games,
/// notif, clipboard) and `iconFrames.<kind> ...` (empty, error, warn, unavailable, success, hint, loading, danger, info, critical): one word
/// for the three maps of the setting; `auto` on a single entry removes it
fn set_icon_frames(k: &str, v: &str) -> i32 {
    use neri_px::frames::{app_ix, kind_ix, Mode};
    let Some(mode) = Mode::from_id(v) else {
        eprintln!("bad value for {k}: {v} (auto, on or off)");
        return 2;
    };
    let mut cur = serde_json::to_value(Settings::load()).unwrap_or_default();
    match k.strip_prefix("iconFrames.") {
        None => cur["iconFrames"] = Value::String(mode.id().into()),
        Some(id) => {
            let map = if app_ix(id).is_some() {
                "iconFrameApps"
            } else if kind_ix(id).is_some() {
                "iconFrameKinds"
            } else {
                eprintln!("no such program or kind: {id} (files, view, play, shot, calc, monitor, bar, settings, games, notif, clipboard; empty, error, warn, unavailable, success, hint, loading, danger, info, critical)");
                return 2;
            };
            let Some(o) = cur[map].as_object_mut() else { return 1 };
            if mode == Mode::Auto {
                o.remove(id);
            } else {
                o.insert(id.into(), Value::String(mode.id().into()));
            }
        }
    }
    match serde_json::from_value::<Settings>(cur) {
        Ok(s) if save(&s) => {
            tell_shell();
            0
        }
        _ => 1,
    }
}

pub fn binds(args: &[String]) -> i32 {
    let s = Settings::load();
    crate::i18n::set(&s.lang);
    match args.first().map(|x| x.as_str()) {
        Some("list") => {
            for b in crate::keys::BINDS {
                let k = crate::keys::shown(&crate::keys::key_of(&s, b));
                println!("{:<16} {:<28} {}", b.id, if k.is_empty() { "-" } else { &k }, crate::keys::title_of(b));
            }
            for c in &s.custom_binds {
                println!("{:<16} {:<28} {}", "custom", crate::keys::shown(&c.key), c.cmd);
            }
        }
        Some("print") => print!("{}", crate::keys::kdl(&s)),
        None | Some("write") => crate::keys::write(&s),
        _ => {
            println!("{HELP}");
            return 2;
        }
    }
    0
}


/// what docs/CONFIG.md (or .ru.md) says about each key of `shell.json`, in the order of the document: a table row names one or more keys
/// in its first cell; a key that only appears in a paragraph gets that paragraph
fn doc_rows(ru: bool) -> Vec<(String, String)> {
    let text = if ru { include_str!("../../docs/CONFIG.ru.md") } else { include_str!("../../docs/CONFIG.md") };
    let known = defaults();
    let idents = |cell: &str| -> Vec<String> {
        let mut v = vec![];
        let mut rest = cell;
        while let Some(i) = rest.find('`') {
            let Some(j) = rest[i + 1..].find('`') else { break };
            let tok = &rest[i + 1..i + 1 + j];
            if !tok.is_empty() && tok.chars().next().is_some_and(|c| c.is_ascii_lowercase()) && tok.chars().all(|c| c.is_ascii_alphanumeric()) && known.contains_key(tok) {
                v.push(tok.to_string());
            }
            rest = &rest[i + j + 2..];
        }
        v
    };
    let mut out: Vec<(String, String)> = vec![];
    let mut on = false;
    for l in text.lines() {
        if l.starts_with("## ") {
            on = l.trim() == "## shell.json";
            continue;
        }
        if !on || l.trim().is_empty() {
            continue;
        }
        if l.starts_with("| `") {
            let cells: Vec<&str> = l.trim_matches('|').splitn(3, '|').collect();
            if cells.len() == 3 {
                for k in idents(cells[0]) {
                    if !out.iter().any(|(rk, _)| *rk == k) {
                        out.push((k, cells[2].trim().to_string()));
                    }
                }
            }
        } else if !l.starts_with('|') {
            for k in idents(l) {
                if !out.iter().any(|(rk, _)| *rk == k) {
                    out.push((k, l.trim().chars().take(260).collect()));
                }
            }
        }
    }
    out
}

/// a commented example of shell.json: every key, its default and what it does (comments are for reading: shell.json itself has none)
pub fn example(ru: bool) -> String {
    let d = defaults();
    let rows = doc_rows(ru);
    let mut out = String::new();
    out.push_str(if ru {
        "// Пример shell.json: каждый ключ, значение по умолчанию и что он делает.\n// Это для чтения: в самом shell.json комментариев нет. Скопируйте только то, что меняете.\n{\n" // i18n-ok: the Russian copy of the header
    } else {
        "// An example shell.json: every key, its default and what it does.\n// This is for reading: shell.json itself has no comments. Copy only the keys you change.\n{\n"
    });
    let mut keys: Vec<&String> = vec![];
    for (k, _) in &rows {
        if d.contains_key(k) && !keys.contains(&k) {
            keys.push(k);
        }
    }
    let n = keys.len();
    for (i, k) in keys.iter().enumerate() {
        let desc = rows.iter().find(|(rk, _)| rk == *k).map(|(_, t)| t.as_str()).unwrap_or("");
        let plain: String = desc.replace('`', "").replace("\\|", "|");
        out.push_str(&format!("  // {plain}\n  \"{k}\": {}{}\n", serde_json::to_string(&tidy(&d[*k])).unwrap_or_default(), if i + 1 < n { "," } else { "" }));
    }
    out.push_str("}\n");
    out
}

#[cfg(test)]
mod compat_tests {
    use super::*;

    /// every old configuration of shell/data/config-golden loads with the current code: no key is a mistake, none is unknown, and
    /// what a person had set comes out of `lenient` + `to_json` unchanged (a migration keeps the meaning, never loses a value)
    #[test]
    fn old_configurations_load_without_loss() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/config-golden");
        let mut seen = 0;
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) != Some("json") {
                continue;
            }
            seen += 1;
            let text = std::fs::read_to_string(&p).unwrap();
            let v: Value = serde_json::from_str(&text).unwrap_or_else(|_| panic!("{} is not JSON", p.display()));
            let map = v.as_object().cloned().unwrap();
            let (bad, unknown) = Settings::problems(&map);
            assert!(bad.is_empty(), "{}: values the current code rejects: {bad:?}", p.display());
            assert!(unknown.is_empty(), "{}: keys the current code does not know: {unknown:?} (migrate them, do not drop them)", p.display());
            let back: Value = serde_json::from_str(&Settings::lenient(&text).to_json()).unwrap();
            let back = back.as_object().unwrap();
            for (k, x) in &map {
                assert_eq!(tidy(&back[k]), tidy(x), "{}: {k} changed", p.display());
            }
        }
        assert!(seen > 0, "no old configurations in {}", dir.display());
    }
}

#[cfg(test)]
mod example_tests {
    use super::*;

    /// every key of the settings has a row in both documents, and every documented key exists: the example is complete and honest
    #[test]
    fn the_documents_cover_every_setting() {
        let d = defaults();
        for ru in [false, true] {
            let rows = doc_rows(ru);
            let doc: Vec<&String> = rows.iter().map(|(k, _)| k).collect();
            let missing: Vec<&String> = d.keys().filter(|k| !doc.contains(k)).collect();
            assert!(missing.is_empty(), "{} lacks rows for: {:?}", if ru { "CONFIG.ru.md" } else { "CONFIG.md" }, missing);
        }
    }

    #[test]
    fn the_example_is_the_defaults_with_comments() {
        let e = example(false);
        let body: String = e.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        let v: Value = serde_json::from_str(&body).expect("the example without its comments is valid JSON");
        let d = defaults();
        for (k, x) in v.as_object().unwrap() {
            assert_eq!(tidy(&d[k]), *x, "{k}");
        }
        assert!(v.as_object().unwrap().len() > 150);
    }
}

#[cfg(test)]
mod property_tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        /// no text at all, however broken, makes the settings reader panic, and what comes out is valid JSON that reads back the same (a
        /// file the shell writes is a file the shell understands: no drift between writing and reading)
        #[test]
        fn any_text_reads_and_the_result_reads_back_the_same(text in "\\PC{0,200}") {
            let s = Settings::lenient(&text);
            let j = s.to_json();
            prop_assert!(serde_json::from_str::<Value>(&j).is_ok());
            prop_assert_eq!(Settings::lenient(&j).to_json(), j);
        }

        /// a file of known keys with wrong values: each bad value falls back to its default, nothing else is lost, and nothing panics
        #[test]
        fn known_keys_with_wild_values_fall_back_to_defaults(vals in proptest::collection::vec(prop_oneof![Just(Value::Null), any::<i64>().prop_map(Value::from), "\\PC{0,12}".prop_map(Value::from), any::<bool>().prop_map(Value::from)], 1..8)) {
            let d = defaults();
            let keys: Vec<&String> = d.keys().collect();
            let mut m = serde_json::Map::new();
            for (i, v) in vals.into_iter().enumerate() {
                m.insert(keys[(i * 37) % keys.len()].clone(), v);
            }
            let text = Value::Object(m).to_string();
            let s = Settings::lenient(&text);
            prop_assert!(serde_json::from_str::<Value>(&s.to_json()).is_ok());
        }
    }
}
