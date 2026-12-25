// The Games folder: programs that sit in ~/Games (a folder per game, as people unpack them) and are not on the list yet. The hub and
// `neri-game find` offer them; nothing is added without the person saying so (`neri-game find --add`, or the scan button of the hub).

use crate::registry::{self, Game, Kind};
use std::path::{Path, PathBuf};

/// a game that is in the folder and not on the list: its name, its program and what kind it is
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub name: String,
    pub exe: PathBuf,
    pub kind: Kind,
}

/// names of helper programs that are never the game itself
const NOT_THE_GAME: [&str; 14] = ["unins", "uninstall", "crash", "setup", "redist", "vcredist", "vc_redist", "dxsetup", "dotnet", "installer", "launcher_helper", "updater", "cleanup", "benchmark"];

fn is_helper(file: &str) -> bool {
    let l = file.to_lowercase();
    NOT_THE_GAME.iter().any(|w| l.contains(w))
}

/// the program of a game folder: a Windows .exe or a shell/AppImage start script in it (or one folder down), the one named most like the
/// folder first, a helper never
fn pick(dir: &Path) -> Option<(PathBuf, Kind)> {
    let folder = dir.file_name()?.to_string_lossy().to_lowercase();
    let squash = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let want = squash(&folder);
    let mut found: Vec<(i32, PathBuf, Kind)> = vec![];
    let mut scan = |d: &Path, depth: i32| {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if !p.is_file() {
                continue;
            }
            let name = e.file_name().to_string_lossy().to_string();
            let lower = name.to_lowercase();
            let kind = if lower.ends_with(".exe") {
                Kind::Windows
            } else if lower.ends_with(".sh") || lower.ends_with(".appimage") || lower.ends_with(".x86_64") {
                Kind::Native
            } else {
                continue;
            };
            if is_helper(&name) {
                continue;
            }
            let stem = squash(p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default().as_str());
            // a folder that has both (Ren'Py ships a .sh and an .exe): the Linux program, it needs no runner
            let mut score = 10 - depth * 4 + if kind == Kind::Native { 6 } else { 0 };
            if stem == want {
                score += 20;
            } else if !want.is_empty() && (want.contains(&stem) || stem.contains(&want)) {
                score += 10;
            }
            found.push((score, p, kind));
        }
    };
    scan(dir, 0);
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            if e.path().is_dir() {
                scan(&e.path(), 1);
            }
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    found.into_iter().next().map(|(_, p, k)| (p, k))
}

/// what ~/Games holds that is not on the list (a folder per game; a program sitting loose in the folder counts as one game too)
pub fn find(home: &Path, listed: &[Game]) -> Vec<Found> {
    let root = home.join("Games");
    let Ok(rd) = std::fs::read_dir(&root) else { return vec![] };
    let mut out = vec![];
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        let hidden = p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'));
        if hidden {
            continue;
        }
        let (name, hit) = if p.is_dir() {
            (p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), pick(&p))
        } else {
            let l = p.to_string_lossy().to_lowercase();
            let k = if l.ends_with(".exe") { Some(Kind::Windows) } else if l.ends_with(".sh") || l.ends_with(".appimage") { Some(Kind::Native) } else { None };
            (p.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), k.filter(|_| !is_helper(&l)).map(|k| (p.clone(), k)))
        };
        let Some((exe, kind)) = hit else { continue };
        let id = registry::slug(&name);
        // the folder name is the game's name; version tails and "pc" stay (the person can rename in the hub)
        // on the list already: by its id, or by any program inside this folder (a game added by hand under another name)
        let folder = if p.is_dir() { Some(p.as_path()) } else { None };
        if id.is_empty() || listed.iter().any(|g| g.id == id || g.exe.as_deref() == Some(exe.as_path()) || folder.is_some_and(|d| g.exe.as_deref().is_some_and(|e| e.starts_with(d)))) {
            continue;
        }
        out.push(Found { name, exe, kind });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("neri-gamesdir-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d); // ignore-ok: a scratch folder of the test
        std::fs::create_dir_all(d.join("Games")).unwrap();
        d
    }

    fn touch(p: &Path) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, b"x").unwrap();
    }

    #[test]
    fn a_game_folder_is_offered_by_its_program_and_helpers_are_never_the_program() {
        let h = tmp("find");
        touch(&h.join("Games/Nivalis Nights/UnityCrashHandler64.exe"));
        touch(&h.join("Games/Nivalis Nights/unins000.exe"));
        touch(&h.join("Games/Nivalis Nights/Nivalis Nights.exe"));
        touch(&h.join("Games/BeingADIK-0.8.2-pc/BeingADIK.sh"));
        touch(&h.join("Games/notes/readme.txt"));
        let f = find(&h, &[]);
        assert_eq!(f.len(), 2, "{f:?}");
        let n = f.iter().find(|x| x.name == "Nivalis Nights").unwrap();
        assert_eq!(n.kind, Kind::Windows);
        assert!(n.exe.ends_with("Nivalis Nights.exe"));
        assert_eq!(f.iter().find(|x| x.name.starts_with("BeingADIK")).unwrap().kind, Kind::Native);
        let _ = std::fs::remove_dir_all(&h); // ignore-ok: a scratch folder of the test
    }

    #[test]
    fn a_game_added_by_hand_under_another_name_is_not_offered_and_linux_wins_over_windows() {
        let h = tmp("hand");
        touch(&h.join("Games/BeingADIK-0.8.2-pc/BeingADIK.exe"));
        touch(&h.join("Games/BeingADIK-0.8.2-pc/BeingADIK.sh"));
        assert_eq!(find(&h, &[]).first().map(|f| f.kind), Some(Kind::Native));
        let mut g = Game::new("Being a DIK", Kind::Native);
        g.exe = Some(h.join("Games/BeingADIK-0.8.2-pc/BeingADIK.sh"));
        assert!(find(&h, &[g]).is_empty());
        let _ = std::fs::remove_dir_all(&h); // ignore-ok: a scratch folder of the test
    }

    #[test]
    fn what_is_on_the_list_is_not_offered_again() {
        let h = tmp("listed");
        touch(&h.join("Games/Nivalis Nights/Nivalis Nights.exe"));
        let mut g = Game::new("Nivalis Nights", Kind::Windows);
        g.exe = Some(h.join("Games/Nivalis Nights/Nivalis Nights.exe"));
        assert!(find(&h, &[g]).is_empty());
        let _ = std::fs::remove_dir_all(&h); // ignore-ok: a scratch folder of the test
    }
}
