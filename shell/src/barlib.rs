// Дизайны бара (панели): встроенные — только читаются; свои лежат отдельными файлами в ~/.config/neri/bar-designs/*.json. Дизайн — снимок настроек
// бара (расположение, форма, модули по группам, плашка, шрифт и цвета, часы и дата, свободная расстановка со сдвигами модулей). Применение
// накладывает снимок на настройки и ничего больше не трогает; перед ним прежний вид запоминается — «вернуть». Свой дизайн можно перезаписать
// текущим видом бара (изменить), любой дизайн — скопировать в свои (изменяемая копия). Встроенные не меняются никогда. «Сохранить как новый»
// не заменяет существующий файл (create_new, свободное имя).

use crate::config::Settings;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

pub const SCHEMA: u32 = 1;

/// ключи настроек (JSON, camelCase), которые входят в дизайн бара; остальное — не его дело
pub const KEYS: &[&str] = &[
    "barLeft", "barCenter", "barRight", "barPos", "barFloat", "barSplit", "barPills", "barPillUnit", "barBlur", "barHighlight", "barRing", "barClockGlyph", "barShadow", "barShadowSize", "barShadowDy", "barWsStyle", "barHover", "barPanel", "barRadius", "barBorder", "barSplitGap", "barWidthPc",
    "barMargin", "barHeight", "barCenterAlign", "barSep", "barSepW", "barSepColor", "barGap", "barPadL", "barPadR", "barMid", "barTaskGap", "barFont", "barInk",
    "barAccent", "barAlpha", "barShape", "barNotchFit", "barNotchDynamic", "barNotchOpen", "barNotch", "barNotchMods", "barNotchShow", "barNotchPlate", "barNotchWidth", "barNotchPad", "barNotchAlpha", "barNotchBlur", "barNotchBorder", "barNotchShadow", "barNotchColor", "barNotchPanel", "popupFollowBar", "popupAlpha", "popupRadius", "popupBorder", "popupShadow", "popupBlur", "barNotchInk", "barNotchAccent", "barNotchSpeed", "barNotchRadius", "clockDate", "clockSeconds", "dateStyle", "barFree", "barDx", "barDy",
];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct BarDesign {
    pub schema: u32,
    pub id: String,
    pub name: String,
    /// от чего пошёл (id или имя); пусто — с нуля
    pub parent: String,
    pub author: String,
    pub licence: String,
    pub source: String,
    pub settings: Map<String, Value>,
    /// встроенный: не пишется в файл и не меняется
    #[serde(skip)]
    pub builtin: bool,
}

impl Default for BarDesign {
    fn default() -> Self {
        BarDesign { schema: SCHEMA, id: String::new(), name: String::new(), parent: String::new(), author: String::new(), licence: String::new(), source: String::new(), settings: Map::new(), builtin: false }
    }
}

pub fn dir() -> PathBuf {
    neri_px::paths::config_dir().join("neri").join("bar-designs")
}

/// снимок настроек бара: только ключи из KEYS
pub fn snapshot(s: &Settings) -> Map<String, Value> {
    let all = serde_json::to_value(s).unwrap_or(Value::Null);
    let mut m = Map::new();
    if let Value::Object(o) = all {
        for k in KEYS {
            if let Some(v) = o.get(*k) {
                m.insert((*k).to_string(), v.clone());
            }
        }
    }
    m
}

/// наложить дизайн на настройки: чужие и неизвестные ключи игнорируются, результат проходит обычную проверку настроек
pub fn apply(s: &mut Settings, d: &BarDesign) {
    let Ok(Value::Object(mut o)) = serde_json::to_value(&*s) else { return };
    // дизайн — полный образ бара: чего в нём нет (сохранён до появления настройки), берётся по умолчанию, а не остаётся от прежнего бара
    if let Ok(Value::Object(def)) = serde_json::to_value(Settings::default()) {
        for k in KEYS {
            if !d.settings.contains_key(*k) {
                if let Some(v) = def.get(*k) {
                    o.insert((*k).to_string(), v.clone());
                }
            }
        }
    }
    for (k, v) in &d.settings {
        if KEYS.contains(&k.as_str()) {
            o.insert(k.clone(), v.clone());
        }
    }
    if let Ok(mut n) = serde_json::from_value::<Settings>(Value::Object(o)) {
        n.sanitize();
        *s = n;
    }
}

pub(crate) fn strs(v: &[&str]) -> Value {
    json!(v)
}

/// the look the bar had before the glass orbit became the default: every other built-in design starts from it, so a design only says what it changes
const CLASSIC: &str = "barFloat=false barSplit=false barPills=false barWidthPc=100 barHeight=32 barRadius=-1 barBorder=-1 barPanel= barShadow=100 barShadowSize=3 barShadowDy=3 barWsStyle=boxes barRing=false barClockGlyph=false barSep=dots barLeft=launcher|sep|workspaces|sep|mode|tasks barCenter=clock barRight=sep|net|bt|kb|vol|bat|profile|caffeine|sep|power";

/// `key=value key=value`: a bool, a number, a `a|b|c` list (for the module groups) or a text; an empty value is an empty text (an empty list for the groups)
pub(crate) fn parse_spec(spec: &str) -> Vec<(String, Value)> {
    spec.split_whitespace()
        .filter_map(|kv| {
            let (k, v) = kv.split_once('=')?;
            let val = if k == "barLeft" || k == "barCenter" || k == "barRight" {
                json!(v.split('|').filter(|x| !x.is_empty()).collect::<Vec<_>>())
            } else if let Ok(b) = v.parse::<bool>() {
                json!(b)
            } else if let Ok(n) = v.parse::<i64>() {
                json!(n)
            } else if let Ok(f) = v.parse::<f64>() {
                json!(f)
            } else {
                json!(v)
            };
            Some((k.to_string(), val))
        })
        .collect()
}

/// a built-in design from a spec text on top of the classic look
pub(crate) fn mk_spec(id: &str, name: &str, spec: &str) -> BarDesign {
    let mut d = mk(id, name, &[]);
    for (k, v) in parse_spec(spec) {
        d.settings.insert(k, v);
    }
    d
}

pub(crate) fn mk(id: &str, name: &str, over: &[(&str, Value)]) -> BarDesign {
    let mut settings = snapshot(&Settings::default());
    if id != "default" && id != "orbit" {
        for (k, v) in parse_spec(CLASSIC) {
            settings.insert(k, v);
        }
    }
    for (k, v) in over {
        settings.insert((*k).to_string(), v.clone());
    }
    BarDesign { id: id.into(), name: name.into(), settings, builtin: true, ..Default::default() }
}

/// встроенные дизайны: «по умолчанию» — настройки Neri как есть; остальные — то, что бар уже умеет (формы, наборы модулей), без новых форм:
/// «выемка», «обнимающий» и «островок» ждут своей формы (WE-P1) и сюда не попадают, пока их нет
pub fn builtin() -> Vec<BarDesign> {
    let mut v = vec![
        mk("default", "по умолчанию", &[]),
        mk("classic", "прежний вид", &[]),
        mk("panel", "панель", &[("barFloat", json!(false)), ("barSplit", json!(false)), ("barPills", json!(false))]),
        mk("float", "плавающий", &[("barFloat", json!(true)), ("barSplit", json!(false)), ("barPills", json!(false))]),
        mk("split", "раздельный", &[("barFloat", json!(true)), ("barSplit", json!(true)), ("barPills", json!(false))]),
        mk("hug", "обнимающая", &[("barPos", json!("top")), ("barShape", json!("hug")), ("barFloat", json!(false)), ("barSplit", json!(false))]),
        mk(
            "notch",
            "выемка",
            &[
                ("barPos", json!("top")),
                ("barShape", json!("notch")),
                ("barNotchFit", json!(true)),
                ("barFloat", json!(false)),
                ("barSplit", json!(false)),
                ("barNotchMods", strs(&["launcher", "workspaces", "sep", "notchdyn", "sep", "net", "vol", "bat", "control"])),
            ],
        ),
        // выемка внутри бара любой формы: слева и справа обычные модули, по центру остров со своими
        mk("hug-notch", "обнимающая с выемкой", &[("barPos", json!("top")), ("barShape", json!("hug")), ("barNotch", json!(true)), ("barLeft", strs(&["launcher", "workspaces", "mode", "tasks"])), ("barRight", strs(&["net", "vol", "bat", "control"])), ("barNotchMods", strs(&["notchdyn"]))]),
        mk("pills-notch", "таблетки с выемкой", &[("barPos", json!("top")), ("barFloat", json!(true)), ("barSplit", json!(true)), ("barPills", json!(true)), ("barNotch", json!(true)), ("barLeft", strs(&["launcher", "workspaces", "tasks"])), ("barRight", strs(&["net", "vol", "bat", "control"])), ("barNotchMods", strs(&["notchdyn"]))]),
        mk("float-notch", "плавающий с выемкой", &[("barPos", json!("top")), ("barFloat", json!(true)), ("barSplit", json!(false)), ("barNotch", json!(true)), ("barLeft", strs(&["launcher", "workspaces", "tasks"])), ("barRight", strs(&["net", "vol", "bat", "control"])), ("barNotchMods", strs(&["notchdyn"]))]),
        mk("pills", "таблетки", &[("barFloat", json!(true)), ("barSplit", json!(true)), ("barPills", json!(true))]),
        mk(
            "minimal",
            "минимальный",
            &[("barFloat", json!(true)), ("barSplit", json!(true)), ("barLeft", strs(&[])), ("barCenter", strs(&["clock"])), ("barRight", strs(&["bat"])), ("clockDate", json!(false))],
        ),
        mk(
            "work",
            "для работы",
            &[
                ("barLeft", strs(&["launcher", "workspaces", "sep", "tasks"])),
                ("barCenter", strs(&["clock"])),
                ("barRight", strs(&["net", "vol", "bat", "notif", "control"])),
            ],
        ),
        mk(
            "dev",
            "для разработки",
            &[
                ("barLeft", strs(&["launcher", "workspaces", "sep", "cpu", "ram", "temp", "gpu"])),
                ("barCenter", strs(&["clock"])),
                ("barRight", strs(&["net", "bt", "vol", "bat", "control"])),
            ],
        ),
        mk(
            "music",
            "музыкальный",
            &[
                ("barFloat", json!(true)),
                ("barLeft", strs(&["launcher", "workspaces"])),
                ("barCenter", strs(&["media"])),
                ("barRight", strs(&["clock", "vol", "bat", "control"])),
            ],
        ),
        mk("japanese", "японский", &[("dateStyle", json!("jp")), ("barInk", json!("#f3e9d2")), ("barAccent", json!("#ef5350"))]),
    ];
    v.extend(crate::panel_designs::all());
    v
}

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
    if out.is_empty() { "bar".into() } else { out.chars().take(40).collect() }
}

/// свои дизайны по порядку имён файлов; битый файл пропускается и не удаляется
pub fn mine_in(dir: &Path) -> Vec<BarDesign> {
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
    files.sort();
    files
        .into_iter()
        .filter_map(|p| {
            let mut d: BarDesign = serde_json::from_str(&std::fs::read_to_string(&p).ok()?).ok()?;
            if d.settings.is_empty() {
                return None;
            }
            if d.id.is_empty() {
                d.id = p.file_stem()?.to_string_lossy().into_owned();
            }
            if d.name.is_empty() {
                d.name = d.id.clone();
            }
            d.builtin = false;
            Some(d)
        })
        .collect()
}

/// образец для картинок (`shot`): свои дизайны не читаются с диска
static MOCK: std::sync::Mutex<Option<Vec<BarDesign>>> = std::sync::Mutex::new(None);

pub fn set_mock(v: Option<Vec<BarDesign>>) {
    touch();
    if let Ok(mut m) = MOCK.lock() {
        *m = v;
    }
}

pub fn mine() -> Vec<BarDesign> {
    if let Some(v) = MOCK.lock().ok().and_then(|m| m.clone()) {
        return v;
    }
    mine_in(&dir())
}

static GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// the library changed (a design written, renamed, deleted): the kept list of `all_kept` is made again
fn touch() {
    GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// the generation, the time and the list kept by `all_kept`
type Kept = (u64, std::time::Instant, std::rc::Rc<Vec<BarDesign>>);

thread_local! {
    static KEPT: std::cell::RefCell<Option<Kept>> = const { std::cell::RefCell::new(None) };
}

/// `all()` for a page drawn every frame: kept while the library is unchanged (and for 3 s at most, for files changed by hand)
pub fn all_kept() -> std::rc::Rc<Vec<BarDesign>> {
    let gen = GEN.load(std::sync::atomic::Ordering::Relaxed);
    KEPT.with(|k| {
        let mut k = k.borrow_mut();
        if let Some((g, at, v)) = k.as_ref() {
            if *g == gen && at.elapsed().as_secs() < 3 {
                return v.clone();
            }
        }
        let v = std::rc::Rc::new(all());
        *k = Some((gen, std::time::Instant::now(), v.clone()));
        v
    })
}

/// все: сначала встроенные, потом свои (индекс в этом списке — то, что хранят действия страницы)
pub fn all() -> Vec<BarDesign> {
    let mut v = builtin();
    v.extend(mine());
    v
}

/// записать НОВЫМ файлом: свободное имя файла и название («2», «3»…), существующее не трогается
fn store_in(dir: &Path, mut d: BarDesign) -> Result<BarDesign, String> {
    touch();
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let existing = mine_in(dir);
    let name = d.name.clone();
    let mut n = 1;
    let (id, shown) = loop {
        let suffix = if n == 1 { String::new() } else { format!(" {n}") };
        let id = format!("{}{}", slug(&name), if n == 1 { String::new() } else { format!("-{n}") });
        let shown = format!("{name}{suffix}");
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
    d.builtin = false;
    let text = serde_json::to_string_pretty(&d).map_err(|e| e.to_string())? + "\n";
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(dir.join(format!("{id}.json"))).map_err(|e| e.to_string())?;
    f.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    Ok(d)
}

/// сохранить текущий вид бара как НОВЫЙ дизайн
pub fn save_new_in(dir: &Path, s: &Settings, name: &str) -> Result<BarDesign, String> {
    store_in(dir, BarDesign { name: name.to_string(), settings: snapshot(s), ..Default::default() })
}

/// копия любого дизайна (и встроенного) среди своих: его настройки, имя «… — копия» уже придумано вызывающим
pub fn duplicate_in(dir: &Path, d: &BarDesign, name: &str) -> Result<BarDesign, String> {
    store_in(dir, BarDesign { name: name.to_string(), parent: d.id.clone(), settings: d.settings.clone(), ..Default::default() })
}

/// изменить СВОЙ дизайн: записать в него текущий вид бара (id, имя и происхождение остаются). Встроенный не меняется — отказ
pub fn update_in(dir: &Path, id: &str, s: &Settings) -> Result<(), String> {
    touch();
    let Some(mut d) = mine_in(dir).into_iter().find(|d| d.id == id) else { return Err("not one of your designs".into()) };
    d.settings = snapshot(s);
    let text = serde_json::to_string_pretty(&d).map_err(|e| e.to_string())? + "\n";
    std::fs::write(dir.join(format!("{id}.json")), text).map_err(|e| e.to_string())
}

pub fn rename_in(dir: &Path, id: &str, name: &str) -> bool {
    touch();
    let Some(mut d) = mine_in(dir).into_iter().find(|d| d.id == id) else { return false };
    d.name = name.to_string();
    let Ok(text) = serde_json::to_string_pretty(&d) else { return false };
    std::fs::write(dir.join(format!("{id}.json")), text + "\n").is_ok()
}

pub fn delete_in(dir: &Path, id: &str) -> bool {
    touch();
    if id.is_empty() || id.contains(['/', '\\']) || id.starts_with('.') {
        return false;
    }
    std::fs::remove_file(dir.join(format!("{id}.json"))).is_ok()
}

/// чужой дизайн: только данные из KEYS, до 64 КБ; автор, лицензия и источник остаются; без лицензии — «unspecified»
pub fn import_in(dir: &Path, text: &str, source: &str) -> Result<BarDesign, String> {
    if text.len() > 65_536 {
        return Err("the file is too big for a design (64 KB)".into());
    }
    let mut d: BarDesign = serde_json::from_str(text).map_err(|e| format!("not a bar design: {e}"))?;
    if d.schema == 0 || d.schema > SCHEMA {
        return Err(format!("a design of schema {} (this neri reads up to {SCHEMA})", d.schema));
    }
    d.settings.retain(|k, _| KEYS.contains(&k.as_str()));
    if d.settings.is_empty() {
        return Err("no bar settings in the file".into());
    }
    if d.name.trim().is_empty() {
        d.name = "bar · imported".into();
    }
    if d.licence.trim().is_empty() {
        d.licence = "unspecified".into();
    }
    if d.source.trim().is_empty() {
        d.source = source.to_string();
    }
    store_in(dir, d)
}

#[cfg(test)]
mod tests {
    #[test]
    fn applying_an_old_design_switches_the_notch_off() {
        let mut st = Settings::default();
        st.bar_shape = "notch".into();
        st.bar_notch = true;
        // дизайн, сохранённый до появления выемки: ключей про неё в нём нет
        let mut old = BarDesign { id: "o".into(), name: "old".into(), ..Default::default() };
        old.settings.insert("barPos".into(), serde_json::json!("top"));
        apply(&mut st, &old);
        assert_eq!(st.bar_shape, "");
        assert!(!st.bar_notch);
    }

    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("neri-barlib-{tag}-{}", std::process::id()));
        crate::config::rm_dir(&d);
        d
    }

    #[test]
    fn every_key_is_a_real_setting() {
        let snap = snapshot(&Settings::default());
        for k in KEYS {
            assert!(snap.contains_key(*k), "{k} is not a settings key");
        }
    }

    #[test]
    fn the_default_design_changes_nothing_and_applying_is_reversible() {
        let mut s = Settings::default();
        let before = s.clone();
        let all = builtin();
        apply(&mut s, &all[0]);
        assert_eq!(s, before);
        // «раздельный» меняет форму; прежние настройки возвращаются снимком
        let snap = BarDesign { settings: snapshot(&before), ..Default::default() };
        let split = all.iter().find(|d| d.id == "split").unwrap();
        apply(&mut s, split);
        assert!(s.bar_split && s.bar_float);
        apply(&mut s, &snap);
        assert_eq!(s, before);
    }

    #[test]
    fn designs_leave_everything_else_alone() {
        let mut s = Settings::default();
        s.accent = "#123456".into();
        s.dnd = true;
        let mine = builtin().into_iter().find(|d| d.id == "music").unwrap();
        apply(&mut s, &mine);
        assert_eq!((s.accent.as_str(), s.dnd), ("#123456", true));
        assert_eq!(s.bar_center, vec!["media".to_string()]);
    }

    #[test]
    fn every_builtin_names_real_modules() {
        for d in builtin() {
            for k in ["barLeft", "barCenter", "barRight"] {
                for m in d.settings.get(k).and_then(|v| v.as_array()).into_iter().flatten().filter_map(|v| v.as_str()) {
                    assert!(crate::barmods::ids().any(|i| i == m), "{}: unknown module {m}", d.id);
                }
            }
        }
    }

    #[test]
    fn saving_duplicating_and_updating_never_touch_the_originals() {
        let d = tmp("lib");
        let mut s = Settings::default();
        s.bar_pills = true;
        let a = save_new_in(&d, &s, "My bar").unwrap();
        let b = save_new_in(&d, &s, "My bar").unwrap();
        assert_ne!(a.id, b.id);
        // копия встроенного — своя, встроенный не изменился
        let before = builtin();
        let c = duplicate_in(&d, before.iter().find(|x| x.id == "panel").unwrap(), "panel — copy").unwrap();
        assert!(!c.builtin && c.parent == "panel");
        assert_eq!(builtin(), before);
        // изменить свой: настройки записываются, id остаётся
        s.bar_pos = "bottom".into();
        update_in(&d, &a.id, &s).unwrap();
        let back = mine_in(&d).into_iter().find(|x| x.id == a.id).unwrap();
        assert_eq!(back.settings.get("barPos"), Some(&json!("bottom")));
        // встроенный изменить нельзя
        assert!(update_in(&d, "panel", &s).is_err());
        assert!(rename_in(&d, &b.id, "Renamed"));
        assert!(!delete_in(&d, "../x"));
        assert!(delete_in(&d, &c.id));
        assert_eq!(mine_in(&d).len(), 2);
        crate::config::rm_dir(&d);
    }

    #[test]
    fn importing_keeps_credits_drops_foreign_keys_and_refuses_junk() {
        let d = tmp("imp");
        let ok = r#"{"schema":1,"name":"Neat","author":"A","licence":"MIT","settings":{"barFloat":true,"dnd":true,"barLeft":["clock"]}}"#;
        let a = import_in(&d, ok, "https://example.org/x.json").unwrap();
        assert_eq!((a.author.as_str(), a.licence.as_str()), ("A", "MIT"));
        assert!(!a.settings.contains_key("dnd") && a.settings.contains_key("barFloat"));
        assert!(import_in(&d, r#"{"schema":1,"settings":{"dnd":true}}"#, "f").is_err());
        assert!(import_in(&d, "nope", "f").is_err());
        assert!(import_in(&d, r#"{"schema":9,"settings":{"barFloat":true}}"#, "f").is_err());
        crate::config::rm_dir(&d);
    }
}

/// `neri bar-design list | import FILE|https://… | export ID | rename ID NAME | delete ID` — встроенные только читаются
pub fn cli(args: &[&str]) -> i32 {
    match args.first().copied() {
        Some("list") | None => {
            for d in all() {
                let tag = if d.builtin { "built in".to_string() } else if d.author.is_empty() && d.source.is_empty() { "mine".to_string() } else { format!("{} · {} · {}", d.author, d.licence, d.source) };
                println!("{}  {}  ({tag})", d.id, d.name);
            }
            0
        }
        Some("export") => match args.get(1).and_then(|id| all().into_iter().find(|d| d.id == *id)) {
            Some(d) => {
                println!("{}", serde_json::to_string_pretty(&d).unwrap_or_default());
                0
            }
            None => {
                eprintln!("bar-design export: no design with that id (see `neri bar-design list`)");
                1
            }
        },
        Some("import") => {
            let Some(src) = args.get(1) else {
                eprintln!("bar-design import: a file or an https:// address");
                return 2;
            };
            let text = if src.starts_with("https://") {
                match std::process::Command::new("curl").args(["-fsSL", "--proto", "=https", "--proto-redir", "=https", "--max-filesize", "65536", "--max-time", "20", src]).output() {
                    Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
                    _ => {
                        eprintln!("bar-design import: could not fetch {src}");
                        return 1;
                    }
                }
            } else {
                match std::fs::read_to_string(src) {
                    Ok(t) => t,
                    Err(e) => {
                        eprintln!("bar-design import: {src}: {e}");
                        return 1;
                    }
                }
            };
            match import_in(&dir(), &text, src) {
                Ok(d) => {
                    println!("installed «{}» ({}) — licence: {}, from {}", d.name, d.id, d.licence, d.source);
                    0
                }
                Err(e) => {
                    eprintln!("bar-design import: {e}");
                    1
                }
            }
        }
        Some("rename") => match (args.get(1), args.get(2)) {
            (Some(id), Some(name)) if rename_in(&dir(), id, name) => 0,
            _ => {
                eprintln!("bar-design rename: ID NAME of one of your own designs");
                1
            }
        },
        Some("delete") => match args.get(1) {
            Some(id) if delete_in(&dir(), id) => 0,
            _ => {
                eprintln!("bar-design delete: the id of one of your own designs");
                1
            }
        },
        _ => {
            eprintln!("neri bar-design list | import FILE|https://… | export ID | rename ID NAME | delete ID");
            2
        }
    }
}
