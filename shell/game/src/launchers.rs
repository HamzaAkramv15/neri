// The libraries of Heroic, Lutris and Bottles, read-only, from the files each program documents or writes itself. None of the three is installed on
// the machine this was written on, so every reader is tested on fixture homes built from the formats below; what a format does not give stays None
// (shown as "Not available", never 0). Starting a game goes through the launcher's own command, never through its files.
//
//   Heroic   <config>/heroic/ (flatpak: ~/.var/app/com.heroicgameslauncher.hgl/config/heroic/)
//            Epic     legendaryConfig/legendary/installed.json  {app_name: {install_path, executable, ...}}; title from
//                     store_cache/legendary_library.json {"library": [{app_name, title, ...}]} or legendaryConfig/legendary/metadata/APP.json {title}
//            GOG      gog_store/installed.json {"installed": [{appName, install_path, platform}]}; title from store_cache/gog_library.json {"games": [{app_name, title}]}
//            Sideload sideload_apps/library.json {"games": [{app_name, title, runner: "sideload", is_installed}]}
//            Start    heroic://launch?appName=APP&runner=legendary|gog|sideload (src/backend/protocol.ts of Heroic)
//            Times    store/timestamp.json {KEY: {lastPlayed: ISO date, totalPlayed: minutes}} when present (NOT verified against a real install:
//                     read tolerantly, a key may be the app name or end with it); covers are web addresses in Heroic's caches: not used, the art is drawn
//   Lutris   <data>/lutris/pga.db (flatpak: ~/.var/app/net.lutris.Lutris/data/lutris/) table games: id, name, slug, runner, lastplayed (unix seconds,
//            0 or NULL: never), installed (0/1), playtime (hours, REAL) — columns of lutris/database/schema.py; covers coverart/SLUG.jpg|png, banners/SLUG.jpg
//            Start    lutris lutris:rungameid/ID
//   Bottles  <data>/bottles/bottles/NAME/bottle.yml (flatpak: ~/.var/app/com.usebottles.bottles/data/bottles/bottles/) keys Name and External_Programs
//            {ID: {name, executable, path}} (bottles/backend/models/config.py); no times, no covers
//            Start    bottles-cli run -p PROGRAM -b BOTTLE

use crate::library::Entry;
use crate::sqlite::{Db, Val};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn roots(home: &Path, plain: &[&str], flatpak: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = plain.iter().map(|p| home.join(p)).collect();
    v.push(home.join(".var/app").join(flatpak));
    v.into_iter().filter(|p| p.is_dir()).collect()
}

fn json(p: &Path) -> Option<serde_json::Value> {
    let t = std::fs::read_to_string(p).ok()?;
    serde_json::from_str(&t).ok()
}

fn s(v: &serde_json::Value, k: &str) -> Option<String> {
    v.get(k)?.as_str().filter(|x| !x.is_empty()).map(String::from)
}

// ---------------------------------------------------------------- Heroic

/// "2026-12-01T10:00:00.000Z" → unix seconds (UTC; no calendar library: days from civil)
pub fn iso_secs(t: &str) -> Option<i64> {
    let b = t.as_bytes();
    if b.len() < 19 {
        return None;
    }
    let n = |a: usize, l: usize| t.get(a..a + l)?.parse::<i64>().ok();
    let (y, m, d, hh, mm, ss) = (n(0, 4)?, n(5, 2)?, n(8, 2)?, n(11, 2)?, n(14, 2)?, n(17, 2)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some((era * 146097 + doe - 719468) * 86400 + hh * 3600 + mm * 60 + ss)
}

fn heroic_times(root: &Path, app: &str) -> (Option<i64>, Option<u32>) {
    let Some(j) = json(&root.join("store/timestamp.json")) else { return (None, None) };
    let Some(o) = j.as_object() else { return (None, None) };
    let Some(e) = o.get(app).or_else(|| o.iter().find(|(k, _)| k.ends_with(app)).map(|x| x.1)) else { return (None, None) };
    let last = e.get("lastPlayed").and_then(|v| v.as_str()).and_then(iso_secs).filter(|&t| t > 0);
    let mins = e.get("totalPlayed").and_then(|v| v.as_u64()).filter(|&m| m > 0 || last.is_some()).map(|m| m as u32);
    (last, mins)
}

fn heroic_entry(root: &Path, runner: &str, app: &str, title: String) -> Entry {
    let (last, mins) = heroic_times(root, app);
    Entry {
        id: format!("heroic-{runner}-{app}"),
        name: title,
        source: "heroic",
        last,
        mins,
        cover: None,
        launch: vec!["xdg-open".into(), format!("heroic://launch?appName={app}&runner={runner}")],
    }
}

pub fn heroic(home: &Path) -> Vec<Entry> {
    let mut out = vec![];
    for root in roots(home, &[".config/heroic"], "com.heroicgameslauncher.hgl/config/heroic") {
        // Epic (legendary): the installed ones, titles from the library cache or the game's metadata file
        let lib_titles: BTreeMap<String, String> = json(&root.join("store_cache/legendary_library.json"))
            .and_then(|j| j.get("library").and_then(|l| l.as_array()).cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|g| Some((s(g, "app_name")?, s(g, "title")?)))
            .collect();
        if let Some(inst) = json(&root.join("legendaryConfig/legendary/installed.json")).and_then(|j| j.as_object().cloned()) {
            for (app, _) in inst {
                let title = lib_titles.get(&app).cloned().or_else(|| json(&root.join(format!("legendaryConfig/legendary/metadata/{app}.json"))).and_then(|m| s(&m, "title")));
                if let Some(t) = title {
                    out.push(heroic_entry(&root, "legendary", &app, t));
                }
            }
        }
        // GOG
        let gog_titles: BTreeMap<String, String> = json(&root.join("store_cache/gog_library.json"))
            .and_then(|j| j.get("games").and_then(|l| l.as_array()).cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|g| Some((s(g, "app_name")?, s(g, "title")?)))
            .collect();
        if let Some(arr) = json(&root.join("gog_store/installed.json")).and_then(|j| j.get("installed").and_then(|i| i.as_array()).cloned()) {
            for g in arr {
                let Some(app) = s(&g, "appName") else { continue };
                if let Some(t) = gog_titles.get(&app) {
                    out.push(heroic_entry(&root, "gog", &app, t.clone()));
                }
            }
        }
        // sideloaded (added by hand in Heroic)
        if let Some(arr) = json(&root.join("sideload_apps/library.json")).and_then(|j| j.get("games").and_then(|i| i.as_array()).cloned()) {
            for g in arr {
                if g.get("is_installed").and_then(|v| v.as_bool()) == Some(false) {
                    continue;
                }
                if let (Some(app), Some(t)) = (s(&g, "app_name"), s(&g, "title")) {
                    out.push(heroic_entry(&root, "sideload", &app, t));
                }
            }
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out.dedup_by(|a, b| a.id == b.id);
    out
}

// ---------------------------------------------------------------- Lutris

pub fn lutris(home: &Path) -> Vec<Entry> {
    let mut out = vec![];
    for root in roots(home, &[".local/share/lutris"], "net.lutris.Lutris/data/lutris") {
        let Some(db) = Db::open(&root.join("pga.db")) else { continue };
        let Some((cols, rows)) = db.table("games") else { continue };
        let at = |n: &str| cols.iter().position(|c| c == n);
        let (Some(i_id), Some(i_name)) = (at("id"), at("name")) else { continue };
        let (i_slug, i_last, i_inst, i_play) = (at("slug"), at("lastplayed"), at("installed"), at("playtime"));
        for r in rows {
            let get = |i: Option<usize>| i.and_then(|i| r.get(i));
            // a game Lutris lists but has not installed is not on this machine
            if get(i_inst).and_then(Val::int) != Some(1) {
                continue;
            }
            let (Some(id), Some(name)) = (r.get(i_id).and_then(Val::int), r.get(i_name).and_then(Val::text).filter(|n| !n.is_empty())) else { continue };
            let last = get(i_last).and_then(Val::int).filter(|&t| t > 0);
            // hours, as a decimal; 0 with no date is "never started", which is not a figure
            let mins = get(i_play).and_then(Val::real).filter(|h| h.is_finite() && (*h > 0.0 || last.is_some())).map(|h| (h * 60.0).round() as u32);
            let slug = get(i_slug).and_then(Val::text).unwrap_or("");
            let cover = (!slug.is_empty()).then(|| ["coverart/{}.jpg", "coverart/{}.png", "banners/{}.jpg", "banners/{}.png"].iter().map(|p| root.join(p.replace("{}", slug))).find(|p| p.is_file())).flatten();
            out.push(Entry { id: format!("lutris-{id}"), name: name.to_string(), source: "lutris", last, mins, cover, launch: vec!["lutris".into(), format!("lutris:rungameid/{id}")] });
        }
    }
    out
}

// ---------------------------------------------------------------- Bottles

/// the value of a top-level `key: value` of a YAML file written by Bottles (a plain or quoted scalar)
pub fn yaml_scalar(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let v = l.strip_prefix(key)?.strip_prefix(':')?.trim();
        (!v.is_empty() && !v.starts_with('{') && !v.starts_with('|') && !v.starts_with('>')).then(|| unquote(v))
    })
}

fn unquote(v: &str) -> String {
    let v = v.trim();
    if v.len() >= 2 && ((v.starts_with('\'') && v.ends_with('\'')) || (v.starts_with('"') && v.ends_with('"'))) {
        let inner = &v[1..v.len() - 1];
        return if v.starts_with('\'') { inner.replace("''", "'") } else { inner.replace("\\\"", "\"").replace("\\\\", "\\") };
    }
    v.to_string()
}

/// the entries of a top-level mapping of mappings: `key:` then `  ID:` then `    field: value` (block style, as Bottles writes it)
pub fn yaml_map_of_maps(text: &str, key: &str) -> Vec<(String, BTreeMap<String, String>)> {
    let mut out: Vec<(String, BTreeMap<String, String>)> = vec![];
    let mut inside = false;
    let mut entry_indent = None;
    for l in text.lines() {
        if l.trim().is_empty() || l.trim_start().starts_with('#') {
            continue;
        }
        let indent = l.len() - l.trim_start().len();
        if indent == 0 {
            inside = l.trim_end() == format!("{key}:");
            entry_indent = None;
            continue;
        }
        if !inside {
            continue;
        }
        let ei = *entry_indent.get_or_insert(indent);
        let t = l.trim();
        if indent == ei {
            if let Some(id) = t.strip_suffix(':') {
                out.push((unquote(id), BTreeMap::new()));
            }
        } else if indent > ei {
            if let (Some((k, v)), Some(last)) = (t.split_once(':'), out.last_mut()) {
                let v = v.trim();
                if !v.is_empty() {
                    last.1.insert(k.trim().to_string(), unquote(v));
                }
            }
        }
    }
    out
}

pub fn bottles(home: &Path) -> Vec<Entry> {
    let mut out = vec![];
    for root in roots(home, &[".local/share/bottles"], "com.usebottles.bottles/data/bottles") {
        let Ok(rd) = std::fs::read_dir(root.join("bottles")) else { continue };
        let mut dirs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.join("bottle.yml").is_file()).collect();
        dirs.sort();
        for d in dirs {
            let Ok(t) = std::fs::read_to_string(d.join("bottle.yml")) else { continue };
            let folder = d.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let bottle = yaml_scalar(&t, "Name").unwrap_or_else(|| folder.clone());
            for (id, f) in yaml_map_of_maps(&t, "External_Programs") {
                let Some(name) = f.get("name").filter(|n| !n.is_empty()) else { continue };
                out.push(Entry { id: format!("bottles-{folder}-{id}"), name: name.clone(), source: "bottles", launch: vec!["bottles-cli".into(), "run".into(), "-p".into(), name.clone(), "-b".into(), bottle.clone()], ..Entry::default() });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("neri-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d); // ignore-ok: test cleanup
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn put(p: PathBuf, t: &str) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, t).unwrap();
    }

    #[test]
    fn dates_in_heroics_form_become_unix_seconds() {
        assert_eq!(iso_secs("1970-01-02T00:00:01.000Z"), Some(86401));
        assert_eq!(iso_secs("2025-06-09T00:01:40.000Z"), Some(1749427300));
        assert_eq!(iso_secs("garbage"), None);
        assert_eq!(iso_secs("2025-13-09T00:01:40Z"), None);
    }

    #[test]
    fn heroic_epic_gog_and_sideloaded_games_are_read_from_a_fixture_home() {
        let h = home("heroic");
        let r = h.join(".config/heroic");
        put(r.join("legendaryConfig/legendary/installed.json"), r#"{"Fortnite":{"install_path":"/g/f","executable":"f.exe"},"Gone":{"install_path":"/g/x"},"Sugar":{"install_path":"/g/s"}}"#);
        put(r.join("store_cache/legendary_library.json"), r#"{"library":[{"app_name":"Fortnite","title":"Rocket Racing"},{"app_name":"Other","title":"Not Installed"}]}"#);
        put(r.join("legendaryConfig/legendary/metadata/Sugar.json"), r#"{"app_name":"Sugar","title":"Sugar Rush"}"#);
        put(r.join("gog_store/installed.json"), r#"{"installed":[{"appName":"1207658930","install_path":"/g/g","platform":"linux"}]}"#);
        put(r.join("store_cache/gog_library.json"), r#"{"games":[{"app_name":"1207658930","title":"Gog Quest"}]}"#);
        put(r.join("sideload_apps/library.json"), r#"{"games":[{"app_name":"abc","title":"Hand Added","runner":"sideload","is_installed":true},{"app_name":"def","title":"Not There","is_installed":false}]}"#);
        put(r.join("store/timestamp.json"), r#"{"Fortnite":{"firstPlayed":"2025-01-01T00:00:00.000Z","lastPlayed":"2025-06-09T00:01:40.000Z","totalPlayed":125}}"#);
        let v = heroic(&h);
        let mut names: Vec<&str> = v.iter().map(|e| e.name.as_str()).collect();
        names.sort();
        assert_eq!(names, ["Gog Quest", "Hand Added", "Rocket Racing", "Sugar Rush"], "a game with no title anywhere is skipped, an uninstalled one too");
        let f = v.iter().find(|e| e.name == "Rocket Racing").unwrap();
        assert_eq!((f.last, f.mins), (Some(1749427300), Some(125)));
        assert_eq!(f.launch, ["xdg-open", "heroic://launch?appName=Fortnite&runner=legendary"]);
        let g = v.iter().find(|e| e.name == "Gog Quest").unwrap();
        assert_eq!((g.last, g.mins, g.source), (None, None, "heroic"));
        assert!(g.launch[1].ends_with("appName=1207658930&runner=gog"));
        // a damaged file is skipped, not a crash
        put(r.join("gog_store/installed.json"), "{{{");
        assert_eq!(heroic(&h).len(), 3);
        // the flatpak folder is read too
        let _ = std::fs::remove_dir_all(&r); // ignore-ok: test
        put(h.join(".var/app/com.heroicgameslauncher.hgl/config/heroic/sideload_apps/library.json"), r#"{"games":[{"app_name":"z","title":"Flat","runner":"sideload"}]}"#);
        assert_eq!(heroic(&h)[0].name, "Flat");
        let _ = std::fs::remove_dir_all(&h); // ignore-ok: test cleanup
    }

    #[test]
    fn lutris_games_come_from_its_database_with_hours_turned_into_minutes() {
        let h = home("lutris");
        let root = h.join(".local/share/lutris");
        std::fs::create_dir_all(root.join("coverart")).unwrap();
        std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/pga.db"), root.join("pga.db")).unwrap();
        std::fs::write(root.join("coverart/quake-remastered.jpg"), b"x").unwrap();
        let v = lutris(&h);
        assert_eq!(v.len(), 2, "the uninstalled game and the 190 filler rows are not on this machine: {:?}", v.iter().map(|e| &e.name).collect::<Vec<_>>());
        let q = v.iter().find(|e| e.name == "Quake Remastered").unwrap();
        assert_eq!((q.id.as_str(), q.last, q.mins), ("lutris-1", Some(1749418900), Some(750)));
        assert!(q.cover.as_ref().unwrap().ends_with("coverart/quake-remastered.jpg"));
        assert_eq!(q.launch, ["lutris", "lutris:rungameid/1"]);
        let o = v.iter().find(|e| e.name == "Old Wine Game").unwrap();
        assert_eq!((o.last, o.mins, o.cover.clone()), (None, None, None), "never started: unknown, not zero");
        // not a database: nothing
        std::fs::write(root.join("pga.db"), b"garbage").unwrap();
        assert!(lutris(&h).is_empty());
        let _ = std::fs::remove_dir_all(&h); // ignore-ok: test cleanup
    }

    #[test]
    fn the_whole_filler_table_is_read_across_interior_and_overflow_pages() {
        let db = Db::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pga.db")).unwrap();
        let (cols, rows) = db.table("games").unwrap();
        assert_eq!(rows.len(), 3 + 190);
        assert_eq!(cols.len(), 25);
        let notes = cols.iter().position(|c| c == "notes").unwrap();
        let last = rows.iter().find(|r| r[0] == Val::Int(199)).unwrap();
        assert_eq!(last[notes].text().map(str::len), Some(300 + 199 * 7), "a note longer than a page comes back whole");
        assert!(db.table("nope").is_none());
    }

    const BOTTLE: &str = "Name: Office\nPath: Office\nRunner: soda-9.0\nExternal_Programs:\n  8d1f:\n    name: Notepad Plus\n    executable: npp.exe\n    path: C:\\npp\\npp.exe\n  9e2a:\n    name: 'It''s Work'\n    executable: w.exe\nParameters:\n  dxvk: true\n";

    #[test]
    fn bottles_programs_come_from_bottle_yml() {
        assert_eq!(yaml_scalar(BOTTLE, "Name").as_deref(), Some("Office"));
        let m = yaml_map_of_maps(BOTTLE, "External_Programs");
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].1.get("executable").map(String::as_str), Some("npp.exe"));
        assert_eq!(m[1].1.get("name").map(String::as_str), Some("It's Work"));
        assert!(yaml_map_of_maps(BOTTLE, "Parameters").iter().all(|(_, f)| f.is_empty()));
        assert!(yaml_map_of_maps("External_Programs: {}\n", "External_Programs").is_empty());
        let h = home("bottles");
        put(h.join(".local/share/bottles/bottles/Office/bottle.yml"), BOTTLE);
        put(h.join(".local/share/bottles/bottles/Empty/bottle.yml"), "Name: Empty\nExternal_Programs: {}\n");
        let v = bottles(&h);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].id, "bottles-Office-8d1f");
        assert_eq!(v[0].launch, ["bottles-cli", "run", "-p", "Notepad Plus", "-b", "Office"]);
        assert_eq!((v[0].last, v[0].mins, v[0].cover.clone()), (None, None, None));
        let _ = std::fs::remove_dir_all(&h); // ignore-ok: test cleanup
    }

    #[test]
    fn no_launcher_folder_is_no_games() {
        let h = home("nolaunch");
        assert!(heroic(&h).is_empty() && lutris(&h).is_empty() && bottles(&h).is_empty());
        let _ = std::fs::remove_dir_all(&h); // ignore-ok: test cleanup
    }
}
