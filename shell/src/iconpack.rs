// "My icon pack": the person's own mix of icon designs, one design per bar icon (Wi-Fi from one pack, Bluetooth from another...), kept as a
// small JSON file in ~/.config/neri/iconpacks so it can be copied, sent to a friend and imported by dropping the file in the folder:
//   {"name": "my pack", "default": "line", "pick": {"net": "tinted", "bt": "bold", "vol": "badge"}}
// A pack names designs of baricons::IDS; every design covers every icon of the bar with all its states, so any mix is complete.

use crate::config::Settings;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Pack {
    pub name: String,
    /// the design of every icon without its own pick ("" follows the look)
    pub default: String,
    /// icon (bar module id) -> design id
    pub pick: BTreeMap<String, String>,
}

pub fn dir() -> PathBuf {
    crate::config::settings_path().parent().map(|p| p.join("iconpacks")).unwrap_or_else(|| PathBuf::from("iconpacks"))
}

fn json_str(s: &str) -> String {
    serde_json::Value::String(s.to_string()).to_string()
}

pub fn to_json(p: &Pack) -> String {
    let pick: Vec<String> = p.pick.iter().map(|(k, v)| format!("{}: {}", json_str(k), json_str(v))).collect();
    format!("{{\"name\": {}, \"default\": {}, \"pick\": {{{}}}}}\n", json_str(&p.name), json_str(&p.default), pick.join(", "))
}

/// reads a pack; unknown designs and icons are errors that say which, so a damaged file is never half applied
pub fn from_json(text: &str) -> Result<Pack, String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("not a pack file: {e}"))?;
    let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
    if name.is_empty() {
        return Err("the pack has no name".into());
    }
    let default = v.get("default").and_then(|x| x.as_str()).unwrap_or("").to_string();
    if !default.is_empty() && !crate::baricons::valid(&default) {
        return Err(format!("the design «{default}» is not one of the known designs"));
    }
    let mut pick = BTreeMap::new();
    for (k, d) in v.get("pick").and_then(|x| x.as_object()).into_iter().flatten() {
        let d = d.as_str().unwrap_or("");
        if !crate::baricons::valid(d) {
            return Err(format!("the design «{d}» for «{k}» is not one of the known designs"));
        }
        if !crate::baricons::MODULES.contains(&k.as_str()) {
            return Err(format!("«{k}» is not an icon of the bar"));
        }
        pick.insert(k.clone(), d.to_string());
    }
    Ok(Pack { name, default, pick })
}

pub fn of_settings(s: &Settings, name: &str) -> Pack {
    Pack { name: name.to_string(), default: s.bar_icon_style.clone(), pick: s.bar_icon_styles.clone() }
}

pub fn apply(s: &mut Settings, p: &Pack) {
    s.bar_icon_style = p.default.clone();
    s.bar_icon_styles = p.pick.clone();
}

fn slug(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let s = s.trim_matches('-').to_string();
    if s.is_empty() { "pack".into() } else { s }
}

pub fn save_in(d: &Path, p: &Pack) -> Result<PathBuf, String> {
    std::fs::create_dir_all(d).map_err(|e| format!("cannot create {}: {e}", d.display()))?;
    let f = d.join(format!("{}.json", slug(&p.name)));
    std::fs::write(&f, to_json(p)).map_err(|e| format!("cannot write {}: {e}", f.display()))?;
    Ok(f)
}

pub fn list_in(d: &Path) -> Vec<Pack> {
    let mut v: Vec<Pack> = std::fs::read_dir(d).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json")).filter_map(|e| from_json(&std::fs::read_to_string(e.path()).ok()?).ok()).collect();
    crate::barmods::sort_by_name_with(&mut v, |p| p.name.clone());
    v
}

pub fn delete_in(d: &Path, name: &str) -> bool {
    std::fs::remove_file(d.join(format!("{}.json", slug(name)))).is_ok()
}

/// "my pack", "my pack 2"... the first name not taken
pub fn next_name(taken: &[Pack]) -> String {
    let base = crate::i18n::tr("мой набор").to_string();
    (1..)
        .map(|n| if n == 1 { base.clone() } else { format!("{base} {n}") })
        .find(|n| !taken.iter().any(|p| slug(&p.name) == slug(n)))
        .unwrap_or(base)
}

/// the click keys of the pack buttons: `icon_pack_save`, `icon_pack_apply:<name>`, `icon_pack_del:<name>`, `bar_icon_reset`, `bar_icon_pick:<icon>:<design>`
/// (a message for the person when something went wrong)
pub fn click(s: &mut Settings, key: &str) -> Option<Result<(), String>> {
    if key == "bar_icon_reset" {
        s.bar_icon_style.clear();
        s.bar_icon_styles.clear();
        return Some(Ok(()));
    }
    if let Some(rest) = key.strip_prefix("bar_icon_pick:") {
        let (icon, design) = rest.split_once(':')?;
        if design.is_empty() {
            s.bar_icon_styles.remove(icon);
        } else if crate::baricons::valid(design) {
            s.bar_icon_styles.insert(icon.to_string(), design.to_string());
        }
        return Some(Ok(()));
    }
    if key == "icon_pack_save" {
        let name = next_name(&list_in(&dir()));
        return Some(save_in(&dir(), &of_settings(s, &name)).map(|_| ()));
    }
    if let Some(name) = key.strip_prefix("icon_pack_apply:") {
        let p = list_in(&dir()).into_iter().find(|p| p.name == name)?;
        apply(s, &p);
        return Some(Ok(()));
    }
    if let Some(name) = key.strip_prefix("icon_pack_del:") {
        delete_in(&dir(), name);
        return Some(Ok(()));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Pack {
        Pack { name: "my \"pack\"".into(), default: "line".into(), pick: [("net", "tinted"), ("bt", "bold"), ("vol", "badge")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect() }
    }

    #[test]
    fn export_and_import_round_trip() {
        let p = sample();
        assert_eq!(from_json(&to_json(&p)), Ok(p.clone()));
        let d = std::env::temp_dir().join(format!("neri-iconpacks-{}", std::process::id()));
        let f = save_in(&d, &p).unwrap();
        assert!(f.exists());
        assert_eq!(list_in(&d), vec![p.clone()]);
        assert!(delete_in(&d, &p.name));
        assert!(list_in(&d).is_empty());
        let _ = std::fs::remove_dir_all(&d); // ignore-ok: test clean-up
    }

    #[test]
    fn a_damaged_or_foreign_file_is_refused_with_a_reason() {
        assert!(from_json("nope").unwrap_err().contains("not a pack file"));
        assert!(from_json(r#"{"name":"x","pick":{"net":"fancy"}}"#).unwrap_err().contains("fancy"));
        assert!(from_json(r#"{"name":"x","pick":{"toaster":"line"}}"#).unwrap_err().contains("toaster"));
        assert!(from_json(r#"{"pick":{}}"#).is_err());
    }

    #[test]
    fn mixing_resolves_per_icon_then_default() {
        let mut s = Settings::default();
        apply(&mut s, &sample());
        use crate::baricons::{pick, Pick};
        use neri_px::vicon::Design;
        assert_eq!(pick(&s, "net"), Pick::Design(Design::Tinted));
        assert_eq!(pick(&s, "bt"), Pick::Design(Design::Bold));
        assert_eq!(pick(&s, "vol"), Pick::Design(Design::Badge));
        assert_eq!(pick(&s, "clock"), Pick::Design(Design::Line), "an icon without a pick takes the pack's default");
        assert!(click(&mut s, "bar_icon_pick:bt:").is_some());
        assert_eq!(pick(&s, "bt"), Pick::Design(Design::Line));
        click(&mut s, "bar_icon_reset");
        assert!(s.bar_icon_styles.is_empty() && s.bar_icon_style.is_empty());
    }

    /// every design draws every icon of the bar, in every state, so any mix is complete
    #[test]
    fn every_design_covers_every_icon_and_state() {
        use neri_px::vicon::{coverage_design, St, DESIGNS};
        for m in crate::baricons::MODULES {
            let g = crate::baricons::glyph_of(m);
            for d in DESIGNS {
                for st in [St::FULL, St { level: 0.0, swing: 0.0 }, St { level: 0.5, swing: 0.0 }, St { level: 1.0, swing: 12.0 }] {
                    let sz = if d.grows() { 16 } else { 14 };
                    let c = coverage_design(g, sz, st, d).unwrap_or_else(|| panic!("{g} ({m}) has no drawing in {d:?}"));
                    assert!(c.iter().any(|v| *v > 128), "{g} ({m}) in {d:?} at {st:?} is empty");
                }
            }
        }
    }
}
