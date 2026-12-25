use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// a game of Steam's library: Steam starts it (`steam://rungameid/ID`), so Proton, the prefix and the controller are Steam's
    #[default]
    Steam,
    /// a Windows program started through umu-launcher and a Proton runner, in a prefix of its own
    Windows,
    /// a Linux program
    Native,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Game {
    /// the file name and the name on the command line: lower case letters, digits and dashes
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub kind: Kind,
    /// Steam's number
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appid: Option<u64>,
    /// the program (Windows and Native)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exe: Option<PathBuf>,
    /// a Proton runner by name (empty: the newest found)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub runner: String,
    /// the card: auto | integrated | discrete (neri_gpu::Choice)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub gpu: String,
    /// variables the person set for this game
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub env: BTreeMap<String, String>,
    /// variables a failure rule found to work: kept so the next start does not fail first
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fixes: BTreeMap<String, String>,
    /// how it is shown (tune.rs): "" as the game likes | fullscreen | borderless | windowed (through gamescope)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub window: String,
    /// the picture is drawn at this percent of the screen and scaled up (0: as is)
    #[serde(default, skip_serializing_if = "is_zero")]
    pub scale: u32,
    /// "" | fsr | nis | integer
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub upscale: String,
    /// frames per second cap (0: none)
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fps: u32,
    /// "" (the runner decides) | ntsync | fsync | esync | none
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sync: String,
    /// "" (the system's cache) | game (a folder of its own)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub shader_cache: String,
    /// MangoHud: "" off | fps | full
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub overlay: String,
    /// run under GameMode
    #[serde(default, skip_serializing_if = "is_false")]
    pub gamemode: bool,
    /// the last preset applied (a name only; the fields above are what counts)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub preset: String,
    /// the Windows prefix of this game (an installer made one; empty: Neri's own folder for the game)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefix: Option<PathBuf>,
    /// copy the game's saves with Ludusavi after it ends
    #[serde(default, skip_serializing_if = "is_false")]
    pub backup_saves: bool,
    /// notifications while it runs: "" (follow the global do-not-disturb setting) | on | off
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub dnd: String,
    /// the style of the adaptive keyboard light while it runs: "" (as set) | accurate | natural | vivid | cinematic | subtle
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub kbd: String,
    /// launch options: leading NAME=value words are variables, the rest are arguments after the program's own (never run through a shell)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub options: String,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}
fn is_false(b: &bool) -> bool {
    !*b
}

/// "Being a DIK: Season 1" → "being-a-dik-season-1"
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in name.chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    out.trim_end_matches('-').to_string()
}

pub fn dir(home: &Path) -> PathBuf {
    home.join(".local/share/neri/games")
}

impl Game {
    pub fn new(name: &str, kind: Kind) -> Game {
        Game { id: slug(name), name: name.to_string(), kind, ..Game::default() }
    }

    pub fn save(&self, home: &Path) -> std::io::Result<()> {
        if self.id.is_empty() || self.id.contains('/') {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "a game needs an id of letters, digits and dashes"));
        }
        let d = dir(home);
        std::fs::create_dir_all(&d)?;
        let tmp = d.join(format!(".{}.tmp", self.id));
        std::fs::write(&tmp, serde_json::to_string_pretty(self).unwrap_or_default() + "\n")?;
        std::fs::rename(tmp, d.join(format!("{}.json", self.id)))
    }
}

/// every game on the list, by name; a file that is not a game is skipped
pub fn load_all(home: &Path) -> Vec<Game> {
    let mut v: Vec<Game> = std::fs::read_dir(dir(home))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| serde_json::from_str::<Game>(&std::fs::read_to_string(e.path()).ok()?).ok())
        .filter(|g| !g.id.is_empty())
        .collect();
    v.sort_by_key(|g| g.name.to_lowercase());
    v
}

/// the listed game whose program is `exe` (so a double-click on it uses that game's settings and prefix)
pub fn scan_listed(home: &Path, exe: &Path) -> Option<Game> {
    load_all(home).into_iter().find(|g| g.exe.as_deref() == Some(exe))
}

pub fn find(home: &Path, id: &str) -> Option<Game> {
    load_all(home).into_iter().find(|g| g.id == id || slug(&g.name) == id)
}

/// the value of a key in Steam's text format (`"key"  "value"`), first match
fn vdf(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let mut q = l.split('"').skip(1).step_by(2);
        (q.next()? == key).then(|| q.next().map(str::to_string)).flatten()
    })
}

/// the games Steam has installed: every `appmanifest_<id>.acf` of every library folder. Tools and runtimes (Proton, the Steam Linux Runtime, Steamworks
/// redistributables) are not games and are skipped.
pub fn scan_steam(home: &Path) -> Vec<Game> {
    let mut libs = vec![];
    for root in [".local/share/Steam", ".steam/steam", ".var/app/com.valvesoftware.Steam/.local/share/Steam"] {
        let r = home.join(root);
        if r.join("steamapps").is_dir() && !libs.iter().any(|l: &PathBuf| l.canonicalize().ok() == r.canonicalize().ok()) {
            libs.push(r.clone());
        }
        // more library folders: libraryfolders.vdf lists their paths
        if let Ok(t) = std::fs::read_to_string(r.join("steamapps/libraryfolders.vdf")) {
            for l in t.lines() {
                let mut q = l.split('"').skip(1).step_by(2);
                if q.next() == Some("path") {
                    if let Some(p) = q.next() {
                        let p = PathBuf::from(p);
                        if p.join("steamapps").is_dir() && !libs.contains(&p) {
                            libs.push(p);
                        }
                    }
                }
            }
        }
    }
    let mut out: Vec<Game> = vec![];
    for lib in libs {
        let Ok(rd) = std::fs::read_dir(lib.join("steamapps")) else { continue };
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            let Some(id) = n.strip_prefix("appmanifest_").and_then(|r| r.strip_suffix(".acf")).and_then(|x| x.parse::<u64>().ok()) else { continue };
            let Ok(t) = std::fs::read_to_string(e.path()) else { continue };
            let Some(name) = vdf(&t, "name") else { continue };
            let low = name.to_lowercase();
            if low.starts_with("proton") || low.contains("steam linux runtime") || low.contains("steamworks common") || low.starts_with("steamvr") {
                continue;
            }
            if out.iter().any(|g| g.appid == Some(id)) {
                continue;
            }
            out.push(Game { id: format!("steam-{id}"), name, kind: Kind::Steam, appid: Some(id), ..Game::default() });
        }
    }
    out.sort_by_key(|g| g.name.to_lowercase());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(tag: &str) -> PathBuf {
        neri_px::paths::private_tmp(tag).unwrap()
    }

    #[test]
    fn names_become_file_names() {
        assert_eq!(slug("Being a DIK: Season 1"), "being-a-dik-season-1");
        assert_eq!(slug("  Black   Flag!! "), "black-flag");
        assert_eq!(slug("Ünï Game"), "ünï-game");
        assert_eq!(slug("///"), "");
    }

    #[test]
    fn a_game_is_saved_and_read_back_and_a_bad_file_does_not_hide_the_others() {
        let h = home("neri-game-reg");
        let mut g = Game::new("Being a DIK", Kind::Native);
        g.exe = Some("/games/dik/run.sh".into());
        g.gpu = "discrete".into();
        g.env.insert("MANGOHUD".into(), "1".into());
        g.save(&h).unwrap();
        Game::new("Another One", Kind::Windows).save(&h).unwrap();
        std::fs::write(dir(&h).join("broken.json"), "{not json").unwrap();
        std::fs::write(dir(&h).join("notes.txt"), "hello").unwrap();
        let all = load_all(&h);
        assert_eq!(all.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["Another One", "Being a DIK"]);
        assert_eq!(find(&h, "being-a-dik").unwrap(), g, "what is saved is what is read");
        assert!(find(&h, "nothing").is_none());
        assert!(Game { id: "../x".into(), ..Game::default() }.save(&h).is_err(), "an id with a slash would write outside the folder");
        let _ = std::fs::remove_dir_all(&h);
    }

    #[test]
    fn steams_library_is_read_and_its_tools_are_not_games() {
        let h = home("neri-game-steam");
        let apps = h.join(".local/share/Steam/steamapps");
        std::fs::create_dir_all(&apps).unwrap();
        let acf = |id: u64, name: &str| format!("\"AppState\"\n{{\n\t\"appid\"\t\t\"{id}\"\n\t\"name\"\t\t\"{name}\"\n\t\"installdir\"\t\"x\"\n}}\n");
        std::fs::write(apps.join("appmanifest_620.acf"), acf(620, "Portal 2")).unwrap();
        std::fs::write(apps.join("appmanifest_1493710.acf"), acf(1493710, "Proton Experimental")).unwrap();
        std::fs::write(apps.join("appmanifest_1628350.acf"), acf(1628350, "Steam Linux Runtime 3.0 (sniper)")).unwrap();
        std::fs::write(apps.join("appmanifest_x.acf"), "junk").unwrap();
        // a second library folder named in libraryfolders.vdf
        let lib2 = h.join("games2");
        std::fs::create_dir_all(lib2.join("steamapps")).unwrap();
        std::fs::write(lib2.join("steamapps/appmanifest_400.acf"), acf(400, "Portal")).unwrap();
        std::fs::write(apps.join("libraryfolders.vdf"), format!("\"libraryfolders\"\n{{\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n", lib2.display())).unwrap();
        let g = scan_steam(&h);
        assert_eq!(g.iter().map(|g| (g.id.as_str(), g.name.as_str())).collect::<Vec<_>>(), [("steam-400", "Portal"), ("steam-620", "Portal 2")]);
        assert!(g.iter().all(|g| g.kind == Kind::Steam));
        let _ = std::fs::remove_dir_all(&h);
    }
}
