// Экраны: профили по набору мониторов, память о выключенных экранах и «транзакция» в самом композиторе.
// Чистые функции с путями (`*_at`) — их проверяют тесты на временной папке, настоящий outputs.kdl не трогается.
//
//  * профиль — расклад всех подключённых экранов (режим, масштаб, поворот, место, VRR, вкл/выкл), ключ — набор мониторов
//    (производитель, модель, серийный номер, не имя разъёма: тот же монитор на другом порту узнаётся);
//  * `kdl_keep`: при записи outputs.kdl блоки отключённых сейчас мониторов остаются, а не стираются;
//  * `tx_*`: применить расклад одним запросом к niri-форку (ApplyOutputs): откат по таймеру внутри композитора,
//    а в ответе — какой режим на самом деле включился. На обычном niri этих запросов нет: остаётся запись файла.

use crate::displays::Out;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProfOut {
    pub id: String,
    pub name: String,
    pub on: bool,
    pub w: i32,
    pub h: i32,
    pub mhz: i32,
    pub scale: f64,
    pub transform: String,
    pub x: i32,
    pub y: i32,
    pub vrr: u8,
}

/// узнаваемое имя монитора: «производитель модель #серийный»; без описания — имя разъёма (тогда оно и опознаёт)
pub fn out_id(o: &Out) -> String {
    if o.desc.is_empty() {
        return format!("port:{}", o.name);
    }
    if o.serial.is_empty() {
        format!("{} {}x{}mm", o.desc, o.mm.0, o.mm.1)
    } else {
        format!("{} #{}", o.desc, o.serial)
    }
}

/// ключ набора: отсортированные id; два одинаковых монитора без серийника различаются именем разъёма
pub fn set_key(outs: &[Out]) -> String {
    let mut ids: Vec<String> = outs.iter().map(out_id).collect();
    let dup = ids.iter().any(|a| ids.iter().filter(|b| *b == a).count() > 1);
    if dup {
        ids = outs.iter().map(|o| format!("{}@{}", out_id(o), o.name)).collect();
    }
    ids.sort();
    ids.join(" + ")
}

pub fn snapshot(outs: &[Out]) -> Vec<ProfOut> {
    outs.iter()
        .map(|o| {
            let m = o.modes.get(o.mode).cloned().unwrap_or_default();
            ProfOut { id: out_id(o), name: o.name.clone(), on: o.on, w: m.w, h: m.h, mhz: m.mhz, scale: o.scale, transform: o.transform.clone(), x: o.x, y: o.y, vrr: o.vrr }
        })
        .collect()
}

/// профиль на текущие экраны; true — что-то поменялось. Режим, которого у монитора нет, пропускается (остаётся нынешний)
pub fn apply_profile(outs: &mut [Out], p: &[ProfOut]) -> bool {
    let before = snapshot(outs);
    let dup = {
        let ids: Vec<String> = outs.iter().map(out_id).collect();
        ids.iter().any(|a| ids.iter().filter(|b| *b == a).count() > 1)
    };
    for o in outs.iter_mut() {
        let id = out_id(o);
        let Some(po) = p.iter().find(|q| q.id == id && (!dup || q.name == o.name)) else { continue };
        if let Some(j) = o.modes.iter().position(|m| m.w == po.w && m.h == po.h && (m.mhz - po.mhz).abs() < 50) {
            o.mode = j;
        }
        o.on = po.on;
        o.scale = po.scale;
        o.transform = po.transform.clone();
        o.x = po.x;
        o.y = po.y;
        o.vrr = if o.vrr_ok { po.vrr } else { 0 };
    }
    // профиль мог оставить экраны выключенными все: так нельзя
    if !outs.iter().any(|o| o.on) {
        if let Some(o) = outs.first_mut() {
            o.on = true;
        }
    }
    snapshot(outs) != before
}

pub fn profiles_path() -> PathBuf {
    crate::config::state_dir().join("display-profiles.json")
}

pub fn profiles_at(path: &Path) -> BTreeMap<String, Vec<ProfOut>> {
    std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn profile_save_at(path: &Path, key: &str, p: Vec<ProfOut>) -> Result<(), String> {
    let mut all = profiles_at(path);
    all.insert(key.to_string(), p);
    // не копим бесконечно: последние 32 набора по ключу (BTreeMap без порядка вставки — режем лишнее по алфавиту, это редкость)
    while all.len() > 32 {
        let k = all.keys().next().cloned().unwrap_or_default();
        all.remove(&k);
    }
    let text = serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?;
    crate::config::write_state(path, &text, "the saved screen layouts")
}

/// блоки `output "ИМЯ" { … }` прежнего файла, которых нет среди `present`: отключённый монитор помнит свои настройки
pub fn kdl_keep(new_text: &str, old: Option<&str>, present: &[String]) -> String {
    let Some(old) = old else { return new_text.to_string() };
    let mut keep = String::new();
    let mut cur: Option<(String, String)> = None;
    for l in old.lines() {
        let t = l.trim();
        if cur.is_none() {
            if let Some(n) = t.strip_prefix("output \"") {
                let name = n.split('"').next().unwrap_or("").to_string();
                cur = Some((name, String::new()));
            }
        }
        if let Some((_, buf)) = cur.as_mut() {
            buf.push_str(l);
            buf.push('\n');
            if t == "}" {
                let (name, buf) = cur.take().unwrap_or_default();
                if !present.contains(&name) {
                    keep.push('\n');
                    keep.push_str(&buf);
                }
            }
        }
    }
    format!("{new_text}{keep}")
}

// ── транзакция в композиторе ───────────────────────────────────────────────

/// понимает ли запущенный niri `ConfirmOutputs` (форк с транзакциями); безвредный запрос-зонд, ответ запоминается
pub fn tx_supported() -> bool {
    static OK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OK.get_or_init(|| crate::niri::request(&json!("ConfirmOutputs")).map(|v| v.get("Ok").is_some()).unwrap_or(false))
}

/// применить текст KDL и вернуть то, что композитор прочитал обратно (имя → экран); Err — простыми словами
pub fn tx_apply(kdl: &str, revert_ms: u32) -> Result<Value, String> {
    let r = crate::niri::request(&json!({"ApplyOutputs": {"kdl": kdl, "revert_ms": revert_ms}})).ok_or("niri did not answer")?;
    if let Some(e) = r.get("Err").and_then(|e| e.as_str()) {
        return Err(e.to_string());
    }
    r.pointer("/Ok/Outputs").cloned().ok_or_else(|| "niri answered something unexpected".to_string())
}

pub fn tx_confirm() {
    let _ = crate::niri::request(&json!("ConfirmOutputs"));
}

pub fn tx_revert() {
    let _ = crate::niri::request(&json!("RevertOutputs"));
}

/// что вышло не так, как просили: по каждому включённому экрану сверяем режим и масштаб с ответом композитора.
/// Пусто — всё включилось как заказано
pub fn mismatches(want: &[Out], got: &Value) -> Vec<String> {
    let mut v = vec![];
    for o in want.iter().filter(|o| o.on) {
        let Some(g) = got.get(&o.name) else {
            v.push(format!("{}: not connected", o.name));
            continue;
        };
        let cur = g["current_mode"].as_u64().and_then(|i| g["modes"].get(i as usize));
        let Some(cur) = cur else {
            v.push(format!("{}: no picture", o.name));
            continue;
        };
        let m = o.modes.get(o.mode).cloned().unwrap_or_default();
        let (w, h, hz) = (cur["width"].as_i64().unwrap_or(0) as i32, cur["height"].as_i64().unwrap_or(0) as i32, cur["refresh_rate"].as_i64().unwrap_or(0) as i32);
        if w != m.w || h != m.h || (hz - m.mhz).abs() > 100 {
            v.push(format!("{}: {}x{} @ {:.0} Hz instead of {}x{} @ {:.0} Hz", o.name, w, h, hz as f64 / 1000.0, m.w, m.h, m.mhz as f64 / 1000.0));
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::displays::Mode;

    fn out(name: &str, desc: &str, serial: &str, x: i32) -> Out {
        Out { name: name.into(), desc: desc.into(), serial: serial.into(), mm: (300, 200), modes: vec![Mode { w: 1920, h: 1080, mhz: 60000, pref: true }, Mode { w: 1280, h: 720, mhz: 60000, pref: false }], on: true, live: true, x, scale: 1.0, transform: "normal".into(), ..Default::default() }
    }

    #[test]
    fn the_same_monitor_on_another_port_is_the_same_set() {
        let a = vec![out("eDP-1", "BOE X", "", 0), out("HDMI-A-1", "Dell P2419H", "ABC", 1920)];
        let b = vec![out("eDP-1", "BOE X", "", 0), out("DP-2", "Dell P2419H", "ABC", 1920)];
        assert_eq!(set_key(&a), set_key(&b));
        let c = vec![out("eDP-1", "BOE X", "", 0), out("DP-2", "Dell P2419H", "ZZZ", 1920)];
        assert_ne!(set_key(&a), set_key(&c));
    }

    #[test]
    fn two_identical_monitors_without_serial_stay_apart() {
        let a = vec![out("DP-1", "Dell U", "", 0), out("DP-2", "Dell U", "", 1920)];
        assert!(set_key(&a).contains("@DP-1") && set_key(&a).contains("@DP-2"));
    }

    #[test]
    fn a_profile_restores_the_layout_by_monitor_not_by_port() {
        let mut saved = vec![out("eDP-1", "BOE X", "", 0), out("HDMI-A-1", "Dell P2419H", "ABC", 1920)];
        saved[1].mode = 1;
        saved[1].scale = 1.25;
        saved[1].x = 2000;
        let p = snapshot(&saved);
        let mut now = vec![out("eDP-1", "BOE X", "", 0), out("DP-2", "Dell P2419H", "ABC", 1920)];
        assert!(apply_profile(&mut now, &p));
        assert_eq!((now[1].mode, now[1].scale, now[1].x), (1, 1.25, 2000));
        // повторно — уже так, менять нечего
        assert!(!apply_profile(&mut now, &p));
    }

    #[test]
    fn a_missing_mode_is_skipped_and_never_all_screens_off() {
        let mut p = snapshot(&[out("A", "M", "1", 0)]);
        p[0].w = 3840;
        p[0].on = false;
        let mut now = vec![out("A", "M", "1", 0)];
        apply_profile(&mut now, &p);
        assert_eq!(now[0].mode, 0);
        assert!(now[0].on);
    }

    #[test]
    fn profiles_are_saved_and_read_back() {
        let d = neri_px::paths::private_tmp("dispprof-test").unwrap();
        let f = d.join("p.json");
        assert!(profiles_at(&f).is_empty());
        profile_save_at(&f, "k1", snapshot(&[out("A", "M", "1", 0)])).unwrap();
        profile_save_at(&f, "k2", vec![]).unwrap();
        let all = profiles_at(&f);
        assert_eq!(all.len(), 2);
        assert_eq!(all["k1"][0].id, "M #1");
        std::fs::write(&f, "{broken").unwrap();
        assert!(profiles_at(&f).is_empty());
    }

    #[test]
    fn an_unplugged_monitor_keeps_its_block() {
        let old = "// c\n\noutput \"eDP-1\" {\n    scale 1\n}\n\noutput \"HDMI-A-1\" {\n    mode \"1360x768@60.015\"\n    scale 1\n}\n";
        let new = "// c\n\noutput \"eDP-1\" {\n    scale 2\n}\n";
        let t = kdl_keep(new, Some(old), &["eDP-1".to_string()]);
        assert!(t.contains("scale 2") && t.contains("1360x768") && t.matches("output \"eDP-1\"").count() == 1);
        assert_eq!(kdl_keep(new, None, &[]), new);
    }

    #[test]
    fn what_niri_really_used_is_compared_with_what_was_asked() {
        let want = vec![out("A", "M", "1", 0)];
        let ok = json!({"A": {"current_mode": 0, "modes": [{"width":1920,"height":1080,"refresh_rate":60000}]}});
        assert!(mismatches(&want, &ok).is_empty());
        let bad = json!({"A": {"current_mode": 0, "modes": [{"width":1280,"height":720,"refresh_rate":60000}]}});
        assert_eq!(mismatches(&want, &bad).len(), 1);
        assert_eq!(mismatches(&want, &json!({})).len(), 1);
    }
}
