// Где neri держит своё в домашней папке: всё в ~/.config/neri, как у других шеллов.
//   shell.json                     настройки шелла (до 3.0 — ~/.config/neri-shell.json)
//   style.json, style.<модуль>.json   вид модулей; files.json, shot.json, agents.json — их настройки
//   scripts/                       модули бара и виджеты из скриптов (до 3.0 — modules/)
//   themes/, templates/            свои темы и шаблоны перекраски
//   niri/                          часть neri в конфиге niri (niricfg.rs)
// `migrate` переносит файлы старых версий; зовётся при каждом запуске, без старых файлов — пара stat.

use std::path::{Path, PathBuf};
pub use neri_px::paths::neri_dir;

pub fn niri_dir() -> PathBuf {
    neri_dir().join("niri")
}

pub fn scripts_dir() -> PathBuf {
    neri_dir().join("scripts")
}

/// файлы niri до 3.0 (рядом с config.kdl) → их имена в ~/.config/neri/niri
// файлы niri, которые писала версия до 3.0 под прежним именем (yami): что куда переезжает
pub const OLD_NIRI: [(&str, &str); 5] = [("yami-binds.kdl", "binds.kdl"), ("yami-fx.kdl", "rules.kdl"), ("yami-colors.kdl", "colors.kdl"), ("yami-cursor.kdl", "cursor.kdl"), ("yami-outputs.kdl", "outputs.kdl")];

fn mv(from: &Path, to: &Path) {
    if from.exists() && !to.exists() {
        if let Some(d) = to.parent() {
            crate::config::mkdirs(d);
        }
        if let Err(e) = std::fs::rename(from, to) {
            eprintln!("neri: could not move {} to {}: {e}", from.display(), to.display());
        }
    }
}

pub fn migrate() {
    let cfg = neri_px::paths::config_dir();
    let y = neri_dir();
    mv(&cfg.join("yami-shell.json"), &y.join("shell.json"));
    mv(&y.join("modules"), &scripts_dir());
    // сборка темы SDDM: экран входа — neri-greet с 2.6 (neri-cursor не трогать: это рабочая папка
    // установщика, installer/login.sh)
    crate::config::rm_dir(neri_px::paths::cache_dir().join("neri/sddm-neri"));
    crate::config::rm_dir(neri_px::paths::cache_dir().join("neri/sddm-yami"));
    crate::niricfg::migrate_renamed(&cfg.join("niri"));
    let n = cfg.join("niri");
    if !OLD_NIRI.iter().any(|(o, _)| n.join(o).exists()) && !n.join("yami-local.kdl").exists() && !n.join(".yami").exists() {
        return;
    }
    // сначала новая часть, потом правка config.kdl: niri перечитывает его сразу после записи
    let set = crate::config::Settings::load();
    for (old, new) in OLD_NIRI {
        mv(&n.join(old), &niri_dir().join(new));
        // новый уже был: старый не нужен, шелл перепишет новый сам
        crate::config::rm_file(n.join(old));
    }
    crate::niricfg::write_neri(&set);
    crate::niricfg::migrate_old_config(&n);
    crate::config::rm_file(n.join("yami-local.kdl"));
    crate::config::rm_file(n.join(".yami"));
}

/// откат на версию до 3.0: она ищет настройки и скрипты на старых местах. Копия, не перенос:
/// возвращение на новую версию найдёт всё на месте
pub fn back_to_old() {
    // версии до переименования искали всё в ~/.config/yami: копия настроек туда
    let cfg = neri_px::paths::config_dir();
    let (y, old) = (neri_dir(), cfg.join("yami"));
    crate::config::mkdirs(&old);
    for f in ["shell.json", "files.json", "style.json", "agents.json", "shot.json"] {
        if y.join(f).exists() && !old.join(f).exists() {
            if let Err(e) = std::fs::copy(y.join(f), old.join(f)) {
                eprintln!("neri: could not copy {f}: {e}");
            }
        }
    }
    if scripts_dir().is_dir() && !old.join("scripts").exists() {
        if let Err(e) = std::os::unix::fs::symlink(scripts_dir(), old.join("scripts")) {
            eprintln!("neri: could not link the old scripts folder: {e}");
        }
    }
}
