// The library of the Games hub: every game the machine has, from every launcher it can read, read-only. Nothing here writes to a launcher's
// folders or starts anything; `neri-game list --json` prints it and the hub draws it.
//   Steam     appmanifest_*.acf (installed), userdata/*/config/localconfig.vdf (LastPlayed, Playtime in minutes), appcache/librarycache (covers)
//   Added     the games of neri-game's own registry (not Steam)
//   Native    .desktop files whose Categories hold Game
// What a source does not say stays None: the hub shows "Not available", never 0. Heroic, Lutris and Bottles: launchers.rs.

use crate::registry;
use crate::Kind;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    /// steam | heroic | lutris | bottles | added | native
    pub source: &'static str,
    /// unix seconds of the last start, when the launcher says
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last: Option<i64>,
    /// minutes played, when the launcher says
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mins: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover: Option<PathBuf>,
    /// the command that starts it
    pub launch: Vec<String>,
}

// ---- Steam's text format (VDF): nested "key" { ... } and "key" "value" ----

#[derive(Debug, Clone, PartialEq)]
pub enum Vdf {
    Val(String),
    Map(BTreeMap<String, Vdf>),
}

/// a small tolerant parser: quoted strings and braces; a broken file gives what was read so far
pub fn parse_vdf(text: &str) -> BTreeMap<String, Vdf> {
    let mut toks: Vec<(bool, String)> = vec![]; // (is_brace, text)
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '"' => {
                let mut s = String::new();
                while let Some(c) = it.next() {
                    match c {
                        '\\' => {
                            if let Some(n) = it.next() {
                                s.push(match n { 'n' => '\n', 't' => '\t', o => o });
                            }
                        }
                        '"' => break,
                        o => s.push(o),
                    }
                }
                toks.push((false, s));
            }
            '{' | '}' => toks.push((true, c.to_string())),
            '/' if it.peek() == Some(&'/') => {
                for c in it.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    fn map(toks: &[(bool, String)], i: &mut usize) -> BTreeMap<String, Vdf> {
        let mut m = BTreeMap::new();
        while *i < toks.len() {
            let (brace, t) = &toks[*i];
            if *brace {
                if t == "}" {
                    *i += 1;
                    return m;
                }
                *i += 1;
                continue;
            }
            let key = t.clone();
            *i += 1;
            match toks.get(*i) {
                Some((true, b)) if b == "{" => {
                    *i += 1;
                    let sub = map(toks, i);
                    m.insert(key, Vdf::Map(sub));
                }
                Some((false, v)) => {
                    m.insert(key, Vdf::Val(v.clone()));
                    *i += 1;
                }
                _ => {}
            }
        }
        m
    }
    let mut i = 0;
    map(&toks, &mut i)
}

fn find_key<'a>(m: &'a BTreeMap<String, Vdf>, key: &str) -> Option<&'a BTreeMap<String, Vdf>> {
    for (k, v) in m {
        if let Vdf::Map(sub) = v {
            if k.eq_ignore_ascii_case(key) {
                return Some(sub);
            }
            if let Some(f) = find_key(sub, key) {
                return Some(f);
            }
        }
    }
    None
}

/// appid -> (last played, minutes) from a localconfig.vdf
pub fn steam_times(text: &str) -> BTreeMap<u64, (Option<i64>, Option<u32>)> {
    let root = parse_vdf(text);
    let mut out = BTreeMap::new();
    let Some(apps) = find_key(&root, "apps") else { return out };
    for (k, v) in apps {
        let (Ok(id), Vdf::Map(m)) = (k.parse::<u64>(), v) else { continue };
        let num = |n: &str| match m.get(n) {
            Some(Vdf::Val(s)) => s.parse::<i64>().ok(),
            _ => None,
        };
        // a zero LastPlayed is Steam's way of saying "never"
        let last = num("LastPlayed").filter(|&t| t > 0);
        // 0 minutes with no date is "never started", which is not a figure
        let mins = num("Playtime").filter(|&t| t > 0 || (t == 0 && last.is_some())).map(|t| t as u32);
        if last.is_some() || mins.is_some() {
            out.insert(id, (last, mins));
        }
    }
    out
}

fn steam_roots(home: &Path) -> Vec<PathBuf> {
    [".local/share/Steam", ".steam/steam", ".var/app/com.valvesoftware.Steam/.local/share/Steam"].iter().map(|r| home.join(r)).filter(|r| r.is_dir()).collect()
}

/// the best cover Steam has cached for an app: a poster, else a header
pub fn steam_cover(root: &Path, appid: u64) -> Option<PathBuf> {
    let dir = root.join("appcache/librarycache").join(appid.to_string());
    let mut subs = vec![dir.clone()];
    if let Ok(rd) = std::fs::read_dir(&dir) {
        subs.extend(rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()));
    }
    for name in ["library_600x900.jpg", "library_capsule.jpg", "header.jpg", "library_header.jpg"] {
        if let Some(p) = subs.iter().map(|d| d.join(name)).find(|p| p.is_file()) {
            return Some(p);
        }
    }
    None
}

pub fn steam(home: &Path) -> Vec<Entry> {
    let mut times = BTreeMap::new();
    let mut roots = steam_roots(home);
    roots.dedup_by_key(|r| r.canonicalize().ok());
    for r in &roots {
        if let Ok(rd) = std::fs::read_dir(r.join("userdata")) {
            for u in rd.flatten() {
                if let Ok(t) = std::fs::read_to_string(u.path().join("config/localconfig.vdf")) {
                    for (k, v) in steam_times(&t) {
                        times.entry(k).or_insert(v);
                    }
                }
            }
        }
    }
    registry::scan_steam(home)
        .into_iter()
        .map(|g| {
            let id = g.appid.unwrap_or(0);
            let (last, mins) = times.get(&id).copied().unwrap_or((None, None));
            Entry {
                id: g.id,
                name: g.name,
                source: "steam",
                last,
                mins,
                cover: roots.iter().find_map(|r| steam_cover(r, id)),
                launch: vec!["steam".into(), format!("steam://rungameid/{id}")],
            }
        })
        .collect()
}

// ---- native .desktop games ----

/// (name, categories-hold-Game, hidden) of a desktop file's [Desktop Entry]
pub fn desktop_game(text: &str) -> Option<String> {
    let (mut name, mut cats, mut hidden, mut in_entry) = (None, String::new(), false, false);
    for l in text.lines() {
        let l = l.trim();
        if l.starts_with('[') {
            in_entry = l == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        if let Some(v) = l.strip_prefix("Name=") {
            name.get_or_insert(v.to_string());
        } else if let Some(v) = l.strip_prefix("Categories=") {
            cats = v.to_string();
        } else if l == "NoDisplay=true" || l == "Hidden=true" {
            hidden = true;
        }
    }
    (!hidden && cats.split(';').any(|c| c == "Game")).then_some(name?)
}

/// the launchers and runtimes carry the Game category too; they are not games
fn is_launcher(id: &str) -> bool {
    let l = id.to_lowercase();
    ["steam", "com.valvesoftware", "heroic", "lutris", "bottles", "protonup", "protontricks", "gamemode", "mangohud", "gamescope", "retroarch-setup"].iter().any(|p| l.starts_with(p) || l.contains(&format!(".{p}")))
}

pub fn native(home: &Path) -> Vec<Entry> {
    let dirs = [
        PathBuf::from("/usr/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
        home.join(".local/share/applications"),
        home.join(".local/share/flatpak/exports/share/applications"),
        PathBuf::from("/var/lib/flatpak/exports/share/applications"),
    ];
    let mut out: BTreeMap<String, Entry> = BTreeMap::new();
    for d in dirs {
        let Ok(rd) = std::fs::read_dir(d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let Some(id) = p.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".desktop")).map(String::from) else { continue };
            if is_launcher(&id) {
                continue;
            }
            let Some(name) = std::fs::read_to_string(&p).ok().and_then(|t| desktop_game(&t)) else { continue };
            out.insert(id.clone(), Entry { id: format!("app-{id}"), name, source: "native", launch: vec!["gtk-launch".into(), id], ..Entry::default() });
        }
    }
    out.into_values().collect()
}

/// the whole library: Steam (with times and covers), the games added by hand, the native ones; one line per game, no repeats
pub fn all(home: &Path) -> Vec<Entry> {
    let mut v = steam(home);
    // the figures of the games Neri starts itself (playlog.rs)
    let played = crate::playlog::load(home);
    for g in registry::load_all(home) {
        if g.kind == Kind::Steam && v.iter().any(|e| Some(e.id.as_str()) == Some(g.id.as_str()) || g.appid.is_some_and(|a| e.launch.last().is_some_and(|l| l.ends_with(&format!("/{a}"))))) {
            continue;
        }
        let (last, mins) = crate::playlog::figures(&played, &g.id);
        v.push(Entry { id: g.id.clone(), name: g.name.clone(), source: "added", last, mins, launch: vec!["neri-game".into(), "run".into(), g.id], ..Entry::default() });
    }
    // the other launchers' libraries (read from their files; none of them is needed)
    for e in crate::launchers::heroic(home).into_iter().chain(crate::launchers::lutris(home)).chain(crate::launchers::bottles(home)) {
        v.push(e);
    }
    let have: Vec<String> = v.iter().map(|e| e.name.to_lowercase()).collect();
    v.extend(native(home).into_iter().filter(|e| !have.contains(&e.name.to_lowercase())));
    v.sort_by_key(|e| e.name.to_lowercase());
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCAL: &str = r#""UserLocalConfigStore"
{
	"Software"
	{
		"Valve"
		{
			"Steam"
			{
				"apps"
				{
					"7" { "cloud" { "x" "1" } }
					"480" { "LastPlayed" "1749418900" "Playtime" "83" }
					"620" { "LastPlayed" "0" "Playtime" "0" }
					"70" { "Playtime" "15" }
				}
			}
		}
	}
}"#;

    #[test]
    fn steam_times_are_read_and_a_zero_means_never() {
        let t = steam_times(LOCAL);
        assert_eq!(t.get(&480), Some(&(Some(1749418900), Some(83))));
        assert_eq!(t.get(&70), Some(&(None, Some(15))), "played, date unknown");
        assert!(!t.contains_key(&620), "LastPlayed 0 and 0 minutes: nothing is known");
        assert!(!t.contains_key(&7), "an app with only cloud data has no times");
        assert!(steam_times("junk {{{ \"a\"").is_empty());
    }

    #[test]
    fn the_vdf_reader_survives_comments_escapes_and_truncation() {
        let m = parse_vdf("\"a\" { // note\n \"b\" \"x\\\"y\" \"c\" { \"d\" \"1\" ");
        let Some(Vdf::Map(a)) = m.get("a") else { panic!("{m:?}") };
        assert_eq!(a.get("b"), Some(&Vdf::Val("x\"y".into())));
        assert!(matches!(a.get("c"), Some(Vdf::Map(_))));
    }

    fn home(tag: &str) -> PathBuf {
        neri_px_tmp(tag)
    }
    fn neri_px_tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d); // ignore-ok: test cleanup
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_steam_game_has_times_a_cover_and_a_launch_command() {
        let h = home("neri-lib-steam");
        let root = h.join(".local/share/Steam");
        std::fs::create_dir_all(root.join("steamapps")).unwrap();
        std::fs::write(root.join("steamapps/appmanifest_480.acf"), "\"AppState\"\n{\n\t\"appid\"\t\"480\"\n\t\"name\"\t\"Spacewar\"\n}\n").unwrap();
        std::fs::create_dir_all(root.join("userdata/7/config")).unwrap();
        std::fs::write(root.join("userdata/7/config/localconfig.vdf"), LOCAL).unwrap();
        let c = root.join("appcache/librarycache/480/abc");
        std::fs::create_dir_all(&c).unwrap();
        std::fs::write(c.join("header.jpg"), b"x").unwrap();
        std::fs::write(c.join("library_600x900.jpg"), b"x").unwrap();
        let v = steam(&h);
        assert_eq!(v.len(), 1);
        let e = &v[0];
        assert_eq!((e.last, e.mins), (Some(1749418900), Some(83)));
        assert!(e.cover.as_ref().unwrap().ends_with("library_600x900.jpg"), "the poster wins over the header");
        assert_eq!(e.launch, ["steam", "steam://rungameid/480"]);
        let _ = std::fs::remove_dir_all(&h); // ignore-ok: test cleanup
    }

    #[test]
    fn a_game_without_times_stays_unknown_not_zero() {
        let h = home("neri-lib-none");
        let root = h.join(".local/share/Steam");
        std::fs::create_dir_all(root.join("steamapps")).unwrap();
        std::fs::write(root.join("steamapps/appmanifest_9.acf"), "\"AppState\"\n{\n\t\"name\"\t\"Nine\"\n}\n").unwrap();
        let v = steam(&h);
        assert_eq!((v[0].last, v[0].mins, v[0].cover.clone()), (None, None, None));
        let j = serde_json::to_string(&v[0]).unwrap();
        assert!(!j.contains("mins") && !j.contains("last"), "{j}");
        let _ = std::fs::remove_dir_all(&h); // ignore-ok: test cleanup
    }

    #[test]
    fn desktop_games_are_found_and_launchers_are_not() {
        assert_eq!(desktop_game("[Desktop Entry]\nName=Frogger\nCategories=Game;ArcadeGame;\nExec=frogger\n"), Some("Frogger".into()));
        assert_eq!(desktop_game("[Desktop Entry]\nName=Tool\nCategories=Utility;\n"), None);
        assert_eq!(desktop_game("[Desktop Entry]\nName=Hid\nCategories=Game;\nNoDisplay=true\n"), None);
        assert_eq!(desktop_game("[Desktop Entry]\nName=A\nCategories=Game;\n[Desktop Action x]\nName=Other\n"), Some("A".into()), "the first Name of the entry itself");
        for l in ["steam", "com.valvesoftware.Steam", "net.lutris.Lutris", "com.heroicgameslauncher.hgl", "com.usebottles.bottles"] {
            assert!(is_launcher(l), "{l}");
        }
        assert!(!is_launcher("org.supertuxproject.SuperTux"));
    }

    #[test]
    fn the_library_joins_the_sources_without_repeats() {
        let h = home("neri-lib-all");
        let mut g = crate::Game::new("Hand Made", Kind::Native);
        g.exe = Some("/x/run.sh".into());
        g.save(&h).unwrap();
        let root = h.join(".local/share/Steam");
        std::fs::create_dir_all(root.join("steamapps")).unwrap();
        std::fs::write(root.join("steamapps/appmanifest_480.acf"), "\"AppState\"\n{\n\t\"appid\"\t\"480\"\n\t\"name\"\t\"Spacewar\"\n}\n").unwrap();
        // the registry already holds the Steam game (after `neri-game scan`): it is one entry, not two
        let mut s = crate::Game::new("Spacewar", Kind::Steam);
        s.id = "steam-480".into();
        s.appid = Some(480);
        s.save(&h).unwrap();
        let v = all(&h);
        let names: Vec<&str> = v.iter().filter(|e| e.name == "Spacewar" || e.name == "Hand Made").map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Hand Made", "Spacewar"]);
        assert_eq!(v.iter().find(|e| e.name == "Hand Made").unwrap().launch, ["neri-game", "run", "hand-made"]);
        let _ = std::fs::remove_dir_all(&h); // ignore-ok: test cleanup
    }
}
